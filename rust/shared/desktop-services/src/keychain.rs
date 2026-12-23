//! The OS keychain backend over keyring 4.1.6 (the version in `desktop/Cargo.lock`, persistence.md
//! §4), behind the `keyring` feature.
//!
//! The service and account names are the TS app's ([`crate::credentials::CREDENTIAL_SERVICE`] and
//! `v1:<integration>:<profile>:<field>`), so entries carry over; on macOS an ad-hoc signed build
//! may prompt once per item, which the app handles with the interactive pause in
//! [`crate::credentials::CredentialStore`].

use std::sync::{Mutex, MutexGuard, PoisonError};

use keyring::Entry;

use crate::credentials::{BackendError, CREDENTIAL_SERVICE, CredentialBackend, CredentialStore};

/// One keychain call at a time: a quiet one turns the prompts off for the whole process
/// (`CREDENTIAL_ACCESS` in `desktop/src/credentials.rs`).
static ACCESS: Mutex<()> = Mutex::new(());

fn access() -> MutexGuard<'static, ()> {
    ACCESS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the Security framework answers when there is no such item (`errSecItemNotFound`).
#[cfg(any(target_os = "macos", test))]
const ITEM_NOT_FOUND: i32 = -25300;

/// Whether `search` finds an item, with the system's prompts off from `quiet` until it is done.
/// Without them off nothing is searched.
#[cfg(any(target_os = "macos", test))]
fn found_quietly<Quiet>(
    quiet: impl FnOnce() -> Result<Quiet, i32>,
    search: impl FnOnce() -> Result<usize, i32>,
) -> Result<bool, BackendError> {
    let _quiet = quiet().map_err(|_| BackendError::Unavailable)?;
    match search() {
        Ok(count) => Ok(count > 0),
        Err(ITEM_NOT_FOUND) => Ok(false),
        Err(_) => Err(BackendError::Locked),
    }
}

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
    /// Looks at the item's attributes only and never asks the person: reading the value could
    /// show the system's password prompt.
    #[cfg(target_os = "macos")]
    fn exists(&self, account: &str) -> Result<bool, BackendError> {
        use security_framework::item::{ItemClass, ItemSearchOptions};
        use security_framework::os::macos::keychain::SecKeychain;

        let _access = access();
        found_quietly(
            || SecKeychain::disable_user_interaction().map_err(|error| error.code()),
            || {
                ItemSearchOptions::new()
                    .class(ItemClass::generic_password())
                    .service(CREDENTIAL_SERVICE)
                    .account(account)
                    .load_attributes(true)
                    .load_data(false)
                    .search()
                    .map(|items| items.len())
                    .map_err(|error| error.code())
            },
        )
    }

    #[cfg(not(target_os = "macos"))]
    fn exists(&self, account: &str) -> Result<bool, BackendError> {
        let _access = access();
        match Self::entry(account)?.get_password() {
            Ok(_) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    fn read(&self, account: &str) -> Result<Option<String>, BackendError> {
        let _access = access();
        match Self::entry(account)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    fn write(&self, account: &str, value: &str) -> Result<(), BackendError> {
        let _access = access();
        Self::entry(account)?
            .set_password(value)
            .map_err(map_keyring_error)
    }

    fn remove(&self, account: &str) -> Result<(), BackendError> {
        let _access = access();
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

    /// Whether there is a key is asked with the prompts off for exactly as long as the search runs.
    #[test]
    fn a_key_is_looked_up_with_the_prompts_off() {
        use std::cell::Cell;

        struct Quiet<'a>(&'a Cell<bool>);
        impl Drop for Quiet<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }

        let quiet = Cell::new(false);
        let ask = |answer: Result<usize, i32>| {
            let found = found_quietly(
                || {
                    quiet.set(true);
                    Ok(Quiet(&quiet))
                },
                || {
                    assert!(quiet.get(), "searched while the system could ask");
                    answer
                },
            );
            assert!(!quiet.get(), "the prompts come back");
            found
        };
        assert_eq!(ask(Ok(1)), Ok(true));
        assert_eq!(ask(Ok(0)), Ok(false));
        assert_eq!(ask(Err(ITEM_NOT_FOUND)), Ok(false));
        // A locked keychain that may not ask (`errSecInteractionNotAllowed`).
        assert_eq!(ask(Err(-25308)), Err(BackendError::Locked));
        assert_eq!(
            found_quietly(|| Err::<(), i32>(-1), || panic!("searched aloud")),
            Err(BackendError::Unavailable)
        );
    }

    /// The status of a key only asks whether it is there.
    #[test]
    fn a_status_never_reads_the_value() {
        use crate::credentials::{CredentialRef, CredentialStatus};

        struct AttributesOnly;
        impl CredentialBackend for AttributesOnly {
            fn exists(&self, account: &str) -> Result<bool, BackendError> {
                Ok(account.contains("openai"))
            }
            fn read(&self, _: &str) -> Result<Option<String>, BackendError> {
                panic!("read the value")
            }
            fn write(&self, _: &str, _: &str) -> Result<(), BackendError> {
                panic!("wrote a value")
            }
            fn remove(&self, _: &str) -> Result<(), BackendError> {
                panic!("removed a value")
            }
        }

        let store = CredentialStore::new(AttributesOnly);
        let status = |integration: &str| {
            store.status(&CredentialRef {
                integration_id: integration.into(),
                profile_id: "default".into(),
                field: "api-key".into(),
            })
        };
        assert_eq!(status("openai"), Ok(CredentialStatus::Configured));
        assert_eq!(status("other"), Ok(CredentialStatus::Missing));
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
