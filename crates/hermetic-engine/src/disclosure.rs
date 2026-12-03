#![allow(clippy::missing_errors_doc)]

use std::collections::HashSet;
use std::ffi::CString;
use std::fmt;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use hermetic_core::model::ParseLimits;
use hermetic_core::parser::parse_runbook;

use crate::{CaptureLimits, EncryptedCaptureStore, EnvironmentService, SecretStore, masked_view};

const MAX_DISCLOSURE_BYTES: usize = 6 * 1024 * 1024;
const EXPORT_FORMAT_VERSION: u32 = 1;
const TRANSCRIPT_MARKER: &str = "\n<!-- hermetic:transcript -->\n";

fn check_attempt_output_limit(bytes: u64, limit: u64) -> Result<(), ResultError> {
    if bytes > limit {
        return Err(ResultError::Invalid(format!(
            "selected attempt output exceeds the application’s {} MiB disclosure limit",
            limit / (1024 * 1024)
        )));
    }
    Ok(())
}

#[cfg(test)]
mod result_limit_tests {
    use super::check_attempt_output_limit;

    #[test]
    fn selected_output_uses_exact_configured_bound() {
        let mib = 1024 * 1024;
        assert!(check_attempt_output_limit(mib, mib).is_ok());
        assert!(check_attempt_output_limit(mib + 1, mib).is_err());
        assert!(check_attempt_output_limit(mib + 1, 2 * mib).is_ok());
        assert!(check_attempt_output_limit(4 * mib + 1, 4 * mib).is_err());
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
struct ExportStep {
    id: String,
    shell: String,
    execution_sha256: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
struct ExportVariable {
    name: String,
    secret_backed: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
struct ExportEnvironment {
    name: Option<String>,
    variables: Vec<ExportVariable>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
struct ExportShell {
    path: String,
    version: String,
    flags: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
struct RunExportFrontMatter {
    hermetic_export_version: u32,
    kind: String,
    title: String,
    project: String,
    session: String,
    exported_at: String,
    run_id: String,
    version_id: String,
    origin_source_sha256: String,
    runnable_source_sha256: String,
    runnable_source_bytes: usize,
    parser_version: String,
    capture_state: String,
    suggested_initial_cwd: Option<String>,
    initial_cwd: String,
    host: String,
    shell: ExportShell,
    timeout_ms: Option<u64>,
    environment: ExportEnvironment,
    steps: Vec<ExportStep>,
    limitation: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
struct RunbookExportFrontMatter {
    hermetic_export_version: u32,
    kind: String,
    title: String,
    project: String,
    session: String,
    exported_at: String,
    version_id: String,
    origin_source_sha256: String,
    runnable_source_sha256: String,
    runnable_source_bytes: usize,
    parser_version: String,
    suggested_initial_cwd: Option<String>,
    steps: Vec<ExportStep>,
    limitation: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ImportedRunbookArtifact {
    pub title: String,
    pub markdown: String,
    pub suggested_initial_cwd: Option<String>,
    pub origin_run_id: String,
    pub origin_version_id: String,
}

#[derive(Debug)]
pub enum ResultError {
    Database(rusqlite::Error),
    Io(std::io::Error),
    Capture(crate::CaptureError),
    Environment(crate::EnvironmentError),
    Serialization(serde_json::Error),
    Yaml(serde_yaml::Error),
    Invalid(String),
    NotFoundOrForbidden,
    StalePlan,
}

impl fmt::Display for ResultError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "result database error: {error}"),
            Self::Io(error) => write!(formatter, "result I/O error: {error}"),
            Self::Capture(error) => error.fmt(formatter),
            Self::Environment(error) => error.fmt(formatter),
            Self::Serialization(error) => error.fmt(formatter),
            Self::Yaml(error) => error.fmt(formatter),
            Self::Invalid(message) => formatter.write_str(message),
            Self::NotFoundOrForbidden => {
                formatter.write_str("object was not found or is not authorized")
            }
            Self::StalePlan => {
                formatter.write_str("cleanup dependencies changed; regenerate the preview")
            }
        }
    }
}

impl std::error::Error for ResultError {}
impl From<rusqlite::Error> for ResultError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Database(value)
    }
}
impl From<std::io::Error> for ResultError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
impl From<crate::CaptureError> for ResultError {
    fn from(value: crate::CaptureError) -> Self {
        Self::Capture(value)
    }
}
impl From<crate::EnvironmentError> for ResultError {
    fn from(value: crate::EnvironmentError) -> Self {
        Self::Environment(value)
    }
}
impl From<serde_json::Error> for ResultError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serialization(value)
    }
}
impl From<serde_yaml::Error> for ResultError {
    fn from(value: serde_yaml::Error) -> Self {
        Self::Yaml(value)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct AttemptDisclosureSelection {
    pub attempt_id: String,
    pub relative_byte_start: Option<u64>,
    pub relative_byte_end: Option<u64>,
    pub include_status_summary: bool,
    pub include_manual_intervals: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct DisclosureRequest {
    pub client_id: String,
    pub run_id: String,
    pub selections: Vec<AttemptDisclosureSelection>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct DisclosurePreview {
    pub destination_client_id: String,
    pub destination_display_name: String,
    pub run_id: String,
    pub kind: String,
    pub payload: Value,
    pub payload_sha256: String,
    pub preview_digest: String,
    pub payload_bytes: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct DisclosureRecord {
    pub id: String,
    pub client_id: String,
    pub run_id: String,
    pub kind: String,
    pub payload_sha256: String,
    pub payload_bytes: u64,
    pub revoked: bool,
    pub content_deleted: bool,
    pub created_at: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanupMode {
    OutputOnly,
    FullRecord,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct CleanupItemRequest {
    pub run_id: String,
    pub mode: CleanupMode,
    pub delete_disclosures: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct CleanupRequest {
    pub items: Vec<CleanupItemRequest>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct CleanupItemPreview {
    pub run_id: String,
    pub mode: CleanupMode,
    pub delete_disclosures: bool,
    pub active_protected: bool,
    pub run_revision: u64,
    pub version_id: String,
    pub version_preserved: bool,
    pub transcript_chunks: u64,
    pub transcript_bytes: u64,
    pub disclosure_count: u64,
    pub disclosure_bytes: u64,
    pub secure_reference_count: u64,
    pub keychain_entries_may_be_shared: bool,
    pub external_keychain_entries_deleted: bool,
    pub estimated_reclaimable_bytes: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct CleanupPlan {
    pub items: Vec<CleanupItemPreview>,
    pub estimated_reclaimable_bytes: u64,
    pub plan_digest: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct DeletionJob {
    pub id: String,
    pub plan_digest: String,
    pub state: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct RetentionSettings {
    pub maximum_age_days: Option<u64>,
    pub transcript_soft_limit_bytes: u64,
    pub per_run_warning_bytes: u64,
    pub free_space_warning_bytes: u64,
    pub max_attempt_output_bytes: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct RetentionPressure {
    pub transcript_bytes: u64,
    pub over_soft_limit: bool,
    pub oversized_run_count: u64,
    pub free_space_available_bytes: Option<u64>,
    pub below_free_space_warning: bool,
    pub cleanup_required: bool,
    pub automatic_deletion: bool,
}

pub struct ResultService {
    database: PathBuf,
    capture_root: PathBuf,
    secrets: Arc<dyn SecretStore>,
}

impl ResultService {
    pub fn open(
        database: impl AsRef<Path>,
        capture_root: impl AsRef<Path>,
        secrets: Arc<dyn SecretStore>,
    ) -> Result<Self, ResultError> {
        let service = Self {
            database: database.as_ref().to_path_buf(),
            capture_root: capture_root.as_ref().to_path_buf(),
            secrets,
        };
        let connection = service.connection()?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != 12 {
            return Err(ResultError::Invalid(format!(
                "result service requires schema version 12, found {version}"
            )));
        }
        Ok(service)
    }

    #[allow(clippy::too_many_lines)]
    pub fn preview_disclosure(
        &self,
        request: &DisclosureRequest,
    ) -> Result<DisclosurePreview, ResultError> {
        if request.selections.is_empty() || request.selections.len() > 100 {
            return Err(ResultError::Invalid(
                "select between one and 100 attempts".into(),
            ));
        }
        let connection = self.connection()?;
        let (display_name, project_id, version_id, capture_state): (
            String,
            String,
            String,
            String,
        ) = connection
            .query_row(
                "SELECT c.display_name, p.id, r.version_id, r.capture_state
             FROM mcp_clients c
             JOIN mcp_project_grants g ON g.client_id = c.id
             JOIN projects p ON p.id = g.project_id
             JOIN sessions s ON s.project_id = p.id
             JOIN runbooks rb ON rb.session_id = s.id
             JOIN runbook_versions v ON v.runbook_id = rb.id
             JOIN runs r ON r.version_id = v.id
             WHERE c.id = ?1 AND c.revoked_at IS NULL AND r.id = ?2",
                params![request.client_id, request.run_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?
            .ok_or(ResultError::NotFoundOrForbidden)?;
        let settings = self.retention_settings()?;

        let raw = self.capture_store()?.read_raw_operator(&request.run_id)?;
        let resolved = self.resolved_values(&connection, &request.run_id, false)?;
        let events = terminal_windows(&connection, &request.run_id)?;
        let mut sections = Vec::new();
        let mut ranges = Vec::new();
        for selection in &request.selections {
            let attempt: AttemptRow = connection
                .query_row(
                    "SELECT id, step_id, attempt_number, lifecycle, outcome, reported_status,
                        terminal_sequence_start, terminal_sequence_end, started_at, ended_at
                 FROM step_attempts WHERE id = ?1 AND run_id = ?2",
                    params![selection.attempt_id, request.run_id],
                    AttemptRow::from_row,
                )
                .optional()?
                .ok_or(ResultError::NotFoundOrForbidden)?;
            let (available_start, available_end) =
                attempt_window(&attempt, &events, raw.len() as u64)?;
            let relative_start = selection.relative_byte_start.unwrap_or(0);
            let relative_end = selection
                .relative_byte_end
                .unwrap_or(available_end - available_start);
            if relative_start > relative_end || relative_end > available_end - available_start {
                return Err(ResultError::Invalid(
                    "selected output excerpt is outside the attempt transcript range".into(),
                ));
            }
            let start = available_start + relative_start;
            let end = available_start + relative_end;
            check_attempt_output_limit(end - start, settings.max_attempt_output_bytes)?;
            let start_index = usize::try_from(start)
                .map_err(|_| ResultError::Invalid("selected range is too large".into()))?;
            let end_index = usize::try_from(end)
                .map_err(|_| ResultError::Invalid("selected range is too large".into()))?;
            let readable = sanitize_transcript(&raw[start_index..end_index], resolved.clone());
            let manual_intervals = if selection.include_manual_intervals {
                load_manual_intervals(&connection, &request.run_id, &attempt.id)?
            } else {
                Vec::new()
            };
            sections.push(json!({
                "attempt_id": attempt.id,
                "step_id": attempt.step_id,
                "attempt_number": attempt.attempt_number,
                "transcript": readable,
                "selected_raw_range": {"start": start, "end": end},
                "available_attempt_range": {"start": available_start, "end": available_end},
                "status_summary": selection.include_status_summary.then(|| json!({
                    "lifecycle": attempt.lifecycle, "outcome": attempt.outcome,
                    "reported_status": attempt.reported_status,
                    "started_at": attempt.started_at, "ended_at": attempt.ended_at,
                })),
                "manual_intervals": manual_intervals,
                "complete": attempt.lifecycle == "ended" && end == available_end,
                "observation_caveat": "terminal bytes are ordered observations; causal ownership of background output is not guaranteed",
            }));
            ranges.push(json!({"attempt_id": selection.attempt_id, "step_id": attempt.step_id, "start": start, "end": end}));
        }
        let payload = json!({
            "schema": "hermetic-disclosure-1",
            "run_id": request.run_id,
            "version_id": version_id,
            "capture_state": capture_state,
            "destination_client_id": request.client_id,
            "attempts": sections,
            "caveats": [
                "fixed operator-approved snapshot; later output, retries, and notes are not included",
                "known secret values are masked best effort; transformed or encoded secrets may remain",
            ],
        });
        let bytes = serde_json::to_vec(&payload)?;
        if bytes.len() > MAX_DISCLOSURE_BYTES {
            return Err(ResultError::Invalid(
                "disclosure snapshot exceeds six MiB".into(),
            ));
        }
        let payload_sha256 = hex_sha256(&bytes);
        let preview_digest = hex_sha256(&serde_json::to_vec(&json!({
            "request": request, "payload_sha256": payload_sha256, "ranges": ranges,
            "max_attempt_output_bytes": settings.max_attempt_output_bytes,
            "project_id": project_id,
        }))?);
        Ok(DisclosurePreview {
            destination_client_id: request.client_id.clone(),
            destination_display_name: display_name,
            run_id: request.run_id.clone(),
            kind: if request.selections.len() == 1 {
                "step".into()
            } else {
                "bundle".into()
            },
            payload,
            payload_sha256,
            preview_digest,
            payload_bytes: bytes.len() as u64,
        })
    }

    pub fn release_disclosure(
        &self,
        request: &DisclosureRequest,
        expected_digest: &str,
    ) -> Result<DisclosureRecord, ResultError> {
        let preview = self.preview_disclosure(request)?;
        if preview.preview_digest != expected_digest {
            return Err(ResultError::Invalid(
                "disclosure preview is stale; preview again".into(),
            ));
        }
        let payload_json = serde_json::to_string(&preview.payload)?;
        let mut connection = self.connection()?;
        let project_id: String = connection.query_row(
            "SELECT p.id FROM runs r JOIN runbook_versions v ON v.id = r.version_id JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id JOIN projects p ON p.id = s.project_id WHERE r.id = ?1",
            [&request.run_id], |row| row.get(0))?;
        let version_id: String = connection.query_row(
            "SELECT version_id FROM runs WHERE id = ?1",
            [&request.run_id],
            |row| row.get(0),
        )?;
        let id = Uuid::new_v4().to_string();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO result_disclosures(id, client_id, project_id, run_id, version_id, kind, payload_json, payload_sha256, preview_digest, payload_bytes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![id, request.client_id, project_id, request.run_id, version_id, preview.kind, payload_json, preview.payload_sha256, preview.preview_digest, preview.payload_bytes],
        )?;
        for (ordinal, selection) in request.selections.iter().enumerate() {
            let range = preview.payload["attempts"][ordinal]["selected_raw_range"].clone();
            let step_id = preview.payload["attempts"][ordinal]["step_id"]
                .as_str()
                .unwrap_or_default();
            transaction.execute(
                "INSERT INTO result_disclosure_ranges(disclosure_id, ordinal, attempt_id, step_id, byte_start, byte_end) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, ordinal as u64, selection.attempt_id, step_id, range["start"].as_u64(), range["end"].as_u64()],
            )?;
        }
        transaction.commit()?;
        self.get_disclosure(&id)
    }

    pub fn revoke_disclosure(&self, disclosure_id: &str) -> Result<(), ResultError> {
        let changed = self.connection()?.execute(
            "UPDATE result_disclosures SET revoked_at = COALESCE(revoked_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) WHERE id = ?1",
            [disclosure_id],
        )?;
        if changed == 0 {
            return Err(ResultError::NotFoundOrForbidden);
        }
        Ok(())
    }

    pub fn get_disclosure(&self, disclosure_id: &str) -> Result<DisclosureRecord, ResultError> {
        self.connection()?.query_row(
            "SELECT id, client_id, run_id, kind, payload_sha256, payload_bytes, revoked_at IS NOT NULL, content_deleted_at IS NOT NULL, created_at FROM result_disclosures WHERE id = ?1",
            [disclosure_id], |row| Ok(DisclosureRecord { id: row.get(0)?, client_id: row.get(1)?, run_id: row.get(2)?, kind: row.get(3)?, payload_sha256: row.get(4)?, payload_bytes: row.get(5)?, revoked: row.get(6)?, content_deleted: row.get(7)?, created_at: row.get(8)? }),
        ).optional()?.ok_or(ResultError::NotFoundOrForbidden)
    }

    pub fn list_disclosures(&self, run_id: &str) -> Result<Vec<DisclosureRecord>, ResultError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, client_id, run_id, kind, payload_sha256, payload_bytes,
                    revoked_at IS NOT NULL, content_deleted_at IS NOT NULL, created_at
             FROM result_disclosures WHERE run_id = ?1 ORDER BY created_at, id",
        )?;
        Ok(statement
            .query_map([run_id], |row| {
                Ok(DisclosureRecord {
                    id: row.get(0)?,
                    client_id: row.get(1)?,
                    run_id: row.get(2)?,
                    kind: row.get(3)?,
                    payload_sha256: row.get(4)?,
                    payload_bytes: row.get(5)?,
                    revoked: row.get(6)?,
                    content_deleted: row.get(7)?,
                    created_at: row.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?)
    }

    #[allow(clippy::too_many_lines)]
    pub fn preview_markdown_export(&self, run_id: &str) -> Result<String, ResultError> {
        let connection = self.connection()?;
        let metadata = connection
            .query_row(
            "SELECT r.version_id, v.source, r.capture_state, rb.title, p.name, s.title,
                    v.source_sha256, v.parser_version, v.suggested_initial_cwd, r.environment_revision_id,
                    e.name, r.host_id, r.shell_path, r.shell_version, r.shell_flags_json,
                    r.initial_cwd, r.timeout_ms,
                    COALESCE((SELECT MAX(tc.created_at) FROM transcript_chunks tc
                              WHERE tc.run_id = r.id), r.created_at)
             FROM runs r
             JOIN runbook_versions v ON v.id = r.version_id
             JOIN runbooks rb ON rb.id = v.runbook_id
             JOIN sessions s ON s.id = rb.session_id
             JOIN projects p ON p.id = s.project_id
             LEFT JOIN environment_revisions er ON er.id = r.environment_revision_id
             LEFT JOIN environments e ON e.id = er.environment_id
             WHERE r.id = ?1",
                [run_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Vec<u8>>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                    row.get::<_, String>(13)?,
                    row.get::<_, String>(14)?,
                    row.get::<_, String>(15)?,
                    row.get::<_, Option<u64>>(16)?,
                    row.get::<_, String>(17)?,
                    ))
                },
            )
            .optional()?
            .ok_or(ResultError::NotFoundOrForbidden)?;
        let (
            version_id,
            source,
            capture_state,
            title,
            project,
            session,
            origin_source_sha256,
            parser_version,
            suggested_initial_cwd,
            environment_revision_id,
            environment_name,
            host,
            shell_path,
            shell_version,
            shell_flags_json,
            initial_cwd,
            timeout_ms,
            exported_at,
        ) = metadata;
        let raw = self.capture_store()?.read_raw_operator(run_id)?;
        let all_values = self.resolved_values(&connection, run_id, true)?;
        let sanitized = sanitize_transcript(&raw, all_values.clone());
        let source = neutralize_terminal(&masked_view(&[&source], all_values));
        let parsed_source = parse_runbook(source.as_bytes(), ParseLimits::default())
            .map_err(|error| ResultError::Invalid(format!("export source is invalid: {error}")))?;
        let steps = parsed_source
            .steps
            .iter()
            .map(|step| ExportStep {
                id: step.step_id.clone(),
                shell: step.shell_dialect.as_str().into(),
                execution_sha256: step.execution_sha256.clone(),
            })
            .collect();
        let mut variables_statement = connection.prepare(
            "SELECT name, secret_backed FROM environment_entry_index
             WHERE revision_id = ?1 ORDER BY name",
        )?;
        let variables = variables_statement
            .query_map([environment_revision_id], |row| {
                Ok(ExportVariable {
                    name: row.get(0)?,
                    secret_backed: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let front_matter = RunExportFrontMatter {
            hermetic_export_version: EXPORT_FORMAT_VERSION,
            kind: "hermetic_run".into(),
            title,
            project,
            session,
            exported_at,
            run_id: run_id.into(),
            version_id,
            origin_source_sha256,
            runnable_source_sha256: hex_sha256(source.as_bytes()),
            runnable_source_bytes: source.len(),
            parser_version,
            capture_state,
            suggested_initial_cwd,
            initial_cwd,
            host,
            shell: ExportShell {
                path: shell_path,
                version: shell_version,
                flags: serde_json::from_str(&shell_flags_json)?,
            },
            timeout_ms,
            environment: ExportEnvironment {
                name: environment_name,
                variables,
            },
            steps,
            limitation: "known configured values are masked best effort; transformed or encoded values may remain".into(),
        };
        let yaml = serde_yaml::to_string(&front_matter)?;
        let fence = safe_fence(&sanitized);
        Ok(format!(
            "---\n{yaml}---\n{source}{TRANSCRIPT_MARKER}## Sanitized terminal transcript\n\n{fence}text\n{sanitized}\n{fence}\n"
        ))
    }

    pub fn write_markdown_export(
        &self,
        run_id: &str,
        path: impl AsRef<Path>,
        expected_sha256: &str,
    ) -> Result<u64, ResultError> {
        let preview = self.preview_markdown_export(run_id)?;
        if hex_sha256(preview.as_bytes()) != expected_sha256 {
            return Err(ResultError::Invalid(
                "export preview changed; preview again".into(),
            ));
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    ResultError::Invalid("refusing to overwrite an existing export".into())
                } else {
                    error.into()
                }
            })?;
        file.write_all(preview.as_bytes())?;
        file.sync_all()?;
        Ok(preview.len() as u64)
    }

    pub fn preview_runbook_export(&self, version_id: &str) -> Result<String, ResultError> {
        let connection = self.connection()?;
        let (
            source,
            title,
            project,
            session,
            origin_source_sha256,
            parser_version,
            suggested_initial_cwd,
            created_at,
        ): (
            Vec<u8>,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            String,
        ) = connection
            .query_row(
                "SELECT v.source, rb.title, p.name, s.title, v.source_sha256,
                        v.parser_version, v.suggested_initial_cwd, v.created_at
                 FROM runbook_versions v
                 JOIN runbooks rb ON rb.id = v.runbook_id
                 JOIN sessions s ON s.id = rb.session_id
                 JOIN projects p ON p.id = s.project_id
                 WHERE v.id = ?1",
                [version_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                    ))
                },
            )
            .optional()?
            .ok_or(ResultError::NotFoundOrForbidden)?;
        let source = String::from_utf8(source)
            .map_err(|_| ResultError::Invalid("runbook source is not valid UTF-8".into()))?;
        let parsed = parse_runbook(source.as_bytes(), ParseLimits::default())
            .map_err(|error| ResultError::Invalid(format!("export source is invalid: {error}")))?;
        let steps = export_steps(&parsed);
        let metadata = RunbookExportFrontMatter {
            hermetic_export_version: EXPORT_FORMAT_VERSION,
            kind: "hermetic_runbook".into(),
            title,
            project,
            session,
            exported_at: created_at,
            version_id: version_id.into(),
            origin_source_sha256,
            runnable_source_sha256: hex_sha256(source.as_bytes()),
            runnable_source_bytes: source.len(),
            parser_version,
            suggested_initial_cwd,
            steps,
            limitation: "runbook source may contain sensitive literals; inspect before committing to revision control".into(),
        };
        let yaml = serde_yaml::to_string(&metadata)?;
        Ok(format!("---\n{yaml}---\n{source}"))
    }

    pub fn write_runbook_export(
        &self,
        version_id: &str,
        path: impl AsRef<Path>,
        expected_sha256: &str,
    ) -> Result<u64, ResultError> {
        let preview = self.preview_runbook_export(version_id)?;
        if hex_sha256(preview.as_bytes()) != expected_sha256 {
            return Err(ResultError::Invalid(
                "runbook export preview changed; preview again".into(),
            ));
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    ResultError::Invalid("refusing to overwrite an existing export".into())
                } else {
                    error.into()
                }
            })?;
        file.write_all(preview.as_bytes())?;
        file.sync_all()?;
        Ok(preview.len() as u64)
    }

    pub fn retention_settings(&self) -> Result<RetentionSettings, ResultError> {
        self.connection()?.query_row(
            "SELECT maximum_age_days, transcript_soft_limit_bytes, per_run_warning_bytes, free_space_warning_bytes, max_attempt_output_bytes FROM retention_settings WHERE singleton = 1",
            [], |row| Ok(RetentionSettings { maximum_age_days: row.get(0)?, transcript_soft_limit_bytes: row.get(1)?, per_run_warning_bytes: row.get(2)?, free_space_warning_bytes: row.get(3)?, max_attempt_output_bytes: row.get(4)? }),
        ).map_err(Into::into)
    }

    pub fn update_retention_settings(
        &self,
        settings: &RetentionSettings,
    ) -> Result<(), ResultError> {
        if matches!(settings.maximum_age_days, Some(0))
            || settings.transcript_soft_limit_bytes == 0
            || settings.per_run_warning_bytes == 0
            || settings.free_space_warning_bytes == 0
            || !(1024 * 1024..=4 * 1024 * 1024).contains(&settings.max_attempt_output_bytes)
            || !settings
                .max_attempt_output_bytes
                .is_multiple_of(1024 * 1024)
        {
            return Err(ResultError::Invalid(
                "retention limits must be nonzero and disclosure output must be 1–4 MiB".into(),
            ));
        }
        self.connection()?.execute(
            "UPDATE retention_settings SET maximum_age_days = ?1, transcript_soft_limit_bytes = ?2, per_run_warning_bytes = ?3, free_space_warning_bytes = ?4, max_attempt_output_bytes = ?5, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE singleton = 1",
            params![settings.maximum_age_days, settings.transcript_soft_limit_bytes, settings.per_run_warning_bytes, settings.free_space_warning_bytes, settings.max_attempt_output_bytes],
        )?;
        Ok(())
    }

    pub fn retention_pressure(&self) -> Result<RetentionPressure, ResultError> {
        let settings = self.retention_settings()?;
        let connection = self.connection()?;
        let transcript_bytes: u64 = connection.query_row(
            "SELECT COALESCE(SUM(plaintext_bytes), 0) FROM transcript_chunks",
            [],
            |row| row.get(0),
        )?;
        let oversized_run_count: u64 = connection.query_row(
            "SELECT count(*) FROM (SELECT run_id FROM transcript_chunks GROUP BY run_id HAVING SUM(plaintext_bytes) > ?1)",
            [settings.per_run_warning_bytes], |row| row.get(0))?;
        let aged: u64 = match settings.maximum_age_days {
            Some(days) => connection.query_row(
                "SELECT count(*) FROM runs WHERE created_at < datetime('now', ?1)",
                [format!("-{days} days")],
                |row| row.get(0),
            )?,
            None => 0,
        };
        let free_space_available_bytes = available_space(&self.capture_root);
        let below_free_space_warning = free_space_available_bytes
            .is_some_and(|available| available < settings.free_space_warning_bytes);
        Ok(RetentionPressure {
            transcript_bytes,
            over_soft_limit: transcript_bytes > settings.transcript_soft_limit_bytes,
            oversized_run_count,
            free_space_available_bytes,
            below_free_space_warning,
            cleanup_required: transcript_bytes > settings.transcript_soft_limit_bytes
                || oversized_run_count > 0
                || aged > 0
                || below_free_space_warning,
            automatic_deletion: false,
        })
    }

    pub fn plan_cleanup(&self, request: &CleanupRequest) -> Result<CleanupPlan, ResultError> {
        if request.items.is_empty() || request.items.len() > 100 {
            return Err(ResultError::Invalid(
                "select between one and 100 cleanup items".into(),
            ));
        }
        let unique: HashSet<_> = request
            .items
            .iter()
            .map(|item| item.run_id.as_str())
            .collect();
        if unique.len() != request.items.len() {
            return Err(ResultError::Invalid(
                "a cleanup plan cannot contain the same run more than once".into(),
            ));
        }
        let connection = self.connection()?;
        let mut previews = Vec::new();
        for item in &request.items {
            let (lifecycle, revision, version_id): (String, u64, String) = connection
                .query_row(
                    "SELECT lifecycle, revision, version_id FROM runs WHERE id = ?1",
                    [&item.run_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()?
                .ok_or(ResultError::NotFoundOrForbidden)?;
            let (chunks, transcript_bytes): (u64, u64) = connection.query_row(
                "SELECT count(*), COALESCE(SUM(plaintext_bytes), 0) FROM transcript_chunks WHERE run_id = ?1", [&item.run_id],
                |row| Ok((row.get(0)?, row.get(1)?)))?;
            let (disclosure_count, disclosure_bytes): (u64, u64) = connection.query_row(
                "SELECT count(*), COALESCE(SUM(payload_bytes), 0) FROM result_disclosures WHERE run_id = ?1 AND content_deleted_at IS NULL", [&item.run_id],
                |row| Ok((row.get(0)?, row.get(1)?)))?;
            let secure_reference_count: u64 = connection.query_row(
                "SELECT count(*) FROM environment_entry_index i JOIN runs r ON r.environment_revision_id = i.revision_id WHERE r.id = ?1 AND i.secret_backed = 1",
                [&item.run_id], |row| row.get(0))?;
            let active = matches!(
                lifecycle.as_str(),
                "created" | "starting" | "active" | "finishing"
            );
            let estimated = transcript_bytes
                + if item.delete_disclosures {
                    disclosure_bytes
                } else {
                    0
                };
            previews.push(CleanupItemPreview {
                run_id: item.run_id.clone(),
                mode: item.mode,
                delete_disclosures: item.delete_disclosures,
                active_protected: active,
                run_revision: revision,
                version_id,
                version_preserved: true,
                transcript_chunks: chunks,
                transcript_bytes,
                disclosure_count,
                disclosure_bytes,
                secure_reference_count,
                keychain_entries_may_be_shared: secure_reference_count > 0,
                external_keychain_entries_deleted: false,
                estimated_reclaimable_bytes: estimated,
            });
        }
        let estimated_reclaimable_bytes = previews
            .iter()
            .map(|item| item.estimated_reclaimable_bytes)
            .sum();
        let plan_digest = hex_sha256(&serde_json::to_vec(
            &json!({"items": previews, "estimated_reclaimable_bytes": estimated_reclaimable_bytes}),
        )?);
        Ok(CleanupPlan {
            items: previews,
            estimated_reclaimable_bytes,
            plan_digest,
        })
    }

    pub fn confirm_cleanup(
        &self,
        request: &CleanupRequest,
        expected_digest: &str,
    ) -> Result<DeletionJob, ResultError> {
        let plan = self.plan_cleanup(request)?;
        if plan.plan_digest != expected_digest {
            return Err(ResultError::StalePlan);
        }
        if plan.items.iter().any(|item| item.active_protected) {
            return Err(ResultError::Invalid(
                "active and prepared runs are protected from cleanup".into(),
            ));
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = Uuid::new_v4().to_string();
        transaction.execute(
            "INSERT INTO deletion_jobs(id, plan_digest, plan_json, state, created_at) VALUES (?1, ?2, ?3, 'confirmed', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![id, plan.plan_digest, serde_json::to_string(&plan)?],
        )?;
        for (ordinal, item) in request.items.iter().enumerate() {
            transaction.execute(
                "INSERT INTO deletion_job_items(job_id, ordinal, run_id, mode, delete_disclosures, state) VALUES (?1, ?2, ?3, ?4, ?5, 'pending')",
                params![id, ordinal as u64, item.run_id, cleanup_mode(item.mode), item.delete_disclosures],
            )?;
        }
        transaction.commit()?;
        self.resume_job(&id)
    }

    pub fn resume_confirmed_jobs(&self) -> Result<Vec<DeletionJob>, ResultError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare("SELECT id FROM deletion_jobs WHERE state IN ('confirmed', 'running', 'partial_failure') ORDER BY created_at")?;
        let ids = statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        drop(statement);
        ids.iter().map(|id| self.resume_job(id)).collect()
    }

    fn resume_job(&self, job_id: &str) -> Result<DeletionJob, ResultError> {
        let connection = self.connection()?;
        connection.execute("UPDATE deletion_jobs SET state = 'running', error = NULL, completed_at = NULL WHERE id = ?1 AND state IN ('confirmed', 'running', 'partial_failure')", [job_id])?;
        let mut statement = connection.prepare("SELECT ordinal, run_id, mode, delete_disclosures FROM deletion_job_items WHERE job_id = ?1 AND state != 'completed' ORDER BY ordinal")?;
        let items = statement
            .query_map([job_id], |row| {
                Ok((
                    row.get::<_, u64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, bool>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(statement);
        let mut errors = Vec::new();
        for (ordinal, run_id, mode, delete_disclosures) in items {
            match self.delete_item(&run_id, &mode, delete_disclosures) {
                Ok(()) => {
                    connection.execute("UPDATE deletion_job_items SET state = 'completed', error = NULL WHERE job_id = ?1 AND ordinal = ?2", params![job_id, ordinal])?;
                }
                Err(error) => {
                    let message = error.to_string();
                    connection.execute("UPDATE deletion_job_items SET state = 'failed', error = ?1 WHERE job_id = ?2 AND ordinal = ?3", params![message, job_id, ordinal])?;
                    errors.push(message);
                }
            }
        }
        let (state, error) = if errors.is_empty() {
            ("completed", None)
        } else {
            ("partial_failure", Some(errors.join("; ")))
        };
        connection.execute("UPDATE deletion_jobs SET state = ?1, error = ?2, completed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?3", params![state, error, job_id])?;
        self.get_job(job_id)
    }

    pub fn get_job(&self, job_id: &str) -> Result<DeletionJob, ResultError> {
        self.connection()?
            .query_row(
                "SELECT id, plan_digest, state, error FROM deletion_jobs WHERE id = ?1",
                [job_id],
                |row| {
                    Ok(DeletionJob {
                        id: row.get(0)?,
                        plan_digest: row.get(1)?,
                        state: row.get(2)?,
                        error: row.get(3)?,
                    })
                },
            )
            .optional()?
            .ok_or(ResultError::NotFoundOrForbidden)
    }

    pub fn jobs_for_plan(&self, plan_digest: &str) -> Result<Vec<DeletionJob>, ResultError> {
        if plan_digest.len() != 64 || !plan_digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(ResultError::Invalid("invalid cleanup plan digest".into()));
        }
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, plan_digest, state, error FROM deletion_jobs WHERE plan_digest = ?1 ORDER BY created_at DESC, id DESC LIMIT 20",
        )?;
        Ok(statement
            .query_map([plan_digest], |row| {
                Ok(DeletionJob {
                    id: row.get(0)?,
                    plan_digest: row.get(1)?,
                    state: row.get(2)?,
                    error: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?)
    }

    fn delete_item(
        &self,
        run_id: &str,
        mode: &str,
        delete_disclosures: bool,
    ) -> Result<(), ResultError> {
        let connection = self.connection()?;
        let lifecycle: Option<String> = connection
            .query_row(
                "SELECT lifecycle FROM runs WHERE id = ?1",
                [run_id],
                |row| row.get(0),
            )
            .optional()?;
        if lifecycle
            .as_deref()
            .is_some_and(|value| matches!(value, "created" | "starting" | "active" | "finishing"))
        {
            return Err(ResultError::Invalid(
                "run became active after confirmation".into(),
            ));
        }
        let mut statement =
            connection.prepare("SELECT relative_path FROM transcript_chunks WHERE run_id = ?1")?;
        let paths = statement
            .query_map([run_id], |row| row.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        drop(statement);
        for relative in paths {
            let path = checked_capture_path(&self.capture_root, &relative)?;
            match fs::remove_file(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if delete_disclosures {
            transaction.execute("UPDATE result_disclosures SET payload_json = NULL, content_deleted_at = COALESCE(content_deleted_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) WHERE run_id = ?1 AND content_deleted_at IS NULL", [run_id])?;
        }
        transaction.execute("DELETE FROM transcript_resizes WHERE run_id = ?1", [run_id])?;
        transaction.execute("DELETE FROM transcript_chunks WHERE run_id = ?1", [run_id])?;
        transaction.execute("DELETE FROM run_capture_keys WHERE run_id = ?1", [run_id])?;
        if mode == "full_record" && lifecycle.is_some() {
            transaction.execute("DELETE FROM manual_intervals WHERE run_id = ?1", [run_id])?;
            transaction.execute("DELETE FROM run_events WHERE run_id = ?1", [run_id])?;
            transaction.execute("DELETE FROM step_attempts WHERE run_id = ?1", [run_id])?;
            transaction.execute("DELETE FROM approvals WHERE run_id = ?1", [run_id])?;
            transaction.execute("DELETE FROM run_annotations WHERE run_id = ?1", [run_id])?;
            transaction.execute("DELETE FROM runs WHERE id = ?1", [run_id])?;
        } else if lifecycle.is_some() {
            transaction.execute("UPDATE runs SET capture_state = 'incomplete', advancement = 'paused_storage', revision = revision + 1 WHERE id = ?1", [run_id])?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn capture_store(&self) -> Result<EncryptedCaptureStore, ResultError> {
        Ok(EncryptedCaptureStore::open(
            &self.database,
            &self.capture_root,
            Arc::clone(&self.secrets),
            CaptureLimits::default(),
        )?)
    }

    fn resolved_values(
        &self,
        connection: &Connection,
        run_id: &str,
        include_literals: bool,
    ) -> Result<Vec<Vec<u8>>, ResultError> {
        let revision_id: String = connection.query_row(
            "SELECT environment_revision_id FROM runs WHERE id = ?1",
            [run_id],
            |row| row.get(0),
        )?;
        if revision_id == "synthetic-stage-03" {
            return Ok(Vec::new());
        }
        let environments = EnvironmentService::open(&self.database, Arc::clone(&self.secrets))?;
        let resolved = environments.resolve_once(&revision_id)?;
        Ok(if include_literals {
            environments
                .export_masking_values(&revision_id)?
                .iter()
                .map(|value| value.to_vec())
                .collect()
        } else {
            resolved
                .masking_values
                .iter()
                .map(|value| value.to_vec())
                .collect()
        })
    }

    fn connection(&self) -> Result<Connection, ResultError> {
        let connection = Connection::open(&self.database)?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        Ok(connection)
    }
}

#[allow(clippy::too_many_lines)]
pub fn parse_runbook_export(content: &str) -> Result<ImportedRunbookArtifact, ResultError> {
    if content.len() > 4 * 1024 * 1024 {
        return Err(ResultError::Invalid(
            "runbook import exceeds the 4 MiB artifact limit".into(),
        ));
    }
    let remainder = content
        .strip_prefix("---\n")
        .ok_or_else(|| ResultError::Invalid("runbook import requires YAML front matter".into()))?;
    let (yaml, body) = remainder.split_once("\n---\n").ok_or_else(|| {
        ResultError::Invalid("runbook import has unterminated YAML front matter".into())
    })?;
    let value: serde_yaml::Value = serde_yaml::from_str(yaml)?;
    let kind = value
        .get("kind")
        .and_then(serde_yaml::Value::as_str)
        .ok_or_else(|| ResultError::Invalid("runbook import has no artifact kind".into()))?;
    let (
        version,
        title,
        source_hash,
        source_bytes,
        steps,
        suggested_cwd,
        origin_run,
        origin_version,
        has_evidence,
    ) = match kind {
        "hermetic_run" => {
            let metadata: RunExportFrontMatter = serde_yaml::from_value(value)?;
            (
                metadata.hermetic_export_version,
                metadata.title,
                metadata.runnable_source_sha256,
                metadata.runnable_source_bytes,
                metadata.steps,
                Some(metadata.initial_cwd),
                metadata.run_id,
                metadata.version_id,
                true,
            )
        }
        "hermetic_runbook" => {
            let metadata: RunbookExportFrontMatter = serde_yaml::from_value(value)?;
            (
                metadata.hermetic_export_version,
                metadata.title,
                metadata.runnable_source_sha256,
                metadata.runnable_source_bytes,
                metadata.steps,
                metadata.suggested_initial_cwd,
                "runbook-only-export".into(),
                metadata.version_id,
                false,
            )
        }
        _ => {
            return Err(ResultError::Invalid(
                "unsupported Hermetic runbook export format".into(),
            ));
        }
    };
    if version != EXPORT_FORMAT_VERSION {
        return Err(ResultError::Invalid(
            "unsupported Hermetic runbook export format".into(),
        ));
    }
    if title.trim().is_empty() || title.len() > 512 {
        return Err(ResultError::Invalid(
            "imported runbook title must be 1–512 bytes".into(),
        ));
    }
    if body.len() < source_bytes || !body.is_char_boundary(source_bytes) {
        return Err(ResultError::Invalid(
            "imported runnable source length is invalid".into(),
        ));
    }
    let (source, evidence) = body.split_at(source_bytes);
    if (has_evidence && !evidence.starts_with(TRANSCRIPT_MARKER))
        || (!has_evidence && !evidence.is_empty())
    {
        return Err(ResultError::Invalid(
            "runbook import is missing its transcript boundary".into(),
        ));
    }
    if hex_sha256(source.as_bytes()) != source_hash {
        return Err(ResultError::Invalid(
            "imported runnable source does not match its front matter hash".into(),
        ));
    }
    let parsed = parse_runbook(source.as_bytes(), ParseLimits::default())
        .map_err(|error| ResultError::Invalid(format!("imported runbook is invalid: {error}")))?;
    let parsed_steps = parsed
        .steps
        .iter()
        .map(|step| ExportStep {
            id: step.step_id.clone(),
            shell: step.shell_dialect.as_str().into(),
            execution_sha256: step.execution_sha256.clone(),
        })
        .collect::<Vec<_>>();
    if parsed_steps != steps {
        return Err(ResultError::Invalid(
            "imported executable steps do not match the front matter manifest".into(),
        ));
    }
    if !parsed.execution_eligible() {
        return Err(ResultError::Invalid(
            "imported runbook has no valid executable steps".into(),
        ));
    }
    Ok(ImportedRunbookArtifact {
        title,
        markdown: source.into(),
        suggested_initial_cwd: suggested_cwd,
        origin_run_id: origin_run,
        origin_version_id: origin_version,
    })
}

fn export_steps(parsed: &hermetic_core::model::ParsedDocument) -> Vec<ExportStep> {
    parsed
        .steps
        .iter()
        .map(|step| ExportStep {
            id: step.step_id.clone(),
            shell: step.shell_dialect.as_str().into(),
            execution_sha256: step.execution_sha256.clone(),
        })
        .collect()
}

struct AttemptRow {
    id: String,
    step_id: String,
    attempt_number: u64,
    lifecycle: String,
    outcome: Option<String>,
    reported_status: Option<i64>,
    terminal_start: Option<u64>,
    terminal_end: Option<u64>,
    started_at: Option<String>,
    ended_at: Option<String>,
}
impl AttemptRow {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            step_id: row.get(1)?,
            attempt_number: row.get(2)?,
            lifecycle: row.get(3)?,
            outcome: row.get(4)?,
            reported_status: row.get(5)?,
            terminal_start: row.get(6)?,
            terminal_end: row.get(7)?,
            started_at: row.get(8)?,
            ended_at: row.get(9)?,
        })
    }
}

fn terminal_windows(
    connection: &Connection,
    run_id: &str,
) -> Result<Vec<(u64, u64, u64)>, ResultError> {
    let mut statement = connection.prepare("SELECT payload_json FROM run_events WHERE run_id = ?1 AND kind = 'terminal_bytes_observed' ORDER BY sequence")?;
    let payloads = statement
        .query_map([run_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut offset = 0_u64;
    let mut windows = Vec::new();
    for payload in payloads {
        let value: Value = serde_json::from_str(&payload)?;
        let sequence = value["controller_sequence"]
            .as_u64()
            .ok_or_else(|| ResultError::Invalid("terminal observation is corrupt".into()))?;
        let count = value["byte_count"]
            .as_u64()
            .ok_or_else(|| ResultError::Invalid("terminal observation is corrupt".into()))?;
        windows.push((sequence, offset, offset + count));
        offset += count;
    }
    Ok(windows)
}

fn attempt_window(
    attempt: &AttemptRow,
    windows: &[(u64, u64, u64)],
    total: u64,
) -> Result<(u64, u64), ResultError> {
    let start_sequence = attempt
        .terminal_start
        .ok_or_else(|| ResultError::Invalid("attempt has no observed start boundary".into()))?;
    let end_sequence = attempt.terminal_end.unwrap_or(u64::MAX);
    let selected: Vec<_> = windows
        .iter()
        .filter(|(sequence, _, _)| *sequence > start_sequence && *sequence <= end_sequence)
        .collect();
    Ok(
        if let (Some(first), Some(last)) = (selected.first(), selected.last()) {
            (first.1, last.2.min(total))
        } else {
            let offset = windows
                .iter()
                .filter(|(sequence, _, _)| *sequence <= start_sequence)
                .map(|(_, _, end)| *end)
                .max()
                .unwrap_or(0)
                .min(total);
            (offset, offset)
        },
    )
}

fn load_manual_intervals(
    connection: &Connection,
    run_id: &str,
    attempt_id: &str,
) -> Result<Vec<Value>, ResultError> {
    let mut statement = connection.prepare("SELECT id, start_event_sequence, end_event_sequence, created_at FROM manual_intervals WHERE run_id = ?1 AND affected_attempt_id = ?2 ORDER BY start_event_sequence")?;
    Ok(statement.query_map(params![run_id, attempt_id], |row| Ok(json!({"id": row.get::<_, String>(0)?, "start_event_sequence": row.get::<_, u64>(1)?, "end_event_sequence": row.get::<_, Option<u64>>(2)?, "created_at": row.get::<_, String>(3)?})))?.collect::<Result<Vec<_>, _>>()?)
}

fn neutralize_terminal(bytes: &[u8]) -> String {
    let mut output = String::new();
    for character in String::from_utf8_lossy(bytes).chars() {
        match character {
            '\n' | '\t' => output.push(character),
            value if value.is_control() => write!(output, "\\u{{{:04X}}}", value as u32)
                .expect("writing to a String cannot fail"),
            value => output.push(value),
        }
    }
    output
}

fn sanitize_transcript(bytes: &[u8], masking_values: Vec<Vec<u8>>) -> String {
    let readable = neutralize_terminal(&masked_view(&[bytes], masking_values));
    let mut output = String::with_capacity(readable.len());
    for line in readable.split_inclusive('\n') {
        if line.contains("__hermetic_attempt=") && line.contains("builtin source --") {
            output.push_str("[Hermetic internal dispatch omitted]\n");
        } else {
            output.push_str(line);
        }
    }
    output
}

fn safe_fence(content: &str) -> String {
    let mut maximum = 0;
    let mut current = 0;
    for character in content.chars() {
        if character == '`' {
            current += 1;
            maximum = maximum.max(current);
        } else {
            current = 0;
        }
    }
    "`".repeat((maximum + 1).max(3))
}

fn checked_capture_path(root: &Path, relative: &str) -> Result<PathBuf, ResultError> {
    let relative = Path::new(relative);
    if relative.is_absolute()
        || relative.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(ResultError::Invalid(
            "capture manifest path escaped its root".into(),
        ));
    }
    Ok(root.join(relative))
}

#[allow(
    clippy::useless_conversion,
    reason = "statvfs field widths vary by target"
)]
fn available_space(path: &Path) -> Option<u64> {
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut statistics = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` is a valid NUL-terminated string and `statistics` points to
    // writable storage initialized by statvfs on success.
    if unsafe { libc::statvfs(path.as_ptr(), statistics.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: statvfs returned success and initialized the structure.
    let statistics = unsafe { statistics.assume_init() };
    Some(u64::from(statistics.f_bavail).saturating_mul(u64::from(statistics.f_frsize)))
}

fn cleanup_mode(mode: CleanupMode) -> &'static str {
    match mode {
        CleanupMode::OutputOnly => "output_only",
        CleanupMode::FullRecord => "full_record",
    }
}

fn hex_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to a String cannot fail");
            output
        })
}
