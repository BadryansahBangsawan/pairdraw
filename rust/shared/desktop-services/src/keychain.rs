//! The OS keychain backend over keyring 4.1.6 (the version in `desktop/Cargo.lock`, persistence.md
//! §4), behind the `keyring` feature.
//!
//! The service and account names are the TS app's ([`crate::credentials::CREDENTIAL_SERVICE`] and
//! `v1:<integration>:<profile>:<field>`), so entries carry over; on macOS an ad-hoc signed build
//! may prompt once per item, which the app handles with the interactive pause in
//! [`crate::credentials::CredentialStore`].

use keyring::Entry;

use crate::credentials::{BackendError, CREDENTIAL_SERVICE, CredentialBackend, CredentialStore};

/// The real keychain: Apple Keychain Services, Windows Credential Manager, or Secret Service on
/// Linux, selected by keyring's `v1` feature.
#[derive(Debug, Default)]
pub struct KeyringCredentialBackend;

impl KeyringCredentialBackend {
    pub fn new() -> Self {
        Self
    }

    fn entry(account: &str) -> Result<Entry, BackendError> {
        Entry::new(CREDENTIAL_SERVICE, account).map_err(map_keyring_error)
    }
}

/// Maps keyring's errors to the app's backend errors, as `desktop/src/credentials.rs` does.
pub fn map_keyring_error(error: keyring::Error) -> BackendError {
    match error {
        keyring::Error::NoStorageAccess(_) => BackendError::Locked,
        keyring::Error::NoDefaultStore
        | keyring::Error::NotSupportedByStore(_)
        | keyring::Error::PlatformFailure(_) => BackendError::Unavailable,
        _ => BackendError::Failed,
    }
}

impl CredentialBackend for KeyringCredentialBackend {
    fn exists(&self, account: &str) -> Result<bool, BackendError> {
        match Self::entry(account)?.get_password() {
            Ok(_) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    fn read(&self, account: &str) -> Result<Option<String>, BackendError> {
        match Self::entry(account)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    fn write(&self, account: &str, value: &str) -> Result<(), BackendError> {
        Self::entry(account)?
            .set_password(value)
            .map_err(map_keyring_error)
    }

    fn remove(&self, account: &str) -> Result<(), BackendError> {
        match Self::entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(map_keyring_error(error)),
        }
    }
}

impl From<KeyringCredentialBackend> for CredentialStore<KeyringCredentialBackend> {
    fn from(backend: KeyringCredentialBackend) -> Self {
        CredentialStore::new(backend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_keyring_errors_to_the_app_errors() {
        assert_eq!(
            map_keyring_error(keyring::Error::NoEntry),
            BackendError::Failed
        );
        assert_eq!(
            map_keyring_error(keyring::Error::NoDefaultStore),
            BackendError::Unavailable
        );
        assert_eq!(
            map_keyring_error(keyring::Error::NotSupportedByStore("x".into())),
            BackendError::Unavailable
        );
        assert_eq!(
            map_keyring_error(keyring::Error::BadEncoding(vec![])),
            BackendError::Failed
        );
    }

    #[test]
    fn uses_the_ts_service_name() {
        let id = option_env!("PAIRDRAW_DATA_ID").filter(|id| !id.is_empty());
        assert_eq!(
            CREDENTIAL_SERVICE,
            format!("{}.credentials", id.unwrap_or("engineer.badry.pairdraw"))
        );
        let backend = KeyringCredentialBackend::new();
        let store: CredentialStore<KeyringCredentialBackend> = backend.into();
        assert!(!store.access_paused());
    }
}
