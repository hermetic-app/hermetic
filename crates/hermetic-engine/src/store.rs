use std::fmt;
use std::path::Path;
use std::time::Duration;

use hermetic_core::model::{ShellDialect, VersionSnapshot};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::model::{
    AdvancementState, ApprovalRecord, ApprovalScope, AttemptLifecycle, AttemptOutcome,
    CaptureState, ControllerReadiness, ManualIntervalRecord, RunAnnotationRecord, RunEventRecord,
    RunLifecycle, RunRecord, RunSettings, StepAttemptRecord, VersionReviewRecord,
};

#[derive(Debug)]
pub enum StoreError {
    Database(rusqlite::Error),
    Serialization(serde_json::Error),
    NotFound { entity: &'static str, id: String },
    InvalidTransition(String),
    InvalidRequest(String),
    CorruptData(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "database error: {error}"),
            Self::Serialization(error) => write!(formatter, "serialization error: {error}"),
            Self::NotFound { entity, id } => write!(formatter, "{entity} '{id}' was not found"),
            Self::InvalidTransition(message)
            | Self::InvalidRequest(message)
            | Self::CorruptData(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Database(value)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serialization(value)
    }
}

pub struct ExecutionStore {
    connection: Connection,
}

impl ExecutionStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != 13 {
            return Err(StoreError::InvalidRequest(format!(
                "execution store requires schema version 13, found {version}"
            )));
        }
        Ok(Self { connection })
    }

    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != 13 {
            return Err(StoreError::InvalidRequest(format!(
                "read-only execution store requires schema version 13, found {version}"
            )));
        }
        Ok(Self { connection })
    }

    pub fn begin_read_snapshot(&self) -> Result<(), StoreError> {
        self.connection.execute_batch("BEGIN DEFERRED")?;
        Ok(())
    }

    pub fn end_read_snapshot(&self) -> Result<(), StoreError> {
        self.connection.execute_batch("COMMIT")?;
        Ok(())
    }

    pub fn create_run(
        &mut self,
        version: &VersionSnapshot,
        settings: &RunSettings,
    ) -> Result<RunRecord, StoreError> {
        validate_settings_and_version(version, settings)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = new_id();
        let created_at = utc_now(&transaction)?;
        let flags = serde_json::to_string(&settings.shell_flags)?;
        let tool_paths = serde_json::to_string(&settings.tool_search_paths)?;
        let passthrough = serde_json::to_string(&settings.host_passthrough_names)?;
        transaction.execute(
            "INSERT INTO runs(
                id, version_id, environment_revision_id, host_id, shell_path, shell_version,
                shell_flags_json, initial_cwd, timeout_ms, synthetic_disposable,
                private_home, tool_search_paths_json, host_passthrough_names_json,
                production_secure, lifecycle,
                controller_readiness, advancement, capture_state, manual_enabled, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10, ?11, ?12, ?13,
                       'created', 'starting', 'awaiting_approval', 'limited', 0, ?14)",
            params![
                id,
                version.id,
                settings.environment_revision_id,
                settings.host_id,
                settings.shell_path,
                settings.shell_version,
                flags,
                settings.initial_cwd,
                settings.timeout_ms,
                settings.private_home,
                tool_paths,
                passthrough,
                !settings.synthetic_disposable,
                created_at,
            ],
        )?;
        append_event(
            &transaction,
            &id,
            "run_created",
            json!({"version_id": version.id}),
        )?;
        transaction.commit()?;
        self.get_run(&id)
    }

    pub fn create_approval(
        &mut self,
        run: &RunRecord,
        scope: ApprovalScope,
        operator_id: &str,
        ordered_step_ids: &[String],
        execution_hashes: &[String],
        initiating_reason: &str,
    ) -> Result<(ApprovalRecord, StepAttemptRecord), StoreError> {
        if operator_id.is_empty() || ordered_step_ids.is_empty() {
            return Err(StoreError::InvalidRequest(
                "approval requires an operator and at least one step".into(),
            ));
        }
        if ordered_step_ids.len() != execution_hashes.len() {
            return Err(StoreError::InvalidRequest(
                "approval step/hash cardinality differs".into(),
            ));
        }
        let allowed = match scope {
            ApprovalScope::Retry => run.advancement == AdvancementState::PausedFailure,
            _ => run.advancement == AdvancementState::AwaitingApproval,
        };
        if !allowed || !matches!(run.lifecycle, RunLifecycle::Created | RunLifecycle::Active) {
            return Err(StoreError::InvalidTransition(
                "run is not awaiting this approval type".into(),
            ));
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current_revision: u64 = transaction.query_row(
            "SELECT revision FROM runs WHERE id = ?1",
            [run.id.as_str()],
            |row| row.get(0),
        )?;
        if current_revision != run.revision {
            return Err(StoreError::InvalidTransition(
                "run changed before approval could be stored".into(),
            ));
        }
        let approval = ApprovalRecord {
            id: new_id(),
            run_id: run.id.clone(),
            scope,
            ordered_step_ids: ordered_step_ids.to_vec(),
            execution_hashes: execution_hashes.to_vec(),
            settings_digest: settings_digest(run, ordered_step_ids, execution_hashes),
            operator_id: operator_id.into(),
            created_at: utc_now(&transaction)?,
        };
        transaction.execute(
            "INSERT INTO approvals(
                id, run_id, scope, ordered_step_ids_json, execution_hashes_json,
                settings_digest, operator_id, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                approval.id,
                approval.run_id,
                approval_scope_str(approval.scope),
                serde_json::to_string(&approval.ordered_step_ids)?,
                serde_json::to_string(&approval.execution_hashes)?,
                approval.settings_digest,
                approval.operator_id,
                approval.created_at,
            ],
        )?;
        let attempt = insert_prepared_attempt(
            &transaction,
            &run.id,
            &approval.id,
            &ordered_step_ids[0],
            initiating_reason,
        )?;
        let (lifecycle, readiness) = if run.lifecycle == RunLifecycle::Created {
            ("starting", "starting")
        } else {
            ("active", readiness_str(run.controller_readiness))
        };
        transaction.execute(
            "UPDATE runs SET lifecycle = ?1, controller_readiness = ?2,
                    advancement = 'automatic', revision = revision + 1
             WHERE id = ?3",
            params![lifecycle, readiness, run.id],
        )?;
        append_event(
            &transaction,
            &run.id,
            "approval_created",
            json!({
                "approval_id": approval.id,
                "scope": approval_scope_str(approval.scope),
                "ordered_step_ids": approval.ordered_step_ids,
                "settings_digest": approval.settings_digest,
            }),
        )?;
        transaction.commit()?;
        Ok((approval, attempt))
    }

    pub fn prepare_next(
        &mut self,
        run_id: &str,
        approval_id: &str,
        step_id: &str,
        reason: &str,
    ) -> Result<StepAttemptRecord, StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let attempt = insert_prepared_attempt(&transaction, run_id, approval_id, step_id, reason)?;
        append_event(
            &transaction,
            run_id,
            "attempt_prepared",
            json!({"attempt_id": attempt.id, "step_id": step_id, "reason": reason}),
        )?;
        transaction.commit()?;
        Ok(attempt)
    }

    pub fn mark_dispatched(&mut self, run_id: &str, attempt_id: &str) -> Result<u64, StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let correlation: u64 = transaction.query_row(
            "SELECT next_controller_attempt_id FROM runs WHERE id = ?1",
            [run_id],
            |row| row.get(0),
        )?;
        let changed = transaction.execute(
            "UPDATE step_attempts SET lifecycle = 'dispatched', controller_attempt_id = ?1,
                    dispatched_at = ?2
             WHERE id = ?3 AND run_id = ?4 AND lifecycle = 'prepared'",
            params![correlation, utc_now(&transaction)?, attempt_id, run_id],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidTransition(
                "only a prepared attempt can be dispatched".into(),
            ));
        }
        transaction.execute(
            "UPDATE runs SET controller_readiness = 'executing',
                    next_controller_attempt_id = next_controller_attempt_id + 1,
                    revision = revision + 1 WHERE id = ?1",
            [run_id],
        )?;
        append_event(
            &transaction,
            run_id,
            "attempt_dispatched",
            json!({"attempt_id": attempt_id, "controller_attempt_id": correlation}),
        )?;
        transaction.commit()?;
        Ok(correlation)
    }

    pub fn mark_started(
        &mut self,
        run_id: &str,
        correlation: u64,
        execution_sha256: &str,
        cwd_at_start: &str,
        terminal_sequence: u64,
    ) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = transaction.execute(
            "UPDATE step_attempts SET lifecycle = 'running', started_at = ?1,
                    cwd_at_start = ?2, terminal_sequence_start = ?3
             WHERE run_id = ?4 AND controller_attempt_id = ?5 AND lifecycle = 'dispatched'",
            params![
                utc_now(&transaction)?,
                cwd_at_start,
                terminal_sequence,
                run_id,
                correlation
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidTransition(
                "attempt start did not match a dispatched attempt".into(),
            ));
        }
        append_event(
            &transaction,
            run_id,
            "attempt_started",
            json!({
                "controller_attempt_id": correlation,
                "execution_sha256": execution_sha256,
                "cwd_at_start": cwd_at_start,
                "terminal_sequence_start": terminal_sequence,
            }),
        )?;
        transaction.commit()?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn mark_completed(
        &mut self,
        run_id: &str,
        correlation: u64,
        status: i32,
        cwd: &str,
        outcome: AttemptOutcome,
        advancement: AdvancementState,
        terminal_sequence: u64,
    ) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = transaction.execute(
            "UPDATE step_attempts SET lifecycle = 'ended', outcome = ?1,
                    reported_status = ?2, cwd_at_start = COALESCE(cwd_at_start, ?3),
                    terminal_sequence_end = ?4, ended_at = ?5
             WHERE run_id = ?6 AND controller_attempt_id = ?7
               AND lifecycle IN ('dispatched', 'running')",
            params![
                outcome_str(outcome),
                status,
                cwd,
                terminal_sequence,
                utc_now(&transaction)?,
                run_id,
                correlation,
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidTransition(
                "completion did not match an active attempt".into(),
            ));
        }
        transaction.execute(
            "UPDATE runs SET controller_readiness = 'ready', advancement = ?1,
                    revision = revision + 1 WHERE id = ?2",
            params![advancement_str(advancement), run_id],
        )?;
        append_event(
            &transaction,
            run_id,
            "attempt_completed",
            json!({
                "controller_attempt_id": correlation,
                "reported_status": status,
                "outcome": outcome_str(outcome),
                "cwd": cwd,
                "terminal_sequence_end": terminal_sequence,
            }),
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_attempt_unknown(
        &mut self,
        run_id: &str,
        correlation: u64,
        reason: &str,
    ) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "UPDATE step_attempts SET lifecycle = 'ended', outcome = 'unknown', ended_at = ?1
             WHERE run_id = ?2 AND controller_attempt_id = ?3 AND lifecycle != 'ended'",
            params![utc_now(&transaction)?, run_id, correlation],
        )?;
        transaction.execute(
            "UPDATE runs SET controller_readiness = 'lost', advancement = 'paused_unknown',
                    revision = revision + 1 WHERE id = ?1",
            [run_id],
        )?;
        append_event(
            &transaction,
            run_id,
            "attempt_unknown",
            json!({"controller_attempt_id": correlation, "reason": reason}),
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_prepared_unknown(
        &mut self,
        run_id: &str,
        attempt_id: &str,
        reason: &str,
    ) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "UPDATE step_attempts SET lifecycle = 'ended', outcome = 'unknown', ended_at = ?1
             WHERE id = ?2 AND run_id = ?3 AND lifecycle = 'prepared'",
            params![utc_now(&transaction)?, attempt_id, run_id],
        )?;
        transaction.execute(
            "UPDATE runs SET controller_readiness = 'lost', advancement = 'paused_unknown',
                    revision = revision + 1 WHERE id = ?1",
            [run_id],
        )?;
        append_event(
            &transaction,
            run_id,
            "prepared_attempt_unknown",
            json!({"attempt_id": attempt_id, "reason": reason}),
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_ready(&mut self, run_id: &str, cwd: &str) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "UPDATE runs SET lifecycle = 'active', controller_readiness = 'ready',
                    started_at = COALESCE(started_at, ?1), revision = revision + 1
             WHERE id = ?2 AND lifecycle IN ('starting', 'active')",
            params![utc_now(&transaction)?, run_id],
        )?;
        append_event(&transaction, run_id, "shell_ready", json!({"cwd": cwd}))?;
        transaction.commit()?;
        Ok(())
    }

    pub fn set_advancement(
        &mut self,
        run_id: &str,
        state: AdvancementState,
        kind: &str,
    ) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "UPDATE runs SET advancement = ?1, revision = revision + 1 WHERE id = ?2",
            params![advancement_str(state), run_id],
        )?;
        append_event(&transaction, run_id, kind, json!({}))?;
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_skipped(
        &mut self,
        run_id: &str,
        approval_id: &str,
        step_id: &str,
    ) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let attempt = insert_prepared_attempt(&transaction, run_id, approval_id, step_id, "skip")?;
        transaction.execute(
            "UPDATE step_attempts SET lifecycle = 'ended', outcome = 'skipped', ended_at = ?1
             WHERE id = ?2",
            params![utc_now(&transaction)?, attempt.id],
        )?;
        append_event(
            &transaction,
            run_id,
            "step_skipped",
            json!({"step_id": step_id, "attempt_id": attempt.id}),
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn set_manual(
        &mut self,
        run_id: &str,
        enabled: bool,
        affected_attempt_id: Option<&str>,
    ) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let sequence = append_event(
            &transaction,
            run_id,
            "manual_input_changed",
            json!({"enabled": enabled}),
        )?;
        if enabled {
            transaction.execute(
                "INSERT INTO manual_intervals(
                    id, run_id, start_event_sequence, affected_attempt_id, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    new_id(),
                    run_id,
                    sequence,
                    affected_attempt_id,
                    utc_now(&transaction)?
                ],
            )?;
        } else {
            transaction.execute(
                "UPDATE manual_intervals SET end_event_sequence = ?1
                 WHERE id = (SELECT id FROM manual_intervals
                             WHERE run_id = ?2 AND end_event_sequence IS NULL
                             ORDER BY start_event_sequence DESC LIMIT 1)",
                params![sequence, run_id],
            )?;
        }
        transaction.execute(
            "UPDATE runs SET manual_enabled = ?1, advancement = 'paused_manual',
                    revision = revision + 1 WHERE id = ?2",
            params![enabled, run_id],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn append_observation(
        &mut self,
        run_id: &str,
        kind: &str,
        payload: Value,
    ) -> Result<u64, StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let sequence = append_event(&transaction, run_id, kind, payload)?;
        transaction.commit()?;
        Ok(sequence)
    }

    pub fn mark_capture_failed(&mut self, run_id: &str, reason: &str) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "UPDATE runs SET capture_state = 'failed', advancement = 'paused_storage',
                    revision = revision + 1 WHERE id = ?1",
            [run_id],
        )?;
        append_event(
            &transaction,
            run_id,
            "capture_failed",
            json!({"reason": reason, "active_job_may_still_be_running": true}),
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_finishing(&mut self, run_id: &str) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "UPDATE runs SET lifecycle = 'finishing', revision = revision + 1
             WHERE id = ?1 AND lifecycle = 'active'",
            [run_id],
        )?;
        append_event(&transaction, run_id, "finish_requested", json!({}))?;
        transaction.commit()?;
        Ok(())
    }

    pub fn mark_shell_exit(
        &mut self,
        run_id: &str,
        status: Option<i32>,
        signal: Option<i32>,
    ) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let lifecycle: String = transaction.query_row(
            "SELECT lifecycle FROM runs WHERE id = ?1",
            [run_id],
            |row| row.get(0),
        )?;
        let final_lifecycle = if lifecycle == "finishing" {
            "finished"
        } else {
            "interrupted"
        };
        let advancement = if final_lifecycle == "finished" {
            "awaiting_approval"
        } else {
            "paused_unknown"
        };
        transaction.execute(
            "UPDATE runs SET lifecycle = ?1, controller_readiness = 'exited',
                    advancement = ?2, shell_exit_status = ?3, shell_exit_signal = ?4,
                    finished_at = ?5, revision = revision + 1 WHERE id = ?6",
            params![
                final_lifecycle,
                advancement,
                status,
                signal,
                utc_now(&transaction)?,
                run_id,
            ],
        )?;
        append_event(
            &transaction,
            run_id,
            "shell_exited",
            json!({"status": status, "signal": signal}),
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn recover_uncertain(&mut self) -> Result<u64, StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut statement = transaction.prepare(
            "SELECT id FROM runs WHERE lifecycle IN ('starting', 'active', 'finishing')",
        )?;
        let affected: Vec<String> = statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        drop(statement);
        let now = utc_now(&transaction)?;
        let changed = transaction.execute(
            "UPDATE step_attempts SET lifecycle = 'ended', outcome = 'unknown', ended_at = ?1
             WHERE lifecycle != 'ended'",
            [now],
        )? as u64;
        transaction.execute(
            "UPDATE runs SET lifecycle = 'interrupted', controller_readiness = 'lost',
                    advancement = 'paused_unknown', capture_state = 'incomplete',
                    finished_at = COALESCE(finished_at, ?1), revision = revision + 1
             WHERE lifecycle IN ('starting', 'active', 'finishing')",
            [utc_now(&transaction)?],
        )?;
        for run_id in affected {
            append_event(
                &transaction,
                &run_id,
                "recovered_uncertain",
                json!({"automatic_retry": false}),
            )?;
        }
        transaction.commit()?;
        Ok(changed)
    }

    pub fn get_run(&self, id: &str) -> Result<RunRecord, StoreError> {
        self.connection
            .query_row(
                "SELECT id, version_id, environment_revision_id, host_id, shell_path,
                        shell_version, shell_flags_json, initial_cwd, timeout_ms,
                        CASE WHEN production_secure = 0 THEN 1 ELSE 0 END,
                        private_home, tool_search_paths_json, host_passthrough_names_json,
                        lifecycle, controller_readiness, advancement,
                        capture_state, manual_enabled, revision, started_at, finished_at,
                        shell_exit_status, shell_exit_signal, created_at
                 FROM runs WHERE id = ?1",
                [id],
                run_from_row,
            )
            .optional()?
            .ok_or_else(|| not_found("run", id))
    }

    pub fn list_attempts(&self, run_id: &str) -> Result<Vec<StepAttemptRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT id, run_id, step_id, attempt_number, approval_id, controller_attempt_id,
                    lifecycle, outcome, reported_status, cwd_at_start, terminal_sequence_start,
                    terminal_sequence_end, initiating_reason, prepared_at, dispatched_at,
                    started_at, ended_at
             FROM step_attempts WHERE run_id = ?1 ORDER BY prepared_at, rowid",
        )?;
        Ok(statement
            .query_map([run_id], attempt_from_row)?
            .collect::<Result<_, _>>()?)
    }

    pub fn list_events(&self, run_id: &str) -> Result<Vec<RunEventRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT run_id, sequence, kind, observed_at, payload_json
             FROM run_events WHERE run_id = ?1 ORDER BY sequence",
        )?;
        statement
            .query_map([run_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, u64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?
            .map(|row| {
                let row = row?;
                Ok(RunEventRecord {
                    run_id: row.0,
                    sequence: row.1,
                    kind: row.2,
                    observed_at: row.3,
                    payload: serde_json::from_str(&row.4)?,
                })
            })
            .collect()
    }

    pub fn list_events_after(
        &self,
        run_id: &str,
        after_sequence: u64,
        limit: u32,
    ) -> Result<Vec<RunEventRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT run_id, sequence, kind, observed_at, payload_json
             FROM run_events WHERE run_id = ?1 AND sequence > ?2
             ORDER BY sequence LIMIT ?3",
        )?;
        statement
            .query_map(params![run_id, after_sequence, limit], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, u64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?
            .map(|row| {
                let row = row?;
                Ok(RunEventRecord {
                    run_id: row.0,
                    sequence: row.1,
                    kind: row.2,
                    observed_at: row.3,
                    payload: serde_json::from_str(&row.4)?,
                })
            })
            .collect()
    }

    pub fn list_manual_intervals(
        &self,
        run_id: &str,
    ) -> Result<Vec<ManualIntervalRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT id, run_id, start_event_sequence, end_event_sequence,
                    affected_attempt_id, created_at
             FROM manual_intervals WHERE run_id = ?1 ORDER BY start_event_sequence",
        )?;
        Ok(statement
            .query_map([run_id], |row| {
                Ok(ManualIntervalRecord {
                    id: row.get(0)?,
                    run_id: row.get(1)?,
                    start_event_sequence: row.get(2)?,
                    end_event_sequence: row.get(3)?,
                    affected_attempt_id: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    pub fn list_runs(&self) -> Result<Vec<RunRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT id, version_id, environment_revision_id, host_id, shell_path,
                    shell_version, shell_flags_json, initial_cwd, timeout_ms,
                    CASE WHEN production_secure = 0 THEN 1 ELSE 0 END,
                    private_home, tool_search_paths_json, host_passthrough_names_json,
                    lifecycle, controller_readiness, advancement, capture_state,
                    manual_enabled, revision, started_at, finished_at,
                    shell_exit_status, shell_exit_signal, created_at
             FROM runs ORDER BY created_at DESC, rowid DESC",
        )?;
        Ok(statement
            .query_map([], run_from_row)?
            .collect::<Result<_, _>>()?)
    }

    pub fn list_runs_for_project(&self, project_id: &str) -> Result<Vec<RunRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT runs.id, runs.version_id, runs.environment_revision_id, runs.host_id,
                    runs.shell_path, runs.shell_version, runs.shell_flags_json, runs.initial_cwd,
                    runs.timeout_ms, CASE WHEN runs.production_secure = 0 THEN 1 ELSE 0 END,
                    runs.private_home, runs.tool_search_paths_json,
                    runs.host_passthrough_names_json,
                    runs.lifecycle, runs.controller_readiness, runs.advancement, runs.capture_state,
                    runs.manual_enabled, runs.revision, runs.started_at, runs.finished_at,
                    runs.shell_exit_status, runs.shell_exit_signal, runs.created_at
             FROM runs
             JOIN runbook_versions ON runbook_versions.id = runs.version_id
             JOIN runbooks ON runbooks.id = runbook_versions.runbook_id
             JOIN sessions ON sessions.id = runbooks.session_id
             WHERE sessions.project_id = ?1
             ORDER BY runs.created_at DESC, runs.rowid DESC",
        )?;
        Ok(statement
            .query_map([project_id], run_from_row)?
            .collect::<Result<_, _>>()?)
    }

    pub fn list_runs_for_session(&self, session_id: &str) -> Result<Vec<RunRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT runs.id, runs.version_id, runs.environment_revision_id, runs.host_id,
                    runs.shell_path, runs.shell_version, runs.shell_flags_json, runs.initial_cwd,
                    runs.timeout_ms, CASE WHEN runs.production_secure = 0 THEN 1 ELSE 0 END,
                    runs.private_home, runs.tool_search_paths_json,
                    runs.host_passthrough_names_json,
                    runs.lifecycle, runs.controller_readiness, runs.advancement, runs.capture_state,
                    runs.manual_enabled, runs.revision, runs.started_at, runs.finished_at,
                    runs.shell_exit_status, runs.shell_exit_signal, runs.created_at
             FROM runs
             JOIN runbook_versions ON runbook_versions.id = runs.version_id
             JOIN runbooks ON runbooks.id = runbook_versions.runbook_id
             WHERE runbooks.session_id = ?1
             ORDER BY runs.created_at DESC, runs.rowid DESC",
        )?;
        Ok(statement
            .query_map([session_id], run_from_row)?
            .collect::<Result<_, _>>()?)
    }

    pub fn mark_reviewed(
        &mut self,
        version_id: &str,
        operator_id: &str,
    ) -> Result<VersionReviewRecord, StoreError> {
        if operator_id.trim().is_empty() {
            return Err(StoreError::InvalidRequest(
                "review requires a nonempty operator ID".into(),
            ));
        }
        let reviewed_at = utc_now(&self.connection)?;
        self.connection.execute(
            "INSERT INTO version_reviews(version_id, operator_id, reviewed_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(version_id) DO UPDATE SET operator_id = excluded.operator_id,
                 reviewed_at = excluded.reviewed_at",
            params![version_id, operator_id, reviewed_at],
        )?;
        Ok(VersionReviewRecord {
            version_id: version_id.into(),
            operator_id: operator_id.into(),
            reviewed_at,
        })
    }

    pub fn add_annotation(
        &mut self,
        run_id: &str,
        operator_id: &str,
        body: &str,
    ) -> Result<RunAnnotationRecord, StoreError> {
        if operator_id.trim().is_empty() || body.trim().is_empty() {
            return Err(StoreError::InvalidRequest(
                "annotation requires a nonempty operator and body".into(),
            ));
        }
        let annotation = RunAnnotationRecord {
            id: new_id(),
            run_id: run_id.into(),
            operator_id: operator_id.into(),
            body: body.into(),
            created_at: utc_now(&self.connection)?,
        };
        self.connection.execute(
            "INSERT INTO run_annotations(id, run_id, operator_id, body, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                annotation.id,
                annotation.run_id,
                annotation.operator_id,
                annotation.body,
                annotation.created_at
            ],
        )?;
        Ok(annotation)
    }

    pub fn list_annotations(&self, run_id: &str) -> Result<Vec<RunAnnotationRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT id, run_id, operator_id, body, created_at FROM run_annotations
             WHERE run_id = ?1 ORDER BY created_at, rowid",
        )?;
        Ok(statement
            .query_map([run_id], |row| {
                Ok(RunAnnotationRecord {
                    id: row.get(0)?,
                    run_id: row.get(1)?,
                    operator_id: row.get(2)?,
                    body: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }
}

fn validate_settings_and_version(
    version: &VersionSnapshot,
    settings: &RunSettings,
) -> Result<(), StoreError> {
    if !version.execution_eligible || !version.valid {
        return Err(StoreError::InvalidRequest(
            "runbook version is not execution eligible".into(),
        ));
    }
    if settings.shell_path != "/bin/bash"
        || settings.shell_flags != ["--noprofile", "--norc", "-i"]
        || version
            .steps
            .iter()
            .any(|step| step.shell_dialect != ShellDialect::Bash)
    {
        return Err(StoreError::InvalidRequest(
            "Stage 03 supports only the tested /bin/bash adapter and flags".into(),
        ));
    }
    if !Path::new(&settings.initial_cwd).is_absolute() || !Path::new(&settings.initial_cwd).is_dir()
    {
        return Err(StoreError::InvalidRequest(
            "initial cwd must be an existing absolute directory".into(),
        ));
    }
    for path in &settings.tool_search_paths {
        if !Path::new(path).is_absolute() || !Path::new(path).is_dir() {
            return Err(StoreError::InvalidRequest(
                "tool search paths must be existing absolute directories".into(),
            ));
        }
    }
    let forbidden = [
        "HOME",
        "PATH",
        "USER",
        "LOGNAME",
        "SHELL",
        "TMPDIR",
        "BASH_ENV",
        "ENV",
        "PROMPT_COMMAND",
        "SHELLOPTS",
        "BASHOPTS",
        "IFS",
    ];
    let mut names = std::collections::HashSet::new();
    for name in &settings.host_passthrough_names {
        let valid = !name.is_empty()
            && (name.as_bytes()[0].is_ascii_alphabetic() || name.starts_with('_'))
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
        if !valid || forbidden.contains(&name.as_str()) || !names.insert(name) {
            return Err(StoreError::InvalidRequest(
                "host passthrough names must be unique safe variable names".into(),
            ));
        }
    }
    Ok(())
}

fn insert_prepared_attempt(
    transaction: &Transaction<'_>,
    run_id: &str,
    approval_id: &str,
    step_id: &str,
    reason: &str,
) -> Result<StepAttemptRecord, StoreError> {
    let attempt_number: u32 = transaction.query_row(
        "SELECT COALESCE(MAX(attempt_number), 0) + 1 FROM step_attempts
         WHERE run_id = ?1 AND step_id = ?2",
        params![run_id, step_id],
        |row| row.get(0),
    )?;
    let attempt = StepAttemptRecord {
        id: new_id(),
        run_id: run_id.into(),
        step_id: step_id.into(),
        attempt_number,
        approval_id: approval_id.into(),
        controller_attempt_id: None,
        lifecycle: AttemptLifecycle::Prepared,
        outcome: None,
        reported_status: None,
        cwd_at_start: None,
        terminal_sequence_start: None,
        terminal_sequence_end: None,
        initiating_reason: reason.into(),
        prepared_at: utc_now(transaction)?,
        dispatched_at: None,
        started_at: None,
        ended_at: None,
    };
    transaction.execute(
        "INSERT INTO step_attempts(
            id, run_id, step_id, attempt_number, approval_id, lifecycle,
            initiating_reason, prepared_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, 'prepared', ?6, ?7)",
        params![
            attempt.id,
            attempt.run_id,
            attempt.step_id,
            attempt.attempt_number,
            attempt.approval_id,
            attempt.initiating_reason,
            attempt.prepared_at,
        ],
    )?;
    Ok(attempt)
}

#[allow(clippy::needless_pass_by_value)]
fn append_event(
    transaction: &Transaction<'_>,
    run_id: &str,
    kind: &str,
    payload: Value,
) -> Result<u64, StoreError> {
    let sequence: u64 = transaction.query_row(
        "SELECT COALESCE(MAX(sequence), 0) + 1 FROM run_events WHERE run_id = ?1",
        [run_id],
        |row| row.get(0),
    )?;
    transaction.execute(
        "INSERT INTO run_events(run_id, sequence, kind, observed_at, payload_json)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            run_id,
            sequence,
            kind,
            utc_now(transaction)?,
            serde_json::to_string(&payload)?,
        ],
    )?;
    Ok(sequence)
}

fn settings_digest(run: &RunRecord, ids: &[String], hashes: &[String]) -> String {
    let mut digest_state = Sha256::new();
    for bytes in [
        run.version_id.as_bytes(),
        run.settings.environment_revision_id.as_bytes(),
        run.settings.host_id.as_bytes(),
        run.settings.shell_path.as_bytes(),
        run.settings.shell_version.as_bytes(),
        run.settings.initial_cwd.as_bytes(),
    ] {
        hash_field(&mut digest_state, bytes);
    }
    for flag in &run.settings.shell_flags {
        hash_field(&mut digest_state, flag.as_bytes());
    }
    hash_field(&mut digest_state, &[u8::from(run.settings.private_home)]);
    for path in &run.settings.tool_search_paths {
        hash_field(&mut digest_state, path.as_bytes());
    }
    for name in &run.settings.host_passthrough_names {
        hash_field(&mut digest_state, name.as_bytes());
    }
    hash_field(
        &mut digest_state,
        &run.settings.timeout_ms.unwrap_or(u64::MAX).to_be_bytes(),
    );
    for (id, hash) in ids.iter().zip(hashes) {
        hash_field(&mut digest_state, id.as_bytes());
        hash_field(&mut digest_state, hash.as_bytes());
    }
    hex(&digest_state.finalize())
}

fn hash_field(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
}

fn hex(bytes: &[u8]) -> String {
    let mut value = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut value, "{byte:02x}").expect("writing to String cannot fail");
    }
    value
}

fn run_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RunRecord> {
    let flags: String = row.get(6)?;
    let tool_paths: String = row.get(11)?;
    let passthrough: String = row.get(12)?;
    Ok(RunRecord {
        id: row.get(0)?,
        version_id: row.get(1)?,
        settings: RunSettings {
            environment_revision_id: row.get(2)?,
            host_id: row.get(3)?,
            shell_path: row.get(4)?,
            shell_version: row.get(5)?,
            shell_flags: serde_json::from_str(&flags).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    6,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?,
            initial_cwd: row.get(7)?,
            timeout_ms: row.get(8)?,
            synthetic_disposable: row.get(9)?,
            private_home: row.get(10)?,
            tool_search_paths: serde_json::from_str(&tool_paths).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    11,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?,
            host_passthrough_names: serde_json::from_str(&passthrough).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    12,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?,
        },
        lifecycle: parse_lifecycle(&row.get::<_, String>(13)?).map_err(sql_corrupt)?,
        controller_readiness: parse_readiness(&row.get::<_, String>(14)?).map_err(sql_corrupt)?,
        advancement: parse_advancement(&row.get::<_, String>(15)?).map_err(sql_corrupt)?,
        capture_state: parse_capture(&row.get::<_, String>(16)?).map_err(sql_corrupt)?,
        manual_enabled: row.get(17)?,
        revision: row.get(18)?,
        started_at: row.get(19)?,
        finished_at: row.get(20)?,
        shell_exit_status: row.get(21)?,
        shell_exit_signal: row.get(22)?,
        created_at: row.get(23)?,
    })
}

fn attempt_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StepAttemptRecord> {
    Ok(StepAttemptRecord {
        id: row.get(0)?,
        run_id: row.get(1)?,
        step_id: row.get(2)?,
        attempt_number: row.get(3)?,
        approval_id: row.get(4)?,
        controller_attempt_id: row.get(5)?,
        lifecycle: parse_attempt_lifecycle(&row.get::<_, String>(6)?).map_err(sql_corrupt)?,
        outcome: row
            .get::<_, Option<String>>(7)?
            .map(|value| parse_outcome(&value).map_err(sql_corrupt))
            .transpose()?,
        reported_status: row.get(8)?,
        cwd_at_start: row.get(9)?,
        terminal_sequence_start: row.get(10)?,
        terminal_sequence_end: row.get(11)?,
        initiating_reason: row.get(12)?,
        prepared_at: row.get(13)?,
        dispatched_at: row.get(14)?,
        started_at: row.get(15)?,
        ended_at: row.get(16)?,
    })
}

fn utc_now(connection: &Connection) -> Result<String, StoreError> {
    Ok(
        connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
            row.get(0)
        })?,
    )
}

fn new_id() -> String {
    Uuid::new_v4().to_string()
}

fn not_found(entity: &'static str, id: &str) -> StoreError {
    StoreError::NotFound {
        entity,
        id: id.into(),
    }
}

fn sql_corrupt(message: String) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            message,
        )),
    )
}

macro_rules! string_enum {
    ($to:ident, $parse:ident, $type:ty, {$($variant:ident => $value:literal),+ $(,)?}) => {
        #[allow(dead_code)]
        fn $to(value: $type) -> &'static str {
            match value { $(<$type>::$variant => $value),+ }
        }
        #[allow(dead_code)]
        fn $parse(value: &str) -> Result<$type, String> {
            match value {
                $($value => Ok(<$type>::$variant),)+
                _ => Err(format!("unknown {} value '{value}'", stringify!($type))),
            }
        }
    };
}

string_enum!(lifecycle_str, parse_lifecycle, RunLifecycle, {
    Created => "created", Starting => "starting", Active => "active", Finishing => "finishing",
    Finished => "finished", Interrupted => "interrupted"
});
string_enum!(readiness_str, parse_readiness, ControllerReadiness, {
    Starting => "starting", Ready => "ready", Executing => "executing", Lost => "lost",
    Exited => "exited"
});
string_enum!(advancement_str, parse_advancement, AdvancementState, {
    AwaitingApproval => "awaiting_approval", Automatic => "automatic",
    PausedFailure => "paused_failure", PausedManual => "paused_manual",
    PausedStorage => "paused_storage", PausedUnknown => "paused_unknown"
});
string_enum!(capture_str, parse_capture, CaptureState, {
    Healthy => "healthy", Limited => "limited", Failed => "failed", Incomplete => "incomplete"
});
string_enum!(attempt_lifecycle_str, parse_attempt_lifecycle, AttemptLifecycle, {
    Prepared => "prepared", Dispatched => "dispatched", Running => "running", Ended => "ended"
});
string_enum!(outcome_str, parse_outcome, AttemptOutcome, {
    Succeeded => "succeeded", Failed => "failed", Skipped => "skipped",
    Cancelled => "cancelled", TimedOut => "timed_out", Interrupted => "interrupted",
    Unknown => "unknown"
});
string_enum!(approval_scope_str, parse_approval_scope, ApprovalScope, {
    One => "one", Selected => "selected", All => "all", Retry => "retry"
});
