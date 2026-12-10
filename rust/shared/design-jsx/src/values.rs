//! Small builders for the plain values the readers return, and `Math.round`.

use js_value::{JsObject, JsValue};
use scene_graph::types::{Color, Field, JsString};

/// A string value.
#[must_use]
pub fn s(text: &str) -> JsValue {
    JsValue::string(text)
}

/// A number value.
#[must_use]
pub fn n(value: f64) -> JsValue {
    JsValue::Number(value)
}

/// A `[name, value]` prop.
#[must_use]
pub fn prop(name: &str, value: JsValue) -> JsValue {
    JsValue::Array(vec![s(name), value])
}

/// An object from `(key, value)` pairs, in order.
#[must_use]
pub fn object<const N: usize>(entries: [(&str, JsValue); N]) -> JsValue {
    let mut out = JsObject::new();
    for (key, value) in entries {
        out.insert(key, value);
    }
    JsValue::Object(out)
}

/// A field that may be missing, as the number or string a read gives: `undefined` when it is.
#[must_use]
pub fn number_field(field: &Field<f64>) -> JsValue {
    field
        .value()
        .map_or(JsValue::Undefined, |v| JsValue::Number(*v))
}

/// A string field as a value.
#[must_use]
pub fn string_field(field: &Field<JsString>) -> JsValue {
    field
        .value()
        .map_or(JsValue::Undefined, |v| JsValue::String(v.0.clone()))
}

/// `Math.round(x)`: halves round up.
#[must_use]
pub fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// A color as the plain `{r, g, b, a}` object the color helpers read.
#[must_use]
pub fn color_json(color: &Color) -> serde_json::Value {
    serde_json::json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a })
}

/// `colorToHex(color)`.
///
/// # Errors
/// The color helper's error.
pub fn hex(color: &Color) -> Result<String, String> {
    sg_color::color_to_hex(color_json(color))
}

// ---- dynamic values: a node, a paint or an effect as the plain object the TS code reads --------

use js_value::ops;

/// `a === b`.
#[must_use]
pub fn eq(a: &JsValue, b: &JsValue) -> bool {
    ops::strict_equals(a, b)
}

/// `a !== b`.
#[must_use]
pub fn ne(a: &JsValue, b: &JsValue) -> bool {
    !ops::strict_equals(a, b)
}

/// `value === undefined`.
#[must_use]
pub fn is_undefined(value: &JsValue) -> bool {
    matches!(value, JsValue::Undefined)
}

/// A node as the plain object its canonical text spells: sorted keys, absent keys missing.
///
/// # Errors
/// A canonical text that is not marker JSON.
pub fn node_value(node: &scene_graph::types::SceneNode) -> Result<JsValue, String> {
    js_value::from_marker_json(&scene_graph::types::encode_node(node))
}

/// `value[key]`, with the `TypeError` JS throws for `undefined` and `null`.
///
/// # Errors
/// The `TypeError`.
pub fn get(value: &JsValue, key: &str) -> Result<JsValue, String> {
    ops::get(value, key)
}

/// `value[key]` as text, for an enum value.
#[must_use]
pub fn as_text(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// An enum's lowercase spelling (`lowercaseEnum(...).print`); `undefined` for no value.
#[must_use]
pub fn print_lower(value: &JsValue) -> JsValue {
    as_text(value).map_or(JsValue::Undefined, |text| s(&text.to_lowercase()))
}

/// `helperCall(helper, ...args)`: trailing `undefined` arguments dropped, the rest `null`.
#[must_use]
pub fn helper_call(helper: &str, args: Vec<JsValue>) -> JsValue {
    let last = args.iter().rposition(|arg| !is_undefined(arg));
    let kept: Vec<JsValue> = args
        .into_iter()
        .take(last.map_or(0, |at| at + 1))
        .map(|arg| {
            if is_undefined(&arg) {
                JsValue::Null
            } else {
                arg
            }
        })
        .collect();
    object([("$helper", s(helper)), ("args", JsValue::Array(kept))])
}

/// `options(entries)`: the entries, or `undefined` when every value is.
#[must_use]
pub fn options<const N: usize>(entries: [(&str, JsValue); N]) -> JsValue {
    if entries.iter().all(|(_, value)| is_undefined(value)) {
        JsValue::Undefined
    } else {
        object(entries)
    }
}

/// `plainValue(value)`: plain scene data as a prop value, `undefined` object fields left out.
///
/// # Errors
/// The `TypeError` for a value JSX cannot write back.
pub fn plain_value(value: &JsValue) -> Result<JsValue, String> {
    match value {
        JsValue::Null | JsValue::String(_) | JsValue::Bool(_) => Ok(value.clone()),
        JsValue::Number(x) if x.is_finite() => Ok(value.clone()),
        JsValue::Array(items) => items
            .iter()
            .map(plain_value)
            .collect::<Result<Vec<_>, _>>()
            .map(JsValue::Array),
        JsValue::Object(object) => {
            let mut out = JsObject::new();
            for key in object.keys() {
                let Some(item) = object.get(key) else {
                    continue;
                };
                if !is_undefined(item) {
                    out.insert(key, plain_value(item)?);
                }
            }
            Ok(JsValue::Object(out))
        }
        JsValue::Map(_) | JsValue::Set(_) | JsValue::Date(_) => {
            Ok(JsValue::Object(JsObject::new()))
        }
        other => Err(format!(
            "TypeError: Cannot write a {} value as JSX",
            ops::type_of(other)
        )),
    }
}

/// The items of an array value.
#[must_use]
pub fn items(value: &JsValue) -> &[JsValue] {
    match value {
        JsValue::Array(items) => items,
        _ => &[],
    }
}
