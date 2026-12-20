//! Agent-facing results and messages (`src/app/editor/image-ai/agent.ts`,
//! `src/app/editor/vectorize/agent.ts`): relay setup instructions, never the key.

use crate::error::MediaError;
use crate::image_ai::request::ImageAiOutcome;
use crate::vectorize::request::VectorSvgResult;

pub fn agent_auth_message(service: &str) -> String {
    format!(
        "{service} rejected the saved API key. Ask the user to update it in Settings → Image services."
    )
}

pub fn agent_missing_key_message(service: &str) -> String {
    format!(
        "No {service} API key is saved. Ask the user to add one in Settings → Image services, then try again."
    )
}

pub fn agent_missing_base_url_message(service: &str) -> String {
    format!(
        "The {service} image service has no address. Ask the user to add it in Settings → Image services, then try again."
    )
}

pub fn vectorize_agent_auth_message(provider_name: &str) -> String {
    format!(
        "{provider_name} rejected the saved API key. Ask the user to update it in Settings → Image services."
    )
}

pub fn vectorize_agent_missing_key_message(provider_name: &str) -> String {
    format!(
        "No {provider_name} API key is saved. Ask the user to add one in Settings → Image services, then try again."
    )
}

fn service_from_auth_error(error: &MediaError) -> &str {
    error
        .message()
        .strip_suffix(" rejected the API key")
        .unwrap_or(error.message())
}

/// `agentResult`: the value, or the setup instruction for missing key/base URL, or the auth
/// replacement message. Other errors pass through.
pub fn agent_result<T>(result: Result<ImageAiOutcome<T>, MediaError>) -> Result<T, MediaError> {
    match result {
        Ok(ImageAiOutcome::Ok { value, .. }) => Ok(value),
        Ok(ImageAiOutcome::MissingKey { service }) => {
            Err(MediaError::plain(agent_missing_key_message(&service)))
        }
        Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
            Err(MediaError::plain(agent_missing_base_url_message(&service)))
        }
        Err(error) if error.name() == "ImageAIAuthError" => Err(MediaError::plain(
            agent_auth_message(service_from_auth_error(&error)),
        )),
        Err(error) => Err(error),
    }
}

/// The vectorize agent result (`createAgentImageVectorizer`): auth errors become the update
/// instruction, a missing key names the provider, other errors pass through.
pub fn vectorize_agent_result(
    provider_name: &str,
    result: Result<VectorSvgResult, MediaError>,
) -> Result<String, MediaError> {
    match result {
        Ok(VectorSvgResult::Svg { svg }) => Ok(svg),
        Ok(VectorSvgResult::MissingKey) => Err(MediaError::plain(
            vectorize_agent_missing_key_message(provider_name),
        )),
        Err(error) if error.name() == "VectorizeAuthError" => Err(MediaError::plain(
            vectorize_agent_auth_message(provider_name),
        )),
        Err(error) => Err(error),
    }
}
