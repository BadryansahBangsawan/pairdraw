//! Credential references and operations for the media clients, on the keychain trait shape lane
//! U5C owns (`rust/shared/desktop-services/src/credentials.rs`). The app's keychain backend
//! implements [`CredentialBackend`] once and the media clients use it directly; the keychain
//! account format and reference validation match `src/app/settings/credentials/reference.ts`.

use crate::error::MediaError;
use crate::js::trim_js;

pub use desktop_services::credentials::{
    BackendError, CREDENTIAL_SERVICE, CredentialBackend, CredentialError, CredentialErrorCode,
    CredentialRef, CredentialStatus, MAX_CREDENTIAL_LENGTH, MAX_SEGMENT_LENGTH,
    MemoryCredentialBackend,
};

/// `credentialKey`: validates the three segments and returns `v1:<integration>:<profile>:<field>`.
pub fn credential_key(reference: &CredentialRef) -> Result<String, MediaError> {
    desktop_services::credentials::account_for(reference)
        .map_err(|_| MediaError::invalid_reference())
}

/// `credentialRefFromKey`: parses a `v1:` account key, or `None` for another format.
pub fn credential_ref_from_key(key: &str) -> Option<CredentialRef> {
    let mut parts = key.split(':');
    if parts.next()? != "v1" {
        return None;
    }
    let integration_id = parts.next()?;
    let profile_id = parts.next()?;
    let field = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let reference = CredentialRef {
        integration_id: integration_id.to_owned(),
        profile_id: profile_id.to_owned(),
        field: field.to_owned(),
    };
    desktop_services::credentials::account_for(&reference).ok()?;
    Some(reference)
}

/// `validateCredentialValue`: non-empty and at most 16 KiB of UTF-8 bytes.
pub fn validate_credential_value(value: &str) -> Result<(), MediaError> {
    if value.is_empty() || value.len() > MAX_CREDENTIAL_LENGTH {
        return Err(MediaError::invalid_value());
    }
    Ok(())
}

/// `credentialRef(integrationId, field, profileId = 'default')`, validating segments.
pub fn credential_ref(
    integration_id: &str,
    field: &str,
    profile_id: &str,
) -> Result<CredentialRef, MediaError> {
    let reference = CredentialRef {
        integration_id: integration_id.to_owned(),
        profile_id: profile_id.to_owned(),
        field: field.to_owned(),
    };
    credential_key(&reference)?;
    Ok(reference)
}

fn map_backend_error(error: BackendError) -> CredentialError {
    match error {
        BackendError::Locked => CredentialError {
            code: CredentialErrorCode::Locked,
            message: "The system credential store is locked".to_owned(),
        },
        BackendError::Unavailable => CredentialError {
            code: CredentialErrorCode::Unavailable,
            message: "The system credential store is unavailable".to_owned(),
        },
        BackendError::Failed => CredentialError {
            code: CredentialErrorCode::Failed,
            message: "The credential operation failed".to_owned(),
        },
    }
}

fn account_for(reference: &CredentialRef) -> Result<String, CredentialError> {
    desktop_services::credentials::account_for(reference)
}

/// Reads a credential, matching the app's resolver (`store.read`).
pub fn resolve_credential(
    backend: &dyn CredentialBackend,
    reference: &CredentialRef,
) -> Result<Option<String>, CredentialError> {
    let account = account_for(reference)?;
    backend.read(&account).map_err(map_backend_error)
}

/// Status of a credential, matching `store.status`.
pub fn credential_status(
    backend: &dyn CredentialBackend,
    reference: &CredentialRef,
) -> Result<CredentialStatus, CredentialError> {
    let account = account_for(reference)?;
    match backend.read(&account) {
        Ok(Some(value)) if !value.is_empty() => Ok(CredentialStatus::Configured),
        Ok(_) => Ok(CredentialStatus::Missing),
        Err(BackendError::Locked) => Ok(CredentialStatus::Locked),
        Err(BackendError::Unavailable) => Ok(CredentialStatus::Unavailable),
        Err(BackendError::Failed) => Err(map_backend_error(BackendError::Failed)),
    }
}

/// Writes a credential, trimming first; a blank value removes it (app semantics).
pub fn set_credential(
    backend: &dyn CredentialBackend,
    reference: &CredentialRef,
    value: &str,
) -> Result<(), CredentialError> {
    let account = account_for(reference)?;
    let trimmed = trim_js(value);
    if trimmed.is_empty() {
        backend.remove(&account).map_err(map_backend_error)
    } else {
        validate_credential_value(trimmed).map_err(|_| CredentialError {
            code: CredentialErrorCode::InvalidValue,
            message: "Credential value is invalid".to_owned(),
        })?;
        backend.write(&account, trimmed).map_err(map_backend_error)
    }
}

/// Removes a credential (`store.remove`).
pub fn clear_credential(
    backend: &dyn CredentialBackend,
    reference: &CredentialRef,
) -> Result<(), CredentialError> {
    let account = account_for(reference)?;
    backend.remove(&account).map_err(map_backend_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_format_and_validation() {
        let reference = credential_ref("image-ai-openai", "api-key", "default");
        let reference = reference.unwrap_or_else(|_| CredentialRef {
            integration_id: String::new(),
            profile_id: String::new(),
            field: String::new(),
        });
        assert_eq!(
            credential_key(&reference).ok().as_deref(),
            Some("v1:image-ai-openai:default:api-key")
        );
        assert!(credential_ref("Bad", "api-key", "default").is_err());
        assert!(credential_ref_from_key("v1:pexels:default:api-key").is_some());
        assert!(credential_ref_from_key("v2:pexels:default:api-key").is_none());
    }

    #[test]
    fn set_trims_and_blank_clears() {
        let backend = MemoryCredentialBackend::new();
        let reference = credential_ref("pexels", "api-key", "default").expect("valid ref");
        set_credential(&backend, &reference, "  key  ").expect("write");
        assert_eq!(
            resolve_credential(&backend, &reference)
                .ok()
                .flatten()
                .as_deref(),
            Some("key")
        );
        set_credential(&backend, &reference, "   ").expect("clear");
        assert_eq!(
            resolve_credential(&backend, &reference).ok().flatten(),
            None
        );
    }

    #[test]
    fn backend_failures_report_status_and_errors() {
        let backend = MemoryCredentialBackend::with_failure(BackendError::Locked);
        let reference = credential_ref("openai", "api-key", "default").expect("valid ref");
        assert_eq!(
            credential_status(&backend, &reference).ok(),
            Some(CredentialStatus::Locked)
        );
        assert_eq!(
            resolve_credential(&backend, &reference)
                .err()
                .map(|error| error.code),
            Some(CredentialErrorCode::Locked)
        );
    }
}
