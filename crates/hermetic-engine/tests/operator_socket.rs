#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::io::{BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde_json::{Value, json};

struct Service(Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

enum FixtureService {
    Direct(Service),
    #[cfg(target_os = "linux")]
    Supervised(UserUnit),
}

impl FixtureService {
    fn start(root: &Path, fake: bool) -> Self {
        #[cfg(target_os = "linux")]
        if !fake && std::env::var("HERMETIC_TEST_SYSTEMD").as_deref() == Ok("1") {
            return Self::Supervised(UserUnit::start(root));
        }
        Self::Direct(spawn_fixture(root, fake))
    }

    fn assert_running(&mut self) {
        match self {
            Self::Direct(service) => {
                assert!(
                    service.0.try_wait().unwrap().is_none(),
                    "operator bridge exited"
                );
            }
            #[cfg(target_os = "linux")]
            Self::Supervised(unit) => assert!(unit.pid() > 0, "operator unit has no main PID"),
        }
    }

    fn crash_and_restart(&mut self, root: &Path, fake: bool) {
        match self {
            Self::Direct(service) => {
                service.0.kill().unwrap();
                service.0.wait().unwrap();
                *service = spawn_fixture(root, fake);
            }
            #[cfg(target_os = "linux")]
            Self::Supervised(unit) => unit.crash_and_wait_for_restart(),
        }
    }
}

fn spawn_fixture(root: &Path, fake: bool) -> Service {
    Service(
        Command::new(env!("CARGO_BIN_EXE_operator-bridge"))
            .arg(root.join("hermetic.sqlite3"))
            .arg(root.join("captures"))
            .args(fake.then_some("--fake-secrets"))
            .arg("--operator-socket")
            .arg(root.join("ipc/operator.sock"))
            .arg("--operator-credential-file")
            .arg(root.join("ipc/operator.credential"))
            .arg("--mcp-socket")
            .arg(root.join("agent-service.sock"))
            .arg("--credential-root")
            .arg(root.join("mcp-clients"))
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    )
}

#[cfg(target_os = "linux")]
struct UserUnit(String);

#[cfg(target_os = "linux")]
impl UserUnit {
    fn start(root: &Path) -> Self {
        let unit = Self(hermetic_service_supervision::service_unit_name(root));
        let helper = root.join("fixture-operator-bridge");
        std::fs::copy(env!("CARGO_BIN_EXE_operator-bridge"), &helper).unwrap();
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o700)).unwrap();
        let ensure = || {
            let mut command = Command::new(&helper);
            command.arg("--ensure-service").arg(root);
            command
        };
        let output = ensure().output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let first_pid = unit.pid();
        assert!(first_pid > 0);
        let output = ensure().output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(unit.pid(), first_pid);
        let mismatch = ensure()
            .env("HERMETIC_OPERATOR_RUNTIME_ROOT", root)
            .env("HERMETIC_OPERATOR_FAKE_SECRETS", "1")
            .output()
            .unwrap();
        assert!(!mismatch.status.success());
        assert!(String::from_utf8_lossy(&mismatch.stderr).contains("configuration changed"));
        assert_eq!(unit.pid(), first_pid);
        unit
    }

    fn replacement(root: &Path) -> std::path::PathBuf {
        let replacement = root.join("replacement-operator-bridge");
        std::fs::copy(root.join("fixture-operator-bridge"), &replacement).unwrap();
        std::fs::OpenOptions::new()
            .append(true)
            .open(&replacement)
            .unwrap()
            .write_all(b"fixture upgrade marker")
            .unwrap();
        replacement
    }

    fn systemctl(&self, arguments: &[&str]) -> std::process::Output {
        Command::new("/usr/bin/systemctl")
            .arg("--user")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .args(arguments)
            .arg(&self.0)
            .output()
            .unwrap()
    }

    fn pid(&self) -> i32 {
        let output = self.systemctl(&["show", "--value", "--property=MainPID"]);
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .unwrap_or(0)
    }

    fn crash_and_wait_for_restart(&self) {
        let old_pid = self.pid();
        assert!(old_pid > 0);
        let output = self.systemctl(&["kill", "--kill-whom=main", "--signal=SIGKILL"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let pid = self.pid();
            if pid > 0 && pid != old_pid {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "systemd did not replace the crashed bridge"
            );
            thread::sleep(Duration::from_millis(100));
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for UserUnit {
    fn drop(&mut self) {
        let _ = self.systemctl(&["stop"]);
    }
}

fn call(socket: &std::path::Path, credential: &str, mut request: Value) -> Value {
    request["request_id"] = json!(uuid::Uuid::new_v4().to_string());
    if request.get("idempotency_key").is_none() {
        request["idempotency_key"] = json!(uuid::Uuid::new_v4().to_string());
    }
    if request.get("protocol_version").is_none() {
        request["protocol_version"] = json!(2);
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
    exercise_socket_service(true);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "run in a disposable GNOME Keyring session with scripts/test-linux-secret-service.sh"]
fn linux_secret_service_retains_capture_across_bridge_restart() {
    assert_eq!(
        std::env::var("HERMETIC_TEST_ISOLATED_KEYRING").as_deref(),
        Ok("1")
    );
    exercise_socket_service(false);
}

#[allow(clippy::too_many_lines)]
fn exercise_socket_service(fake: bool) {
    let temporary = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(if cfg!(target_os = "macos") {
            "/private/tmp"
        } else {
            "/tmp"
        })
        .unwrap();
    let root = temporary.path().canonicalize().unwrap();
    let private = root.join("ipc");
    let socket = private.join("operator.sock");
    let credential_file = private.join("operator.credential");
    let mcp_socket = root.join("agent-service.sock");
    let client_root = root.join("mcp-clients");
    let mut service = FixtureService::start(&root, fake);
    let deadline = Instant::now() + Duration::from_secs(10);
    while UnixStream::connect(&socket).is_err() && Instant::now() < deadline {
        service.assert_running();
        thread::sleep(Duration::from_millis(20));
    }
    assert!(socket.exists(), "operator socket was not created");
    for (path, mode) in [
        (&private, 0o700),
        (&socket, 0o600),
        (&credential_file, 0o600),
    ] {
        let metadata = std::fs::symlink_metadata(path).unwrap();
        assert_eq!(metadata.mode() & 0o777, mode);
        assert_eq!(metadata.uid(), unsafe { libc::geteuid() });
    }
    let credential = std::fs::read_to_string(&credential_file).unwrap();
    let wrong = call(&socket, "hmcp_wrong", json!({"type": "projects"}));
    assert_eq!(wrong["ok"], false);
    assert_eq!(wrong["error"], "operator authentication failed");
    let unsupported = call(
        &socket,
        &credential,
        json!({"type": "projects", "protocol_version": 3}),
    );
    assert_eq!(unsupported["ok"], false);
    assert_eq!(
        unsupported["error"],
        "unsupported operator protocol version"
    );
    assert_eq!(unsupported["protocol_version"], 2);
    let service_info = call(&socket, &credential, json!({"type": "service_info"}));
    assert_eq!(service_info["ok"], true);
    assert_eq!(service_info["data"]["protocol_version"], 2);
    assert_eq!(service_info["data"]["upgrade_contract_version"], 1);
    let revision = call(&socket, &credential, json!({"type": "navigation_revision"}));
    assert_eq!(revision["ok"], true, "{revision}");
    let before = revision["data"]["revision"].as_u64().unwrap();
    let created = thread::scope(|scope| {
        let waiting = scope.spawn(|| {
            call(
                &socket,
                &credential,
                json!({"type": "watch_navigation", "after_revision": before}),
            )
        });
        let created = call(&socket, &credential, json!({"type": "bootstrap_demo"}));
        let changed = waiting.join().unwrap();
        assert_eq!(changed["ok"], true, "{changed}");
        assert_eq!(changed["data"]["changed"], true);
        assert!(changed["data"]["revision"].as_u64().unwrap() > before);
        created
    });
    assert_eq!(created["ok"], true, "{created}");
    let ids = &created["data"];
    let empty_project = call(
        &socket,
        &credential,
        json!({"type": "create_project", "name": "empty environment fixture"}),
    );
    assert_eq!(empty_project["ok"], true, "{empty_project}");
    let empty_project_id = &empty_project["data"]["id"];
    let first_choices = call(
        &socket,
        &credential,
        json!({"type": "environment_choices", "project_id": empty_project_id}),
    );
    assert_eq!(first_choices["ok"], true, "{first_choices}");
    assert_eq!(first_choices["data"].as_array().unwrap().len(), 1);
    assert_eq!(first_choices["data"][0]["name"], "default");
    let default_revision_id = first_choices["data"][0]["current_revision_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let descriptors = call(
        &socket,
        &credential,
        json!({"type": "environment_descriptors", "project_id": empty_project_id}),
    );
    assert_eq!(descriptors["ok"], true, "{descriptors}");
    assert_eq!(descriptors["data"][0]["variables"], json!([]));
    assert_eq!(
        descriptors["data"][0]["environment"]["current_revision_id"],
        default_revision_id
    );
    let repeated_choices = call(
        &socket,
        &credential,
        json!({"type": "environment_choices", "project_id": empty_project_id}),
    );
    assert_eq!(repeated_choices["data"], first_choices["data"]);
    let descriptor_project = call(
        &socket,
        &credential,
        json!({"type": "create_project", "name": "descriptor-first fixture"}),
    );
    assert_eq!(descriptor_project["ok"], true, "{descriptor_project}");
    let descriptor_project_id = &descriptor_project["data"]["id"];
    let first_descriptors = call(
        &socket,
        &credential,
        json!({"type": "environment_descriptors", "project_id": descriptor_project_id}),
    );
    assert_eq!(first_descriptors["ok"], true, "{first_descriptors}");
    assert_eq!(first_descriptors["data"].as_array().unwrap().len(), 1);
    assert_eq!(
        first_descriptors["data"][0]["environment"]["name"],
        "default"
    );
    assert_eq!(first_descriptors["data"][0]["variables"], json!([]));
    let descriptor_choices = call(
        &socket,
        &credential,
        json!({"type": "environment_choices", "project_id": descriptor_project_id}),
    );
    assert_eq!(
        descriptor_choices["data"][0]["current_revision_id"],
        first_descriptors["data"][0]["environment"]["current_revision_id"]
    );
    let paired = call(
        &socket,
        &credential,
        json!({"type": "pair_client", "display_name": "socket fixture",
            "project_ids": [ids["project_id"]]}),
    );
    assert_eq!(paired["ok"], true, "{paired}");
    let client_id = paired["data"]["client"]["id"].as_str().unwrap();
    let setup = call(
        &socket,
        &credential,
        json!({"type": "client_configuration", "client_id": client_id}),
    );
    assert_eq!(setup["ok"], true, "{setup}");
    assert_eq!(setup["data"]["mcp_socket"], mcp_socket.to_str().unwrap());
    let client_file = client_root.join(format!("{client_id}.credential"));
    assert_eq!(
        setup["data"]["credential_file"],
        client_file.to_str().unwrap()
    );
    let client_secret = std::fs::read_to_string(&client_file).unwrap();
    assert!(!setup.to_string().contains(client_secret.trim()));
    let no_grants = call(
        &socket,
        &credential,
        json!({"type": "update_client_grants", "client_id": client_id, "project_ids": []}),
    );
    assert_eq!(no_grants["ok"], true);
    let listed = call(&socket, &credential, json!({"type": "clients"}));
    assert_eq!(listed["data"][0]["project_ids"], json!([]));
    let revoked_client = call(
        &socket,
        &credential,
        json!({"type": "revoke_client", "client_id": client_id}),
    );
    assert_eq!(revoked_client["ok"], true);
    assert!(!client_file.exists());
    let revoked_setup = call(
        &socket,
        &credential,
        json!({"type": "client_configuration", "client_id": client_id}),
    );
    assert_eq!(revoked_setup["ok"], false);
    let choices = call(
        &socket,
        &credential,
        json!({"type": "environment_choices", "project_id": ids["project_id"]}),
    );
    assert_eq!(choices["ok"], true, "{choices}");
    assert_eq!(choices["data"].as_array().unwrap().len(), 1);
    assert_eq!(
        choices["data"][0]["current_revision_id"],
        ids["environment_revision_id"]
    );
    assert!(choices["data"][0].get("variables").is_none());
    let synthetic_secret = "SYNTHETIC_ENVIRONMENT_VALUE_27";
    let created_environment = call(
        &socket,
        &credential,
        json!({"type": "create_environment", "project_id": ids["project_id"],
        "name": "tauri fixture", "entries": [
            {"name": "API_TEST", "value": synthetic_secret, "secret": true},
            {"name": "MODE_TEST", "value": "first", "secret": false}
        ]}),
    );
    assert_eq!(created_environment["ok"], true);
    let environment_id = created_environment["data"][0]["id"].as_str().unwrap();
    let first_revision = created_environment["data"][0]["current_revision_id"]
        .as_str()
        .unwrap();
    let descriptors = call(
        &socket,
        &credential,
        json!({"type": "environment_descriptors", "project_id": ids["project_id"]}),
    );
    assert_eq!(descriptors["ok"], true);
    let selected = descriptors["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["environment"]["id"] == environment_id)
        .unwrap();
    assert!(selected["variables"].to_string().contains("API_TEST"));
    assert!(!selected.to_string().contains(synthetic_secret));
    assert!(!selected.to_string().contains("first"));
    let edited_environment = call(
        &socket,
        &credential,
        json!({"type": "edit_environment", "environment_id": environment_id,
        "expected_current_revision_id": first_revision,
        "entries": [
            {"name": "API_TEST", "value": "", "secret": true, "preserve_existing": true},
            {"name": "MODE_TEST", "value": "second", "secret": false}
        ]}),
    );
    assert_eq!(edited_environment["ok"], true);
    let second_revision = edited_environment["data"]["id"].as_str().unwrap();
    assert_ne!(first_revision, second_revision);
    let stale_environment = call(
        &socket,
        &credential,
        json!({"type": "duplicate_environment", "environment_id": environment_id,
            "expected_current_revision_id": first_revision, "name": "stale copy"}),
    );
    assert_eq!(stale_environment["ok"], false);
    assert!(
        stale_environment["error"]
            .as_str()
            .unwrap()
            .contains("environment revision changed")
    );
    let duplicate = call(
        &socket,
        &credential,
        json!({"type": "duplicate_environment", "environment_id": environment_id,
            "expected_current_revision_id": second_revision, "name": "tauri copy"}),
    );
    assert_eq!(duplicate["ok"], true);
    let copied_id = duplicate["data"][0]["id"].as_str().unwrap();
    let plan = call(
        &socket,
        &credential,
        json!({"type": "plan_delete_environment", "environment_id": copied_id,
            "expected_current_revision_id": duplicate["data"][0]["current_revision_id"]}),
    );
    assert_eq!(plan["ok"], true);
    assert_eq!(plan["data"]["reference_count"], 0);
    let deleted = call(
        &socket,
        &credential,
        json!({"type": "confirm_delete_environment",
            "confirmation_token": plan["data"]["confirmation_token"]}),
    );
    assert_eq!(deleted["ok"], true);
    let receipts = Connection::open(temporary.path().join("hermetic.sqlite3")).unwrap();
    let digest: String = receipts
        .query_row(
            "SELECT command_sha256 FROM operator_effect_receipts WHERE idempotency_key IS NOT NULL ORDER BY created_at DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(digest.len(), 64);
    assert!(!digest.contains(synthetic_secret));
    let markdown = "# Service lifetime\n\n```bash hermetic:step id=wait\n[[ \"$API_TEST\" == 'SYNTHETIC_'\"ENVIRONMENT_VALUE_27\" ]] || return 41\nprintf 'secret display: %s\\n' \"$API_TEST\"\nprintf 'started\\n'\nsleep 1\nprintf 'finished\\n'\n```\n";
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
    let inspected = call(
        &socket,
        &credential,
        json!({"type": "version", "version_id": version_id}),
    );
    assert_eq!(inspected["ok"], true, "{inspected}");
    let steps = inspected["data"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| {
            json!({"step_id": step["step_id"], "execution_sha256": step["execution_sha256"]})
        })
        .collect::<Vec<_>>();
    let binding = json!({
        "source_sha256": inspected["data"]["source_sha256"],
        "ordered_steps": steps,
    });
    let changed_source = call(
        &socket,
        &credential,
        json!({"type": "mark_reviewed", "version_id": version_id,
        "operator_id": "test-operator", "expected_version": {
            "source_sha256": "stale-source", "ordered_steps": steps,
        }}),
    );
    assert_eq!(changed_source["ok"], false);
    assert!(
        changed_source["error"]
            .as_str()
            .unwrap()
            .contains("inspected")
    );
    let review = call(
        &socket,
        &credential,
        json!({
            "type": "mark_reviewed", "version_id": version_id, "operator_id": "test-operator",
            "expected_version": binding,
        }),
    );
    assert_eq!(review["ok"], true, "{review}");
    let changed_steps = call(
        &socket,
        &credential,
        json!({"type": "prepare_run", "version_id": version_id,
            "expected_version": {"source_sha256": inspected["data"]["source_sha256"], "ordered_steps": []},
            "environment_revision_id": ids["environment_revision_id"],
            "initial_cwd": temporary.path().to_str().unwrap()}),
    );
    assert_eq!(changed_steps["ok"], false);
    let prepared = call(
        &socket,
        &credential,
        json!({
            "type": "prepare_run", "version_id": version_id,
            "expected_version": binding,
            "environment_revision_id": second_revision,
            "initial_cwd": temporary.path().to_str().unwrap()
        }),
    );
    assert_eq!(prepared["ok"], true, "{prepared}");
    let run_id = prepared["data"]["id"].as_str().unwrap();
    let revision = prepared["data"]["revision"].as_u64().unwrap();
    let mut stale_settings = prepared["data"]["settings"].clone();
    stale_settings["initial_cwd"] = json!("/unexpected");
    let wrong_settings = call(
        &socket,
        &credential,
        json!({"type": "approve", "run_id": run_id, "operator_id": "test-operator",
            "scope": {"scope": "one", "step_id": "wait"},
            "expected_run_revision": revision,
            "expected_version_id": version_id,
            "expected_settings": stale_settings,
        }),
    );
    assert_eq!(wrong_settings["ok"], false);
    assert!(
        wrong_settings["error"]
            .as_str()
            .unwrap()
            .contains("settings differ")
    );
    let missing_revision = call(
        &socket,
        &credential,
        json!({
            "type": "approve", "run_id": run_id, "operator_id": "test-operator",
            "scope": {"scope": "one", "step_id": "wait"},
        }),
    );
    assert_eq!(missing_revision["ok"], false);
    assert!(
        missing_revision["error"]
            .as_str()
            .unwrap()
            .contains("precondition is required")
    );
    let stale = call(
        &socket,
        &credential,
        json!({
            "type": "approve", "run_id": run_id, "operator_id": "test-operator",
            "scope": {"scope": "one", "step_id": "wait"},
            "expected_run_revision": revision + 1,
        }),
    );
    assert_eq!(stale["ok"], false);
    assert!(
        stale["error"]
            .as_str()
            .unwrap()
            .contains("run revision changed")
    );
    let approved = call(
        &socket,
        &credential,
        json!({
            "type": "approve", "run_id": run_id, "operator_id": "test-operator",
            "scope": {"scope": "one", "step_id": "wait"},
            "expected_run_revision": revision,
            "expected_version_id": version_id,
            "expected_settings": prepared["data"]["settings"],
        }),
    );
    assert_eq!(approved["ok"], true, "{approved}");
    let competing = call(
        &socket,
        &credential,
        json!({
            "type": "approve", "run_id": run_id, "operator_id": "other-window",
            "scope": {"scope": "one", "step_id": "wait"},
            "expected_run_revision": revision,
        }),
    );
    assert_eq!(competing["ok"], false);
    assert!(
        competing["error"]
            .as_str()
            .unwrap()
            .contains("run revision changed")
    );
    let stale_gate = call(
        &socket,
        &credential,
        json!({"type": "intent", "run_id": run_id,
            "action": "manual_on", "expected_run_revision": revision}),
    );
    assert_eq!(stale_gate["ok"], false);
    assert!(
        stale_gate["error"]
            .as_str()
            .unwrap()
            .contains("run revision changed")
    );
    let blocked_input = call(
        &socket,
        &credential,
        json!({"type": "human_input", "run_id": run_id, "bytes_base64": "eA=="}),
    );
    assert_eq!(blocked_input["ok"], true);
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let events = call(
            &socket,
            &credential,
            json!({"type": "events_page", "run_id": run_id, "after_sequence": 0, "limit": 100}),
        );
        assert_eq!(events["ok"], true);
        if events["data"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|event| event["kind"] == "human_input_rejected")
        {
            break;
        }
        assert!(Instant::now() < deadline, "off-gate input was not rejected");
        thread::sleep(Duration::from_millis(20));
    }
    let invalid_page = call(
        &socket,
        &credential,
        json!({"type": "events_page", "run_id": run_id, "limit": 0}),
    );
    assert_eq!(invalid_page["ok"], false);
    let mut output = Value::Null;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        output = call(
            &socket,
            &credential,
            json!({"type": "live_output_page", "run_id": run_id, "after_sequence": 0, "max_bytes": 16384}),
        );
        assert_eq!(output["ok"], true, "{output}");
        if !output["data"]["frames"].as_array().unwrap().is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        !output["data"]["frames"].as_array().unwrap().is_empty(),
        "{output}"
    );
    assert!(
        output["data"]["latest_sequence"].as_u64().unwrap()
            >= output["data"]["next_sequence"].as_u64().unwrap()
    );
    let second_client = call(
        &socket,
        &credential,
        json!({"type": "live_output_page", "run_id": run_id, "after_sequence": 0, "max_bytes": 16384}),
    );
    assert_eq!(second_client["ok"], true, "{second_client}");
    assert_eq!(
        second_client["data"]["frames"][0],
        output["data"]["frames"][0]
    );
    let bad_stream = call(
        &socket,
        &credential,
        json!({"type": "live_output_page", "run_id": run_id, "stream_id": "stale", "after_sequence": 0, "max_bytes": 16384}),
    );
    assert_eq!(bad_stream["ok"], false);
    let legacy = call(
        &socket,
        &credential,
        json!({"type": "live_output", "run_id": run_id}),
    );
    assert_eq!(legacy["ok"], true, "{legacy}");
    let independent = call(
        &socket,
        &credential,
        json!({"type": "live_output_page", "run_id": run_id, "after_sequence": 0, "max_bytes": 16384}),
    );
    assert_eq!(
        independent["data"]["frames"][0],
        output["data"]["frames"][0]
    );
    // Every call used a new connection. No frontend remains connected while the command runs.
    thread::sleep(Duration::from_secs(2));
    service.assert_running();
    let unbounded = call(
        &socket,
        &credential,
        json!({"type": "run_detail", "run_id": run_id}),
    );
    assert_eq!(unbounded["ok"], false);
    let snapshot = call(
        &socket,
        &credential,
        json!({"type": "run_snapshot", "run_id": run_id}),
    );
    assert_eq!(snapshot["ok"], true, "{snapshot}");
    let transcript_page = call(
        &socket,
        &credential,
        json!({"type": "masked_transcript_page", "run_id": run_id, "after_byte": 0}),
    );
    assert_eq!(transcript_page["ok"], true, "{transcript_page}");
    assert!(transcript_page["data"]["total_bytes"].as_u64().unwrap() > 0);
    assert_eq!(
        transcript_page["data"]["next_byte"],
        transcript_page["data"]["total_bytes"]
    );
    let transcript = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        transcript_page["data"]["bytes_base64"].as_str().unwrap(),
    )
    .unwrap();
    let transcript = String::from_utf8(transcript).unwrap();
    assert!(transcript.contains("secret display: ***"));
    assert!(!transcript.contains(synthetic_secret));
    let past_end = call(
        &socket,
        &credential,
        json!({"type": "masked_transcript_page", "run_id": run_id, "after_byte": 999_999}),
    );
    assert_eq!(past_end["ok"], false);
    assert!(snapshot["data"].get("events").is_none());
    assert_eq!(
        snapshot["data"]["attempts"][0]["reported_status"], 0,
        "{snapshot}"
    );
    let mut cursor = 0;
    let mut received = Vec::new();
    loop {
        let page = call(
            &socket,
            &credential,
            json!({"type": "events_page", "run_id": run_id, "after_sequence": cursor, "limit": 2}),
        );
        assert_eq!(page["ok"], true, "{page}");
        assert_eq!(page["data"]["run"]["id"], run_id);
        received.extend(page["data"]["events"].as_array().unwrap().iter().cloned());
        cursor = page["data"]["next_sequence"].as_u64().unwrap();
        if page["data"]["has_more"] == false {
            break;
        }
    }
    assert_ne!(received.len(), 0);
    assert!(
        received
            .windows(2)
            .all(|pair| pair[0]["sequence"].as_u64().unwrap()
                < pair[1]["sequence"].as_u64().unwrap())
    );

    let large_version = call(
        &socket,
        &credential,
        json!({"type": "submit_operator_version", "project_id": ids["project_id"],
            "session_id": ids["session_id"], "runbook_id": ids["runbook_id"],
            "markdown": format!("# Large source\n\n{}\n", "x".repeat(20_000)),
            "explanation": "large socket response fixture", "operator_id": "fixture"}),
    );
    assert_eq!(large_version["ok"], true, "{large_version}");
    let large_read = call(
        &socket,
        &credential,
        json!({"type": "version", "version_id": large_version["data"]["receipt"]["version_id"]}),
    );
    assert_eq!(large_read["ok"], true);
    assert!(serde_json::to_vec(&large_read).unwrap().len() > 8192);

    #[cfg(target_os = "linux")]
    if let FixtureService::Supervised(unit) = &service {
        let old_pid = unit.pid();
        let replacement = UserUnit::replacement(&root);
        let (_, pending) = hermetic_service_supervision::ensure_service_managed_for_operator(
            &root,
            false,
            &replacement,
        )
        .unwrap();
        assert!(pending.unwrap().contains("nonterminal run"));
        assert_eq!(unit.pid(), old_pid, "update interrupted an active run");
    }

    service.crash_and_restart(&root, fake);
    let deadline = Instant::now() + Duration::from_secs(10);
    let restarted = loop {
        if let Ok(stream) = UnixStream::connect(&socket) {
            drop(stream);
            break call(
                &socket,
                &credential,
                json!({"type": "events_page", "run_id": run_id, "after_sequence": 0, "limit": 100}),
            );
        }
        assert!(Instant::now() < deadline, "service did not restart");
        thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(restarted["ok"], true, "{restarted}");
    assert!(
        restarted["data"]["events"]
            .as_array()
            .unwrap()
            .starts_with(&received),
        "previously observed events must survive service restart"
    );
    if !fake {
        let retained = call(
            &socket,
            &credential,
            json!({"type": "masked_transcript_page", "run_id": run_id, "after_byte": 0}),
        );
        assert_eq!(retained["ok"], true, "{retained}");
        assert_eq!(retained["data"], transcript_page["data"]);
    }

    #[cfg(target_os = "linux")]
    if let FixtureService::Supervised(unit) = &service {
        let old_pid = unit.pid();
        let replacement = root.join("replacement-operator-bridge");
        let (_, pending) = hermetic_service_supervision::ensure_service_managed_for_operator(
            &root,
            false,
            &replacement,
        )
        .unwrap();
        assert_eq!(pending, None);
        assert_ne!(unit.pid(), old_pid);

        let retained = call(
            &socket,
            &credential,
            json!({"type": "masked_transcript_page", "run_id": run_id, "after_byte": 0}),
        );
        assert_eq!(retained["data"], transcript_page["data"]);

        let broken = root.join("broken-operator-bridge");
        std::fs::write(
            &broken,
            b"#!/bin/sh\n/usr/bin/python3 -c 'import sqlite3, sys; c = sqlite3.connect(sys.argv[1]); c.execute(\"PRAGMA user_version = 999\"); c.close()' \"$1\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&broken, std::fs::Permissions::from_mode(0o700)).unwrap();
        let (_, notice) = hermetic_service_supervision::ensure_service_managed_for_operator(
            &root, false, &broken,
        )
        .unwrap();
        assert!(notice.unwrap().contains("previous service was restored"));
        assert!(unit.pid() > 0);
        let retained = call(
            &socket,
            &credential,
            json!({"type": "masked_transcript_page", "run_id": run_id, "after_byte": 0}),
        );
        assert_eq!(retained["data"], transcript_page["data"]);
    }

    #[cfg(target_os = "linux")]
    if !fake {
        use hermetic_engine::{MASTER_KEY_ID, SecretServiceStore, SecretStore, SecretStoreError};
        use secret_service::{EncryptionType, blocking::SecretService};

        drop(service);
        SecretServiceStore.delete(MASTER_KEY_ID).unwrap();
        let try_restart = || {
            Command::new(env!("CARGO_BIN_EXE_operator-bridge"))
                .arg(temporary.path().join("hermetic.sqlite3"))
                .arg(temporary.path().join("captures"))
                .output()
                .unwrap()
        };
        let missing = try_restart();
        assert!(!missing.status.success());
        assert!(String::from_utf8_lossy(&missing.stderr).contains("secure-store item is missing"));
        assert_eq!(
            SecretServiceStore.get(MASTER_KEY_ID),
            Err(SecretStoreError::Missing)
        );

        let keyring = SecretService::connect(EncryptionType::Dh).unwrap();
        keyring.get_default_collection().unwrap().lock().unwrap();
        let locked = try_restart();
        assert!(!locked.status.success());
        assert!(
            String::from_utf8_lossy(&locked.stderr).contains("secure-store collection is locked")
        );
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn socket_effect_receipts_survive_lost_replies_and_restarts() {
    let temporary = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let database = temporary.path().join("hermetic.sqlite3");
    let private = temporary.path().join("private");
    let socket = private.join("operator.sock");
    let credential_file = private.join("operator.credential");
    let launch = || {
        Command::new(env!("CARGO_BIN_EXE_operator-bridge"))
            .arg(&database)
            .arg(temporary.path().join("captures"))
            .arg("--fake-secrets")
            .arg("--operator-socket")
            .arg(&socket)
            .arg("--operator-credential-file")
            .arg(&credential_file)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let mut service = Service(launch());
    let deadline = Instant::now() + Duration::from_secs(10);
    while UnixStream::connect(&socket).is_err() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(socket.exists());
    let credential = std::fs::read_to_string(&credential_file).unwrap();

    let key = uuid::Uuid::new_v4().to_string();
    let command =
        json!({"type": "create_project", "name": "receipt-project", "idempotency_key": key});
    let first = call(&socket, &credential, command.clone());
    assert_eq!(first["ok"], true, "{first}");
    let replay = call(&socket, &credential, command.clone());
    assert_eq!(replay["ok"], true, "{replay}");
    assert_eq!(first["data"], replay["data"]);
    assert_ne!(first["request_id"], replay["request_id"]);
    let conflict = call(
        &socket,
        &credential,
        json!({"type": "create_project", "name": "different", "idempotency_key": key}),
    );
    assert_eq!(conflict["ok"], false);
    assert!(
        conflict["error"]
            .as_str()
            .unwrap()
            .contains("different command")
    );
    let missing_key = call(
        &socket,
        &credential,
        json!({"type": "create_project", "name": "unkeyed", "idempotency_key": null}),
    );
    assert_eq!(missing_key["ok"], false);

    let mut slow = UnixStream::connect(&socket).unwrap();
    slow.write_all(b"{").unwrap();
    let began = Instant::now();
    let projects = call(&socket, &credential, json!({"type": "projects"}));
    assert_eq!(projects["ok"], true, "{projects}");
    assert!(
        began.elapsed() < Duration::from_secs(1),
        "slow client blocked a parallel read"
    );
    let began = Instant::now();
    let annotation = call(
        &socket,
        &credential,
        json!({"type": "create_project", "name": "beside-slow-reader"}),
    );
    assert_eq!(annotation["ok"], true, "{annotation}");
    assert!(
        began.elapsed() < Duration::from_secs(1),
        "slow client blocked the effect owner"
    );
    drop(slow);

    let lost_key = uuid::Uuid::new_v4().to_string();
    let lost_command =
        json!({"type": "create_project", "name": "lost-reply", "idempotency_key": lost_key});
    let mut wire = lost_command.clone();
    wire["request_id"] = json!(uuid::Uuid::new_v4().to_string());
    wire["protocol_version"] = json!(2);
    wire["credential"] = json!(credential);
    let mut stream = UnixStream::connect(&socket).unwrap();
    serde_json::to_writer(&mut stream, &wire).unwrap();
    stream.write_all(b"\n").unwrap();
    stream.shutdown(Shutdown::Write).unwrap();
    thread::sleep(Duration::from_millis(50));
    drop(stream);
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let listed = call(&socket, &credential, json!({"type": "projects"}));
        if listed["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["name"] == "lost-reply")
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "effect did not finish after reply disconnect"
        );
        thread::sleep(Duration::from_millis(20));
    }
    let recovered = call(&socket, &credential, lost_command.clone());
    assert_eq!(recovered["ok"], true, "{recovered}");
    let listed = call(&socket, &credential, json!({"type": "projects"}));
    assert_eq!(
        listed["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["name"] == "lost-reply")
            .count(),
        1
    );

    service.0.kill().unwrap();
    service.0.wait().unwrap();
    let connection = Connection::open(&database).unwrap();
    connection.execute("UPDATE operator_effect_receipts SET state = 'pending', response_json = NULL, completed_at = NULL WHERE idempotency_key = ?1", [&key]).unwrap();
    drop(connection);
    service.0 = launch();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if UnixStream::connect(&socket).is_ok() {
            break;
        }
        assert!(Instant::now() < deadline, "service did not restart");
        thread::sleep(Duration::from_millis(20));
    }
    let uncertain = call(&socket, &credential, command);
    assert_eq!(uncertain["ok"], false);
    assert!(uncertain["error"].as_str().unwrap().contains("uncertain"));
    let durable_replay = call(&socket, &credential, lost_command);
    assert_eq!(durable_replay["ok"], true);
    assert_eq!(durable_replay["data"], recovered["data"]);
    let listed = call(&socket, &credential, json!({"type": "projects"}));
    assert_eq!(
        listed["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["name"] == "receipt-project")
            .count(),
        1
    );
}

#[cfg(target_os = "linux")]
#[test]
fn linux_bridge_requires_secure_store_and_private_paths() {
    let temporary = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let database = temporary.path().join("hermetic.sqlite3");
    let captures = temporary.path().join("captures");
    let socket_dir = temporary.path().join("ipc");
    std::fs::create_dir(&socket_dir).unwrap();
    std::fs::set_permissions(&socket_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let socket = socket_dir.join("operator.sock");
    let credential = socket_dir.join("operator.credential");
    let bridge = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_operator-bridge"));
        command
            .arg(&database)
            .arg(&captures)
            .arg("--operator-socket")
            .arg(&socket)
            .arg("--operator-credential-file")
            .arg(&credential);
        command
    };
    let output = bridge().arg("--fake-secrets").output().unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("must be owned by this user and private")
    );
    assert!(!database.exists());
    assert!(!credential.exists());
    assert!(!socket.exists());

    std::fs::set_permissions(&socket_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let unavailable = bridge()
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!(
                "unix:path={}",
                temporary.path().join("missing-bus").display()
            ),
        )
        .output()
        .unwrap();
    assert!(!unavailable.status.success());
    assert!(String::from_utf8_lossy(&unavailable.stderr).contains("secure store is unavailable"));
    assert!(!credential.exists());
    assert!(!socket.exists());

    let mut service = Service(
        bridge()
            .arg("--fake-secrets")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while UnixStream::connect(&socket).is_err() {
        assert!(service.0.try_wait().unwrap().is_none());
        assert!(
            Instant::now() < deadline,
            "fixture bridge never accepted connections"
        );
        thread::sleep(Duration::from_millis(20));
    }
    let output = bridge().arg("--fake-secrets").output().unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("could not acquire the operator database lock")
    );
    let token = std::fs::read_to_string(&credential).unwrap();
    assert_eq!(
        call(&socket, &token, json!({"type": "service_info"}))["ok"],
        true
    );
}
