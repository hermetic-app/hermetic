use std::fmt::Write as _;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
#[cfg(target_os = "macos")]
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
#[cfg(target_os = "macos")]
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;
#[cfg(target_os = "macos")]
use std::thread;
#[cfg(target_os = "macos")]
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
use plist::{Dictionary, Value};
use sha2::{Digest, Sha256};

mod health;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod upgrade;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod upgrade_state;

#[cfg(target_os = "linux")]
pub use linux::{ensure_service, ensure_service_managed_for_operator, service_unit_name};
#[cfg(target_os = "macos")]
pub use upgrade::{ensure_service_managed, ensure_service_managed_for_operator};

pub struct ServicePaths {
    pub socket: PathBuf,
    pub credential: PathBuf,
}

fn private_directory(path: &Path) -> Result<(), String> {
    if !path.exists() {
        let mut builder = DirBuilder::new();
        builder.recursive(true).mode(0o700);
        builder
            .create(path)
            .map_err(|_| "operator directory could not be created")?;
    }
    let metadata = fs::symlink_metadata(path).map_err(|_| "operator directory is unavailable")?;
    if !metadata.is_dir() || metadata.uid() != unsafe { libc::geteuid() } {
        return Err("operator directory is not private".into());
    }
    if metadata.permissions().mode() & 0o077 != 0 {
        #[cfg(target_os = "linux")]
        return Err("operator directory is not private".into());
        #[cfg(target_os = "macos")]
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))
            .map_err(|_| "operator directory could not be made private")?;
    }
    Ok(())
}

fn bundled_helper(helper: &Path) -> Result<PathBuf, String> {
    let metadata = fs::symlink_metadata(helper).map_err(|_| "bundled operator helper is absent")?;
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
        return Err("bundled operator helper is not a trusted executable file".into());
    }
    Ok(helper.to_path_buf())
}

/// Per-user production data root.
///
/// # Errors
///
/// Returns an error if the user's home directory is unavailable.
pub fn default_runtime_root() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("home directory is unavailable")?;
    let home = PathBuf::from(home);
    if !home.is_absolute() {
        return Err("home directory is not absolute".into());
    }
    #[cfg(target_os = "macos")]
    let root = home.join("Library/Application Support/Hermetic");
    #[cfg(target_os = "linux")]
    let root = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"))
        .join("hermetic");
    Ok(root)
}

fn installed_helper(root: &Path, bundled_path: &Path) -> Result<PathBuf, String> {
    let bundled = bundled_helper(bundled_path)?;
    let bytes = fs::read(&bundled).map_err(|_| "bundled operator helper could not be read")?;
    let digest = Sha256::digest(&bytes);
    let suffix = hex_prefix(&digest[..12]);
    let directory = root.join("helpers");
    private_directory(&directory)?;
    let destination = directory.join(format!("operator-bridge-{suffix}"));
    if !destination.exists() {
        let temporary = directory.join(format!(".install-{}", uuid::Uuid::new_v4()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(&temporary)
            .map_err(|_| "operator helper could not be installed")?;
        file.write_all(&bytes)
            .map_err(|_| "operator helper could not be installed")?;
        file.sync_all()
            .map_err(|_| "operator helper could not be synced")?;
        fs::rename(&temporary, &destination)
            .map_err(|_| "operator helper could not be installed")?;
    }
    let metadata = fs::symlink_metadata(&destination)
        .map_err(|_| "installed operator helper is unavailable")?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
        || Sha256::digest(
            fs::read(&destination).map_err(|_| "installed operator helper is unreadable")?,
        ) != digest
    {
        return Err("installed operator helper is not private or does not match the bundle".into());
    }
    Ok(destination)
}

#[cfg(target_os = "macos")]
fn service_label(root: &Path) -> String {
    let digest = Sha256::digest(root.as_os_str().as_bytes());
    let suffix = hex_prefix(&digest[..8]);
    format!("com.hermetic.operator.prototype.{suffix}")
}

#[cfg(target_os = "macos")]
fn fixture_keychain_service(root: &Path) -> String {
    let digest = Sha256::digest(root.as_os_str().as_bytes());
    format!("com.hermetic.operator.fixture.{}", hex_prefix(&digest[..8]))
}

#[cfg(target_os = "macos")]
fn keychain_service_for(root: &Path, fake: bool) -> Result<Option<String>, String> {
    if std::env::var("HERMETIC_OPERATOR_REAL_KEYCHAIN_FIXTURE").as_deref() != Ok("1") {
        return Ok(None);
    }
    let disposable_name = root
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("hermetic-tauri-keychain."));
    if fake
        || test_runtime_root().as_deref() != Some(root)
        || root.parent() != Some(Path::new("/private/tmp"))
        || !disposable_name
    {
        return Err("real-Keychain fixture requires an isolated temporary runtime root".into());
    }
    Ok(Some(fixture_keychain_service(root)))
}

fn hex_prefix(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(output, "{byte:02x}").expect("writing to a String cannot fail");
    }
    output
}

#[cfg(target_os = "macos")]
fn launch_agent_bytes(
    label: &str,
    helper: &Path,
    root: &Path,
    paths: &ServicePaths,
    fake: bool,
    keychain_service: Option<&str>,
) -> Result<Vec<u8>, String> {
    let mut arguments = vec![
        helper.to_string_lossy().into_owned(),
        root.join("hermetic.sqlite3").to_string_lossy().into_owned(),
        root.join("captures").to_string_lossy().into_owned(),
        "--operator-socket".into(),
        paths.socket.to_string_lossy().into_owned(),
        "--operator-credential-file".into(),
        paths.credential.to_string_lossy().into_owned(),
        "--mcp-socket".into(),
        root.join("agent-service.sock")
            .to_string_lossy()
            .into_owned(),
        "--credential-root".into(),
        root.join("mcp-clients").to_string_lossy().into_owned(),
    ];
    if fake {
        arguments.push("--fake-secrets".into());
    }
    if let Some(service) = keychain_service {
        arguments.push("--fixture-keychain-service".into());
        arguments.push(service.into());
    }
    let mut dictionary = Dictionary::new();
    dictionary.insert("Label".into(), Value::String(label.into()));
    dictionary.insert(
        "ProgramArguments".into(),
        Value::Array(arguments.into_iter().map(Value::String).collect()),
    );
    dictionary.insert("RunAtLoad".into(), Value::Boolean(true));
    dictionary.insert("KeepAlive".into(), Value::Boolean(true));
    if fake && let Ok(bytes) = std::env::var("HERMETIC_FIXTURE_LIVE_RING_BYTES") {
        let mut environment = Dictionary::new();
        environment.insert(
            "HERMETIC_FIXTURE_LIVE_RING_BYTES".into(),
            Value::String(bytes),
        );
        dictionary.insert(
            "EnvironmentVariables".into(),
            Value::Dictionary(environment),
        );
    }
    let mut bytes = Vec::new();
    plist::to_writer_xml(&mut bytes, &Value::Dictionary(dictionary))
        .map_err(|_| "launch agent configuration could not be encoded")?;
    Ok(bytes)
}

#[cfg(target_os = "macos")]
fn ensure_plist(path: &Path, expected: &[u8]) -> Result<(), String> {
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)
        .map_err(|_| "launch agent configuration could not be created")?;
    file.write_all(expected)
        .map_err(|_| "launch agent configuration could not be written")?;
    file.sync_all()
        .map_err(|_| "launch agent configuration could not be synced")?;
    match fs::hard_link(&temporary, path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err("launch agent configuration could not be installed".into()),
    }
    let _ = fs::remove_file(temporary);
    let metadata =
        fs::symlink_metadata(path).map_err(|_| "launch agent configuration is unavailable")?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err("launch agent configuration is not private".into());
    }
    if fs::read(path).map_err(|_| "launch agent configuration could not be read")? != expected {
        return Err(
            "launch agent configuration changed; explicit service upgrade is required".into(),
        );
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn launchctl(args: &[&str]) -> Result<bool, String> {
    let result = Command::new("/bin/launchctl")
        .args(args)
        .output()
        .map_err(|_| "launchctl is unavailable")?;
    Ok(result.status.success())
}

/// Install and attach to one per-user operator helper.
///
/// # Errors
///
/// Returns an error for unsafe paths, a conflicting launch agent, or an unavailable helper.
#[cfg(target_os = "macos")]
pub fn ensure_service(
    root: &Path,
    fake: bool,
    bundled_helper_path: &Path,
) -> Result<ServicePaths, String> {
    if !root.is_absolute() {
        return Err("operator runtime root must be absolute".into());
    }
    let keychain_service = keychain_service_for(root, fake)?;
    private_directory(root)?;
    let ipc = root.join("ipc");
    private_directory(&ipc)?;
    let paths = ServicePaths {
        socket: ipc.join("operator.sock"),
        credential: ipc.join("operator.credential"),
    };
    let label = service_label(root);
    let domain = format!("gui/{}", unsafe { libc::geteuid() });
    let target = format!("{domain}/{label}");
    let helper = installed_helper(root, bundled_helper_path)?;
    let plist_path = root.join("launch-agent.plist");
    let configuration = launch_agent_bytes(
        &label,
        &helper,
        root,
        &paths,
        fake,
        keychain_service.as_deref(),
    )?;
    ensure_plist(&plist_path, &configuration)?;
    if !launchctl(&["print", &target])?
        && !launchctl(&["bootstrap", &domain, &plist_path.to_string_lossy()])?
        && !launchctl(&["print", &target])?
    {
        return Err("per-user operator service could not be registered with launchd".into());
    }
    // A newly installed helper may wait for the login Keychain on its first start.
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if UnixStream::connect(&paths.socket).is_ok() && paths.credential.exists() {
            return Ok(paths);
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err("per-user operator service did not become ready".into())
}

/// Read a paired socket and credential override for disposable fixtures.
///
/// # Errors
///
/// Returns an error if only one override is set.
pub fn override_paths() -> Result<Option<ServicePaths>, String> {
    match (
        std::env::var_os("HERMETIC_OPERATOR_SOCKET"),
        std::env::var_os("HERMETIC_OPERATOR_CREDENTIAL_FILE"),
    ) {
        (Some(socket), Some(credential)) => Ok(Some(ServicePaths {
            socket: PathBuf::from(socket),
            credential: PathBuf::from(credential),
        })),
        (None, None) => Ok(None),
        _ => Err("operator socket and credential overrides must be set together".into()),
    }
}

pub fn test_runtime_root() -> Option<PathBuf> {
    std::env::var_os("HERMETIC_OPERATOR_RUNTIME_ROOT").map(PathBuf::from)
}

#[must_use]
pub fn fake_secrets_requested() -> bool {
    test_runtime_root().is_some()
        && std::env::var("HERMETIC_OPERATOR_FAKE_SECRETS")
            .ok()
            .as_deref()
            == Some("1")
}
