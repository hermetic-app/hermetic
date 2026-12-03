#![allow(clippy::missing_errors_doc, clippy::missing_panics_doc)]

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Mutex;

use zeroize::Zeroizing;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretStoreError {
    Missing,
    Denied,
    Locked,
    Unavailable,
}

impl fmt::Display for SecretStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Missing => "secure-store item is missing",
            Self::Denied => "secure-store access was denied",
            Self::Locked => "secure-store collection is locked",
            Self::Unavailable => "secure store is unavailable",
        })
    }
}

impl std::error::Error for SecretStoreError {}

/// Opaque byte storage. Implementations must never include values in errors or diagnostics.
pub trait SecretStore: Send + Sync {
    fn get(&self, account: &str) -> Result<Zeroizing<Vec<u8>>, SecretStoreError>;
    fn put(&self, account: &str, value: &[u8]) -> Result<(), SecretStoreError>;
    fn delete(&self, account: &str) -> Result<(), SecretStoreError>;
}

#[derive(Default)]
pub struct FakeSecretStore {
    values: Mutex<HashMap<String, Vec<u8>>>,
    denied: Mutex<HashSet<String>>,
    unavailable: Mutex<bool>,
}

impl FakeSecretStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn deny(&self, account: &str) {
        self.denied
            .lock()
            .expect("fake store lock")
            .insert(account.into());
    }

    pub fn allow(&self, account: &str) {
        self.denied.lock().expect("fake store lock").remove(account);
    }

    pub fn set_unavailable(&self, unavailable: bool) {
        *self.unavailable.lock().expect("fake store lock") = unavailable;
    }
}

impl SecretStore for FakeSecretStore {
    fn get(&self, account: &str) -> Result<Zeroizing<Vec<u8>>, SecretStoreError> {
        if *self
            .unavailable
            .lock()
            .map_err(|_| SecretStoreError::Unavailable)?
        {
            return Err(SecretStoreError::Unavailable);
        }
        if self
            .denied
            .lock()
            .map_err(|_| SecretStoreError::Unavailable)?
            .contains(account)
        {
            return Err(SecretStoreError::Denied);
        }
        self.values
            .lock()
            .map_err(|_| SecretStoreError::Unavailable)?
            .get(account)
            .cloned()
            .map(Zeroizing::new)
            .ok_or(SecretStoreError::Missing)
    }

    fn put(&self, account: &str, value: &[u8]) -> Result<(), SecretStoreError> {
        if *self
            .unavailable
            .lock()
            .map_err(|_| SecretStoreError::Unavailable)?
        {
            return Err(SecretStoreError::Unavailable);
        }
        if self
            .denied
            .lock()
            .map_err(|_| SecretStoreError::Unavailable)?
            .contains(account)
        {
            return Err(SecretStoreError::Denied);
        }
        self.values
            .lock()
            .map_err(|_| SecretStoreError::Unavailable)?
            .insert(account.into(), value.to_vec());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), SecretStoreError> {
        if self
            .values
            .lock()
            .map_err(|_| SecretStoreError::Unavailable)?
            .remove(account)
            .is_some()
        {
            Ok(())
        } else {
            Err(SecretStoreError::Missing)
        }
    }
}

#[cfg(target_os = "macos")]
pub struct KeychainSecretStore {
    service: String,
}

#[cfg(target_os = "macos")]
impl KeychainSecretStore {
    #[must_use]
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }
}

#[cfg(target_os = "macos")]
impl SecretStore for KeychainSecretStore {
    fn get(&self, account: &str) -> Result<Zeroizing<Vec<u8>>, SecretStoreError> {
        use security_framework::passwords::{PasswordOptions, generic_password};
        generic_password(PasswordOptions::new_generic_password(
            &self.service,
            account,
        ))
        .map(Zeroizing::new)
        .map_err(map_keychain_error)
    }

    fn put(&self, account: &str, value: &[u8]) -> Result<(), SecretStoreError> {
        use security_framework::passwords::set_generic_password;
        set_generic_password(&self.service, account, value).map_err(map_keychain_error)
    }

    fn delete(&self, account: &str) -> Result<(), SecretStoreError> {
        use security_framework::passwords::delete_generic_password;
        delete_generic_password(&self.service, account).map_err(map_keychain_error)
    }
}

#[cfg(target_os = "macos")]
fn map_keychain_error(error: security_framework::base::Error) -> SecretStoreError {
    match error.code() {
        -25_300 => SecretStoreError::Missing,
        -25_293 | -25_294 | -128 => SecretStoreError::Denied,
        _ => SecretStoreError::Unavailable,
    }
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::SecretServiceStore;
