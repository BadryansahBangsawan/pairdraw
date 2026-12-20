//! Image AI credential references and operations (`src/app/editor/image-ai/credentials.ts`).

use crate::credentials::{
    CredentialBackend, CredentialError, CredentialErrorCode, CredentialRef, CredentialStatus,
    credential_ref, credential_status, resolve_credential, set_credential,
};
use crate::error::MediaError;

/// `ImageAICredentialID`: an image provider id or `remove-bg`.
fn reference_for(id: &str) -> Result<CredentialRef, CredentialError> {
    let integration_id = if id == "remove-bg" {
        "remove-bg".to_owned()
    } else {
        format!("image-ai-{id}")
    };
    credential_ref(&integration_id, "api-key", "default").map_err(|_| CredentialError {
        code: CredentialErrorCode::InvalidReference,
        message: "Credential reference is invalid".to_owned(),
    })
}

/// The reference for one image service id (`openai`, `openai-compatible`, `remove-bg`).
pub fn image_ai_credential_ref(id: &str) -> Result<CredentialRef, MediaError> {
    image_ai_credential_ref_inner(id).map_err(|_| MediaError::invalid_reference())
}

fn image_ai_credential_ref_inner(id: &str) -> Result<CredentialRef, CredentialError> {
    reference_for(id)
}

/// `IMAGE_AI_CREDENTIAL_REFS`.
pub fn image_ai_credential_refs() -> Result<[CredentialRef; 3], MediaError> {
    Ok([
        image_ai_credential_ref("openai")?,
        image_ai_credential_ref("openai-compatible")?,
        image_ai_credential_ref("remove-bg")?,
    ])
}

/// `imageAICredentialStatus`.
pub fn image_ai_credential_status(
    backend: &dyn CredentialBackend,
    id: &str,
) -> Result<CredentialStatus, CredentialError> {
    let reference = reference_for(id)?;
    credential_status(backend, &reference)
}

/// `setImageAICredential`: saves the trimmed key, or clears it when blank.
pub fn set_image_ai_credential(
    backend: &dyn CredentialBackend,
    id: &str,
    value: &str,
) -> Result<(), CredentialError> {
    let reference = reference_for(id)?;
    set_credential(backend, &reference, value)
}

/// `resolveImageAICredential`.
pub fn resolve_image_ai_credential(
    backend: &dyn CredentialBackend,
    id: &str,
) -> Result<Option<String>, CredentialError> {
    let reference = reference_for(id)?;
    resolve_credential(backend, &reference)
}
