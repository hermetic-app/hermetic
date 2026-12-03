use std::ffi::{OsStr, OsString};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::path::Path;
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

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
        .arg(root.join("hermetic.sqlite3"))
        .arg(root.join("captures"))
        .arg("--operator-socket")
        .arg(&paths.socket)
        .arg("--operator-credential-file")
        .arg(&paths.credential)
        .arg("--mcp-socket")
        .arg(root.join("agent-service.sock"))
        .arg("--credential-root")
        .arg(root.join("mcp-clients"))
        .args(fake.then_some("--fake-secrets"))
        .output()
        .map_err(|_| "systemd-run is unavailable".into())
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
    let mut fingerprint = Sha256::new();
    fingerprint.update(helper.as_os_str().as_bytes());
    fingerprint.update([0, u8::from(fake)]);
    if let Some(address) = &keyring_bus {
        fingerprint.update(address.as_bytes());
    }
    let description = format!(
        "Hermetic operator v1 {}",
        hex_prefix(&fingerprint.finalize()[..16])
    );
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
