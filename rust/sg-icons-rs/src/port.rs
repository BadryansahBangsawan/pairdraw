//! The Rust port of the pure helpers in `packages/scene-graph/src/icons/`: the layer name an icon
//! is placed with. Exports that read a `SceneNode` stay in TypeScript.
//!
//! The originals run as plain JavaScript: `name.slice(name.indexOf(':') + 1)` works on strings,
//! by UTF-16 code unit, and on arrays, by item; anything else has no such methods.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

const COLON: u16 = b':' as u16;

/// `name.slice(name.indexOf(':') + 1)`.
fn layer_name(name: &Value) -> Result<Value, String> {
    if let Some(units) = js::string_units(name) {
        let start = units.iter().position(|u| *u == COLON).map_or(0, |i| i + 1);
        return Ok(js::utf16_string(&units[start..]));
    }
    match name {
        Value::Array(items) => {
            let colon = Value::String(":".into());
            let start = items
                .iter()
                .position(|item| *item == colon)
                .map_or(0, |i| i + 1);
            Ok(Value::Array(items[start..].to_vec()))
        }
        _ => Err("TypeError: name.slice is not a function".into()),
    }
}

/// `String(value)` for the values a template literal meets here.
fn to_text(value: &Value) -> Vec<u16> {
    if let Some(units) = js::string_units(value) {
        return units;
    }
    let text = match value {
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|item| match item {
                    Value::Null => String::new(),
                    _ if js::is_undefined(item) => String::new(),
                    _ => String::from_utf16_lossy(&to_text(item)),
                })
                .collect();
            parts.join(",")
        }
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        _ if js::is_undefined(value) => "undefined".into(),
        _ => match js::as_number(value) {
            Some(n) => js::number_to_string(n),
            None => "[object Object]".into(),
        },
    };
    text.encode_utf16().collect()
}

/// Port of `isNamedIcon` (`icons/model.ts:31`): `icon.options === undefined`. A null icon
/// throws, as reading `options` off null does.
pub fn is_named_icon(icon: serde_json::Value) -> Result<bool, String> {
    match icon {
        serde_json::Value::Object(object) => Ok(object.get("options").is_none()),
        serde_json::Value::Null => {
            Err("TypeError: Cannot read properties of null (reading 'options')".into())
        }
        _ => Ok(true),
    }
}

/// Port of `iconLayerName` (`packages/scene-graph/src/icons/model.ts:36`).
pub fn icon_layer_name(name: Value) -> Result<Value, String> {
    layer_name(&name)
}

/// Port of `isPlacedIconName` (`packages/scene-graph/src/icons/model.ts:44`).
pub fn is_placed_icon_name(layer_name_value: Value, name: Value) -> Result<bool, String> {
    let placed = layer_name(&name)?;
    let Some(layer) = js::string_units(&layer_name_value) else {
        return Ok(false);
    };
    if js::string_units(&placed).is_some_and(|p| p == layer) {
        return Ok(true);
    }
    let mut legacy: Vec<u16> = "Icon / ".encode_utf16().collect();
    legacy.extend(to_text(&name));
    Ok(layer == legacy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_icons_by_their_set_name() {
        assert_eq!(icon_layer_name(json!("mdi:cat")), Ok(json!("cat")));
        assert_eq!(icon_layer_name(json!("cat")), Ok(json!("cat")));
        assert_eq!(
            is_placed_icon_name(json!("Icon / mdi:cat"), json!("mdi:cat")),
            Ok(true)
        );
        assert_eq!(
            is_placed_icon_name(json!("dog"), json!("mdi:cat")),
            Ok(false)
        );
        assert!(icon_layer_name(json!(3)).is_err());
    }
}
