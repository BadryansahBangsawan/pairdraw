//! The Rust port of the plain-value helpers of `packages/core/src/icons/`.
//!
//! Providers, the Iconify client and everything that takes a `SceneGraph` stay in TypeScript, and
//! so do the SVG extractors and `scalePathInfos`, whose paint, opacity and path parsing are ported
//! only in the napi crates `core-icons-svg-rs` and `sg-parse-path-rs`.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};
use serde_json::json;

use crate::js;

fn value(arg: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&arg.to_string())
}

/// Port of `createPathStroke` (`packages/core/src/icons/path-style.ts:16`).
pub fn create_path_stroke(
    color: serde_json::Value,
    weight: f64,
    stroke_cap: String,
    stroke_join: String,
) -> Result<serde_json::Value, String> {
    let cap = match stroke_cap.as_str() {
        "round" => "ROUND",
        "square" => "SQUARE",
        _ => "NONE",
    };
    let join = match stroke_join.as_str() {
        "round" => "ROUND",
        "bevel" => "BEVEL",
        _ => "MITER",
    };
    Ok(json!({
        "type": "SOLID",
        "color": color,
        "weight": js::number(weight),
        "opacity": 1,
        "visible": true,
        "align": "CENTER",
        "cap": cap,
        "join": join,
    }))
}

/// Port of `parseIconName` (`packages/core/src/icons/provider.ts:44`).
pub fn parse_icon_name(name: String) -> Result<Option<serde_json::Value>, String> {
    let Some(colon) = name.find(':') else {
        return Ok(None);
    };
    if colon == 0 || colon == name.len() - 1 {
        return Ok(None);
    }
    Ok(Some(
        json!({ "prefix": &name[..colon], "iconName": &name[colon + 1..] }),
    ))
}

/// Port of `isSVGPathShown` (`packages/core/src/icons/svg.ts:323`).
pub fn is_svg_path_shown(path: serde_json::Value) -> Result<bool, String> {
    let elements = ops::get(&value(&path)?, "elements")?;
    let items: Vec<JsValue> = match &elements {
        JsValue::Array(items) => items.clone(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|b| JsValue::Number(f64::from(*b)))
            .collect(),
        JsValue::Undefined | JsValue::Null => {
            ops::check_readable(&elements, "every")?;
            Vec::new()
        }
        _ => return Err("TypeError: path.elements.every is not a function".into()),
    };
    for element in &items {
        if !ops::truthy(&ops::get(element, "visible")?) {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_icon_names() {
        assert_eq!(
            parse_icon_name("mdi:home".into()),
            Ok(Some(json!({"prefix": "mdi", "iconName": "home"})))
        );
        assert_eq!(parse_icon_name(":home".into()), Ok(None));
        assert_eq!(parse_icon_name("mdi:".into()), Ok(None));
    }

    #[test]
    fn shows_paths_with_visible_elements() {
        let shown = json!({"elements": [{"visible": true}, {"visible": 1}]});
        assert_eq!(is_svg_path_shown(shown), Ok(true));
        let hidden = json!({"elements": [{"visible": true}, {"visible": false}]});
        assert_eq!(is_svg_path_shown(hidden), Ok(false));
        assert!(is_svg_path_shown(json!({})).is_err());
    }
}
