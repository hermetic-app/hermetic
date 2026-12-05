use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::sync::Mutex;
#[cfg(target_os = "macos")]
use std::sync::{Mutex, atomic::{AtomicBool, Ordering}};

pub use hermetic_service_supervision::ServicePaths;

#[cfg(target_os = "macos")]
static PROGRESS_OWNER: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "macos")]
static PROGRESS_STAGE: Mutex<Option<&'static str>> = Mutex::new(None);

#[cfg(target_os = "macos")]
fn publish_progress(phase: &'static str) {
    if let Ok(mut stage) = PROGRESS_STAGE.lock() {
        *stage = Some(phase);
    }
}

#[cfg(target_os = "macos")]
fn with_service_progress<T>(operation: impl FnOnce() -> T) -> T {
    if PROGRESS_OWNER
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return operation();
    }
    struct ClearOwner;
    impl Drop for ClearOwner {
        fn drop(&mut self) {
            if let Ok(mut stage) = PROGRESS_STAGE.lock() {
                *stage = None;
            }
            PROGRESS_OWNER.store(false, Ordering::Release);
        }
    }
    let _owner = ClearOwner;
    publish_progress("checking_service");
    hermetic_service_supervision::with_progress(publish_progress, operation)
}

pub fn progress_status() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        PROGRESS_STAGE.lock().ok()?.map(str::to_owned)
    }
    #[cfg(target_os = "linux")]
    {
        None
    }
}

pub fn ensure_service(root: &Path, fake: bool) -> Result<ServicePaths, String> {
    hermetic_service_supervision::ensure_service(root, fake, &bundled_helper()?)
}

#[cfg(target_os = "macos")]
pub fn ensure_service_managed(root: &Path, fake: bool) -> Result<ServicePaths, String> {
    hermetic_service_supervision::ensure_service_managed(root, fake, &bundled_helper()?)
}

#[cfg(target_os = "macos")]
pub fn ensure_service_managed_for_operator(
    root: &Path,
    fake: bool,
) -> Result<(ServicePaths, Option<String>), String> {
    hermetic_service_supervision::ensure_service_managed_for_operator(
        root,
        fake,
        &bundled_helper()?,
    )
}

fn bundled_helper() -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    let helper_name = "operator-bridge";
    #[cfg(target_os = "linux")]
    let helper_name = "hermetic-operator-bridge";
    let executable = std::env::current_exe().map_err(|_| "Tauri executable is unavailable")?;
    Ok(executable
        .parent()
        .ok_or("Tauri executable has no parent")?
        .join(helper_name))
}

#[cfg(target_os = "linux")]
type Attachment = (ServicePaths, Option<String>);

#[cfg(target_os = "linux")]
static ATTACHED_SERVICE: Mutex<Option<Attachment>> = Mutex::new(None);

#[cfg(target_os = "linux")]
fn attach(recheck_pending: bool) -> Result<Attachment, String> {
    let mut attached = ATTACHED_SERVICE
        .lock()
        .map_err(|_| "operator attachment lock failed")?;
    if attached.is_none()
        || (recheck_pending
            && attached.as_ref().is_some_and(|(_, notice)| {
                notice
                    .as_deref()
                    .is_some_and(|notice| notice.starts_with("service update waiting:"))
            }))
    {
        *attached = Some(
            hermetic_service_supervision::ensure_service_managed_for_operator(
                &runtime_root()?,
                fake_secrets_requested(),
                &bundled_helper()?,
            )?,
        );
    }
    let (paths, notice) = attached.as_ref().expect("operator service was attached");
    Ok((
        ServicePaths {
            socket: paths.socket.clone(),
            credential: paths.credential.clone(),
        },
        notice.clone(),
    ))
}

pub fn operator_paths() -> Result<ServicePaths, String> {
    if let Some(paths) = override_paths()? {
        return Ok(paths);
    }
    #[cfg(target_os = "macos")]
    {
        with_service_progress(|| {
            ensure_service_managed_for_operator(&runtime_root()?, fake_secrets_requested())
                .map(|(paths, _)| paths)
        })
    }
    #[cfg(target_os = "linux")]
    {
        attach(false).map(|(paths, _)| paths)
    }
}

#[cfg(target_os = "linux")]
pub fn forget_attachment(paths: &ServicePaths) {
    if let Ok(mut attached) = ATTACHED_SERVICE.lock()
        && attached
            .as_ref()
            .is_some_and(|(cached, _)| cached.socket == paths.socket)
    {
        *attached = None;
    }
}

pub fn update_status() -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        if override_paths()?.is_some() {
            return Ok(None);
        }
        with_service_progress(|| {
            ensure_service_managed_for_operator(&runtime_root()?, fake_secrets_requested())
                .map(|(_, pending)| pending)
        })
    }
    #[cfg(target_os = "linux")]
    {
        if override_paths()?.is_some() {
            return Ok(None);
        }
        attach(true).map(|(_, notice)| notice)
    }
}

pub fn override_paths() -> Result<Option<ServicePaths>, String> {
    hermetic_service_supervision::override_paths()
}

pub fn test_runtime_root() -> Option<PathBuf> {
    hermetic_service_supervision::test_runtime_root()
}

pub fn fake_secrets_requested() -> bool {
    hermetic_service_supervision::fake_secrets_requested()
}

pub fn runtime_root() -> Result<PathBuf, String> {
    match test_runtime_root() {
        Some(root) => Ok(root),
        None => hermetic_service_supervision::default_runtime_root(),
    }
}
