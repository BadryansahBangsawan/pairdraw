//! Small JS-semantics helpers the TS code relies on (UTF-16 slicing, non-ASCII trim, rounding,
//! js-base64 validity). Kept in one place so every ported client behaves the same.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

/// Bun's `Uint8Array.fromBase64` accepts unpadded input and ignores non-zero trailing bits.
const JS_BASE64: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// JS `String.prototype.trim()` whitespace: WhiteSpace + LineTerminator code points.
pub fn trim_js(value: &str) -> &str {
    value.trim_matches(is_js_whitespace)
}

pub(crate) fn is_js_whitespace(ch: char) -> bool {
    matches!(
        ch,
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
}

/// JS `text.slice(0, maxUnits)` in UTF-16 code units. A surrogate pair whose second unit would be
/// cut is dropped (Rust strings cannot hold a lone surrogate).
pub fn utf16_slice(value: &str, max_units: usize) -> String {
    let mut units = 0usize;
    let mut out = String::new();
    for ch in value.chars() {
        let len = ch.len_utf16();
        if units + len > max_units {
            break;
        }
        units += len;
        out.push(ch);
    }
    out
}

/// JS `Math.round` for the positive coordinates used by image sizing.
pub fn round_js(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// JS `text.replaceAll(secret, '•••')`; an empty secret leaves the text unchanged.
pub fn redact_secret(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        text.to_owned()
    } else {
        text.replace(secret, "•••")
    }
}

/// `js-base64`'s `isValid`: drops whitespace, at most two trailing `=` and accepts either the
/// standard or the URL-safe alphabet.
pub fn base64_is_valid(value: &str) -> bool {
    let compact: String = value.chars().filter(|c| !is_js_space(*c)).collect();
    let mut end = compact.len();
    for _ in 0..2 {
        if end > 0 && compact.as_bytes()[end - 1] == b'=' {
            end -= 1;
        }
    }
    let body = &compact[..end];
    let standard = body
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'));
    let url_safe = body
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    standard || url_safe
}

fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// Decodes base64 the way `js-base64`'s `toUint8Array` on Bun does: URL-safe characters map to
/// standard ones, characters outside the alphabet (padding too) are dropped, then the remainder
/// must be a whole base64 stream. Returns `None` where Bun's `Uint8Array.fromBase64` throws.
pub fn base64_decode(value: &str) -> Option<Vec<u8>> {
    let mut canonical = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '-' => canonical.push('+'),
            '_' => canonical.push('/'),
            '=' => {}
            _ if ch.is_ascii_alphanumeric() || ch == '+' || ch == '/' => canonical.push(ch),
            _ => {}
        }
    }
    if canonical.is_empty() {
        return Some(Vec::new());
    }
    if canonical.len() % 4 == 1 {
        return None;
    }
    JS_BASE64.decode(canonical).ok()
}

/// JS `String(number)`, as `JSON.stringify` and `URLSearchParams` print numbers.
pub fn number_to_string(value: f64) -> String {
    js_json::number_to_string(value)
}

/// `new TextDecoder().decode(bytes)`: UTF-8 with a leading BOM dropped.
pub fn decode_utf8_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}

/// The `SyntaxError` message `JSON.parse(text)` throws, or `None` when `text` is JSON.
pub fn json_parse_error(text: &str) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    js_json::parse_error(&units)
}

const SURROGATE_MARKER: &str = "\u{E000}\u{E001}";

fn encode_error_units(units: &[u16]) -> String {
    let mut out = String::new();
    let mut index = 0;
    while index < units.len() {
        let unit = units[index];
        if (0xD800..=0xDBFF).contains(&unit)
            && index + 1 < units.len()
            && (0xDC00..=0xDFFF).contains(&units[index + 1])
        {
            let high = u32::from(unit - 0xD800);
            let low = u32::from(units[index + 1] - 0xDC00);
            if let Some(character) = char::from_u32(0x10000 + (high << 10) + low) {
                out.push(character);
            }
            index += 2;
        } else if (0xD800..=0xDFFF).contains(&unit) {
            out.push_str(SURROGATE_MARKER);
            out.push_str(&format!("{unit:04x}"));
            index += 1;
        } else {
            if let Some(character) = char::from_u32(u32::from(unit)) {
                out.push(character);
            }
            index += 1;
        }
    }
    out
}

/// `json_parse_error` with a lone surrogate kept as a marker (`\u{E000}\u{E001}` + four hex
/// digits) so [`expand_surrogate_markers`] can print the `\udXXX` escape JSON text carries.
pub fn json_parse_error_marked(text: &str) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    js_json::parse_error_units(&units).map(|units| encode_error_units(&units))
}

/// Replaces each lone-surrogate marker with the `\uXXXX` escape inside serialized JSON text.
pub fn expand_surrogate_markers(text: &str) -> String {
    if !text.contains(SURROGATE_MARKER) {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(position) = rest.find(SURROGATE_MARKER) {
        out.push_str(&rest[..position]);
        let after = &rest[position + SURROGATE_MARKER.len()..];
        let take = after.len().min(4);
        out.push_str("\\u");
        out.push_str(&after[..take]);
        rest = &after[take..];
    }
    out.push_str(rest);
    out
}

/// `js-base64`'s `fromUint8Array` (standard alphabet with padding).
pub fn base64_encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_slice_counts_units() {
        assert_eq!(utf16_slice("abcdef", 3), "abc");
        assert_eq!(utf16_slice("a😀b", 3), "a😀");
        assert_eq!(utf16_slice("a😀b", 2), "a");
    }

    #[test]
    fn base64_matches_js_base64_rules() {
        assert!(base64_is_valid(""));
        assert!(base64_is_valid("aGk="));
        assert!(base64_is_valid("aGk"));
        assert!(base64_is_valid("aGk=="));
        assert!(base64_is_valid("a"));
        assert!(!base64_is_valid("a==="));
        assert!(!base64_is_valid("!!!!"));
        assert!(base64_is_valid("a-_"));
        assert_eq!(base64_decode("aGk="), Some(b"hi".to_vec()));
        assert_eq!(base64_decode("aGk"), Some(b"hi".to_vec()));
        assert_eq!(base64_decode(""), Some(Vec::new()));
        assert_eq!(base64_decode("a"), None);
        assert_eq!(base64_decode("a-_"), Some(vec![0x6b, 0xef]));
    }
}
