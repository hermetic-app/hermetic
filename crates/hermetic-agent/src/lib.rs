#![allow(clippy::missing_errors_doc)]

use std::fmt;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use hermetic_core::diff::ComparisonScope;
use hermetic_core::model::{
    AuthorKind, AuthorMetadata, ParseLimits, SubmissionTarget, SubmitVersionRequest,
};
use hermetic_core::parser::{ParseError, parse_runbook};
use hermetic_core::repository::{Repository, RepositoryError};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

pub const MAXIMUM_IPC_REQUEST_BYTES: u64 = 2 * 1_024 * 1_024 + 64 * 1_024;
pub const DEFAULT_PAGE_SIZE: u32 = 25;
pub const MAXIMUM_PAGE_SIZE: u32 = 50;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AgentFailure {
    pub code: String,
    pub message: String,
}

#[derive(Debug)]
pub struct AgentError(AgentFailure);

impl AgentError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self(AgentFailure {
            code: code.into(),
            message: message.into(),
        })
    }

    #[must_use]
    pub fn failure(&self) -> &AgentFailure {
        &self.0
    }
}

impl fmt::Display for AgentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.0.code, self.0.message)
    }
}

impl std::error::Error for AgentError {}

impl From<rusqlite::Error> for AgentError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new(
            "service_unavailable",
            format!("metadata storage failed: {error}"),
        )
    }
}

impl From<serde_json::Error> for AgentError {
    fn from(_: serde_json::Error) -> Self {
        Self::new(
            "service_unavailable",
            "stored metadata could not be decoded",
        )
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ClientGrantSummary {
    pub id: String,
    pub display_name: String,
    pub project_ids: Vec<String>,
    pub created_at: String,
    pub revoked: bool,
}

#[derive(Debug)]
pub struct PairingCredential {
    pub client: ClientGrantSummary,
    pub credential: Zeroizing<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CredentialFile {
    pub client: ClientGrantSummary,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AgentRequest {
    pub credential: String,
    #[serde(flatten)]
    pub command: AgentCommand,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentCommand {
    GetCapabilities,
    ValidateRunbook {
        markdown: String,
    },
    ListProjects {
        cursor: Option<String>,
        page_size: Option<u32>,
    },
    GetProject {
        project_id: String,
    },
    CreateProject {
        name: String,
        idempotency_key: String,
    },
    ListSessions {
        project_id: String,
        cursor: Option<String>,
        page_size: Option<u32>,
    },
    CreateSession {
        project_id: String,
        title: String,
        idempotency_key: String,
    },
    ListRunbooks {
        session_id: String,
        cursor: Option<String>,
        page_size: Option<u32>,
    },
    SubmitRunbook {
        project_id: String,
        session_id: String,
        markdown: String,
        idempotency_key: String,
        title: Option<String>,
        runbook_id: Option<String>,
        expected_parent_version_id: Option<String>,
        revision_explanation: Option<String>,
        suggested_initial_cwd: Option<String>,
    },
    GetRunbook {
        version_id: String,
    },
    CompareVersions {
        runbook_id: String,
        before_version_id: String,
        after_version_id: String,
        view: DiffView,
    },
    ListEnvironments {
        project_id: String,
        cursor: Option<String>,
        page_size: Option<u32>,
    },
    GetEnvironmentSchema {
        environment_id: String,
    },
    GetReviewStatus {
        version_id: String,
    },
    ListRuns {
        version_id: String,
        cursor: Option<String>,
        page_size: Option<u32>,
    },
    GetRunStatus {
        run_id: String,
    },
    ListRunDisclosures {
        run_id: String,
        cursor: Option<String>,
        page_size: Option<u32>,
    },
    GetRunResults {
        run_id: String,
        disclosure_id: String,
        cursor: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffView {
    Document,
    Commands,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AgentResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<AgentFailure>,
}

impl AgentResponse {
    #[must_use]
    pub fn success(data: Value) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    #[must_use]
    pub fn failure(error: &AgentError) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(error.failure().clone()),
        }
    }
}

pub struct AgentService {
    database: PathBuf,
}

impl AgentService {
    pub fn open(database: impl AsRef<Path>) -> Result<Self, AgentError> {
        let database = database.as_ref().to_path_buf();
        let connection = configured_connection(&database)?;
        require_schema(&connection)?;
        Ok(Self { database })
    }

    pub fn pair_client(
        &self,
        display_name: &str,
        project_ids: &[String],
    ) -> Result<PairingCredential, AgentError> {
        require_text("client display name", display_name, 200)?;
        let mut connection = configured_connection(&self.database)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for project_id in project_ids {
            ensure_project_exists(&transaction, project_id)?;
        }
        let client_id = Uuid::new_v4().to_string();
        let mut credential = Zeroizing::new(format!(
            "hmcp_{}_{}",
            Uuid::new_v4().simple(),
            Uuid::new_v4().simple()
        ));
        let credential_hash = credential_hash(&credential);
        let created_at = utc_now(&transaction)?;
        transaction.execute(
            "INSERT INTO mcp_clients(id, display_name, credential_sha256, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                client_id,
                display_name.trim(),
                credential_hash.as_slice(),
                created_at
            ],
        )?;
        for project_id in project_ids {
            transaction.execute(
                "INSERT INTO mcp_project_grants(client_id, project_id) VALUES (?1, ?2)",
                params![client_id, project_id],
            )?;
        }
        transaction.commit()?;
        let client = self.client_summary(&client_id)?;
        Ok(PairingCredential {
            client,
            credential: Zeroizing::new(std::mem::take(&mut *credential)),
        })
    }

    pub fn pair_client_to_file(
        &self,
        credential_root: impl AsRef<Path>,
        display_name: &str,
        project_ids: &[String],
    ) -> Result<CredentialFile, AgentError> {
        fs::create_dir_all(credential_root.as_ref()).map_err(|_| {
            AgentError::new("service_unavailable", "credential directory unavailable")
        })?;
        fs::set_permissions(credential_root.as_ref(), fs::Permissions::from_mode(0o700))
            .map_err(|_| AgentError::new("service_unavailable", "credential permissions failed"))?;
        let pairing = self.pair_client(display_name, project_ids)?;
        let path = credential_root
            .as_ref()
            .join(format!("{}.credential", pairing.client.id));
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path);
        let write_result = file.and_then(|mut file| {
            file.write_all(pairing.credential.as_bytes())?;
            file.write_all(b"\n")?;
            file.sync_all()
        });
        if write_result.is_err() {
            let _ = fs::remove_file(&path);
            let _ = self.revoke_client(&pairing.client.id);
            return Err(AgentError::new(
                "service_unavailable",
                "credential file creation failed",
            ));
        }
        Ok(CredentialFile {
            client: pairing.client,
            path,
        })
    }

    pub fn list_clients(&self) -> Result<Vec<ClientGrantSummary>, AgentError> {
        let connection = configured_connection(&self.database)?;
        let mut statement = connection.prepare(
            "SELECT id FROM mcp_clients ORDER BY revoked_at IS NOT NULL, display_name, created_at",
        )?;
        let ids: Vec<String> = statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.client_summary(id)).collect()
    }

    pub fn update_grants(&self, client_id: &str, project_ids: &[String]) -> Result<(), AgentError> {
        let mut connection = configured_connection(&self.database)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let active: bool = transaction
            .query_row(
                "SELECT revoked_at IS NULL FROM mcp_clients WHERE id = ?1",
                [client_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(not_found_or_forbidden)?;
        if !active {
            return Err(not_found_or_forbidden());
        }
        for project_id in project_ids {
            ensure_project_exists(&transaction, project_id)?;
        }
        transaction.execute(
            "DELETE FROM mcp_project_grants WHERE client_id = ?1",
            [client_id],
        )?;
        for project_id in project_ids {
            transaction.execute(
                "INSERT INTO mcp_project_grants(client_id, project_id) VALUES (?1, ?2)",
                params![client_id, project_id],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn revoke_client(&self, client_id: &str) -> Result<(), AgentError> {
        let connection = configured_connection(&self.database)?;
        let changed = connection.execute(
            "UPDATE mcp_clients SET revoked_at = COALESCE(revoked_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
             WHERE id = ?1",
            [client_id],
        )?;
        if changed == 0 {
            return Err(not_found_or_forbidden());
        }
        Ok(())
    }

    #[allow(clippy::too_many_lines)]
    pub fn handle(&self, credential: &str, command: AgentCommand) -> Result<Value, AgentError> {
        let client_id = self.authenticate(credential)?;
        match command {
            AgentCommand::GetCapabilities => {
                let limits = ParseLimits::default();
                Ok(json!({
                    "schema_version": "hermetic-agent-tools-1",
                    "mcp_protocol": "2026-07-28 with SDK-compatible earlier negotiation",
                    "supported_shell_dialects": ["bash"],
                    "limits": {
                        "markdown_bytes": limits.max_source_bytes,
                        "steps": limits.max_steps,
                        "execution_bytes_per_step": limits.max_execution_bytes_per_step,
                        "page_size_default": DEFAULT_PAGE_SIZE,
                        "page_size_maximum": MAXIMUM_PAGE_SIZE
                    },
                    "runbook_authoring": {
                        "executable_fence_info": "bash hermetic:step id=<identifier>",
                        "step_id_pattern": "[A-Za-z0-9][A-Za-z0-9_.-]{0,63}",
                        "unmarked_fences_executable": false,
                        "example": "```bash hermetic:step id=list-files\nls -la\n```"
                    },
                    "results": "withheld_until_operator_disclosure"
                }))
            }
            AgentCommand::ValidateRunbook { markdown } => Self::validate_runbook(&markdown),
            AgentCommand::ListProjects { cursor, page_size } => {
                self.list_projects(&client_id, cursor.as_deref(), page_size)
            }
            AgentCommand::GetProject { project_id } => self.get_project(&client_id, &project_id),
            AgentCommand::CreateProject {
                name,
                idempotency_key,
            } => self.create_project(&client_id, &name, &idempotency_key),
            AgentCommand::ListSessions {
                project_id,
                cursor,
                page_size,
            } => {
                self.require_project(&client_id, &project_id)?;
                self.list_query(
                    &client_id,
                    cursor.as_deref(),
                    page_size,
                    "SELECT id, title, created_at FROM sessions WHERE project_id = ?1 ORDER BY created_at, id",
                    &project_id,
                    |row| Ok(json!({"id": row.get::<_, String>(0)?, "title": row.get::<_, String>(1)?, "created_at": row.get::<_, String>(2)?})),
                )
            }
            AgentCommand::CreateSession {
                project_id,
                title,
                idempotency_key,
            } => self.create_session(&client_id, &project_id, &title, &idempotency_key),
            AgentCommand::ListRunbooks {
                session_id,
                cursor,
                page_size,
            } => {
                self.require_session(&client_id, &session_id)?;
                self.list_query(
                    &client_id,
                    cursor.as_deref(),
                    page_size,
                    "SELECT id, title, head_version_id, revision FROM runbooks WHERE session_id = ?1 ORDER BY title, id",
                    &session_id,
                    |row| Ok(json!({"id": row.get::<_, String>(0)?, "title": row.get::<_, String>(1)?, "head_version_id": row.get::<_, String>(2)?, "revision": row.get::<_, u64>(3)?})),
                )
            }
            AgentCommand::SubmitRunbook {
                project_id,
                session_id,
                markdown,
                idempotency_key,
                title,
                runbook_id,
                expected_parent_version_id,
                revision_explanation,
                suggested_initial_cwd,
            } => self.submit_runbook(
                &client_id,
                project_id,
                session_id,
                markdown,
                idempotency_key,
                title,
                runbook_id,
                expected_parent_version_id,
                revision_explanation,
                suggested_initial_cwd.as_deref(),
            ),
            AgentCommand::GetRunbook { version_id } => self.get_runbook(&client_id, &version_id),
            AgentCommand::CompareVersions {
                runbook_id,
                before_version_id,
                after_version_id,
                view,
            } => self.compare_versions(
                &client_id,
                &runbook_id,
                &before_version_id,
                &after_version_id,
                view,
            ),
            AgentCommand::ListEnvironments {
                project_id,
                cursor,
                page_size,
            } => {
                self.require_project(&client_id, &project_id)?;
                self.list_query(
                    &client_id,
                    cursor.as_deref(),
                    page_size,
                    "SELECT id, name FROM environments WHERE project_id = ?1 ORDER BY name, id",
                    &project_id,
                    |row| Ok(json!({"id": row.get::<_, String>(0)?, "name": row.get::<_, String>(1)?})),
                )
            }
            AgentCommand::GetEnvironmentSchema { environment_id } => {
                self.environment_schema(&client_id, &environment_id)
            }
            AgentCommand::GetReviewStatus { version_id } => {
                self.review_status(&client_id, &version_id)
            }
            AgentCommand::ListRuns {
                version_id,
                cursor,
                page_size,
            } => self.list_runs(&client_id, &version_id, cursor.as_deref(), page_size),
            AgentCommand::GetRunStatus { run_id } => self.run_status(&client_id, &run_id),
            AgentCommand::ListRunDisclosures {
                run_id,
                cursor,
                page_size,
            } => self.list_run_disclosures(&client_id, &run_id, cursor.as_deref(), page_size),
            AgentCommand::GetRunResults {
                run_id,
                disclosure_id,
                cursor,
            } => self.run_results(&client_id, &run_id, &disclosure_id, cursor.as_deref()),
        }
    }

    fn authenticate(&self, credential: &str) -> Result<String, AgentError> {
        if credential.len() > 200 || !credential.starts_with("hmcp_") {
            return Err(not_found_or_forbidden());
        }
        let connection = configured_connection(&self.database)?;
        connection
            .query_row(
                "SELECT id FROM mcp_clients WHERE credential_sha256 = ?1 AND revoked_at IS NULL",
                [credential_hash(credential).as_slice()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(not_found_or_forbidden)
    }

    fn run_results(
        &self,
        client_id: &str,
        run_id: &str,
        disclosure_id: &str,
        cursor: Option<&str>,
    ) -> Result<Value, AgentError> {
        let connection = configured_connection(&self.database)?;
        let disclosure: Option<(String, Option<String>, String, u64, bool, bool)> = connection
            .query_row(
                "SELECT d.project_id, d.payload_json, d.payload_sha256, d.payload_bytes,
                        d.revoked_at IS NOT NULL, d.content_deleted_at IS NOT NULL
                 FROM result_disclosures d
                 JOIN mcp_project_grants g
                   ON g.project_id = d.project_id AND g.client_id = d.client_id
                 WHERE d.id = ?1 AND d.run_id = ?2 AND d.client_id = ?3",
                params![disclosure_id, run_id, client_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((_project_id, payload, payload_sha256, payload_bytes, revoked, deleted)) =
            disclosure
        else {
            return Err(AgentError::new(
                "results_withheld",
                "no operator-approved disclosure snapshot is available",
            ));
        };
        if revoked {
            return Err(AgentError::new(
                "disclosure_revoked",
                "the operator revoked this disclosure snapshot",
            ));
        }
        if deleted {
            return Err(AgentError::new(
                "content_deleted",
                "the disclosed snapshot content was deleted by confirmed retention cleanup",
            ));
        }
        let payload = payload.ok_or_else(|| {
            AgentError::new(
                "content_deleted",
                "the disclosed snapshot content is unavailable",
            )
        })?;
        let binding = format!("{client_id}:{disclosure_id}");
        let offset = cursor
            .map(|value| decode_cursor(&binding, value))
            .transpose()?
            .unwrap_or(0) as usize;
        if offset > payload.len() || !payload.is_char_boundary(offset) {
            return Err(AgentError::new("invalid_request", "cursor is invalid"));
        }
        let mut end = (offset + 16 * 1024).min(payload.len());
        while end > offset && !payload.is_char_boundary(end) {
            end -= 1;
        }
        let next_cursor = if end < payload.len() {
            Some(encode_cursor(
                &binding,
                u32::try_from(end)
                    .map_err(|_| AgentError::new("limit_exceeded", "snapshot is too large"))?,
            ))
        } else {
            None
        };
        Ok(json!({
            "disclosure_id": disclosure_id,
            "run_id": run_id,
            "payload_sha256": payload_sha256,
            "payload_bytes": payload_bytes,
            "content_fragment": &payload[offset..end],
            "next_cursor": next_cursor,
            "fixed_snapshot": true,
        }))
    }

    fn require_project(&self, client_id: &str, project_id: &str) -> Result<(), AgentError> {
        let connection = configured_connection(&self.database)?;
        let allowed: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM mcp_project_grants WHERE client_id = ?1 AND project_id = ?2)",
            params![client_id, project_id],
            |row| row.get(0),
        )?;
        allowed.then_some(()).ok_or_else(not_found_or_forbidden)
    }

    fn get_project(&self, client_id: &str, project_id: &str) -> Result<Value, AgentError> {
        let connection = configured_connection(&self.database)?;
        connection
            .query_row(
                "SELECT p.id, p.name, p.created_at,
                        (SELECT COUNT(*) FROM sessions s WHERE s.project_id = p.id),
                        (SELECT COUNT(*) FROM runbooks r JOIN sessions s ON s.id = r.session_id WHERE s.project_id = p.id),
                        (SELECT COUNT(*) FROM environments e WHERE e.project_id = p.id)
                 FROM projects p
                 JOIN mcp_project_grants g ON g.project_id = p.id
                 WHERE p.id = ?1 AND g.client_id = ?2",
                params![project_id, client_id],
                |row| {
                    Ok(json!({
                        "id": row.get::<_, String>(0)?,
                        "name": row.get::<_, String>(1)?,
                        "created_at": row.get::<_, String>(2)?,
                        "session_count": row.get::<_, u64>(3)?,
                        "runbook_count": row.get::<_, u64>(4)?,
                        "environment_count": row.get::<_, u64>(5)?,
                    }))
                },
            )
            .optional()?
            .ok_or_else(not_found_or_forbidden)
    }

    fn require_session(&self, client_id: &str, session_id: &str) -> Result<String, AgentError> {
        let connection = configured_connection(&self.database)?;
        connection.query_row(
            "SELECT s.project_id FROM sessions s JOIN mcp_project_grants g ON g.project_id = s.project_id
             WHERE s.id = ?1 AND g.client_id = ?2",
            params![session_id, client_id],
            |row| row.get(0),
        ).optional()?.ok_or_else(not_found_or_forbidden)
    }

    fn require_version(&self, client_id: &str, version_id: &str) -> Result<String, AgentError> {
        let connection = configured_connection(&self.database)?;
        connection
            .query_row(
                "SELECT rv.runbook_id FROM runbook_versions rv
             JOIN runbooks r ON r.id = rv.runbook_id JOIN sessions s ON s.id = r.session_id
             JOIN mcp_project_grants g ON g.project_id = s.project_id
             WHERE rv.id = ?1 AND g.client_id = ?2",
                params![version_id, client_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(not_found_or_forbidden)
    }

    fn require_run(&self, client_id: &str, run_id: &str) -> Result<String, AgentError> {
        let connection = configured_connection(&self.database)?;
        connection.query_row(
            "SELECT runs.version_id FROM runs JOIN runbook_versions rv ON rv.id = runs.version_id
             JOIN runbooks r ON r.id = rv.runbook_id JOIN sessions s ON s.id = r.session_id
             JOIN mcp_project_grants g ON g.project_id = s.project_id
             WHERE runs.id = ?1 AND g.client_id = ?2",
            params![run_id, client_id],
            |row| row.get(0),
        ).optional()?.ok_or_else(not_found_or_forbidden)
    }

    fn list_projects(
        &self,
        client_id: &str,
        cursor: Option<&str>,
        page_size: Option<u32>,
    ) -> Result<Value, AgentError> {
        self.list_query(
            client_id, cursor, page_size,
            "SELECT p.id, p.name, p.created_at FROM projects p JOIN mcp_project_grants g ON g.project_id = p.id WHERE g.client_id = ?1 ORDER BY p.name, p.id",
            client_id,
            |row| Ok(json!({"id": row.get::<_, String>(0)?, "name": row.get::<_, String>(1)?, "created_at": row.get::<_, String>(2)?})),
        )
    }

    fn list_query<F>(
        &self,
        client_id: &str,
        cursor: Option<&str>,
        page_size: Option<u32>,
        sql: &str,
        parameter: &str,
        mut map: F,
    ) -> Result<Value, AgentError>
    where
        F: FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<Value>,
    {
        let (offset, limit) = page(client_id, cursor, page_size)?;
        let connection = configured_connection(&self.database)?;
        let paged = format!("{sql} LIMIT ?2 OFFSET ?3");
        let mut statement = connection.prepare(&paged)?;
        let mut items: Vec<Value> = statement
            .query_map(
                params![parameter, i64::from(limit + 1), i64::from(offset)],
                |row| map(row),
            )?
            .collect::<Result<_, _>>()?;
        let has_more = items.len() > limit as usize;
        if has_more {
            items.pop();
        }
        let next_cursor = has_more.then(|| encode_cursor(client_id, offset + limit));
        Ok(json!({"items": items, "next_cursor": next_cursor}))
    }

    fn create_project(&self, client_id: &str, name: &str, key: &str) -> Result<Value, AgentError> {
        require_text("project name", name, 500)?;
        require_idempotency_key(key)?;
        let request_hash = hex_hash(&json!({"name": name.trim()}));
        self.idempotent(
            client_id,
            "create_project",
            key,
            &request_hash,
            |transaction| {
                let id = Uuid::new_v4().to_string();
                let created_at = utc_now(transaction)?;
                transaction.execute(
                    "INSERT INTO projects(id, name, created_at) VALUES (?1, ?2, ?3)",
                    params![id, name.trim(), created_at],
                )?;
                transaction.execute(
                    "INSERT INTO mcp_project_grants(client_id, project_id) VALUES (?1, ?2)",
                    params![client_id, id],
                )?;
                Ok(json!({"project_id": id}))
            },
        )
    }

    fn create_session(
        &self,
        client_id: &str,
        project_id: &str,
        title: &str,
        key: &str,
    ) -> Result<Value, AgentError> {
        self.require_project(client_id, project_id)?;
        require_text("session title", title, 500)?;
        require_idempotency_key(key)?;
        let request_hash = hex_hash(&json!({"project_id": project_id, "title": title.trim()}));
        self.idempotent(client_id, "create_session", key, &request_hash, |transaction| {
            let id = Uuid::new_v4().to_string();
            let created_at = utc_now(transaction)?;
            transaction.execute("INSERT INTO sessions(id, project_id, title, created_at) VALUES (?1, ?2, ?3, ?4)", params![id, project_id, title.trim(), created_at])?;
            Ok(json!({"session_id": id, "project_id": project_id}))
        })
    }

    fn idempotent<F>(
        &self,
        client_id: &str,
        operation: &str,
        key: &str,
        request_hash: &str,
        create: F,
    ) -> Result<Value, AgentError>
    where
        F: FnOnce(&Transaction<'_>) -> Result<Value, AgentError>,
    {
        let mut connection = configured_connection(&self.database)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: Option<(String, String)> = transaction.query_row(
            "SELECT request_sha256, response_json FROM mcp_operation_receipts WHERE client_id = ?1 AND operation = ?2 AND idempotency_key = ?3",
            params![client_id, operation, key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;
        if let Some((stored_hash, response)) = existing {
            if stored_hash != request_hash {
                return Err(AgentError::new(
                    "idempotency_conflict",
                    "idempotency key was used with a different request",
                ));
            }
            return Ok(serde_json::from_str(&response)?);
        }
        let response = create(&transaction)?;
        transaction.execute(
            "INSERT INTO mcp_operation_receipts(client_id, operation, idempotency_key, request_sha256, response_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![client_id, operation, key, request_hash, serde_json::to_string(&response)?, utc_now(&transaction)?],
        )?;
        transaction.commit()?;
        Ok(response)
    }

    #[allow(clippy::too_many_arguments)]
    fn submit_runbook(
        &self,
        client_id: &str,
        project_id: String,
        session_id: String,
        markdown: String,
        idempotency_key: String,
        title: Option<String>,
        runbook_id: Option<String>,
        expected_parent_version_id: Option<String>,
        revision_explanation: Option<String>,
        suggested_initial_cwd: Option<&str>,
    ) -> Result<Value, AgentError> {
        self.require_project(client_id, &project_id)?;
        let session_project = self.require_session(client_id, &session_id)?;
        if session_project != project_id {
            return Err(not_found_or_forbidden());
        }
        if markdown.len() > 2 * 1_024 * 1_024 {
            return Err(AgentError::new(
                "limit_exceeded",
                "Markdown exceeds the 2 MiB request limit",
            ));
        }
        require_idempotency_key(&idempotency_key)?;
        let target = match (title, runbook_id, expected_parent_version_id) {
            (Some(title), None, None) => {
                require_text("runbook title", &title, 500)?;
                SubmissionTarget::New { title }
            }
            (None, Some(runbook_id), Some(expected_parent_version_id)) => {
                self.require_runbook(&session_id, &runbook_id)?;
                SubmissionTarget::Update {
                    runbook_id,
                    expected_parent_version_id,
                }
            }
            _ => {
                return Err(AgentError::new(
                    "invalid_request",
                    "provide create title or update runbook_id and expected_parent_version_id",
                ));
            }
        };
        let repository = Repository::open(&self.database).map_err(map_repository)?;
        let outcome = repository
            .submit_version(&SubmitVersionRequest {
                project_id,
                session_id,
                target,
                markdown: markdown.into_bytes(),
                client_id: client_id.into(),
                idempotency_key,
                author: AuthorMetadata {
                    kind: AuthorKind::Agent,
                    client_id: Some(client_id.into()),
                    display_name: None,
                },
                revision_explanation,
                suggested_initial_cwd: suggested_initial_cwd.map(str::to_owned),
            })
            .map_err(map_repository)?;
        let receipt = outcome.receipt();
        Ok(json!({
            "outcome": match outcome { hermetic_core::model::SubmissionOutcome::Created(_) => "created", hermetic_core::model::SubmissionOutcome::Replayed(_) => "replayed" },
            "project_id": receipt.project_id, "session_id": receipt.session_id,
            "runbook_id": receipt.runbook_id, "version_id": receipt.version_id,
            "parent_version_id": receipt.parent_version_id, "source_sha256": receipt.source_sha256,
            "valid": receipt.valid, "execution_eligible": receipt.execution_eligible,
            "findings": receipt.findings, "review_status": "pending",
            "suggested_initial_cwd": suggested_initial_cwd,
            "review_uri": format!("hermetic://review/version/{}", receipt.version_id)
        }))
    }

    fn validate_runbook(markdown: &str) -> Result<Value, AgentError> {
        let parsed = parse_runbook(markdown.as_bytes(), ParseLimits::default())
            .map_err(|error| map_parse(&error))?;
        let valid = parsed.is_valid();
        let execution_eligible = parsed.execution_eligible();
        Ok(json!({
            "parser_version": parsed.parser_version,
            "source_sha256": parsed.source_sha256,
            "valid": valid,
            "execution_eligible": execution_eligible,
            "steps": parsed.steps,
            "findings": parsed.findings
        }))
    }

    fn require_runbook(&self, session_id: &str, runbook_id: &str) -> Result<(), AgentError> {
        let connection = configured_connection(&self.database)?;
        let found: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM runbooks WHERE id = ?1 AND session_id = ?2)",
            params![runbook_id, session_id],
            |row| row.get(0),
        )?;
        found.then_some(()).ok_or_else(not_found_or_forbidden)
    }

    fn get_runbook(&self, client_id: &str, version_id: &str) -> Result<Value, AgentError> {
        self.require_version(client_id, version_id)?;
        let repository = Repository::open(&self.database).map_err(map_repository)?;
        let version = repository
            .load_version(version_id)
            .map_err(map_repository)?;
        Ok(json!({
            "id": version.id, "runbook_id": version.runbook_id,
            "parent_version_id": version.parent_version_id, "source": version.source,
            "source_sha256": version.source_sha256, "parser_version": version.parser_version,
            "author_kind": version.author.kind, "revision_explanation": version.revision_explanation,
            "suggested_initial_cwd": version.suggested_initial_cwd,
            "created_at": version.created_at, "valid": version.valid,
            "execution_eligible": version.execution_eligible, "steps": version.steps,
            "findings": version.findings
        }))
    }

    fn compare_versions(
        &self,
        client_id: &str,
        runbook_id: &str,
        before: &str,
        after: &str,
        view: DiffView,
    ) -> Result<Value, AgentError> {
        if self.require_version(client_id, before)? != runbook_id
            || self.require_version(client_id, after)? != runbook_id
        {
            return Err(not_found_or_forbidden());
        }
        let repository = Repository::open(&self.database).map_err(map_repository)?;
        let comparison = repository
            .compare(before, after, ComparisonScope::SameRunbook)
            .map_err(map_repository)?;
        match view {
            DiffView::Document => Ok(
                json!({"before_version_id": before, "after_version_id": after, "source_changed": comparison.source_changed, "commands_changed": comparison.commands_changed, "prose_only_change": comparison.prose_only_change, "parser_version_warning": comparison.parser_version_warning, "source_diff": comparison.source_diff}),
            ),
            DiffView::Commands => Ok(
                json!({"before_version_id": before, "after_version_id": after, "commands_changed": comparison.commands_changed, "prose_only_change": comparison.prose_only_change, "parser_version_warning": comparison.parser_version_warning, "steps": comparison.steps}),
            ),
        }
    }

    fn environment_schema(
        &self,
        client_id: &str,
        environment_id: &str,
    ) -> Result<Value, AgentError> {
        let connection = configured_connection(&self.database)?;
        let header: Option<(String, String, String)> = connection.query_row(
            "SELECT e.project_id, e.name, e.current_revision_id FROM environments e JOIN mcp_project_grants g ON g.project_id = e.project_id WHERE e.id = ?1 AND g.client_id = ?2",
            params![environment_id, client_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).optional()?;
        let (_, name, revision_id) = header.ok_or_else(not_found_or_forbidden)?;
        let mut statement = connection.prepare("SELECT name, secret_backed FROM environment_entry_index WHERE revision_id = ?1 ORDER BY name")?;
        let variables: Vec<Value> = statement.query_map([revision_id.as_str()], |row| Ok(json!({"name": row.get::<_, String>(0)?, "secret_backed": row.get::<_, bool>(1)?})))?.collect::<Result<_, _>>()?;
        Ok(json!({"environment_id": environment_id, "name": name, "variables": variables}))
    }

    fn review_status(&self, client_id: &str, version_id: &str) -> Result<Value, AgentError> {
        self.require_version(client_id, version_id)?;
        let connection = configured_connection(&self.database)?;
        let review: Option<String> = connection
            .query_row(
                "SELECT reviewed_at FROM version_reviews WHERE version_id = ?1",
                [version_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(
            json!({"version_id": version_id, "status": if review.is_some() { "reviewed" } else { "pending" }, "reviewed_at": review, "public_notes": []}),
        )
    }

    fn list_runs(
        &self,
        client_id: &str,
        version_id: &str,
        cursor: Option<&str>,
        page_size: Option<u32>,
    ) -> Result<Value, AgentError> {
        self.require_version(client_id, version_id)?;
        let binding = format!("{client_id}:runs:{version_id}");
        let (offset, limit) = page(&binding, cursor, page_size)?;
        let connection = configured_connection(&self.database)?;
        let mut statement = connection.prepare(
            "SELECT r.id, r.lifecycle, r.advancement, r.capture_state, r.created_at,
                    r.started_at, r.finished_at,
                    (SELECT count(*) FROM result_disclosures d
                     WHERE d.run_id = r.id AND d.client_id = ?2 AND d.revoked_at IS NULL
                       AND d.content_deleted_at IS NULL AND d.payload_json IS NOT NULL)
             FROM runs r WHERE r.version_id = ?1 ORDER BY r.created_at DESC, r.id
             LIMIT ?3 OFFSET ?4",
        )?;
        let mut items: Vec<Value> = statement
            .query_map(
                params![
                    version_id,
                    client_id,
                    i64::from(limit + 1),
                    i64::from(offset)
                ],
                |row| {
                    let disclosure_count = row.get::<_, u64>(7)?;
                    Ok(json!({
                        "id": row.get::<_, String>(0)?, "version_id": version_id,
                        "lifecycle": row.get::<_, String>(1)?,
                        "advancement": row.get::<_, String>(2)?,
                        "capture_state": row.get::<_, String>(3)?,
                        "created_at": row.get::<_, String>(4)?,
                        "started_at": row.get::<_, Option<String>>(5)?,
                        "finished_at": row.get::<_, Option<String>>(6)?,
                        "results": if disclosure_count > 0 { "available" } else { "withheld" },
                        "available_disclosure_count": disclosure_count
                    }))
                },
            )?
            .collect::<Result<_, _>>()?;
        let has_more = items.len() > limit as usize;
        if has_more {
            items.pop();
        }
        let next_cursor = has_more.then(|| encode_cursor(&binding, offset + limit));
        Ok(json!({"items": items, "next_cursor": next_cursor}))
    }

    fn run_status(&self, client_id: &str, run_id: &str) -> Result<Value, AgentError> {
        let version_id = self.require_run(client_id, run_id)?;
        let connection = configured_connection(&self.database)?;
        connection
            .query_row(
                "SELECT r.lifecycle, r.advancement, r.capture_state, r.created_at, r.started_at,
                    r.finished_at,
                    (SELECT count(*) FROM result_disclosures d
                     WHERE d.run_id = r.id AND d.client_id = ?2 AND d.revoked_at IS NULL
                       AND d.content_deleted_at IS NULL AND d.payload_json IS NOT NULL)
             FROM runs r WHERE r.id = ?1",
                params![run_id, client_id],
                |row| {
                    let disclosure_count = row.get::<_, u64>(6)?;
                    Ok(json!({
                        "run_id": run_id, "version_id": version_id,
                        "lifecycle": row.get::<_, String>(0)?,
                        "advancement": row.get::<_, String>(1)?,
                        "capture_state": row.get::<_, String>(2)?,
                        "created_at": row.get::<_, String>(3)?,
                        "started_at": row.get::<_, Option<String>>(4)?,
                        "finished_at": row.get::<_, Option<String>>(5)?,
                        "results": if disclosure_count > 0 { "available" } else { "withheld" },
                        "available_disclosure_count": disclosure_count
                    }))
                },
            )
            .map_err(Into::into)
    }

    fn list_run_disclosures(
        &self,
        client_id: &str,
        run_id: &str,
        cursor: Option<&str>,
        page_size: Option<u32>,
    ) -> Result<Value, AgentError> {
        self.require_run(client_id, run_id)?;
        let binding = format!("{client_id}:disclosures:{run_id}");
        let (offset, limit) = page(&binding, cursor, page_size)?;
        let connection = configured_connection(&self.database)?;
        let mut statement = connection.prepare(
            "SELECT id, kind, payload_sha256, payload_bytes, created_at
             FROM result_disclosures
             WHERE run_id = ?1 AND client_id = ?2 AND revoked_at IS NULL
               AND content_deleted_at IS NULL AND payload_json IS NOT NULL
             ORDER BY created_at, id LIMIT ?3 OFFSET ?4",
        )?;
        let mut items: Vec<Value> = statement
            .query_map(
                params![run_id, client_id, i64::from(limit + 1), i64::from(offset)],
                |row| {
                    Ok(json!({
                        "disclosure_id": row.get::<_, String>(0)?,
                        "run_id": run_id,
                        "kind": row.get::<_, String>(1)?,
                        "payload_sha256": row.get::<_, String>(2)?,
                        "payload_bytes": row.get::<_, u64>(3)?,
                        "created_at": row.get::<_, String>(4)?,
                        "fixed_snapshot": true
                    }))
                },
            )?
            .collect::<Result<_, _>>()?;
        let has_more = items.len() > limit as usize;
        if has_more {
            items.pop();
        }
        let next_cursor = has_more.then(|| encode_cursor(&binding, offset + limit));
        Ok(json!({"items": items, "next_cursor": next_cursor}))
    }

    fn client_summary(&self, client_id: &str) -> Result<ClientGrantSummary, AgentError> {
        let connection = configured_connection(&self.database)?;
        let (id, display_name, created_at, revoked): (String, String, String, bool) = connection.query_row(
            "SELECT id, display_name, created_at, revoked_at IS NOT NULL FROM mcp_clients WHERE id = ?1",
            [client_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        ).optional()?.ok_or_else(not_found_or_forbidden)?;
        let mut statement = connection.prepare(
            "SELECT project_id FROM mcp_project_grants WHERE client_id = ?1 ORDER BY project_id",
        )?;
        let project_ids = statement
            .query_map([client_id], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(ClientGrantSummary {
            id,
            display_name,
            project_ids,
            created_at,
            revoked,
        })
    }
}

pub fn serve_socket(
    database: impl AsRef<Path>,
    socket_path: impl AsRef<Path>,
) -> Result<(), AgentError> {
    AgentService::open(&database)?;
    let path = socket_path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|_| AgentError::new("service_unavailable", "socket directory unavailable"))?;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700)).map_err(|_| {
            AgentError::new("service_unavailable", "socket directory permissions failed")
        })?;
    }
    if let Ok(metadata) = fs::symlink_metadata(path) {
        if !metadata.file_type().is_socket() {
            return Err(AgentError::new(
                "service_unavailable",
                "refusing to replace non-socket IPC path",
            ));
        }
        if UnixStream::connect(path).is_ok() {
            return Err(AgentError::new(
                "service_unavailable",
                "agent service socket is already active",
            ));
        }
        fs::remove_file(path).map_err(|_| {
            AgentError::new("service_unavailable", "stale socket could not be removed")
        })?;
    }
    let listener = UnixListener::bind(path).map_err(|error| {
        AgentError::new(
            "service_unavailable",
            format!("agent service socket could not bind: {error}"),
        )
    })?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|_| {
        AgentError::new(
            "service_unavailable",
            "agent service socket permissions failed",
        )
    })?;
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let _ = handle_stream(database.as_ref(), stream);
            }
            Err(_) => {
                return Err(AgentError::new(
                    "service_unavailable",
                    "agent socket accept failed",
                ));
            }
        }
    }
    Ok(())
}

fn handle_stream(database: &Path, mut stream: UnixStream) -> Result<(), AgentError> {
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(10))).ok();
    let mut bytes = Vec::new();
    BufReader::new(
        stream
            .try_clone()
            .map_err(|_| AgentError::new("service_unavailable", "IPC clone failed"))?,
    )
    .take(MAXIMUM_IPC_REQUEST_BYTES + 1)
    .read_until(b'\n', &mut bytes)
    .map_err(|_| AgentError::new("invalid_request", "IPC request could not be read"))?;
    let response = if bytes.len() as u64 > MAXIMUM_IPC_REQUEST_BYTES {
        AgentResponse::failure(&AgentError::new(
            "limit_exceeded",
            "IPC request limit exceeded",
        ))
    } else {
        let parsed = serde_json::from_slice::<AgentRequest>(&bytes);
        bytes.zeroize();
        match parsed {
            Ok(mut request) => {
                let service = AgentService::open(database)?;
                let result = service.handle(&request.credential, request.command);
                request.credential.zeroize();
                match result {
                    Ok(data) => AgentResponse::success(data),
                    Err(error) => AgentResponse::failure(&error),
                }
            }
            Err(_) => AgentResponse::failure(&AgentError::new(
                "invalid_request",
                "invalid agent IPC request",
            )),
        }
    };
    bytes.zeroize();
    serde_json::to_writer(&mut stream, &response)
        .map_err(|_| AgentError::new("service_unavailable", "IPC response encoding failed"))?;
    stream
        .write_all(b"\n")
        .map_err(|_| AgentError::new("service_unavailable", "IPC response write failed"))?;
    Ok(())
}

pub fn call_socket(
    socket_path: impl AsRef<Path>,
    request: &AgentRequest,
) -> Result<AgentResponse, AgentError> {
    let mut stream = UnixStream::connect(socket_path).map_err(|_| {
        AgentError::new(
            "service_unavailable",
            "Hermetic application service is unavailable",
        )
    })?;
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(10))).ok();
    serde_json::to_writer(&mut stream, request)
        .map_err(|_| AgentError::new("invalid_request", "agent request could not be encoded"))?;
    stream.write_all(b"\n").map_err(|_| {
        AgentError::new(
            "service_unavailable",
            "Hermetic application service is unavailable",
        )
    })?;
    let mut line = String::new();
    BufReader::new(stream)
        .take(MAXIMUM_IPC_REQUEST_BYTES)
        .read_line(&mut line)
        .map_err(|_| {
            AgentError::new(
                "service_unavailable",
                "Hermetic application response was unavailable",
            )
        })?;
    serde_json::from_str(&line).map_err(|_| {
        AgentError::new(
            "service_unavailable",
            "Hermetic application response was invalid",
        )
    })
}

fn configured_connection(path: &Path) -> Result<Connection, AgentError> {
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.busy_timeout(Duration::from_secs(5))?;
    Ok(connection)
}

fn require_schema(connection: &Connection) -> Result<(), AgentError> {
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version != 12 {
        return Err(AgentError::new(
            "service_unavailable",
            format!("agent service requires schema version 12, found {version}"),
        ));
    }
    Ok(())
}

fn require_text(label: &str, value: &str, maximum: usize) -> Result<(), AgentError> {
    if value.trim().is_empty() {
        return Err(AgentError::new(
            "invalid_request",
            format!("{label} must not be empty"),
        ));
    }
    if value.len() > maximum {
        return Err(AgentError::new(
            "limit_exceeded",
            format!("{label} is too long"),
        ));
    }
    Ok(())
}

fn require_idempotency_key(key: &str) -> Result<(), AgentError> {
    require_text("idempotency key", key, 200)
}

fn ensure_project_exists(
    transaction: &Transaction<'_>,
    project_id: &str,
) -> Result<(), AgentError> {
    let found: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
        [project_id],
        |row| row.get(0),
    )?;
    found.then_some(()).ok_or_else(not_found_or_forbidden)
}

fn utc_now(transaction: &Transaction<'_>) -> Result<String, AgentError> {
    Ok(
        transaction.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
            row.get(0)
        })?,
    )
}

fn credential_hash(credential: &str) -> [u8; 32] {
    Sha256::digest(credential.as_bytes()).into()
}

fn hex_hash(value: &Value) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(value).expect("JSON values serialize"))
    )
}

fn not_found_or_forbidden() -> AgentError {
    AgentError::new(
        "not_found_or_forbidden",
        "object is absent or outside this client's grants",
    )
}

fn map_repository(error: RepositoryError) -> AgentError {
    match error {
        RepositoryError::VersionConflict { .. } => AgentError::new(
            "version_conflict",
            "runbook head changed; refresh before submitting",
        ),
        RepositoryError::IdempotencyConflict => AgentError::new(
            "idempotency_conflict",
            "idempotency key was used with a different submission",
        ),
        RepositoryError::Parse(_) => AgentError::new("invalid_markdown", error.to_string()),
        RepositoryError::NotFound { .. } | RepositoryError::ScopeMismatch(_) => {
            not_found_or_forbidden()
        }
        RepositoryError::InvalidRequest(message)
            if message.contains("limit") || message.contains("maximum") =>
        {
            AgentError::new("limit_exceeded", message)
        }
        RepositoryError::InvalidRequest(message) => AgentError::new("invalid_request", message),
        _ => AgentError::new("service_unavailable", "Hermetic metadata service failed"),
    }
}

fn map_parse(error: &ParseError) -> AgentError {
    match error {
        ParseError::LimitExceeded { .. } => AgentError::new("limit_exceeded", error.to_string()),
        ParseError::InvalidUtf8 => AgentError::new("invalid_markdown", error.to_string()),
    }
}

fn page(
    client_id: &str,
    cursor: Option<&str>,
    page_size: Option<u32>,
) -> Result<(u32, u32), AgentError> {
    let limit = page_size.unwrap_or(DEFAULT_PAGE_SIZE);
    if limit == 0 || limit > MAXIMUM_PAGE_SIZE {
        return Err(AgentError::new(
            "invalid_request",
            "page_size must be between 1 and 50",
        ));
    }
    let offset = match cursor {
        Some(cursor) => decode_cursor(client_id, cursor)?,
        None => 0,
    };
    Ok((offset, limit))
}

fn cursor_mask(client_id: &str) -> u32 {
    let digest = Sha256::digest(client_id.as_bytes());
    u32::from_be_bytes(digest[..4].try_into().expect("four bytes"))
}

fn encode_cursor(client_id: &str, offset: u32) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode((offset ^ cursor_mask(client_id)).to_be_bytes())
}

fn decode_cursor(client_id: &str, cursor: &str) -> Result<u32, AgentError> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(cursor)
        .map_err(|_| AgentError::new("invalid_request", "cursor is invalid"))?;
    let encoded: [u8; 4] = bytes
        .try_into()
        .map_err(|_| AgentError::new("invalid_request", "cursor is invalid"))?;
    Ok(u32::from_be_bytes(encoded) ^ cursor_mask(client_id))
}
