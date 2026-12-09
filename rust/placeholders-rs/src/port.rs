//! The Rust port of `packages/pen/src/placeholders.ts`.
//!
//! Both functions run as plain JavaScript on whatever node they get, so the port reads
//! properties, `??`, truthiness and `> 0` the way JavaScript does on a structured argument with the
//! bridge's markers. `applyPlaceholderLook` stays in TypeScript: it changes a scene node.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

use crate::js;

/// `pen[key]`, or `None` for `undefined`. Reading a property of `undefined` or `null` throws.
fn property<'a>(pen: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    if pen.is_null() || js::is_undefined(pen) {
        let what = if pen.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    Ok(match pen {
        Value::Object(o) if js::as_number(pen).is_none() => {
            o.get(key).filter(|v| !js::is_undefined(v))
        }
        _ => None,
    })
}

/// `value.length`.
fn length(value: &Value) -> Result<Option<Value>, String> {
    Ok(match value {
        Value::String(s) => Some(Value::from(s.encode_utf16().count())),
        Value::Array(items) => Some(Value::from(items.len())),
        _ => property(value, "length")?.cloned(),
    })
}

/// `a ?? b`.
fn coalesce<'a>(a: Option<&'a Value>, b: Option<&'a Value>) -> Option<&'a Value> {
    a.filter(|v| !v.is_null()).or(b)
}

/// JavaScript truthiness.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(v @ (Value::Number(_) | Value::Object(_))) => match js::as_number(v) {
            Some(n) => n != 0.0 && !n.is_nan(),
            None => !js::is_undefined(v),
        },
        Some(Value::Array(_)) => true,
    }
}

/// `value > 0`, after JavaScript's `ToNumber` of a primitive or an array.
fn above_zero(value: &Value) -> bool {
    let n = match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(s) => js_number(s),
        Value::Array(items) => match items.as_slice() {
            [] => 0.0,
            [Value::String(s)] => js_number(s),
            [one] => js::as_number(one).unwrap_or(f64::NAN),
            _ => f64::NAN,
        },
        Value::Number(_) | Value::Object(_) => js::as_number(value).unwrap_or(f64::NAN),
    };
    n > 0.0
}

/// `Number(text)` for the decimal strings a length can hold; anything else is NaN.
fn js_number(text: &str) -> f64 {
    let s = text.trim();
    if s.is_empty() {
        return 0.0;
    }
    let plain = s
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'));
    if plain {
        s.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

fn is_type(pen: &Value, name: &str) -> Result<bool, String> {
    Ok(matches!(property(pen, "type")?, Some(Value::String(t)) if t == name))
}

/// `unresolvedRef` (`packages/pen/src/plugin-data.ts`).
fn unresolved_ref(pen: &Value) -> Result<Option<&str>, String> {
    Ok(match property(pen, "unresolvedRef")? {
        Some(Value::String(s)) => Some(s),
        _ => None,
    })
}

/// Port of `isPlaceholder` (`packages/pen/src/placeholders.ts:24`).
pub fn is_placeholder(pen: serde_json::Value) -> Result<bool, String> {
    Ok(is_type(&pen, "script")? || is_type(&pen, "browser")? || unresolved_ref(&pen)?.is_some())
}

/// `labelText`: what a placeholder stands for, as any value its fields hold.
fn label_text(pen: &Value) -> Result<Option<Value>, String> {
    if let Some(missing) = unresolved_ref(pen)? {
        if !missing.is_empty() {
            return Ok(Some(Value::from(missing)));
        }
        let name = property(pen, "name")?.filter(|v| !v.is_null());
        return Ok(Some(name.cloned().unwrap_or_else(|| Value::from("ref"))));
    }
    for (kind, field) in [("script", "scriptUri"), ("browser", "url")] {
        if is_type(pen, kind)? && truthy(property(pen, field)?) {
            return Ok(property(pen, field)?.cloned());
        }
    }
    Ok(coalesce(property(pen, "name")?, property(pen, "type")?).cloned())
}

/// Port of `placeholderLabel` (`packages/pen/src/placeholders.ts:72`).
pub fn placeholder_label(
    pen: serde_json::Value,
    node_id: String,
) -> Result<Option<serde_json::Value>, String> {
    if !is_placeholder(pen.clone())? {
        return Ok(None);
    }
    let children = property(&pen, "children")?.filter(|v| !v.is_null());
    let count = match children {
        Some(children) => length(children)?,
        None => None,
    };
    if count
        .as_ref()
        .filter(|v| !v.is_null())
        .is_some_and(above_zero)
    {
        return Ok(None);
    }
    let text = label_text(&pen)?.unwrap_or_else(js::undefined);
    let mut label = Map::new();
    label.insert("id".into(), Value::from(format!("{node_id}#label")));
    label.insert("type".into(), Value::from("text"));
    label.insert("name".into(), text.clone());
    label.insert("content".into(), text);
    label.insert("fontSize".into(), Value::from(12));
    label.insert("fill".into(), Value::from("#737373"));
    label.insert("x".into(), Value::from(8));
    label.insert("y".into(), Value::from(8));
    label.insert("generated".into(), Value::from("placeholder"));
    Ok(Some(Value::Object(label)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn placeholders_and_labels() {
        assert_eq!(is_placeholder(json!({ "type": "script" })), Ok(true));
        assert_eq!(is_placeholder(json!({ "type": "frame" })), Ok(false));
        assert_eq!(is_placeholder(json!({ "unresolvedRef": "" })), Ok(true));
        assert!(is_placeholder(Value::Null).is_err());
        let label = placeholder_label(json!({ "type": "browser", "url": "https://x" }), "n".into());
        assert_eq!(
            label.map(|l| l.map(|l| l["content"].clone())),
            Ok(Some(json!("https://x")))
        );
        let none = placeholder_label(json!({ "type": "script", "children": [{}] }), "n".into());
        assert_eq!(none, Ok(None));
    }
}
