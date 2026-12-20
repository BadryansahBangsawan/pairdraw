//! Design check and design token app logic for the native Pairdraw app (milestone 4, slice U3,
//! logic part): `src/app/editor/design-check/**` and `src/app/editor/tokens/**` at `003ed1ce49`.
//!
//! Plain library crate (ADR-026): no Slint, no Vue, no bindings. The Vue state wiring
//! (`ref`/`watch`, dialogs, file pickers, IDB storage, toasts and the clipboard) is exposed as
//! plain state structs and seams (traits) that the UI slice implements. The pure and
//! graph-backed rules are proven by `diff` through `rust/app-design-extras-rs`.

pub mod design_check;
pub mod report;
pub mod text;
pub mod tokens;
pub mod values;
pub mod zip;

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

/// Converts a shared JavaScript value back to JSON (an undefined member is dropped, as
/// `JSON.stringify` drops it).
pub fn from_js(value: &js_value::JsValue) -> serde_json::Value {
    let json = js_value::to_json(value);
    let units = js_json::stringify(&json);
    match js_json::parse(&units) {
        Some(js_json::Json::Null) | None => serde_json::Value::Null,
        Some(parsed) => json_to_value(&parsed),
    }
}

fn json_to_value(value: &js_json::Json) -> serde_json::Value {
    use serde_json::Value;
    match value {
        js_json::Json::Null => Value::Null,
        js_json::Json::Bool(flag) => Value::Bool(*flag),
        js_json::Json::Num(number) => {
            serde_json::Number::from_f64(*number).map_or(Value::Null, Value::Number)
        }
        js_json::Json::Str(units) => Value::String(String::from_utf16_lossy(units)),
        js_json::Json::Arr(items) => Value::Array(items.iter().map(json_to_value).collect()),
        js_json::Json::Obj(entries) => {
            let mut map = serde_json::Map::new();
            for (key, item) in entries {
                map.insert(String::from_utf16_lossy(key), json_to_value(item));
            }
            Value::Object(map)
        }
    }
}

/// `Number.prototype.toString()` as V8 writes it (`5e-324`, `1e+21`, `0` for `-0`).
pub fn number_to_string(value: f64) -> String {
    js_json::number_to_string(value)
}

/// `JSON.stringify` as V8 writes it: numbers print as JavaScript numbers, object keys keep their
/// order and strings escape lone surrogates.
pub fn json_stringify(value: &serde_json::Value) -> String {
    let json = js_value::to_json(&to_js(value));
    let units = js_json::stringify(&json);
    String::from_utf16_lossy(&units)
}
