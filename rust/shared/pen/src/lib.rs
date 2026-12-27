//! The `.pen` document of `packages/pen` on the Rust SceneGraph: reading a file's text into the
//! validated document (`parsePenDocument`), with the comment stripping it allows and the
//! messages V8 and Valibot give for text that is not one.
//!
//! [`read`] builds a document's layers and variables on a Rust graph (`buildPenGraph`) for the
//! documents it covers. Not here yet: writing a graph back (`penDocumentFromGraph`).

#![forbid(unsafe_code)]

pub mod assets;
pub mod images;
pub mod imports;
pub mod json_error;
pub mod jsonc;
pub mod library;
pub mod read;
pub mod schema;
pub mod write;

use js_value::JsValue;
use scene_graph::types::JsString;
use valibot::Issue;

pub use jsonc::strip_json_comments;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `v.summarize(issues)`: each message, with its dot path when it has one, as UTF-16 code units
/// (a path key may hold a lone surrogate).
fn summarize(issues: &[Issue]) -> Vec<u16> {
    let mut out = Vec::new();
    for (index, issue) in issues.iter().enumerate() {
        if index > 0 {
            out.extend(units("\n"));
        }
        out.extend(units(&format!("× {}", issue.message)));
        let keys: Vec<Vec<u16>> = issue
            .path
            .iter()
            .flatten()
            .map(|item| match &item.key {
                JsValue::String(key) => key.clone(),
                JsValue::Number(n) => units(&js_json::number_to_string(*n)),
                other => units(&valibot::stringify(other)),
            })
            .collect();
        if !keys.is_empty() {
            out.extend(units("\n  → at "));
            out.extend(keys.join(&u16::from(b'.')));
        }
    }
    out
}

/// How deep a document may nest: a frame in a frame is two brackets, so about 200 frames. The
/// readers and the canvas call themselves once per level.
const MAX_BRACKETS: usize = 400;

/// Whether `text` opens more brackets than [`MAX_BRACKETS`] at once, outside strings.
fn nests_too_deep(text: &[u16]) -> bool {
    let (mut depth, mut quoted, mut escaped) = (0_usize, false, false);
    for unit in text {
        match (u8::try_from(*unit), quoted) {
            _ if escaped => escaped = false,
            (Ok(b'\\'), true) => escaped = true,
            (Ok(b'"'), _) => quoted = !quoted,
            (Ok(b'{' | b'['), false) => {
                depth += 1;
                if depth > MAX_BRACKETS {
                    return true;
                }
            }
            (Ok(b'}' | b']'), false) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    false
}

/// `parsePenDocument(json)` (read.ts:103): the document, or the `Error` it throws for text that
/// is not one (`Not a .pen document: <summary>`), as UTF-16 code units: V8's message can quote
/// half of a surrogate pair.
pub fn parse_pen_document(json: &[u16]) -> Result<JsValue, JsString> {
    let text = strip_json_comments(json);
    if nests_too_deep(&text) {
        // V8's words for the same file once it is too deep for its own stack.
        return Err(JsString(units(
            "RangeError: Maximum call stack size exceeded",
        )));
    }
    let parsed = match js_json::parse(&text) {
        Some(value) => value,
        None => {
            let reason = json_error::json_parse_error(&text).unwrap_or_default();
            let mut message = units("Error: Not a .pen document: × Invalid JSON: Received \"");
            message.extend(reason);
            message.extend(units("\""));
            return Err(JsString(message));
        }
    };
    let input = js_value::from_json(&parsed).map_err(|e| JsString(units(&e)))?;
    let result = valibot::safe_parse(&schema::document(), input);
    match result.issues {
        None => Ok(result.output),
        Some(issues) => {
            let mut message = units("Error: Not a .pen document: ");
            message.extend(summarize(&issues));
            Err(JsString(message))
        }
    }
}

/// `readPenFile(path)` for a native app: the file's text read the way `File.text()` reads it
/// (UTF-8, BOM dropped, invalid sequences replaced), then `parsePenDocument`.
pub fn read_pen_file(path: &str) -> Result<JsValue, JsString> {
    let bytes =
        std::fs::read(path).map_err(|error| JsString(units(&node_fs_error(&error, path))))?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    parse_pen_document(&units(text))
}

/// Node's `readFileSync` error text for the same failure, which the recording compares.
fn node_fs_error(error: &std::io::Error, path: &str) -> String {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::NotFound => format!("Error: ENOENT: no such file or directory, open '{path}'"),
        ErrorKind::PermissionDenied => format!("Error: EACCES: permission denied, open '{path}'"),
        ErrorKind::IsADirectory => "Error: EISDIR: illegal operation on a directory, read".into(),
        _ => format!("Error: {error}"),
    }
}

/// `encode(value)` of the parity codec (`rust/parity/scene-graph/core/codec.ts`).
pub fn encode(value: &JsValue) -> String {
    let mut out = String::new();
    encode_into(value, &mut out);
    out
}

fn quoted(units: &[u16], out: &mut String) {
    let mut quoted = Vec::new();
    js_json::quote(units, &mut quoted);
    // `quote` escapes lone surrogates, so the quoted units are well-formed UTF-16.
    out.push_str(&String::from_utf16_lossy(&quoted));
}

fn number(n: f64, out: &mut String) {
    let text = if n.is_nan() {
        r#"{"$num":"NaN"}"#.to_owned()
    } else if n == f64::INFINITY {
        r#"{"$num":"Infinity"}"#.to_owned()
    } else if n == f64::NEG_INFINITY {
        r#"{"$num":"-Infinity"}"#.to_owned()
    } else if n == 0.0 && n.is_sign_negative() {
        r#"{"$num":"-0"}"#.to_owned()
    } else {
        js_json::number_to_string(n)
    };
    out.push_str(&text);
}

fn list<'a>(items: impl Iterator<Item = &'a JsValue>, out: &mut String) {
    out.push('[');
    for (at, item) in items.enumerate() {
        if at > 0 {
            out.push(',');
        }
        encode_into(item, out);
    }
    out.push(']');
}

fn bytes(kind: &str, data: &[u8], out: &mut String) {
    let list: Vec<String> = data.iter().map(u8::to_string).collect();
    out.push_str(&format!("{{\"{kind}\":[{}]}}", list.join(",")));
}

fn encode_into(value: &JsValue, out: &mut String) {
    match value {
        JsValue::Undefined => out.push_str(r#"{"$undefined":true}"#),
        JsValue::Null => out.push_str("null"),
        JsValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsValue::Number(n) => number(*n, out),
        JsValue::String(units) => quoted(units, out),
        JsValue::Array(items) => list(items.iter(), out),
        JsValue::Object(object) => {
            out.push('{');
            for (at, (key, item)) in object.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                quoted(key, out);
                out.push(':');
                encode_into(item, out);
            }
            out.push('}');
        }
        JsValue::Map(entries) => {
            out.push_str(r#"{"$map":["#);
            for (at, (key, item)) in entries.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                out.push('[');
                encode_into(key, out);
                out.push(',');
                encode_into(item, out);
                out.push(']');
            }
            out.push_str("]}");
        }
        JsValue::Set(items) => {
            out.push_str(r#"{"$set":"#);
            list(items.iter(), out);
            out.push('}');
        }
        JsValue::Bytes(data) | JsValue::Buffer(data) => bytes("$bytes", data, out),
        JsValue::BigInt(digits) => out.push_str(&format!("{{\"$bigint\":\"{digits}\"}}")),
        JsValue::Date(text) => {
            out.push_str(r#"{"$date":"#);
            quoted(&text.encode_utf16().collect::<Vec<u16>>(), out);
            out.push('}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<String, String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        parse_pen_document(&units)
            .map(|doc| encode(&doc))
            .map_err(|message| String::from_utf16_lossy(&message.0))
    }

    #[test]
    fn reads_a_document_in_schema_order() {
        assert_eq!(
            parse(r##"{"x":1,"children":[{"id":"a","type":"frame","fill":"#fff"}],"version":"2.21"}"##),
            Ok(r##"{"version":"2.21","children":[{"fill":"#fff","type":"frame","id":"a"}],"x":1}"##.into())
        );
    }

    #[test]
    fn refuses_a_document_that_would_end_the_stack() {
        let frames = |count: usize| {
            format!(
                "{{\"version\":\"2.8\",\"children\":{}[]{}}}",
                r#"[{"type":"frame","id":"a","name":"[[\"[","children":"#.repeat(count),
                "}]".repeat(count)
            )
        };
        assert!(parse(&frames(100)).is_ok());
        assert_eq!(
            parse(&frames(20_000)),
            Err("RangeError: Maximum call stack size exceeded".into())
        );
    }

    #[test]
    fn reports_json_and_schema_failures() {
        assert_eq!(
            parse("{"),
            Err("Error: Not a .pen document: × Invalid JSON: Received \"Expected property name or '}' in JSON at position 1 (line 1 column 2)\"".into())
        );
        assert_eq!(
            parse(r#"{"children":3}"#),
            Err("Error: Not a .pen document: × Invalid type: Expected Array but received 3\n  → at children".into())
        );
    }
}
