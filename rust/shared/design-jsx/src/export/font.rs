//! `export/font.ts`: a text's or span's font settings as props.

use js_value::{JsObject, JsValue, ops};

use crate::values::{get, is_undefined, prop};

/// `String(key)`.
fn key_text(value: &JsValue) -> Result<String, String> {
    Ok(String::from_utf16_lossy(&ops::to_js_string(value)?))
}

/// `list.map(...)` on a value: its items, or the `TypeError` for a value without `map`.
fn mapped<'a>(value: &'a JsValue, name: &str) -> Result<&'a [JsValue], String> {
    match value {
        JsValue::Array(items) => Ok(items),
        _ => Err(format!("TypeError: {name}.map is not a function")),
    }
}

/// `({ key }) => ...` on an item: its member, or the `TypeError` of destructuring `null` or `undefined`.
fn destructure(item: &JsValue, key: &str) -> Result<JsValue, String> {
    match item {
        JsValue::Null => Err(format!(
            "TypeError: Cannot destructure property '{key}' of 'object null' as it is null."
        )),
        JsValue::Undefined => Err(format!(
            "TypeError: Cannot destructure property '{key}' of 'undefined' as it is undefined."
        )),
        _ => get(item, key),
    }
}

/// `collectFontSettingProps(style, props)`.
///
/// # Errors
/// The `TypeError` of a malformed setting.
pub fn collect_font_setting_props(style: &JsValue, props: &mut Vec<JsValue>) -> Result<(), String> {
    let features = get(style, "fontFeatures")?;
    if ops::truthy(&features) {
        let mut entries = JsObject::new();
        for item in mapped(&features, "style.fontFeatures")? {
            let tag = destructure(item, "tag")?;
            let JsValue::String(units) = &tag else {
                return Err("TypeError: tag.toLowerCase is not a function".into());
            };
            let lowered = String::from_utf16_lossy(units).to_lowercase();
            entries.insert(lowered.as_str(), destructure(item, "enabled")?);
        }
        props.push(prop("fontFeatures", JsValue::Object(entries)));
    }
    let variations = get(style, "fontVariations")?;
    if ops::truthy(&variations) {
        let mut entries = JsObject::new();
        for item in mapped(&variations, "style.fontVariations")? {
            let axis = key_text(&destructure(item, "axis")?)?;
            entries.insert(axis.as_str(), destructure(item, "value")?);
        }
        props.push(prop("fontVariations", JsValue::Object(entries)));
    }
    let language = get(style, "textLanguage")?;
    if !is_undefined(&language) {
        props.push(prop("lang", language));
    }
    Ok(())
}
