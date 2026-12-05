//! Operator-confirmed project removal. Capture deletion uses the existing durable cleanup jobs.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{CleanupItemRequest, CleanupMode, CleanupRequest, ResultService};

#[derive(Debug, Serialize)]
pub(crate) struct ProjectDeletionPlan {
    pub project_id: String,
    pub project_name: String,
    pub sessions: u64,
    pub runbooks: u64,
    pub versions: u64,
    pub environments: u64,
    pub runs: u64,
    pub capture_chunks: u64,
    pub transcript_bytes: u64,
    pub disclosures: u64,
    pub client_grants: u64,
    pub active_runs: u64,
    pub unfinished_cleanup_jobs: u64,
    pub plan_digest: String,
}

struct Snapshot {
    plan: ProjectDeletionPlan,
    run_ids: Vec<String>,
    structure_fingerprint: String,
}

fn strings(connection: &Connection, sql: &str, project_id: &str) -> Result<Vec<String>, String> {
    let mut statement = connection.prepare(sql).map_err(|error| error.to_string())?;
    statement
        .query_map([project_id], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

fn count(connection: &Connection, sql: &str, project_id: &str) -> Result<u64, String> {
    connection
        .query_row(sql, [project_id], |row| row.get(0))
        .map_err(|error| error.to_string())
}

fn digest(value: &impl Serialize) -> Result<String, String> {
    let bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

#[allow(clippy::too_many_lines)]
fn snapshot(connection: &Connection, project_id: &str) -> Result<Snapshot, String> {
    let project_name: String = connection
        .query_row(
            "SELECT name FROM projects WHERE id = ?1",
            [project_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .ok_or("project is unavailable")?;
    let sessions = strings(
        connection,
        "SELECT id || ':' || title FROM sessions WHERE project_id = ?1 ORDER BY id",
        project_id,
    )?;
    let runbooks = strings(
        connection,
        "SELECT rb.id || ':' || rb.revision || ':' || COALESCE(rb.head_version_id, '') FROM runbooks rb JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1 ORDER BY rb.id",
        project_id,
    )?;
    let versions = strings(
        connection,
        "SELECT v.id || ':' || v.source_sha256 FROM runbook_versions v JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1 ORDER BY v.id",
        project_id,
    )?;
    let environments = strings(
        connection,
        "SELECT id || ':' || COALESCE(current_revision_id, '') FROM environments WHERE project_id = ?1 ORDER BY id",
        project_id,
    )?;
    let grants = strings(
        connection,
        "SELECT client_id FROM mcp_project_grants WHERE project_id = ?1 ORDER BY client_id",
        project_id,
    )?;
    let disclosures = strings(
        connection,
        "SELECT id FROM result_disclosures WHERE project_id = ?1 ORDER BY id",
        project_id,
    )?;
    let runs = strings(
        connection,
        "SELECT r.id || ':' || r.revision || ':' || r.lifecycle FROM runs r JOIN runbook_versions v ON v.id = r.version_id JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1 ORDER BY r.id",
        project_id,
    )?;
    let run_ids = strings(
        connection,
        "SELECT r.id FROM runs r JOIN runbook_versions v ON v.id = r.version_id JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1 ORDER BY r.id",
        project_id,
    )?;
    let active_runs = count(
        connection,
        "SELECT count(*) FROM runs r JOIN runbook_versions v ON v.id = r.version_id JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1 AND r.lifecycle NOT IN ('finished', 'interrupted')",
        project_id,
    )?;
    let unfinished_cleanup_jobs = count(
        connection,
        "SELECT count(DISTINCT j.id) FROM deletion_jobs j JOIN deletion_job_items i ON i.job_id = j.id JOIN runs r ON r.id = i.run_id JOIN runbook_versions v ON v.id = r.version_id JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1 AND j.state != 'completed'",
        project_id,
    )?;
    let (capture_chunks, transcript_bytes): (u64, u64) = connection.query_row("SELECT count(c.id), COALESCE(sum(c.plaintext_bytes), 0) FROM transcript_chunks c JOIN runs r ON r.id = c.run_id JOIN runbook_versions v ON v.id = r.version_id JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1", [project_id], |row| Ok((row.get(0)?, row.get(1)?))).map_err(|error| error.to_string())?;
    let structure = (
        &project_name,
        &sessions,
        &runbooks,
        &versions,
        &environments,
        &grants,
        &disclosures,
    );
    let structure_fingerprint = digest(&structure)?;
    let plan_digest = digest(&(
        &structure,
        &runs,
        capture_chunks,
        transcript_bytes,
        active_runs,
        unfinished_cleanup_jobs,
    ))?;
    Ok(Snapshot {
        plan: ProjectDeletionPlan {
            project_id: project_id.into(),
            project_name,
            sessions: sessions.len() as u64,
            runbooks: runbooks.len() as u64,
            versions: versions.len() as u64,
            environments: environments.len() as u64,
            runs: runs.len() as u64,
            capture_chunks,
            transcript_bytes,
            disclosures: disclosures.len() as u64,
            client_grants: grants.len() as u64,
            active_runs,
            unfinished_cleanup_jobs,
            plan_digest,
        },
        run_ids,
        structure_fingerprint,
    })
}

pub(crate) fn plan(database: &Path, project_id: &str) -> Result<ProjectDeletionPlan, String> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| error.to_string())?;
    snapshot(&connection, project_id).map(|snapshot| snapshot.plan)
}

#[allow(clippy::too_many_lines)]
pub(crate) fn confirm(
    database: &Path,
    project_id: &str,
    expected_digest: &str,
    results: &ResultService,
) -> Result<(), String> {
    let mut connection = Connection::open(database).map_err(|error| error.to_string())?;
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| error.to_string())?;
    let initial = snapshot(&connection, project_id)?;
    if initial.plan.plan_digest != expected_digest {
        return Err("project deletion plan changed; preview again".into());
    }
    if initial.plan.active_runs != 0 || initial.plan.unfinished_cleanup_jobs != 0 {
        return Err("finish active runs and cleanup jobs before deleting the project".into());
    }
    for group in initial.run_ids.chunks(100) {
        let request = CleanupRequest {
            items: group
                .iter()
                .map(|run_id| CleanupItemRequest {
                    run_id: run_id.clone(),
                    mode: CleanupMode::FullRecord,
                    delete_disclosures: true,
                })
                .collect(),
        };
        let plan = results
            .plan_cleanup(&request)
            .map_err(|error| error.to_string())?;
        let job = results
            .confirm_cleanup(&request, &plan.plan_digest)
            .map_err(|error| error.to_string())?;
        if job.state != "completed" {
            return Err("project run cleanup is incomplete; inspect the cleanup job".into());
        }
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    let current = snapshot(&transaction, project_id)?;
    if current.structure_fingerprint != initial.structure_fingerprint || current.plan.runs != 0 {
        return Err("project changed during deletion; preview again".into());
    }
    let statements = [
        "DELETE FROM result_disclosures WHERE project_id = ?1",
        "DELETE FROM environment_entry_index WHERE revision_id IN (SELECT er.id FROM environment_revisions er JOIN environments e ON e.id = er.environment_id WHERE e.project_id = ?1)",
        "DELETE FROM environment_revisions WHERE environment_id IN (SELECT id FROM environments WHERE project_id = ?1)",
        "DELETE FROM environments WHERE project_id = ?1",
        "DELETE FROM version_reviews WHERE version_id IN (SELECT v.id FROM runbook_versions v JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1)",
        "DELETE FROM step_definitions WHERE version_id IN (SELECT v.id FROM runbook_versions v JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1)",
        "DELETE FROM validation_findings WHERE version_id IN (SELECT v.id FROM runbook_versions v JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1)",
        "DELETE FROM execution_references WHERE version_id IN (SELECT v.id FROM runbook_versions v JOIN runbooks rb ON rb.id = v.runbook_id JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1)",
        "DELETE FROM submission_receipts WHERE json_extract(response_json, '$.project_id') = ?1",
        "DELETE FROM mcp_operation_receipts WHERE json_extract(response_json, '$.project_id') = ?1",
        "UPDATE runbooks SET head_version_id = NULL WHERE session_id IN (SELECT id FROM sessions WHERE project_id = ?1)",
        "UPDATE runbook_versions SET parent_version_id = NULL WHERE runbook_id IN (SELECT rb.id FROM runbooks rb JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1)",
        "DELETE FROM runbook_versions WHERE runbook_id IN (SELECT rb.id FROM runbooks rb JOIN sessions s ON s.id = rb.session_id WHERE s.project_id = ?1)",
        "DELETE FROM runbooks WHERE session_id IN (SELECT id FROM sessions WHERE project_id = ?1)",
        "DELETE FROM sessions WHERE project_id = ?1",
        "DELETE FROM projects WHERE id = ?1",
    ];
    for statement in statements {
        transaction
            .execute(statement, params![project_id])
            .map_err(|error| error.to_string())?;
    }
    transaction
        .execute(
            "UPDATE navigation_revision SET revision = revision + 1 WHERE id = 1",
            [],
        )
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use hermetic_core::repository::Repository;
    use rusqlite::{Connection, params};
    use tempfile::TempDir;

    use super::{confirm, plan};
    use crate::{FakeSecretStore, ResultService};

    fn setup() -> (TempDir, std::path::PathBuf, ResultService) {
        let directory = TempDir::new().unwrap();
        let database = directory.path().join("state.sqlite");
        let captures = directory.path().join("captures");
        std::fs::create_dir(&captures).unwrap();
        drop(Repository::open(&database).unwrap());
        let results =
            ResultService::open(&database, &captures, Arc::new(FakeSecretStore::new())).unwrap();
        (directory, database, results)
    }

    fn insert_project(connection: &Connection, id: &str, lifecycle: Option<&str>) {
        let session = format!("{id}-session");
        let runbook = format!("{id}-runbook");
        let version = format!("{id}-version");
        connection
            .execute(
                "INSERT INTO projects(id, name, created_at) VALUES (?1, ?2, 'now')",
                params![id, format!("{id} name")],
            )
            .unwrap();
        connection.execute("INSERT INTO sessions(id, project_id, title, created_at) VALUES (?1, ?2, 'Session', 'now')", params![session, id]).unwrap();
        connection.execute("INSERT INTO runbooks(id, session_id, title, revision) VALUES (?1, ?2, 'Runbook', 1)", params![runbook, session]).unwrap();
        connection.execute("INSERT INTO runbook_versions(id, runbook_id, source, source_sha256, parser_version, author_kind, created_at, valid, execution_eligible) VALUES (?1, ?2, X'00', 'hash', 'test', 'operator', 'now', 1, 1)", params![version, runbook]).unwrap();
        connection
            .execute(
                "UPDATE runbooks SET head_version_id = ?1 WHERE id = ?2",
                params![version, runbook],
            )
            .unwrap();
        if let Some(lifecycle) = lifecycle {
            connection.execute("INSERT INTO runs(id, version_id, environment_revision_id, host_id, shell_path, shell_version, shell_flags_json, initial_cwd, synthetic_disposable, lifecycle, controller_readiness, advancement, capture_state, manual_enabled, created_at) VALUES (?1, ?2, 'none', 'test', '/bin/sh', 'test', '[]', '/', 1, ?3, 'ready', 'finished', 'none', 0, 'now')", params![format!("{id}-run"), version, lifecycle]).unwrap();
        }
    }

    #[test]
    fn deletes_only_confirmed_project_and_its_runs() {
        let (directory, database, results) = setup();
        let connection = Connection::open(&database).unwrap();
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .unwrap();
        insert_project(&connection, "target", Some("finished"));
        insert_project(&connection, "keep", Some("finished"));
        let capture = directory.path().join("captures/target.hcap");
        std::fs::write(&capture, b"synthetic capture").unwrap();
        connection.execute("INSERT INTO transcript_chunks(id, run_id, chunk_sequence, byte_start, byte_end, observed_start, observed_end, relative_path, nonce, ciphertext_sha256, plaintext_bytes, created_at) VALUES ('target-chunk', 'target-run', 1, 0, 7, 'now', 'now', 'target.hcap', zeroblob(12), 'hash', 7, 'now')", []).unwrap();
        connection.execute("INSERT INTO environments(id, project_id, name, created_at) VALUES ('target-env', 'target', 'Default', 'now')", []).unwrap();
        let before: i64 = connection
            .query_row(
                "SELECT revision FROM navigation_revision WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let preview = plan(&database, "target").unwrap();
        assert_eq!(preview.sessions, 1);
        assert_eq!(preview.runbooks, 1);
        assert_eq!(preview.runs, 1);
        assert_eq!(preview.capture_chunks, 1);
        assert_eq!(preview.environments, 1);
        assert!(confirm(&database, "target", "stale", &results).is_err());
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM projects", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            2
        );
        confirm(&database, "target", &preview.plan_digest, &results).unwrap();
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM projects", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM runs WHERE id = 'target-run'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            0
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT count(*) FROM runs WHERE id = 'keep-run'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            1
        );
        assert!(!capture.exists());
        assert!(
            connection
                .query_row(
                    "SELECT revision FROM navigation_revision WHERE id = 1",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap()
                > before
        );
        let violations: i64 = connection
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(violations, 0);
    }

    #[test]
    fn blocks_active_runs_and_changed_projects() {
        let (_directory, database, results) = setup();
        let connection = Connection::open(&database).unwrap();
        insert_project(&connection, "target", Some("created"));
        let preview = plan(&database, "target").unwrap();
        assert_eq!(preview.active_runs, 1);
        assert!(confirm(&database, "target", &preview.plan_digest, &results).is_err());
        connection
            .execute(
                "UPDATE runs SET lifecycle = 'finished' WHERE id = 'target-run'",
                [],
            )
            .unwrap();
        assert!(confirm(&database, "target", &preview.plan_digest, &results).is_err());
        let refreshed = plan(&database, "target").unwrap();
        confirm(&database, "target", &refreshed.plan_digest, &results).unwrap();
    }
}
