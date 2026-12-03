use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use serde_json::{Value as JsonValue, json};

use super::ServicePaths;

#[cfg(target_os = "macos")]
pub(super) fn service_info(paths: &ServicePaths) -> Result<(), String> {
    let stream =
        UnixStream::connect(&paths.socket).map_err(|_| "operator service could not be reached")?;
    probe(paths, stream)
}

pub(super) fn probe(paths: &ServicePaths, mut stream: UnixStream) -> Result<(), String> {
    let metadata = fs::symlink_metadata(&paths.credential)
        .map_err(|_| "operator credential is unavailable")?;
    // SAFETY: geteuid takes no arguments.
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
        || metadata.len() != 68
    {
        return Err("operator credential is not a private credential file".into());
    }
    let credential = fs::read_to_string(&paths.credential)
        .map_err(|_| "operator service could not read the operator credential")?;
    let request_id = uuid::Uuid::new_v4().to_string();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .and_then(|()| stream.set_write_timeout(Some(Duration::from_secs(3))))
        .map_err(|_| "operator service timeout could not be set")?;
    let mut request = serde_json::to_vec(&json!({
        "type": "service_info",
        "request_id": request_id,
        "protocol_version": 2,
        "credential": credential,
    }))
    .map_err(|_| "operator service probe could not be encoded")?;
    request.push(b'\n');
    stream
        .write_all(&request)
        .map_err(|_| "operator service probe could not be sent")?;
    let mut response = String::new();
    BufReader::new(stream)
        .take(4096)
        .read_line(&mut response)
        .map_err(|_| "operator service probe could not be read")?;
    let response: JsonValue =
        serde_json::from_str(&response).map_err(|_| "operator service probe was invalid")?;
    if response["request_id"] != request_id
        || response["ok"] != true
        || response["data"]["upgrade_contract_version"] != 1
        || response["data"]["protocol_version"] != 2
    {
        return Err("operator service did not pass its compatibility probe".into());
    }
    Ok(())
}
