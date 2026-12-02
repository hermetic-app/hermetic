use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension, backup::Backup};
use serde_json::{Value as JsonValue, json};
use sha2::{Digest, Sha256};

use super::{
    ServicePaths, ensure_service, hex_prefix, installed_helper, keychain_service_for,
    launch_agent_bytes, launchctl, private_directory, service_label,
};

const DEFERRED: &str = "service update waiting: finish or reconcile existing runs, receipts, and cleanup jobs in the old app";

struct UpgradeLock(File);

impl UpgradeLock {
    fn acquire(root: &Path) -> Result<Self, String> {
        let ipc = root.join("ipc");
        private_directory(&ipc)?;
        let path = ipc.join("service-upgrade.lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&path)
            .map_err(|_| "service update lock is unavailable")?;
        let metadata = file
            .metadata()
            .map_err(|_| "service update lock is unavailable")?;
        if !metadata.is_file()
            || metadata.uid() != unsafe { libc::geteuid() }
            || metadata.permissions().mode() & 0o077 != 0
        {
            return Err("service update lock is not private".into());
        }
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err("service update lock could not be acquired".into());
        }
        Ok(Self(file))
    }
}

impl Drop for UpgradeLock {
    fn drop(&mut self) {
        let _ = unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
    }
}

fn private_file(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| "service update file is missing")?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err("service update file is not private".into());
    }
    Ok(())
}

fn owned_file(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| "service update file is missing")?;
    if !metadata.is_file() || metadata.uid() != unsafe { libc::geteuid() } {
        return Err("service update file is not owner-controlled".into());
    }
    Ok(())
}

fn old_helper_path(root: &Path, plist_path: &Path) -> Result<PathBuf, String> {
    private_file(plist_path)?;
    let value = plist::Value::from_file(plist_path)
        .map_err(|_| "existing launch agent could not be decoded")?;
    let arguments = value
        .as_dictionary()
        .and_then(|dictionary| dictionary.get("ProgramArguments"))
        .and_then(plist::Value::as_array)
        .ok_or("existing launch agent has no arguments")?;
    let helper = arguments
        .first()
        .and_then(plist::Value::as_string)
        .map(PathBuf::from)
        .ok_or("existing launch agent has no helper")?;
    if helper.parent() != Some(root.join("helpers").as_path()) {
        return Err("existing launch agent helper is outside the runtime root".into());
    }
    private_file(&helper)?;
    let name = helper
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("existing launch agent helper has an invalid name")?;
    let suffix = name
        .strip_prefix("operator-bridge-")
        .ok_or("existing launch agent helper has an invalid name")?;
    let digest = Sha256::digest(
        fs::read(&helper).map_err(|_| "existing launch agent helper is unreadable")?,
    );
    if suffix != hex_prefix(&digest[..12]) {
        return Err("existing launch agent helper does not match its digest name".into());
    }
    Ok(helper)
}

fn quiescent(database: &Path) -> Result<(), String> {
    owned_file(database)?;
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "service update could not inspect the database")?;
    // A prepared run has no controller until approval. Keep anomalous created runs with
    // approval or attempt rows as blockers instead of assuming they are inert.
    let nonterminal: i64 = connection
        .query_row(
            "SELECT count(*) FROM runs r
             WHERE r.lifecycle NOT IN ('finished', 'interrupted')
               AND (r.lifecycle != 'created'
                    OR EXISTS (SELECT 1 FROM approvals a WHERE a.run_id = r.id)
                    OR EXISTS (SELECT 1 FROM step_attempts s WHERE s.run_id = r.id))",
            [],
            |row| row.get(0),
        )
        .map_err(|_| "service update could not inspect run states")?;
    let pending_receipts: i64 = connection
        .query_row(
            "SELECT count(*) FROM operator_effect_receipts WHERE state != 'completed'",
            [],
            |row| row.get(0),
        )
        .map_err(|_| "service update could not inspect effect receipts")?;
    let pending_jobs: i64 = connection
        .query_row(
            "SELECT count(*) FROM deletion_jobs WHERE state != 'completed'",
            [],
            |row| row.get(0),
        )
        .map_err(|_| "service update could not inspect cleanup jobs")?;
    if nonterminal != 0 || pending_receipts != 0 || pending_jobs != 0 {
        let first_run: Option<(String, String)> = connection
            .query_row(
                "SELECT r.id, r.advancement FROM runs r
                 WHERE r.lifecycle NOT IN ('finished', 'interrupted')
                   AND (r.lifecycle != 'created'
                        OR EXISTS (SELECT 1 FROM approvals a WHERE a.run_id = r.id)
                        OR EXISTS (SELECT 1 FROM step_attempts s WHERE s.run_id = r.id))
                 ORDER BY r.created_at LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|_| "service update could not inspect blocking run")?;
        let run_detail = first_run.map_or_else(String::new, |(id, advancement)| {
            format!("; first run {} ({advancement})", &id[..id.len().min(8)])
        });
        return Err(format!(
            "{DEFERRED}: {nonterminal} nonterminal run(s){run_detail}, {pending_receipts} unfinished receipt(s), {pending_jobs} unfinished cleanup job(s). Retry only rechecks this state."
        ));
    }
    Ok(())
}

fn copy_private_file(source: &Path, destination: &Path) -> Result<(), String> {
    owned_file(source)?;
    fs::copy(source, destination).map_err(|_| "service update backup copy failed")?;
    fs::set_permissions(destination, fs::Permissions::from_mode(0o600))
        .map_err(|_| "service update backup permissions failed")?;
    File::open(destination)
        .and_then(|file| file.sync_all())
        .map_err(|_| "service update backup sync failed".to_string())
}

fn copy_private_tree(source: &Path, destination: &Path) -> Result<(), String> {
    let metadata =
        fs::symlink_metadata(source).map_err(|_| "service update backup source is missing")?;
    if !metadata.is_dir()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err("service update backup source is not private".into());
    }
    private_directory(destination)?;
    for entry in fs::read_dir(source).map_err(|_| "service update backup source is unreadable")? {
        let entry = entry.map_err(|_| "service update backup source is unreadable")?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let kind = fs::symlink_metadata(&from)
            .map_err(|_| "service update backup source is unreadable")?;
        if kind.is_dir() {
            copy_private_tree(&from, &to)?;
        } else if kind.is_file() {
            copy_private_file(&from, &to)?;
        } else {
            return Err("service update backup source has an unsupported entry".into());
        }
    }
    Ok(())
}

fn backup_state(root: &Path, plist_path: &Path) -> Result<PathBuf, String> {
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("service update runtime root has no name")?;
    let parent = root
        .parent()
        .ok_or("service update runtime root has no parent")?
        .join(format!("{name}-service-backups"));
    private_directory(&parent)?;
    let backup = parent.join(format!("upgrade-{}", uuid::Uuid::new_v4()));
    private_directory(&backup)?;

    let source = Connection::open_with_flags(
        root.join("hermetic.sqlite3"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|_| "service update could not open the database for backup")?;
    let database_copy = backup.join("hermetic.sqlite3");
    let mut destination = Connection::open(&database_copy)
        .map_err(|_| "service update could not create a database backup")?;
    Backup::new(&source, &mut destination)
        .and_then(|backup| backup.run_to_completion(128, Duration::from_millis(1), None))
        .map_err(|_| "service update database backup failed")?;
    drop(destination);
    fs::set_permissions(&database_copy, fs::Permissions::from_mode(0o600))
        .map_err(|_| "service update database backup permissions failed")?;
    File::open(&database_copy)
        .and_then(|file| file.sync_all())
        .map_err(|_| "service update database backup sync failed")?;
    copy_private_file(plist_path, &backup.join("launch-agent.plist"))?;
    copy_private_file(
        &root.join("ipc/operator.credential"),
        &backup.join("operator.credential"),
    )?;
    copy_private_tree(&root.join("captures"), &backup.join("captures"))?;
    if root.join("mcp-clients").exists() {
        copy_private_tree(&root.join("mcp-clients"), &backup.join("mcp-clients"))?;
    }
    Ok(backup)
}

fn restore_database(database: &Path, backup: &Path) -> Result<(), String> {
    let backup_database = backup.join("hermetic.sqlite3");
    private_file(&backup_database)?;
    owned_file(database)?;
    let source = Connection::open_with_flags(&backup_database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "service update backup database could not be opened")?;
    let mut destination = Connection::open(database)
        .map_err(|_| "service update database could not be opened for rollback")?;
    Backup::new(&source, &mut destination)
        .and_then(|backup| backup.run_to_completion(128, Duration::from_millis(1), None))
        .map_err(|_| "service update database rollback failed")?;
    Ok(())
}

fn stage_plist(path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let staged = path.with_extension(format!("upgrade-{}.tmp", uuid::Uuid::new_v4()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&staged)
        .map_err(|_| "service update could not stage the launch agent")?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| "service update could not sync the staged launch agent")?;
    Ok(staged)
}

fn service_info(paths: &ServicePaths) -> Result<(), String> {
    private_file(&paths.credential)?;
    let credential = fs::read_to_string(&paths.credential)
        .map_err(|_| "service update could not read the operator credential")?;
    let request_id = uuid::Uuid::new_v4().to_string();
    let mut stream = UnixStream::connect(&paths.socket)
        .map_err(|_| "updated operator service could not be reached")?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .and_then(|()| stream.set_write_timeout(Some(Duration::from_secs(3))))
        .map_err(|_| "updated operator service timeout could not be set")?;
    let mut request = serde_json::to_vec(&json!({
        "type": "service_info",
        "request_id": request_id,
        "protocol_version": 2,
        "credential": credential,
    }))
    .map_err(|_| "service update probe could not be encoded")?;
    request.push(b'\n');
    stream
        .write_all(&request)
        .map_err(|_| "updated operator service probe could not be sent")?;
    let mut response = String::new();
    BufReader::new(stream)
        .take(4096)
        .read_line(&mut response)
        .map_err(|_| "updated operator service probe could not be read")?;
    let response: JsonValue = serde_json::from_str(&response)
        .map_err(|_| "updated operator service probe was invalid")?;
    if response["request_id"] != request_id
        || response["ok"] != true
        || response["data"]["upgrade_contract_version"] != 1
        || response["data"]["protocol_version"] != 2
    {
        return Err("updated operator service did not pass its compatibility probe".into());
    }
    Ok(())
}

fn loaded_program(target: &str) -> Result<Option<String>, String> {
    let output = std::process::Command::new("/bin/launchctl")
        .args(["print", target])
        .output()
        .map_err(|_| "launchctl is unavailable")?;
    if !output.status.success() {
        return Ok(None);
    }
    let output = String::from_utf8(output.stdout)
        .map_err(|_| "loaded launch agent description is invalid")?;
    output
        .lines()
        .find_map(|line| line.strip_prefix("\tprogram = "))
        .map(str::to_owned)
        .map(Some)
        .ok_or_else(|| "loaded launch agent has no program".into())
}

/// Attach to the exact installed helper or upgrade a previously installed, idle helper.
///
/// # Errors
///
/// Fails closed on unexpected plist edits, active work, incomplete backup, or failed restart.
pub fn ensure_service_managed(
    root: &Path,
    fake: bool,
    bundled_helper_path: &Path,
) -> Result<ServicePaths, String> {
    ensure_service_managed_inner(root, fake, bundled_helper_path, false).map(|(paths, _)| paths)
}

/// Attach to a verified old service while active work defers its replacement.
/// The caller must surface the pending reason and let the operator end runs deliberately.
///
/// # Errors
///
/// Fails closed on unexpected plist edits, invalid service identity, or unsuccessful upgrade.
pub fn ensure_service_managed_for_operator(
    root: &Path,
    fake: bool,
    bundled_helper_path: &Path,
) -> Result<(ServicePaths, Option<String>), String> {
    ensure_service_managed_inner(root, fake, bundled_helper_path, true)
}

// Keep the update and rollback in one transaction under the same upgrade lock.
#[allow(clippy::too_many_lines)]
fn ensure_service_managed_inner(
    root: &Path,
    fake: bool,
    bundled_helper_path: &Path,
    allow_deferred: bool,
) -> Result<(ServicePaths, Option<String>), String> {
    if !root.is_absolute() {
        return Err("operator runtime root must be absolute".into());
    }
    let _lock = UpgradeLock::acquire(root)?;
    match ensure_service(root, fake, bundled_helper_path) {
        Ok(paths) => return Ok((paths, None)),
        Err(error)
            if error
                == "launch agent configuration changed; explicit service upgrade is required" => {}
        Err(error) => return Err(error),
    }

    let plist_path = root.join("launch-agent.plist");
    let database = root.join("hermetic.sqlite3");
    let old_helper = old_helper_path(root, &plist_path)?;
    let new_helper = installed_helper(root, bundled_helper_path)?;
    if old_helper == new_helper {
        return Err(
            "launch agent configuration changed beyond its helper; manual review is required"
                .into(),
        );
    }
    let paths = ServicePaths {
        socket: root.join("ipc/operator.sock"),
        credential: root.join("ipc/operator.credential"),
    };
    let label = service_label(root);
    let keychain_service = keychain_service_for(root, fake)?;
    let old_expected = launch_agent_bytes(
        &label,
        &old_helper,
        root,
        &paths,
        fake,
        keychain_service.as_deref(),
    )?;
    if fs::read(&plist_path).map_err(|_| "existing launch agent is unreadable")? != old_expected {
        return Err(
            "launch agent configuration changed beyond its helper; manual review is required"
                .into(),
        );
    }
    let new_expected = launch_agent_bytes(
        &label,
        &new_helper,
        root,
        &paths,
        fake,
        keychain_service.as_deref(),
    )?;
    let target = format!("gui/{}/{}", unsafe { libc::geteuid() }, label);
    let loaded = loaded_program(&target)?;
    if loaded
        .as_deref()
        .is_some_and(|program| program != old_helper.to_string_lossy().as_ref())
    {
        return Err("loaded launch agent differs from its private plist".into());
    }
    if loaded.is_none() && UnixStream::connect(&paths.socket).is_ok() {
        return Err("an unmanaged operator socket is already active".into());
    }
    if let Err(error) = quiescent(&database) {
        if allow_deferred && error.starts_with(DEFERRED) && loaded.is_some() {
            service_info(&paths)?;
            return Ok((paths, Some(error)));
        }
        return Err(error);
    }
    if loaded.is_some() && !launchctl(&["bootout", &target])? {
        return Err("existing operator service could not be stopped for update".into());
    }

    let mut backup_for_rollback = None;
    let result: Result<ServicePaths, String> = (|| {
        quiescent(&database)?;
        let backup = backup_state(root, &plist_path)?;
        backup_for_rollback = Some(backup);
        let staged = stage_plist(&plist_path, &new_expected)?;
        fs::rename(&staged, &plist_path)
            .map_err(|_| "service update could not install the new launch agent")?;
        let service = ensure_service(root, fake, bundled_helper_path)?;
        service_info(&service)?;
        Ok(service)
    })();
    match result {
        Ok(service) => Ok((service, None)),
        Err(error) => {
            let _ = launchctl(&["bootout", &target]);
            let restore = (|| {
                let staged = stage_plist(&plist_path, &old_expected)?;
                fs::rename(&staged, &plist_path)
                    .map_err(|_| "old launch agent could not be restored")?;
                if let Some(backup) = backup_for_rollback {
                    if loaded_program(&target)?.is_some() {
                        return Err(
                            "updated operator service is still running; database rollback refused"
                                .into(),
                        );
                    }
                    restore_database(&database, &backup)?;
                }
                if !launchctl(&[
                    "bootstrap",
                    &format!("gui/{}", unsafe { libc::geteuid() }),
                    &plist_path.to_string_lossy(),
                ])? {
                    return Err("old operator service could not be restarted".into());
                }
                Ok::<(), String>(())
            })();
            match restore {
                Ok(()) => Err(format!(
                    "service update failed and old helper restored: {error}"
                )),
                Err(restore_error) => Err(format!(
                    "service update failed: {error}; rollback failed: {restore_error}"
                )),
            }
        }
    }
}
