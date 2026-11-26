#![cfg(target_os = "macos")]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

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
    RunDetail {
        run_id: String,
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

fn call_service(request: ReadRequest) -> Result<Value, String> {
    let socket_path = std::env::var_os("HERMETIC_OPERATOR_SOCKET")
        .ok_or("Set HERMETIC_OPERATOR_SOCKET to the running prototype service socket")?;
    let credential_path = std::env::var_os("HERMETIC_OPERATOR_CREDENTIAL_FILE")
        .ok_or("Set HERMETIC_OPERATOR_CREDENTIAL_FILE to the operator credential file")?;
    let socket_path = Path::new(&socket_path);
    checked_socket(socket_path)?;
    let credential = private_file(Path::new(&credential_path))?;
    let request_id = uuid::Uuid::new_v4().to_string();
    let mut message = serde_json::to_value(request).map_err(|_| "request encoding failed")?;
    message["request_id"] = json!(request_id);
    message["protocol_version"] = json!(PROTOCOL_VERSION);
    message["credential"] = json!(credential);
    let mut stream =
        UnixStream::connect(socket_path).map_err(|_| "operator service is unavailable")?;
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
        Ok(parsed["data"].clone())
    } else {
        Err(parsed["error"]
            .as_str()
            .unwrap_or("operator request was rejected")
            .to_string())
    }
}

#[tauri::command]
async fn operator_read(request: ReadRequest) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || call_service(request))
        .await
        .map_err(|_| "operator request worker failed".to_string())?
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![operator_read])
        .run(tauri::generate_context!())
        .expect("Tauri operator prototype failed");
}
