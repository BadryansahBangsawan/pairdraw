//! JavaScript value reads for arguments that cross as JSON: property reads that throw on
//! `null`/`undefined`, numbers converted as arithmetic converts them, `+` that concatenates
//! strings, iteration as spread runs it, and `Math.min`/`Math.max` with V8's NaN and signed-zero
//! rules.

use js_value::{JsValue, ops};

pub type V = JsValue;
pub type R<T> = Result<T, String>;

/// The JS value an argument stands for.
pub fn arg(value: &serde_json::Value) -> R<V> {
    js_value::from_marker_json(&value.to_string())
}

/// The JSON the bindings turn back into `value`.
pub fn out(value: &V) -> R<serde_json::Value> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

/// `value[key]`; `value` is never `null` or `undefined` here.
pub fn get(value: &V, key: &str) -> V {
    ops::get(value, key).unwrap_or(V::Undefined)
}

/// `Number(value)`; bigints, which these fields never hold, read as NaN.
pub fn number(value: &V) -> f64 {
    ops::to_number(value).unwrap_or(f64::NAN)
}

/// `a + b`: string concatenation when either side is a string or an object, else numbers.
pub fn add(a: &V, b: &V) -> R<V> {
    let primitive = |v: &V| matches!(v, V::Undefined | V::Null | V::Bool(_) | V::Number(_));
    if primitive(a) && primitive(b) {
        return Ok(V::Number(number(a) + number(b)));
    }
    let mut text = ops::to_js_string(a)?;
    text.extend(ops::to_js_string(b)?);
    Ok(V::String(text))
}

/// `value ?? fallback`.
pub fn or(value: &V, fallback: V) -> V {
    if ops::nullish(value) {
        fallback
    } else {
        value.clone()
    }
}

/// The values `[...value]` spreads; a `TypeError` where `value` is not iterable.
pub fn iterate(value: &V) -> R<Vec<V>> {
    Ok(match value {
        V::Array(items) | V::Set(items) => items.clone(),
        V::String(units) => char::decode_utf16(units.iter().copied())
            .scan(0usize, |at, c| {
                let len = c.as_ref().map_or(1, |c| c.len_utf16());
                let piece = units[*at..*at + len].to_vec();
                *at += len;
                Some(V::String(piece))
            })
            .collect(),
        V::Map(entries) => entries
            .iter()
            .map(|(k, v)| V::Array(vec![k.clone(), v.clone()]))
            .collect(),
        V::Bytes(bytes) | V::Buffer(bytes) => {
            bytes.iter().map(|b| V::Number(f64::from(*b))).collect()
        }
        _ => return Err("TypeError: boxes is not iterable".into()),
    })
}

/// `Math.min(...values)`.
pub fn min_of(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().fold(f64::INFINITY, |a, b| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else if a == b {
            if a.is_sign_negative() { a } else { b }
        } else {
            a.min(b)
        }
    })
}

/// `Math.max(...values)`.
pub fn max_of(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().fold(f64::NEG_INFINITY, |a, b| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else if a == b {
            if a.is_sign_positive() { a } else { b }
        } else {
            a.max(b)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_and_max_follow_math() {
        assert!(min_of([0.0, -0.0]).is_sign_negative());
        assert!(max_of([-0.0, 0.0]).is_sign_positive());
        assert!(max_of([1.0, f64::NAN, 2.0]).is_nan());
        assert_eq!(max_of([]), f64::NEG_INFINITY);
    }

    #[test]
    fn add_concatenates_strings() {
        assert_eq!(
            add(&V::Undefined, &V::Number(1.0)).map(|v| number(&v).is_nan()),
            Ok(true)
        );
        assert_eq!(add(&V::string("a"), &V::Null), Ok(V::string("anull")));
    }
}
