//! `clipboard.ts`: a capture carried in clipboard HTML as Base64 of DEFLATE-compressed JSON.

use fflate::{Inflate, deflate_sync};
use serde_json::Value;

use crate::format::{WebCapture, WebCaptureReadResult};
use crate::limits::MAX_CAPTURE_JSON_LENGTH;
use crate::parse::{normalize_web_capture, parse_web_capture};

/// Clipboard HTML carries a capture between these markers, as Base64 of the DEFLATE-compressed
/// JSON, the way Figma and Pairdraw carry their layers in an HTML comment.
pub const WEB_CAPTURE_CLIPBOARD_START: &str = "<!--(pairdraw-web-capture)";
pub const WEB_CAPTURE_CLIPBOARD_END: &str = "(/pairdraw-web-capture)-->";

/// Compressed bytes inflated per step, so an oversized payload stops early.
const INFLATE_STEP: usize = 16 * 1024;

/// What the clipboard holds after copying a capture: the capture itself and a readable copy.
#[derive(Clone, Debug, PartialEq)]
pub struct WebCaptureClipboardPayload {
    /// The capture in markers, followed by its content as styled HTML for other applications.
    pub html: String,
    /// The page's title and address, for applications that only read text.
    pub text: String,
}

/// `JSON.stringify(capture)`: the JSON text with JS's escaping and numbers.
fn stringify(value: &Value) -> Vec<u16> {
    let marker = js_value::to_json(
        &js_value::from_json(&serde_to_js_json(value)).unwrap_or(js_value::JsValue::Null),
    );
    js_json::stringify(&marker)
}

/// A `serde_json` value as `js-json`'s value type, keys in the same order.
fn serde_to_js_json(value: &Value) -> js_json::Json {
    match value {
        Value::Null => js_json::Json::Null,
        Value::Bool(b) => js_json::Json::Bool(*b),
        Value::Number(n) => js_json::Json::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => js_json::Json::Str(s.encode_utf16().collect()),
        Value::Array(items) => js_json::Json::Arr(items.iter().map(serde_to_js_json).collect()),
        Value::Object(entries) => {
            let mut out = Vec::with_capacity(entries.len());
            for (key, item) in entries {
                out.push((key.encode_utf16().collect(), serde_to_js_json(item)));
            }
            js_json::Json::Obj(out)
        }
    }
}

/// What `encodeWebCaptureClipboard` needs from the HTML writer.
pub fn encode_web_capture_clipboard(captured: &WebCapture) -> WebCaptureClipboardPayload {
    let capture = normalize_web_capture(captured);
    let text = stringify(&capture);
    let utf8: Vec<u8> = String::from_utf16_lossy(&text).into_bytes();
    let compressed = deflate_sync(&utf8);
    let marker = format!(
        "{}{}{}",
        WEB_CAPTURE_CLIPBOARD_START,
        base64_from_bytes(&compressed),
        WEB_CAPTURE_CLIPBOARD_END
    );
    let html = format!(
        "<meta charset=\"utf-8\">{marker}{}",
        crate::html::web_capture_to_html(
            &capture,
            crate::html::WebCaptureHtmlOptions {
                images: Some(false)
            }
        )
    );
    let source = crate::record::get(&capture, "source");
    let title = source
        .and_then(|source| crate::record::get(source, "title"))
        .and_then(Value::as_str);
    let url = source
        .and_then(|source| crate::record::get(source, "url"))
        .and_then(Value::as_str);
    let text = [title, url]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
    WebCaptureClipboardPayload { html, text }
}

fn marked_payload(html: &str) -> Option<&str> {
    let start = html.find(WEB_CAPTURE_CLIPBOARD_START)?;
    let from = start + WEB_CAPTURE_CLIPBOARD_START.len();
    let end = html[from..].find(WEB_CAPTURE_CLIPBOARD_END)? + from;
    Some(&html[from..end])
}

/// Whether clipboard HTML holds a complete capture marker.
pub fn has_web_capture_clipboard_marker(html: &str) -> bool {
    marked_payload(html).is_some()
}

/// `js-base64`'s `isValid`: whitespace is ignored and up to two trailing `=` are dropped, then
/// the rest must be Base64 in either alphabet.
pub fn is_valid_base64(src: &str) -> bool {
    let mut s: String = src
        .chars()
        .filter(|c| {
            !matches!(
                c,
                '\u{0009}'
                    | '\u{000A}'
                    | '\u{000B}'
                    | '\u{000C}'
                    | '\u{000D}'
                    | '\u{0020}'
                    | '\u{00A0}'
                    | '\u{1680}'
                    | '\u{2000}'
                    ..='\u{200A}'
                        | '\u{2028}'
                        | '\u{2029}'
                        | '\u{202F}'
                        | '\u{205F}'
                        | '\u{3000}'
                        | '\u{FEFF}'
            )
        })
        .collect();
    let trimmed = s.trim_end_matches('=');
    let trimmed = &trimmed[..trimmed.len().min(s.len())];
    s = trimmed.to_owned();
    let standard = s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/');
    let urlsafe = s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    standard || urlsafe
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_from_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let value = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[(value >> 18) as usize & 63] as char);
        out.push(ALPHABET[(value >> 12) as usize & 63] as char);
        match chunk.len() {
            1 => out.push_str("=="),
            2 => {
                out.push(ALPHABET[(value >> 6) as usize & 63] as char);
                out.push('=');
            }
            _ => {
                out.push(ALPHABET[(value >> 6) as usize & 63] as char);
                out.push(ALPHABET[value as usize & 63] as char);
            }
        }
    }
    out
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// `js-base64`'s `atob` input handling (`_unURI` + `_tidyB64`) and decoding: every character
/// outside the alphabet is dropped (`-`/`_` become `+`/`/` first), and the leftover bits of a
/// partial group are ignored.
fn base64_to_bytes(src: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in src.bytes() {
        let value = match byte {
            b'-' => 62,
            b'_' => 63,
            other => match base64_value(other) {
                Some(value) => value,
                None => continue,
            },
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    out
}

/// `TextDecoder('utf-8')` without `{ ignoreBOM }`: a leading BOM is dropped, and each malformed
/// sequence becomes one U+FFFD per maximal invalid subpart, as the WHATWG decoder does.
fn decode_utf8(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    loop {
        match std::str::from_utf8(rest) {
            Ok(text) => {
                out.push_str(text);
                return out;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                out.push_str(std::str::from_utf8(&rest[..valid]).unwrap_or(""));
                out.push('\u{FFFD}');
                let bad = error.error_len().unwrap_or(rest.len() - valid);
                rest = &rest[valid + bad..];
            }
        }
    }
}

/// Inflates at most `MAX_CAPTURE_JSON_LENGTH` bytes of text.
fn inflate_text(bytes: &[u8]) -> Result<String, &'static str> {
    let mut state = InflateState {
        text: Vec::new(),
        length: 0usize,
        overflow: false,
    };
    let mut inflate = Inflate::new();
    let mut offset = 0;
    let mut last_decoder_bytes: Vec<u8> = Vec::new();
    while offset < bytes.len() {
        if state.overflow {
            break;
        }
        let end = offset + INFLATE_STEP;
        let chunk = &bytes[offset..end.min(bytes.len())];
        let last = end >= bytes.len();
        let mut push = |piece: &[u8]| -> Result<(), String> {
            state.length += piece.len();
            if state.length > MAX_CAPTURE_JSON_LENGTH {
                state.overflow = true;
            } else {
                last_decoder_bytes.extend_from_slice(piece);
                let text = decode_utf8(&last_decoder_bytes);
                last_decoder_bytes.clear();
                state.text.extend_from_slice(text.as_bytes());
            }
            Ok(())
        };
        if inflate.push(chunk, last, &mut push).is_err() {
            return Err("invalid");
        }
        offset = end;
    }
    if state.overflow {
        return Err("too-large");
    }
    Ok(String::from_utf8_lossy(&state.text).into_owned())
}

struct InflateState {
    text: Vec<u8>,
    length: usize,
    overflow: bool,
}

/// The capture clipboard HTML holds, or `None` when it holds none. Clipboard HTML is writable
/// by any page, so the payload is size-limited, validated, and normalized before it is returned.
pub fn read_web_capture_clipboard(html: &str) -> Option<WebCaptureReadResult> {
    let payload = marked_payload(html)?;
    let encoded = crate::urls::js_trim(payload);
    if encoded.encode_utf16().count() > MAX_CAPTURE_JSON_LENGTH {
        return Some(WebCaptureReadResult::Err(
            crate::format::WebCaptureReadError::TooLarge,
        ));
    }
    if !is_valid_base64(encoded) {
        return Some(WebCaptureReadResult::Err(
            crate::format::WebCaptureReadError::Invalid,
        ));
    }
    let inflated = match inflate_text(&base64_to_bytes(encoded)) {
        Ok(text) => text,
        Err(reason) => {
            return Some(WebCaptureReadResult::Err(if reason == "too-large" {
                crate::format::WebCaptureReadError::TooLarge
            } else {
                crate::format::WebCaptureReadError::Invalid
            }));
        }
    };
    Some(parse_web_capture(&inflated))
}
