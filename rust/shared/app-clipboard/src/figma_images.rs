//! Figma clipboard image resolution (`src/app/editor/clipboard/figma-images.ts`).

use serde_json::{Value, json};

use crate::seams::Thrown;

/// `IMAGE_FETCH_CONCURRENCY` (6 images fetched together).
pub const IMAGE_FETCH_CONCURRENCY: usize = 6;

/// `IMAGE_FETCH_TIMEOUT_MS` (15 seconds per request).
pub const IMAGE_FETCH_TIMEOUT_MS: f64 = 15_000.0;

/// One HTTP request the resolver makes; the host's fetcher sets the timeout from `timeout_ms`.
#[derive(Clone, Debug, PartialEq)]
pub struct FetchRequest {
    pub url: String,
    pub method: Option<String>,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub timeout_ms: f64,
}

impl FetchRequest {
    #[must_use]
    pub fn post_json(url: String, body: String, timeout_ms: f64) -> Self {
        Self {
            url,
            method: Some("POST".to_owned()),
            headers: vec![("content-type".to_owned(), "application/json".to_owned())],
            body: Some(body),
            timeout_ms,
        }
    }

    #[must_use]
    pub fn get(url: String, timeout_ms: f64) -> Self {
        Self {
            url,
            method: None,
            headers: Vec::new(),
            body: None,
            timeout_ms,
        }
    }
}

/// What the fetcher answered: `ok`/`status` and either `json` or `array_buffer` bytes.
#[derive(Clone, Debug)]
pub struct FetchResponse {
    pub ok: bool,
    pub status: u16,
    pub json: Result<Value, Thrown>,
    pub array_buffer: Result<Vec<u8>, Thrown>,
}

impl FetchResponse {
    #[must_use]
    pub fn json(ok: bool, status: u16, value: Result<Value, Thrown>) -> Self {
        Self {
            ok,
            status,
            json: value,
            array_buffer: Ok(Vec::new()),
        }
    }

    #[must_use]
    pub fn bytes(ok: bool, status: u16, value: Result<Vec<u8>, Thrown>) -> Self {
        Self {
            ok,
            status,
            json: Ok(Value::Null),
            array_buffer: value,
        }
    }
}

/// The injected HTTP fetcher (`tauriFetch` in the app; a fake in tests and parity).
pub trait FigmaFetcher {
    fn fetch(&mut self, request: FetchRequest) -> Result<FetchResponse, Thrown>;
}

fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        let ch = byte as char;
        if ch.is_ascii_alphanumeric()
            || matches!(ch, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
        {
            out.push(ch);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn is_plain_object(value: &Value) -> bool {
    value.is_object()
}

/// `imageURLsFromBatchResponse(value)` (`figma-images.ts:22`): a URL per image hash, unless the
/// payload fails the schema or reports a failure.
pub fn image_urls_from_batch_response(value: &Value) -> Result<Vec<(String, String)>, String> {
    let invalid = || "Figma returned an invalid image response".to_owned();
    if !is_plain_object(value) {
        return Err(invalid());
    }
    let meta = value
        .get("meta")
        .filter(|m| is_plain_object(m))
        .ok_or_else(invalid)?;
    let urls = meta
        .get("s3_urls")
        .filter(|u| is_plain_object(u))
        .ok_or_else(invalid)?;
    let error_true = value.get("error") == Some(&Value::Bool(true));
    let bad_status =
        matches!(value.get("status"), Some(Value::Number(n)) if n.as_f64() != Some(200.0));
    if error_true || bad_status {
        return Err(invalid());
    }
    let Some(urls) = urls.as_object() else {
        return Err(invalid());
    };
    Ok(urls
        .iter()
        .filter_map(|(hash, value)| value.as_str().map(|url| (hash.clone(), url.to_owned())))
        .collect())
}

/// `resolveFigmaClipboardImages(fileKey, hashes, fetcher, timeoutMs)` (`figma-images.ts:36`).
///
/// Returns the images it fetched in the order the hashes first appear. Per-image fetch, status,
/// bytes and hash failures are logged by TS and skipped; the batch request and its payload failing
/// throw as TS does.
pub fn resolve_figma_clipboard_images(
    file_key: &str,
    hashes: &[String],
    fetcher: &mut dyn FigmaFetcher,
    timeout_ms: f64,
) -> Result<Vec<(String, Vec<u8>)>, Thrown> {
    let mut unique_hashes: Vec<String> = Vec::new();
    for hash in hashes {
        if !unique_hashes.contains(hash) {
            unique_hashes.push(hash.clone());
        }
    }
    if unique_hashes.is_empty() {
        return Ok(Vec::new());
    }

    let body = json!({
        "sha1s": unique_hashes,
        "needs_compressed_textures": false,
    })
    .to_string();
    let request = FetchRequest::post_json(
        format!(
            "https://www.figma.com/file/{}/image/batch",
            encode_uri_component(file_key)
        ),
        body,
        timeout_ms,
    );
    let response = fetcher.fetch(request)?;
    if !response.ok {
        return Err(Thrown::error(format!(
            "Figma image request failed with status {}",
            response.status
        )));
    }
    let payload = response.json?;
    let urls = image_urls_from_batch_response(&payload).map_err(Thrown::error)?;

    let mut images: Vec<(String, Vec<u8>)> = Vec::new();
    for batch in unique_hashes.chunks(IMAGE_FETCH_CONCURRENCY) {
        for hash in batch {
            let Some(url) = urls
                .iter()
                .find(|(key, _)| key == hash)
                .map(|(_, url)| url.clone())
            else {
                continue;
            };
            let fetched = (|| -> Result<Vec<u8>, Thrown> {
                let response = fetcher.fetch(FetchRequest::get(url, timeout_ms))?;
                if !response.ok {
                    return Err(Thrown::error(format!("status {}", response.status)));
                }
                let bytes = response.array_buffer?;
                if sg_images::compute_image_hash(&bytes) != hash.to_lowercase() {
                    return Err(Thrown::error("SHA-1 mismatch"));
                }
                Ok(bytes)
            })();
            if let Ok(bytes) = fetched {
                images.push((hash.clone(), bytes));
            }
        }
    }
    Ok(images)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        responses: Vec<Result<FetchResponse, Thrown>>,
        requests: Vec<FetchRequest>,
    }

    impl FigmaFetcher for Fake {
        fn fetch(&mut self, request: FetchRequest) -> Result<FetchResponse, Thrown> {
            self.requests.push(request);
            let index = self.requests.len() - 1;
            self.responses
                .get(index)
                .cloned()
                .unwrap_or_else(|| Err(Thrown::error("unexpected fetch")))
        }
    }

    #[test]
    fn validates_the_batch_response() {
        assert_eq!(
            image_urls_from_batch_response(&json!({"meta": {"s3_urls": {"a": "u", "b": 1}}})),
            Ok(vec![("a".into(), "u".into())])
        );
        assert!(
            image_urls_from_batch_response(&json!({"error": true, "meta": {"s3_urls": {}}}))
                .is_err()
        );
        assert!(
            image_urls_from_batch_response(&json!({"status": 500, "meta": {"s3_urls": {}}}))
                .is_err()
        );
        assert!(image_urls_from_batch_response(&json!({"meta": {}})).is_err());
        assert!(
            image_urls_from_batch_response(&json!({"meta": {"s3_urls": {}}, "status": "x"}))
                .is_ok()
        );
    }

    #[test]
    fn resolves_images_and_skips_bad_ones() {
        let bytes = vec![1u8, 2, 3];
        let hash = sg_images::compute_image_hash(&bytes);
        let mut fake = Fake {
            responses: vec![
                Ok(FetchResponse::json(
                    true,
                    200,
                    Ok(json!({"meta": {"s3_urls": {hash.clone(): "https://x/i"}}})),
                )),
                Ok(FetchResponse::bytes(true, 200, Ok(bytes.clone()))),
            ],
            requests: Vec::new(),
        };
        let images =
            resolve_figma_clipboard_images("key", std::slice::from_ref(&hash), &mut fake, 15_000.0)
                .expect("resolves");
        assert_eq!(images, vec![(hash, bytes)]);
        assert_eq!(fake.requests[0].method.as_deref(), Some("POST"));
        assert_eq!(fake.requests[1].method, None);
    }

    #[test]
    fn empty_hashes_skip_the_request() {
        let mut fake = Fake {
            responses: Vec::new(),
            requests: Vec::new(),
        };
        assert_eq!(
            resolve_figma_clipboard_images("key", &[], &mut fake, 15_000.0),
            Ok(Vec::new())
        );
        assert!(fake.requests.is_empty());
    }
}
