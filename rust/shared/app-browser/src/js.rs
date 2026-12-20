//! The JavaScript value rules the browser logic relies on: UTF-16 lengths and slices,
//! `\s` and `trim`, and `JSON.parse` as V8 runs it.

use js_json::Json;
use serde_json::{Map, Number, Value};

/// `str.length` in UTF-16 code units.
pub fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text.slice(0, limit)` in UTF-16 code units. A cut through a surrogate pair cannot live in a
/// Rust `String`; the pair is replaced by U+FFFD as UTF-16 decoding would.
pub fn utf16_slice(text: &str, limit: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(limit).collect();
    String::from_utf16_lossy(&units)
}

/// `\s` as ECMAScript defines it (white space and line terminators, `\u{FEFF}` included and
/// U+0085 excluded).
pub fn is_js_space(c: char) -> bool {
    c == '\u{FEFF}' || (c != '\u{0085}' && c.is_whitespace())
}

/// `String.prototype.trim`.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_space)
}

/// `text.replace(/\s+/g, ' ')` after `trim`, used to flatten page text.
pub fn collapse_space(text: &str) -> String {
    let mut out = String::new();
    let mut in_space = false;
    for c in text.chars() {
        if is_js_space(c) {
            if !in_space {
                out.push(' ');
                in_space = true;
            }
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out.trim_matches(is_js_space).to_owned()
}

/// `JSON.parse(text)` with V8's number, key order and escape rules, as a plain JSON value.
/// Non-finite numbers (which JSON text can produce, such as `1e400`) become `null`, as
/// `JSON.stringify` writes them.
pub fn parse_json(text: &str) -> Option<Value> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let json = js_json::parse(&units)?;
    Some(from_json(&json))
}

/// A [`Json`] as a plain JSON value.
pub fn from_json(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Num(n) => number_json(*n),
        Json::Str(s) => Value::String(String::from_utf16_lossy(s)),
        Json::Arr(items) => Value::Array(items.iter().map(from_json).collect()),
        Json::Obj(entries) => {
            let mut map = Map::new();
            for (key, value) in entries {
                map.insert(String::from_utf16_lossy(key), from_json(value));
            }
            Value::Object(map)
        }
    }
}

/// `Number.isFinite`.
pub fn is_finite(value: f64) -> bool {
    value.is_finite()
}

/// A JS number as a JSON value (`NaN` and infinities print as `null`; whole numbers print
/// without a fraction, as `JSON.stringify` writes them).
pub fn number_json(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_992.0 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "whole finite number within the safe integer range"
        )]
        let integer = value as i64;
        Value::from(integer)
    } else {
        Number::from_f64(value).map_or(Value::Null, Value::Number)
    }
}

/// A JSON number's value as a JS number.
pub fn as_number(value: &Value) -> Option<f64> {
    value.as_f64()
}

fn to_js_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(flag) => Json::Bool(*flag),
        Value::Number(number) => Json::Num(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => Json::Str(text.encode_utf16().collect()),
        Value::Array(items) => Json::Arr(items.iter().map(to_js_json).collect()),
        Value::Object(map) => Json::Obj(
            map.iter()
                .map(|(key, entry)| (key.encode_utf16().collect(), to_js_json(entry)))
                .collect(),
        ),
    }
}

/// `JSON.stringify(value)` with V8's number formatting (`9223372036854776000`, not an
/// exponent) and object key order.
pub fn stringify_json(value: &Value) -> String {
    String::from_utf16_lossy(&js_json::stringify(&to_js_json(value)))
}

/// `Number.isInteger` on a number.
pub fn is_integer(value: f64) -> bool {
    value.is_finite() && value.fract() == 0.0
}
