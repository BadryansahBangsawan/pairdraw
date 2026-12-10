//! The Rust port of `packages/core/src/editor/clipboard/`.
//!
//! Only the plain-value checks of `conflicts.ts`: everything that reads a `SceneGraph`, a
//! `SceneNode` or the editor stays in TypeScript.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};

fn to_js(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

/// `[...value]`, or the `TypeError` spreading a value that is not iterable throws.
fn spread(value: &JsValue, name: &str) -> Result<Vec<JsValue>, String> {
    Ok(match value {
        JsValue::Array(items) | JsValue::Set(items) => items.clone(),
        JsValue::String(units) => {
            let mut out = Vec::new();
            let mut i = 0;
            while i < units.len() {
                let pair = (0xD800..0xDC00).contains(&units[i])
                    && units
                        .get(i + 1)
                        .is_some_and(|u| (0xDC00..0xE000).contains(u));
                let n = if pair { 2 } else { 1 };
                out.push(JsValue::String(units[i..i + n].to_vec()));
                i += n;
            }
            out
        }
        JsValue::Map(entries) => entries
            .iter()
            .map(|(k, v)| JsValue::Array(vec![k.clone(), v.clone()]))
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|b| JsValue::Number(f64::from(*b)))
            .collect(),
        _ => return Err(format!("TypeError: {name} is not iterable")),
    })
}

/// `value > 0`.
fn above_zero(value: &JsValue) -> Result<bool, String> {
    Ok(match value {
        JsValue::BigInt(digits) => !digits.starts_with('-') && digits != "0",
        _ => ops::to_number(value)? > 0.0,
    })
}

/// Port of `addsRenamed` (`packages/core/src/editor/clipboard/conflicts.ts:61`).
pub fn adds_renamed(choice: Option<serde_json::Value>, source_id: String) -> Result<bool, String> {
    let Some(choice) = choice else {
        return Ok(false);
    };
    let choice = to_js(&choice)?;
    if ops::nullish(&choice) {
        return Ok(false);
    }
    let resolutions = ops::get(&choice, "resolutions")?;
    if ops::nullish(&resolutions) {
        return Ok(false);
    }
    let resolution = ops::get(&resolutions, &source_id)?;
    Ok(ops::strict_equals(
        &resolution,
        &JsValue::string("add-renamed"),
    ))
}

/// Port of `clipboardImportHasDependencies` (`packages/core/src/editor/clipboard/conflicts.ts:168`).
pub fn clipboard_import_has_dependencies(plan: serde_json::Value) -> Result<bool, String> {
    let plan = to_js(&plan)?;
    let collections = ops::get(&plan, "collections")?;
    if above_zero(&ops::get(&collections, "length")?)? {
        return Ok(true);
    }
    let styles = ops::get(&plan, "styles")?;
    above_zero(&ops::get(&styles, "length")?)
}

/// Port of `clipboardImportHasConflicts` (`packages/core/src/editor/clipboard/conflicts.ts:173`).
pub fn clipboard_import_has_conflicts(plan: serde_json::Value) -> Result<bool, String> {
    let plan = to_js(&plan)?;
    let mut dependencies = spread(&ops::get(&plan, "collections")?, "plan.collections")?;
    dependencies.extend(spread(&ops::get(&plan, "styles")?, "plan.styles")?);
    for dependency in &dependencies {
        if !ops::strict_equals(&ops::get(dependency, "existing")?, &JsValue::Null) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_resolution() {
        let choice = json!({"mode": "import", "resolutions": {"c1": "add-renamed"}});
        assert_eq!(adds_renamed(Some(choice.clone()), "c1".into()), Ok(true));
        assert_eq!(adds_renamed(Some(choice), "c2".into()), Ok(false));
        assert_eq!(adds_renamed(None, "c1".into()), Ok(false));
    }

    #[test]
    fn finds_dependencies_and_conflicts() {
        let plan = json!({"collections": [{"id": "c", "existing": null}], "styles": []});
        assert_eq!(clipboard_import_has_dependencies(plan.clone()), Ok(true));
        assert_eq!(clipboard_import_has_conflicts(plan), Ok(false));
        let clash = json!({"collections": [], "styles": [{"existing": {"id": "x"}}]});
        assert_eq!(clipboard_import_has_conflicts(clash), Ok(true));
        assert!(clipboard_import_has_conflicts(json!({"collections": []})).is_err());
    }
}
