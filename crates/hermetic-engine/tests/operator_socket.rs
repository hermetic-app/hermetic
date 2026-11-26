#![cfg(target_os = "macos")]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

struct Service(Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn call(socket: &std::path::Path, credential: &str, mut request: Value) -> Value {
    request["request_id"] = json!(uuid::Uuid::new_v4().to_string());
    if request.get("protocol_version").is_none() {
        request["protocol_version"] = json!(1);
    }
    request["credential"] = json!(credential);
    let mut stream = UnixStream::connect(socket).expect("operator service socket");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    serde_json::to_writer(&mut stream, &request).unwrap();
    stream.write_all(b"\n").unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

#[test]
fn authenticated_service_survives_frontend_disconnect_and_polls_run() {
    let temporary = tempfile::tempdir().unwrap();
    let private = temporary.path().join("private");
    let socket = private.join("operator.sock");
    let credential_file = private.join("operator.credential");
    let child = Command::new(env!("CARGO_BIN_EXE_operator-bridge"))
        .arg(temporary.path().join("hermetic.sqlite3"))
        .arg(temporary.path().join("captures"))
        .arg("--fake-secrets")
        .arg("--operator-socket")
        .arg(&socket)
        .arg("--operator-credential-file")
        .arg(&credential_file)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut service = Service(child);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !socket.exists() && Instant::now() < deadline {
        if let Some(status) = service.0.try_wait().unwrap() {
            panic!("operator service exited early: {status}");
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(socket.exists(), "operator socket was not created");
    let credential = std::fs::read_to_string(&credential_file).unwrap();
    let wrong = call(&socket, "hmcp_wrong", json!({"type": "projects"}));
    assert_eq!(wrong["ok"], false);
    assert_eq!(wrong["error"], "operator authentication failed");
    let unsupported = call(
        &socket,
        &credential,
        json!({"type": "projects", "protocol_version": 2}),
    );
    assert_eq!(unsupported["ok"], false);
    assert_eq!(
        unsupported["error"],
        "unsupported operator protocol version"
    );
    assert_eq!(unsupported["protocol_version"], 1);
    let created = call(&socket, &credential, json!({"type": "bootstrap_demo"}));
    assert_eq!(created["ok"], true, "{created}");
    let ids = &created["data"];
    let markdown =
        "# Service lifetime\n\n```bash hermetic:step id=wait\nsleep 1\nprintf 'finished\\n'\n```\n";
    let version = call(
        &socket,
        &credential,
        json!({
            "type": "submit_operator_version",
            "project_id": ids["project_id"],
            "session_id": ids["session_id"],
            "runbook_id": ids["runbook_id"],
            "markdown": markdown,
            "explanation": "synthetic service test",
            "operator_id": "test-operator"
        }),
    );
    assert_eq!(version["ok"], true, "{version}");
    let version_id = version["data"]["receipt"]["version_id"].as_str().unwrap();
    let review = call(
        &socket,
        &credential,
        json!({
            "type": "mark_reviewed", "version_id": version_id, "operator_id": "test-operator"
        }),
    );
    assert_eq!(review["ok"], true, "{review}");
    let prepared = call(
        &socket,
        &credential,
        json!({
            "type": "prepare_run", "version_id": version_id,
            "environment_revision_id": ids["environment_revision_id"],
            "initial_cwd": temporary.path().to_str().unwrap()
        }),
    );
    assert_eq!(prepared["ok"], true, "{prepared}");
    let run_id = prepared["data"]["id"].as_str().unwrap();
    let approved = call(
        &socket,
        &credential,
        json!({
            "type": "approve", "run_id": run_id, "operator_id": "test-operator",
            "scope": {"scope": "one", "step_id": "wait"}
        }),
    );
    assert_eq!(approved["ok"], true, "{approved}");
    // Every call used a new connection. No frontend remains connected while the command runs.
    thread::sleep(Duration::from_secs(2));
    assert!(
        service.0.try_wait().unwrap().is_none(),
        "service exited on disconnect"
    );
    let detail = call(
        &socket,
        &credential,
        json!({"type": "run_detail", "run_id": run_id}),
    );
    assert_eq!(detail["ok"], true, "{detail}");
    assert_eq!(
        detail["data"]["attempts"][0]["reported_status"], 0,
        "{detail}"
    );
}
