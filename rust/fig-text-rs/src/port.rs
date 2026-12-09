//! The Rust port of `packages/fig/src/node-change/text/`, with the paragraph helpers of
//! `packages/scene-graph/src/text/paragraphs.ts` it calls.
//!
//! The originals are typed, but run as plain JavaScript, so arguments of any shape reach them;
//! `jsv` holds what JavaScript does with such values.

#![forbid(unsafe_code)]

mod jsv;

use jsv::{Res, defined, number_of, prop, strict_equals, to_number, truthy};
use serde_json::{Map, Value, json};

use crate::js;

/// `TEXT_PARAGRAPH_SPACING_FIELDS` (`packages/scene-graph/src/text/paragraphs.ts:52`).
const SPACING_FIELDS: [&str; 3] = ["listSpacing", "paragraphSpacing", "paragraphIndent"];

/// `MAX_LIST_INDENTATION` (`packages/scene-graph/src/text/paragraphs.ts:15`).
const MAX_LIST_INDENTATION: f64 = 5.0;

fn or_undefined(v: Option<Value>) -> Value {
    v.unwrap_or_else(js::undefined)
}

/// `Math.max(lo, Math.min(MAX_LIST_INDENTATION, Math.round(n)))`, NaN staying NaN.
fn clamp_indentation(n: f64, lo: f64) -> f64 {
    let r = js::math_round(n);
    if r.is_nan() {
        r
    } else {
        r.min(MAX_LIST_INDENTATION).max(lo)
    }
}

/// `SameValueZero`, as `Map` keys compare.
fn same_value_zero(a: Option<&Value>, b: Option<&Value>) -> bool {
    let nan = |v: Option<&Value>| v.and_then(number_of).is_some_and(f64::is_nan);
    (nan(a) && nan(b)) || strict_equals(a, b)
}

/// One paragraph style, before trimming.
fn paragraph_style(line: &Value, by_id: &[(Option<Value>, Value)]) -> Res<Map<String, Value>> {
    let line = defined(line);
    let list_type = match prop(line, "lineType")?.as_ref().and_then(Value::as_str) {
        Some("ORDERED_LIST") => "ORDERED",
        Some("UNORDERED_LIST") => "UNORDERED",
        _ => "NONE",
    };
    let level = prop(line, "indentationLevel")?
        .filter(|v| !v.is_null())
        .unwrap_or_else(|| json!(0));
    let indentation = if list_type == "NONE" {
        level
    } else {
        js::number(clamp_indentation(to_number(Some(&level))?, 1.0))
    };
    let mut style = Map::new();
    style.insert("listType".into(), json!(list_type));
    style.insert("indentation".into(), indentation);
    let style_id = prop(line, "styleId")?;
    let entry = if truthy(style_id.as_ref()) {
        by_id
            .iter()
            .rev()
            .find(|(key, _)| same_value_zero(key.as_ref(), style_id.as_ref()))
            .map(|(_, entry)| entry)
    } else {
        None
    };
    for field in SPACING_FIELDS {
        let value = match entry.and_then(defined) {
            None | Some(Value::Null) => None,
            entry => prop(entry, field)?,
        };
        if let Some(value) = value {
            style.shift_remove(field);
            style.insert(field.into(), value);
        }
    }
    Ok(style)
}

/// Port of `importParagraphStyles` (`packages/fig/src/node-change/text/lines.ts:36`).
pub fn import_paragraph_styles(
    lines: Option<Value>,
    overrides: Value,
) -> Result<Vec<Value>, String> {
    let lines = lines.filter(|l| !js::is_undefined(l));
    if !truthy(lines.as_ref()) {
        return Ok(Vec::new());
    }
    let overrides = defined(&overrides).cloned().unwrap_or_else(|| json!([]));
    let Value::Array(overrides) = overrides else {
        return Err("TypeError: overrides.map is not a function".into());
    };
    let mut by_id = Vec::new();
    for entry in overrides {
        by_id.push((prop(defined(&entry), "styleID")?, entry));
    }
    let Some(Value::Array(lines)) = lines else {
        return Err("TypeError: lines.map is not a function".into());
    };
    let mut styles = Vec::new();
    for line in &lines {
        styles.push(paragraph_style(line, &by_id)?);
    }
    // `trimParagraphStyles` (`packages/scene-graph/src/text/paragraphs.ts:116`).
    while let Some(last) = styles.last() {
        let plain = last["listType"] == "NONE"
            && strict_equals(Some(&last["indentation"]), Some(&json!(0)))
            && SPACING_FIELDS.iter().all(|f| !last.contains_key(*f));
        if !plain {
            break;
        }
        styles.pop();
    }
    Ok(styles.into_iter().map(Value::Object).collect())
}

/// Port of `mapTextDecoration` (`packages/fig/src/node-change/text/values.ts:4`).
pub fn map_text_decoration(d: Option<String>) -> Result<String, String> {
    let known = |d: &&str| matches!(*d, "UNDERLINE" | "STRIKETHROUGH");
    Ok(d.as_deref().filter(known).unwrap_or("NONE").into())
}

fn read(v: &Value, key: &str) -> Res<Option<Value>> {
    match defined(v) {
        None | Some(Value::Null) => Ok(None),
        v => prop(v, key),
    }
}

fn is_auto(lh: &Value) -> Res<bool> {
    let units = read(lh, "units")?;
    Ok(units.as_ref().and_then(Value::as_str) == Some("PERCENT")
        && read(lh, "value")?.as_ref().and_then(number_of) == Some(100.0))
}

/// Port of `isFigmaAutoLineHeight` (`packages/fig/src/node-change/text/values.ts:18`).
pub fn is_figma_auto_line_height(lh: Option<Value>) -> Result<bool, String> {
    is_auto(&lh.unwrap_or_else(js::undefined))
}

fn length(value: Value, unit: &str) -> Value {
    json!({ "value": value, "unit": unit })
}

/// Port of `convertLineHeight` (`packages/fig/src/node-change/text/values.ts:26`).
pub fn convert_line_height(lh: Option<Value>) -> Result<Value, String> {
    let lh = lh.unwrap_or_else(js::undefined);
    if !truthy(defined(&lh)) || is_auto(&lh)? {
        return Ok(Value::Null);
    }
    let value = || -> Res<Value> { Ok(or_undefined(read(&lh, "value")?)) };
    Ok(match read(&lh, "units")?.as_ref().and_then(Value::as_str) {
        Some("PIXELS") => length(value()?, "PIXELS"),
        Some("PERCENT") => length(value()?, "PERCENT"),
        Some("RAW") => length(js::number(to_number(Some(&value()?))? * 100.0), "PERCENT"),
        _ => Value::Null,
    })
}

/// Port of `convertLetterSpacing` (`packages/fig/src/node-change/text/values.ts:35`).
pub fn convert_letter_spacing(ls: Option<Value>) -> Result<Value, String> {
    let ls = ls.unwrap_or_else(js::undefined);
    if !truthy(defined(&ls)) {
        return Ok(length(json!(0), "PERCENT"));
    }
    let value = or_undefined(read(&ls, "value")?);
    let pixels = read(&ls, "units")?.as_ref().and_then(Value::as_str) == Some("PIXELS");
    Ok(length(value, if pixels { "PIXELS" } else { "PERCENT" }))
}

fn figma_length(value: Value, units: &str) -> Value {
    json!({ "value": value, "units": units })
}

/// Port of `figmaLineHeight` (`packages/fig/src/node-change/text/values.ts:41`).
pub fn figma_line_height(line_height: Option<Value>) -> Result<Value, String> {
    let lh = line_height.unwrap_or_else(js::undefined);
    if !truthy(defined(&lh)) {
        return Ok(figma_length(json!(100), "PERCENT"));
    }
    let value = or_undefined(read(&lh, "value")?);
    if read(&lh, "unit")?.as_ref().and_then(Value::as_str) == Some("PIXELS") {
        return Ok(figma_length(value, "PIXELS"));
    }
    Ok(figma_length(
        js::number(to_number(Some(&value))? / 100.0),
        "RAW",
    ))
}

/// Port of `figmaLetterSpacing` (`packages/fig/src/node-change/text/values.ts:49`).
pub fn figma_letter_spacing(letter_spacing: Value) -> Result<Value, String> {
    let ls = defined(&letter_spacing);
    let value = or_undefined(prop(ls, "value")?);
    let unit = or_undefined(prop(ls, "unit")?);
    Ok(json!({ "value": value, "units": unit }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_and_lengths() {
        let lines = json!([{ "lineType": "ORDERED_LIST", "indentationLevel": 9, "styleId": 2 },
            { "lineType": "PLAIN" }]);
        let overrides = json!([{ "styleID": 2, "paragraphSpacing": 8 }]);
        assert_eq!(
            import_paragraph_styles(Some(lines), overrides),
            Ok(vec![
                json!({ "listType": "ORDERED", "indentation": 5, "paragraphSpacing": 8 })
            ])
        );
        let raw = json!({ "value": 1.5, "units": "RAW" });
        assert_eq!(
            convert_line_height(Some(raw)),
            Ok(json!({ "value": 150, "unit": "PERCENT" }))
        );
        let auto = json!({ "value": 100, "units": "PERCENT" });
        assert_eq!(convert_line_height(Some(auto)), Ok(Value::Null));
        assert_eq!(
            figma_line_height(None),
            Ok(json!({ "value": 100, "units": "PERCENT" }))
        );
        assert_eq!(map_text_decoration(Some("x".into())), Ok("NONE".into()));
    }
}
