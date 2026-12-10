//! JavaScript value reads for arguments that cross as JSON: property reads that throw on
//! `null`/`undefined`, numbers converted as arithmetic converts them, `Math.min`/`Math.max`
//! with V8's NaN and signed-zero rules, and iteration as destructuring and `for…of` run it.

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

/// `value[key]`. Of the keys this unit reads, `Array.prototype.shift` and
/// `String.prototype.anchor` are inherited methods: a function, truthy and without fields.
pub fn get(value: &V, key: &str) -> R<V> {
    let method = match value {
        V::Array(_) => key == "shift",
        V::String(_) => key == "anchor",
        _ => false,
    };
    if method {
        return Ok(V::Object(JsObject::new()));
    }
    ops::get(value, key)
}

/// `value[index]`.
pub fn at(value: &V, index: f64) -> R<V> {
    ops::get_at(value, index)
}

/// `value[key]` for any key value, converted as a property key.
pub fn index(value: &V, key: &V) -> R<V> {
    match key {
        V::Number(n) => at(value, *n),
        _ => {
            ops::check_readable(value, "")?;
            let name = String::from_utf16_lossy(&ops::to_js_string(key)?);
            get(value, &name)
        }
    }
}

/// `+value[key]`, as arithmetic reads a number field.
pub fn num(value: &V, key: &str) -> R<f64> {
    ops::to_number(&get(value, key)?)
}

/// `value.x` and `value.y`.
pub fn xy(value: &V) -> R<(f64, f64)> {
    Ok((num(value, "x")?, num(value, "y")?))
}

pub fn truthy(value: &V, key: &str) -> R<bool> {
    Ok(ops::truthy(&get(value, key)?))
}

/// A parameter with a `= {}` default.
pub fn or_empty(value: V) -> V {
    match value {
        V::Undefined => V::Object(JsObject::new()),
        other => other,
    }
}

pub fn obj(entries: Vec<(&str, V)>) -> V {
    V::Object(entries.into_iter().collect())
}

pub fn n(x: f64) -> V {
    V::Number(x)
}

pub fn s(text: &str) -> V {
    V::string(text)
}

pub fn point(x: f64, y: f64) -> V {
    obj(vec![("x", n(x)), ("y", n(y))])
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

/// `Math.sign(x)`.
pub fn sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 {
        x
    } else if x > 0.0 {
        1.0
    } else {
        -1.0
    }
}

/// The values `for (const item of value)` visits; a `TypeError` where `value` is not iterable.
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
        V::Bytes(bytes) | V::Buffer(bytes) => bytes.iter().map(|b| n(f64::from(*b))).collect(),
        _ => return Err("TypeError: value is not iterable".into()),
    })
}

/// The first four values array destructuring (`const [a, b, c, d] = value`) takes.
pub fn first_four(value: &V) -> R<[V; 4]> {
    let mut items = iterate(value)?.into_iter();
    Ok(std::array::from_fn(|_| {
        items.next().unwrap_or(V::Undefined)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_and_max_follow_math() {
        assert!(min(-0.0, 0.0).is_sign_negative());
        assert!(max(-0.0, 0.0).is_sign_positive());
        assert!(min(1.0, f64::NAN).is_nan());
        assert_eq!(clamp(5.0, 0.0, 3.0), 3.0);
    }

    #[test]
    fn strings_iterate_by_code_point() {
        let items = iterate(&s("a👍")).unwrap_or_default();
        assert_eq!(items.len(), 2);
        assert!(iterate(&V::Null).is_err());
    }
}
