//! The Rust port of `packages/scene-graph/src/behaviours/`: the helpers that take plain values.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::{js, utf16};

/// Variant values that usually mean on, compared case-insensitively.
const ON_NAMES: [&str; 8] = [
    "on", "true", "yes", "checked", "pressed", "open", "selected", "active",
];
const OFF_NAMES: [&str; 7] = [
    "off",
    "false",
    "no",
    "unchecked",
    "closed",
    "default",
    "inactive",
];

/// ECMAScript `WhiteSpace` and `LineTerminator`, the set `trim()` removes.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

fn is_nullish(v: &Value) -> bool {
    v.is_null() || js::is_undefined(v)
}

/// `v[key]` for a JS value; throws on `null`/`undefined`.
fn prop(v: &Value, key: &str) -> Result<Value, String> {
    if is_nullish(v) {
        let what = if v.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    let own = match v {
        Value::Object(o) if js::as_number(v).is_none() && !o.contains_key("$undefined") => {
            o.get(key)
        }
        _ => None,
    };
    Ok(own.cloned().unwrap_or_else(js::undefined))
}

/// A JS primitive, after `ToPrimitive`.
enum Primitive {
    Number(f64),
    Text(Vec<u16>),
}

fn join(items: &[Value]) -> String {
    items
        .iter()
        .map(|item| match item {
            Value::Null => String::new(),
            v if js::is_undefined(v) => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::String(s) => s.clone(),
            Value::Array(inner) => join(inner),
            other => {
                js::as_number(other).map_or_else(|| "[object Object]".into(), js::number_to_string)
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn to_primitive(v: &Value) -> Primitive {
    if let Some(n) = js::as_number(v) {
        return Primitive::Number(n);
    }
    if let Some(units) = js::string_units(v) {
        return Primitive::Text(units);
    }
    match v {
        Value::Null => Primitive::Number(0.0),
        Value::Bool(b) => Primitive::Number(f64::from(u8::from(*b))),
        Value::String(s) => Primitive::Text(utf16::units(s)),
        Value::Array(items) => Primitive::Text(utf16::units(&join(items))),
        _ if js::is_undefined(v) => Primitive::Number(f64::NAN),
        _ => Primitive::Text(utf16::units("[object Object]")),
    }
}

/// `Number('0x…')` for any digit count: the exact digits, then one rounding, as V8 converts.
fn radix_number(digits: &str, radix: u32) -> f64 {
    let mut limbs: Vec<u64> = vec![0];
    for c in digits.chars() {
        let Some(digit) = c.to_digit(radix) else {
            return f64::NAN;
        };
        let mut carry = u64::from(digit);
        for limb in &mut limbs {
            let v = *limb * u64::from(radix) + carry;
            *limb = v % 1_000_000_000;
            carry = v / 1_000_000_000;
        }
        if carry > 0 {
            limbs.push(carry);
        }
    }
    let mut text = String::new();
    for (i, limb) in limbs.iter().rev().enumerate() {
        if i == 0 {
            text.push_str(&limb.to_string());
        } else {
            text.push_str(&format!("{limb:09}"));
        }
    }
    text.parse::<f64>().unwrap_or(f64::NAN)
}

/// JS `Number(string)`.
fn string_to_number(units: &[u16]) -> f64 {
    let text = String::from_utf16_lossy(units);
    let s = text.trim_matches(is_js_space);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = s.strip_prefix(prefix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return radix_number(digits, radix);
        }
    }
    let (sign, body) = match s.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, s.strip_prefix('+').unwrap_or(s)),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    let valid = !body.starts_with(['+', '-'])
        && body
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
        && body.chars().any(|c| c.is_ascii_digit());
    if !valid {
        return f64::NAN;
    }
    body.parse::<f64>().map_or(f64::NAN, |n| sign * n)
}

fn to_number(p: &Primitive) -> f64 {
    match p {
        Primitive::Number(n) => *n,
        Primitive::Text(units) => string_to_number(units),
    }
}

/// JS `a > b`.
fn greater_than(a: &Value, b: &Value) -> bool {
    match (to_primitive(a), to_primitive(b)) {
        (Primitive::Text(x), Primitive::Text(y)) => x > y,
        (x, y) => to_number(&x) > to_number(&y),
    }
}

/// Port of `isNumberRange` (`packages/scene-graph/src/behaviours/schema.ts:13`).
pub fn is_number_range(settings: serde_json::Value) -> Result<bool, String> {
    let max = prop(&settings, "max")?;
    let min = prop(&settings, "min")?;
    if !greater_than(&max, &min) {
        return Ok(false);
    }
    Ok(greater_than(&prop(&settings, "step")?, &json!(0)))
}

/// `options.find((option) => names.includes(option.trim().toLowerCase()))`.
fn named<'a>(names: &[&str], options: &'a [String]) -> Option<&'a String> {
    options.iter().find(|option| {
        let key = option.trim_matches(is_js_space).to_lowercase();
        names.contains(&key.as_str())
    })
}

/// Port of `guessOnOff` (`packages/scene-graph/src/behaviours/spec.ts:28`).
pub fn guess_on_off(
    options: Vec<String>,
    explicit: serde_json::Value,
) -> Result<serde_json::Value, String> {
    // Only `undefined` takes the default; `null` reaches `explicit.on` and throws, as TS does.
    let explicit = if js::is_undefined(&explicit) {
        json!({})
    } else {
        explicit
    };
    let given = |key: &str| -> Result<Option<Value>, String> {
        let v = prop(&explicit, key)?;
        Ok((!is_nullish(&v)).then_some(v))
    };
    let on = match given("on")? {
        Some(v) => v,
        None => named(&ON_NAMES, &options)
            .or_else(|| options.first())
            .map_or_else(js::undefined, |s| Value::String(s.clone())),
    };
    let off = match given("off")? {
        Some(v) => v,
        None => named(&OFF_NAMES, &options)
            .or_else(|| {
                options
                    .iter()
                    .find(|option| on.as_str() != Some(option.as_str()))
            })
            .map_or_else(js::undefined, |s| Value::String(s.clone())),
    };
    Ok(json!({ "on": on, "off": off }))
}

/// The record a behaviour keeps a value id in, as `behaviour[key]` finds it.
fn binding_record(behaviour: &Value, key: &str) -> Result<serde_json::Map<String, Value>, String> {
    let record = match behaviour {
        Value::Object(object) => object.get(key).cloned(),
        Value::Null => {
            return Err(format!(
                "TypeError: Cannot read properties of null (reading '{key}')"
            ));
        }
        // A primitive boxes for a property read: the missing record is `undefined`.
        Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            return Err("TypeError: Cannot convert undefined or null to object".into());
        }
        Value::Array(_) => None,
    };
    match record {
        Some(Value::Object(record)) => Ok(record),
        Some(Value::Null) | None => {
            Err("TypeError: Cannot convert undefined or null to object".into())
        }
        Some(_) => Ok(serde_json::Map::new()),
    }
}

/// Port of `booleanBinding` (`behaviours/model.ts:28`): an own value id only (`Object.hasOwn`).
pub fn boolean_binding(behaviour: Value, value_id: String) -> Result<Value, String> {
    let record = binding_record(&behaviour, "booleans")?;
    Ok(record
        .get(&value_id)
        .cloned()
        .unwrap_or_else(|| serde_json::json!({ "$undefined": true })))
}

/// Port of `numberSettings` (`behaviours/model.ts:46`), with the same own-key rule.
pub fn number_settings(behaviour: Value, value_id: String) -> Result<Value, String> {
    let record = binding_record(&behaviour, "numbers")?;
    Ok(record
        .get(&value_id)
        .cloned()
        .unwrap_or_else(|| serde_json::json!({ "$undefined": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses() {
        let options = vec!["Off".to_string(), " ON ".to_string()];
        assert_eq!(
            guess_on_off(options, json!({ "$undefined": true })),
            Ok(json!({"on": " ON ", "off": "Off"}))
        );
        assert_eq!(
            is_number_range(json!({"min": 0, "max": 1, "step": 0.1})),
            Ok(true)
        );
        assert_eq!(
            is_number_range(json!({"min": "10", "max": "5", "step": 1})),
            Ok(true)
        );
        assert!(is_number_range(Value::Null).is_err());
    }
}
