//! The image-AI bounded fetch and failure helpers from `src/app/editor/image-ai/http.ts`.

use crate::error::MediaError;
use crate::http::{HttpClient, HttpError, HttpRequest, MultipartValue, RequestBody, ResponseBody};
use crate::js::{redact_secret as redact, trim_js, utf16_slice};

pub const IMAGE_AI_TIMEOUT_MS: u64 = 180_000;
pub const NATIVE_TIMEOUT_GRACE_MS: u64 = 1000;
pub const MAX_IMAGE_AI_RESPONSE_BYTES: usize = 64 * 1024 * 1024;
pub const ERROR_DETAIL_BYTES: usize = 4096;
pub const ERROR_DETAIL_CHARS: usize = 300;
pub const DEFAULT_SIZE_ERROR: &str = "The image service answered with too much data";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageAiRequestInit {
    pub method: String,
    pub headers: Vec<(String, String)>,
    pub body: RequestBody,
}

impl ImageAiRequestInit {
    pub fn new(method: &str) -> Self {
        Self {
            method: method.to_owned(),
            headers: Vec::new(),
            body: RequestBody::None,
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageAiFetchOptions {
    pub max_response_bytes: usize,
    pub timeout_ms: u64,
    pub size_error: String,
}

impl Default for ImageAiFetchOptions {
    fn default() -> Self {
        Self {
            max_response_bytes: MAX_IMAGE_AI_RESPONSE_BYTES,
            timeout_ms: IMAGE_AI_TIMEOUT_MS,
            size_error: DEFAULT_SIZE_ERROR.to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImageAiResponse {
    pub ok: bool,
    pub status: f64,
    pub url: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

fn read_body(
    body: &mut dyn ResponseBody,
    ok: bool,
    max_response_bytes: usize,
    size_error: &str,
) -> Result<Vec<u8>, MediaError> {
    if ok {
        match body.read_bounded(max_response_bytes) {
            Ok(bytes) => Ok(bytes),
            Err(crate::http::BodyError::TooLarge) => Err(MediaError::plain(size_error)),
            Err(crate::http::BodyError::Timeout) => Err(MediaError::image_ai_timeout()),
            Err(crate::http::BodyError::Network(message)) => Err(MediaError::type_error(message)),
        }
    } else {
        match body.read_bounded(ERROR_DETAIL_BYTES) {
            Ok(bytes) => Ok(bytes),
            Err(crate::http::BodyError::TooLarge) => Ok(Vec::new()),
            Err(crate::http::BodyError::Timeout) => Err(MediaError::image_ai_timeout()),
            Err(crate::http::BodyError::Network(_)) => Ok(Vec::new()),
        }
    }
}

/// `imageAIFetch`: sends a request under one deadline, setting `credentials: omit` and
/// `redirect: error`, and reads a success in full or the start of a failure body.
pub fn image_ai_fetch(
    http: &mut dyn HttpClient,
    input: &str,
    init: ImageAiRequestInit,
    options: ImageAiFetchOptions,
) -> Result<ImageAiResponse, MediaError> {
    let request = HttpRequest {
        method: init.method,
        url: input.to_owned(),
        headers: init.headers,
        body: init.body,
        credentials_omit: true,
        redirect_error: true,
        timeout_ms: options.timeout_ms,
        success_max_bytes: options.max_response_bytes,
        error_max_bytes: ERROR_DETAIL_BYTES,
    };
    let mut response = match http.fetch(&request) {
        Ok(response) => response,
        Err(HttpError::Timeout) => return Err(MediaError::image_ai_timeout()),
        Err(HttpError::Network(message) | HttpError::TypeError(message)) => {
            return Err(MediaError::type_error(message));
        }
        Err(HttpError::RangeError(message)) => return Err(MediaError::new("RangeError", message)),
    };
    let status = f64::from(response.status);
    let ok = (200..300).contains(&response.status);
    let bytes = read_body(
        response.body.as_mut(),
        ok,
        options.max_response_bytes,
        &options.size_error,
    )?;
    let content_type = response
        .header("content-type")
        .unwrap_or_default()
        .to_owned();
    Ok(ImageAiResponse {
        ok,
        status,
        url: response.url,
        content_type,
        bytes,
    })
}

pub fn response_text(response: &ImageAiResponse) -> String {
    crate::js::decode_utf8_text(&response.bytes)
}

pub fn redact_secret(text: &str, secret: &str) -> String {
    redact(text, secret)
}

/// `imageAIFailure`: a refused key without quoting the service, or the start of its message with
/// the key masked and cut to 300 UTF-16 units.
pub fn image_ai_failure(
    service: &str,
    response: &ImageAiResponse,
    secret: &str,
    auth_statuses: &[f64],
) -> MediaError {
    if auth_statuses.contains(&response.status) {
        return MediaError::image_ai_auth(service);
    }
    let detail = utf16_slice(
        trim_js(&redact_secret(&response_text(response), secret)),
        ERROR_DETAIL_CHARS,
    );
    MediaError::image_ai_request(service, response.status, &detail)
}

fn starts_with(bytes: &[u8], signature: &[u8], offset: usize) -> bool {
    signature
        .iter()
        .enumerate()
        .all(|(index, byte)| bytes.get(offset + index) == Some(byte))
}

/// Whether `bytes` are a PNG, JPEG or WebP image.
pub fn is_raster_image(bytes: &[u8]) -> bool {
    const PNG: [u8; 4] = [0x89, 0x50, 0x4e, 0x47];
    const JPEG: [u8; 3] = [0xff, 0xd8, 0xff];
    const RIFF: [u8; 4] = [0x52, 0x49, 0x46, 0x46];
    const WEBP: [u8; 4] = [0x57, 0x45, 0x42, 0x50];
    starts_with(bytes, &PNG, 0)
        || starts_with(bytes, &JPEG, 0)
        || (starts_with(bytes, &RIFF, 0) && starts_with(bytes, &WEBP, 8))
}

/// A PNG upload part as `pngBlob` produces it (`image.png`, `image/png`).
pub fn png_file(bytes: &[u8]) -> MultipartValue {
    MultipartValue::File {
        filename: "image.png".to_owned(),
        content_type: "image/png".to_owned(),
        bytes: bytes.to_vec(),
    }
}
