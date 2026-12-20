//! One HTTP seam for every media client, with a live ureq transport and a scripted fake.
//!
//! The seam mirrors `fetch` closely enough that the bounded body rules (`readBoundedBody`) stay in
//! the clients: a response carries its body unread as [`ResponseBody`], and the client asks for it
//! under the cap it allows. [`HttpRequest`] carries both caps so implementations (`UreqHttp`) can
//! stop reading early without buffering an oversized body.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A request that a media client builds and a transport sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: RequestBody,
    pub credentials_omit: bool,
    pub redirect_error: bool,
    pub timeout_ms: u64,
    pub success_max_bytes: usize,
    pub error_max_bytes: usize,
}

impl HttpRequest {
    pub fn new(method: &str, url: impl Into<String>) -> Self {
        Self {
            method: method.to_owned(),
            url: url.into(),
            headers: Vec::new(),
            body: RequestBody::None,
            credentials_omit: false,
            redirect_error: false,
            timeout_ms: 0,
            success_max_bytes: usize::MAX,
            error_max_bytes: usize::MAX,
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

    pub fn limits(
        mut self,
        timeout_ms: u64,
        success_max_bytes: usize,
        error_max_bytes: usize,
    ) -> Self {
        self.timeout_ms = timeout_ms;
        self.success_max_bytes = success_max_bytes;
        self.error_max_bytes = error_max_bytes;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultipartPart {
    pub name: String,
    pub value: MultipartValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MultipartValue {
    Text(String),
    File {
        filename: String,
        content_type: String,
        bytes: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestBody {
    None,
    Text(String),
    Multipart(Vec<MultipartPart>),
}

impl RequestBody {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }
}

/// Why a body read failed after the response head arrived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BodyError {
    TooLarge,
    Timeout,
    Network(String),
}

/// A response body, read under the cap the client permits.
pub trait ResponseBody {
    fn read_bounded(&mut self, max_bytes: usize) -> Result<Vec<u8>, BodyError>;
}

/// A response head plus its unread body.
pub struct RawResponse {
    pub status: u16,
    pub status_text: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Box<dyn ResponseBody>,
}

impl RawResponse {
    /// Case-insensitive header lookup; the first value wins.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HttpError {
    Timeout,
    Network(String),
    /// A JS `TypeError` raised while normalising request or response headers or a status text.
    TypeError(String),
    /// A JS `RangeError` raised for a response status outside 200 to 599.
    RangeError(String),
}

fn bytestring_error(value: &str) -> Option<String> {
    for (index, unit) in value.encode_utf16().enumerate() {
        if unit > 0xFF {
            return Some(format!(
                "Cannot convert argument to a ByteString because the character at index {index} has a value of {unit} which is greater than 255."
            ));
        }
    }
    None
}

fn is_http_whitespace(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\r' | ' ')
}

fn is_token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

fn validate_header_name(name: &str) -> Result<(), String> {
    if name.is_empty() || !name.bytes().all(is_token_byte) {
        return Err(format!(
            "Headers.append: \"{name}\" is an invalid header name."
        ));
    }
    Ok(())
}

fn validate_header_value(value: &str) -> Result<(), String> {
    if value
        .chars()
        .any(|character| matches!(character, '\0' | '\r' | '\n'))
    {
        return Err(format!(
            "Headers.append: \"{value}\" is an invalid header value."
        ));
    }
    Ok(())
}

/// `new Headers()` plus `append` for every pair, as the fetch call and the scripted fake do:
/// ByteString conversion, token names, trimmed values, duplicates joined with `", "`, sorted by
/// name. Every error is the `TypeError` undici throws.
pub(crate) fn normalize_headers(
    headers: &[(String, String)],
) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (name, value) in headers {
        if let Some(message) = bytestring_error(name) {
            return Err(message);
        }
        if let Some(message) = bytestring_error(value) {
            return Err(message);
        }
        validate_header_name(name)?;
        let trimmed = value.trim_matches(is_http_whitespace);
        validate_header_value(trimmed)?;
        let lower = name.to_ascii_lowercase();
        if let Some(existing) = out.iter_mut().find(|(key, _)| *key == lower) {
            existing.1.push_str(", ");
            existing.1.push_str(trimmed);
        } else {
            out.push((lower, trimmed.to_owned()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn status_range_error() -> HttpError {
    HttpError::RangeError(
        "init[\"status\"] must be in the range of 200 to 599, inclusive.".to_owned(),
    )
}

type NormalizedResponse = (u16, String, Vec<(String, String)>);

/// `new Response(body, { status, statusText, headers })` in undici: ByteString conversion of the
/// headers and status text first, then the status range check, then header name/value and status
/// text validation.
fn convert_response(
    status: f64,
    status_text: &str,
    headers: &[(String, String)],
) -> Result<NormalizedResponse, HttpError> {
    for (name, value) in headers {
        if let Some(message) = bytestring_error(name) {
            return Err(HttpError::TypeError(message));
        }
        if let Some(message) = bytestring_error(value) {
            return Err(HttpError::TypeError(message));
        }
    }
    if let Some(message) = bytestring_error(status_text) {
        return Err(HttpError::TypeError(message));
    }
    if !status.is_finite() {
        return Err(status_range_error());
    }
    let wrapped = status.trunc() % 65536.0;
    if !(200.0..=599.0).contains(&wrapped) {
        return Err(status_range_error());
    }
    let status_code = wrapped as u16;
    let normalized = normalize_headers(headers).map_err(HttpError::TypeError)?;
    if status_text
        .chars()
        .any(|character| matches!(character, '\0' | '\r' | '\n'))
    {
        return Err(HttpError::TypeError("Invalid statusText".to_owned()));
    }
    Ok((status_code, status_text.to_owned(), normalized))
}

pub trait HttpClient {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError>;
}

// ---------------------------------------------------------------------------------------------
// Live transport (ureq 3)
// ---------------------------------------------------------------------------------------------

/// Live transport over ureq 3 (the workspace HTTP client; `core-web-font` already uses it).
#[derive(Default)]
pub struct UreqHttp;

impl UreqHttp {
    pub fn new() -> Self {
        Self
    }
}

struct BufferedBody {
    result: Option<Result<Vec<u8>, BodyError>>,
}

impl ResponseBody for BufferedBody {
    fn read_bounded(&mut self, _max_bytes: usize) -> Result<Vec<u8>, BodyError> {
        match self.result.take() {
            Some(result) => result,
            None => Err(BodyError::Network("response body already read".to_owned())),
        }
    }
}

struct EmptyBody;

impl ResponseBody for EmptyBody {
    fn read_bounded(&mut self, _max_bytes: usize) -> Result<Vec<u8>, BodyError> {
        Ok(Vec::new())
    }
}

fn multipart_boundary() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("----pairdraw-{nanos:x}-{count:x}")
}

fn quote_multipart(value: &str) -> String {
    value.replace('"', "%22")
}

fn encode_multipart(parts: &[MultipartPart]) -> (String, Vec<u8>) {
    let boundary = multipart_boundary();
    let mut body = Vec::new();
    for part in parts {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        match &part.value {
            MultipartValue::Text(value) => {
                body.extend_from_slice(
                    format!(
                        "Content-Disposition: form-data; name=\"{}\"\r\n\r\n",
                        quote_multipart(&part.name)
                    )
                    .as_bytes(),
                );
                body.extend_from_slice(value.as_bytes());
                body.extend_from_slice(b"\r\n");
            }
            MultipartValue::File {
                filename,
                content_type,
                bytes,
            } => {
                body.extend_from_slice(
                    format!(
                        "Content-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
                        quote_multipart(&part.name),
                        quote_multipart(filename),
                        content_type
                    )
                    .as_bytes(),
                );
                body.extend_from_slice(bytes);
                body.extend_from_slice(b"\r\n");
            }
        }
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

impl HttpClient for UreqHttp {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        let timeout = Duration::from_millis(request.timeout_ms.max(1));
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .max_redirects(if request.redirect_error { 0 } else { 10 })
            .max_redirects_will_error(request.redirect_error)
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let headers = normalize_headers(&request.headers).map_err(HttpError::TypeError)?;
        let method = request.method.to_ascii_uppercase();
        let result = if method == "GET" {
            let mut pending = agent.get(&request.url);
            for (name, value) in &headers {
                pending = pending.header(name.as_str(), value.as_str());
            }
            match &request.body {
                RequestBody::None => pending.call(),
                _ => {
                    return Err(HttpError::Network(
                        "GET request cannot carry a body".to_owned(),
                    ));
                }
            }
        } else {
            let mut pending = match method.as_str() {
                "POST" => agent.post(&request.url),
                "PUT" => agent.put(&request.url),
                "PATCH" => agent.patch(&request.url),
                _ => {
                    return Err(HttpError::Network(format!(
                        "unsupported method {}",
                        request.method
                    )));
                }
            };
            for (name, value) in &headers {
                pending = pending.header(name.as_str(), value.as_str());
            }
            match &request.body {
                RequestBody::None => pending.send(()),
                RequestBody::Text(text) => pending.send(text.as_str()),
                RequestBody::Multipart(parts) => {
                    let (content_type, bytes) = encode_multipart(parts);
                    pending
                        .header("Content-Type", content_type.as_str())
                        .send(bytes)
                }
            }
        };
        let mut response = match result {
            Ok(response) => response,
            Err(ureq::Error::Timeout(_)) => return Err(HttpError::Timeout),
            Err(error) => return Err(HttpError::Network(error.to_string())),
        };
        let status_code = response.status();
        let status = status_code.as_u16();
        let status_text = status_code.canonical_reason().unwrap_or("").to_owned();
        let url = ureq::ResponseExt::get_uri(&response).to_string();
        let headers: Vec<(String, String)> = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_owned(),
                    value.to_str().unwrap_or_default().to_owned(),
                )
            })
            .collect();
        let cap = if (200..300).contains(&status) {
            request.success_max_bytes
        } else {
            request.error_max_bytes
        };
        let declared = headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, value)| value.trim().parse::<usize>().ok());
        if declared.is_some_and(|length| length > cap) {
            return Ok(RawResponse {
                status,
                status_text,
                url,
                headers,
                body: Box::new(BufferedBody {
                    result: Some(Err(BodyError::TooLarge)),
                }),
            });
        }
        if cap == 0 {
            return Ok(RawResponse {
                status,
                status_text,
                url,
                headers,
                body: Box::new(EmptyBody),
            });
        }
        let read = response
            .body_mut()
            .with_config()
            .limit(cap as u64)
            .read_to_vec();
        let body = match read {
            Ok(bytes) => Ok(bytes),
            Err(ureq::Error::BodyExceedsLimit(_)) => Err(BodyError::TooLarge),
            Err(ureq::Error::Timeout(_)) => Err(BodyError::Timeout),
            Err(error) => Err(BodyError::Network(error.to_string())),
        };
        Ok(RawResponse {
            status,
            status_text,
            url,
            headers,
            body: Box::new(BufferedBody { result: Some(body) }),
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Recorded / scripted transport
// ---------------------------------------------------------------------------------------------

/// One scripted response the fake transport serves.
#[derive(Clone, Debug, Default)]
pub struct ScriptedResponse {
    /// The JS number `new Response` receives before its unsigned-short conversion and range check.
    pub status: f64,
    pub status_text: String,
    /// Final URL; empty keeps the request URL.
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// Declared Content-Length when it differs from the headers or body length.
    pub declared_length: Option<usize>,
    /// Error the body reader raises (oversize/timeout/network) instead of returning `body`.
    pub body_error: Option<BodyError>,
}

impl ScriptedResponse {
    pub fn new(status: u16, headers: Vec<(String, String)>, body: Vec<u8>) -> Self {
        Self {
            status: f64::from(status),
            status_text: String::new(),
            url: String::new(),
            headers,
            body,
            declared_length: None,
            body_error: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum ScriptedOutcome {
    Response(ScriptedResponse),
    Timeout,
    Network(String),
}

struct ScriptedBody {
    body: Vec<u8>,
    declared_length: Option<usize>,
    body_error: Option<BodyError>,
}

impl ResponseBody for ScriptedBody {
    fn read_bounded(&mut self, max_bytes: usize) -> Result<Vec<u8>, BodyError> {
        if self
            .declared_length
            .is_some_and(|length| length > max_bytes)
        {
            return Err(BodyError::TooLarge);
        }
        if let Some(error) = &self.body_error {
            return Err(error.clone());
        }
        if self.body.len() > max_bytes {
            return Err(BodyError::TooLarge);
        }
        Ok(self.body.clone())
    }
}

/// Scripted fake transport: answers requests in order from a queue and records every request.
#[derive(Default)]
pub struct RecordedHttp {
    outcomes: VecDeque<ScriptedOutcome>,
    requests: Vec<HttpRequest>,
}

impl RecordedHttp {
    pub fn new(outcomes: impl IntoIterator<Item = ScriptedOutcome>) -> Self {
        Self {
            outcomes: outcomes.into_iter().collect(),
            requests: Vec::new(),
        }
    }

    pub fn push(&mut self, outcome: ScriptedOutcome) {
        self.outcomes.push_back(outcome);
    }

    pub fn requests(&self) -> &[HttpRequest] {
        &self.requests
    }
}

impl HttpClient for RecordedHttp {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        let headers = normalize_headers(&request.headers).map_err(HttpError::TypeError)?;
        self.requests.push(HttpRequest {
            headers,
            ..request.clone()
        });
        let Some(outcome) = self.outcomes.pop_front() else {
            return Err(HttpError::Network(
                "recorded http: no scripted response left".to_owned(),
            ));
        };
        match outcome {
            ScriptedOutcome::Timeout => Err(HttpError::Timeout),
            ScriptedOutcome::Network(message) => Err(HttpError::Network(message)),
            ScriptedOutcome::Response(scripted) => {
                let (status, status_text, headers) =
                    convert_response(scripted.status, &scripted.status_text, &scripted.headers)?;
                let header_length = headers
                    .iter()
                    .find(|(name, _)| name == "content-length")
                    .and_then(|(_, value)| value.trim().parse::<usize>().ok());
                let declared_length = scripted.declared_length.or(header_length);
                let url = if scripted.url.is_empty() {
                    request.url.clone()
                } else {
                    scripted.url.clone()
                };
                Ok(RawResponse {
                    status,
                    status_text,
                    url,
                    headers,
                    body: Box::new(ScriptedBody {
                        body: scripted.body,
                        declared_length,
                        body_error: scripted.body_error,
                    }),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipart_encodes_parts_in_order() {
        let parts = vec![
            MultipartPart {
                name: "model".to_owned(),
                value: MultipartValue::Text("gpt-image-1".to_owned()),
            },
            MultipartPart {
                name: "image".to_owned(),
                value: MultipartValue::File {
                    filename: "image.png".to_owned(),
                    content_type: "image/png".to_owned(),
                    bytes: vec![1, 2, 3],
                },
            },
        ];
        let (content_type, body) = encode_multipart(&parts);
        assert!(content_type.starts_with("multipart/form-data; boundary="));
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"model\"\r\n\r\ngpt-image-1\r\n"));
        assert!(text.contains("filename=\"image.png\"\r\nContent-Type: image/png\r\n\r\n"));
    }

    #[test]
    fn recorded_http_enforces_bounds() {
        let mut response = ScriptedResponse::new(200, vec![], b"0123456789".to_vec());
        response.declared_length = Some(11);
        let mut http = RecordedHttp::new([ScriptedOutcome::Response(response)]);
        let request = HttpRequest::new("GET", "https://example.test/").limits(1000, 5, 1);
        let mut head = http.fetch(&request).expect("scripted response");
        assert!(matches!(
            head.body.read_bounded(5),
            Err(BodyError::TooLarge)
        ));
    }
}
