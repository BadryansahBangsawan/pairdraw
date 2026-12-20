//! Stock photo providers (`packages/core/src/tools/stock-photo/providers.ts`): Pexels and
//! Unsplash search/browse, result mapping, Unsplash use reporting and key checks. The module-level
//! provider registry/key state becomes [`StockPhotoClient`].

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::error::MediaError;
use crate::http::{HttpClient, HttpError, HttpRequest};

const PEXELS_BASE: &str = "https://api.pexels.com/v1";
const UNSPLASH_BASE: &str = "https://api.unsplash.com";
const REPORT_USE_TIMEOUT_MS: u64 = 10_000;
const STOCK_REQUEST_TIMEOUT_MS: u64 = 300_000;
const MAX_STOCK_RESPONSE_BYTES: usize = 64 * 1024 * 1024;
const UNSPLASH_REFERRAL: &str = "utm_source=pairdraw&utm_medium=referral";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockPhotoService {
    Pexels,
    Unsplash,
}

impl StockPhotoService {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pexels => "pexels",
            Self::Unsplash => "unsplash",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pexels" => Some(Self::Pexels),
            "unsplash" => Some(Self::Unsplash),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockPhotoOrientation {
    Landscape,
    Portrait,
    Square,
}

impl StockPhotoOrientation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Landscape => "landscape",
            Self::Portrait => "portrait",
            Self::Square => "square",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StockPhotoSearchOptions {
    pub per_page: f64,
    pub page: Option<f64>,
    pub orientation: Option<StockPhotoOrientation>,
    pub target_dim: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StockPhotoResult {
    pub url: String,
    pub thumbnail_url: String,
    pub width: f64,
    pub height: f64,
    pub photographer: String,
    pub photographer_url: String,
    pub page_url: String,
    pub source_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockPhotoKeyCheck {
    Ok,
    Rejected,
    RateLimited,
    Network,
    Failed,
}

impl StockPhotoKeyCheck {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Rejected => "rejected",
            Self::RateLimited => "rate-limited",
            Self::Network => "network",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct StockPhotoClient {
    pexels_api_key: Option<String>,
    unsplash_access_key: Option<String>,
    active_provider: Option<String>,
    providers: Vec<String>,
    unsplash_downloads: HashMap<String, String>,
}

impl StockPhotoClient {
    pub fn new() -> Self {
        Self::default()
    }

    fn register(&mut self, name: &str) {
        if !self.providers.iter().any(|provider| provider == name) {
            self.providers.push(name.to_owned());
        }
        if self.active_provider.is_none() {
            self.active_provider = Some(name.to_owned());
        }
    }

    /// `setPexelsAPIKey`: a truthy key registers Pexels and makes it active; null removes it.
    pub fn set_pexels_api_key(&mut self, key: Option<&str>) {
        let key = key.filter(|value| !value.is_empty());
        self.pexels_api_key = key.map(str::to_owned);
        if key.is_some() {
            self.register("pexels");
            self.active_provider = Some("pexels".to_owned());
        } else {
            self.providers.retain(|provider| provider != "pexels");
        }
    }

    /// `setUnsplashAccessKey`: a truthy key registers Unsplash without changing the active one.
    pub fn set_unsplash_access_key(&mut self, key: Option<&str>) {
        let key = key.filter(|value| !value.is_empty());
        self.unsplash_access_key = key.map(str::to_owned);
        if key.is_some() {
            self.register("unsplash");
        } else {
            self.providers.retain(|provider| provider != "unsplash");
        }
    }

    pub fn providers(&self) -> &[String] {
        &self.providers
    }

    /// `getActiveProvider`: the chosen service if still registered, else the first registered.
    pub fn active_provider(&self) -> Option<&str> {
        self.active_provider
            .as_deref()
            .filter(|name| self.providers.iter().any(|provider| provider == name))
            .or_else(|| self.providers.first().map(String::as_str))
    }

    /// `getStockPhotoProvider(name) !== null`: whether the service has a key registered.
    pub fn has_provider(&self, service: StockPhotoService) -> bool {
        self.providers.iter().any(|name| name == service.as_str())
    }

    fn pexels_key(&self) -> Result<&str, MediaError> {
        self.pexels_api_key
            .as_deref()
            .ok_or_else(|| MediaError::plain("Pexels API key not configured"))
    }

    fn unsplash_key(&self) -> Result<&str, MediaError> {
        self.unsplash_access_key
            .as_deref()
            .ok_or_else(|| MediaError::plain("Unsplash access key not configured"))
    }

    /// `provider.search(query, options)`.
    pub fn search(
        &mut self,
        http: &mut dyn HttpClient,
        service: StockPhotoService,
        query: &str,
        options: &StockPhotoSearchOptions,
    ) -> Result<Vec<StockPhotoResult>, MediaError> {
        match service {
            StockPhotoService::Pexels => {
                let key = self.pexels_key()?.to_owned();
                let page = options.page.unwrap_or(1.0);
                let orientation = options.orientation.map(|value| value.as_str().to_owned());
                let url = with_query(
                    &format!("{PEXELS_BASE}/search"),
                    &[
                        ("query", Some(query.to_owned())),
                        (
                            "per_page",
                            Some(crate::js::number_to_string(options.per_page)),
                        ),
                        ("page", Some(crate::js::number_to_string(page))),
                        ("orientation", orientation),
                    ],
                );
                let headers = vec![("Authorization".to_owned(), key)];
                let data =
                    stock_get_json(http, &url, &headers, STOCK_REQUEST_TIMEOUT_MS, "Pexels")?;
                parse_pexels_results(&data, options.target_dim)
            }
            StockPhotoService::Unsplash => {
                let key = self.unsplash_key()?.to_owned();
                let page = options.page.unwrap_or(1.0);
                let orientation = options.orientation.map(|value| match value {
                    StockPhotoOrientation::Square => "squarish".to_owned(),
                    other => other.as_str().to_owned(),
                });
                let url = with_query(
                    &format!("{UNSPLASH_BASE}/search/photos"),
                    &[
                        ("query", Some(query.to_owned())),
                        (
                            "per_page",
                            Some(crate::js::number_to_string(options.per_page)),
                        ),
                        ("page", Some(crate::js::number_to_string(page))),
                        ("orientation", orientation),
                    ],
                );
                let headers = unsplash_headers(&key);
                let data =
                    stock_get_json(http, &url, &headers, STOCK_REQUEST_TIMEOUT_MS, "Unsplash")?;
                let results = parse_unsplash_list(&data, "results", options.target_dim)?;
                for (source_id, location) in results.1 {
                    self.unsplash_downloads.insert(source_id, location);
                }
                Ok(results.0)
            }
        }
    }

    /// `provider.browse(options)`: the service's editorial picks.
    pub fn browse(
        &mut self,
        http: &mut dyn HttpClient,
        service: StockPhotoService,
        options: &StockPhotoSearchOptions,
    ) -> Result<Vec<StockPhotoResult>, MediaError> {
        let page = options.page.unwrap_or(1.0);
        match service {
            StockPhotoService::Pexels => {
                let key = self.pexels_key()?.to_owned();
                let url = with_query(
                    &format!("{PEXELS_BASE}/curated"),
                    &[
                        (
                            "per_page",
                            Some(crate::js::number_to_string(options.per_page)),
                        ),
                        ("page", Some(crate::js::number_to_string(page))),
                    ],
                );
                let headers = vec![("Authorization".to_owned(), key)];
                let data =
                    stock_get_json(http, &url, &headers, STOCK_REQUEST_TIMEOUT_MS, "Pexels")?;
                parse_pexels_results(&data, options.target_dim)
            }
            StockPhotoService::Unsplash => {
                let key = self.unsplash_key()?.to_owned();
                let url = with_query(
                    &format!("{UNSPLASH_BASE}/photos"),
                    &[
                        (
                            "per_page",
                            Some(crate::js::number_to_string(options.per_page)),
                        ),
                        ("page", Some(crate::js::number_to_string(page))),
                    ],
                );
                let headers = unsplash_headers(&key);
                let data =
                    stock_get_json(http, &url, &headers, STOCK_REQUEST_TIMEOUT_MS, "Unsplash")?;
                let results = parse_unsplash_list(&data, "$root", options.target_dim)?;
                for (source_id, location) in results.1 {
                    self.unsplash_downloads.insert(source_id, location);
                }
                Ok(results.0)
            }
        }
    }

    /// `provider.reportUse(photo)`: tells Unsplash a photo was used (Pexels has no such call).
    pub fn report_use(
        &self,
        http: &mut dyn HttpClient,
        service: StockPhotoService,
        photo: &StockPhotoResult,
    ) -> Result<(), MediaError> {
        if service != StockPhotoService::Unsplash {
            return Ok(());
        }
        let Some(location) = self.unsplash_downloads.get(&photo.source_id) else {
            return Ok(());
        };
        let key = self.unsplash_key()?.to_owned();
        let headers = unsplash_headers(&key);
        let text = stock_get_text(http, location, &headers, REPORT_USE_TIMEOUT_MS, "Unsplash")?;
        if !(200..300).contains(&text.status) {
            return Err(MediaError::new(
                "FetchError",
                format!("[GET] \"{location}\": {} {}", text.status, text.status_text),
            )
            .with_status(text.status));
        }
        Ok(())
    }

    /// `downloadPhoto(service, photo)` (`src/app/editor/photos/download.ts`): downloads the photo
    /// at its placed size, checks its media type, then reports use (a failed report does not stop
    /// the photo).
    pub fn download_photo(
        &self,
        http: &mut dyn HttpClient,
        service: StockPhotoService,
        photo: &StockPhotoResult,
    ) -> Result<(Vec<u8>, String), MediaError> {
        let request = HttpRequest::new("GET", photo.url.clone()).limits(
            STOCK_REQUEST_TIMEOUT_MS,
            MAX_STOCK_RESPONSE_BYTES,
            4096,
        );
        let mut response = match http.fetch(&request) {
            Ok(response) => response,
            Err(HttpError::Timeout) => {
                return Err(MediaError::new("AbortError", "The operation was aborted."));
            }
            Err(HttpError::Network(message) | HttpError::TypeError(message)) => {
                return Err(MediaError::type_error(message));
            }
            Err(HttpError::RangeError(message)) => {
                return Err(MediaError::new("RangeError", message));
            }
        };
        let status = response.status;
        if !(200..300).contains(&status) {
            return Err(MediaError::plain(format!("Download {status}")));
        }
        let raw_type = response
            .header("content-type")
            .unwrap_or("image/jpeg")
            .to_owned();
        let media_type = raw_type
            .split(';')
            .next()
            .unwrap_or("image/jpeg")
            .trim()
            .to_lowercase();
        if !IMPORTABLE_RASTER_TYPES.contains(&media_type.as_str()) {
            return Err(MediaError::plain(format!(
                "Unsupported photo type {media_type}"
            )));
        }
        let bytes = match response.body.read_bounded(MAX_STOCK_RESPONSE_BYTES) {
            Ok(bytes) => bytes,
            Err(crate::http::BodyError::Timeout) => {
                return Err(MediaError::type_error("fetch failed"));
            }
            Err(crate::http::BodyError::Network(message)) => {
                return Err(MediaError::type_error(message));
            }
            Err(crate::http::BodyError::TooLarge) => {
                return Err(MediaError::plain("Photo is too large"));
            }
        };
        // Fire-and-forget in TS: a failed report never stops the photo.
        let _ = self.report_use(http, service, photo);
        Ok((bytes, media_type))
    }
}

const IMPORTABLE_RASTER_TYPES: [&str; 5] = [
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/gif",
    "image/avif",
];

/// `checkStockPhotoKey(service, key)`: ok / rejected / rate-limited / network / failed.
pub fn check_stock_photo_key(
    http: &mut dyn HttpClient,
    service: StockPhotoService,
    key: &str,
) -> StockPhotoKeyCheck {
    let (url, headers) = match service {
        StockPhotoService::Pexels => (
            "https://api.pexels.com/v1/curated?per_page=1".to_owned(),
            vec![("Authorization".to_owned(), key.to_owned())],
        ),
        StockPhotoService::Unsplash => (
            "https://api.unsplash.com/photos?per_page=1".to_owned(),
            unsplash_headers(key),
        ),
    };
    let request = HttpRequest::new("GET", url).limits(
        STOCK_REQUEST_TIMEOUT_MS,
        MAX_STOCK_RESPONSE_BYTES,
        4096,
    );
    let mut request = request;
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let Ok(mut response) = http.fetch(&request) else {
        return StockPhotoKeyCheck::Network;
    };
    let status = response.status;
    let remaining = response.header("x-ratelimit-remaining").map(str::to_owned);
    if response
        .body
        .read_bounded(MAX_STOCK_RESPONSE_BYTES)
        .is_err()
    {
        return StockPhotoKeyCheck::Network;
    }
    if (200..300).contains(&status) {
        return StockPhotoKeyCheck::Ok;
    }
    if status == 429 || remaining.as_deref() == Some("0") {
        return StockPhotoKeyCheck::RateLimited;
    }
    if status == 401 || status == 403 {
        return StockPhotoKeyCheck::Rejected;
    }
    StockPhotoKeyCheck::Failed
}

fn unsplash_headers(key: &str) -> Vec<(String, String)> {
    vec![
        ("Authorization".to_owned(), format!("Client-ID {key}")),
        ("Accept-Version".to_owned(), "v1".to_owned()),
    ]
}

/// `encodeURI(value)` plus ufo's query value replacements (`+`→`%2B`, space→`+`, `#`→`%23`,
/// `&`→`%26`, `/`→`%2F`, and `|`, `` ` ``, `^` left as they are).
fn encode_query_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        let keep = character.is_ascii_alphanumeric()
            || matches!(
                character,
                '-' | '_'
                    | '.'
                    | '!'
                    | '~'
                    | '*'
                    | '\''
                    | '('
                    | ')'
                    | ';'
                    | ','
                    | '?'
                    | ':'
                    | '@'
                    | '='
                    | '$'
                    | '|'
                    | '`'
                    | '^'
            );
        if keep {
            out.push(character);
            continue;
        }
        // Characters whose encodeURI form ufo rewrites: handled byte by byte below.
        if character == ' ' {
            out.push('+');
            continue;
        }
        if character == '&' {
            out.push_str("%26");
            continue;
        }
        if character == '#' {
            out.push_str("%23");
            continue;
        }
        if character == '+' {
            out.push_str("%2B");
            continue;
        }
        if character == '/' {
            out.push_str("%2F");
            continue;
        }
        let mut buffer = [0u8; 4];
        for byte in character.encode_utf8(&mut buffer).as_bytes() {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `encodeQueryKey`: the value encoding with `=` escaped.
fn encode_query_key(key: &str) -> String {
    encode_query_value(key).replace('=', "%3D")
}

/// `stringifyQuery`: an empty value is a bare key; others are `key=value`.
fn with_query(base: &str, pairs: &[(&str, Option<String>)]) -> String {
    let mut items: Vec<String> = Vec::new();
    for (key, value) in pairs {
        let Some(value) = value else {
            continue;
        };
        if value.is_empty() {
            items.push(encode_query_key(key));
        } else {
            items.push(format!(
                "{}={}",
                encode_query_key(key),
                encode_query_value(value)
            ));
        }
    }
    if items.is_empty() {
        base.to_owned()
    } else {
        format!("{base}?{}", items.join("&"))
    }
}

struct StockText {
    status: u16,
    status_text: String,
    content_type: String,
    text: String,
}

/// `detectResponseType`: an absent or empty content type is JSON; `application/json` and
/// `application/*+json` are JSON; everything else is text or a blob, which the schemas refuse.
fn is_json_content_type(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    let part = value.split(';').next().unwrap_or("");
    let lower = part.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("application/") else {
        return false;
    };
    if rest == "json" {
        return true;
    }
    let Some(stem) = rest.strip_suffix("+json") else {
        return false;
    };
    stem.bytes().all(|byte| {
        byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'_' | b'!' | b'#' | b'$' | b'%' | b'&' | b'*' | b'.' | b'^' | b'`' | b'~' | b'-'
            )
    })
}

fn fetch_error(url: &str, message: &str) -> MediaError {
    MediaError::new(
        "FetchError",
        format!("[GET] \"{url}\": <no response> {message}"),
    )
}

fn stock_get_text(
    http: &mut dyn HttpClient,
    url: &str,
    headers: &[(String, String)],
    timeout_ms: u64,
    _service: &str,
) -> Result<StockText, MediaError> {
    // ofetch builds `new Headers(headers)` before its fetch call: a bad header rejects the call
    // itself, not as a `FetchError`.
    let headers = crate::http::normalize_headers(headers).map_err(MediaError::type_error)?;
    let mut request =
        HttpRequest::new("GET", url.to_owned()).limits(timeout_ms, MAX_STOCK_RESPONSE_BYTES, 4096);
    for (name, value) in headers {
        request = request.header(name, value);
    }
    match http.fetch(&request) {
        Ok(mut response) => {
            let status = response.status;
            let status_text = response.status_text.clone();
            let content_type = response.header("content-type").unwrap_or("").to_owned();
            let bytes = match response.body.read_bounded(MAX_STOCK_RESPONSE_BYTES) {
                Ok(bytes) => bytes,
                Err(crate::http::BodyError::Timeout) => {
                    return Err(fetch_error(url, "The operation was aborted."));
                }
                Err(crate::http::BodyError::Network(message)) => {
                    return Err(fetch_error(url, &message));
                }
                Err(crate::http::BodyError::TooLarge) => {
                    return Err(MediaError::plain("Response is too large"));
                }
            };
            Ok(StockText {
                status,
                status_text,
                content_type,
                text: crate::js::decode_utf8_text(&bytes),
            })
        }
        Err(HttpError::Timeout) => Err(fetch_error(url, "The operation was aborted.")),
        Err(
            HttpError::Network(message)
            | HttpError::TypeError(message)
            | HttpError::RangeError(message),
        ) => Err(fetch_error(url, &message)),
    }
}

fn stock_get_json(
    http: &mut dyn HttpClient,
    url: &str,
    headers: &[(String, String)],
    timeout_ms: u64,
    service_name: &str,
) -> Result<Value, MediaError> {
    let response = stock_get_text(http, url, headers, timeout_ms, service_name)?;
    if !(200..300).contains(&response.status) {
        return Err(MediaError::plain(format!(
            "{service_name} {}",
            response.status
        )));
    }
    if !is_json_content_type(&response.content_type) {
        return Err(schema_error());
    }
    serde_json::from_str::<Value>(&response.text).map_err(|_| schema_error())
}

fn schema_error() -> MediaError {
    MediaError::new("ValiError", "Invalid response shape")
}

fn required_str<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    object.get(key)?.as_str()
}

fn required_number(object: &Map<String, Value>, key: &str) -> Option<f64> {
    object.get(key)?.as_f64()
}

/// JS `String(number)` for Pexels ids.
fn js_number_string(value: f64) -> String {
    crate::js::number_to_string(value)
}

fn pick_pexels_size(src: &Map<String, Value>, target_dim: f64) -> Option<String> {
    let key = if target_dim <= 200.0 {
        "small"
    } else if target_dim <= 400.0 {
        "medium"
    } else if target_dim <= 800.0 {
        "large"
    } else if target_dim <= 1600.0 {
        "large2x"
    } else {
        "original"
    };
    required_str(src, key).map(str::to_owned)
}

fn parse_pexels_results(
    data: &Value,
    target_dim: f64,
) -> Result<Vec<StockPhotoResult>, MediaError> {
    let root = data.as_object().ok_or_else(schema_error)?;
    let photos = root
        .get("photos")
        .and_then(Value::as_array)
        .ok_or_else(schema_error)?;
    let mut results = Vec::with_capacity(photos.len());
    for photo in photos {
        let object = photo.as_object().ok_or_else(schema_error)?;
        let id = required_number(object, "id").ok_or_else(schema_error)?;
        let width = required_number(object, "width").ok_or_else(schema_error)?;
        let height = required_number(object, "height").ok_or_else(schema_error)?;
        let url = required_str(object, "url")
            .ok_or_else(schema_error)?
            .to_owned();
        let photographer = required_str(object, "photographer")
            .ok_or_else(schema_error)?
            .to_owned();
        let photographer_url = required_str(object, "photographer_url")
            .ok_or_else(schema_error)?
            .to_owned();
        let src = object
            .get("src")
            .and_then(Value::as_object)
            .ok_or_else(schema_error)?;
        for key in ["original", "large2x", "large", "medium", "small"] {
            required_str(src, key).ok_or_else(schema_error)?;
        }
        let medium = required_str(src, "medium")
            .ok_or_else(schema_error)?
            .to_owned();
        results.push(StockPhotoResult {
            url: pick_pexels_size(src, target_dim).ok_or_else(schema_error)?,
            thumbnail_url: medium,
            width,
            height,
            photographer,
            photographer_url,
            page_url: url,
            source_id: js_number_string(id),
        });
    }
    Ok(results)
}

fn unsplash_link(url: &str) -> String {
    let separator = if url.contains('?') { '&' } else { '?' };
    format!("{url}{separator}{UNSPLASH_REFERRAL}")
}

fn pick_unsplash_size(urls: &Map<String, Value>, target_dim: f64) -> Option<String> {
    let key = if target_dim <= 200.0 {
        "thumb"
    } else if target_dim <= 400.0 {
        "small"
    } else if target_dim <= 1080.0 {
        "regular"
    } else {
        "full"
    };
    required_str(urls, key).map(str::to_owned)
}

type UnsplashResults = (Vec<StockPhotoResult>, Vec<(String, String)>);

fn parse_unsplash_list(
    data: &Value,
    field: &str,
    target_dim: f64,
) -> Result<UnsplashResults, MediaError> {
    let list = if field == "$root" {
        data.as_array().ok_or_else(schema_error)?
    } else {
        data.as_object()
            .and_then(|root| root.get(field))
            .and_then(Value::as_array)
            .ok_or_else(schema_error)?
    };
    let mut results = Vec::with_capacity(list.len());
    let mut downloads = Vec::with_capacity(list.len());
    for photo in list {
        let object = photo.as_object().ok_or_else(schema_error)?;
        let id = required_str(object, "id")
            .ok_or_else(schema_error)?
            .to_owned();
        let width = required_number(object, "width").ok_or_else(schema_error)?;
        let height = required_number(object, "height").ok_or_else(schema_error)?;
        let urls = object
            .get("urls")
            .and_then(Value::as_object)
            .ok_or_else(schema_error)?;
        for key in ["raw", "full", "regular", "small", "thumb"] {
            required_str(urls, key).ok_or_else(schema_error)?;
        }
        let small = required_str(urls, "small")
            .ok_or_else(schema_error)?
            .to_owned();
        let user = object
            .get("user")
            .and_then(Value::as_object)
            .ok_or_else(schema_error)?;
        let photographer = required_str(user, "name")
            .ok_or_else(schema_error)?
            .to_owned();
        let user_links = user
            .get("links")
            .and_then(Value::as_object)
            .ok_or_else(schema_error)?;
        let user_html = required_str(user_links, "html")
            .ok_or_else(schema_error)?
            .to_owned();
        let links = object
            .get("links")
            .and_then(Value::as_object)
            .ok_or_else(schema_error)?;
        let html = required_str(links, "html")
            .ok_or_else(schema_error)?
            .to_owned();
        let download_location = required_str(links, "download_location")
            .ok_or_else(schema_error)?
            .to_owned();
        results.push(StockPhotoResult {
            url: pick_unsplash_size(urls, target_dim).ok_or_else(schema_error)?,
            thumbnail_url: small,
            width,
            height,
            photographer,
            photographer_url: unsplash_link(&user_html),
            page_url: unsplash_link(&html),
            source_id: id.clone(),
        });
        downloads.push((id, download_location));
    }
    Ok((results, downloads))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{RecordedHttp, ScriptedOutcome, ScriptedResponse};
    use crate::js::{trim_js, utf16_slice};

    #[test]
    fn pexels_search_builds_request_and_maps_sizes() {
        let body = r#"{"photos":[{"id":7,"width":100,"height":200,"url":"https://pexels.com/photo/7","photographer":"Bob","photographer_url":"https://pexels.com/bob","src":{"original":"o","large2x":"l2","large":"l","medium":"m","small":"s"}}]}"#;
        let mut http = RecordedHttp::new([ScriptedOutcome::Response(ScriptedResponse::new(
            200,
            vec![("content-type".to_owned(), "application/json".to_owned())],
            body.as_bytes().to_vec(),
        ))]);
        let mut client = StockPhotoClient::new();
        client.set_pexels_api_key(Some("pk"));
        let results = client
            .search(
                &mut http,
                StockPhotoService::Pexels,
                "cat dog",
                &StockPhotoSearchOptions {
                    per_page: 24.0,
                    page: None,
                    orientation: None,
                    target_dim: 1080.0,
                },
            )
            .expect("search");
        assert_eq!(
            http.requests()[0].url,
            "https://api.pexels.com/v1/search?query=cat+dog&per_page=24&page=1"
        );
        assert_eq!(results[0].url, "l2");
        assert_eq!(results[0].thumbnail_url, "m");
        assert_eq!(results[0].source_id, "7");
    }

    #[test]
    fn unsplash_referral_and_report_use() {
        let search = r#"{"results":[{"id":"u1","width":10,"height":20,"urls":{"raw":"r","full":"f","regular":"g","small":"s","thumb":"t"},"user":{"name":"Ann","links":{"html":"https://unsplash.com/@ann?x=1"}},"links":{"html":"https://unsplash.com/photos/u1","download_location":"https://api.unsplash.com/photos/u1/download?ixid=1"}}]}"#;
        let mut http = RecordedHttp::new([
            ScriptedOutcome::Response(ScriptedResponse::new(
                200,
                vec![],
                search.as_bytes().to_vec(),
            )),
            ScriptedOutcome::Response(ScriptedResponse::new(200, vec![], Vec::new())),
        ]);
        let mut client = StockPhotoClient::new();
        client.set_unsplash_access_key(Some("uk"));
        let results = client
            .search(
                &mut http,
                StockPhotoService::Unsplash,
                "q",
                &StockPhotoSearchOptions {
                    per_page: 24.0,
                    page: Some(2.0),
                    orientation: Some(StockPhotoOrientation::Square),
                    target_dim: 200.0,
                },
            )
            .expect("search");
        assert_eq!(
            http.requests()[0].url,
            "https://api.unsplash.com/search/photos?query=q&per_page=24&page=2&orientation=squarish"
        );
        assert_eq!(
            results[0].photographer_url,
            "https://unsplash.com/@ann?x=1&utm_source=pairdraw&utm_medium=referral"
        );
        assert_eq!(results[0].url, "t");
        client
            .report_use(&mut http, StockPhotoService::Unsplash, &results[0])
            .expect("report");
        assert_eq!(
            http.requests()[1].url,
            "https://api.unsplash.com/photos/u1/download?ixid=1"
        );
    }

    #[test]
    fn check_key_reads_statuses() {
        let mut http = RecordedHttp::new([
            ScriptedOutcome::Response(ScriptedResponse::new(200, vec![], Vec::new())),
            ScriptedOutcome::Response(ScriptedResponse::new(401, vec![], Vec::new())),
            ScriptedOutcome::Response(ScriptedResponse::new(429, vec![], Vec::new())),
            ScriptedOutcome::Network("fetch failed".to_owned()),
        ]);
        assert_eq!(
            check_stock_photo_key(&mut http, StockPhotoService::Unsplash, "k"),
            StockPhotoKeyCheck::Ok
        );
        assert_eq!(
            check_stock_photo_key(&mut http, StockPhotoService::Pexels, "k"),
            StockPhotoKeyCheck::Rejected
        );
        assert_eq!(
            check_stock_photo_key(&mut http, StockPhotoService::Pexels, "k"),
            StockPhotoKeyCheck::RateLimited
        );
        assert_eq!(
            check_stock_photo_key(&mut http, StockPhotoService::Unsplash, "k"),
            StockPhotoKeyCheck::Network
        );
    }

    #[test]
    fn trim_and_utf16_helpers_are_used() {
        assert_eq!(trim_js(" x "), "x");
        assert_eq!(utf16_slice("abc", 2), "ab");
    }
}
