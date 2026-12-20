//! Vectorize credentials (`src/app/editor/vectorize/credentials.ts`).

use crate::credentials::{
    CredentialBackend, CredentialError, CredentialRef, CredentialStatus, credential_ref,
    credential_status, resolve_credential, set_credential,
};
use crate::error::MediaError;
use crate::vectorize::providers::VectorizeProviderId;

/// `vectorizeCredentialRef(providerID)`.
pub fn vectorize_credential_ref(
    provider_id: VectorizeProviderId,
) -> Result<CredentialRef, MediaError> {
    credential_ref(
        &format!("vectorize-{}", provider_id.as_str()),
        "api-key",
        "default",
    )
}

/// `vectorizeCredentialStatus`.
pub fn vectorize_credential_status(
    backend: &dyn CredentialBackend,
    provider_id: VectorizeProviderId,
) -> Result<CredentialStatus, CredentialError> {
    let reference = vectorize_credential_ref(provider_id).map_err(|_| CredentialError {
        code: crate::credentials::CredentialErrorCode::InvalidReference,
        message: "Credential reference is invalid".to_owned(),
    })?;
    credential_status(backend, &reference)
}

/// `setVectorizeCredential`: trims, and clears the saved key when blank.
pub fn set_vectorize_credential(
    backend: &dyn CredentialBackend,
    provider_id: VectorizeProviderId,
    value: &str,
) -> Result<(), CredentialError> {
    let reference = vectorize_credential_ref(provider_id).map_err(|_| CredentialError {
        code: crate::credentials::CredentialErrorCode::InvalidReference,
        message: "Credential reference is invalid".to_owned(),
    })?;
    set_credential(backend, &reference, value)
}

/// `resolveVectorizeCredential`.
pub fn resolve_vectorize_credential(
    backend: &dyn CredentialBackend,
    provider_id: VectorizeProviderId,
) -> Result<Option<String>, CredentialError> {
    let reference = vectorize_credential_ref(provider_id).map_err(|_| CredentialError {
        code: crate::credentials::CredentialErrorCode::InvalidReference,
        message: "Credential reference is invalid".to_owned(),
    })?;
    resolve_credential(backend, &reference)
}
