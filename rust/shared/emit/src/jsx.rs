//! The JSX node builders of `packages/emit/src/jsx.ts`.
//!
//! `printJSX` and `printModule` run `rust/shared/esrap`'s TSX printer; the builders do what
//! JavaScript's `.length`, `.flatMap` and `String.prototype.repeat` do to a malformed argument.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::js;

/// V8's longest string, in UTF-16 code units (`buffer.constants.MAX_STRING_LENGTH`).
const MAX_STRING_LENGTH: f64 = 536_870_888.0;

/// `/^[^"&\\\r\n]*$/`: JSX keeps an attribute string as written.
pub fn literal_attribute(value: &str) -> bool {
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

/// `identifier` (`jsx.ts:15`).
pub fn identifier(name: &str) -> Value {
    json!({ "type": "JSXIdentifier", "name": name })
}

/// `literal` (`jsx.ts:26`).
pub fn literal(value: Value) -> Value {
    json!({ "type": "Literal", "value": value })
}

/// `container` (`jsx.ts:31`).
pub fn container(expression: Value) -> Value {
    json!({ "type": "JSXExpressionContainer", "expression": expression })
}

/// `whitespace` (`jsx.ts:37`): text kept as written.
pub fn whitespace(value: &str) -> Value {
    json!({ "type": "JSXText", "value": value, "raw": value })
}

/// `'  '.repeat(count)`, with V8's `RangeError`s, joined after `prefix` as `prefix + …` does.
pub fn indent(prefix: &str, count: f64) -> Result<String, String> {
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
        out.push(whitespace(&inner));
        out.push(child.clone());
    }
    out.push(whitespace(&indent("\n", depth)?));
    Ok(Value::Array(out))
}

fn tag_name(tag: &str) -> Value {
    let mut parts = tag.split('.');
    let first = parts.next().unwrap_or(tag);
    parts.fold(identifier(first), |object, property| {
        json!({ "type": "JSXMemberExpression", "object": object, "property": identifier(property) })
    })
}

/// `stringValue` (`jsx.ts:40`): an attribute string, in braces when JSX cannot write it as is.
pub fn string_value(value: String) -> Value {
    let plain = literal_attribute(&value);
    let node = literal(Value::String(value));
    if plain { node } else { container(node) }
}

/// `spread` (`jsx.ts:44`).
pub fn spread(argument: Value) -> Value {
    json!({ "type": "JSXSpreadAttribute", "argument": argument })
}

/// `attribute` (`jsx.ts:51`): `a:b` names a namespaced attribute.
pub fn attribute(name: &str, value: Option<Value>) -> Value {
    let attribute_name = match name.find(':') {
        Some(colon) if colon > 0 => json!({
            "type": "JSXNamespacedName",
            "namespace": identifier(&name[..colon]),
            "name": identifier(&name[colon + 1..])
        }),
        _ => identifier(name),
    };
    json!({ "type": "JSXAttribute", "name": attribute_name, "value": value })
}

/// `text` (`jsx.ts:65`): text between tags, in braces when JSX would change it.
pub fn text(value: String) -> Value {
    let plain = literal_text(&value)
        && !value.starts_with(js_whitespace)
        && !value.ends_with(js_whitespace)
        && !value.is_empty();
    if plain {
        whitespace(&value)
    } else {
        container(literal(Value::String(value)))
    }
}

/// `inlineText` (`jsx.ts:74`).
pub fn inline_text(value: String) -> Value {
    if literal_text(&value) && !value.is_empty() {
        whitespace(&value)
    } else {
        container(literal(Value::String(value)))
    }
}

/// `element` (`jsx.ts:92`): children on their own lines at `depth`, unless `inline`.
pub fn element(
    tag: &str,
    attributes: Value,
    children: Value,
    depth: f64,
    inline: Option<bool>,
) -> Result<Value, String> {
    let name = tag_name(tag);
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

/// `fragment` (`jsx.ts:115`).
pub fn fragment(children: Value, depth: f64) -> Result<Value, String> {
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

/// `withoutRawStrings` (`jsx.ts`): a copy without strings' source spelling, so the printer
/// quotes every string the same way.
pub fn without_raw_strings(node: &Value) -> Value {
    let mut copy = match node.as_object() {
        Some(object) => object.clone(),
        None => return node.clone(),
    };
    if copy.get("type").and_then(Value::as_str) == Some("Literal")
        && copy.get("value").is_some_and(Value::is_string)
    {
        copy.remove("raw");
    }
    for (_, value) in copy.iter_mut() {
        if let Value::Array(items) = value {
            for item in items.iter_mut() {
                if crate::estree::is_node(item) {
                    *item = without_raw_strings(item);
                }
            }
        } else if crate::estree::is_node(value) {
            *value = without_raw_strings(value);
        }
    }
    Value::Object(copy)
}

/// `printJSX` (`jsx.ts:printJSX`): esrap's TSX printer with double quotes and two-space indent.
pub fn print_jsx(node: &Value) -> Result<String, String> {
    esrap::print(node, esrap::Language::Tsx, &jsx_options())
}

/// `printModule` (`jsx.ts:printModule`): the TSX printer over a copy without raw strings.
pub fn print_module(program: &Value) -> Result<String, String> {
    esrap::print(
        &without_raw_strings(program),
        esrap::Language::Tsx,
        &jsx_options(),
    )
}

fn jsx_options() -> esrap::Options {
    esrap::Options {
        indent: "  ".into(),
        quotes: esrap::Quotes::Double,
    }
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
        assert_eq!(text("a".into())["type"], "JSXText");
        assert_eq!(text(" a".into())["type"], "JSXExpressionContainer");
        assert_eq!(text("a\u{85}".into())["type"], "JSXText");
        assert_eq!(text("\u{feff}a".into())["type"], "JSXExpressionContainer");
        assert_eq!(inline_text(String::new())["type"], "JSXExpressionContainer");
    }

    #[test]
    fn dotted_tags_become_member_expressions() {
        let node = element("A.B", json!([]), json!([]), 0.0, None).unwrap();
        assert_eq!(
            node["openingElement"]["name"]["type"],
            "JSXMemberExpression"
        );
        assert_eq!(node["closingElement"], Value::Null);
    }

    #[test]
    fn attributes_split_namespaces_and_quote_strings() {
        let node = attribute("x:y", None);
        assert_eq!(node["name"]["type"], "JSXNamespacedName");
        assert_eq!(attribute(":y", None)["name"]["name"], ":y");
        assert_eq!(
            string_value("a\"b".into())["type"],
            "JSXExpressionContainer"
        );
        assert_eq!(string_value("ab".into())["type"], "Literal");
    }

    #[test]
    fn children_go_on_their_own_lines() {
        let node = fragment(json!([1]), 1.0).unwrap();
        assert_eq!(node["children"][0]["value"], "\n    ");
        assert_eq!(node["children"][2]["value"], "\n  ");
        assert!(element("a", json!([]), json!(null), 0.0, None).is_err());
    }
}
