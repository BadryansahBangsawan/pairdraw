//! What JavaScript does with an argument of any shape: property reads, `ToNumber`, `String()`,
//! truthiness, strict equality and iteration, on the structured values the bindings pass.

use serde_json::{Map, Value};

use crate::js;

pub type Res<T> = Result<T, String>;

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

fn reading(v: Option<&Value>, key: &str) -> String {
    let name = if v.is_none() { "undefined" } else { "null" };
    format!("TypeError: Cannot read properties of {name} (reading '{key}')")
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

/// `v[key]`: a `TypeError` on `null` and `undefined`. Arrays, strings and typed arrays answer
/// their indexes and `length`; plain objects their own keys.
pub fn prop(v: Option<&Value>, key: &str) -> Res<Option<Value>> {
    let index = |len: usize| {
        key.parse::<usize>()
            .ok()
            .filter(|i| i.to_string() == key && *i < len)
    };
    Ok(match v {
        None | Some(Value::Null) => return Err(reading(v, key)),
        Some(Value::Array(items)) if key == "length" => Some(js::number(items.len() as f64)),
        Some(Value::Array(items)) => index(items.len()).and_then(|i| defined(&items[i]).cloned()),
        Some(Value::String(s)) => {
            let units: Vec<u16> = s.encode_utf16().collect();
            if key == "length" {
                Some(js::number(units.len() as f64))
            } else {
                index(units.len()).map(|i| js::utf16_string(&units[i..=i]))
            }
        }
        Some(v @ Value::Object(o)) => match marker(o) {
            None => o.get(key).and_then(defined).cloned(),
            Some(("$object", inner)) => inner.get(key).and_then(defined).cloned(),
            Some(("$bytes" | "$buffer", _)) => {
                let b = bytes(v).unwrap_or_default();
                if key == "length" {
                    Some(js::number(b.len() as f64))
                } else {
                    index(b.len()).map(|i| js::number(f64::from(b[i])))
                }
            }
            Some(_) => None,
        },
        Some(_) => None,
    })
}

pub fn number_of(v: &Value) -> Option<f64> {
    js::as_number(v)
}

pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(v) => match number_of(v) {
            Some(n) => n != 0.0 && !n.is_nan(),
            None => !matches!(v.as_object().and_then(marker), Some(("$bigint", b)) if b == "0"),
        },
    }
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

/// `a === b` for values that arrived separately: objects are never the same one.
pub fn strict_equals(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) | (Some(Value::Null), Some(Value::Null)) => true,
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        (Some(x), Some(y)) => match (number_of(x), number_of(y)) {
            (Some(x), Some(y)) => x == y,
            _ => match (
                x.as_object().and_then(marker),
                y.as_object().and_then(marker),
            ) {
                (Some(("$bigint", x)), Some(("$bigint", y))) => x == y,
                _ => false,
            },
        },
        _ => false,
    }
}
