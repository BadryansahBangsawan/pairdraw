//! The Rust port of `packages/dom-css/src/runtime/css/`.
//!
//! The original decodes CSS escapes with `String.fromCodePoint`, which can produce a lone
//! surrogate (`\d800`). A Rust `String` cannot hold one, so the decoded text is kept as
//! generalized UTF-8 bytes (surrogates encoded like any other code point, as WTF-8 does) and
//! matched with byte regexes. Every pattern runs with Unicode off, so `i` matches ASCII letters
//! only, as a JavaScript regex without the `u` flag does, and `\s` is spelled out as JavaScript's
//! whitespace set (`WS`). Results go back as UTF-16 code units, lone surrogates included.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use regex::bytes::{Captures, Regex};
use serde_json::Value;

use crate::js;

/// JavaScript's `\s` and `String.prototype.trim` set, as UTF-8 byte sequences.
const WS: &str = r"(?:[\t\n\x0B\x0C\r ]|\xC2\xA0|\xE1\x9A\x80|\xE2\x80[\x80-\x8A\xA8\xA9\xAF]|\xE2\x81\x9F|\xE3\x80\x80|\xEF\xBB\xBF)";

fn re(pattern: &str) -> Regex {
    // The patterns are constants, so a typo fails every recorded case at once.
    Regex::new(&format!("(?-u){}", pattern.replace("WS", WS)))
        .unwrap_or_else(|e| panic!("bad pattern {pattern}: {e}"))
}

static CSS_ESCAPE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\\([0-9a-f]{1,6})WS?"));
static CSS_COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)/\*.*?\*/"));
static URL_CALL: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)urlWS*\("));
static RESOURCE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)urlWS*\(|image-setWS*\(|@import"));
static IMPORT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)@import"));
static IMPORT_RULE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)@import[^;{}]*;?"));
static LOCAL_RESOURCE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:data:|#|about:blank$)"));
static URL_VALUE: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?i)url\(WS*(?:"([^"]*)"|'([^']*)'|([^)]*))WS*\)"#));
static IMAGE_SET: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)image-setWS*\(([^)]*)\)"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| re(r#""([^"]*)"|'([^']*)'"#));
static BLOCK: LazyLock<Regex> = LazyLock::new(|| re(r"([^{}]*)\{([^{}]*)\}"));
static LEADING_WS: LazyLock<Regex> = LazyLock::new(|| re(r"^WS+"));
static TRAILING_WS: LazyLock<Regex> = LazyLock::new(|| re(r"WS+$"));

/// Appends a code point as generalized UTF-8; surrogates get the three-byte form.
fn push_code_point(out: &mut Vec<u8>, cp: u32) {
    let bytes = |shift: u32, mark: u32| ((cp >> shift) & 0x3F | mark) as u8;
    match cp {
        0..=0x7F => out.push(cp as u8),
        0x80..=0x7FF => out.extend([((cp >> 6) | 0xC0) as u8, bytes(0, 0x80)]),
        0x800..=0xFFFF => out.extend([((cp >> 12) | 0xE0) as u8, bytes(6, 0x80), bytes(0, 0x80)]),
        _ => out.extend([
            ((cp >> 18) | 0xF0) as u8,
            bytes(12, 0x80),
            bytes(6, 0x80),
            bytes(0, 0x80),
        ]),
    }
}

/// The UTF-16 code units of generalized UTF-8 bytes.
fn to_units(bytes: &[u8]) -> Vec<u16> {
    let mut units = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let lead = u32::from(bytes[i]);
        let (len, init) = match lead {
            0..=0x7F => (1, lead),
            0xC0..=0xDF => (2, lead & 0x1F),
            0xE0..=0xEF => (3, lead & 0x0F),
            _ => (4, lead & 0x07),
        };
        let end = (i + len).min(bytes.len());
        let cp = bytes[i + 1..end]
            .iter()
            .fold(init, |cp, b| (cp << 6) | u32::from(b & 0x3F));
        if cp >= 0x10000 {
            let v = cp - 0x10000;
            units.extend([(0xD800 + (v >> 10)) as u16, (0xDC00 + (v & 0x3FF)) as u16]);
        } else {
            units.push(cp as u16);
        }
        i = end;
    }
    units
}

fn js_string(bytes: &[u8]) -> Value {
    js::utf16_string(&to_units(bytes))
}

fn trim(text: &[u8]) -> &[u8] {
    let start = LEADING_WS.find(text).map_or(0, |m| m.end());
    let text = &text[start..];
    let end = TRAILING_WS.find(text).map_or(text.len(), |m| m.start());
    &text[..end]
}

fn decoded(text: &[u8]) -> Vec<u8> {
    let without_comments = CSS_COMMENT.replace_all(text, &b""[..]);
    CSS_ESCAPE
        .replace_all(&without_comments, |caps: &Captures<'_>| {
            let mut out = Vec::new();
            let code = std::str::from_utf8(&caps[1])
                .ok()
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .unwrap_or(0);
            if code > 0 && code <= 0x10FFFF {
                push_code_point(&mut out, code);
            }
            out
        })
        .into_owned()
}

fn is_local(value: &[u8]) -> bool {
    LOCAL_RESOURCE.is_match(trim(value))
}

fn first_capture<'a>(caps: &Captures<'a>, groups: &[usize]) -> &'a [u8] {
    groups
        .iter()
        .filter_map(|&g| caps.get(g))
        .map(|m| m.as_bytes())
        .find(|m| !m.is_empty())
        .unwrap_or(b"")
}

fn are_local(text: &[u8]) -> bool {
    let decoded = decoded(text);
    if IMPORT.is_match(&decoded) {
        return false;
    }
    if URL_VALUE
        .captures_iter(&decoded)
        .any(|caps| !is_local(first_capture(&caps, &[1, 2, 3])))
    {
        return false;
    }
    IMAGE_SET.captures_iter(&decoded).all(|caps| {
        let inner = caps.get(1).map_or(&b""[..], |m| m.as_bytes());
        QUOTED
            .captures_iter(inner)
            .all(|candidate| is_local(first_capture(&candidate, &[1, 2])))
    })
}

/// `scanCSS` with the `splitDeclarations` visitor, on bytes. An escape inside a quote skips the
/// next character; JavaScript skips one code unit, which reads the same for every character.
fn split(text: &[u8]) -> Option<Vec<&[u8]>> {
    let mut parts = Vec::new();
    let (mut start, mut quote, mut depth, mut index) = (0, 0u8, 0i64, 0);
    while index < text.len() {
        let c = text[index];
        if quote != 0 {
            if c == b'\\' {
                index += 1;
                while index + 1 < text.len() && text[index + 1] & 0xC0 == 0x80 {
                    index += 1;
                }
            } else if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
        } else if c == b';' && depth == 0 {
            parts.push(&text[start..index]);
            start = index + 1;
        }
        index += 1;
    }
    if quote != 0 || depth != 0 {
        return None;
    }
    parts.push(&text[start.min(text.len())..]);
    Some(parts)
}

fn without_declarations(text: &[u8]) -> Vec<u8> {
    let decoded = decoded(text);
    let cleaned = IMPORT_RULE.replace_all(&decoded, &b""[..]);
    let Some(parts) = split(&cleaned) else {
        return Vec::new();
    };
    let kept: Vec<&[u8]> = parts
        .into_iter()
        .map(trim)
        .filter(|part| {
            !part.is_empty() && (!RESOURCE.is_match(&self::decoded(part)) || are_local(part))
        })
        .collect();
    kept.join(&b"; "[..])
}

/// Port of `closingParen` (`packages/dom-css/src/runtime/css/scan.ts:43`).
pub fn closing_paren(css: String, from: f64) -> Result<f64, String> {
    let units: Vec<u16> = css.encode_utf16().collect();
    // Indexes before 0 or between integers read `undefined`, which changes nothing.
    if from.is_nan() || from.fract() != 0.0 || from >= units.len() as f64 {
        return Ok(-1.0);
    }
    let (mut quote, mut depth, mut index) = (0u16, 0i64, from.max(0.0) as usize);
    while index < units.len() {
        let c = units[index];
        if quote != 0 {
            if c == u16::from(b'\\') {
                index += 1;
            } else if c == quote {
                quote = 0;
            }
        } else if c == u16::from(b'"') || c == u16::from(b'\'') {
            quote = c;
        } else if c == u16::from(b'(') {
            depth += 1;
        } else {
            if c == u16::from(b')') {
                depth -= 1;
            }
            if depth < 0 {
                return Ok(index as f64);
            }
        }
        index += 1;
    }
    Ok(-1.0)
}

/// Port of `decodedCSS` (`packages/dom-css/src/runtime/css/url.ts:12`).
pub fn decoded_css(text: String) -> Result<Value, String> {
    Ok(js_string(&decoded(text.as_bytes())))
}

/// Port of `mentionsURL` (`packages/dom-css/src/runtime/css/url.ts:20`).
pub fn mentions_url(text: String) -> Result<bool, String> {
    Ok(URL_CALL.is_match(&decoded(text.as_bytes())))
}

/// Port of `mentionsResource` (`packages/dom-css/src/runtime/css/url.ts:25`).
pub fn mentions_resource(text: String) -> Result<bool, String> {
    Ok(RESOURCE.is_match(&decoded(text.as_bytes())))
}

/// Port of `isLocalResource` (`packages/dom-css/src/runtime/css/url.ts:32`).
pub fn is_local_resource(value: String) -> Result<bool, String> {
    Ok(is_local(value.as_bytes()))
}

/// Port of `resourcesAreLocal` (`packages/dom-css/src/runtime/css/url.ts:37`).
pub fn resources_are_local(text: String) -> Result<bool, String> {
    Ok(are_local(text.as_bytes()))
}

/// Port of `splitDeclarations` (`packages/dom-css/src/runtime/css/url.ts:55`).
pub fn split_declarations(text: String) -> Result<Option<Vec<String>>, String> {
    Ok(split(text.as_bytes()).map(|parts| {
        parts
            .into_iter()
            .map(|part| String::from_utf8_lossy(part).into_owned())
            .collect()
    }))
}

/// Port of `withoutResourceDeclarations` (`packages/dom-css/src/runtime/css/url.ts:69`).
pub fn without_resource_declarations(text: String) -> Result<Value, String> {
    Ok(js_string(&without_declarations(text.as_bytes())))
}

/// Port of `withoutResourceRules` (`packages/dom-css/src/runtime/css/url.ts:82`).
pub fn without_resource_rules(css_text: String) -> Result<Value, String> {
    let decoded = decoded(css_text.as_bytes());
    let without_imports = IMPORT_RULE.replace_all(&decoded, &b""[..]);
    let cleaned = BLOCK.replace_all(&without_imports, |caps: &Captures<'_>| {
        let declarations = without_declarations(&caps[2]);
        if declarations.is_empty() {
            return Vec::new();
        }
        [trim(&caps[1]), b" { ", &declarations, b" }"].concat()
    });
    Ok(if are_local(&cleaned) {
        js_string(&cleaned)
    } else {
        Value::String(String::new())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_escapes_and_comments() {
        assert_eq!(
            decoded_css(r"u\72 l/**/(x)".into()),
            Ok(Value::String("url(x)".into()))
        );
        assert_eq!(
            decoded_css(r"\d800".into()),
            Ok(serde_json::json!({ "$utf16": [0xD800] }))
        );
        assert_eq!(
            decoded_css(r"\d83d\de00".into()),
            Ok(Value::String("\u{1F600}".into()))
        );
    }

    #[test]
    fn splits_and_strips() {
        assert_eq!(
            split_declarations("a: b; c: url(x;y)".into()),
            Ok(Some(vec!["a: b".into(), " c: url(x;y)".into()]))
        );
        assert_eq!(split_declarations("a: 'b".into()), Ok(None));
        assert_eq!(
            without_resource_declarations("color: red; background: url(http://x)".into()),
            Ok(Value::String("color: red".into()))
        );
        assert_eq!(
            without_resource_rules("a { color: red }".into()),
            Ok(Value::String("a { color: red }".into()))
        );
        assert_eq!(closing_paren("a(b)c)".into(), 0.0), Ok(5.0));
        assert_eq!(closing_paren("a)".into(), 0.5), Ok(-1.0));
        assert_eq!(is_local_resource(" data:x ".into()), Ok(true));
        assert_eq!(mentions_url("URL (x)".into()), Ok(true));
        assert_eq!(resources_are_local("image-set('#a' 1x)".into()), Ok(true));
    }
}
