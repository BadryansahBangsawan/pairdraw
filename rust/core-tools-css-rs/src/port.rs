//! The Rust port of `parseLengthShorthand` from `packages/core/src/tools/css/`.
//!
//! `value` and `slots` arrive as whatever the caller passed, so both are read as [`JsValue`]s:
//! `slots` compares and prints as JavaScript does. `gradientFillFromCSS` (takes a colour parser
//! function) and `lengthShorthandInput` (returns a Valibot schema) stay in TypeScript.

#![forbid(unsafe_code)]

use js_value::{JsValue as V, ops};
use serde_json::json;

type R<T> = Result<T, String>;

fn arg(value: &serde_json::Value) -> R<V> {
    js_value::from_marker_json(&value.to_string())
}

fn error(text: String) -> serde_json::Value {
    json!({ "error": text })
}

/// `${value}` for a value that is not a symbol.
fn text(value: &V) -> R<String> {
    Ok(String::from_utf16_lossy(&ops::to_js_string(value)?))
}

/// `ToNumber(ToPrimitive(value))`, as `<` against a number converts it.
fn relational_number(value: &V) -> R<f64> {
    match value {
        V::Object(_) | V::Array(_) | V::Map(_) | V::Set(_) | V::Bytes(_) | V::Buffer(_) => {
            Ok(ops::string_to_number(&ops::to_js_string(value)?))
        }
        _ => ops::to_number(value),
    }
}

fn expand(values: &[f64], slots: &V) -> Vec<f64> {
    let first = values.first().copied().unwrap_or(0.0);
    let second = values.get(1).copied().unwrap_or(first);
    if ops::strict_equals(slots, &V::Number(1.0)) {
        return vec![first];
    }
    if ops::strict_equals(slots, &V::Number(2.0)) {
        return vec![first, second];
    }
    let third = values.get(2).copied().unwrap_or(first);
    let fourth = values.get(3).copied().unwrap_or(second);
    vec![first, second, third, fourth]
}

/// `LENGTH.exec(part)?.[1]` for `/^(-?\d+(?:\.\d+)?)(?:px)?$/`.
fn length_number(part: &str) -> Option<&str> {
    let number = part.strip_suffix("px").unwrap_or(part);
    let digits = number.strip_prefix('-').unwrap_or(number);
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (digits, None),
    };
    let ascii = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (ascii(whole) && fraction.is_none_or(ascii)).then_some(number)
}

fn numbers_value(values: &[f64]) -> serde_json::Value {
    serde_json::Value::Array(values.iter().map(|n| crate::js::number(*n)).collect())
}

/// Port of `parseLengthShorthand` (`packages/core/src/tools/css/shorthand.ts:27`).
pub fn parse_length_shorthand(
    value: serde_json::Value,
    slots: serde_json::Value,
    field: String,
) -> Result<serde_json::Value, String> {
    let (value, slots) = (arg(&value)?, arg(&slots)?);
    let units = match value {
        V::Number(n) => {
            if !n.is_finite() {
                return Ok(error(format!("\"{field}\" expects a finite number")));
            }
            if n < 0.0 {
                return Ok(error(format!("\"{field}\" must not be negative")));
            }
            return Ok(numbers_value(&expand(&[n], &slots)));
        }
        V::String(units) => units,
        other => {
            ops::check_readable(&other, "trim")?;
            return Err("TypeError: value.trim is not a function".into());
        }
    };
    let value = String::from_utf16_lossy(&units);
    let parts: Vec<&str> = value
        .split(ops::is_js_space)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        return Ok(error(format!("\"{field}\" expects at least one length")));
    }
    if parts.len() as f64 > relational_number(&slots)? {
        return Ok(error(format!(
            "\"{field}\" takes 1 to {} lengths, got {}",
            text(&slots)?,
            parts.len()
        )));
    }
    let mut numbers = Vec::with_capacity(parts.len());
    for part in &parts {
        let Some(number) = length_number(part) else {
            return Ok(error(format!(
                "\"{field}\" expects px lengths, got \"{part}\""
            )));
        };
        numbers.push(ops::string_to_number(&js_value::units(number)));
    }
    if numbers.iter().any(|n| *n < 0.0) {
        return Ok(error(format!("\"{field}\" must not be negative")));
    }
    Ok(numbers_value(&expand(&numbers, &slots)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_pattern_takes_plain_and_px_numbers() {
        assert_eq!(length_number("12px"), Some("12"));
        assert_eq!(length_number("-1.5"), Some("-1.5"));
        assert_eq!(length_number("1."), None);
        assert_eq!(length_number("px"), None);
        assert_eq!(length_number("١٢"), None);
    }

    #[test]
    fn expand_fills_css_order() {
        assert_eq!(
            expand(&[1.0, 2.0], &V::Number(4.0)),
            vec![1.0, 2.0, 1.0, 2.0]
        );
        assert_eq!(expand(&[1.0], &V::Number(2.0)), vec![1.0, 1.0]);
    }
}
