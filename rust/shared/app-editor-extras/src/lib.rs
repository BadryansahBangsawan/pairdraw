//! `src/app/editor/**` app logic for the native Pairdraw app (milestone 4, slice U2, logic part):
//! fonts, preparation, links, place, images, variations, scale, selection, pen and frame presets.
//!
//! Plain library crate (ADR-026): no Slint, no Vue, no bindings. Vue state (`ref`, `watch`,
//! `computed`, `onScopeDispose`) becomes plain structs or seams; files that are only Vue/DOM
//! wiring are skipped with a reason in `rust/target/lanes/lane-U2L.md`. The pure and graph-backed
//! rules follow the TS app at `003ed1ce49`, proven by `diff` through `rust/app-editor-extras-rs`.

#![forbid(unsafe_code)]

pub mod fonts;
pub mod frame_presets;
pub mod images;
pub mod links;
pub mod pen;
pub mod place;
pub mod preparation;
pub mod scale;
pub mod selection;
pub mod variations;

pub use core_editor::Editor;
pub use scene_graph;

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
pub use frame_presets::{
    FramePresetCategoryLabelKey, find_frame_resize_preset, frame_preset_categories,
    frame_resize_preset_categories, frame_resize_presets,
};
