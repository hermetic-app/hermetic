use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::{Connection, TransactionBehavior};
use sha2::{Digest, Sha256};

use super::upgrade_state::{
    DEFERRED, UpgradeLock, backup_database, check_quiescent, copy_private_file, copy_private_tree,
    owned_file, prune_upgrade_backups, restore_database,
};
use super::{ServicePaths, health, hex_prefix, installed_helper, private_directory};

/// Name of the transient unit for a canonical runtime root.
#[must_use]
pub fn service_unit_name(root: &Path) -> String {
    let digest = Sha256::digest(root.as_os_str().as_bytes());
    format!("hermetic-operator-{}.service", hex_prefix(&digest[..12]))
}

fn manager_command(program: &str) -> Command {
    let mut command = Command::new(program);
    // The service manager is reached through the standard per-user runtime bus.
    // The desktop keyring session address is passed to the service separately.
    command.arg("--user").env_remove("DBUS_SESSION_BUS_ADDRESS");
    command
}

struct Unit {
    description: String,
    state: String,
    transient: bool,
    main_pid: libc::pid_t,
}

fn inspect_unit(unit: &str) -> Result<Option<Unit>, String> {
    let output = manager_command("/usr/bin/systemctl")
        .args([
            "show",
            "--property=LoadState,Description,Transient,MainPID,ActiveState",
            "--",
            unit,
        ])
        .output()
        .map_err(|_| "systemctl is unavailable")?;
    let properties = std::str::from_utf8(&output.stdout)
        .map_err(|_| "systemd user service metadata was invalid")?;
    let property = |name| {
        properties
            .lines()
            .filter_map(|line| line.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value)
    };
    if property("LoadState") == Some("not-found") {
        return Ok(None);
    }
    if !output.status.success() || property("LoadState") != Some("loaded") {
        return Err("systemd user service manager or unit is unavailable".into());
    }
    Ok(Some(Unit {
        description: property("Description").unwrap_or_default().into(),
        state: property("ActiveState").unwrap_or_default().into(),
        transient: property("Transient") == Some("yes"),
        main_pid: property("MainPID")
            .and_then(|pid| pid.parse().ok())
            .unwrap_or(0),
    }))
}

fn launch_unit(
    unit: &str,
    description: &str,
    helper: &Path,
    root: &Path,
    paths: &ServicePaths,
    fake: bool,
    keyring_bus: Option<&OsStr>,
) -> Result<Output, String> {
    let mut command = manager_command("/usr/bin/systemd-run");
    command
        .args([
            "--quiet",
            "--collect",
            "--expand-environment=no",
            "--property=Type=exec",
            "--property=Restart=on-failure",
            "--property=RestartSec=1s",
            "--property=UMask=0077",
            "--property=KillMode=control-group",
            "--property=TimeoutStopSec=5s",
        ])
        .arg(format!("--unit={unit}"))
        .arg(format!("--description={description}"));
    if let Some(address) = keyring_bus {
        let mut option = OsString::from("--setenv=DBUS_SESSION_BUS_ADDRESS=");
        option.push(address);
        command.arg(option);
    }
    command
        .arg("--")
        .arg(helper)
        .args(bridge_arguments(root, paths, fake))
        .output()
        .map_err(|_| "systemd-run is unavailable".into())
}

fn bridge_arguments(root: &Path, paths: &ServicePaths, fake: bool) -> Vec<OsString> {
    let mut arguments = vec![
        root.join("hermetic.sqlite3").into_os_string(),
        root.join("captures").into_os_string(),
        "--operator-socket".into(),
        paths.socket.clone().into_os_string(),
        "--operator-credential-file".into(),
        paths.credential.clone().into_os_string(),
        "--mcp-socket".into(),
        root.join("agent-service.sock").into_os_string(),
        "--credential-root".into(),
        root.join("mcp-clients").into_os_string(),
    ];
    if fake {
        arguments.push("--fake-secrets".into());
    }
    arguments
}

fn matches_command_line(pid: libc::pid_t, helper: &Path, arguments: &[OsString]) -> bool {
    fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|actual| {
        actual
            .strip_suffix(&[0])
            .unwrap_or(&actual)
            .split(|byte| *byte == 0)
            .eq(std::iter::once(helper.as_os_str())
                .chain(arguments.iter().map(OsString::as_os_str))
                .map(OsStrExt::as_bytes))
    })
}

fn matching_peer(stream: &UnixStream, pid: libc::pid_t) -> bool {
    let mut credentials = std::mem::MaybeUninit::<libc::ucred>::uninit();
    let expected = libc::socklen_t::try_from(std::mem::size_of::<libc::ucred>())
        .expect("ucred size fits socklen_t");
    let mut length = expected;
    // SAFETY: the stream descriptor is live and getsockopt may initialize both outputs.
    unsafe {
        if libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            credentials.as_mut_ptr().cast(),
            &raw mut length,
        ) != 0
            || length != expected
        {
            return false;
        }
        let credentials = credentials.assume_init();
        credentials.uid == libc::geteuid() && credentials.pid == pid
    }
}

/// Start or attach to a transient operator service in the systemd user manager.
///
/// # Errors
///
/// Returns an error for unsafe runtime paths, an incompatible unit, or a helper
/// that cannot authenticate and become ready.
pub fn ensure_service(
    root: &Path,
    fake: bool,
    bundled_helper: &Path,
) -> Result<ServicePaths, String> {
    if !root.is_absolute() {
        return Err("operator runtime root must be absolute".into());
    }
    private_directory(root)?;
    let root = root
        .canonicalize()
        .map_err(|_| "operator runtime root is unavailable")?;
    let ipc = root.join("ipc");
    private_directory(&ipc)?;
    let paths = ServicePaths {
        socket: ipc.join("operator.sock"),
        credential: ipc.join("operator.credential"),
    };
    for path in [&paths.socket, &root.join("agent-service.sock")] {
        SocketAddr::from_pathname(path).map_err(|_| "operator socket path is too long")?;
    }
    let unit = service_unit_name(&root);
    let helper = installed_helper(&root, bundled_helper)?;
    let keyring_bus = std::env::var_os("DBUS_SESSION_BUS_ADDRESS");
    let description = unit_description(&helper, fake, keyring_bus.as_deref());
    if inspect_unit(&unit)?.is_none() {
        let launched = launch_unit(
            &unit,
            &description,
            &helper,
            &root,
            &paths,
            fake,
            keyring_bus.as_deref(),
        )?;
        if !launched.status.success() && inspect_unit(&unit)?.is_none() {
            return Err(format!(
                "systemd could not start the operator service ({unit})"
            ));
        }
    }

    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        let Some(current) = inspect_unit(&unit)? else {
            break;
        };
        if !current.transient || current.description != description {
            return Err(format!(
                "operator service configuration changed; stop {unit} before switching helpers"
            ));
        }
        if matches!(
            current.state.as_str(),
            "inactive" | "failed" | "deactivating"
        ) {
            break;
        }
        if current.main_pid > 0
            && let Ok(stream) = UnixStream::connect(&paths.socket)
            && matching_peer(&stream, current.main_pid)
            && health::probe(&paths, stream).is_ok()
        {
            return Ok(paths);
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "operator service did not become ready; inspect the user journal for {unit}"
    ))
}

fn unit_description(helper: &Path, fake: bool, keyring_bus: Option<&OsStr>) -> String {
    let mut fingerprint = Sha256::new();
    fingerprint.update(helper.as_os_str().as_bytes());
    fingerprint.update([0, u8::from(fake)]);
    if let Some(address) = keyring_bus {
        fingerprint.update(address.as_bytes());
    }
    format!(
        "Hermetic operator v1 {}",
        hex_prefix(&fingerprint.finalize()[..16])
    )
}

fn stop_unit(unit: &str, description: &str) -> Result<(), String> {
    let Some(current) = inspect_unit(unit)? else {
        return Ok(());
    };
    if !current.transient || current.description != description {
        return Err("systemd unit changed during the upgrade".into());
    }
    let status = manager_command("/usr/bin/systemctl")
        .args(["stop", "--", unit])
        .output()
        .map_err(|_| "systemctl is unavailable")?;
    if !status.status.success() {
        return Err("operator service could not be stopped for update".into());
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if inspect_unit(unit)?.is_none() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err("stopped systemd unit was not released".into())
}

/// Attach to the current helper, or automatically replace an idle verified helper.
///
/// # Errors
///
/// Returns an error when the unit cannot be verified, started, or safely restored.
pub fn ensure_service_managed_for_operator(
    root: &Path,
    fake: bool,
    bundled_helper: &Path,
) -> Result<(ServicePaths, Option<String>), String> {
    if !root.is_absolute() {
        return Err("operator runtime root must be absolute".into());
    }
    private_directory(root)?;
    let root = root
        .canonicalize()
        .map_err(|_| "operator runtime root is unavailable")?;
    let _lock = UpgradeLock::acquire(&root)?;
    let unit = service_unit_name(&root);
    let Some(current) = inspect_unit(&unit)? else {
        return ensure_service(&root, fake, bundled_helper).map(|paths| (paths, None));
    };
    let bus = std::env::var_os("DBUS_SESSION_BUS_ADDRESS");
    let helper = installed_helper(&root, bundled_helper)?;
    let desired = unit_description(&helper, fake, bus.as_deref());
    if current.description == desired {
        return ensure_service(&root, fake, bundled_helper).map(|paths| (paths, None));
    }

    let paths = ServicePaths {
        socket: root.join("ipc/operator.sock"),
        credential: root.join("ipc/operator.credential"),
    };
    let old = verified_running_helper(&current, &root, &paths, fake, bus.as_deref())?;

    let database = root.join("hermetic.sqlite3");
    owned_file(&database)?;
    let mut connection =
        Connection::open(&database).map_err(|_| "service update could not inspect the database")?;
    connection
        .busy_timeout(Duration::from_secs(2))
        .map_err(|_| "service update could not set database timeout")?;
    // Approval persists before dispatch. Hold the database write reservation from
    // the idle check through service stop so a concurrent approval cannot start a run.
    let transaction = match connection.transaction_with_behavior(TransactionBehavior::Immediate) {
        Ok(transaction) => transaction,
        Err(rusqlite::Error::SqliteFailure(error, _))
            if matches!(
                error.code,
                rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
            ) =>
        {
            return Ok((
                paths,
                Some(format!(
                    "{DEFERRED}: the service is writing to its database."
                )),
            ));
        }
        Err(_) => return Err("service update could not reserve the database".into()),
    };
    if let Err(reason) = check_quiescent(&transaction) {
        return if reason.starts_with(DEFERRED) {
            Ok((paths, Some(reason)))
        } else {
            Err(reason)
        };
    }
    stop_unit(&unit, &current.description)?;
    drop(transaction);
    drop(connection);

    let mut backup_for_rollback = None;
    let result = (|| {
        backup_for_rollback = Some(backup_state(&root, &database, &paths)?);
        ensure_service(&root, fake, bundled_helper)
    })();
    match result {
        Ok(paths) => {
            if let Some(backup) = &backup_for_rollback {
                if let Err(error) = prune_upgrade_backups(backup) {
                    eprintln!("operator service backup cleanup: {error}");
                }
            }
            Ok((paths, None))
        }
        Err(error) => {
            stop_unit(&unit, &desired).map_err(|reason| format!("Service update failed: {error}. Rollback could not stop the replacement: {reason}"))?;
            if let Some(backup) = &backup_for_rollback {
                restore_database(&database, backup).map_err(|reason| {
                    format!("Service update failed: {error}. Database rollback failed: {reason}")
                })?;
            }
            let restored = ensure_service(&root, fake, &old)
                .map_err(|reason| format!("Service update failed: {error}. Previous helper could not be restarted: {reason}"))?;
            if let Some(backup) = &backup_for_rollback {
                if let Err(cleanup_error) = prune_upgrade_backups(backup) {
                    eprintln!("operator service backup cleanup: {cleanup_error}");
                }
            }
            Ok((
                restored,
                Some(format!(
                    "Service update failed. The previous service was restored. {error}"
                )),
            ))
        }
    }
}

fn verified_running_helper(
    current: &Unit,
    root: &Path,
    paths: &ServicePaths,
    fake: bool,
    bus: Option<&OsStr>,
) -> Result<PathBuf, String> {
    let old = fs::read_link(format!("/proc/{}/exe", current.main_pid))
        .map_err(|_| "running operator helper could not be identified")?;
    if !current.transient
        || old.parent() != Some(root.join("helpers").as_path())
        || installed_helper(root, &old)? != old
        || current.description != unit_description(&old, fake, bus)
    {
        return Err("operator service differs from Hermetic's expected configuration".into());
    }
    if !matches_command_line(current.main_pid, &old, &bridge_arguments(root, paths, fake)) {
        return Err("running operator helper arguments do not match this runtime root".into());
    }
    let stream = UnixStream::connect(&paths.socket)
        .map_err(|_| "existing operator service could not be reached")?;
    if !matching_peer(&stream, current.main_pid) {
        return Err("operator socket does not belong to the loaded systemd unit".into());
    }
    health::probe(paths, stream)?;
    Ok(old)
}

fn backup_state(root: &Path, database: &Path, paths: &ServicePaths) -> Result<PathBuf, String> {
    let backups = root.join("service-backups");
    private_directory(&backups)?;
    let backup = backups.join(format!("upgrade-{}", uuid::Uuid::new_v4()));
    private_directory(&backup)?;
    backup_database(database, &backup.join("hermetic.sqlite3"))?;
    copy_private_file(&paths.credential, &backup.join("operator.credential"))?;
    copy_private_tree(&root.join("captures"), &backup.join("captures"))?;
    if root.join("mcp-clients").exists() {
        copy_private_tree(&root.join("mcp-clients"), &backup.join("mcp-clients"))?;
    }
    Ok(backup)
}
