//! Request orchestration (`src/app/editor/image-ai/request.ts`): selects the service, resolves
//! credentials and preferences, prepares images, runs `onRequest` at the right moment, and maps
//! results to [`ImageAiOutcome`].

use url::Url;

use crate::credentials::CredentialBackend;
use crate::error::MediaError;
use crate::http::HttpClient;
use crate::image_ai::credentials::resolve_image_ai_credential;
use crate::image_ai::openai::{
    REMOVE_BACKGROUND_PROMPT, edit_image, generate_image, replace_background_prompt,
};
use crate::image_ai::preferences::{ImageAiPreferences, resolved_image_ai_model};
use crate::image_ai::prepare::{ImagePrepareEngine, prepare_image_for_service};
use crate::image_ai::remove_bg::{REMOVE_BG_NAME, remove_background_with_remove_bg};
use crate::image_ai::svg::generate_svg_with_service;
use crate::image_ai::types::{
    ImageAIConnection, ImageAIProviderDefinition, ImageEditRequest, ImageGenerationRequest,
    OPENAI_BASE_URL, image_ai_provider_definition,
};
use crate::vectorize::credentials::resolve_vectorize_credential;
use crate::vectorize::preferences::VectorizePreferences;

/// What asking a service gave: its result, or what is missing before it can be asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageAiOutcome<T> {
    Ok { value: T, service: String },
    MissingKey { service: String },
    MissingBaseUrl { service: String },
}

impl<T> ImageAiOutcome<T> {
    pub fn service(&self) -> &str {
        match self {
            Self::Ok { service, .. }
            | Self::MissingKey { service }
            | Self::MissingBaseUrl { service } => service,
        }
    }
}

struct SelectedImageService {
    definition: ImageAIProviderDefinition,
    name: String,
    base_url: String,
}

fn selected_image_service(preferences: &ImageAiPreferences) -> SelectedImageService {
    let definition = image_ai_provider_definition(preferences.provider_id());
    if definition.id == "openai" {
        return SelectedImageService {
            definition,
            name: definition.name.to_owned(),
            base_url: OPENAI_BASE_URL.to_owned(),
        };
    }
    let base_url = preferences.base_url().to_owned();
    let name = server_name(&base_url, definition.name);
    SelectedImageService {
        definition,
        name,
        base_url,
    }
}

/// A server's host name, or `fallback` for a missing or malformed address.
pub fn server_name(base_url: &str, fallback: &str) -> String {
    Url::parse(base_url)
        .ok()
        .and_then(|url| {
            url.host_str()
                .filter(|host| !host.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| fallback.to_owned())
}

enum ConnectionResolution {
    Ok(ImageAIConnection),
    MissingBaseUrl { service: String },
    MissingKey { service: String },
}

fn resolve_image_ai_connection(
    preferences: &ImageAiPreferences,
    backend: &dyn CredentialBackend,
) -> ConnectionResolution {
    let selected = selected_image_service(preferences);
    if selected.base_url.is_empty() {
        return ConnectionResolution::MissingBaseUrl {
            service: selected.name,
        };
    }
    let api_key = resolve_image_ai_credential(backend, selected.definition.id)
        .ok()
        .flatten()
        .filter(|key| !key.is_empty());
    let Some(api_key) = api_key else {
        return ConnectionResolution::MissingKey {
            service: selected.name,
        };
    };
    ConnectionResolution::Ok(ImageAIConnection {
        provider: selected.definition,
        provider_name: selected.name,
        base_url: selected.base_url,
        model: resolved_image_ai_model(preferences.model()),
        api_key,
    })
}

fn connection_or_outcome<T>(
    resolution: ConnectionResolution,
) -> Result<ImageAIConnection, ImageAiOutcome<T>> {
    match resolution {
        ConnectionResolution::Ok(connection) => Ok(connection),
        ConnectionResolution::MissingBaseUrl { service } => {
            Err(ImageAiOutcome::MissingBaseUrl { service })
        }
        ConnectionResolution::MissingKey { service } => Err(ImageAiOutcome::MissingKey { service }),
    }
}

/// The name of the image service chosen in Settings, for messages before it is asked.
pub fn image_service_name(preferences: &ImageAiPreferences) -> String {
    selected_image_service(preferences).name
}

/// The name of the service that removes backgrounds, for messages before it is asked.
pub fn background_service_name(preferences: &ImageAiPreferences) -> String {
    if preferences.background_service_id() == "remove-bg" {
        REMOVE_BG_NAME.to_owned()
    } else {
        image_service_name(preferences)
    }
}

/// The name of the service that draws SVG: the vectorize service chosen in Settings.
pub fn svg_service_name(preferences: &VectorizePreferences) -> &'static str {
    preferences.provider_id().definition().name
}

fn prepare_png(engine: &mut dyn ImagePrepareEngine, bytes: &[u8]) -> Result<Vec<u8>, MediaError> {
    prepare_image_for_service(engine, bytes)
        .map(|prepared| prepared.png)
        .ok_or_else(|| MediaError::plain("This image could not be prepared for the image service"))
}

/// Generates one image; `on_request` runs once the service is set up, as the request starts.
pub fn request_image_generation(
    http: &mut dyn HttpClient,
    preferences: &ImageAiPreferences,
    backend: &dyn CredentialBackend,
    request: &ImageGenerationRequest,
    on_request: &mut dyn FnMut(),
) -> Result<ImageAiOutcome<Vec<u8>>, MediaError> {
    let connection = match connection_or_outcome(resolve_image_ai_connection(preferences, backend))
    {
        Ok(connection) => connection,
        Err(outcome) => return Ok(outcome),
    };
    on_request();
    let value = generate_image(http, &connection, request)?;
    Ok(ImageAiOutcome::Ok {
        value,
        service: connection.provider_name,
    })
}

/// Cuts an image's subject out onto transparency with the background service in Settings.
pub fn request_background_removal(
    http: &mut dyn HttpClient,
    preferences: &ImageAiPreferences,
    backend: &dyn CredentialBackend,
    engine: &mut dyn ImagePrepareEngine,
    bytes: &[u8],
    on_request: &mut dyn FnMut(),
) -> Result<ImageAiOutcome<Vec<u8>>, MediaError> {
    if preferences.background_service_id() == "remove-bg" {
        let api_key = resolve_image_ai_credential(backend, "remove-bg")
            .ok()
            .flatten()
            .filter(|key| !key.is_empty());
        let Some(api_key) = api_key else {
            return Ok(ImageAiOutcome::MissingKey {
                service: REMOVE_BG_NAME.to_owned(),
            });
        };
        let png = prepare_png(engine, bytes)?;
        on_request();
        let value = remove_background_with_remove_bg(http, &png, &api_key)?;
        return Ok(ImageAiOutcome::Ok {
            value,
            service: REMOVE_BG_NAME.to_owned(),
        });
    }
    request_image_edit(
        http,
        preferences,
        backend,
        engine,
        bytes,
        REMOVE_BACKGROUND_PROMPT,
        true,
        on_request,
    )
}

/// Keeps an image's subject and paints the background `description` asks for.
pub fn request_background_replacement(
    http: &mut dyn HttpClient,
    preferences: &ImageAiPreferences,
    backend: &dyn CredentialBackend,
    engine: &mut dyn ImagePrepareEngine,
    bytes: &[u8],
    description: &str,
    on_request: &mut dyn FnMut(),
) -> Result<ImageAiOutcome<Vec<u8>>, MediaError> {
    let prompt = replace_background_prompt(description);
    request_image_edit(
        http,
        preferences,
        backend,
        engine,
        bytes,
        &prompt,
        false,
        on_request,
    )
}

#[allow(clippy::too_many_arguments)]
fn request_image_edit(
    http: &mut dyn HttpClient,
    preferences: &ImageAiPreferences,
    backend: &dyn CredentialBackend,
    engine: &mut dyn ImagePrepareEngine,
    bytes: &[u8],
    prompt: &str,
    transparent: bool,
    on_request: &mut dyn FnMut(),
) -> Result<ImageAiOutcome<Vec<u8>>, MediaError> {
    let connection = match connection_or_outcome(resolve_image_ai_connection(preferences, backend))
    {
        Ok(connection) => connection,
        Err(outcome) => return Ok(outcome),
    };
    let image = prepare_png(engine, bytes)?;
    on_request();
    let request = ImageEditRequest {
        image,
        prompt: prompt.to_owned(),
        transparent,
    };
    let value = edit_image(http, &connection, &request)?;
    Ok(ImageAiOutcome::Ok {
        value,
        service: connection.provider_name,
    })
}

/// Draws `prompt` as SVG markup with the vectorize service and key set up in Settings.
pub fn request_svg_generation(
    http: &mut dyn HttpClient,
    preferences: &VectorizePreferences,
    backend: &dyn CredentialBackend,
    prompt: &str,
    on_request: &mut dyn FnMut(),
) -> Result<ImageAiOutcome<String>, MediaError> {
    let provider = preferences.provider_id();
    let definition = provider.definition();
    let api_key = resolve_vectorize_credential(backend, provider)
        .ok()
        .flatten()
        .filter(|key| !key.is_empty());
    let Some(api_key) = api_key else {
        return Ok(ImageAiOutcome::MissingKey {
            service: definition.name.to_owned(),
        });
    };
    on_request();
    let value = generate_svg_with_service(http, provider, definition.name, prompt, &api_key)?;
    Ok(ImageAiOutcome::Ok {
        value,
        service: definition.name.to_owned(),
    })
}
