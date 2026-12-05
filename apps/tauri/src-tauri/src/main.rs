#![cfg(any(target_os = "macos", target_os = "linux"))]

mod service_lifecycle;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tauri::Manager;
use tauri_plugin_deep_link::DeepLinkExt;

use service_lifecycle::ServicePaths;

const PROTOCOL_VERSION: u32 = 2;
const MAX_RESPONSE_BYTES: u64 = 8 * 1024 * 1024;

fn private_parent(path: &Path) -> Result<(), String> {
    let parent = path.parent().ok_or("operator path has no parent")?;
    let metadata = fs::symlink_metadata(parent).map_err(|_| "operator directory is unavailable")?;
    if !metadata.is_dir()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err("operator directory is not private".into());
    }
    Ok(())
}

#[derive(serde::Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ReadRequest {
    Projects,
    PlanDeleteProject {
        project_id: String,
    },
    NavigationRevision,
    WatchNavigation { after_revision: u64 },
    ProjectShellSettings {
        project_id: String,
    },
    Sessions {
        project_id: String,
    },
    Runbooks {
        session_id: String,
    },
    Versions {
        runbook_id: String,
    },
    Version {
        version_id: String,
    },
    Compare {
        before_id: String,
        after_id: String,
    },
    Runs {
        project_id: String,
        session_id: Option<String>,
    },
    RunSnapshot {
        run_id: String,
    },
    EventsPage {
        run_id: String,
        after_sequence: u64,
        limit: u32,
    },
    LiveTerminalPage {
        run_id: String,
        stream_id: Option<String>,
        after_sequence: u64,
    },
    MaskedTranscriptTail {
        run_id: String,
    },
    MaskedTranscriptPage {
        run_id: String,
        after_byte: u64,
    },
    EnvironmentChoices {
        project_id: String,
    },
    EnvironmentDescriptors {
        project_id: String,
    },
    Clients,
    ClientConfiguration {
        client_id: String,
    },
    Disclosures {
        run_id: String,
    },
    PreviewDisclosure {
        request: DisclosureRequest,
    },
    PreviewExport {
        run_id: String,
    },
    RetentionSettings,
    RetentionPressure,
    DeletionJob {
        job_id: String,
    },
    DeletionJobsForPlan {
        plan_digest: String,
    },
}

#[derive(serde::Deserialize, Serialize)]
struct RetentionSettings {
    maximum_age_days: Option<u64>,
    transcript_soft_limit_bytes: u64,
    per_run_warning_bytes: u64,
    free_space_warning_bytes: u64,
    max_attempt_output_bytes: u64,
}

#[derive(serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum CleanupMode {
    OutputOnly,
    FullRecord,
}

#[derive(serde::Deserialize, Serialize)]
struct CleanupItem {
    run_id: String,
    mode: CleanupMode,
    delete_disclosures: bool,
}

#[derive(serde::Deserialize, Serialize)]
struct CleanupRequest {
    items: Vec<CleanupItem>,
}

#[derive(serde::Deserialize, Serialize)]
struct DisclosureSelection {
    attempt_id: String,
    relative_byte_start: Option<u64>,
    relative_byte_end: Option<u64>,
    include_status_summary: bool,
    include_manual_intervals: bool,
}

#[derive(serde::Deserialize, Serialize)]
struct DisclosureRequest {
    client_id: String,
    run_id: String,
    selections: Vec<DisclosureSelection>,
}

#[derive(serde::Deserialize, Serialize)]
struct EnvironmentInput {
    name: String,
    value: String,
    secret: bool,
    preserve_existing: bool,
}

#[derive(serde::Deserialize, Serialize)]
struct StepBinding {
    step_id: String,
    execution_sha256: String,
}

#[derive(serde::Deserialize, Serialize)]
struct VersionBinding {
    source_sha256: String,
    ordered_steps: Vec<StepBinding>,
}

#[derive(serde::Deserialize, Serialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
enum ApprovalScope {
    One { step_id: String },
    Selected { step_ids: Vec<String> },
    All,
}

#[derive(serde::Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum EffectRequest {
    ConfirmDeleteProject {
        project_id: String,
        plan_digest: String,
    },
    UpdateProjectShellSettings {
        project_id: String,
        expected_revision: u64,
        tool_search_paths: Vec<String>,
        host_passthrough_names: Vec<String>,
    },
    UpdateRetentionSettings {
        settings: RetentionSettings,
    },
    PlanCleanup {
        request: CleanupRequest,
    },
    ConfirmCleanup {
        request: CleanupRequest,
        plan_digest: String,
    },
    PairClient {
        display_name: String,
        project_ids: Vec<String>,
    },
    UpdateClientGrants {
        client_id: String,
        project_ids: Vec<String>,
    },
    RevokeClient {
        client_id: String,
    },
    ReleaseDisclosure {
        request: DisclosureRequest,
        preview_digest: String,
    },
    RevokeDisclosure {
        disclosure_id: String,
    },
    WriteExport {
        run_id: String,
        path: String,
        preview_sha256: String,
    },
    CreateEnvironment {
        project_id: String,
        name: String,
        entries: Vec<EnvironmentInput>,
    },
    EditEnvironment {
        environment_id: String,
        expected_current_revision_id: String,
        entries: Vec<EnvironmentInput>,
    },
    DuplicateEnvironment {
        environment_id: String,
        expected_current_revision_id: String,
        name: String,
    },
    PlanDeleteEnvironment {
        environment_id: String,
        expected_current_revision_id: String,
    },
    ConfirmDeleteEnvironment {
        confirmation_token: String,
    },
    MarkReviewed {
        version_id: String,
        expected_version: VersionBinding,
    },
    PrepareRun {
        version_id: String,
        expected_version: VersionBinding,
        environment_revision_id: String,
        initial_cwd: String,
        timeout_ms: Option<u64>,
        private_home: bool,
        expected_shell_settings_revision: u64,
    },
    Approve {
        run_id: String,
        expected_run_revision: u64,
        expected_version_id: String,
        expected_settings: Value,
        scope: ApprovalScope,
    },
    Retry {
        run_id: String,
        expected_run_revision: u64,
        step_id: String,
    },
    Intent {
        run_id: String,
        expected_run_revision: u64,
        action: IntentAction,
    },
    HumanInput {
        run_id: String,
        bytes_base64: String,
    },
}

#[derive(serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum IntentAction {
    ManualOn,
    ManualOff,
    Resume,
    Cancel,
    Skip,
    Continue,
    Finish,
    Terminate,
    ForceKill,
}

fn private_file(path: &Path) -> Result<String, String> {
    private_parent(path)?;
    let metadata = fs::symlink_metadata(path).map_err(|_| "operator credential is unavailable")?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err("operator credential file is not private".into());
    }
    let credential = fs::read_to_string(path).map_err(|_| "operator credential is unavailable")?;
    if credential.len() != 68 || !credential.starts_with("hop_") {
        return Err("operator credential is invalid".into());
    }
    Ok(credential)
}

fn checked_socket(path: &Path) -> Result<(), String> {
    private_parent(path)?;
    let metadata = fs::symlink_metadata(path).map_err(|_| "operator service is unavailable")?;
    if !metadata.file_type().is_socket()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err("operator socket is not private".into());
    }
    Ok(())
}

fn bundled_mcp_executable() -> Result<String, String> {
    let executable = std::env::current_exe().map_err(|_| "Tauri executable is unavailable")?;
    let path = executable
        .parent()
        .ok_or("Tauri executable has no parent")?
        .join("hermetic-mcp");
    let metadata = fs::symlink_metadata(&path).map_err(|_| "bundled MCP helper is absent")?;
    let owner = metadata.uid();
    let mode = metadata.mode();
    // SAFETY: geteuid takes no arguments.
    let trusted_owner =
        owner == unsafe { libc::geteuid() } || (cfg!(target_os = "linux") && owner == 0);
    if !metadata.is_file()
        || !trusted_owner
        || mode & 0o111 == 0
        || (cfg!(target_os = "linux") && mode & 0o022 != 0)
    {
        return Err("bundled MCP helper is not a trusted executable file".into());
    }
    Ok(path.to_string_lossy().into_owned())
}

fn call_service(
    paths: &ServicePaths,
    mut message: Value,
    terminal_page: bool,
    raw_response: bool,
) -> Result<Value, String> {
    if let Err(error) = checked_socket(&paths.socket) {
        #[cfg(target_os = "linux")]
        service_lifecycle::forget_attachment(paths);
        return Err(error);
    }
    let credential = private_file(&paths.credential)?;
    let request_id = uuid::Uuid::new_v4().to_string();
    if terminal_page {
        message["type"] = json!("live_output_page");
        message["max_bytes"] = json!(128 * 1024);
    }
    message["request_id"] = json!(request_id);
    message["protocol_version"] = json!(PROTOCOL_VERSION);
    message["credential"] = json!(credential);
    let mut stream = UnixStream::connect(&paths.socket).map_err(|_| {
        #[cfg(target_os = "linux")]
        service_lifecycle::forget_attachment(paths);
        "operator service is unavailable"
    })?;
    let read_timeout = if message["type"] == "watch_navigation" {
        Duration::from_secs(25)
    } else if message["type"] == "confirm_delete_project" {
        Duration::from_secs(120)
    } else {
        Duration::from_secs(5)
    };
    stream
        .set_read_timeout(Some(read_timeout))
        .map_err(|_| "operator socket could not set read timeout")?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| "operator socket could not set write timeout")?;
    serde_json::to_writer(&mut stream, &message)
        .map_err(|_| "operator request could not be sent")?;
    stream
        .write_all(b"\n")
        .map_err(|_| "operator request could not be sent")?;
    let mut response = Vec::new();
    BufReader::new(stream)
        .take(MAX_RESPONSE_BYTES + 1)
        .read_until(b'\n', &mut response)
        .map_err(|_| "operator response was unavailable")?;
    if response.len() as u64 > MAX_RESPONSE_BYTES || !response.ends_with(b"\n") {
        return Err("operator response exceeded limit or was incomplete".into());
    }
    let parsed: Value =
        serde_json::from_slice(&response).map_err(|_| "operator response was invalid")?;
    if parsed["request_id"] != request_id || parsed["protocol_version"] != PROTOCOL_VERSION {
        return Err("operator response did not match the request protocol".into());
    }
    if raw_response {
        return Ok(parsed);
    }
    if parsed["ok"] == true {
        if terminal_page {
            let page = &parsed["data"];
            page["stream_id"]
                .as_str()
                .ok_or("operator output stream ID is invalid")?;
            page["first_available_sequence"]
                .as_u64()
                .ok_or("operator output sequence is invalid")?;
            page["next_sequence"]
                .as_u64()
                .ok_or("operator output sequence is invalid")?;
            page["latest_sequence"]
                .as_u64()
                .ok_or("operator output sequence is invalid")?;
            page["gap"]
                .as_bool()
                .ok_or("operator output gap is invalid")?;
            page["frames"]
                .as_array()
                .ok_or("operator output frames are invalid")?;
            Ok(page.clone())
        } else {
            Ok(parsed["data"].clone())
        }
    } else {
        Err(parsed["error"]
            .as_str()
            .unwrap_or("operator request was rejected")
            .to_string())
    }
}

#[tauri::command]
async fn operator_read(request: ReadRequest) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths = service_lifecycle::operator_paths()?;
        let terminal_page = matches!(&request, ReadRequest::LiveTerminalPage { .. });
        let client_configuration = matches!(&request, ReadRequest::ClientConfiguration { .. });
        let message = serde_json::to_value(request).map_err(|_| "request encoding failed")?;
        let mut data = call_service(&paths, message, terminal_page, false)?;
        if client_configuration {
            data["mcp_executable"] = json!(bundled_mcp_executable()?);
        }
        Ok(data)
    })
    .await
    .map_err(|_| "operator request worker failed".to_string())?
}

#[tauri::command]
async fn operator_effect(request: EffectRequest, idempotency_key: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let fixture_drop_plan_reply = matches!(&request, EffectRequest::PlanCleanup { .. })
            && service_lifecycle::fake_secrets_requested()
            && std::env::var_os("HERMETIC_OPERATOR_SOCKET").is_some()
            && std::env::var_os("HERMETIC_OPERATOR_CREDENTIAL_FILE").is_some()
            && std::env::var("HERMETIC_TAURI_FIXTURE_DROP_PLAN_REPLY_ONCE").as_deref() == Ok("1");
        if let EffectRequest::HumanInput { bytes_base64, .. } = &request
            && (bytes_base64.is_empty() || bytes_base64.len() > 5_464)
        {
            return Err("terminal input must contain at most 4096 bytes".into());
        }
        if matches!(&request, EffectRequest::PairClient { .. }) {
            bundled_mcp_executable()?;
        }
        let paths = service_lifecycle::operator_paths()?;
        let needs_operator = matches!(
            &request,
            EffectRequest::MarkReviewed { .. }
                | EffectRequest::Approve { .. }
                | EffectRequest::Retry { .. }
        );
        let mut message = serde_json::to_value(request).map_err(|_| "request encoding failed")?;
        if needs_operator {
            let operator = std::env::var("USER").unwrap_or_else(|_| "local-operator".into());
            message["operator_id"] = json!(format!("tauri:{operator}"));
        }
        message["idempotency_key"] = json!(idempotency_key);
        let reply = call_service(&paths, message, false, true)?;
        if fixture_drop_plan_reply && reply["ok"] == true {
            let marker = paths
                .socket
                .parent()
                .ok_or("fixture socket has no parent")?
                .join("tauri-plan-reply-dropped");
            if std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(marker)
                .is_ok()
            {
                return Err("fixture: operator reply dropped after the service recorded it".into());
            }
        }
        Ok(reply)
    })
    .await
    .map_err(|_| "operator effect worker failed".to_string())?
}

#[tauri::command]
async fn operator_service_update_status() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(service_lifecycle::update_status)
        .await
        .map_err(|_| "operator service status worker failed".to_string())?
}

#[tauri::command]
fn operator_service_progress() -> Option<String> {
    service_lifecycle::progress_status()
}

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some("--ensure-service-operator") {
        let root = service_lifecycle::test_runtime_root()
            .expect("--ensure-service-operator requires HERMETIC_OPERATOR_RUNTIME_ROOT");
        match service_lifecycle::ensure_service_managed_for_operator(
            &root,
            service_lifecycle::fake_secrets_requested(),
        ) {
            Ok((_, Some(_))) => println!("operator service available; update pending"),
            Ok((_, None)) => println!("operator service ready"),
            Err(error) => {
                eprintln!("operator service: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some("--ensure-service-managed") {
        let root = service_lifecycle::test_runtime_root()
            .expect("--ensure-service-managed requires HERMETIC_OPERATOR_RUNTIME_ROOT");
        if let Err(error) = service_lifecycle::ensure_service_managed(
            &root,
            service_lifecycle::fake_secrets_requested(),
        ) {
            eprintln!("operator service: {error}");
            std::process::exit(1);
        }
        println!("operator service ready");
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--ensure-service") {
        let root = service_lifecycle::test_runtime_root()
            .expect("--ensure-service requires HERMETIC_OPERATOR_RUNTIME_ROOT");
        if let Err(error) =
            service_lifecycle::ensure_service(&root, service_lifecycle::fake_secrets_requested())
        {
            eprintln!("operator service: {error}");
            std::process::exit(1);
        }
        println!("operator service ready");
        return;
    }
    let builder = tauri::Builder::default();
    #[cfg(target_os = "linux")]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }));
    let builder = builder.plugin(tauri_plugin_deep_link::init());
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    let builder = builder.plugin(
        tauri_plugin_window_state::Builder::default()
            .with_state_flags(tauri_plugin_window_state::StateFlags::SIZE)
            .build(),
    );
    builder
        .setup(|app| {
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |_| {
                if let Some(window) = handle.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            operator_read,
            operator_effect,
            operator_service_update_status,
            operator_service_progress
        ])
        .run(tauri::generate_context!())
        .expect("Hermetic desktop app failed");
}
