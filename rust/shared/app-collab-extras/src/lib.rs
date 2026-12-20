//! App logic of comments, the prototype panel and design memory for the native Pairdraw app
//! (milestone 4, slice U4, logic part).
//!
//! Plain library crate (ADR-026): no Slint, no Vue, no bindings. The pure and graph-backed rules
//! follow the TS app at `003ed1ce49`; the pure pieces are proven by `diff` through
//! `rust/app-collab-extras-rs`. Vue-only state wiring (`use*.ts` composables) is ported by the UI
//! slice over these functions and `core-editor`.

pub mod comments;
pub mod design_memory;
pub mod prototype;

pub use core_editor::Editor;

/// Converts a JSON value to the shared JavaScript value model.
pub fn to_js(value: &serde_json::Value) -> js_value::JsValue {
    use js_value::JsValue;
    match value {
        serde_json::Value::Null => JsValue::Null,
        serde_json::Value::Bool(flag) => JsValue::Bool(*flag),
        serde_json::Value::Number(number) => JsValue::Number(number.as_f64().unwrap_or(f64::NAN)),
        serde_json::Value::String(text) => JsValue::String(text.encode_utf16().collect()),
        serde_json::Value::Array(items) => JsValue::Array(items.iter().map(to_js).collect()),
        serde_json::Value::Object(map) => {
            let mut object = js_value::JsObject::new();
            for (key, item) in map {
                object.insert(key, to_js(item));
            }
            JsValue::Object(object)
        }
    }
}

/// `Number.prototype.toString()` as V8 writes it (`5e-324`, `1e+21`, `0` for `-0`).
pub fn number_to_string(value: f64) -> String {
    js_json::number_to_string(value)
}

/// `JSON.stringify` as V8 writes it: numbers print as JavaScript numbers, object keys keep
/// JavaScript's order and strings escape lone surrogates.
pub fn json_stringify(value: &serde_json::Value) -> String {
    let json = js_value::to_json(&to_js(value));
    let units = js_json::stringify(&json);
    String::from_utf16_lossy(&units)
}

/// Converts a shared JavaScript value back to JSON.
pub fn from_js(value: &js_value::JsValue) -> serde_json::Value {
    use js_value::JsValue;
    match value {
        JsValue::Null | JsValue::Undefined => serde_json::Value::Null,
        JsValue::Bool(flag) => serde_json::Value::Bool(*flag),
        JsValue::Number(number) => serde_json::Number::from_f64(*number)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        JsValue::String(units) => serde_json::Value::String(String::from_utf16_lossy(units)),
        JsValue::Array(items) => serde_json::Value::Array(items.iter().map(from_js).collect()),
        JsValue::Object(object) => {
            let mut map = serde_json::Map::new();
            for (key, item) in object.iter() {
                map.insert(String::from_utf16_lossy(key), from_js(item));
            }
            serde_json::Value::Object(map)
        }
        _ => serde_json::Value::Null,
    }
}
