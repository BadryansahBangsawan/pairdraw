//! Credentials in the OS keychain behind a backend trait, ported from `desktop/src/credentials.rs`
//! (persistence.md §4 and ADR-015).
//!
//! The service and account names stay the TS app's, so entries carry over:
//! service `engineer.badry.pairdraw.credentials`, accounts `v1:<integration>:<profile>:<field>`
//! and `v1:system:default:availability`. The OS keychain backend (keyring 4.1.6) belongs to the
//! app (`rust/desktop`), which implements [`CredentialBackend`]; [`MemoryCredentialBackend`] is
//! the in-memory fake for tests and the headless driver.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::scope::BUNDLE_IDENTIFIER;

const SERVICE_SUFFIX: &str = ".credentials";
const SERVICE_LENGTH: usize = BUNDLE_IDENTIFIER.len() + SERVICE_SUFFIX.len();
const SERVICE_BYTES: [u8; SERVICE_LENGTH] = {
    let (id, suffix) = (BUNDLE_IDENTIFIER.as_bytes(), SERVICE_SUFFIX.as_bytes());
    let mut out = [0; SERVICE_LENGTH];
    let mut at = 0;
    while at < SERVICE_LENGTH {
        out[at] = if at < id.len() {
            id[at]
        } else {
            suffix[at - id.len()]
        };
        at += 1;
    }
    out
};
/// The keychain service every Pairdraw credential is stored under: `<id>.credentials`.
pub const CREDENTIAL_SERVICE: &str = match std::str::from_utf8(&SERVICE_BYTES) {
    Ok(service) => service,
    Err(_) => panic!("the data id is ASCII"),
};
/// The account the availability probe checks.
pub const AVAILABILITY_ACCOUNT: &str = "v1:system:default:availability";
/// The longest a reference segment may be.
pub const MAX_SEGMENT_LENGTH: usize = 64;
/// The longest a credential value may be.
pub const MAX_CREDENTIAL_LENGTH: usize = 16 * 1024;

/// Which credential is meant: `{ integrationId, profileId, field }` in JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialRef {
    pub integration_id: String,
    pub profile_id: String,
    pub field: String,
}

/// The error codes the UI knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CredentialErrorCode {
    InvalidReference,
    InvalidValue,
    Locked,
    Unavailable,
    Failed,
}

/// A credential operation failure with the message the TS app shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialError {
    pub code: CredentialErrorCode,
    pub message: String,
}

impl CredentialError {
    fn new(code: CredentialErrorCode, message: &str) -> Self {
        Self {
            code,
            message: message.to_owned(),
        }
    }

    fn paused(code: CredentialErrorCode) -> Self {
        Self::new(
            code,
            "Credential access is paused; retry explicitly from Settings",
        )
    }
}

/// The status of one credential (`CredentialStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CredentialStatus {
    Configured,
    Missing,
    Locked,
    Unavailable,
}

/// Whether the system credential store can be reached (`CredentialStoreAvailability`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CredentialStoreAvailability {
    Available,
    Locked,
    Unavailable,
}

/// What a backend can report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendError {
    Locked,
    Unavailable,
    Failed,
}

impl BackendError {
    fn public_error(self) -> CredentialError {
        match self {
            BackendError::Locked => CredentialError::new(
                CredentialErrorCode::Locked,
                "The system credential store is locked",
            ),
            BackendError::Unavailable => CredentialError::new(
                CredentialErrorCode::Unavailable,
                "The system credential store is unavailable",
            ),
            BackendError::Failed => CredentialError::new(
                CredentialErrorCode::Failed,
                "The credential operation failed",
            ),
        }
    }
}

/// The OS keychain seam. The app implements it with keyring 4.1.6 over
/// [`CREDENTIAL_SERVICE`] and the account names [`account_for`] builds.
pub trait CredentialBackend {
    fn exists(&self, account: &str) -> Result<bool, BackendError> {
        self.read(account).map(|value| value.is_some())
    }
    fn read(&self, account: &str) -> Result<Option<String>, BackendError>;
    fn write(&self, account: &str, value: &str) -> Result<(), BackendError>;
    fn remove(&self, account: &str) -> Result<(), BackendError>;
}

/// The in-memory fake for tests and headless runs;
/// [`Self::with_failure`] makes every call return a backend error (for lock/unavailable paths).
#[derive(Default)]
pub struct MemoryCredentialBackend {
    values: Mutex<HashMap<String, String>>,
    failure: Option<BackendError>,
}

impl MemoryCredentialBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_failure(failure: BackendError) -> Self {
        Self {
            values: Mutex::new(HashMap::new()),
            failure: Some(failure),
        }
    }

    fn fail(&self) -> Result<(), BackendError> {
        match self.failure {
            Some(failure) => Err(failure),
            None => Ok(()),
        }
    }
}

impl CredentialBackend for MemoryCredentialBackend {
    fn read(&self, account: &str) -> Result<Option<String>, BackendError> {
        self.fail()?;
        let values = self.values.lock().map_err(|_| BackendError::Failed)?;
        Ok(values.get(account).cloned())
    }

    fn write(&self, account: &str, value: &str) -> Result<(), BackendError> {
        self.fail()?;
        let mut values = self.values.lock().map_err(|_| BackendError::Failed)?;
        values.insert(account.to_owned(), value.to_owned());
        Ok(())
    }

    fn remove(&self, account: &str) -> Result<(), BackendError> {
        self.fail()?;
        let mut values = self.values.lock().map_err(|_| BackendError::Failed)?;
        values.remove(account);
        Ok(())
    }
}

fn validate_segment(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_SEGMENT_LENGTH
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
}

/// The keychain account name for a reference: `v1:<integration>:<profile>:<field>`.
pub fn account_for(reference: &CredentialRef) -> Result<String, CredentialError> {
    if !validate_segment(&reference.integration_id)
        || !validate_segment(&reference.profile_id)
        || !validate_segment(&reference.field)
    {
        return Err(CredentialError::new(
            CredentialErrorCode::InvalidReference,
            "Credential reference is invalid",
        ));
    }
    Ok(format!(
        "v1:{}:{}:{}",
        reference.integration_id, reference.profile_id, reference.field
    ))
}

/// The credential store over a backend, with the interactive access pause: an interactive
/// operation that hits Locked / Unavailable / Failed pauses access until an explicit retry; a
/// non-interactive status or availability probe ignores the pause.
pub struct CredentialStore<B: CredentialBackend> {
    backend: B,
    denied: Option<CredentialErrorCode>,
}

impl<B: CredentialBackend> CredentialStore<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            denied: None,
        }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// `credential_access_paused`: whether interactive operations are paused.
    pub fn access_paused(&self) -> bool {
        self.denied.is_some()
    }

    /// `credential_retry_access`: clears the pause for explicit retries.
    pub fn retry_access(&mut self) {
        self.denied = None;
    }

    fn interactive<T>(
        &mut self,
        operation: impl FnOnce(&B) -> Result<T, CredentialError>,
    ) -> Result<T, CredentialError> {
        if let Some(code) = self.denied {
            return Err(CredentialError::paused(code));
        }
        let result = operation(&self.backend);
        if let Err(error) = &result
            && matches!(
                error.code,
                CredentialErrorCode::Locked
                    | CredentialErrorCode::Unavailable
                    | CredentialErrorCode::Failed
            )
        {
            self.denied = Some(error.code);
        }
        result
    }

    /// `credential_store_availability`: probes the reserved account without user interaction.
    pub fn store_availability(&self) -> Result<CredentialStoreAvailability, CredentialError> {
        match self.backend.exists(AVAILABILITY_ACCOUNT) {
            Ok(_) => Ok(CredentialStoreAvailability::Available),
            Err(BackendError::Locked) => Ok(CredentialStoreAvailability::Locked),
            Err(BackendError::Unavailable) => Ok(CredentialStoreAvailability::Unavailable),
            Err(error) => Err(error.public_error()),
        }
    }

    /// `credential_status`: configured, missing, locked or unavailable.
    pub fn status(&self, reference: &CredentialRef) -> Result<CredentialStatus, CredentialError> {
        let account = account_for(reference)?;
        match self.backend.exists(&account) {
            Ok(true) => Ok(CredentialStatus::Configured),
            Ok(false) => Ok(CredentialStatus::Missing),
            Err(BackendError::Locked) => Ok(CredentialStatus::Locked),
            Err(BackendError::Unavailable) => Ok(CredentialStatus::Unavailable),
            Err(error) => Err(error.public_error()),
        }
    }

    /// `credential_read`: an interactive read; `None` when the entry is missing.
    pub fn read(&mut self, reference: &CredentialRef) -> Result<Option<String>, CredentialError> {
        self.interactive(|backend| {
            let account = account_for(reference)?;
            backend.read(&account).map_err(BackendError::public_error)
        })
    }

    /// `credential_write`: an interactive write.
    pub fn write(&mut self, reference: &CredentialRef, value: &str) -> Result<(), CredentialError> {
        if value.is_empty() || value.len() > MAX_CREDENTIAL_LENGTH {
            return Err(CredentialError::new(
                CredentialErrorCode::InvalidValue,
                "Credential value is invalid",
            ));
        }
        self.interactive(|backend| {
            let account = account_for(reference)?;
            backend
                .write(&account, value)
                .map_err(BackendError::public_error)
        })
    }

    /// `credential_remove`: an interactive removal; removing a missing entry succeeds.
    pub fn remove(&mut self, reference: &CredentialRef) -> Result<(), CredentialError> {
        self.interactive(|backend| {
            let account = account_for(reference)?;
            backend.remove(&account).map_err(BackendError::public_error)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference() -> CredentialRef {
        CredentialRef {
            integration_id: "openai-compatible".to_owned(),
            profile_id: "default".to_owned(),
            field: "api-key".to_owned(),
        }
    }

    #[test]
    fn creates_stable_versioned_account_names() {
        assert_eq!(
            account_for(&reference()).expect("valid reference"),
            "v1:openai-compatible:default:api-key"
        );
        let id = option_env!("PAIRDRAW_DATA_ID").filter(|id| !id.is_empty());
        assert_eq!(
            CREDENTIAL_SERVICE,
            format!("{}.credentials", id.unwrap_or("engineer.badry.pairdraw"))
        );
        assert_eq!(AVAILABILITY_ACCOUNT, "v1:system:default:availability");
    }

    #[test]
    fn rejects_untrusted_account_segments() {
        let invalid = CredentialRef {
            integration_id: "../../other-app".to_owned(),
            ..reference()
        };
        assert!(account_for(&invalid).is_err());
        let too_long = CredentialRef {
            field: "a".repeat(MAX_SEGMENT_LENGTH + 1),
            ..reference()
        };
        assert!(account_for(&too_long).is_err());
        let uppercase = CredentialRef {
            profile_id: "Default".to_owned(),
            ..reference()
        };
        assert!(account_for(&uppercase).is_err());
    }

    #[test]
    fn rejects_empty_and_oversized_credential_values() {
        let mut store = CredentialStore::new(MemoryCredentialBackend::new());
        assert_eq!(
            store.write(&reference(), "").unwrap_err().code,
            CredentialErrorCode::InvalidValue
        );
        let huge = "x".repeat(MAX_CREDENTIAL_LENGTH + 1);
        assert_eq!(
            store.write(&reference(), &huge).unwrap_err().code,
            CredentialErrorCode::InvalidValue
        );
        assert!(
            store
                .write(&reference(), &"x".repeat(MAX_CREDENTIAL_LENGTH))
                .is_ok()
        );
    }

    #[test]
    fn reads_writes_and_removes_through_backend_contract() {
        let mut store = CredentialStore::new(MemoryCredentialBackend::new());
        let reference = reference();
        assert_eq!(store.read(&reference).expect("initial read"), None);
        store.write(&reference, "secret").expect("write");
        assert_eq!(
            store.read(&reference).expect("configured read"),
            Some("secret".to_owned())
        );
        assert_eq!(
            store.status(&reference).expect("status"),
            CredentialStatus::Configured
        );
        store.remove(&reference).expect("remove");
        assert_eq!(store.read(&reference).expect("removed read"), None);
        assert_eq!(
            store.status(&reference).expect("status"),
            CredentialStatus::Missing
        );
        // Removing a missing entry succeeds, as keyring's NoEntry does.
        store.remove(&reference).expect("remove missing");
    }

    #[test]
    fn denied_access_pauses_queued_operations_until_explicit_retry() {
        let mut store =
            CredentialStore::new(MemoryCredentialBackend::with_failure(BackendError::Locked));
        let reference = reference();
        let failure = store.read(&reference).unwrap_err();
        assert_eq!(failure.code, CredentialErrorCode::Locked);
        assert_eq!(failure.message, "The system credential store is locked");
        assert!(store.access_paused());
        let blocked = store.write(&reference, "secret").unwrap_err();
        assert_eq!(blocked.code, CredentialErrorCode::Locked);
        assert_eq!(
            blocked.message,
            "Credential access is paused; retry explicitly from Settings"
        );
        // A non-interactive probe ignores the pause.
        assert_eq!(store.status(&reference).unwrap(), CredentialStatus::Locked);
        assert_eq!(
            store.store_availability().unwrap(),
            CredentialStoreAvailability::Locked
        );
        store.retry_access();
        assert!(!store.access_paused());
        assert_eq!(
            store.read(&reference).unwrap_err().code,
            CredentialErrorCode::Locked
        );
    }

    #[test]
    fn an_invalid_reference_does_not_pause_access() {
        let mut store = CredentialStore::new(MemoryCredentialBackend::new());
        let bad = CredentialRef {
            integration_id: String::new(),
            ..reference()
        };
        assert_eq!(
            store.read(&bad).unwrap_err().code,
            CredentialErrorCode::InvalidReference
        );
        assert!(!store.access_paused());
    }

    #[test]
    fn availability_reports_available_unavailable_and_failed() {
        let store = CredentialStore::new(MemoryCredentialBackend::new());
        assert_eq!(
            store.store_availability().unwrap(),
            CredentialStoreAvailability::Available
        );
        let store = CredentialStore::new(MemoryCredentialBackend::with_failure(
            BackendError::Unavailable,
        ));
        assert_eq!(
            store.store_availability().unwrap(),
            CredentialStoreAvailability::Unavailable
        );
        assert_eq!(
            store.status(&reference()).unwrap(),
            CredentialStatus::Unavailable
        );
        let store =
            CredentialStore::new(MemoryCredentialBackend::with_failure(BackendError::Failed));
        assert_eq!(
            store.store_availability().unwrap_err().code,
            CredentialErrorCode::Failed
        );
        assert_eq!(
            store.status(&reference()).unwrap_err().code,
            CredentialErrorCode::Failed
        );
    }
}
