//! `export/value.ts`: a prop as a JSX attribute (`propAttribute`), through the emit builders.
//!
//! A `HelperCall` is the tagged object `{"$helper", "args"}` and a `Reference` is
//! `{"$ref", "member"?}`, as the parity driver writes them.

use emit::{estree as es, jsx};
use js_value::{JsValue, ops};
use serde_json::{Value, json};

/// A string value as the text the printer takes; a lone surrogate has no spelling here.
fn text_of(units: &[u16]) -> Result<String, String> {
    String::from_utf16(units).map_err(|_| "Unported: a lone surrogate in a JSX string".to_owned())
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

/// `valueSyntax(value)`.
///
/// # Errors
/// A non-finite number, or a string with a lone surrogate.
pub fn value_syntax(value: &JsValue) -> Result<Value, String> {
    match value {
        JsValue::Null => Ok(json!({ "type": "Literal", "value": null })),
        JsValue::Array(items) => {
            let nodes = items
                .iter()
                .map(value_syntax)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(es::array(Value::Array(nodes)))
        }
        JsValue::Object(object) => {
            if let Some(JsValue::String(helper)) = object.get("$helper") {
                let args = match object.get("args") {
                    Some(JsValue::Array(args)) => args
                        .iter()
                        .map(value_syntax)
                        .collect::<Result<Vec<_>, _>>()?,
                    _ => Vec::new(),
                };
                return Ok(es::call(text_of(helper)?, Value::Array(args)));
            }
            if let Some(JsValue::String(name)) = object.get("$ref") {
                let identifier = es::identifier(&text_of(name)?);
                return Ok(match member(value, "member") {
                    Some(JsValue::String(key)) => es::member(identifier, text_of(key)?),
                    _ => identifier,
                });
            }
            let mut entries = Vec::new();
            for (key, item) in object.iter() {
                if matches!(item, JsValue::Undefined) {
                    continue;
                }
                entries.push(json!([text_of(key)?, value_syntax(item)?]));
            }
            es::object(&Value::Array(entries))
        }
        JsValue::Number(x) => Ok(jsx::literal(emit::js::number(*x))),
        JsValue::Bool(b) => Ok(jsx::literal(Value::Bool(*b))),
        JsValue::String(units) => Ok(jsx::literal(Value::String(text_of(units)?))),
        JsValue::Undefined => Ok(jsx::literal(emit::js::undefined())),
        other => Err(format!(
            "TypeError: Cannot write a {} value as JSX",
            ops::type_of(other)
        )),
    }
}

/// `propAttribute([name, value])`.
///
/// # Errors
/// A value `valueSyntax` cannot write.
pub fn prop_attribute(entry: &JsValue) -> Result<Value, String> {
    let JsValue::Array(parts) = entry else {
        return Err("TypeError: prop is not iterable".to_owned());
    };
    let name = match parts.first() {
        Some(JsValue::String(units)) => text_of(units)?,
        _ => String::new(),
    };
    let value = parts.get(1).cloned().unwrap_or(JsValue::Undefined);
    let node = match &value {
        JsValue::Bool(true) => None,
        JsValue::String(units) => Some(jsx::string_value(text_of(units)?)),
        other => Some(jsx::container(value_syntax(other)?)),
    };
    Ok(jsx::attribute(&name, node))
}
