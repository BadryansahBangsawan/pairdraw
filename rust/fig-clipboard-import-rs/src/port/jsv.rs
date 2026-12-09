//! What JavaScript does with an argument of any shape: property reads, `ToNumber`, `String()`,
//! truthiness, strict equality and iteration, on the structured values the bindings pass.

use serde_json::{Map, Value};

use crate::js;

pub fn marker(o: &Map<String, Value>) -> Option<(&str, &Value)> {
    if o.len() != 1 {
        return None;
    }
    let (key, value) = o.iter().next()?;
    key.starts_with('$').then_some((key.as_str(), value))
}

/// The value with `undefined` read as absent.
pub fn defined(v: &Value) -> Option<&Value> {
    (!js::is_undefined(v)).then_some(v)
}

/// The bytes of a `Uint8Array` or Node `Buffer`.
pub fn bytes(v: &Value) -> Option<Vec<u8>> {
    let (k, items) = v.as_object().and_then(marker)?;
    if k != "$bytes" && k != "$buffer" {
        return None;
    }
    items
        .as_array()?
        .iter()
        .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()))
        .collect()
}

pub fn number_of(v: &Value) -> Option<f64> {
    js::as_number(v)
}

/// `String(v)`, which `Array.prototype.join` and property keys use too.
pub fn to_js_string(v: Option<&Value>) -> String {
    let Some(v) = v else {
        return "undefined".into();
    };
    if let Some(n) = number_of(v) {
        return js::number_to_string(n);
    }
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(items) => join(items, ","),
        Value::Object(o) => match marker(o) {
            Some(("$bigint", b)) => b.as_str().unwrap_or_default().to_owned(),
            Some(("$bytes" | "$buffer", _)) => {
                let b = bytes(v).unwrap_or_default();
                b.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
            }
            Some(("$map", _)) => "[object Map]".into(),
            Some(("$set", _)) => "[object Set]".into(),
            _ => "[object Object]".into(),
        },
        Value::Number(_) => String::new(),
    }
}

/// `items.join(separator)`: `null` and `undefined` join as empty text.
pub fn join(items: &[Value], separator: &str) -> String {
    items
        .iter()
        .map(|item| match defined(item) {
            None | Some(Value::Null) => String::new(),
            item => to_js_string(item),
        })
        .collect::<Vec<_>>()
        .join(separator)
}
