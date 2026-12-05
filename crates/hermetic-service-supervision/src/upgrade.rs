use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::upgrade_state::{
    DEFERRED, UpgradeLock, backup_database, copy_private_capture_tree, copy_private_file,
    copy_private_tree, private_file, prune_upgrade_backups, quiescent, restore_database,
};
use super::{
    ServicePaths, ensure_service, health::service_info, hex_prefix, installed_helper,
    keychain_service_for, launch_agent_bytes, launchctl, private_directory, progress,
    service_label, timed,
};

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

fn prune_helpers(root: &Path, current: &Path, previous: &Path) -> Result<(), String> {
    let directory = root.join("helpers");
    private_directory(&directory)?;
    if current.parent() != Some(directory.as_path())
        || previous.parent() != Some(directory.as_path())
    {
        return Err("service helper retention paths are outside the helper directory".into());
    }
    for entry in fs::read_dir(&directory).map_err(|_| "service helpers are unreadable")? {
        let entry = entry.map_err(|_| "service helpers are unreadable")?;
        let path = entry.path();
        if path == current || path == previous {
            continue;
        }
        let Some(suffix) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.strip_prefix("operator-bridge-"))
            .map(str::to_owned)
        else {
            continue;
        };
        if suffix.len() != 24 || !suffix.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            continue;
        }
        if private_file(&path).is_err() {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        if hex_prefix(&Sha256::digest(&bytes)[..12]) != suffix {
            continue;
        }
        fs::remove_file(&path).map_err(|_| "old service helper could not be removed")?;
    }
    std::fs::File::open(&directory)
        .and_then(|file| file.sync_all())
        .map_err(|_| "service helper directory could not be synced".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn helper(directory: &Path, bytes: &[u8]) -> PathBuf {
        let name = format!(
            "operator-bridge-{}",
            hex_prefix(&Sha256::digest(bytes)[..12])
        );
        let path = directory.join(name);
        fs::write(&path, bytes).expect("write helper");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .expect("private helper permissions");
        path
    }

    #[test]
    fn successful_upgrade_keeps_current_and_previous_private_helpers() {
        let root = tempfile::tempdir().expect("temporary root");
        let directory = root.path().join("helpers");
        private_directory(&directory).expect("private helper directory");
        let current = helper(&directory, b"current helper");
        let previous = helper(&directory, b"previous helper");
        let stale = helper(&directory, b"stale helper");
        let unrelated = directory.join("notes");
        fs::write(&unrelated, b"unrelated").expect("write unrelated file");
        let invalid = directory.join("operator-bridge-000000000000000000000000");
        fs::write(&invalid, b"incorrect digest").expect("write invalid helper");
        fs::set_permissions(&invalid, fs::Permissions::from_mode(0o700))
            .expect("private invalid helper permissions");
        let linked = directory.join("operator-bridge-111111111111111111111111");
        symlink(&stale, &linked).expect("make symlink");

        prune_helpers(root.path(), &current, &previous).expect("prune helpers");

        assert!(current.exists());
        assert!(previous.exists());
        assert!(!stale.exists());
        assert!(unrelated.exists());
        assert!(invalid.exists());
        assert!(linked.symlink_metadata().is_ok());
    }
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

    timed("backup_database", || {
        backup_database(
            &root.join("hermetic.sqlite3"),
            &backup.join("hermetic.sqlite3"),
        )
    })?;
    copy_private_file(plist_path, &backup.join("launch-agent.plist"))?;
    copy_private_file(
        &root.join("ipc/operator.credential"),
        &backup.join("operator.credential"),
    )?;
    timed("backup_captures", || {
        copy_private_capture_tree(&root.join("captures"), &backup.join("captures"))
    })?;
    if root.join("mcp-clients").exists() {
        timed("backup_clients", || {
            copy_private_tree(&root.join("mcp-clients"), &backup.join("mcp-clients"))
        })?;
    }
    for directory in [&backup, &parent] {
        std::fs::File::open(directory)
            .and_then(|file| file.sync_all())
            .map_err(|_| "service update backup directory sync failed")?;
    }
    Ok(backup)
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
    timed("managed_total", || {
        ensure_service_managed_inner_timed(root, fake, bundled_helper_path, allow_deferred)
    })
}

#[allow(clippy::too_many_lines)]
fn ensure_service_managed_inner_timed(
    root: &Path,
    fake: bool,
    bundled_helper_path: &Path,
    allow_deferred: bool,
) -> Result<(ServicePaths, Option<String>), String> {
    if !root.is_absolute() {
        return Err("operator runtime root must be absolute".into());
    }
    let _lock = timed("upgrade_lock_wait", || UpgradeLock::acquire(root))?;
    match ensure_service(root, fake, bundled_helper_path) {
        Ok(paths) => return Ok((paths, None)),
        Err(error)
            if error
                == "launch agent configuration changed; explicit service upgrade is required" => {}
        Err(error) => return Err(error),
    }

    let plist_path = root.join("launch-agent.plist");
    let database = root.join("hermetic.sqlite3");
    let old_helper = timed("old_helper_verify", || old_helper_path(root, &plist_path))?;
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
    let loaded = timed("loaded_program_verify", || loaded_program(&target))?;
    if loaded
        .as_deref()
        .is_some_and(|program| program != old_helper.to_string_lossy().as_ref())
    {
        return Err("loaded launch agent differs from its private plist".into());
    }
    if loaded.is_none() && UnixStream::connect(&paths.socket).is_ok() {
        return Err("an unmanaged operator socket is already active".into());
    }
    if let Err(error) = timed("quiescence_check", || quiescent(&database)) {
        if allow_deferred && error.starts_with(DEFERRED) && loaded.is_some() {
            timed("old_service_probe", || service_info(&paths))?;
            return Ok((paths, Some(error)));
        }
        return Err(error);
    }
    if loaded.is_some() && !timed("launchctl_bootout", || launchctl(&["bootout", &target]))? {
        return Err("existing operator service could not be stopped for update".into());
    }

    let mut backup_for_rollback = None;
    let result: Result<ServicePaths, String> = (|| {
        timed("quiescence_recheck", || quiescent(&database))?;
        let backup = timed("state_backup", || backup_state(root, &plist_path))?;
        backup_for_rollback = Some(backup);
        progress("installing_service");
        let staged = stage_plist(&plist_path, &new_expected)?;
        fs::rename(&staged, &plist_path)
            .map_err(|_| "service update could not install the new launch agent")?;
        let service = ensure_service(root, fake, bundled_helper_path)?;
        timed("new_service_probe", || service_info(&service))?;
        Ok(service)
    })();
    match result {
        Ok(service) => {
            if let Some(backup) = &backup_for_rollback {
                if let Err(error) = prune_upgrade_backups(backup) {
                    eprintln!("operator service backup cleanup: {error}");
                }
            }
            if loaded_program(&target).ok().flatten().as_deref()
                == Some(new_helper.to_string_lossy().as_ref())
            {
                if let Err(error) = timed("helper_prune", || {
                    prune_helpers(root, &new_helper, &old_helper)
                }) {
                    eprintln!("operator service helper cleanup: {error}");
                }
            } else {
                eprintln!("operator service helper cleanup skipped: loaded program is unverified");
            }
            Ok((service, None))
        }
        Err(error) => {
            progress("restoring_service");
            let _ = launchctl(&["bootout", &target]);
            let restore = (|| {
                let staged = stage_plist(&plist_path, &old_expected)?;
                fs::rename(&staged, &plist_path)
                    .map_err(|_| "old launch agent could not be restored")?;
                if let Some(backup) = &backup_for_rollback {
                    if loaded_program(&target)?.is_some() {
                        return Err(
                            "updated operator service is still running; database rollback refused"
                                .into(),
                        );
                    }
                    restore_database(&database, backup)?;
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
                Ok(()) => {
                    if let Some(backup) = &backup_for_rollback {
                        if let Err(cleanup_error) = prune_upgrade_backups(backup) {
                            eprintln!("operator service backup cleanup: {cleanup_error}");
                        }
                    }
                    Err(format!(
                        "service update failed and old helper restored: {error}"
                    ))
                }
                Err(restore_error) => Err(format!(
                    "service update failed: {error}; rollback failed: {restore_error}"
                )),
            }
        }
    }
}
