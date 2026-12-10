//! `encode(value)` of the parity codec for the plain values the exports return: `undefined`,
//! `null`, booleans, numbers, strings, lists, objects and maps.

use js_value::JsValue;
use sg_script::encode::{UNDEFINED, enc_num, enc_units};

pub fn encode(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => UNDEFINED.to_owned(),
        JsValue::Null => "null".to_owned(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => enc_num(*n),
        JsValue::String(units) => enc_units(units),
        JsValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(encode).collect();
            format!("[{}]", parts.join(","))
        }
        JsValue::Object(object) => {
            let parts: Vec<String> = object
                .iter()
                .map(|(key, item)| format!("{}:{}", enc_units(key), encode(item)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        JsValue::Map(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(key, item)| format!("[{},{}]", encode(key), encode(item)))
                .collect();
            format!("{{\"$map\":[{}]}}", parts.join(","))
        }
        // The exports return no sets, bytes, bigints or dates.
        _ => UNDEFINED.to_owned(),
    }
}
