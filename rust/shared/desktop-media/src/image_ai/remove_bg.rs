//! remove.bg client (`src/app/editor/image-ai/remove-bg.ts`).

use serde_json::Value;

use crate::error::MediaError;
use crate::http::{HttpClient, MultipartPart, MultipartValue, RequestBody};
use crate::image_ai::http::{
    ImageAiFetchOptions, ImageAiRequestInit, image_ai_fetch, is_raster_image, png_file,
    redact_secret, response_text,
};

pub const REMOVE_BG_NAME: &str = "remove.bg";
pub const REMOVE_BG_KEY_URL: &str = "https://www.remove.bg/dashboard#api-key";
const REMOVE_BG_ENDPOINT: &str = "https://api.remove.bg/v1.0/removebg";
const REMOVE_BG_TIMEOUT_MS: u64 = 60_000;

fn parse_error_title(text: &str) -> Option<String> {
    let value: Value = serde_json::from_str(text).ok()?;
    let errors = value.as_object()?.get("errors")?.as_array()?;
    let first = errors.first()?.as_object()?;
    Some(first.get("title")?.as_str()?.to_owned())
}

/// Cuts the subject of a PNG out onto transparency with remove.bg.
pub fn remove_background_with_remove_bg(
    http: &mut dyn HttpClient,
    image: &[u8],
    api_key: &str,
) -> Result<Vec<u8>, MediaError> {
    let parts = vec![
        MultipartPart {
            name: "image_file".to_owned(),
            value: png_file(image),
        },
        MultipartPart {
            name: "size".to_owned(),
            value: MultipartValue::Text("auto".to_owned()),
        },
        MultipartPart {
            name: "format".to_owned(),
            value: MultipartValue::Text("png".to_owned()),
        },
    ];
    let response = image_ai_fetch(
        http,
        REMOVE_BG_ENDPOINT,
        ImageAiRequestInit::new("POST")
            .header("X-Api-Key", api_key)
            .header("Accept", "image/png")
            .body(RequestBody::Multipart(parts)),
        ImageAiFetchOptions {
            timeout_ms: REMOVE_BG_TIMEOUT_MS,
            ..ImageAiFetchOptions::default()
        },
    )?;
    if !response.ok {
        if response.status == 401.0 || response.status == 403.0 {
            return Err(MediaError::image_ai_auth(REMOVE_BG_NAME));
        }
        let detail = parse_error_title(&response_text(&response))
            .map(|title| redact_secret(&title, api_key))
            .unwrap_or_default();
        return Err(MediaError::image_ai_request(
            REMOVE_BG_NAME,
            response.status,
            &detail,
        ));
    }
    if !is_raster_image(&response.bytes) {
        return Err(MediaError::plain(format!(
            "{REMOVE_BG_NAME} returned no image"
        )));
    }
    Ok(response.bytes)
}
