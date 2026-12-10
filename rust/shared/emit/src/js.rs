//! JavaScript values JSON cannot hold, as the rust-anything bindings carry them.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

/// JS `undefined` inside a structured value: `{ a: undefined }` is not `{ a: null }`.
pub fn undefined() -> Value {
    json!({ "$undefined": true })
}

/// Whether a structured value received from JS was `undefined`.
pub fn is_undefined(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.len() == 1 && o.get("$undefined") == Some(&Value::Bool(true)))
}

/// A JS string from UTF-16 code units: a plain string when well-formed, else a marker that the
/// bindings turn into the exact JS string, lone surrogates included.
pub fn utf16_string(units: &[u16]) -> Value {
    match String::from_utf16(units) {
        Ok(s) => Value::String(s),
        Err(_) => json!({ "$utf16": units }),
    }
}

/// The UTF-16 code units of a string received from JS, plain or marked.
pub fn string_units(value: &Value) -> Option<Vec<u16>> {
    match value {
        Value::String(s) => Some(s.encode_utf16().collect()),
        Value::Object(o) if o.len() == 1 => o
            .get("$utf16")?
            .as_array()?
            .iter()
            .map(|u| u.as_u64().and_then(|u| u16::try_from(u).ok()))
            .collect(),
        _ => None,
    }
}

/// 2^53: integers below it are exact in an `f64`.
const SAFE_INTEGER_LIMIT: f64 = 9_007_199_254_740_992.0;

/// A JS number inside a structured value. JSON has no NaN, Infinity or -0: those cross as
/// `{"$num": "NaN"}` and friends.
pub fn number(n: f64) -> Value {
    if n.is_nan() {
        json!({ "$num": "NaN" })
    } else if n.is_infinite() {
        json!({ "$num": if n > 0.0 { "Infinity" } else { "-Infinity" } })
    } else if n == 0.0 && n.is_sign_negative() {
        json!({ "$num": "-0" })
    } else if n.fract() == 0.0 && n.abs() < SAFE_INTEGER_LIMIT {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "an integer below 2^53 fits an i64 exactly"
        )]
        Value::from(n as i64)
    } else {
        Value::from(n)
    }
}

/// A number received from JS inside a structured value, plain or marked.
pub fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::Object(o) if o.len() == 1 => match o.get("$num")?.as_str()? {
            "NaN" => Some(f64::NAN),
            "Infinity" => Some(f64::INFINITY),
            "-Infinity" => Some(f64::NEG_INFINITY),
            "-0" => Some(-0.0),
            _ => None,
        },
        _ => None,
    }
}

/// JS `Number.prototype.toString()`: `1e+21`, `5e-324`, `0` for `-0`, `NaN`, `Infinity`, and the
/// shortest digits that read back as the same number.
pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.fract() == 0.0 && x.abs() < SAFE_INTEGER_LIMIT {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "an integer below 2^53 fits an i64 exactly"
        )]
        return (x as i64).to_string();
    }
    let json = serde_json::to_string(&x).unwrap_or_default();
    let (sign, json) = match json.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", json.as_str()),
    };
    let (mantissa, exponent) = match json.find(['e', 'E']) {
        Some(i) => (&json[..i], json[i + 1..].parse::<i64>().unwrap_or(0)),
        None => (json, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all = format!("{int}{frac}");
    let lead = all.len() - all.trim_start_matches('0').len();
    let digits = all[lead..].trim_end_matches('0');
    let (k, n) = (
        count(digits.len()),
        count(int.len()) - count(lead) + exponent,
    );
    let mut out = String::with_capacity(digits.len() + 8);
    out.push_str(sign);
    if k <= n && n <= 21 {
        out.push_str(digits);
        out.extend(std::iter::repeat_n('0', index(n - k)));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..index(n)]);
        out.push('.');
        out.push_str(&digits[index(n)..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', index(-n)));
        out.push_str(digits);
    } else {
        let e = n - 1;
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if e < 0 { '-' } else { '+' });
        out.push_str(&e.abs().to_string());
    }
    out
}

fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn index(n: i64) -> usize {
    usize::try_from(n).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_numbers_as_javascript_does() {
        for (n, text) in [
            (1e21, "1e+21"),
            (5e-324, "5e-324"),
            (-0.0, "0"),
            (0.1, "0.1"),
            (123.456, "123.456"),
            (1e-7, "1e-7"),
            (0.000_001, "0.000001"),
            (-1.5e300, "-1.5e+300"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            assert_eq!(number_to_string(n), text);
        }
    }

    #[test]
    fn carries_values_json_cannot_hold() {
        assert_eq!(
            as_number(&number(-0.0)).map(f64::is_sign_negative),
            Some(true)
        );
        assert!(as_number(&number(f64::NAN)).is_some_and(f64::is_nan));
        assert_eq!(number(2.0), json!(2));
        assert!(is_undefined(&undefined()));
        assert_eq!(string_units(&utf16_string(&[0xD800])), Some(vec![0xD800]));
        assert_eq!(utf16_string(&[0x61]), json!("a"));
    }
}
