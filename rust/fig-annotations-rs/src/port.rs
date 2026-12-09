//! The Rust port of `packages/fig/src/node-change/annotations.ts`: annotations, measurements and
//! annotation categories between `.fig` records and the scene graph.
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads, `??`,
//! `||` and `${}` do to them, so a malformed record fails, or passes through, where the original
//! does. Lookup tables read own keys only.

#![forbid(unsafe_code)]

mod figguid;
mod jsv;

use serde_json::{Map, Value, json};

use crate::js;
use figguid::{guid_to_string, string_to_guid};
use jsv::Kind;

/// Figma's annotation property names and the archive's enum names.
const PROPERTIES: [(&str, &str); 33] = [
    ("fills", "FILL"),
    ("strokes", "STROKE"),
    ("width", "WIDTH"),
    ("height", "HEIGHT"),
    ("minWidth", "MIN_WIDTH"),
    ("minHeight", "MIN_HEIGHT"),
    ("maxWidth", "MAX_WIDTH"),
    ("maxHeight", "MAX_HEIGHT"),
    ("strokeWeight", "STROKE_WIDTH"),
    ("cornerRadius", "CORNER_RADIUS"),
    ("effects", "EFFECT"),
    ("textStyleId", "TEXT_STYLE"),
    ("textAlignHorizontal", "TEXT_ALIGN_HORIZONTAL"),
    ("fontFamily", "FONT_FAMILY"),
    ("fontSize", "FONT_SIZE"),
    ("fontWeight", "FONT_WEIGHT"),
    ("lineHeight", "LINE_HEIGHT"),
    ("letterSpacing", "LETTER_SPACING"),
    ("itemSpacing", "STACK_SPACING"),
    ("padding", "STACK_PADDING"),
    ("layoutMode", "STACK_MODE"),
    ("alignItems", "STACK_ALIGNMENT"),
    ("opacity", "OPACITY"),
    ("mainComponent", "COMPONENT"),
    ("fontStyle", "FONT_STYLE"),
    ("gridRowGap", "GRID_ROW_GAP"),
    ("gridColumnGap", "GRID_COLUMN_GAP"),
    ("gridRowCount", "GRID_ROW_COUNT"),
    ("gridColumnCount", "GRID_COLUMN_COUNT"),
    ("gridRowAnchorIndex", "GRID_ROW_ANCHOR_INDEX"),
    ("gridColumnAnchorIndex", "GRID_COLUMN_ANCHOR_INDEX"),
    ("gridRowSpan", "GRID_ROW_SPAN"),
    ("gridColumnSpan", "GRID_COLUMN_SPAN"),
];

/// Preset categories: archive name, English label, colour.
const PRESETS: [(&str, &str, &str); 5] = [
    ("ACCESSIBILITY", "Accessibility", "teal"),
    ("BEHAVIOR", "Behavior", "orange"),
    ("CONTENT", "Content", "green"),
    ("DEVELOPMENT", "Development", "blue"),
    ("INTERACTION", "Interaction", "violet"),
];

/// Custom category colours: archive name, scene graph name.
const COLORS: [(&str, &str); 8] = [
    ("YELLOW", "yellow"),
    ("ORANGE", "orange"),
    ("RED", "red"),
    ("PINK", "pink"),
    ("VIOLET", "violet"),
    ("BLUE", "blue"),
    ("TEAL", "teal"),
    ("GREEN", "green"),
];

/// `table[key]` over `(key, value)` pairs, with the key converted as a property key is.
fn lookup<T: Copy>(table: &[T], key: &Value, k: impl Fn(T) -> &'static str) -> Option<T> {
    let key = jsv::to_js_string(key);
    table
        .iter()
        .copied()
        .find(|&entry| k(entry).encode_utf16().eq(key.iter().copied()))
}

/// `a ?? b`.
fn or_nullish(a: Value, b: Value) -> Value {
    if jsv::is_nullish(Some(&a)) { b } else { a }
}

/// `a || b`.
fn or_falsy(a: Value, b: Value) -> Value {
    if jsv::truthy(&a) { a } else { b }
}

/// `list.map(f)`, throwing as V8 does for a value without `map`.
fn map_array<T>(
    list: &Value,
    f: impl FnMut(&Value) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    match jsv::kind(list) {
        Kind::Arr => list.as_array().into_iter().flatten().map(f).collect(),
        Kind::Undefined | Kind::Null => Err(jsv::read_error(Some(list), "map")),
        _ => Err("TypeError: list.map is not a function".to_owned()),
    }
}

/// `a === b` for two reads; `same` when both read the same property, so an object is itself.
fn strictly_equal(a: &Value, b: &Value, same: bool) -> bool {
    let number = |v: &Value| js::as_number(v).filter(|_| jsv::kind(v) == Kind::Num);
    match (jsv::kind(a), jsv::kind(b)) {
        (Kind::Num, Kind::Num) => number(a) == number(b),
        (Kind::Str, Kind::Str) => js::string_units(a) == js::string_units(b),
        (Kind::Undefined, Kind::Undefined) | (Kind::Null, Kind::Null) => true,
        (Kind::Bool, Kind::Bool) => a == b,
        (ka, kb) => same && ka == kb,
    }
}

/// Port of `annotationFromChange` (`packages/fig/src/node-change/annotations.ts:94`).
pub fn annotation_from_change(change: Value) -> Result<Value, String> {
    let c = Some(&change);
    let label = or_nullish(jsv::get_value(c, "label")?, json!(""));
    let markdown = or_nullish(jsv::get_value(c, "labelV2")?, json!(""));
    let properties = or_nullish(jsv::get_value(c, "properties")?, json!([]));
    let names = map_array(&properties, |property| {
        let kind = jsv::get_value(Some(property), "type")?;
        if !jsv::truthy(&kind) || jsv::kind(&kind) != Kind::Str {
            return Ok(None);
        }
        Ok(lookup(&PROPERTIES, &kind, |(_, kiwi)| kiwi).map(|(name, _)| json!(name)))
    })?;
    let category = jsv::get_value(c, "categoryId")?;
    let category_id = if jsv::truthy(&category) {
        guid_to_string(&category)?
    } else {
        Value::Null
    };
    Ok(json!({
        "label": or_falsy(label.clone(), markdown.clone()),
        "labelMarkdown": or_falsy(markdown, label),
        "properties": names.into_iter().flatten().collect::<Vec<_>>(),
        "categoryId": category_id,
    }))
}

/// Port of `annotationToChange` (`packages/fig/src/node-change/annotations.ts:108`).
pub fn annotation_to_change(annotation: Value) -> Result<Value, String> {
    let a = Some(&annotation);
    let first = jsv::get_value(a, "label")?;
    let second = jsv::get_value(a, "labelMarkdown")?;
    // Which property each of `label` and `markdown` was read from.
    let (label, label_first) = if jsv::truthy(&first) {
        (first.clone(), true)
    } else {
        (second.clone(), false)
    };
    let (markdown, markdown_first) = if jsv::truthy(&second) {
        (second, false)
    } else {
        (first, true)
    };
    let properties = map_array(&jsv::get_value(a, "properties")?, |kind| {
        let kiwi = lookup(&PROPERTIES, kind, |(name, _)| name).map(|(_, kiwi)| json!(kiwi));
        Ok(json!({ "type": kiwi.unwrap_or_else(js::undefined) }))
    })?;
    let mut change = Map::new();
    change.insert("label".into(), label.clone());
    change.insert("properties".into(), Value::Array(properties));
    if !strictly_equal(&markdown, &label, label_first == markdown_first) {
        change.insert("labelV2".into(), markdown);
    }
    let category = jsv::get_value(a, "categoryId")?;
    if jsv::truthy(&category) {
        change.insert("categoryId".into(), string_to_guid(&category)?);
    }
    Ok(Value::Object(change))
}

/// `change[key] ? guidToString(change[key]) : ''`.
fn guid_or_empty(change: &Value, key: &str) -> Result<Value, String> {
    let guid = jsv::get_value(Some(change), key)?;
    if jsv::truthy(&guid) {
        guid_to_string(&guid)
    } else {
        Ok(json!(""))
    }
}

/// Port of `measurementFromChange` (`packages/fig/src/node-change/annotations.ts:132`).
pub fn measurement_from_change(change: Value) -> Result<Value, String> {
    let c = Some(&change);
    let id = guid_or_empty(&change, "id")?;
    let from = guid_or_empty(&change, "fromNode")?;
    let to = guid_or_empty(&change, "toNode")?;
    let field =
        |key: &str, default: Value| Ok::<_, String>(or_nullish(jsv::get_value(c, key)?, default));
    Ok(json!({
        "id": id,
        "fromNodeId": from,
        "toNodeId": to,
        "fromNodeSide": field("fromNodeSide", json!("TOP"))?,
        "toSameSide": jsv::get_value(c, "toSameSide")? == json!(true),
        "innerOffsetRelative": field("innerOffsetRelative", json!(0))?,
        "outerOffsetFixed": field("outerOffsetFixed", json!(0))?,
        "freeText": field("freeText", json!(""))?,
    }))
}

/// Port of `categoryFromChange` (`packages/fig/src/node-change/annotations.ts:177`).
pub fn category_from_change(change: Value) -> Result<Value, String> {
    let c = Some(&change);
    let preset = jsv::get_value(c, "preset")?;
    let preset = (jsv::truthy(&preset) && preset.as_str() != Some("NONE")).then_some(preset);
    let custom = jsv::get_value(c, "custom")?;
    let custom_field = |key: &str| -> Result<Value, String> {
        if jsv::is_nullish(Some(&custom)) {
            Ok(js::undefined())
        } else {
            jsv::get_value(Some(&custom), key)
        }
    };
    let id = guid_or_empty(&change, "id")?;
    let (label, color) = match &preset {
        Some(preset) => {
            let found = lookup(&PRESETS, preset, |(name, _, _)| name);
            (
                found.map_or_else(|| preset.clone(), |(_, label, _)| json!(label)),
                json!(found.map_or("yellow", |(_, _, color)| color)),
            )
        }
        None => {
            let label = or_nullish(custom_field("label")?, json!(""));
            let color = or_nullish(custom_field("color")?, json!(""));
            let found = lookup(&COLORS, &color, |(kiwi, _)| kiwi);
            (label, json!(found.map_or("yellow", |(_, color)| color)))
        }
    };
    let custom_color = custom_field("customColor")?;
    let custom_color = if jsv::truthy(&custom_color) {
        let cc = Some(&custom_color);
        json!({
            "r": jsv::get_value(cc, "r")?,
            "g": jsv::get_value(cc, "g")?,
            "b": jsv::get_value(cc, "b")?,
            "a": jsv::get_value(cc, "a")?,
        })
    } else {
        Value::Null
    };
    Ok(json!({
        "id": id,
        "label": label,
        "color": color,
        "isPreset": preset.is_some(),
        "customColor": custom_color,
    }))
}

/// Port of `categoryToChange` (`packages/fig/src/node-change/annotations.ts:199`).
pub fn category_to_change(category: Value) -> Result<Value, String> {
    let c = Some(&category);
    let id = string_to_guid(&jsv::get_value(c, "id")?)?;
    let is_preset = jsv::truthy(&jsv::get_value(c, "isPreset")?);
    let preset = if is_preset {
        let label = jsv::get_value(c, "label")?;
        let found = PRESETS
            .iter()
            .find(|(_, name, _)| label.as_str() == Some(name));
        found.map_or("NONE", |(kiwi, _, _)| kiwi)
    } else {
        "NONE"
    };
    let mut change = Map::new();
    change.insert("id".into(), id);
    change.insert("preset".into(), json!(preset));
    if !is_preset {
        let color = lookup(&COLORS, &jsv::get_value(c, "color")?, |(_, color)| color)
            .map_or_else(js::undefined, |(kiwi, _)| json!(kiwi));
        let mut custom = Map::new();
        custom.insert("color".into(), color);
        custom.insert("label".into(), jsv::get_value(c, "label")?);
        let custom_color = jsv::get_value(c, "customColor")?;
        if jsv::truthy(&custom_color) {
            custom.insert("customColor".into(), custom_color);
        }
        change.insert("custom".into(), Value::Object(custom));
    }
    Ok(Value::Object(change))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_labels_and_properties() {
        let change =
            json!({ "label": "a", "properties": [{ "type": "FILL" }, { "type": "X" }, {}] });
        assert_eq!(
            annotation_from_change(change),
            Ok(
                json!({ "label": "a", "labelMarkdown": "a", "properties": ["fills"], "categoryId": null })
            )
        );
        assert!(annotation_from_change(Value::Null).is_err());
    }

    #[test]
    fn writes_label_v2_only_when_it_differs() {
        let one = json!({ "label": "a", "labelMarkdown": "a", "properties": ["opacity"], "categoryId": "1:2" });
        assert_eq!(
            annotation_to_change(one),
            Ok(
                json!({ "label": "a", "properties": [{ "type": "OPACITY" }], "categoryId": { "sessionID": 1, "localID": 2 } })
            )
        );
        let nan = json!({ "label": { "$num": "NaN" }, "labelMarkdown": 0, "properties": [] });
        assert_eq!(
            annotation_to_change(nan),
            Ok(json!({ "label": 0, "properties": [], "labelV2": { "$num": "NaN" } }))
        );
    }

    #[test]
    fn categories_round_trip() {
        let preset = json!({ "id": { "sessionID": 1, "localID": 2 }, "preset": "CONTENT" });
        assert_eq!(
            category_from_change(preset),
            Ok(
                json!({ "id": "1:2", "label": "Content", "color": "green", "isPreset": true, "customColor": null })
            )
        );
        let custom = json!({ "id": "3:4", "label": "Mine", "color": "red", "isPreset": false, "customColor": null });
        assert_eq!(
            category_to_change(custom),
            Ok(
                json!({ "id": { "sessionID": 3, "localID": 4 }, "preset": "NONE", "custom": { "color": "RED", "label": "Mine" } })
            )
        );
    }
}
