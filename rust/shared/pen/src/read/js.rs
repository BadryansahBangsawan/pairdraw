//! JavaScript-object helpers the reader edits `.pen` nodes and scene nodes with, as the TS reader
//! reads and assigns plain objects.
//!
//! JavaScript strings are UTF-16 and may hold lone surrogates, which a Rust `String` cannot. The
//! helpers here read strings into `String`s losslessly by spelling such a unit as U+FDD0 (a
//! noncharacter) and four lowercase hex digits ([`units_text`]), and write them back exactly
//! ([`text_units`]); error messages use the same spelling (`scene_graph::types::spell_units`).

use js_value::ops::{string_to_number, to_js_string};
use js_value::{JsObject, JsValue};

/// UTF-16 code units as a `String`, lone surrogates (and the mark) spelled with the mark.
pub fn units_text(units: &[u16]) -> String {
    scene_graph::types::spell_units(units)
}

/// The UTF-16 code units of a `String` [`units_text`] made, exactly.
pub fn text_units(text: &str) -> Vec<u16> {
    scene_graph::types::read_spelled(text)
}

/// A graph id or name from a `String` [`units_text`] made.
pub fn key(text: &str) -> scene_graph::types::JsString {
    scene_graph::types::JsString(text_units(text))
}

fn object_get<'a>(o: &'a JsObject, key: &str) -> Option<&'a JsValue> {
    o.get(&text_units(key)[..])
}

/// `value[key]`, or `None` when it is missing or `undefined`.
pub fn get<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(o) => object_get(o, key).filter(|v| !matches!(v, JsValue::Undefined)),
        _ => None,
    }
}

/// `value[key]` unless it is `undefined` or `null` (what `??` keeps).
pub fn given<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    get(value, key).filter(|v| !matches!(v, JsValue::Null))
}

pub fn text(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(s) => Some(units_text(s)),
        _ => None,
    }
}

/// `value[key]` when it is a string.
pub fn text_at(value: &JsValue, key: &str) -> Option<String> {
    get(value, key).and_then(text)
}

pub fn number_at(value: &JsValue, key: &str) -> Option<f64> {
    match get(value, key) {
        Some(JsValue::Number(n)) => Some(*n),
        _ => None,
    }
}

pub fn array_at<'a>(value: &'a JsValue, key: &str) -> Option<&'a [JsValue]> {
    match get(value, key) {
        Some(JsValue::Array(items)) => Some(items),
        _ => None,
    }
}

pub fn s(text: &str) -> JsValue {
    JsValue::String(text_units(text))
}

pub fn n(x: f64) -> JsValue {
    JsValue::Number(x)
}

/// An object from its entries, in order.
pub fn obj(entries: Vec<(&str, JsValue)>) -> JsValue {
    let mut o = JsObject::new();
    for (k, v) in entries {
        o.insert(&text_units(k)[..], v);
    }
    JsValue::Object(o)
}

/// `target[key] = value`.
pub fn set(target: &mut JsValue, key: &str, value: JsValue) {
    if let JsValue::Object(o) = target {
        o.insert(&text_units(key)[..], value);
    }
}

/// `Number(text)` for a string.
pub fn number_of_text(text: &str) -> f64 {
    let units: Vec<u16> = text.encode_utf16().collect();
    string_to_number(&units)
}

/// `String(value)`.
pub fn js_string(value: &JsValue) -> String {
    to_js_string(value)
        .map(|u| units_text(&u))
        .unwrap_or_default()
}

/// `JSON.stringify(value)` of a JSON value.
pub fn stringify(value: &JsValue) -> String {
    String::from_utf16_lossy(&js_json::stringify(&js_value::to_json(value)))
}

/// `Object.keys(value)` of a plain object.
pub fn keys(value: &JsValue) -> Vec<String> {
    match value {
        JsValue::Object(o) => o.keys().map(units_text).collect(),
        _ => Vec::new(),
    }
}

/// `Object.entries(value)` of a plain object.
pub fn entries(value: &JsValue) -> Vec<(String, &JsValue)> {
    match value {
        JsValue::Object(o) => o.iter().map(|(k, v)| (units_text(k), v)).collect(),
        _ => Vec::new(),
    }
}

/// A color object `{r, g, b, a}`.
pub fn color(r: f64, g: f64, b: f64, a: f64) -> JsValue {
    obj(vec![("r", n(r)), ("g", n(g)), ("b", n(b)), ("a", n(a))])
}

pub fn black() -> JsValue {
    color(0.0, 0.0, 0.0, 1.0)
}

/// `parseColor(text)` of the scene graph.
pub fn parse_color(text: &str) -> JsValue {
    let parsed = sg_color::parse_color(text.to_owned(), None).unwrap_or_default();
    let channel = |k: &str| {
        parsed
            .get(k)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
    };
    color(channel("r"), channel("g"), channel("b"), channel("a"))
}

/// `value` as `JsValue`, from serde JSON.
pub fn from_serde(value: &serde_json::Value) -> JsValue {
    js_value::from_marker_json(&value.to_string()).unwrap_or(JsValue::Null)
}
