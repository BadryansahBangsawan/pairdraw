//! `src/app/editor/fonts/browser-fetch.ts`: the browser's web font fetch, limited to the font
//! hosts the app trusts and to a response size.

/// The most bytes a web font response may hold (`MAX_WEB_FONT_RESPONSE_BYTES`).
pub const MAX_WEB_FONT_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

/// The hosts a web font may come from (`ALLOWED_WEB_FONT_HOSTS`).
pub const ALLOWED_WEB_FONT_HOSTS: [&str; 8] = [
    "api.fontshare.com",
    "api.fontsource.org",
    "cdn.fontshare.com",
    "cdn.jsdelivr.net",
    "fonts.bunny.net",
    "fonts.google.com",
    "fonts.googleapis.com",
    "fonts.gstatic.com",
];

/// What fetching a web font returned, as much as the check reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WebFontResponse {
    pub status: u16,
    pub status_text: String,
    /// `headers.get('content-length')`, null when absent.
    pub content_length: Option<String>,
    pub body: Vec<u8>,
    pub url: String,
}

/// The native fetch (`globalThis.fetch`).
pub trait NativeFetch {
    fn fetch(&mut self, url: &str) -> Result<WebFontResponse, String>;
}

/// The app's origin, for same-origin requests that skip the host check.
pub fn default_origin() -> String {
    String::new()
}

/// `createBrowserWebFontFetch(nativeFetch, origin)`: a request to the app's own origin passes as
/// it is; any other must be `https:` from an allowed font host and at most
/// [`MAX_WEB_FONT_RESPONSE_BYTES`] long, declared or read.
pub fn create_browser_web_font_fetch(
    native_fetch: &mut dyn NativeFetch,
    origin: &str,
    url: &str,
) -> Result<WebFontResponse, String> {
    let parsed =
        url::Url::parse(url).map_err(|error| format!("TypeError: Invalid URL: {error}"))?;
    if parsed.origin().ascii_serialization() == origin && !origin.is_empty() {
        return native_fetch.fetch(url);
    }
    if parsed.scheme() != "https"
        || !ALLOWED_WEB_FONT_HOSTS.contains(&parsed.host_str().unwrap_or(""))
    {
        return Err(format!(
            "Unsupported web font host: {}",
            parsed.host_str().unwrap_or("")
        ));
    }
    let response = native_fetch.fetch(url)?;
    let declared = response
        .content_length
        .as_deref()
        .and_then(js_number_of)
        .unwrap_or(0.0);
    if declared > MAX_WEB_FONT_RESPONSE_BYTES as f64 {
        return Err("Web font response exceeds the size limit".to_owned());
    }
    if response.body.len() > MAX_WEB_FONT_RESPONSE_BYTES {
        return Err("Web font response exceeds the size limit".to_owned());
    }
    Ok(response)
}

/// `Number(text)`: the JS number of a header string (`NaN` when unreadable).
fn js_number_of(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Some(0.0);
    }
    match trimmed {
        "Infinity" | "+Infinity" => return Some(f64::INFINITY),
        "-Infinity" => return Some(f64::NEG_INFINITY),
        _ => {}
    }
    let rest = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"));
    if let Some(hex) = rest {
        return u128::from_str_radix(hex, 16).ok().map(|value| value as f64);
    }
    // `Number` rejects a numeric prefix followed by junk.
    trimmed.parse::<f64>().ok()
}
