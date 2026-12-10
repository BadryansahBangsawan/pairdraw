//! JavaScript value reads for arguments that cross as JSON: property reads that throw on
//! `null`/`undefined`, numbers converted as arithmetic converts them, `+` that concatenates
//! strings, object spread, and `Math.min`/`Math.max` with V8's NaN and signed-zero rules.

use js_value::{JsObject, JsValue, ops};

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

/// `value[key]`.
pub fn get(value: &V, key: &str) -> R<V> {
    ops::get(value, key)
}

/// `+value[key]`, as arithmetic reads a number field.
pub fn num(value: &V, key: &str) -> R<f64> {
    ops::to_number(&get(value, key)?)
}

/// `a + b`: string concatenation when either side is a string or an object, else numbers.
pub fn add(a: &V, b: &V) -> R<V> {
    let primitive = |v: &V| matches!(v, V::Undefined | V::Null | V::Bool(_) | V::Number(_));
    if primitive(a) && primitive(b) {
        return Ok(V::Number(ops::to_number(a)? + ops::to_number(b)?));
    }
    let mut text = ops::to_js_string(a)?;
    text.extend(ops::to_js_string(b)?);
    Ok(V::String(text))
}

/// `{ ...value }`: its own enumerable properties.
pub fn spread(value: &V) -> JsObject {
    let indexed = |items: Vec<V>| {
        let mut object = JsObject::new();
        for (i, item) in items.into_iter().enumerate() {
            object.insert(i.to_string().as_str(), item);
        }
        object
    };
    match value {
        V::Object(object) => object.clone(),
        V::Array(items) => indexed(items.clone()),
        V::String(units) => indexed(units.iter().map(|u| V::String(vec![*u])).collect()),
        V::Bytes(bytes) => indexed(bytes.iter().map(|b| V::Number(f64::from(*b))).collect()),
        _ => JsObject::new(),
    }
}

/// `Math.min(a, b)`.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.max(a, b)`.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// es-toolkit `clamp(value, low, high)`.
pub fn clamp(value: f64, low: f64, high: f64) -> f64 {
    min(max(value, low), high)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_concatenates_strings() {
        assert_eq!(add(&V::Number(1.0), &V::string("2")), Ok(V::string("12")));
        assert_eq!(add(&V::Bool(true), &V::Null), Ok(V::Number(1.0)));
    }

    #[test]
    fn spread_copies_indexes_of_strings() {
        assert_eq!(spread(&V::string("ab")).len(), 2);
        assert!(spread(&V::Number(5.0)).is_empty());
    }
}
