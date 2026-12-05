use std::fmt;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::diff::{CompareError, ComparisonScope, VersionComparison, compare_versions};
use crate::model::{
    AuthorKind, AuthorMetadata, ComparisonBaselines, ExecutionReference, FindingSeverity,
    ParseLimits, Project, Runbook, Session, ShellDialect, SourceSpan, StepDefinition,
    SubmissionOutcome, SubmissionReceipt, SubmissionTarget, SubmitVersionRequest,
    ValidationFinding, VersionSnapshot,
};
use crate::parser::{ParseError, parse_runbook};

const MIGRATION_1: &str = include_str!("../migrations/0001_runbook_core.sql");
const MIGRATION_2: &str = include_str!("../migrations/0002_execution_engine.sql");
const MIGRATION_3: &str = include_str!("../migrations/0003_secure_environments_capture.sql");
const MIGRATION_4: &str = include_str!("../migrations/0004_operator_ui.sql");
const MIGRATION_5: &str = include_str!("../migrations/0005_mcp_authorization.sql");
const MIGRATION_6: &str = include_str!("../migrations/0006_disclosure_retention.sql");
const MIGRATION_7: &str = include_str!("../migrations/0007_version_cwd_suggestion.sql");
const MIGRATION_8: &str = include_str!("../migrations/0008_shell_context.sql");
const MIGRATION_9: &str = include_str!("../migrations/0009_operator_effect_receipts.sql");
const MIGRATION_10: &str = include_str!("../migrations/0010_project_shell_settings.sql");
const MIGRATION_11: &str = include_str!("../migrations/0011_project_result_settings.sql");
const MIGRATION_12: &str = include_str!("../migrations/0012_global_disclosure_limit.sql");
const MIGRATION_13: &str = include_str!("../migrations/0013_navigation_revision.sql");
const SCHEMA_VERSION: i64 = 13;

#[derive(Debug)]
pub enum RepositoryError {
    Database(rusqlite::Error),
    Parse(ParseError),
    Serialization(serde_json::Error),
    Compare(CompareError),
    LockPoisoned,
    NotFound {
        entity: &'static str,
        id: String,
    },
    ScopeMismatch(String),
    VersionConflict {
        current_head_version_id: Option<String>,
    },
    IdempotencyConflict,
    InvalidRequest(String),
    CorruptData(String),
}

impl fmt::Display for RepositoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "database error: {error}"),
            Self::Parse(error) => write!(formatter, "submission rejected: {error}"),
            Self::Serialization(error) => write!(formatter, "serialization error: {error}"),
            Self::Compare(error) => error.fmt(formatter),
            Self::LockPoisoned => formatter.write_str("repository connection lock was poisoned"),
            Self::NotFound { entity, id } => write!(formatter, "{entity} '{id}' was not found"),
            Self::ScopeMismatch(message)
            | Self::InvalidRequest(message)
            | Self::CorruptData(message) => formatter.write_str(message),
            Self::VersionConflict {
                current_head_version_id,
            } => write!(
                formatter,
                "runbook head changed; current head is {current_head_version_id:?}"
            ),
            Self::IdempotencyConflict => formatter.write_str(
                "the idempotency key was already used for a different submission request",
            ),
        }
    }
}

impl std::error::Error for RepositoryError {}

impl From<rusqlite::Error> for RepositoryError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Database(value)
    }
}

impl From<ParseError> for RepositoryError {
    fn from(value: ParseError) -> Self {
        Self::Parse(value)
    }
}

impl From<serde_json::Error> for RepositoryError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serialization(value)
    }
}

impl From<CompareError> for RepositoryError {
    fn from(value: CompareError) -> Self {
        Self::Compare(value)
    }
}

/// Transactional storage for immutable runbook versions.
pub struct Repository {
    connection: Mutex<Connection>,
    limits: ParseLimits,
}

impl Repository {
    /// Open or create a repository and apply embedded migrations.
    ///
    /// # Errors
    ///
    /// Returns an error if `SQLite` cannot open, configure, or migrate the file.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, RepositoryError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        Self::from_connection(connection)
    }

    /// Open an already-migrated repository without acquiring a metadata write transaction.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be opened or its schema is not current.
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self, RepositoryError> {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != SCHEMA_VERSION {
            return Err(RepositoryError::InvalidRequest(format!(
                "read-only repository requires schema version {SCHEMA_VERSION}, found {version}"
            )));
        }
        Ok(Self {
            connection: Mutex::new(connection),
            limits: ParseLimits::default(),
        })
    }

    /// Create a migrated in-memory repository.
    ///
    /// # Errors
    ///
    /// Returns an error if `SQLite` configuration or migration fails.
    pub fn open_in_memory() -> Result<Self, RepositoryError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    /// Return the committed revision of project and runbook navigation metadata.
    ///
    /// # Errors
    ///
    /// Fails if the repository connection or revision row is unavailable.
    pub fn navigation_revision(&self) -> Result<u64, RepositoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row(
            "SELECT revision FROM navigation_revision WHERE id = 1",
            [],
            |row| row.get(0),
        )?)
    }

    fn from_connection(mut connection: Connection) -> Result<Self, RepositoryError> {
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let version: i64 =
                transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
            if version > SCHEMA_VERSION {
                return Err(RepositoryError::InvalidRequest(format!(
                    "unsupported repository schema version {version}"
                )));
            }
            if version < 1 {
                transaction.execute_batch(MIGRATION_1)?;
            }
            if version < 2 {
                transaction.execute_batch(MIGRATION_2)?;
            }
            if version < 3 {
                transaction.execute_batch(MIGRATION_3)?;
            }
            if version < 4 {
                transaction.execute_batch(MIGRATION_4)?;
            }
            if version < 5 {
                transaction.execute_batch(MIGRATION_5)?;
            }
            if version < 6 {
                transaction.execute_batch(MIGRATION_6)?;
            }
            if version < 7 {
                transaction.execute_batch(MIGRATION_7)?;
            }
            if version < 8 {
                transaction.execute_batch(MIGRATION_8)?;
            }
            if version < 9 {
                transaction.execute_batch(MIGRATION_9)?;
            }
            if version < 10 {
                transaction.execute_batch(MIGRATION_10)?;
            }
            if version < 11 {
                transaction.execute_batch(MIGRATION_11)?;
            }
            if version < 12 {
                transaction.execute_batch(MIGRATION_12)?;
            }
            if version < 13 {
                transaction.execute_batch(MIGRATION_13)?;
            }
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            transaction.commit()?;
        }
        Ok(Self {
            connection: Mutex::new(connection),
            limits: ParseLimits::default(),
        })
    }

    /// Override parser limits, primarily for bounded-host configurations and tests.
    #[must_use]
    pub const fn with_limits(mut self, limits: ParseLimits) -> Self {
        self.limits = limits;
        self
    }

    /// Create a project.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty name or a database failure.
    pub fn create_project(&self, name: &str) -> Result<Project, RepositoryError> {
        require_nonempty("project name", name)?;
        let connection = self.lock()?;
        let project = Project {
            id: new_id(),
            name: name.into(),
            created_at: utc_now(&connection)?,
        };
        connection.execute(
            "INSERT INTO projects(id, name, created_at) VALUES (?1, ?2, ?3)",
            params![project.id, project.name, project.created_at],
        )?;
        Ok(project)
    }

    /// Create a session in an existing project.
    ///
    /// # Errors
    ///
    /// Returns an error if the project is absent, the title is empty, or storage fails.
    pub fn create_session(
        &self,
        project_id: &str,
        title: &str,
    ) -> Result<Session, RepositoryError> {
        require_nonempty("session title", title)?;
        let connection = self.lock()?;
        ensure_exists(&connection, "projects", project_id, "project")?;
        let session = Session {
            id: new_id(),
            project_id: project_id.into(),
            title: title.into(),
            created_at: utc_now(&connection)?,
        };
        connection.execute(
            "INSERT INTO sessions(id, project_id, title, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![
                session.id,
                session.project_id,
                session.title,
                session.created_at
            ],
        )?;
        Ok(session)
    }

    /// Parse and atomically append a new immutable version.
    ///
    /// Invalid documents are stored with findings. Request-level parse failures,
    /// stale parents, and conflicting idempotency keys append nothing.
    ///
    /// # Errors
    ///
    /// Returns a categorized parse, scope, conflict, idempotency, or storage error.
    #[allow(clippy::too_many_lines)]
    pub fn submit_version(
        &self,
        request: &SubmitVersionRequest,
    ) -> Result<SubmissionOutcome, RepositoryError> {
        validate_submission(request)?;
        let request_hash = canonical_request_hash(request);
        let mut connection = self.lock()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;

        if let Some((stored_hash, response_json)) = transaction
            .query_row(
                "SELECT canonical_request_sha256, response_json
                 FROM submission_receipts WHERE client_id = ?1 AND idempotency_key = ?2",
                params![request.client_id, request.idempotency_key],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?
        {
            if stored_hash != request_hash {
                return Err(RepositoryError::IdempotencyConflict);
            }
            let receipt = serde_json::from_str(&response_json)?;
            transaction.commit()?;
            return Ok(SubmissionOutcome::Replayed(receipt));
        }

        let parsed = parse_runbook(&request.markdown, self.limits)?;
        ensure_session_scope(&transaction, &request.project_id, &request.session_id)?;
        let (runbook_id, parent_version_id) = match &request.target {
            SubmissionTarget::New { title } => {
                require_nonempty("runbook title", title)?;
                let runbook_id = new_id();
                transaction.execute(
                    "INSERT INTO runbooks(id, session_id, title, head_version_id)
                     VALUES (?1, ?2, ?3, NULL)",
                    params![runbook_id, request.session_id, title],
                )?;
                (runbook_id, None)
            }
            SubmissionTarget::Update {
                runbook_id,
                expected_parent_version_id,
            } => {
                let current = runbook_head_in_scope(&transaction, &request.session_id, runbook_id)?;
                if current.as_deref() != Some(expected_parent_version_id.as_str()) {
                    return Err(RepositoryError::VersionConflict {
                        current_head_version_id: current,
                    });
                }
                (runbook_id.clone(), Some(expected_parent_version_id.clone()))
            }
        };

        let version_id = new_id();
        let created_at = utc_now(&transaction)?;
        transaction.execute(
            "INSERT INTO runbook_versions(
                id, runbook_id, parent_version_id, source, source_sha256, parser_version,
                author_kind, author_client_id, author_display_name, revision_explanation,
                suggested_initial_cwd, created_at, valid, execution_eligible
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                version_id,
                runbook_id,
                parent_version_id,
                parsed.source.as_bytes(),
                parsed.source_sha256,
                parsed.parser_version,
                author_kind_str(&request.author.kind),
                request.author.client_id,
                request.author.display_name,
                request.revision_explanation,
                request.suggested_initial_cwd,
                created_at,
                parsed.is_valid(),
                parsed.execution_eligible(),
            ],
        )?;
        insert_steps_and_findings(&transaction, &version_id, &parsed.steps, &parsed.findings)?;

        let updated = match &parent_version_id {
            Some(parent) => transaction.execute(
                "UPDATE runbooks SET head_version_id = ?1, revision = revision + 1
                 WHERE id = ?2 AND head_version_id = ?3",
                params![version_id, runbook_id, parent],
            )?,
            None => transaction.execute(
                "UPDATE runbooks SET head_version_id = ?1, revision = revision + 1
                 WHERE id = ?2 AND head_version_id IS NULL",
                params![version_id, runbook_id],
            )?,
        };
        if updated != 1 {
            let current = transaction
                .query_row(
                    "SELECT head_version_id FROM runbooks WHERE id = ?1",
                    [runbook_id.as_str()],
                    |row| row.get(0),
                )
                .optional()?
                .flatten();
            return Err(RepositoryError::VersionConflict {
                current_head_version_id: current,
            });
        }

        let valid = parsed.is_valid();
        let execution_eligible = parsed.execution_eligible();
        let receipt = SubmissionReceipt {
            project_id: request.project_id.clone(),
            session_id: request.session_id.clone(),
            runbook_id,
            version_id,
            parent_version_id,
            source_sha256: parsed.source_sha256,
            valid,
            execution_eligible,
            findings: parsed.findings,
        };
        let response_json = serde_json::to_string(&receipt)?;
        transaction.execute(
            "INSERT INTO submission_receipts(
                client_id, idempotency_key, canonical_request_sha256, response_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                request.client_id,
                request.idempotency_key,
                request_hash,
                response_json,
                created_at,
            ],
        )?;
        transaction.commit()?;
        Ok(SubmissionOutcome::Created(receipt))
    }

    /// Load a runbook and its current head.
    ///
    /// # Errors
    ///
    /// Returns an error if the runbook is absent or storage fails.
    pub fn get_runbook(&self, id: &str) -> Result<Runbook, RepositoryError> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT id, session_id, title, head_version_id, revision
                 FROM runbooks WHERE id = ?1",
                [id],
                |row| {
                    Ok(Runbook {
                        id: row.get(0)?,
                        session_id: row.get(1)?,
                        title: row.get(2)?,
                        head_version_id: row.get(3)?,
                        revision: row.get(4)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| not_found("runbook", id))
    }

    /// List projects for operator navigation.
    ///
    /// # Errors
    ///
    /// Returns a repository error when the database cannot be queried.
    pub fn list_projects(&self) -> Result<Vec<Project>, RepositoryError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT id, name, created_at FROM projects ORDER BY name, created_at")?;
        Ok(statement
            .query_map([], |row| {
                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: row.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// List sessions in one project for operator navigation.
    ///
    /// # Errors
    ///
    /// Returns a repository error when the database cannot be queried.
    pub fn list_sessions(&self, project_id: &str) -> Result<Vec<Session>, RepositoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, project_id, title, created_at FROM sessions
             WHERE project_id = ?1 ORDER BY created_at DESC, title",
        )?;
        Ok(statement
            .query_map([project_id], |row| {
                Ok(Session {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    title: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// List runbooks in one session for operator navigation.
    ///
    /// # Errors
    ///
    /// Returns a repository error when the database cannot be queried.
    pub fn list_runbooks(&self, session_id: &str) -> Result<Vec<Runbook>, RepositoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, session_id, title, head_version_id, revision FROM runbooks
             WHERE session_id = ?1 ORDER BY title, id",
        )?;
        Ok(statement
            .query_map([session_id], |row| {
                Ok(Runbook {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    title: row.get(2)?,
                    head_version_id: row.get(3)?,
                    revision: row.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// List lightweight immutable versions in newest-first order.
    ///
    /// # Errors
    ///
    /// Returns a repository error when the database cannot be queried.
    pub fn list_versions(
        &self,
        runbook_id: &str,
    ) -> Result<Vec<crate::model::VersionSummary>, RepositoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT rv.id, rv.runbook_id, rv.parent_version_id, rv.source_sha256,
                    rv.created_at, rv.valid, rv.execution_eligible,
                    EXISTS(SELECT 1 FROM version_reviews vr WHERE vr.version_id = rv.id)
             FROM runbook_versions rv WHERE rv.runbook_id = ?1
             ORDER BY rv.created_at DESC, rv.rowid DESC",
        )?;
        Ok(statement
            .query_map([runbook_id], |row| {
                Ok(crate::model::VersionSummary {
                    id: row.get(0)?,
                    runbook_id: row.get(1)?,
                    parent_version_id: row.get(2)?,
                    source_sha256: row.get(3)?,
                    created_at: row.get(4)?,
                    valid: row.get(5)?,
                    execution_eligible: row.get(6)?,
                    reviewed: row.get(7)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// Load a detached immutable snapshot.
    ///
    /// # Errors
    ///
    /// Returns an error if the version is absent, corrupt, or cannot be loaded.
    pub fn load_version(&self, id: &str) -> Result<VersionSnapshot, RepositoryError> {
        let connection = self.lock()?;
        load_version(&connection, id)
    }

    /// Compare two stored immutable snapshots.
    ///
    /// # Errors
    ///
    /// Returns an error for absent versions, corrupt data, or implicit cross-lineage comparison.
    pub fn compare(
        &self,
        before_id: &str,
        after_id: &str,
        scope: ComparisonScope,
    ) -> Result<VersionComparison, RepositoryError> {
        let connection = self.lock()?;
        let before = load_version(&connection, before_id)?;
        let after = load_version(&connection, after_id)?;
        Ok(compare_versions(&before, &after, scope)?)
    }

    /// Record which immutable version and stable IDs an external run executed.
    /// This stores comparison context only and grants no execution authority.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid counts, an absent version, duplicate run ID, or storage failure.
    pub fn record_execution_reference(
        &self,
        reference: &ExecutionReference,
    ) -> Result<(), RepositoryError> {
        let connection = self.lock()?;
        let execution_eligible: bool = connection
            .query_row(
                "SELECT execution_eligible FROM runbook_versions WHERE id = ?1",
                [reference.version_id.as_str()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| not_found("version", &reference.version_id))?;
        if !execution_eligible {
            return Err(RepositoryError::InvalidRequest(
                "execution references require an execution-eligible version".into(),
            ));
        }
        let mut statement = connection.prepare(
            "SELECT step_id FROM step_definitions WHERE version_id = ?1 ORDER BY ordinal",
        )?;
        let version_step_ids: Vec<String> = statement
            .query_map([reference.version_id.as_str()], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        if reference.total_step_count as usize != version_step_ids.len() {
            return Err(RepositoryError::InvalidRequest(
                "execution reference total does not match the immutable version".into(),
            ));
        }
        let mut unique = std::collections::HashSet::new();
        if reference
            .executed_step_ids
            .iter()
            .any(|id| !unique.insert(id) || !version_step_ids.contains(id))
        {
            return Err(RepositoryError::InvalidRequest(
                "execution reference contains an unknown or duplicate step ID".into(),
            ));
        }
        drop(statement);
        let ids = serde_json::to_string(&reference.executed_step_ids)?;
        connection.execute(
            "INSERT INTO execution_references(
                run_id, version_id, executed_at, executed_step_ids_json, total_step_count
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                reference.run_id,
                reference.version_id,
                reference.executed_at,
                ids,
                reference.total_step_count,
            ],
        )?;
        Ok(())
    }

    /// Return the two deliberately distinct default comparison baselines.
    ///
    /// # Errors
    ///
    /// Returns an error if the version is absent or stored context is corrupt.
    pub fn comparison_baselines(
        &self,
        version_id: &str,
    ) -> Result<ComparisonBaselines, RepositoryError> {
        let connection = self.lock()?;
        let (runbook_id, prior_version_id): (String, Option<String>) = connection
            .query_row(
                "SELECT runbook_id, parent_version_id FROM runbook_versions WHERE id = ?1",
                [version_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| not_found("version", version_id))?;
        let stored: Option<(String, String, String, String, u32)> = connection
            .query_row(
                "SELECT er.run_id, er.version_id, er.executed_at,
                        er.executed_step_ids_json, er.total_step_count
                 FROM execution_references er
                 JOIN runbook_versions rv ON rv.id = er.version_id
                 WHERE rv.runbook_id = ?1
                 ORDER BY er.executed_at DESC, er.rowid DESC LIMIT 1",
                [runbook_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()?;
        let last_executed = stored
            .map(|(run_id, version_id, executed_at, ids, total_step_count)| {
                Ok::<_, RepositoryError>(ExecutionReference {
                    run_id,
                    version_id,
                    executed_at,
                    executed_step_ids: serde_json::from_str(&ids)?,
                    total_step_count,
                })
            })
            .transpose()?;
        Ok(ComparisonBaselines {
            prior_version_id,
            last_executed,
        })
    }

    /// Count versions in one lineage.
    ///
    /// # Errors
    ///
    /// Returns an error if the database query fails.
    pub fn version_count(&self, runbook_id: &str) -> Result<u64, RepositoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row(
            "SELECT count(*) FROM runbook_versions WHERE runbook_id = ?1",
            [runbook_id],
            |row| row.get(0),
        )?)
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, RepositoryError> {
        self.connection
            .lock()
            .map_err(|_| RepositoryError::LockPoisoned)
    }
}

fn validate_submission(request: &SubmitVersionRequest) -> Result<(), RepositoryError> {
    require_nonempty("project ID", &request.project_id)?;
    require_nonempty("session ID", &request.session_id)?;
    require_nonempty("client ID", &request.client_id)?;
    require_nonempty("idempotency key", &request.idempotency_key)?;
    if let SubmissionTarget::Update {
        runbook_id,
        expected_parent_version_id,
    } = &request.target
    {
        require_nonempty("runbook ID", runbook_id)?;
        require_nonempty("expected parent version ID", expected_parent_version_id)?;
    }
    if let Some(cwd) = &request.suggested_initial_cwd
        && (cwd.is_empty() || cwd.len() > 4_096 || cwd.contains('\0'))
    {
        return Err(RepositoryError::InvalidRequest(
            "suggested initial cwd must be 1–4096 bytes and contain no NUL".into(),
        ));
    }
    Ok(())
}

fn require_nonempty(label: &str, value: &str) -> Result<(), RepositoryError> {
    if value.is_empty() {
        Err(RepositoryError::InvalidRequest(format!(
            "{label} cannot be empty"
        )))
    } else {
        Ok(())
    }
}

fn canonical_request_hash(request: &SubmitVersionRequest) -> String {
    let mut hasher = Sha256::new();
    hash_field(&mut hasher, b"hermetic-submit-v1");
    hash_field(&mut hasher, request.project_id.as_bytes());
    hash_field(&mut hasher, request.session_id.as_bytes());
    match &request.target {
        SubmissionTarget::New { title } => {
            hash_field(&mut hasher, b"new");
            hash_field(&mut hasher, title.as_bytes());
        }
        SubmissionTarget::Update {
            runbook_id,
            expected_parent_version_id,
        } => {
            hash_field(&mut hasher, b"update");
            hash_field(&mut hasher, runbook_id.as_bytes());
            hash_field(&mut hasher, expected_parent_version_id.as_bytes());
        }
    }
    hash_field(&mut hasher, &request.markdown);
    hash_field(
        &mut hasher,
        author_kind_str(&request.author.kind).as_bytes(),
    );
    hash_optional(&mut hasher, request.author.client_id.as_deref());
    hash_optional(&mut hasher, request.author.display_name.as_deref());
    hash_optional(&mut hasher, request.revision_explanation.as_deref());
    hash_optional(&mut hasher, request.suggested_initial_cwd.as_deref());
    hex_digest(hasher.finalize().as_slice())
}

fn hash_field(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
}

fn hash_optional(hasher: &mut Sha256, value: Option<&str>) {
    match value {
        Some(value) => {
            hasher.update([1]);
            hash_field(hasher, value.as_bytes());
        }
        None => hasher.update([0]),
    }
}

fn hex_digest(bytes: &[u8]) -> String {
    let mut value = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut value, "{byte:02x}").expect("writing to String cannot fail");
    }
    value
}

fn insert_steps_and_findings(
    connection: &Connection,
    version_id: &str,
    steps: &[StepDefinition],
    findings: &[ValidationFinding],
) -> Result<(), RepositoryError> {
    for step in steps {
        connection.execute(
            "INSERT INTO step_definitions(
                version_id, ordinal, step_id, shell_dialect, source_start, source_end,
                execution_text, execution_sha256
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                version_id,
                step.ordinal,
                step.step_id,
                step.shell_dialect.as_str(),
                step.source_span.start,
                step.source_span.end,
                step.execution_text.as_bytes(),
                step.execution_sha256,
            ],
        )?;
    }
    for (ordinal, finding) in findings.iter().enumerate() {
        connection.execute(
            "INSERT INTO validation_findings(
                version_id, ordinal, code, severity, source_start, source_end, message
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                version_id,
                ordinal,
                finding.code,
                severity_str(finding.severity),
                finding.source_span.map(|span| span.start),
                finding.source_span.map(|span| span.end),
                finding.message,
            ],
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn load_version(connection: &Connection, id: &str) -> Result<VersionSnapshot, RepositoryError> {
    let stored = connection
        .query_row(
            "SELECT id, runbook_id, parent_version_id, source, source_sha256, parser_version,
                    author_kind, author_client_id, author_display_name, revision_explanation,
                    suggested_initial_cwd, created_at, valid, execution_eligible
             FROM runbook_versions WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, bool>(12)?,
                    row.get::<_, bool>(13)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| not_found("version", id))?;
    let source = String::from_utf8(stored.3)
        .map_err(|_| RepositoryError::CorruptData(format!("version '{id}' source is not UTF-8")))?;
    let author_kind = parse_author_kind(&stored.6)?;
    let mut steps_statement = connection.prepare(
        "SELECT step_id, ordinal, shell_dialect, source_start, source_end,
                execution_text, execution_sha256
         FROM step_definitions WHERE version_id = ?1 ORDER BY ordinal",
    )?;
    let steps = steps_statement
        .query_map([id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, u32>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, usize>(3)?,
                row.get::<_, usize>(4)?,
                row.get::<_, Vec<u8>>(5)?,
                row.get::<_, String>(6)?,
            ))
        })?
        .map(|row| {
            let row = row?;
            Ok(StepDefinition {
                step_id: row.0,
                ordinal: row.1,
                shell_dialect: parse_shell(&row.2),
                source_span: SourceSpan {
                    start: row.3,
                    end: row.4,
                },
                execution_text: String::from_utf8(row.5).map_err(|_| {
                    RepositoryError::CorruptData(format!(
                        "version '{id}' execution text is not UTF-8"
                    ))
                })?,
                execution_sha256: row.6,
            })
        })
        .collect::<Result<Vec<_>, RepositoryError>>()?;
    let mut findings_statement = connection.prepare(
        "SELECT code, severity, source_start, source_end, message
         FROM validation_findings WHERE version_id = ?1 ORDER BY ordinal",
    )?;
    let findings = findings_statement
        .query_map([id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<usize>>(2)?,
                row.get::<_, Option<usize>>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?
        .map(|row| {
            let row = row?;
            let source_span = match (row.2, row.3) {
                (Some(start), Some(end)) => Some(SourceSpan { start, end }),
                (None, None) => None,
                _ => {
                    return Err(RepositoryError::CorruptData(format!(
                        "version '{id}' has an incomplete finding span"
                    )));
                }
            };
            Ok(ValidationFinding {
                code: row.0,
                severity: parse_severity(&row.1)?,
                source_span,
                message: row.4,
            })
        })
        .collect::<Result<Vec<_>, RepositoryError>>()?;
    Ok(VersionSnapshot {
        id: stored.0,
        runbook_id: stored.1,
        parent_version_id: stored.2,
        source,
        source_sha256: stored.4,
        parser_version: stored.5,
        author: AuthorMetadata {
            kind: author_kind,
            client_id: stored.7,
            display_name: stored.8,
        },
        revision_explanation: stored.9,
        suggested_initial_cwd: stored.10,
        created_at: stored.11,
        valid: stored.12,
        execution_eligible: stored.13,
        steps,
        findings,
    })
}

fn ensure_session_scope(
    connection: &Connection,
    project_id: &str,
    session_id: &str,
) -> Result<(), RepositoryError> {
    let actual: Option<String> = connection
        .query_row(
            "SELECT project_id FROM sessions WHERE id = ?1",
            [session_id],
            |row| row.get(0),
        )
        .optional()?;
    match actual {
        None => Err(not_found("session", session_id)),
        Some(actual) if actual != project_id => Err(RepositoryError::ScopeMismatch(format!(
            "session '{session_id}' does not belong to project '{project_id}'"
        ))),
        Some(_) => Ok(()),
    }
}

fn runbook_head_in_scope(
    connection: &Connection,
    session_id: &str,
    runbook_id: &str,
) -> Result<Option<String>, RepositoryError> {
    let stored: Option<(String, Option<String>)> = connection
        .query_row(
            "SELECT session_id, head_version_id FROM runbooks WHERE id = ?1",
            [runbook_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match stored {
        None => Err(not_found("runbook", runbook_id)),
        Some((actual, _)) if actual != session_id => Err(RepositoryError::ScopeMismatch(format!(
            "runbook '{runbook_id}' does not belong to session '{session_id}'"
        ))),
        Some((_, head)) => Ok(head),
    }
}

fn ensure_exists(
    connection: &Connection,
    table: &'static str,
    id: &str,
    entity: &'static str,
) -> Result<(), RepositoryError> {
    let sql = match table {
        "projects" => "SELECT 1 FROM projects WHERE id = ?1",
        "runbook_versions" => "SELECT 1 FROM runbook_versions WHERE id = ?1",
        _ => unreachable!("internal table allowlist"),
    };
    if connection
        .query_row(sql, [id], |_| Ok(()))
        .optional()?
        .is_some()
    {
        Ok(())
    } else {
        Err(not_found(entity, id))
    }
}

fn utc_now(connection: &Connection) -> Result<String, RepositoryError> {
    Ok(
        connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
            row.get(0)
        })?,
    )
}

fn author_kind_str(kind: &AuthorKind) -> &'static str {
    match kind {
        AuthorKind::Agent => "agent",
        AuthorKind::Operator => "operator",
        AuthorKind::Import => "import",
    }
}

fn parse_author_kind(value: &str) -> Result<AuthorKind, RepositoryError> {
    match value {
        "agent" => Ok(AuthorKind::Agent),
        "operator" => Ok(AuthorKind::Operator),
        "import" => Ok(AuthorKind::Import),
        _ => Err(RepositoryError::CorruptData(format!(
            "unknown author kind '{value}'"
        ))),
    }
}

fn severity_str(severity: FindingSeverity) -> &'static str {
    match severity {
        FindingSeverity::Error => "error",
        FindingSeverity::Warning => "warning",
    }
}

fn parse_severity(value: &str) -> Result<FindingSeverity, RepositoryError> {
    match value {
        "error" => Ok(FindingSeverity::Error),
        "warning" => Ok(FindingSeverity::Warning),
        _ => Err(RepositoryError::CorruptData(format!(
            "unknown finding severity '{value}'"
        ))),
    }
}

fn parse_shell(value: &str) -> ShellDialect {
    match value {
        "bash" => ShellDialect::Bash,
        other => ShellDialect::Other(other.into()),
    }
}

fn new_id() -> String {
    Uuid::new_v4().to_string()
}

fn not_found(entity: &'static str, id: &str) -> RepositoryError {
    RepositoryError::NotFound {
        entity,
        id: id.into(),
    }
}
