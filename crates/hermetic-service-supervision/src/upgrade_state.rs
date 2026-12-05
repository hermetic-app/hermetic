#[cfg(target_os = "macos")]
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
#[cfg(target_os = "macos")]
use std::io;
use std::os::fd::AsRawFd;
#[cfg(target_os = "macos")]
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension, backup::Backup};

use super::private_directory;

pub(super) const DEFERRED: &str = "service update waiting";

pub(super) fn prune_upgrade_backups(keep: &Path) -> Result<(), String> {
    let parent = keep.parent().ok_or("service backup has no parent")?;
    private_directory(parent)?;
    private_directory(keep)?;
    for entry in fs::read_dir(parent).map_err(|_| "service backups are unreadable")? {
        let entry = entry.map_err(|_| "service backups are unreadable")?;
        let path = entry.path();
        if path == keep {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let managed = name
            .strip_prefix("upgrade-")
            .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok());
        let legacy = name
            .strip_prefix("upgrade.")
            .is_some_and(|id| id.len() == 6 && id.bytes().all(|byte| byte.is_ascii_alphanumeric()));
        if !managed && !legacy {
            continue;
        }
        let metadata = fs::symlink_metadata(&path).map_err(|_| "service backup is unavailable")?;
        if !metadata.is_dir()
            || metadata.uid() != unsafe { libc::geteuid() }
            || metadata.permissions().mode() & 0o077 != 0
        {
            continue;
        }
        let database = path.join("hermetic.sqlite3");
        let Ok(database_metadata) = fs::symlink_metadata(&database) else {
            continue;
        };
        if !database_metadata.is_file()
            || database_metadata.uid() != unsafe { libc::geteuid() }
            || database_metadata.permissions().mode() & 0o077 != 0
        {
            continue;
        }
        fs::remove_dir_all(&path).map_err(|_| "old service backup could not be removed")?;
    }
    File::open(parent)
        .and_then(|file| file.sync_all())
        .map_err(|_| "service backup directory could not be synced".into())
}

#[cfg(test)]
mod backup_retention_tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn keeps_newest_private_snapshot_and_ignores_unrecognized_entries() {
        let root = tempfile::tempdir().unwrap();
        let parent = root.path().join("service-backups");
        private_directory(&parent).unwrap();
        let snapshot = |name: &str| {
            let path = parent.join(name);
            private_directory(&path).unwrap();
            let database = path.join("hermetic.sqlite3");
            fs::write(&database, b"fixture").unwrap();
            fs::set_permissions(&database, fs::Permissions::from_mode(0o600)).unwrap();
            path
        };
        let old = snapshot("upgrade-11111111-1111-4111-8111-111111111111");
        let legacy = snapshot("upgrade.abc123");
        let keep = snapshot("upgrade-22222222-2222-4222-8222-222222222222");
        let unrelated = snapshot("notes");
        let linked = parent.join("upgrade-33333333-3333-4333-8333-333333333333");
        symlink(&old, &linked).unwrap();

        prune_upgrade_backups(&keep).unwrap();

        assert!(keep.exists());
        assert!(!old.exists());
        assert!(!legacy.exists());
        assert!(unrelated.exists());
        assert!(linked.symlink_metadata().is_ok());
    }
}

pub(super) struct UpgradeLock(File);

impl UpgradeLock {
    pub(super) fn acquire(root: &Path) -> Result<Self, String> {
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

pub(super) fn private_file(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| "service update file is missing")?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err("service update file is not private".into());
    }
    Ok(())
}

pub(super) fn owned_file(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| "service update file is missing")?;
    if !metadata.is_file() || metadata.uid() != unsafe { libc::geteuid() } {
        return Err("service update file is not owner-controlled".into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub(super) fn quiescent(database: &Path) -> Result<(), String> {
    owned_file(database)?;
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "service update could not inspect the database")?;
    check_quiescent(&connection)
}

pub(super) fn check_quiescent(connection: &Connection) -> Result<(), String> {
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
            "{DEFERRED}: {nonterminal} nonterminal run(s){run_detail}, {pending_receipts} unfinished receipt(s), {pending_jobs} unfinished cleanup job(s)."
        ));
    }
    Ok(())
}

pub(super) fn copy_private_file(source: &Path, destination: &Path) -> Result<(), String> {
    copy_private_file_inner(source, destination, true, true)
}

fn copy_private_file_inner(
    source: &Path,
    destination: &Path,
    prefer_clone: bool,
    sync_clone: bool,
) -> Result<(), String> {
    owned_file(source)?;
    #[cfg(target_os = "macos")]
    let cloned = prefer_clone && clone_private_file(source, destination)?;
    #[cfg(not(target_os = "macos"))]
    let cloned = {
        let _ = prefer_clone;
        false
    };
    if !cloned {
        fs::copy(source, destination).map_err(|_| "service update backup copy failed")?;
    }
    let mode = fs::symlink_metadata(destination)
        .map_err(|_| "service update backup file is unavailable")?
        .permissions()
        .mode()
        & 0o777;
    if mode != 0o600 {
        fs::set_permissions(destination, fs::Permissions::from_mode(0o600))
            .map_err(|_| "service update backup permissions failed")?;
    }
    // The source capture bytes were synced at creation. An APFS clone reuses
    // those durable blocks and atomically creates a new inode; sync each parent
    // directory once below to persist its names. A byte copy still needs its
    // own data sync, as does a clone whose permissions had to change.
    if !cloned || mode != 0o600 || sync_clone {
        File::open(destination)
            .and_then(|file| file.sync_all())
            .map_err(|_| "service update backup sync failed".to_string())?;
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn clone_and_fallback_create_private_independent_backups() {
        let root = tempfile::tempdir_in("/private/tmp").unwrap();
        let source = root.path().join("source");
        let cloned = root.path().join("cloned");
        let copied = root.path().join("copied");
        fs::write(&source, b"before").unwrap();
        fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();

        copy_private_file_inner(&source, &cloned, true, false).unwrap();
        copy_private_file_inner(&source, &copied, false, true).unwrap();
        fs::write(&source, b"after!").unwrap();
        for backup in [&cloned, &copied] {
            assert_eq!(fs::read(backup).unwrap(), b"before");
            assert_eq!(fs::symlink_metadata(backup).unwrap().mode() & 0o777, 0o600);
            assert_ne!(
                fs::metadata(&source).unwrap().ino(),
                fs::metadata(backup).unwrap().ino()
            );
        }

        let link = root.path().join("source-link");
        std::os::unix::fs::symlink(&source, &link).unwrap();
        assert!(copy_private_file(&link, &root.path().join("refused")).is_err());
    }
}

#[cfg(target_os = "macos")]
fn clone_private_file(source: &Path, destination: &Path) -> Result<bool, String> {
    let source = CString::new(source.as_os_str().as_bytes())
        .map_err(|_| "service update backup source has an invalid path")?;
    let destination = CString::new(destination.as_os_str().as_bytes())
        .map_err(|_| "service update backup destination has an invalid path")?;
    // CLONE_NOFOLLOW: the source was checked with symlink_metadata above.
    // A clone has independent metadata and copy-on-write data blocks. Never use
    // a hard link for rollback data: later writes to the source must stay private.
    // SAFETY: both C strings are valid, NUL-terminated paths; clonefile creates
    // a new destination and does not retain either pointer.
    if unsafe { libc::clonefile(source.as_ptr(), destination.as_ptr(), 0x0001) } == 0 {
        return Ok(true);
    }
    match io::Error::last_os_error().raw_os_error() {
        Some(libc::ENOTSUP | libc::EXDEV) => Ok(false),
        _ => Err("service update backup clone failed".into()),
    }
}

pub(super) fn copy_private_tree(source: &Path, destination: &Path) -> Result<(), String> {
    copy_private_tree_inner(source, destination, false)
}

#[cfg(target_os = "macos")]
pub(super) fn copy_private_capture_tree(source: &Path, destination: &Path) -> Result<(), String> {
    copy_private_tree_inner(source, destination, true)
}

fn copy_private_tree_inner(
    source: &Path,
    destination: &Path,
    fast_clones: bool,
) -> Result<(), String> {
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
            copy_private_tree_inner(&from, &to, fast_clones)?;
        } else if kind.is_file() {
            copy_private_file_inner(&from, &to, true, !fast_clones)?;
        } else {
            return Err("service update backup source has an unsupported entry".into());
        }
    }
    File::open(destination)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| "service update backup directory sync failed".to_string())?;
    Ok(())
}

pub(super) fn backup_database(database: &Path, database_copy: &Path) -> Result<(), String> {
    let source = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "service update could not open the database for backup")?;
    let mut destination = Connection::open(database_copy)
        .map_err(|_| "service update could not create a database backup")?;
    Backup::new(&source, &mut destination)
        .and_then(|backup| backup.run_to_completion(128, Duration::from_millis(1), None))
        .map_err(|_| "service update database backup failed")?;
    drop(destination);
    fs::set_permissions(database_copy, fs::Permissions::from_mode(0o600))
        .map_err(|_| "service update database backup permissions failed")?;
    File::open(database_copy)
        .and_then(|file| file.sync_all())
        .map_err(|_| "service update database backup sync failed")?;
    Ok(())
}

pub(super) fn restore_database(database: &Path, backup: &Path) -> Result<(), String> {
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
