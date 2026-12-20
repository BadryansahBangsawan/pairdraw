//! Text-to-SVG generation (`src/app/editor/image-ai/svg.ts`).

use serde_json::{Map, Value, json};

use crate::error::MediaError;
use crate::http::{HttpClient, RequestBody};
use crate::image_ai::http::{
    ImageAiFetchOptions, ImageAiRequestInit, image_ai_failure, image_ai_fetch, response_text,
};
use crate::js::{is_js_whitespace, trim_js, utf16_slice};
use crate::vectorize::providers::{
    VectorizeProviderId, extract_vectorized_svg_url, fetch_svg_from_url,
};

const SVG_GENERATION_TIMEOUT_MS: u64 = 180_000;
const MAX_SVG_BYTES: usize = 20 * 1024 * 1024;
const PROMPT_MAX_CHARS: usize = 10_000;

fn is_svg_document(text: &str) -> bool {
    let prefix = utf16_slice(text, 4096).to_lowercase();
    let mut rest = prefix.as_str();
    while let Some(index) = rest.find("<svg") {
        let after = &rest[index + 4..];
        if after
            .chars()
            .next()
            .is_some_and(|ch| is_js_whitespace(ch) || ch == '>')
        {
            return true;
        }
        rest = &rest[index + 4..];
    }
    false
}

fn svg_request(
    provider: VectorizeProviderId,
    prompt: &str,
    api_key: &str,
) -> (&'static str, Vec<(String, String)>, Value) {
    match provider {
        VectorizeProviderId::Recraft => {
            let mut body = Map::new();
            body.insert("prompt".to_owned(), json!(prompt));
            body.insert("model".to_owned(), json!("recraftv3"));
            body.insert("style".to_owned(), json!("vector_illustration"));
            body.insert("n".to_owned(), json!(1));
            (
                "https://external.api.recraft.ai/v1/images/generations",
                vec![
                    ("Authorization".to_owned(), format!("Bearer {api_key}")),
                    ("Content-Type".to_owned(), "application/json".to_owned()),
                ],
                Value::Object(body),
            )
        }
        VectorizeProviderId::Fal => {
            let mut body = Map::new();
            body.insert("prompt".to_owned(), json!(prompt));
            body.insert("style".to_owned(), json!("vector_illustration"));
            (
                "https://fal.run/fal-ai/recraft/v3/text-to-image",
                vec![
                    ("Authorization".to_owned(), format!("Key {api_key}")),
                    ("Content-Type".to_owned(), "application/json".to_owned()),
                ],
                Value::Object(body),
            )
        }
        VectorizeProviderId::Quiver => {
            let mut body = Map::new();
            body.insert("model".to_owned(), json!("arrow-2"));
            body.insert("prompt".to_owned(), json!(prompt));
            body.insert("n".to_owned(), json!(1));
            body.insert("stream".to_owned(), json!(false));
            (
                "https://api.quiver.ai/v1/svgs/generations",
                vec![
                    ("Authorization".to_owned(), format!("Bearer {api_key}")),
                    ("Content-Type".to_owned(), "application/json".to_owned()),
                ],
                Value::Object(body),
            )
        }
    }
}

fn auth_statuses(provider: VectorizeProviderId) -> &'static [f64] {
    match provider {
        VectorizeProviderId::Quiver => &[401.0],
        _ => &[401.0, 403.0],
    }
}

fn parse_quiver_svg(text: &str) -> Option<String> {
    let value: Value = serde_json::from_str(text).ok()?;
    let svg = value
        .as_object()?
        .get("data")?
        .as_array()?
        .first()?
        .as_object()?
        .get("svg")?
        .as_str()?;
    if svg.is_empty() {
        None
    } else {
        Some(svg.to_owned())
    }
}

/// Asks a vectorize service to draw `prompt` as SVG; answers with the markup.
pub fn generate_svg_with_service(
    http: &mut dyn HttpClient,
    provider: VectorizeProviderId,
    service: &str,
    prompt: &str,
    api_key: &str,
) -> Result<String, MediaError> {
    let prompt = utf16_slice(trim_js(prompt), PROMPT_MAX_CHARS);
    let (url, headers, body) = svg_request(provider, &prompt, api_key);
    let mut init = ImageAiRequestInit::new("POST").body(RequestBody::Text(body.to_string()));
    for (name, value) in headers {
        init = init.header(name, value);
    }
    let response = image_ai_fetch(
        http,
        url,
        init,
        ImageAiFetchOptions {
            max_response_bytes: MAX_SVG_BYTES,
            timeout_ms: SVG_GENERATION_TIMEOUT_MS,
            size_error: format!("{service} response is too large"),
        },
    )?;
    if !response.ok {
        return Err(image_ai_failure(
            service,
            &response,
            api_key,
            auth_statuses(provider),
        ));
    }
    let text = response_text(&response);
    let svg = match provider {
        VectorizeProviderId::Quiver => parse_quiver_svg(&text)
            .ok_or_else(|| MediaError::plain(format!("{service} returned no SVG")))?,
        _ => {
            let url = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|payload| extract_vectorized_svg_url(&payload));
            match url {
                Some(url) => fetch_svg_from_url(http, provider, &url)?,
                None => return Err(MediaError::plain(format!("{service} returned no SVG"))),
            }
        }
    };
    if !is_svg_document(&svg) {
        return Err(MediaError::plain(format!("{service} returned no SVG")));
    }
    Ok(svg)
}
