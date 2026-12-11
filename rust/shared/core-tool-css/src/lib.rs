//! The Rust port of `parseLengthShorthand` from `packages/core/src/tools/css/shorthand.ts`, shared
//! by `core-tools-css-rs` and the tool layer of `core-editor`.
//!
//! `value` and `slots` arrive as whatever the caller passed, so both are read as [`JsValue`]s:
//! `slots` compares and prints as JavaScript does.

#![forbid(unsafe_code)]

use js_value::{JsValue as V, ops};

type R<T> = Result<T, String>;

/// What `parseLengthShorthand` returns: the four (or fewer) lengths, or `{ error }`.
#[derive(Clone, Debug, PartialEq)]
pub enum Lengths {
    Values(Vec<f64>),
    Error(String),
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

/// `parseLengthShorthand(value, slots, field)` (`shorthand.ts:27`).
pub fn parse_length_shorthand(value: &V, slots: &V, field: &str) -> R<Lengths> {
    let error = |text: String| Ok(Lengths::Error(text));
    let units = match value {
        V::Number(n) => {
            if !n.is_finite() {
                return error(format!("\"{field}\" expects a finite number"));
            }
            if *n < 0.0 {
                return error(format!("\"{field}\" must not be negative"));
            }
            return Ok(Lengths::Values(expand(&[*n], slots)));
        }
        V::String(units) => units,
        other => {
            ops::check_readable(other, "trim")?;
            return Err("TypeError: value.trim is not a function".into());
        }
    };
    let value = String::from_utf16_lossy(units);
    let parts: Vec<&str> = value
        .split(ops::is_js_space)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        return error(format!("\"{field}\" expects at least one length"));
    }
    if parts.len() as f64 > relational_number(slots)? {
        return error(format!(
            "\"{field}\" takes 1 to {} lengths, got {}",
            text(slots)?,
            parts.len()
        ));
    }
    let mut numbers = Vec::with_capacity(parts.len());
    for part in &parts {
        let Some(number) = length_number(part) else {
            return error(format!("\"{field}\" expects px lengths, got \"{part}\""));
        };
        numbers.push(ops::string_to_number(&js_value::units(number)));
    }
    if numbers.iter().any(|n| *n < 0.0) {
        return error(format!("\"{field}\" must not be negative"));
    }
    Ok(Lengths::Values(expand(&numbers, slots)))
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
        assert_eq!(length_number("\u{661}\u{662}"), None);
    }

    #[test]
    fn expand_fills_css_order() {
        assert_eq!(
            expand(&[1.0, 2.0], &V::Number(4.0)),
            vec![1.0, 2.0, 1.0, 2.0]
        );
        assert_eq!(expand(&[1.0], &V::Number(2.0)), vec![1.0, 1.0]);
    }

    #[test]
    fn shorthand_parses_and_refuses() {
        let slots = V::Number(4.0);
        let text = V::String(js_value::units("1px 2"));
        assert_eq!(
            parse_length_shorthand(&text, &slots, "radius"),
            Ok(Lengths::Values(vec![1.0, 2.0, 1.0, 2.0]))
        );
        assert_eq!(
            parse_length_shorthand(&V::Number(-1.0), &slots, "radius"),
            Ok(Lengths::Error("\"radius\" must not be negative".into()))
        );
    }
}
