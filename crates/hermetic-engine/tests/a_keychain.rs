#![cfg(target_os = "macos")]

use hermetic_engine::{KeychainSecretStore, SecretStore, SecretStoreError};
#[test]
#[ignore = "requires authorization to use the login Keychain"]
fn macos_keychain_adapter_round_trips_a_synthetic_item() {
    let service = format!("com.hermetic.stage04.test.{}", std::process::id());
    let account = "synthetic-account";
    let store = KeychainSecretStore::new(service);
    store.put(account, b"synthetic-value").unwrap();
    let fetched = store.get(account);
    let deleted = store.delete(account);
    assert_eq!(&*fetched.unwrap(), b"synthetic-value");
    deleted.unwrap();
    assert_eq!(store.get(account).unwrap_err(), SecretStoreError::Missing);
}
