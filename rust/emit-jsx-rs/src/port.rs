//! The Rust port of the JSX node builders in `packages/emit/src/jsx.ts`.
//!
//! `printJSX` and `printModule` stay in TypeScript: they run esrap's TSX printer. The builders
//! run as plain JavaScript, so a malformed argument reaches them; the helpers here do what
//! JavaScript's `.length`, `.flatMap` and `String.prototype.repeat` do to it.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::js;

/// V8's longest string, in UTF-16 code units (`buffer.constants.MAX_STRING_LENGTH`).
const MAX_STRING_LENGTH: f64 = 536_870_888.0;

/// `/^[^"&\\\r\n]*$/`: JSX keeps an attribute string as written.
fn literal_attribute(value: &str) -> bool {
    !value.contains(['"', '&', '\\', '\r', '\n'])
}

/// `/^[^{}<>&\r\n]*$/`: JSX keeps text as written.
fn literal_text(value: &str) -> bool {
    !value.contains(['{', '}', '<', '>', '&', '\r', '\n'])
}

/// The characters JavaScript's `String.prototype.trim` removes.
fn js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

fn jsx_identifier(name: &str) -> Value {
    json!({ "type": "JSXIdentifier", "name": name })
}

fn literal_node(value: Value) -> Value {
    json!({ "type": "Literal", "value": value })
}

fn container_node(expression: Value) -> Value {
    json!({ "type": "JSXExpressionContainer", "expression": expression })
}

fn whitespace_node(value: &str) -> Value {
    json!({ "type": "JSXText", "value": value, "raw": value })
}

/// `'  '.repeat(count)`, with V8's `RangeError`s, joined after `prefix` as `prefix + …` does.
fn indent(prefix: &str, count: f64) -> Result<String, String> {
    let whole = if count.is_nan() { 0.0 } else { count.trunc() };
    if whole < 0.0 || whole.is_infinite() {
        return Err(format!(
            "RangeError: Invalid count value: {}",
            js::number_to_string(count)
        ));
    }
    if prefix.len() as f64 + 2.0 * whole > MAX_STRING_LENGTH {
        return Err("RangeError: Invalid string length".into());
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "whole is a non-negative integer below the string length limit"
    )]
    Ok(format!("{prefix}{}", "  ".repeat(whole as usize)))
}

/// What `value.length` reads, as a number, or `None` for `undefined`.
fn length(value: &Value) -> Result<Option<f64>, String> {
    #[expect(clippy::cast_precision_loss, reason = "lengths stay far below 2^53")]
    Ok(match value {
        Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'length')".into());
        }
        _ if js::is_undefined(value) => {
            return Err("TypeError: Cannot read properties of undefined (reading 'length')".into());
        }
        Value::Array(items) => Some(items.len() as f64),
        Value::String(s) => Some(s.encode_utf16().count() as f64),
        Value::Object(o) if !o.keys().any(|k| k.starts_with('$')) => {
            o.get("length").and_then(js::as_number)
        }
        _ => js::string_units(value).map(|u| u.len() as f64),
    })
}

/// `indented(children, depth)`: children on their own lines.
fn indented(children: &Value, depth: f64) -> Result<Value, String> {
    let inner = indent("\n", depth + 1.0)?;
    let Value::Array(items) = children else {
        return Err(
            "TypeError: children.flatMap is not a function or its return value is not iterable"
                .into(),
        );
    };
    let mut out = Vec::with_capacity(items.len() * 2 + 1);
    for child in items {
        out.push(whitespace_node(&inner));
        out.push(child.clone());
    }
    out.push(whitespace_node(&indent("\n", depth)?));
    Ok(Value::Array(out))
}

fn tag_name(tag: &str) -> Value {
    let mut parts = tag.split('.');
    let first = parts.next().unwrap_or(tag);
    parts.fold(jsx_identifier(first), |object, property| {
        json!({ "type": "JSXMemberExpression", "object": object, "property": jsx_identifier(property) })
    })
}

/// Port of `identifier` (`packages/emit/src/jsx.ts:15`).
pub fn identifier(name: String) -> Result<serde_json::Value, String> {
    Ok(jsx_identifier(&name))
}

/// Port of `literal` (`packages/emit/src/jsx.ts:26`).
pub fn literal(value: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(literal_node(value))
}

/// Port of `container` (`packages/emit/src/jsx.ts:31`).
pub fn container(expression: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(container_node(expression))
}

/// Port of `whitespace` (`packages/emit/src/jsx.ts:37`).
pub fn whitespace(value: String) -> Result<serde_json::Value, String> {
    Ok(whitespace_node(&value))
}

/// Port of `stringValue` (`packages/emit/src/jsx.ts:40`).
pub fn string_value(value: String) -> Result<serde_json::Value, String> {
    let plain = literal_attribute(&value);
    let node = literal_node(Value::String(value));
    Ok(if plain { node } else { container_node(node) })
}

/// Port of `spread` (`packages/emit/src/jsx.ts:44`).
pub fn spread(argument: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "JSXSpreadAttribute", "argument": argument }))
}

/// Port of `attribute` (`packages/emit/src/jsx.ts:51`).
pub fn attribute(
    name: String,
    value: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let attribute_name = match name.find(':') {
        Some(colon) if colon > 0 => json!({
            "type": "JSXNamespacedName",
            "namespace": jsx_identifier(&name[..colon]),
            "name": jsx_identifier(&name[colon + 1..])
        }),
        _ => jsx_identifier(&name),
    };
    Ok(json!({ "type": "JSXAttribute", "name": attribute_name, "value": value }))
}

/// Port of `text` (`packages/emit/src/jsx.ts:65`).
pub fn text(value: String) -> Result<serde_json::Value, String> {
    let plain = literal_text(&value)
        && !value.starts_with(js_whitespace)
        && !value.ends_with(js_whitespace)
        && !value.is_empty();
    Ok(if plain {
        whitespace_node(&value)
    } else {
        container_node(literal_node(Value::String(value)))
    })
}

/// Port of `inlineText` (`packages/emit/src/jsx.ts:74`).
pub fn inline_text(value: String) -> Result<serde_json::Value, String> {
    Ok(if literal_text(&value) && !value.is_empty() {
        whitespace_node(&value)
    } else {
        container_node(literal_node(Value::String(value)))
    })
}

/// Port of `element` (`packages/emit/src/jsx.ts:92`).
pub fn element(
    tag: String,
    attributes: serde_json::Value,
    children: serde_json::Value,
    depth: f64,
    inline: Option<bool>,
) -> Result<serde_json::Value, String> {
    let name = tag_name(&tag);
    let content = if inline.unwrap_or(false) || length(&children)? == Some(0.0) {
        children
    } else {
        indented(&children, depth)?
    };
    let size = length(&content)?;
    let filled = size.is_some_and(|n| n > 0.0);
    Ok(json!({
        "type": "JSXElement",
        "openingElement": {
            "type": "JSXOpeningElement",
            "name": name,
            "attributes": attributes,
            "selfClosing": size == Some(0.0)
        },
        "closingElement": if filled { json!({ "type": "JSXClosingElement", "name": name }) } else { Value::Null },
        "children": content
    }))
}

/// Port of `fragment` (`packages/emit/src/jsx.ts:115`).
pub fn fragment(children: serde_json::Value, depth: f64) -> Result<serde_json::Value, String> {
    let children = if length(&children)? == Some(0.0) {
        json!([])
    } else {
        indented(&children, depth)?
    };
    Ok(json!({
        "type": "JSXFragment",
        "openingFragment": { "type": "JSXOpeningFragment" },
        "closingFragment": { "type": "JSXClosingFragment" },
        "children": children
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_rejects_negative_and_infinite_counts() {
        assert_eq!(indent("\n", 2.0).unwrap(), "\n    ");
        assert_eq!(indent("\n", -0.5).unwrap(), "\n");
        assert_eq!(indent("\n", f64::NAN).unwrap(), "\n");
        assert!(indent("\n", -1.5).unwrap_err().ends_with("-1.5"));
        assert!(
            indent("\n", 1e300)
                .unwrap_err()
                .ends_with("Invalid string length")
        );
    }

    #[test]
    fn text_trims_as_javascript_does() {
        assert_eq!(text("a".into()).unwrap()["type"], "JSXText");
        assert_eq!(text(" a".into()).unwrap()["type"], "JSXExpressionContainer");
        assert_eq!(text("a\u{85}".into()).unwrap()["type"], "JSXText");
        assert_eq!(
            text("\u{feff}a".into()).unwrap()["type"],
            "JSXExpressionContainer"
        );
    }

    #[test]
    fn dotted_tags_become_member_expressions() {
        let node = element("A.B".into(), json!([]), json!([]), 0.0, None).unwrap();
        assert_eq!(
            node["openingElement"]["name"]["type"],
            "JSXMemberExpression"
        );
        assert_eq!(node["closingElement"], Value::Null);
    }
}
