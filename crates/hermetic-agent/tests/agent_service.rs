use std::os::unix::fs::PermissionsExt;
use std::thread;
use std::time::{Duration, Instant};

use hermetic_agent::{
    AgentCommand, AgentRequest, AgentService, DiffView, call_socket, serve_socket,
};
use hermetic_core::model::{AuthorKind, AuthorMetadata, SubmissionTarget, SubmitVersionRequest};
use hermetic_core::repository::Repository;
use rusqlite::{Connection, params};
use serde_json::Value;

const SOCKET_TEMP_ROOT: &str = if cfg!(target_os = "macos") {
    "/private/tmp"
} else {
    "/tmp"
};

struct Fixture {
    temporary: tempfile::TempDir,
    database: std::path::PathBuf,
    project_a: String,
    project_b: String,
    session_a: String,
    session_b: String,
    initial_version: String,
}

impl Fixture {
    fn new() -> Self {
        let temporary = tempfile::Builder::new()
            .prefix("hmcp-")
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir_in(SOCKET_TEMP_ROOT)
            .unwrap();
        let database = temporary.path().join("agent.sqlite3");
        let repository = Repository::open(&database).unwrap();
        let project_a = repository.create_project("Granted").unwrap();
        let project_b = repository.create_project("Forbidden").unwrap();
        let session_a = repository
            .create_session(&project_a.id, "Allowed session")
            .unwrap();
        let session_b = repository
            .create_session(&project_b.id, "Other session")
            .unwrap();
        let initial = repository
            .submit_version(&SubmitVersionRequest {
                project_id: project_a.id.clone(),
                session_id: session_a.id.clone(),
                target: SubmissionTarget::New {
                    title: "Existing".into(),
                },
                markdown: b"# Existing\n\n```bash hermetic:step id=a\nprintf 'a\\n'\n```\n"
                    .to_vec(),
                client_id: "fixture".into(),
                idempotency_key: "fixture-v1".into(),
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
        drop(repository);
        Self {
            temporary,
            database,
            project_a: project_a.id,
            project_b: project_b.id,
            session_a: session_a.id,
            session_b: session_b.id,
            initial_version: initial.version_id,
        }
    }

    fn pair(&self, name: &str, projects: &[String]) -> (AgentService, String) {
        let service = AgentService::open(&self.database).unwrap();
        let pairing = service.pair_client(name, projects).unwrap();
        (service, pairing.credential.to_string())
    }
}

fn items(value: &Value) -> &[Value] {
    value["items"].as_array().unwrap()
}

fn durable_counts(database: &std::path::Path) -> Vec<u64> {
    let connection = Connection::open(database).unwrap();
    [
        "projects",
        "sessions",
        "runbooks",
        "runbook_versions",
        "submission_receipts",
        "mcp_operation_receipts",
        "runs",
    ]
    .iter()
    .map(|table| {
        connection
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    })
    .collect()
}

#[test]
fn validation_matches_submission_parser_without_durable_effects() {
    let fixture = Fixture::new();
    let (service, credential) = fixture.pair("validator", std::slice::from_ref(&fixture.project_a));
    let before = durable_counts(&fixture.database);
    let fixtures = [
        (
            "valid",
            "# Valid\n\n```bash hermetic:step id=list-files\nls -la\n```\n",
            true,
        ),
        (
            "invalid",
            "# Invalid\n\n```bash hermetic:step\nls -la\n```\n",
            false,
        ),
    ];

    let validations: Vec<_> = fixtures
        .iter()
        .map(|(_, markdown, _)| {
            service
                .handle(
                    &credential,
                    AgentCommand::ValidateRunbook {
                        markdown: (*markdown).into(),
                    },
                )
                .unwrap()
        })
        .collect();
    let oversized = service
        .handle(
            &credential,
            AgentCommand::ValidateRunbook {
                markdown: "x".repeat(2 * 1_024 * 1_024 + 1),
            },
        )
        .unwrap_err();
    assert_eq!(oversized.failure().code, "limit_exceeded");
    assert_eq!(
        durable_counts(&fixture.database),
        before,
        "validation must not create or update durable objects"
    );

    for ((name, markdown, expected_valid), validation) in fixtures.iter().zip(validations.iter()) {
        assert_eq!(validation["valid"], *expected_valid);
        let submission = service
            .handle(
                &credential,
                AgentCommand::SubmitRunbook {
                    project_id: fixture.project_a.clone(),
                    session_id: fixture.session_a.clone(),
                    markdown: (*markdown).into(),
                    idempotency_key: format!("validate-{name}"),
                    title: Some(format!("Validation {name}")),
                    runbook_id: None,
                    expected_parent_version_id: None,
                    revision_explanation: None,
                    suggested_initial_cwd: None,
                },
            )
            .unwrap();
        let snapshot = service
            .handle(
                &credential,
                AgentCommand::GetRunbook {
                    version_id: submission["version_id"].as_str().unwrap().into(),
                },
            )
            .unwrap();
        assert_eq!(validation["parser_version"], snapshot["parser_version"]);
        assert_eq!(validation["source_sha256"], snapshot["source_sha256"]);
        assert_eq!(validation["valid"], snapshot["valid"]);
        assert_eq!(
            validation["execution_eligible"],
            snapshot["execution_eligible"]
        );
        assert_eq!(validation["steps"], snapshot["steps"]);
        assert_eq!(validation["findings"], snapshot["findings"]);
    }
    assert_eq!(validations[0]["steps"][0]["step_id"], "list-files");
    assert_eq!(
        validations[1]["findings"][0]["code"],
        "malformed_step_marker"
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn paired_identity_and_guessed_ids_are_uniformly_isolated() {
    let fixture = Fixture::new();
    let (service, credential) = fixture.pair("client A", std::slice::from_ref(&fixture.project_a));
    let projects = service
        .handle(
            &credential,
            AgentCommand::ListProjects {
                cursor: None,
                page_size: None,
            },
        )
        .unwrap();
    assert_eq!(items(&projects).len(), 1);
    assert_eq!(items(&projects)[0]["id"], fixture.project_a);
    let project = service
        .handle(
            &credential,
            AgentCommand::GetProject {
                project_id: fixture.project_a.clone(),
            },
        )
        .unwrap();
    assert_eq!(project["name"], "Granted");
    assert_eq!(project["session_count"], 1);
    assert_eq!(project["runbook_count"], 1);
    service
        .handle(
            &credential,
            AgentCommand::CreateProject {
                name: "Second grant".into(),
                idempotency_key: "second-project".into(),
            },
        )
        .unwrap();
    let first_page = service
        .handle(
            &credential,
            AgentCommand::ListProjects {
                cursor: None,
                page_size: Some(1),
            },
        )
        .unwrap();
    let cursor = first_page["next_cursor"]
        .as_str()
        .expect("opaque next cursor");
    assert_ne!(cursor, "1");
    let second_page = service
        .handle(
            &credential,
            AgentCommand::ListProjects {
                cursor: Some(cursor.into()),
                page_size: Some(1),
            },
        )
        .unwrap();
    assert_eq!(items(&second_page).len(), 1);

    let session_error = service
        .handle(
            &credential,
            AgentCommand::ListRunbooks {
                session_id: fixture.session_b.clone(),
                cursor: None,
                page_size: None,
            },
        )
        .unwrap_err();
    let random_error = service
        .handle(
            &credential,
            AgentCommand::GetRunbook {
                version_id: "guessed-version".into(),
            },
        )
        .unwrap_err();
    let project_error = service
        .handle(
            &credential,
            AgentCommand::GetProject {
                project_id: fixture.project_b.clone(),
            },
        )
        .unwrap_err();
    assert_eq!(session_error.failure().code, "not_found_or_forbidden");
    assert_eq!(random_error.failure().code, "not_found_or_forbidden");
    assert_eq!(project_error.failure().code, "not_found_or_forbidden");
    let client_id = service
        .list_clients()
        .unwrap()
        .into_iter()
        .find(|client| client.display_name == "client A")
        .unwrap()
        .id;
    service
        .update_grants(
            &client_id,
            &[fixture.project_a.clone(), fixture.project_b.clone()],
        )
        .unwrap();
    let newly_granted = service
        .handle(
            &credential,
            AgentCommand::GetProject {
                project_id: fixture.project_b.clone(),
            },
        )
        .unwrap();
    assert_eq!(newly_granted["name"], "Forbidden");
    service
        .update_grants(&client_id, std::slice::from_ref(&fixture.project_a))
        .unwrap();
    assert!(
        service
            .handle(
                &credential,
                AgentCommand::GetProject {
                    project_id: fixture.project_b.clone(),
                },
            )
            .is_err()
    );
    assert_eq!(
        session_error.failure().message,
        random_error.failure().message
    );

    let second = service
        .pair_client("client B", std::slice::from_ref(&fixture.project_b))
        .unwrap();
    let error = service
        .handle(
            &second.credential,
            AgentCommand::GetRunbook {
                version_id: fixture.initial_version.clone(),
            },
        )
        .unwrap_err();
    assert_eq!(error.failure().code, "not_found_or_forbidden");
}

#[test]
fn idempotent_creation_and_submission_never_start_a_run() {
    let fixture = Fixture::new();
    let (service, credential) = fixture.pair("submitter", &[]);
    let create = AgentCommand::CreateProject {
        name: "Agent project".into(),
        idempotency_key: "project-1".into(),
    };
    let first = service.handle(&credential, create.clone()).unwrap();
    let replay = service.handle(&credential, create).unwrap();
    assert_eq!(first, replay);
    let conflict = service
        .handle(
            &credential,
            AgentCommand::CreateProject {
                name: "Changed".into(),
                idempotency_key: "project-1".into(),
            },
        )
        .unwrap_err();
    assert_eq!(conflict.failure().code, "idempotency_conflict");

    let project_id = first["project_id"].as_str().unwrap().to_string();
    let session = service
        .handle(
            &credential,
            AgentCommand::CreateSession {
                project_id: project_id.clone(),
                title: "Agent session".into(),
                idempotency_key: "session-1".into(),
            },
        )
        .unwrap();
    let session_id = session["session_id"].as_str().unwrap().to_string();
    let submit = AgentCommand::SubmitRunbook {
        project_id,
        session_id,
        markdown: "```bash hermetic:step id=only\nprintf 'safe\\n'\n```\n".into(),
        idempotency_key: "submit-1".into(),
        title: Some("Agent runbook".into()),
        runbook_id: None,
        expected_parent_version_id: None,
        revision_explanation: None,
        suggested_initial_cwd: Some("/tmp/client-suggested".into()),
    };
    let receipt = service.handle(&credential, submit.clone()).unwrap();
    let retry = service.handle(&credential, submit).unwrap();
    assert_eq!(receipt["version_id"], retry["version_id"]);
    assert_eq!(retry["outcome"], "replayed");
    assert_eq!(retry["suggested_initial_cwd"], "/tmp/client-suggested");

    let connection = Connection::open(&fixture.database).unwrap();
    let versions: u64 = connection
        .query_row(
            "SELECT count(*) FROM runbook_versions WHERE runbook_id = ?1",
            [receipt["runbook_id"].as_str().unwrap()],
            |row| row.get(0),
        )
        .unwrap();
    let runs: u64 = connection
        .query_row("SELECT count(*) FROM runs", [], |row| row.get(0))
        .unwrap();
    assert_eq!(versions, 1);
    assert_eq!(runs, 0, "submission must not start a shell or create a run");

    let oversized = service
        .handle(
            &credential,
            AgentCommand::SubmitRunbook {
                project_id: receipt["project_id"].as_str().unwrap().into(),
                session_id: receipt["session_id"].as_str().unwrap().into(),
                markdown: "x".repeat(2 * 1_024 * 1_024 + 1),
                idempotency_key: "oversized".into(),
                title: Some("Too large".into()),
                runbook_id: None,
                expected_parent_version_id: None,
                revision_explanation: None,
                suggested_initial_cwd: None,
            },
        )
        .unwrap_err();
    assert_eq!(oversized.failure().code, "limit_exceeded");
}

#[test]
fn stale_parent_diff_review_and_value_free_environment_contracts_hold() {
    let fixture = Fixture::new();
    let (service, credential) = fixture.pair("reviewer", std::slice::from_ref(&fixture.project_a));
    let repository = Repository::open(&fixture.database).unwrap();
    let runbook_id = repository
        .load_version(&fixture.initial_version)
        .unwrap()
        .runbook_id;
    let update = |key: &str, parent: &str, command: &str| AgentCommand::SubmitRunbook {
        project_id: fixture.project_a.clone(),
        session_id: fixture.session_a.clone(),
        markdown: format!("```bash hermetic:step id=a\n{command}\n```\n"),
        idempotency_key: key.into(),
        title: None,
        runbook_id: Some(runbook_id.clone()),
        expected_parent_version_id: Some(parent.into()),
        revision_explanation: Some("test update".into()),
        suggested_initial_cwd: None,
    };
    let newer = service
        .handle(
            &credential,
            update("update-1", &fixture.initial_version, "printf 'new\\n'"),
        )
        .unwrap();
    let newer_id = newer["version_id"].as_str().unwrap();
    let stale = service
        .handle(
            &credential,
            update("update-stale", &fixture.initial_version, "true"),
        )
        .unwrap_err();
    assert_eq!(stale.failure().code, "version_conflict");
    let diff = service
        .handle(
            &credential,
            AgentCommand::CompareVersions {
                runbook_id,
                before_version_id: fixture.initial_version.clone(),
                after_version_id: newer_id.into(),
                view: DiffView::Commands,
            },
        )
        .unwrap();
    assert_eq!(diff["commands_changed"], true);
    assert_eq!(
        service
            .handle(
                &credential,
                AgentCommand::GetReviewStatus {
                    version_id: newer_id.into()
                }
            )
            .unwrap()["status"],
        "pending"
    );
    drop(repository);

    let connection = Connection::open(&fixture.database).unwrap();
    connection.execute("INSERT INTO version_reviews(version_id, operator_id, reviewed_at) VALUES (?1, 'operator', 'now')", [newer_id]).unwrap();
    connection.execute("INSERT INTO environments(id, project_id, name, current_revision_id, created_at) VALUES ('env', ?1, 'Visible schema', NULL, 'now')", [&fixture.project_a]).unwrap();
    connection.execute("INSERT INTO environment_revisions(id, environment_id, revision, key_id, nonce, encrypted_payload, created_at) VALUES ('env-r1', 'env', 1, 'hidden-key-id', ?1, ?2, 'now')", params![vec![0_u8; 12], b"hidden-encrypted-value".to_vec()]).unwrap();
    connection
        .execute(
            "UPDATE environments SET current_revision_id = 'env-r1' WHERE id = 'env'",
            [],
        )
        .unwrap();
    connection.execute("INSERT INTO environment_entry_index(revision_id, name, secret_backed) VALUES ('env-r1', 'API_TOKEN', 1), ('env-r1', 'MODE', 0)", []).unwrap();
    drop(connection);
    assert_eq!(
        service
            .handle(
                &credential,
                AgentCommand::GetReviewStatus {
                    version_id: newer_id.into()
                }
            )
            .unwrap()["status"],
        "reviewed"
    );
    let schema = service
        .handle(
            &credential,
            AgentCommand::GetEnvironmentSchema {
                environment_id: "env".into(),
            },
        )
        .unwrap();
    let encoded = schema.to_string();
    assert!(encoded.contains("API_TOKEN"));
    assert!(encoded.contains("secret_backed"));
    assert!(!encoded.contains("hidden-key-id"));
    assert!(!encoded.contains("hidden-encrypted-value"));
    assert!(!encoded.contains("account"));
    assert!(!encoded.contains("value\""));
}

#[test]
fn owner_only_socket_reconnects_and_revocation_does_not_touch_runs() {
    let fixture = Fixture::new();
    let service = AgentService::open(&fixture.database).unwrap();
    let pairing = service
        .pair_client("socket client", std::slice::from_ref(&fixture.project_a))
        .unwrap();
    let credential = pairing.credential.to_string();
    let socket = fixture.temporary.path().join("agent.sock");
    let database = fixture.database.clone();
    let socket_for_thread = socket.clone();
    let request = AgentRequest {
        credential: credential.clone(),
        command: AgentCommand::GetCapabilities,
    };
    let unavailable =
        call_socket(fixture.temporary.path().join("missing.sock"), &request).unwrap_err();
    assert_eq!(unavailable.failure().code, "service_unavailable");
    thread::spawn(move || serve_socket(database, socket_for_thread).unwrap());
    let deadline = Instant::now() + Duration::from_secs(2);
    while !socket.exists() {
        assert!(Instant::now() < deadline, "socket did not start");
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        std::fs::metadata(&socket).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(call_socket(&socket, &request).unwrap().ok);
    assert!(
        call_socket(&socket, &request).unwrap().ok,
        "a new connection must reauthenticate and succeed"
    );
    service.revoke_client(&pairing.client.id).unwrap();
    let denied = call_socket(&socket, &request).unwrap();
    assert!(!denied.ok);
    assert_eq!(denied.error.unwrap().code, "not_found_or_forbidden");
}
