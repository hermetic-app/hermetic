#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::sync::Arc;
use std::time::{Duration, Instant};

use hermetic_agent::{AgentCommand, AgentService};
use hermetic_core::model::{AuthorKind, AuthorMetadata, SubmissionTarget, SubmitVersionRequest};
use hermetic_core::repository::Repository;
use hermetic_engine::{
    AdvancementState, AttemptDisclosureSelection, CleanupItemRequest, CleanupMode, CleanupRequest,
    DisclosureRequest, EnvironmentEntry, EnvironmentService, EnvironmentValue, ExecutionEngine,
    FakeSecretStore, OperatorIntent, ResultService, RetentionSettings, RunLifecycle, RunSettings,
    StepSelection, parse_runbook_export,
};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const WAIT: Duration = Duration::from_secs(10);

struct Fixture {
    temporary: tempfile::TempDir,
    database: std::path::PathBuf,
    capture_root: std::path::PathBuf,
    project_id: String,
    session_id: String,
    version_id: String,
    revision_id: String,
    account: String,
    secrets: Arc<FakeSecretStore>,
}

impl Fixture {
    fn new() -> Self {
        let temporary = tempfile::tempdir().unwrap();
        let database = temporary.path().join("results.sqlite3");
        let capture_root = temporary.path().join("capture");
        let repository = Repository::open(&database).unwrap();
        let project = repository.create_project("Disclosure").unwrap();
        let session = repository.create_session(&project.id, "Session").unwrap();
        let secrets = Arc::new(FakeSecretStore::new());
        EnvironmentService::initialize(&database, secrets.clone()).unwrap();
        let mut environments = EnvironmentService::open(&database, secrets.clone()).unwrap();
        let account = environments
            .store_secret(b"stage07-secret-sentinel")
            .unwrap();
        let (_, revision) = environments
            .create(
                &project.id,
                "Export",
                &[
                    EnvironmentEntry {
                        name: "MODE".into(),
                        value: EnvironmentValue::Literal {
                            value: b"stage07-literal-sentinel".to_vec(),
                        },
                    },
                    EnvironmentEntry {
                        name: "TOKEN".into(),
                        value: EnvironmentValue::SecureReference {
                            account: account.clone(),
                        },
                    },
                ],
            )
            .unwrap();
        drop(environments);
        let markdown = format!(
            "# Results\n\nReference identifier that exports must remove: {account}\n\n```bash hermetic:step id=first\nprintf '\\033[31m%s:%s:```inside\\033[0m\\n' \"$MODE\" \"$TOKEN\"\nprintf '%020000d\\n' 0\n```\n\n```bash hermetic:step id=second\nprintf 'adjacent-output\\n'\n```\n"
        );
        let receipt = repository
            .submit_version(&SubmitVersionRequest {
                project_id: project.id.clone(),
                session_id: session.id.clone(),
                target: SubmissionTarget::New {
                    title: "Results".into(),
                },
                markdown: markdown.into_bytes(),
                client_id: "fixture".into(),
                idempotency_key: "initial".into(),
                author: AuthorMetadata {
                    kind: AuthorKind::Import,
                    client_id: None,
                    display_name: None,
                },
                revision_explanation: None,
                suggested_initial_cwd: None,
            })
            .unwrap()
            .receipt()
            .clone();
        Self {
            temporary,
            database,
            capture_root,
            project_id: project.id,
            session_id: session.id,
            version_id: receipt.version_id,
            revision_id: revision.id,
            account,
            secrets,
        }
    }

    fn engine(&self) -> ExecutionEngine {
        ExecutionEngine::open_secure(&self.database, &self.capture_root, self.secrets.clone())
            .unwrap()
    }

    fn prepare(&self, engine: &mut ExecutionEngine) -> String {
        let mut settings = RunSettings::synthetic(self.temporary.path().to_str().unwrap());
        settings.synthetic_disposable = false;
        settings
            .environment_revision_id
            .clone_from(&self.revision_id);
        engine.prepare_run(&self.version_id, settings).unwrap().id
    }

    fn results(&self) -> ResultService {
        ResultService::open(&self.database, &self.capture_root, self.secrets.clone()).unwrap()
    }
}

fn execute_all(engine: &mut ExecutionEngine, run_id: &str) {
    engine
        .apply(OperatorIntent::Approve {
            run_id: run_id.into(),
            operator_id: "operator".into(),
            selection: StepSelection::All,
        })
        .unwrap();
    wait_for(engine, run_id, |engine| {
        let attempts = engine.list_attempts(run_id).unwrap();
        attempts.len() == 2 && attempts.iter().all(|attempt| attempt.ended_at.is_some())
    });
}

fn finish(engine: &mut ExecutionEngine, run_id: &str) {
    engine
        .apply(OperatorIntent::Finish {
            run_id: run_id.into(),
        })
        .unwrap();
    wait_for(engine, run_id, |engine| {
        engine.get_run(run_id).unwrap().lifecycle == RunLifecycle::Finished
    });
}

fn wait_for(
    engine: &mut ExecutionEngine,
    run_id: &str,
    predicate: impl Fn(&ExecutionEngine) -> bool,
) {
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).unwrap();
        if predicate(engine) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for run {run_id}"
        );
    }
}

fn selection(attempt_id: &str) -> AttemptDisclosureSelection {
    AttemptDisclosureSelection {
        attempt_id: attempt_id.into(),
        relative_byte_start: None,
        relative_byte_end: None,
        include_status_summary: true,
        include_manual_intervals: true,
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn exact_step_and_bundle_snapshots_are_fixed_isolated_revocable_and_export_safe() {
    let fixture = Fixture::new();
    let mut engine = fixture.engine();
    let run_id = fixture.prepare(&mut engine);
    execute_all(&mut engine, &run_id);
    let attempts = engine.list_attempts(&run_id).unwrap();

    let agent = AgentService::open(&fixture.database).unwrap();
    let first_client = agent
        .pair_client("receiver", std::slice::from_ref(&fixture.project_id))
        .unwrap();
    let second_client = agent
        .pair_client("other", std::slice::from_ref(&fixture.project_id))
        .unwrap();
    let request = DisclosureRequest {
        client_id: first_client.client.id.clone(),
        run_id: run_id.clone(),
        selections: vec![selection(&attempts[0].id)],
    };
    let withheld = agent
        .handle(
            &first_client.credential,
            AgentCommand::GetRunResults {
                run_id: run_id.clone(),
                disclosure_id: "guessed".into(),
                cursor: None,
            },
        )
        .unwrap_err();
    assert_eq!(withheld.failure().code, "results_withheld");

    let results = fixture.results();
    let preview = results.preview_disclosure(&request).unwrap();
    let preview_text = preview.payload.to_string();
    assert!(preview_text.contains("first"));
    assert!(!preview_text.contains("adjacent-output"));
    assert!(!preview_text.contains("stage07-secret-sentinel"));
    assert!(!preview_text.contains("hermetic-shell-"));
    assert!(!preview_text.contains("builtin source --"));
    assert!(preview_text.contains("fixed operator-approved snapshot"));
    let mut settings = results.retention_settings().unwrap();
    assert_eq!(settings.max_attempt_output_bytes, 1024 * 1024);
    settings.max_attempt_output_bytes = 0;
    assert!(results.update_retention_settings(&settings).is_err());
    settings.max_attempt_output_bytes = 5 * 1024 * 1024;
    assert!(results.update_retention_settings(&settings).is_err());
    settings.max_attempt_output_bytes = 1024 * 1024 + 1;
    assert!(results.update_retention_settings(&settings).is_err());
    settings.max_attempt_output_bytes = 2 * 1024 * 1024;
    results.update_retention_settings(&settings).unwrap();
    assert_eq!(
        results
            .retention_settings()
            .unwrap()
            .max_attempt_output_bytes,
        2 * 1024 * 1024
    );
    assert!(
        results
            .release_disclosure(&request, &preview.preview_digest)
            .is_err(),
        "an application limit change must invalidate an earlier preview"
    );
    let preview = results.preview_disclosure(&request).unwrap();
    let released = results
        .release_disclosure(&request, &preview.preview_digest)
        .unwrap();
    let page = agent
        .handle(
            &first_client.credential,
            AgentCommand::GetRunResults {
                run_id: run_id.clone(),
                disclosure_id: released.id.clone(),
                cursor: None,
            },
        )
        .unwrap();
    assert_eq!(page["payload_sha256"], preview.payload_sha256);
    let mut reconstructed = page["content_fragment"].as_str().unwrap().to_string();
    let mut cursor = page["next_cursor"].as_str().map(str::to_string);
    while let Some(next) = cursor {
        let following = agent
            .handle(
                &first_client.credential,
                AgentCommand::GetRunResults {
                    run_id: run_id.clone(),
                    disclosure_id: released.id.clone(),
                    cursor: Some(next),
                },
            )
            .unwrap();
        reconstructed.push_str(following["content_fragment"].as_str().unwrap());
        cursor = following["next_cursor"].as_str().map(str::to_string);
    }
    assert_eq!(
        reconstructed,
        serde_json::to_string(&preview.payload).unwrap()
    );

    let other = agent
        .handle(
            &second_client.credential,
            AgentCommand::GetRunResults {
                run_id: run_id.clone(),
                disclosure_id: released.id.clone(),
                cursor: None,
            },
        )
        .unwrap_err();
    assert_eq!(other.failure().code, "results_withheld");

    engine
        .apply(OperatorIntent::Approve {
            run_id: run_id.clone(),
            operator_id: "operator".into(),
            selection: StepSelection::One("first".into()),
        })
        .unwrap();
    wait_for(&mut engine, &run_id, |engine| {
        engine.list_attempts(&run_id).unwrap().len() == 3
            && engine
                .list_attempts(&run_id)
                .unwrap()
                .last()
                .unwrap()
                .ended_at
                .is_some()
    });
    let unchanged = agent
        .handle(
            &first_client.credential,
            AgentCommand::GetRunResults {
                run_id: run_id.clone(),
                disclosure_id: released.id.clone(),
                cursor: None,
            },
        )
        .unwrap();
    assert_eq!(unchanged["content_fragment"], page["content_fragment"]);

    let all_attempts = engine.list_attempts(&run_id).unwrap();
    let bundle_request = DisclosureRequest {
        client_id: first_client.client.id.clone(),
        run_id: run_id.clone(),
        selections: vec![
            selection(&all_attempts[0].id),
            selection(&all_attempts[1].id),
        ],
    };
    let bundle_preview = results.preview_disclosure(&bundle_request).unwrap();
    assert_eq!(bundle_preview.kind, "bundle");
    assert!(
        bundle_preview
            .payload
            .to_string()
            .contains("adjacent-output")
    );

    let export = results.preview_markdown_export(&run_id).unwrap();
    assert!(export.starts_with("---\nhermetic_export_version: 1\n"));
    assert!(export.contains("kind: hermetic_run"));
    assert!(export.contains("environment:\n  name: Export\n  variables:"));
    assert!(export.contains("name: MODE\n    secret_backed: false"));
    assert!(export.contains("name: TOKEN\n    secret_backed: true"));
    assert!(!export.contains("stage07-secret-sentinel"));
    assert!(!export.contains("stage07-literal-sentinel"));
    assert!(!export.contains(&fixture.account));
    assert!(!export.contains("hermetic-shell-"));
    assert!(!export.contains("builtin source --"));
    assert!(export.contains("\\u{001B}"));
    assert!(export.contains("````text"));
    let export_path = fixture.temporary.path().join("run.md");
    let export_hash = hex_sha256(export.as_bytes());
    results
        .write_markdown_export(&run_id, &export_path, &export_hash)
        .unwrap();
    assert_eq!(std::fs::read_to_string(export_path).unwrap(), export);

    let runbook_export = results.preview_runbook_export(&fixture.version_id).unwrap();
    assert!(runbook_export.starts_with("---\nhermetic_export_version: 1\n"));
    assert!(runbook_export.contains("kind: hermetic_runbook"));
    assert!(!runbook_export.contains("capture_state:"));
    assert!(!runbook_export.contains("Sanitized terminal transcript"));
    assert!(!runbook_export.contains("environment:"));
    let runbook_artifact = parse_runbook_export(&runbook_export).unwrap();
    assert_eq!(runbook_artifact.title, "Results");
    assert_eq!(runbook_artifact.suggested_initial_cwd, None);
    assert_eq!(runbook_artifact.origin_version_id, fixture.version_id);
    let runbook_export_path = fixture.temporary.path().join("runbook.md");
    results
        .write_runbook_export(
            &fixture.version_id,
            &runbook_export_path,
            &hex_sha256(runbook_export.as_bytes()),
        )
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(&runbook_export_path).unwrap(),
        runbook_export
    );
    assert!(
        results
            .write_runbook_export(
                &fixture.version_id,
                &runbook_export_path,
                &hex_sha256(runbook_export.as_bytes()),
            )
            .is_err()
    );

    let artifact = parse_runbook_export(&export).unwrap();
    assert_eq!(artifact.title, "Results");
    assert!(!artifact.markdown.contains("Sanitized terminal transcript"));
    assert_eq!(
        artifact.suggested_initial_cwd.as_deref(),
        Some(fixture.temporary.path().to_str().unwrap())
    );
    let mut tampered = export.clone();
    tampered = tampered.replacen("printf '\\033[31m", "printf 'changed-\\033[31m", 1);
    assert!(parse_runbook_export(&tampered).is_err());

    let imported = Repository::open(&fixture.database)
        .unwrap()
        .submit_version(&SubmitVersionRequest {
            project_id: fixture.project_id.clone(),
            session_id: fixture.session_id.clone(),
            target: SubmissionTarget::New {
                title: artifact.title,
            },
            markdown: artifact.markdown.into_bytes(),
            client_id: "local-import-test".into(),
            idempotency_key: "local-import".into(),
            author: AuthorMetadata {
                kind: AuthorKind::Import,
                client_id: None,
                display_name: Some("operator".into()),
            },
            revision_explanation: Some("local import without MCP".into()),
            suggested_initial_cwd: artifact.suggested_initial_cwd,
        })
        .unwrap()
        .receipt()
        .clone();
    engine
        .mark_reviewed(&imported.version_id, "operator")
        .unwrap();
    let mut imported_settings = RunSettings::synthetic(fixture.temporary.path().to_str().unwrap());
    imported_settings.synthetic_disposable = false;
    imported_settings.environment_revision_id = fixture.revision_id.clone();
    let imported_run = engine
        .prepare_run(&imported.version_id, imported_settings)
        .unwrap();
    execute_all(&mut engine, &imported_run.id);
    assert_eq!(engine.list_attempts(&imported_run.id).unwrap().len(), 2);

    results.revoke_disclosure(&released.id).unwrap();
    let revoked = agent
        .handle(
            &first_client.credential,
            AgentCommand::GetRunResults {
                run_id,
                disclosure_id: released.id,
                cursor: None,
            },
        )
        .unwrap_err();
    assert_eq!(revoked.failure().code, "disclosure_revoked");
}

#[test]
#[allow(clippy::too_many_lines)]
fn cleanup_requires_current_confirmation_protects_active_runs_and_resumes_jobs() {
    let fixture = Fixture::new();
    let mut engine = fixture.engine();
    let active_run = fixture.prepare(&mut engine);
    let results = fixture.results();
    let active_request = CleanupRequest {
        items: vec![CleanupItemRequest {
            run_id: active_run.clone(),
            mode: CleanupMode::FullRecord,
            delete_disclosures: true,
        }],
    };
    let active_plan = results.plan_cleanup(&active_request).unwrap();
    assert!(active_plan.items[0].active_protected);
    assert!(
        results
            .confirm_cleanup(&active_request, &active_plan.plan_digest)
            .unwrap_err()
            .to_string()
            .contains("protected")
    );

    execute_all(&mut engine, &active_run);
    finish(&mut engine, &active_run);
    let agent = AgentService::open(&fixture.database).unwrap();
    let client = agent
        .pair_client(
            "cleanup receiver",
            std::slice::from_ref(&fixture.project_id),
        )
        .unwrap();
    let attempt = engine.list_attempts(&active_run).unwrap()[0].clone();
    let disclosure_request = DisclosureRequest {
        client_id: client.client.id.clone(),
        run_id: active_run.clone(),
        selections: vec![selection(&attempt.id)],
    };
    let preview = results.preview_disclosure(&disclosure_request).unwrap();
    let disclosure = results
        .release_disclosure(&disclosure_request, &preview.preview_digest)
        .unwrap();

    let cleanup = CleanupRequest {
        items: vec![CleanupItemRequest {
            run_id: active_run.clone(),
            mode: CleanupMode::OutputOnly,
            delete_disclosures: true,
        }],
    };
    let cancelled_plan = results.plan_cleanup(&cleanup).unwrap();
    assert!(cancelled_plan.estimated_reclaimable_bytes > 0);
    assert!(
        results.get_disclosure(&disclosure.id).is_ok(),
        "planning/cancel changes nothing"
    );

    Connection::open(&fixture.database)
        .unwrap()
        .execute(
            "UPDATE runs SET revision = revision + 1 WHERE id = ?1",
            [&active_run],
        )
        .unwrap();
    assert!(
        results
            .confirm_cleanup(&cleanup, &cancelled_plan.plan_digest)
            .unwrap_err()
            .to_string()
            .contains("regenerate")
    );
    let current_plan = results.plan_cleanup(&cleanup).unwrap();

    let settings = RetentionSettings {
        maximum_age_days: Some(1),
        transcript_soft_limit_bytes: 1,
        per_run_warning_bytes: 1,
        free_space_warning_bytes: 1,
        max_attempt_output_bytes: 1024 * 1024,
    };
    results.update_retention_settings(&settings).unwrap();
    let pressure = results.retention_pressure().unwrap();
    assert!(pressure.cleanup_required);
    assert!(!pressure.automatic_deletion);
    assert!(results.get_disclosure(&disclosure.id).is_ok());

    let connection = Connection::open(&fixture.database).unwrap();
    let job_id = Uuid::new_v4().to_string();
    connection
        .execute(
            "INSERT INTO deletion_jobs(id, plan_digest, plan_json, state, created_at) VALUES (?1, ?2, ?3, 'confirmed', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![job_id, current_plan.plan_digest, serde_json::to_string(&current_plan).unwrap()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO deletion_job_items(job_id, ordinal, run_id, mode, delete_disclosures, state) VALUES (?1, 0, ?2, 'output_only', 1, 'pending')",
            params![job_id, active_run],
        )
        .unwrap();
    drop(connection);
    drop(results);

    let reopened = fixture.results();
    let resumed = reopened.resume_confirmed_jobs().unwrap();
    assert_eq!(resumed.len(), 1);
    assert_eq!(resumed[0].state, "completed");
    assert_eq!(
        reopened.jobs_for_plan(&current_plan.plan_digest).unwrap(),
        resumed
    );
    assert!(reopened.jobs_for_plan("invalid-digest").is_err());
    let deleted = agent
        .handle(
            &client.credential,
            AgentCommand::GetRunResults {
                run_id: active_run.clone(),
                disclosure_id: disclosure.id,
                cursor: None,
            },
        )
        .unwrap_err();
    assert_eq!(deleted.failure().code, "content_deleted");
    let connection = Connection::open(&fixture.database).unwrap();
    let chunks: u64 = connection
        .query_row(
            "SELECT count(*) FROM transcript_chunks WHERE run_id = ?1",
            [&active_run],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(chunks, 0);
    let remaining_run: u64 = connection
        .query_row(
            "SELECT count(*) FROM runs WHERE id = ?1",
            [&active_run],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining_run, 1, "output-only cleanup retains run metadata");
    assert_eq!(
        engine.get_run(&active_run).unwrap().advancement,
        AdvancementState::PausedStorage
    );

    let full = CleanupRequest {
        items: vec![CleanupItemRequest {
            run_id: active_run.clone(),
            mode: CleanupMode::FullRecord,
            delete_disclosures: false,
        }],
    };
    let full_plan = reopened.plan_cleanup(&full).unwrap();
    assert!(full_plan.items[0].version_preserved);
    assert!(!full_plan.items[0].external_keychain_entries_deleted);
    let full_job = reopened
        .confirm_cleanup(&full, &full_plan.plan_digest)
        .unwrap();
    assert_eq!(full_job.state, "completed");
    let connection = Connection::open(&fixture.database).unwrap();
    let remaining_run: u64 = connection
        .query_row(
            "SELECT count(*) FROM runs WHERE id = ?1",
            [&active_run],
            |row| row.get(0),
        )
        .unwrap();
    let remaining_version: u64 = connection
        .query_row(
            "SELECT count(*) FROM runbook_versions WHERE id = ?1",
            [&fixture.version_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining_run, 0);
    assert_eq!(remaining_version, 1);
}

#[allow(clippy::format_collect)]
fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
