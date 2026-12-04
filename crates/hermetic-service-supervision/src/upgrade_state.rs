use std::fs::{self, File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension, backup::Backup};

use super::private_directory;

pub(super) const DEFERRED: &str = "service update waiting";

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
    owned_file(source)?;
    fs::copy(source, destination).map_err(|_| "service update backup copy failed")?;
    fs::set_permissions(destination, fs::Permissions::from_mode(0o600))
        .map_err(|_| "service update backup permissions failed")?;
    File::open(destination)
        .and_then(|file| file.sync_all())
        .map_err(|_| "service update backup sync failed".to_string())
}

pub(super) fn copy_private_tree(source: &Path, destination: &Path) -> Result<(), String> {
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
