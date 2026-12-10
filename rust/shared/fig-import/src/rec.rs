//! Reads of a `.fig` record as JavaScript reads it: `nc.key`, `nc.key ?? d` and `nc.a?.b`, over
//! marker JSON where `{"$undefined":true}` stands for `undefined`.

use serde_json::{Map, Value};

use crate::js;

pub type Res<T> = Result<T, String>;

/// `v.key`; `None` when `v` is not an object, or the key is absent or `undefined`.
pub fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(o) => o.get(key).filter(|x| !js::is_undefined(x)),
        _ => None,
    }
}

/// `v.key` where `null` counts as missing, as `??` and `?.` see it.
pub fn gn<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    get(v, key).filter(|x| !x.is_null())
}

/// `v?.a?.b?.c`: `None` at the first nullish step.
pub fn chain<'a>(v: Option<&'a Value>, keys: &[&str]) -> Option<&'a Value> {
    let mut cur = v.filter(|x| !x.is_null() && !js::is_undefined(x))?;
    for key in keys {
        cur = gn(cur, key)?;
    }
    Some(cur)
}

/// `typeof v === 'number'`.
pub fn num(v: &Value) -> Option<f64> {
    js::as_number(v)
}

pub fn text(v: &Value) -> Option<&str> {
    v.as_str()
}

/// A JS number as a value.
pub fn n(x: f64) -> Value {
    js::number(x)
}

/// `Array.isArray(v) ? v : []`.
pub fn list(v: Option<&Value>) -> &[Value] {
    v.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// `Number.isFinite(v)` of a possibly missing value.
pub fn finite(v: Option<&Value>) -> bool {
    v.and_then(num).is_some_and(f64::is_finite)
}

/// JavaScript's truthiness of a value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(x) => x.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::Object(_) if js::is_undefined(v) => false,
        Value::Object(_) => match js::as_number(v) {
            Some(f) => f != 0.0 && !f.is_nan(),
            None => true,
        },
        Value::Array(_) => true,
    }
}

/// `a === b` for the scalar values a record holds.
pub fn strict_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Null, Value::Null) => true,
        _ => match (js::as_number(a), js::as_number(b)) {
            (Some(x), Some(y)) => x == y,
            _ => js::is_undefined(a) && js::is_undefined(b),
        },
    }
}

/// An object with its keys in V8's order: array-index keys ascending first, then the rest in
/// insertion order.
pub fn js_key_order(map: Map<String, Value>) -> Map<String, Value> {
    let is_index = |k: &str| {
        k.parse::<u32>().is_ok_and(|i| i != u32::MAX) && (k == "0" || !k.starts_with('0'))
    };
    if !map.keys().any(|k| is_index(k)) {
        return map;
    }
    let mut indexed: Vec<(u32, String, Value)> = Vec::new();
    let mut rest = Vec::new();
    for (k, v) in map {
        match k.parse::<u32>() {
            Ok(i) if is_index(&k) => indexed.push((i, k, v)),
            _ => rest.push((k, v)),
        }
    }
    indexed.sort_by_key(|(i, _, _)| *i);
    let mut out = Map::new();
    for (_, k, v) in indexed {
        out.insert(k, v);
    }
    for (k, v) in rest {
        out.insert(k, v);
    }
    out
}

/// `Math.min`/`Math.max` over numbers where any NaN gives NaN.
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}

/// es-toolkit `clamp(value, min, max)`.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    js_min(js_max(value, min), max)
}

/// The bytes of a `Uint8Array` marker.
pub fn bytes_of(v: &Value) -> Option<Vec<u8>> {
    let items = v.as_object()?.get("$bytes")?.as_array()?;
    items
        .iter()
        .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()))
        .collect()
}

/// A thrown error as the script runner prints it: `Name: message`, `Error` when none is named.
pub fn thrown(message: String) -> String {
    let named = message.split_once(": ").is_some_and(|(name, _)| {
        !name.is_empty()
            && name.bytes().all(|b| b.is_ascii_alphanumeric())
            && name.ends_with("Error")
    });
    if named || message.starts_with("InvalidField: ") || message.starts_with("InvalidOp: ") {
        message
    } else {
        format!("Error: {message}")
    }
}
