//! The Rust port of `packages/pen/src/images.ts`.
//!
//! `penCropTransform` runs as plain JavaScript, so a crop of any shape reaches it: property reads
//! and arithmetic follow JavaScript's `ToNumber` on the structured argument.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// JavaScript's `\s` for one character.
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

/// `Number(text)`.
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
        if let Some(rest) = s.strip_prefix(prefix) {
            if rest.is_empty() || !rest.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return rest.chars().fold(0.0, |n, c| {
                n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
            });
        }
    }
    let (sign, body) = match s.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, s.strip_prefix('+').unwrap_or(s)),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    let exponent_ok = exponent.is_none_or(|e| {
        let unsigned = e.strip_prefix(['+', '-']).unwrap_or(e);
        !unsigned.is_empty() && digits(unsigned)
    });
    if (int.is_empty() && frac.is_empty()) || !digits(int) || !digits(frac) || !exponent_ok {
        return f64::NAN;
    }
    let normal = format!(
        "{}.{}e{}",
        if int.is_empty() { "0" } else { int },
        frac,
        exponent.unwrap_or("0")
    );
    sign * normal.parse::<f64>().unwrap_or(f64::NAN)
}

/// `String(value)` for an array element.
fn to_js_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(items) => items.iter().map(to_js_string).collect::<Vec<_>>().join(","),
        Value::Number(_) | Value::Object(_) => match js::as_number(value) {
            Some(n) => js::number_to_string(n),
            None if js::is_undefined(value) => String::new(),
            None => "[object Object]".to_owned(),
        },
    }
}

/// `Number(value)`.
fn to_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::String(s)) => string_to_number(s),
        Some(Value::Array(items)) => {
            string_to_number(&items.iter().map(to_js_string).collect::<Vec<_>>().join(","))
        }
        Some(v) => js::as_number(v).unwrap_or(f64::NAN),
    }
}

/// `value[key]`, `None` for `undefined`. Reading a property of `undefined` or `null` throws.
fn property<'a>(value: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    if value.is_null() || js::is_undefined(value) {
        let what = if value.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    Ok(match value {
        Value::Object(o) if js::as_number(value).is_none() => {
            o.get(key).filter(|v| !js::is_undefined(v))
        }
        _ => None,
    })
}

/// Port of `penCropTransform` (`packages/pen/src/images.ts:61`).
pub fn pen_crop_transform(crop: serde_json::Value) -> Result<Option<serde_json::Value>, String> {
    let mut m = [0.0; 6];
    for (slot, key) in m.iter_mut().zip(["m00", "m10", "m01", "m11", "m02", "m12"]) {
        *slot = to_number(property(&crop, key)?);
    }
    let [a, b, c, d, tx, ty] = m;
    let det = a * d - b * c;
    if det.abs() < 1e-12 {
        return Ok(None);
    }
    // invertAffine's m00, m10, m01, m11, m02, m12.
    let inverse = [
        d / det,
        -b / det,
        -c / det,
        a / det,
        (c * ty - d * tx) / det,
        (b * tx - a * ty) / det,
    ];
    Ok(Some(Value::Array(
        inverse.into_iter().map(js::number).collect(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn inverts_the_crop() {
        let crop = json!({"m00": 0.5, "m01": 0, "m02": 0.25, "m10": 0, "m11": 0.5, "m12": 0.25});
        assert_eq!(
            pen_crop_transform(crop),
            Ok(Some(
                json!([2, {"$num": "-0"}, {"$num": "-0"}, 2, -0.5, -0.5])
            ))
        );
        assert_eq!(pen_crop_transform(json!({})).map(|v| v.is_some()), Ok(true));
        let flat = json!({"m00": 0, "m01": 0, "m02": 0, "m10": 0, "m11": 0, "m12": 0});
        assert_eq!(pen_crop_transform(flat), Ok(None));
        assert!(pen_crop_transform(Value::Null).is_err());
        assert_eq!(string_to_number(" 0x1F "), 31.0);
        assert!(string_to_number("1e").is_nan());
    }
}
