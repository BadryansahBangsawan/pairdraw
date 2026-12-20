//! Provider definitions, `vectorizeFetch`, request builders, response mapping, SVG URL extraction
//! and validation (`src/app/editor/vectorize/providers.ts` and `types.ts`).

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};
use url::Url;

use crate::error::MediaError;
use crate::http::{
    HttpClient, HttpError, HttpRequest, MultipartPart, MultipartValue, RequestBody, ResponseBody,
};
use crate::js::{base64_encode, json_parse_error_marked, trim_js, utf16_slice};

pub const REQUEST_TIMEOUT_MS: u64 = 30_000;
pub const QUIVER_TIMEOUT_MS: u64 = 180_000;
pub const NATIVE_TIMEOUT_GRACE_MS: u64 = 1000;
pub const MAX_SVG_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_API_RESPONSE_BYTES: usize = 1024 * 1024;
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
const ERROR_DETAIL_BYTES: usize = 4096;
const ERROR_DETAIL_CHARS: usize = 500;

pub const VECTORIZE_PROVIDER_IDS: [&str; 3] = ["recraft", "fal", "quiver"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorizeProviderId {
    Recraft,
    Fal,
    Quiver,
}

impl VectorizeProviderId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recraft => "recraft",
            Self::Fal => "fal",
            Self::Quiver => "quiver",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "recraft" => Some(Self::Recraft),
            "fal" => Some(Self::Fal),
            "quiver" => Some(Self::Quiver),
            _ => None,
        }
    }

    pub fn definition(self) -> VectorizeProviderDefinition {
        match self {
            Self::Recraft => RECRAFT_DEFINITION,
            Self::Fal => FAL_DEFINITION,
            Self::Quiver => QUIVER_DEFINITION,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VectorizeProviderDefinition {
    pub id: VectorizeProviderId,
    pub name: &'static str,
    pub key_url: &'static str,
    pub key_placeholder: &'static str,
}

pub const RECRAFT_DEFINITION: VectorizeProviderDefinition = VectorizeProviderDefinition {
    id: VectorizeProviderId::Recraft,
    name: "Recraft",
    key_url: "https://www.recraft.ai/profile/api",
    key_placeholder: "Recraft API key",
};

pub const FAL_DEFINITION: VectorizeProviderDefinition = VectorizeProviderDefinition {
    id: VectorizeProviderId::Fal,
    name: "fal.ai",
    key_url: "https://fal.ai/dashboard/keys",
    key_placeholder: "fal API key",
};

pub const QUIVER_DEFINITION: VectorizeProviderDefinition = VectorizeProviderDefinition {
    id: VectorizeProviderId::Quiver,
    name: "QuiverAI",
    key_url: "https://platform.quiver.ai/api-keys",
    key_placeholder: "QuiverAI API key",
};

pub const VECTORIZE_PROVIDER_DEFINITIONS: [VectorizeProviderDefinition; 3] =
    [RECRAFT_DEFINITION, FAL_DEFINITION, QUIVER_DEFINITION];

/// `getVectorizeProvider(providerID)` by its string id.
pub fn get_vectorize_provider(provider_id: &str) -> Option<VectorizeProviderDefinition> {
    VectorizeProviderId::parse(provider_id).map(VectorizeProviderId::definition)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorizeRequestInit {
    pub method: String,
    pub headers: Vec<(String, String)>,
    pub body: RequestBody,
    pub credentials_omit: bool,
    pub redirect_error: bool,
}

impl VectorizeRequestInit {
    pub fn new(method: &str) -> Self {
        Self {
            method: method.to_owned(),
            headers: Vec::new(),
            body: RequestBody::None,
            credentials_omit: false,
            redirect_error: false,
        }
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn body(mut self, body: RequestBody) -> Self {
        self.body = body;
        self
    }

    pub fn browser_flags(mut self) -> Self {
        self.credentials_omit = true;
        self.redirect_error = true;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorizeFetchOptions {
    pub max_response_bytes: usize,
    pub timeout_ms: u64,
    pub size_error: String,
}

impl Default for VectorizeFetchOptions {
    fn default() -> Self {
        Self {
            max_response_bytes: MAX_API_RESPONSE_BYTES,
            timeout_ms: REQUEST_TIMEOUT_MS,
            size_error: "Vectorization response is too large".to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorizeResponse {
    pub ok: bool,
    pub status: u16,
    pub url: String,
    pub text: String,
}

fn read_body(
    body: &mut dyn ResponseBody,
    ok: bool,
    max_response_bytes: usize,
    size_error: &str,
) -> Result<String, MediaError> {
    if ok {
        match body.read_bounded(max_response_bytes) {
            Ok(bytes) => Ok(crate::js::decode_utf8_text(&bytes)),
            Err(crate::http::BodyError::TooLarge) => Err(MediaError::plain(size_error)),
            Err(crate::http::BodyError::Timeout) => Err(MediaError::vectorize_timeout()),
            Err(crate::http::BodyError::Network(message)) => Err(MediaError::type_error(message)),
        }
    } else {
        match body.read_bounded(ERROR_DETAIL_BYTES) {
            Ok(bytes) => {
                let text = crate::js::decode_utf8_text(&bytes);
                Ok(utf16_slice(trim_js(&text), ERROR_DETAIL_CHARS))
            }
            Err(crate::http::BodyError::Timeout) => Err(MediaError::vectorize_timeout()),
            Err(crate::http::BodyError::TooLarge) | Err(crate::http::BodyError::Network(_)) => {
                Ok(String::new())
            }
        }
    }
}

/// `vectorizeFetch`: sends a request under one deadline and reads a success in full or the start of
/// a failure body (trimmed, at most 500 UTF-16 units).
pub fn vectorize_fetch(
    http: &mut dyn HttpClient,
    input: &str,
    init: VectorizeRequestInit,
    options: VectorizeFetchOptions,
) -> Result<VectorizeResponse, MediaError> {
    let request = HttpRequest {
        method: init.method,
        url: input.to_owned(),
        headers: init.headers,
        body: init.body,
        credentials_omit: init.credentials_omit,
        redirect_error: init.redirect_error,
        timeout_ms: options.timeout_ms,
        success_max_bytes: options.max_response_bytes,
        error_max_bytes: ERROR_DETAIL_BYTES,
    };
    let mut response = match http.fetch(&request) {
        Ok(response) => response,
        Err(HttpError::Timeout) => return Err(MediaError::vectorize_timeout()),
        Err(HttpError::Network(message) | HttpError::TypeError(message)) => {
            return Err(MediaError::type_error(message));
        }
        Err(HttpError::RangeError(message)) => return Err(MediaError::new("RangeError", message)),
    };
    let status = response.status;
    let ok = (200..300).contains(&status);
    let text = read_body(
        response.body.as_mut(),
        ok,
        options.max_response_bytes,
        &options.size_error,
    )?;
    Ok(VectorizeResponse {
        ok,
        status,
        url: response.url,
        text,
    })
}

fn provider_failure(name: &str, response: &VectorizeResponse) -> MediaError {
    if response.text.is_empty() {
        MediaError::plain(format!("{name} vectorization failed ({})", response.status))
    } else {
        MediaError::plain(format!(
            "{name} vectorization failed ({}): {}",
            response.status, response.text
        ))
    }
}

fn read_url_field(value: Option<&Value>) -> Option<String> {
    let object = value?.as_object()?;
    let url = object.get("url")?.as_str()?;
    if url.is_empty() {
        None
    } else {
        Some(url.to_owned())
    }
}

/// `extractVectorizedSVGURL`: finds the first non-empty `url` in `image`, `data[0]`, nested
/// `data`/`images`, or the root object.
pub fn extract_vectorized_svg_url(payload: &Value) -> Option<String> {
    let record = payload.as_object()?;
    if let Some(image) = record.get("image")
        && let Some(url) = read_url_field(Some(image))
    {
        return Some(url);
    }
    for field in ["data", "images"] {
        let Some(value) = record.get(field) else {
            continue;
        };
        if let Some(array) = value.as_array()
            && let Some(first) = array.first()
            && let Some(url) = read_url_field(Some(first))
        {
            return Some(url);
        }
        if let Some(url) = extract_vectorized_svg_url(value) {
            return Some(url);
        }
    }
    read_url_field(Some(payload))
}

const RECRAFT_HOSTS: [&str; 1] = ["recraft.ai"];
const FAL_HOSTS: [&str; 3] = ["fal.media", "fal.run", "fal.ai"];
const QUIVER_HOSTS: [&str; 0] = [];

fn allowed_asset_hosts(provider: VectorizeProviderId) -> &'static [&'static str] {
    match provider {
        VectorizeProviderId::Recraft => &RECRAFT_HOSTS,
        VectorizeProviderId::Fal => &FAL_HOSTS,
        VectorizeProviderId::Quiver => &QUIVER_HOSTS,
    }
}

/// `validateVectorizedAssetURL`: HTTPS and a host the provider serves SVGs from.
pub fn validate_vectorized_asset_url(
    provider: VectorizeProviderId,
    raw_url: &str,
) -> Result<Url, MediaError> {
    let url = Url::parse(raw_url).map_err(|_| MediaError::type_error("Invalid URL"))?;
    let hostname = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let allowed = allowed_asset_hosts(provider)
        .iter()
        .any(|suffix| hostname == *suffix || hostname.ends_with(&format!(".{suffix}")));
    if url.scheme() != "https" || !allowed {
        return Err(MediaError::plain(
            "Vectorization provider returned an untrusted download URL",
        ));
    }
    Ok(url)
}

/// Downloads the SVG a provider linked to, validating the URL before and after the request.
pub fn fetch_svg_from_url(
    http: &mut dyn HttpClient,
    provider: VectorizeProviderId,
    raw_url: &str,
) -> Result<String, MediaError> {
    let url = validate_vectorized_asset_url(provider, raw_url)?;
    let result = vectorize_fetch(
        http,
        url.as_str(),
        VectorizeRequestInit::new("GET").browser_flags(),
        VectorizeFetchOptions {
            max_response_bytes: MAX_SVG_BYTES,
            size_error: "Vectorized SVG is too large".to_owned(),
            ..VectorizeFetchOptions::default()
        },
    );
    let response = match result {
        Ok(response) => response,
        Err(error) if error.is_timeout() || error.message() == "Vectorized SVG is too large" => {
            return Err(error);
        }
        Err(_) => {
            return Err(MediaError::plain(
                "Vectorized SVG could not be downloaded. Try again or use the desktop app.",
            ));
        }
    };
    if !response.ok {
        return Err(MediaError::plain(format!(
            "Failed to download vectorized SVG ({})",
            response.status
        )));
    }
    if !response.url.is_empty() {
        validate_vectorized_asset_url(provider, &response.url)?;
    }
    Ok(response.text)
}

fn json_body(entries: &[(&str, Value)]) -> RequestBody {
    let mut object = Map::new();
    for (key, value) in entries {
        object.insert((*key).to_owned(), value.clone());
    }
    RequestBody::Text(Value::Object(object).to_string())
}

/// `JSON.parse(response.text)` with V8's `SyntaxError` message, as Node throws it.
fn parse_vectorize_json(text: &str) -> Result<Value, MediaError> {
    serde_json::from_str(text).map_err(|_| {
        MediaError::syntax_error(
            json_parse_error_marked(text).unwrap_or_else(|| "Unexpected token in JSON".to_owned()),
        )
    })
}

fn ensure_image_size(png_bytes: &[u8]) -> Result<(), MediaError> {
    if png_bytes.len() > MAX_IMAGE_BYTES {
        Err(MediaError::plain("Image is too large to vectorize"))
    } else {
        Ok(())
    }
}

/// `provider.vectorize(pngBytes, apiKey)`: sends the image to the provider's vectorize endpoint
/// and returns the SVG markup (Quiver inline; Recraft/fal fetched from the returned URL).
pub fn vectorize(
    http: &mut dyn HttpClient,
    provider: VectorizeProviderId,
    png_bytes: &[u8],
    api_key: &str,
) -> Result<String, MediaError> {
    ensure_image_size(png_bytes)?;
    match provider {
        VectorizeProviderId::Recraft => {
            let parts = vec![MultipartPart {
                name: "file".to_owned(),
                value: MultipartValue::File {
                    filename: "image.png".to_owned(),
                    content_type: "image/png".to_owned(),
                    bytes: png_bytes.to_vec(),
                },
            }];
            let response = vectorize_fetch(
                http,
                "https://external.api.recraft.ai/v1/images/vectorize",
                VectorizeRequestInit::new("POST")
                    .header("Authorization", format!("Bearer {api_key}"))
                    .body(RequestBody::Multipart(parts))
                    .browser_flags(),
                VectorizeFetchOptions {
                    size_error: "Recraft response is too large".to_owned(),
                    ..VectorizeFetchOptions::default()
                },
            )?;
            if !response.ok {
                if response.status == 401 || response.status == 403 {
                    return Err(MediaError::vectorize_auth("Recraft"));
                }
                return Err(provider_failure("Recraft", &response));
            }
            let payload = parse_vectorize_json(&response.text)?;
            let Some(url) = extract_vectorized_svg_url(&payload) else {
                return Err(MediaError::plain("Recraft returned no SVG URL"));
            };
            fetch_svg_from_url(http, VectorizeProviderId::Recraft, &url)
        }
        VectorizeProviderId::Fal => {
            let encoded = STANDARD.encode(png_bytes);
            let body = json_body(&[(
                "image_url",
                json!(format!("data:image/png;base64,{encoded}")),
            )]);
            let response = vectorize_fetch(
                http,
                "https://fal.run/fal-ai/recraft/vectorize",
                VectorizeRequestInit::new("POST")
                    .header("Authorization", format!("Key {api_key}"))
                    .header("Content-Type", "application/json")
                    .body(body)
                    .browser_flags(),
                VectorizeFetchOptions {
                    size_error: "fal.ai response is too large".to_owned(),
                    ..VectorizeFetchOptions::default()
                },
            )?;
            if !response.ok {
                if response.status == 401 || response.status == 403 {
                    return Err(MediaError::vectorize_auth("fal.ai"));
                }
                return Err(provider_failure("fal.ai", &response));
            }
            let payload = parse_vectorize_json(&response.text)?;
            let Some(url) = extract_vectorized_svg_url(&payload) else {
                return Err(MediaError::plain("fal.ai returned no SVG URL"));
            };
            fetch_svg_from_url(http, VectorizeProviderId::Fal, &url)
        }
        VectorizeProviderId::Quiver => {
            let encoded = base64_encode(png_bytes);
            let mut image = Map::new();
            image.insert("base64".to_owned(), json!(encoded));
            let body = json_body(&[
                ("model", json!("arrow-2")),
                ("image", Value::Object(image)),
                ("stream", json!(false)),
            ]);
            let response = vectorize_fetch(
                http,
                "https://api.quiver.ai/v1/svgs/vectorizations",
                VectorizeRequestInit::new("POST")
                    .header("Authorization", format!("Bearer {api_key}"))
                    .header("Content-Type", "application/json")
                    .body(body)
                    .browser_flags(),
                VectorizeFetchOptions {
                    max_response_bytes: MAX_SVG_BYTES,
                    timeout_ms: QUIVER_TIMEOUT_MS,
                    size_error: "QuiverAI response is too large".to_owned(),
                },
            )?;
            if !response.ok {
                if response.status == 401 {
                    return Err(MediaError::vectorize_auth("QuiverAI"));
                }
                return Err(provider_failure("QuiverAI", &response));
            }
            let payload: Value = serde_json::from_str(&response.text)
                .ok()
                .ok_or_else(|| MediaError::plain("QuiverAI returned no SVG"))?;
            let svg = payload
                .as_object()
                .and_then(|root| root.get("data"))
                .and_then(Value::as_array)
                .and_then(|data| data.first())
                .and_then(Value::as_object)
                .and_then(|first| first.get("svg"))
                .and_then(Value::as_str)
                .filter(|svg| !svg.is_empty())
                .ok_or_else(|| MediaError::plain("QuiverAI returned no SVG"))?;
            Ok(svg.to_owned())
        }
    }
}
