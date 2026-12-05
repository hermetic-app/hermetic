use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::thread;
use std::time::{Duration, Instant};

use hermetic_agent::{AgentService, serve_socket};
use hermetic_core::model::{AuthorKind, AuthorMetadata, SubmissionTarget, SubmitVersionRequest};
use hermetic_core::repository::Repository;
use hermetic_engine::{ExecutionEngine, OperatorIntent, RunLifecycle, RunSettings, StepSelection};
use rmcp::model::CallToolRequestParams;
use rmcp::transport::{ConfigureCommandExt, TokioChildProcess};
use rmcp::{RoleClient, ServiceExt, service::RunningService};
use serde_json::{Map, Value, json};

const SOCKET_TEMP_ROOT: &str = if cfg!(target_os = "macos") {
    "/private/tmp"
} else {
    "/tmp"
};

fn arguments(value: &Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

async fn connect(
    executable: &str,
    socket: &std::path::Path,
    credential: &std::path::Path,
) -> Result<RunningService<RoleClient, ()>, Box<dyn Error>> {
    let transport = TokioChildProcess::new(tokio::process::Command::new(executable).configure(
        |command| {
            command
                .arg("--socket")
                .arg(socket)
                .arg("--credential-file")
                .arg(credential);
        },
    ))?;
    Ok(().serve(transport).await?)
}

async fn call(
    client: &RunningService<RoleClient, ()>,
    name: &'static str,
    input: Value,
) -> Result<Value, Box<dyn Error>> {
    let result = client
        .call_tool(CallToolRequestParams::new(name).with_arguments(arguments(&input)))
        .await?;
    Ok(result.structured_content.expect("structured tool response"))
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn official_client_submits_disconnects_reconnects_and_replays() -> Result<(), Box<dyn Error>>
{
    let temporary = tempfile::Builder::new()
        .prefix("hmcp-")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(SOCKET_TEMP_ROOT)?;
    let database = temporary.path().join("mcp.sqlite3");
    Repository::open(&database)?;
    let agent = AgentService::open(&database)?;
    let paired =
        agent.pair_client_to_file(temporary.path().join("clients"), "real SDK client", &[])?;
    let socket = temporary.path().join("agent.sock");
    let server_database = database.clone();
    let server_socket = socket.clone();
    thread::spawn(move || serve_socket(server_database, server_socket).expect("serve socket"));
    let deadline = Instant::now() + Duration::from_secs(2);
    while !socket.exists() {
        assert!(Instant::now() < deadline, "socket did not start");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let executable = env!("CARGO_BIN_EXE_hermetic-mcp");
    let client = connect(executable, &socket, &paired.path).await?;
    let server = client.peer_info().expect("server initialization metadata");
    let instructions = server.instructions.as_deref().expect("agent instructions");
    assert!(instructions.contains("human-supervised runbook handoff"));
    assert!(instructions.contains("reuse that same key only when retrying that identical request"));
    assert!(instructions.contains("human approval, execution, and disclosure remain distinct"));
    assert!(instructions.contains("get_run_results"));
    assert!(instructions.contains("service_unavailable"));
    assert!(instructions.contains("bash hermetic:step id=<identifier>"));
    assert!(instructions.contains("validate_runbook"));
    assert!(instructions.contains("If the user did not specify an execution directory"));
    assert!(instructions.contains("Otherwise omit it; do not guess"));
    assert!(instructions.contains("no authorized project with that exact name exists"));
    assert!(instructions.contains("Do not silently create a project for an ambiguous name"));
    assert!(instructions.contains("Command execution hygiene"));
    assert!(instructions.contains("may open a browser, URL, or GUI app"));
    assert!(instructions.contains("describe that side effect and its known destination"));
    assert!(instructions.contains("approval does not confine a command's external actions"));
    assert!(instructions.contains("git --no-pager diff"));
    assert!(instructions.contains("aws --no-cli-pager"));
    assert!(instructions.contains("Never invent a no-pager flag"));
    assert!(!instructions.contains("future operator disclosure snapshot"));
    let tools = client.list_all_tools().await?;
    let names: Vec<_> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert!(names.contains(&"submit_runbook"));
    assert!(names.contains(&"validate_runbook"));
    assert!(names.contains(&"list_run_disclosures"));
    assert!(names.contains(&"get_project"));
    let submit_description = tools
        .iter()
        .find(|tool| tool.name.as_ref() == "submit_runbook")
        .and_then(|tool| tool.description.as_deref())
        .expect("submit_runbook description");
    assert!(submit_description.contains("bash hermetic:step id=<identifier>"));
    assert!(submit_description.contains("ordinary `bash` fences are inert"));
    assert!(submit_description.contains("id=list-files"));
    for forbidden in [
        "approve",
        "execute",
        "terminal_input",
        "delete",
        "set_environment",
    ] {
        assert!(!names.contains(&forbidden));
    }

    let capabilities = call(&client, "get_capabilities", json!({})).await?;
    assert_eq!(
        capabilities["data"]["runbook_authoring"]["executable_fence_info"],
        "bash hermetic:step id=<identifier>"
    );
    assert_eq!(
        capabilities["data"]["runbook_authoring"]["step_id_pattern"],
        "[A-Za-z0-9][A-Za-z0-9_.-]{0,63}"
    );
    assert_eq!(
        capabilities["data"]["runbook_authoring"]["unmarked_fences_executable"],
        false
    );
    assert!(
        capabilities["data"]["runbook_authoring"]["example"]
            .as_str()
            .unwrap()
            .contains("id=list-files")
    );
    let markdown = "# MCP\n\n```bash hermetic:step id=inspect\nprintf 'submitted\\n'\n```\n";
    let validation = call(&client, "validate_runbook", json!({"markdown": markdown})).await?;
    assert_eq!(validation["ok"], true);
    assert_eq!(validation["data"]["valid"], true);
    assert_eq!(validation["data"]["execution_eligible"], true);
    assert_eq!(validation["data"]["steps"][0]["step_id"], "inspect");
    let invalid_validation = call(
        &client,
        "validate_runbook",
        json!({"markdown": "```bash hermetic:step\ntrue\n```\n"}),
    )
    .await?;
    assert_eq!(invalid_validation["data"]["valid"], false);
    assert_eq!(
        invalid_validation["data"]["findings"][0]["code"],
        "malformed_step_marker"
    );

    let project = call(
        &client,
        "create_project",
        json!({"name": "MCP project", "idempotency_key": "project-key"}),
    )
    .await?;
    assert_eq!(project["ok"], true);
    let project_id = project["data"]["project_id"].as_str().unwrap();
    let project_metadata = call(&client, "get_project", json!({"project_id": project_id})).await?;
    assert_eq!(project_metadata["ok"], true);
    assert_eq!(project_metadata["data"]["name"], "MCP project");
    let session = call(
        &client,
        "create_session",
        json!({"project_id": project_id, "title": "MCP session", "idempotency_key": "session-key"}),
    )
    .await?;
    let session_id = session["data"]["session_id"].as_str().unwrap();
    let submission_input = json!({
        "project_id": project_id,
        "session_id": session_id,
        "markdown": markdown,
        "idempotency_key": "submission-key",
        "title": "Submitted over MCP",
        "suggested_initial_cwd": "/tmp/mcp-suggested"
    });
    let submission = call(&client, "submit_runbook", submission_input.clone()).await?;
    assert_eq!(submission["ok"], true);
    assert_eq!(submission["data"]["review_status"], "pending");
    assert_eq!(
        submission["data"]["suggested_initial_cwd"],
        "/tmp/mcp-suggested"
    );
    let version_id = submission["data"]["version_id"].clone();
    let snapshot = call(
        &client,
        "get_runbook",
        json!({"version_id": version_id.clone()}),
    )
    .await?;
    assert_eq!(
        snapshot["data"]["suggested_initial_cwd"],
        "/tmp/mcp-suggested"
    );
    assert_eq!(
        validation["data"]["parser_version"],
        snapshot["data"]["parser_version"]
    );
    assert_eq!(
        validation["data"]["source_sha256"],
        snapshot["data"]["source_sha256"]
    );
    assert_eq!(validation["data"]["steps"], snapshot["data"]["steps"]);
    assert_eq!(validation["data"]["findings"], snapshot["data"]["findings"]);
    client.cancel().await?;

    let reconnected = connect(executable, &socket, &paired.path).await?;
    let replay = call(&reconnected, "submit_runbook", submission_input).await?;
    assert_eq!(replay["data"]["version_id"], version_id);
    assert_eq!(replay["data"]["outcome"], "replayed");
    let review = call(
        &reconnected,
        "get_review_status",
        json!({"version_id": version_id}),
    )
    .await?;
    assert_eq!(review["data"]["status"], "pending");
    reconnected.cancel().await?;

    let connection = rusqlite::Connection::open(database)?;
    let versions: u64 =
        connection.query_row("SELECT count(*) FROM runbook_versions", [], |row| {
            row.get(0)
        })?;
    let runs: u64 = connection.query_row("SELECT count(*) FROM runs", [], |row| row.get(0))?;
    assert_eq!(versions, 1);
    assert_eq!(runs, 0);
    Ok(())
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn cancelling_mcp_connection_does_not_cancel_operator_approved_run()
-> Result<(), Box<dyn Error>> {
    let temporary = tempfile::Builder::new()
        .prefix("hmcp-")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(SOCKET_TEMP_ROOT)?;
    let database = temporary.path().join("live.sqlite3");
    let repository = Repository::open(&database)?;
    let project = repository.create_project("Live project")?;
    let session = repository.create_session(&project.id, "Live session")?;
    let receipt = repository
        .submit_version(&SubmitVersionRequest {
            project_id: project.id.clone(),
            session_id: session.id,
            target: SubmissionTarget::New {
                title: "Slow run".into(),
            },
            markdown: b"```bash hermetic:step id=slow\nsleep 30\n```\n".to_vec(),
            client_id: "fixture".into(),
            idempotency_key: "slow-v1".into(),
            author: AuthorMetadata {
                kind: AuthorKind::Import,
                client_id: None,
                display_name: None,
            },
            revision_explanation: None,
            suggested_initial_cwd: None,
        })?
        .receipt()
        .clone();
    drop(repository);

    let mut engine = ExecutionEngine::open(&database)?;
    let run = engine.prepare_run(
        &receipt.version_id,
        RunSettings::synthetic(temporary.path().to_string_lossy().into_owned()),
    )?;
    engine.apply(OperatorIntent::Approve {
        run_id: run.id.clone(),
        operator_id: "operator".into(),
        selection: StepSelection::All,
    })?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        engine.poll(Duration::from_millis(20))?;
        if !engine.list_attempts(&run.id)?.is_empty() {
            break;
        }
        assert!(Instant::now() < deadline, "run did not dispatch");
    }

    let agent = AgentService::open(&database)?;
    let paired = agent.pair_client_to_file(
        temporary.path().join("clients"),
        "disconnect client",
        std::slice::from_ref(&project.id),
    )?;
    let socket = temporary.path().join("agent.sock");
    let server_database = database.clone();
    let server_socket = socket.clone();
    thread::spawn(move || serve_socket(server_database, server_socket).expect("serve socket"));
    let socket_deadline = Instant::now() + Duration::from_secs(2);
    while !socket.exists() {
        assert!(Instant::now() < socket_deadline, "socket did not start");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let client = connect(env!("CARGO_BIN_EXE_hermetic-mcp"), &socket, &paired.path).await?;
    let status = call(&client, "get_run_status", json!({"run_id": run.id})).await?;
    assert_eq!(status["ok"], true);
    assert_eq!(status["data"]["results"], "withheld");
    assert_eq!(status["data"]["available_disclosure_count"], 0);
    let none = call(&client, "list_run_disclosures", json!({"run_id": run.id})).await?;
    assert_eq!(none["data"]["items"].as_array().unwrap().len(), 0);
    let withheld = call(
        &client,
        "get_run_results",
        json!({"run_id": run.id, "disclosure_id": "guessed-disclosure"}),
    )
    .await?;
    assert_eq!(withheld["ok"], false);
    assert_eq!(withheld["error"]["code"], "results_withheld");
    let payload = serde_json::to_string(&json!({
        "schema": "hermetic-disclosure-1",
        "run_id": run.id,
        "attempts": [{"attempt_id": "fixed", "transcript": "operator approved"}],
    }))?;
    let payload_bytes = payload.len();
    let disclosure_id = "real-sdk-disclosure";
    rusqlite::Connection::open(&database)?.execute(
        "INSERT INTO result_disclosures(id, client_id, project_id, run_id, version_id, kind, payload_json, payload_sha256, preview_digest, payload_bytes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'step', ?6, 'fixed-sha256', 'fixed-preview', ?7, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        rusqlite::params![disclosure_id, paired.client.id, project.id, run.id, receipt.version_id, payload, payload_bytes],
    )?;
    let other = agent.pair_client("other disclosure client", std::slice::from_ref(&project.id))?;
    rusqlite::Connection::open(&database)?.execute(
        "INSERT INTO result_disclosures(id, client_id, project_id, run_id, version_id, kind, payload_json, payload_sha256, preview_digest, payload_bytes, created_at)
         VALUES ('other-client-disclosure', ?1, ?2, ?3, ?4, 'step', ?5, 'other-sha256', 'other-preview', ?6, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        rusqlite::params![other.client.id, project.id, run.id, receipt.version_id, payload, payload_bytes],
    )?;
    let available_status = call(&client, "get_run_status", json!({"run_id": run.id})).await?;
    assert_eq!(available_status["data"]["results"], "available");
    assert_eq!(available_status["data"]["available_disclosure_count"], 1);
    let disclosures = call(&client, "list_run_disclosures", json!({"run_id": run.id})).await?;
    assert_eq!(disclosures["data"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        disclosures["data"]["items"][0]["disclosure_id"],
        disclosure_id
    );
    assert_eq!(disclosures["data"]["items"][0]["fixed_snapshot"], true);
    let runs = call(
        &client,
        "list_runs",
        json!({"version_id": receipt.version_id}),
    )
    .await?;
    assert_eq!(runs["data"]["items"][0]["results"], "available");
    assert_eq!(runs["data"]["items"][0]["available_disclosure_count"], 1);
    let released = call(
        &client,
        "get_run_results",
        json!({"run_id": run.id, "disclosure_id": disclosure_id}),
    )
    .await?;
    assert_eq!(released["ok"], true);
    assert_eq!(released["data"]["content_fragment"], payload);
    rusqlite::Connection::open(&database)?.execute(
        "UPDATE result_disclosures SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        [disclosure_id],
    )?;
    let revoked = call(
        &client,
        "get_run_results",
        json!({"run_id": run.id, "disclosure_id": disclosure_id}),
    )
    .await?;
    assert_eq!(revoked["error"]["code"], "disclosure_revoked");
    let after_revoke = call(&client, "list_run_disclosures", json!({"run_id": run.id})).await?;
    assert_eq!(after_revoke["data"]["items"].as_array().unwrap().len(), 0);
    let withheld_status = call(&client, "get_run_status", json!({"run_id": run.id})).await?;
    assert_eq!(withheld_status["data"]["results"], "withheld");
    client.cancel().await?;
    let start_deadline = Instant::now() + Duration::from_secs(3);
    while engine.get_run(&run.id)?.lifecycle == RunLifecycle::Starting {
        engine.poll(Duration::from_millis(20))?;
        assert!(
            Instant::now() < start_deadline,
            "run did not leave Starting after MCP client cancellation"
        );
    }
    assert_eq!(engine.get_run(&run.id)?.lifecycle, RunLifecycle::Active);
    engine.apply(OperatorIntent::Terminate {
        run_id: run.id.clone(),
    })?;
    let cleanup_deadline = Instant::now() + Duration::from_secs(3);
    while engine.get_run(&run.id)?.lifecycle == RunLifecycle::Active {
        engine.poll(Duration::from_millis(20))?;
        if Instant::now() >= cleanup_deadline {
            engine.apply(OperatorIntent::ForceKill {
                run_id: run.id.clone(),
            })?;
            break;
        }
    }
    Ok(())
}
