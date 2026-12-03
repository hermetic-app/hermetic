use std::collections::HashMap;
use std::time::Duration;

use secret_service::blocking::{Collection, Item, SecretService};
use secret_service::{EncryptionType, Error};
use zbus::blocking::connection::Builder;
use zeroize::Zeroizing;

use super::{SecretStore, SecretStoreError};
use crate::environment::MASTER_KEY_ID;

const CONTENT_TYPE: &str = "application/octet-stream";

pub struct SecretServiceStore;

impl SecretStore for SecretServiceStore {
    fn get(&self, account: &str) -> Result<Zeroizing<Vec<u8>>, SecretStoreError> {
        let service = connect(false)?;
        let collection = default_collection(&service)?;
        let item = find(&collection, account)?.ok_or(SecretStoreError::Missing)?;
        item.get_secret().map(Zeroizing::new).map_err(map_error)
    }

    fn put(&self, account: &str, value: &[u8]) -> Result<(), SecretStoreError> {
        let service = connect(account == MASTER_KEY_ID)?;
        let collection = default_collection(&service)?;
        if let Some(item) = find(&collection, account)? {
            if account == MASTER_KEY_ID {
                // A second initializer must use the first provisioned key.
                return Ok(());
            }
            return item.set_secret(value, CONTENT_TYPE).map_err(map_error);
        }
        collection
            .create_item("Hermetic", attributes(account), value, false, CONTENT_TYPE)
            .map(|_| ())
            .map_err(map_error)
    }

    fn delete(&self, account: &str) -> Result<(), SecretStoreError> {
        let service = connect(false)?;
        let collection = default_collection(&service)?;
        let item = find(&collection, account)?.ok_or(SecretStoreError::Missing)?;
        item.delete().map_err(map_error)
    }
}

fn connect(provision_master: bool) -> Result<SecretService<'static>, SecretStoreError> {
    let connection = Builder::session()
        .and_then(|builder| builder.method_timeout(Duration::from_secs(5)).build())
        .map_err(|error| map_error(Error::Zbus(error)))?;
    if provision_master {
        // Name ownership lasts for this connection, serializing provisioning across databases.
        connection
            .request_name("com.hermetic.operator.MasterKeyProvision")
            .map_err(|error| map_error(Error::Zbus(error)))?;
    }
    SecretService::connect_with_existing(EncryptionType::Dh, connection).map_err(map_error)
}

fn default_collection<'a>(
    service: &'a SecretService<'_>,
) -> Result<Collection<'a>, SecretStoreError> {
    let collection = service.get_default_collection().map_err(map_error)?;
    match service.get_collection_by_alias("session") {
        Ok(session) if session.collection_path == collection.collection_path => {
            return Err(SecretStoreError::Unavailable);
        }
        Ok(_) | Err(Error::NoResult) => {}
        Err(error) => return Err(map_error(error)),
    }
    collection.ensure_unlocked().map_err(map_error)?;
    Ok(collection)
}

fn attributes(account: &str) -> HashMap<&str, &str> {
    HashMap::from([
        ("application", "com.hermetic.operator"),
        ("account", account),
    ])
}

fn find<'a>(
    collection: &'a Collection<'a>,
    account: &str,
) -> Result<Option<Item<'a>>, SecretStoreError> {
    let mut matches = collection
        .search_items(attributes(account))
        .map_err(map_error)?;
    if matches.len() > 1 {
        return Err(SecretStoreError::Unavailable);
    }
    Ok(matches.pop())
}

fn map_error(error: Error) -> SecretStoreError {
    use zbus::fdo::Error::{AccessDenied, AuthFailed};

    match error {
        Error::Locked => SecretStoreError::Locked,
        Error::Prompt | Error::ZbusFdo(AccessDenied(_) | AuthFailed(_)) => SecretStoreError::Denied,
        Error::Zbus(zbus::Error::MethodError(name, _, _)) => match name.as_str() {
            "org.freedesktop.Secret.Error.IsLocked" => SecretStoreError::Locked,
            "org.freedesktop.DBus.Error.AccessDenied" | "org.freedesktop.DBus.Error.AuthFailed" => {
                SecretStoreError::Denied
            }
            _ => SecretStoreError::Unavailable,
        },
        _ => SecretStoreError::Unavailable,
    }
}
