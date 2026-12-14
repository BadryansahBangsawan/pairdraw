//! Shared JS-exact numeric, whitespace, and JSON helpers for `canvas-pure`.

use serde_json::{Map, Value};

/// Marker for JS `undefined` as used by `rust-anything` JSON bridges.
pub fn js_undefined() -> Value {
    let mut m = Map::new();
    m.insert("$undefined".to_owned(), Value::Bool(true));
    Value::Object(m)
}

pub fn is_js_undefined(v: &Value) -> bool {
    v.as_object()
        .is_some_and(|m| m.len() == 1 && m.get("$undefined") == Some(&Value::Bool(true)))
}

pub fn is_nullish(v: &Value) -> bool {
    v.is_null() || is_js_undefined(v)
}

/// Marker for non-finite / `-0` numbers in `serde_json::Value`.
pub fn js_num_value(n: f64) -> Value {
    if n.is_nan() {
        let mut m = Map::new();
        m.insert("$num".to_owned(), Value::String("NaN".to_owned()));
        Value::Object(m)
    } else if n == f64::INFINITY {
        let mut m = Map::new();
        m.insert("$num".to_owned(), Value::String("Infinity".to_owned()));
        Value::Object(m)
    } else if n == f64::NEG_INFINITY {
        let mut m = Map::new();
        m.insert("$num".to_owned(), Value::String("-Infinity".to_owned()));
        Value::Object(m)
    } else if n == 0.0 && n.is_sign_negative() {
        let mut m = Map::new();
        m.insert("$num".to_owned(), Value::String("-0".to_owned()));
        Value::Object(m)
    } else {
        serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number)
    }
}

/// Decode a JS number from a bridge `serde_json::Value` (including `$num` markers).
pub fn value_to_f64(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Null => 0.0,
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::String(s) => {
            let trimmed = js_trim(s);
            if trimmed.is_empty() {
                0.0
            } else if trimmed == "Infinity" || trimmed == "+Infinity" {
                f64::INFINITY
            } else if trimmed == "-Infinity" {
                f64::NEG_INFINITY
            } else {
                trimmed.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        Value::Object(m) => {
            if m.len() == 1 {
                if m.get("$undefined") == Some(&Value::Bool(true)) {
                    return f64::NAN;
                }
                if let Some(Value::String(tag)) = m.get("$num") {
                    return match tag.as_str() {
                        "NaN" => f64::NAN,
                        "Infinity" => f64::INFINITY,
                        "-Infinity" => f64::NEG_INFINITY,
                        "-0" => -0.0,
                        _ => f64::NAN,
                    };
                }
            }
            f64::NAN
        }
        Value::Array(arr) => {
            if arr.is_empty() {
                0.0
            } else if arr.len() == 1 {
                value_to_f64(&arr[0])
            } else {
                f64::NAN
            }
        }
    }
}

/// Read an object property, throwing `TypeError` if `v` is null or undefined.
pub fn prop<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    if is_nullish(v) {
        return Err(format!(
            "TypeError: Cannot read properties of {} (reading '{key}')",
            if v.is_null() { "null" } else { "undefined" }
        ));
    }
    Ok(v.as_object().and_then(|m| m.get(key)))
}

/// Read a numeric property from an object (missing -> `NaN`, nullish object -> `TypeError`).
pub fn prop_f64(v: &Value, key: &str) -> Result<f64, String> {
    match prop(v, key)? {
        Some(val) => Ok(value_to_f64(val)),
        None => Ok(f64::NAN),
    }
}

/// JS `Math.min(a, b)` semantics (NaN propagates, `-0.0 < +0.0`).
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() || b.is_sign_negative() {
            return -0.0;
        }
        return 0.0;
    }
    if a < b { a } else { b }
}

/// JS `Math.max(a, b)` semantics (NaN propagates, `+0.0 > -0.0`).
pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() && b.is_sign_negative() {
            return -0.0;
        }
        return 0.0;
    }
    if a > b { a } else { b }
}

/// JS `ToInt32` (ECMA-262 7.1.6).
pub fn js_to_int32(x: f64) -> i32 {
    if !x.is_finite() || x == 0.0 {
        return 0;
    }
    let t = x.trunc();
    let m = t.rem_euclid(4_294_967_296.0);
    (m as u32) as i32
}

/// JS `Math.imul(a, b)`.
pub fn js_imul(a: f64, b: f64) -> i32 {
    js_to_int32(a).wrapping_mul(js_to_int32(b))
}

/// ECMA-262 WhiteSpace + LineTerminator check.
pub fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

pub fn js_trim_start(s: &str) -> &str {
    s.trim_start_matches(is_js_whitespace)
}

pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_whitespace)
}

/// JS `Math.round(x)` (ties toward `+Infinity`, preserves `-0.0`).
pub fn js_math_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    if (-0.5..0.0).contains(&x) {
        return -0.0;
    }
    (x + 0.5).floor()
}

/// JS `ToBoolean(v)`.
pub fn is_js_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) => true,
        Value::Object(m) => {
            if m.len() == 1 {
                if m.get("$undefined") == Some(&Value::Bool(true)) {
                    return false;
                }
                if let Some(Value::String(tag)) = m.get("$num") {
                    return !matches!(tag.as_str(), "NaN" | "-0");
                }
            }
            true
        }
    }
}

/// Strict equality `v === 0` in JS (matches `0` and `-0`, not `false`/`null`/`""`).
pub fn is_js_strict_zero(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::Object(m) => m.len() == 1 && m.get("$num") == Some(&Value::String("-0".to_owned())),
        _ => false,
    }
}

/// ASCII word character (`\w` in JS regex without `/u`).
pub fn is_js_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}
