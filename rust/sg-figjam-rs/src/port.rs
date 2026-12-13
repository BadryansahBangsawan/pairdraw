//! The Rust port of `packages/scene-graph/src/figjam/`: the fill-mode helper, the one export that
//! takes plain values.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// ECMAScript `WhiteSpace` and `LineTerminator`, the set `Number(string)` trims.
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

/// JS truthiness.
fn truthy(v: &Value) -> bool {
    if let Some(n) = js::as_number(v) {
        return n != 0.0 && !n.is_nan();
    }
    if let Some(units) = js::string_units(v) {
        return !units.is_empty();
    }
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        _ => !js::is_undefined(v),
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

/// JS `Number(string)` for decimal text, `Infinity` and `0x`/`0o`/`0b` integers.
fn string_to_number(text: &str) -> f64 {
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

/// JS `ToNumber` of a value that crossed as JSON.
fn to_number(v: &Value) -> f64 {
    if let Some(n) = js::as_number(v) {
        return n;
    }
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(s) => string_to_number(s),
        Value::Array(items) => match items.as_slice() {
            [] => 0.0,
            [Value::Null] => 0.0,
            [Value::String(s)] => string_to_number(s),
            [Value::Bool(b)] => string_to_number(&b.to_string()),
            [only] => js::as_number(only).unwrap_or(f64::NAN),
            _ => f64::NAN,
        },
        _ => f64::NAN,
    }
}

/// Port of `isFigJamTypeface` (`figjam/text.ts:31`): `typeof value === 'string'` and an own key of
/// `FIGJAM_TYPEFACES`.
pub fn is_fig_jam_typeface(value: serde_json::Value) -> Result<bool, String> {
    let serde_json::Value::String(text) = value else {
        return Ok(false);
    };
    Ok(matches!(
        text.as_str(),
        "simple" | "bookish" | "technical" | "scribbled"
    ))
}

/// Port of `figJamFillMode` (`packages/scene-graph/src/figjam/palette.ts:191`).
pub fn fig_jam_fill_mode(fill: Option<serde_json::Value>) -> Result<String, String> {
    let fill = fill.unwrap_or_else(js::undefined);
    if !truthy(&fill) {
        return Ok("none".into());
    }
    let own = |key: &str| match &fill {
        Value::Object(o) if js::as_number(&fill).is_none() => o.get(key).cloned(),
        _ => None,
    };
    let visible = own("visible").is_some_and(|v| truthy(&v));
    let opacity = own("opacity").unwrap_or_else(js::undefined);
    if !visible || js::as_number(&opacity) == Some(0.0) {
        return Ok("none".into());
    }
    Ok(if to_number(&opacity) < 1.0 {
        "transparent"
    } else {
        "fill"
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fill_modes() {
        let mode = |v: Value| fig_jam_fill_mode(Some(v));
        assert_eq!(
            mode(json!({"visible": true, "opacity": 1})),
            Ok("fill".into())
        );
        assert_eq!(
            mode(json!({"visible": true, "opacity": 0.5})),
            Ok("transparent".into())
        );
        assert_eq!(
            mode(json!({"visible": true, "opacity": {"$num": "-0"}})),
            Ok("none".into())
        );
        assert_eq!(mode(json!({"visible": true})), Ok("fill".into()));
        assert_eq!(fig_jam_fill_mode(None), Ok("none".into()));
    }
}
