//! JS value semantics for arguments that crossed as JSON: property reads, `ToNumber`,
//! truthiness, iteration and `Math.min`/`Math.max`.

use serde_json::Value;

use crate::js;

/// JS `String(value)`.
pub fn to_text(value: &Value) -> String {
    if js::is_undefined(value) {
        return "undefined".into();
    }
    if let Some(n) = js::as_number(value) {
        return js::number_to_string(n);
    }
    if let Some(units) = js::string_units(value) {
        return String::from_utf16_lossy(&units);
    }
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_null() || js::is_undefined(item) {
                    String::new()
                } else {
                    to_text(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => "[object Object]".into(),
    }
}

/// JS `ToNumber`.
pub fn num(value: &Value) -> f64 {
    if js::is_undefined(value) {
        return f64::NAN;
    }
    if let Some(n) = js::as_number(value) {
        return n;
    }
    match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(text) => {
            let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}');
            if text.is_empty() {
                0.0
            } else if text
                .bytes()
                .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b))
            {
                text.parse().unwrap_or(f64::NAN)
            } else {
                match text {
                    "Infinity" | "+Infinity" => f64::INFINITY,
                    "-Infinity" => f64::NEG_INFINITY,
                    _ => f64::NAN,
                }
            }
        }
        _ if js::string_units(value).is_some() => f64::NAN,
        _ => num(&Value::String(to_text(value))),
    }
}

pub fn is_nullish(value: &Value) -> bool {
    value.is_null() || js::is_undefined(value)
}

pub fn is_plain_object(value: &Value) -> bool {
    value.is_object()
        && js::as_number(value).is_none()
        && js::string_units(value).is_none()
        && !js::is_undefined(value)
}

/// `value[key]`, throwing as JS does on null and undefined.
pub fn get(value: &Value, key: &str) -> Result<Value, String> {
    if is_nullish(value) {
        let what = if value.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    Ok(if is_plain_object(value) {
        value.get(key).cloned().unwrap_or_else(js::undefined)
    } else if let Value::Array(items) = value {
        if key == "length" {
            return Ok(js::number(items.len() as f64));
        }
        index_key(key)
            .and_then(|i| items.get(i).cloned())
            .unwrap_or_else(js::undefined)
    } else if let Some(units) = js::string_units(value) {
        if key == "length" {
            js::number(units.len() as f64)
        } else {
            index_key(key)
                .and_then(|i| units.get(i).map(|u| js::utf16_string(&[*u])))
                .unwrap_or_else(js::undefined)
        }
    } else {
        js::undefined()
    })
}

/// A canonical array index key (`"0"`, `"12"`, not `"01"`).
fn index_key(key: &str) -> Option<usize> {
    let i = key.parse::<usize>().ok()?;
    (i.to_string() == key).then_some(i)
}

/// `value[key]` for a key that is itself a JS value.
pub fn get_by(value: &Value, key: &Value) -> Result<Value, String> {
    get(value, &to_text(key))
}

pub fn truthy(value: &Value) -> bool {
    if js::is_undefined(value) {
        return false;
    }
    if let Some(n) = js::as_number(value) {
        return n != 0.0 && !n.is_nan();
    }
    if let Some(units) = js::string_units(value) {
        return !units.is_empty();
    }
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        _ => true,
    }
}

/// The items `for (const item of value)` visits, or `None` when the value is not iterable.
pub fn iterate(value: &Value) -> Option<Vec<Value>> {
    if let Some(units) = js::string_units(value) {
        let mut out = Vec::new();
        let mut i = 0;
        while i < units.len() {
            let pair = (0xD800..0xDC00).contains(&units[i])
                && units
                    .get(i + 1)
                    .is_some_and(|u| (0xDC00..0xE000).contains(u));
            let len = if pair { 2 } else { 1 };
            out.push(js::utf16_string(&units[i..i + len]));
            i += len;
        }
        return Some(out);
    }
    match value {
        Value::Array(items) => Some(items.clone()),
        _ => None,
    }
}

/// An array a method such as `map` or `some` is called on.
pub fn array_for<'a>(value: &'a Value, method: &str) -> Result<&'a [Value], String> {
    if is_nullish(value) {
        get(value, method)?;
    }
    match value {
        Value::Array(items) => Ok(items),
        _ => Err(format!("TypeError: value.{method} is not a function")),
    }
}

/// JS strict equality for values that crossed as JSON (objects are never equal here).
pub fn strict_equals(a: &Value, b: &Value) -> bool {
    if let (Some(x), Some(y)) = (js::as_number(a), js::as_number(b)) {
        return x == y;
    }
    if let (Some(x), Some(y)) = (js::string_units(a), js::string_units(b)) {
        return x == y;
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        _ => js::is_undefined(a) && js::is_undefined(b),
    }
}

/// SameValueZero, as `Set` and `Map` compare keys.
pub fn same_value_zero(a: &Value, b: &Value) -> bool {
    match (js::as_number(a), js::as_number(b)) {
        (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
        _ => strict_equals(a, b),
    }
}

/// `Math.max(a, b)`.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}

/// `Math.min(a, b)`.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}
