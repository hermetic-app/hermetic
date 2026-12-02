use std::path::{Path, PathBuf};

pub use hermetic_service_supervision::ServicePaths;

pub fn ensure_service(root: &Path, fake: bool) -> Result<ServicePaths, String> {
    service_with(root, fake, false)
}

pub fn ensure_service_managed(root: &Path, fake: bool) -> Result<ServicePaths, String> {
    service_with(root, fake, true)
}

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
    let executable = std::env::current_exe().map_err(|_| "Tauri executable is unavailable")?;
    Ok(executable
        .parent()
        .ok_or("Tauri executable has no parent")?
        .join("operator-bridge"))
}

fn service_with(root: &Path, fake: bool, managed: bool) -> Result<ServicePaths, String> {
    let helper = bundled_helper()?;
    if managed {
        hermetic_service_supervision::ensure_service_managed(root, fake, &helper)
    } else {
        hermetic_service_supervision::ensure_service(root, fake, &helper)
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
