//! The JavaScript value an argument arrives as (`js_value`), and the few reads only these
//! functions make: relational comparison with a number, `TextDecoder`, and `slice`. The originals
//! are typed, but run as plain JavaScript, so an argument of any shape reaches them.

use serde_json::Value;

pub use js_value::ops::{
    get, get_at, nullish, parse_int10, string_to_bigint, to_int32, to_number, to_uint32, truthy,
    type_of,
};
pub use js_value::{JsObject, JsValue as Js, units};

/// The JavaScript value a structured argument stands for, markers decoded.
pub fn from_value(v: &Value) -> Result<Js, String> {
    js_value::from_marker_json(&v.to_string())
}

/// The structured value the bindings turn back into this JavaScript value.
pub fn to_value(v: &Js) -> Result<Value, String> {
    crate::js::from_json(&js_value::to_marker_json(v))
}

pub fn bytes_value(data: &[u8]) -> Value {
    serde_json::json!({ "$bytes": data })
}

/// An object with these own properties, in order.
pub fn object<const N: usize>(entries: [(&str, Js); N]) -> Js {
    Js::Object(entries.into_iter().collect())
}

/// `String(v)` as Rust text.
pub fn to_string(v: &Js) -> Result<String, String> {
    js_value::ops::to_js_string(v).map(|u| String::from_utf16_lossy(&u))
}

/// The number `v` compares as against a number (`v < 0`), bigints rounded to the nearest.
pub fn compare_number(v: &Js) -> f64 {
    match v {
        Js::BigInt(digits) => digits.parse().unwrap_or(f64::NAN),
        _ => to_number(v).unwrap_or(f64::NAN),
    }
}

/// `uint8Array[i] = v`.
pub fn to_uint8(v: &Js) -> Result<u8, String> {
    Ok(js_value::ops::to_uint8(to_number(v)?))
}

/// `a === b` for a value and a number.
pub fn is_number(v: &Js, n: f64) -> bool {
    matches!(v, Js::Number(x) if *x == n)
}

/// The bytes `TextDecoder.decode(v)` reads, or its `TypeError` for anything else.
pub fn buffer_source(v: &Js) -> Result<&[u8], String> {
    match v {
        Js::Bytes(data) | Js::Buffer(data) => Ok(data),
        _ => Err(
            "TypeError: The \"input\" argument must be an instance of ArrayBuffer or ArrayBufferView"
                .into(),
        ),
    }
}

/// `TextDecoder` (UTF-8, replacement characters, a leading BOM dropped).
pub fn utf8_decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}

/// `data.slice(start, end)` on a byte array, string or array; `end` past the length clamps.
pub fn slice(v: &Js, start: usize, end: Option<usize>) -> Result<Js, String> {
    slice_of(v, start, end, "binary")
}

/// `name.slice(start, end)` with the parameter name the original's function uses.
pub fn slice_of(v: &Js, start: usize, end: Option<usize>, name: &str) -> Result<Js, String> {
    js_value::ops::check_readable(v, "slice")?;
    fn cut<T: Clone>(items: &[T], start: usize, end: Option<usize>) -> Vec<T> {
        let end = end.unwrap_or(items.len()).min(items.len());
        items.get(start.min(end)..end).unwrap_or_default().to_vec()
    }
    Ok(match v {
        Js::Bytes(data) => Js::Bytes(cut(data, start, end)),
        Js::Buffer(data) => Js::Buffer(cut(data, start, end)),
        Js::String(u) => Js::String(cut(u, start, end)),
        Js::Array(items) => Js::Array(cut(items, start, end)),
        _ => return Err(format!("TypeError: {name}.slice is not a function")),
    })
}
