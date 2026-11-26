#![cfg(target_os = "macos")]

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

use service_lifecycle::ServicePaths;

const PROTOCOL_VERSION: u32 = 1;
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
    LiveOutputStatus {
        run_id: String,
        stream_id: Option<String>,
        after_sequence: u64,
    },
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

fn call_service(paths: &ServicePaths, request: ReadRequest) -> Result<Value, String> {
    checked_socket(&paths.socket)?;
    let credential = private_file(&paths.credential)?;
    let request_id = uuid::Uuid::new_v4().to_string();
    let output_status = matches!(&request, ReadRequest::LiveOutputStatus { .. });
    let mut message = serde_json::to_value(request).map_err(|_| "request encoding failed")?;
    if output_status {
        message["type"] = json!("live_output_page");
        message["max_bytes"] = json!(128 * 1024);
    }
    message["request_id"] = json!(request_id);
    message["protocol_version"] = json!(PROTOCOL_VERSION);
    message["credential"] = json!(credential);
    let mut stream =
        UnixStream::connect(&paths.socket).map_err(|_| "operator service is unavailable")?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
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
    if parsed["ok"] == true {
        if output_status {
            let page = &parsed["data"];
            let stream_id = page["stream_id"]
                .as_str()
                .ok_or("operator output stream ID is invalid")?;
            let first_available_sequence = page["first_available_sequence"]
                .as_u64()
                .ok_or("operator output sequence is invalid")?;
            let next_sequence = page["next_sequence"]
                .as_u64()
                .ok_or("operator output sequence is invalid")?;
            let gap = page["gap"].as_bool().ok_or("operator output gap is invalid")?;
            let frame_count = page["frames"]
                .as_array()
                .ok_or("operator output frames are invalid")?
                .len();
            Ok(json!({
                "stream_id": stream_id,
                "first_available_sequence": first_available_sequence,
                "next_sequence": next_sequence,
                "gap": gap,
                "frame_count": frame_count,
            }))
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
async fn operator_read(app: tauri::AppHandle, request: ReadRequest) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths = match service_lifecycle::override_paths()? {
            Some(paths) => paths,
            None => {
                let root = match service_lifecycle::test_runtime_root() {
                    Some(root) => root,
                    None => app
                        .path()
                        .app_local_data_dir()
                        .map_err(|_| "operator data directory is unavailable")?,
                };
                service_lifecycle::ensure_service(
                    &root,
                    service_lifecycle::fake_secrets_requested(),
                )?
            }
        };
        call_service(&paths, request)
    })
    .await
    .map_err(|_| "operator request worker failed".to_string())?
}

fn main() {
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
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![operator_read])
        .run(tauri::generate_context!())
        .expect("Tauri operator prototype failed");
}
