//! The Rust port of `style-name.ts` (`figmaStyleName` in
//! `packages/fig/src/node-change/font/style.ts:37`).
//!
//! Uses `shared/sg-font-style` for `normalizeFontFamily` and `standardStyleName`, and
//! `shared/js-value` for JS property reads and strict equality.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};
use serde_json::Value;

const FACE_KEYS: [&str; 3] = ["fontFamily", "fontWeight", "italic"];

const INTER_STYLE_NAMES: [(&str, &str); 6] = [
    ("ExtraLight", "Extra Light"),
    ("ExtraLight Italic", "Extra Light Italic"),
    ("SemiBold", "Semi Bold"),
    ("SemiBold Italic", "Semi Bold Italic"),
    ("ExtraBold", "Extra Bold"),
    ("ExtraBold Italic", "Extra Bold Italic"),
];

fn to_js(v: &Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&v.to_string())
}

fn nullish(v: &JsValue) -> bool {
    matches!(v, JsValue::Undefined | JsValue::Null)
}

fn range_font_style(node: &JsValue, style: &JsValue) -> Result<JsValue, String> {
    let own = ops::get(style, "fontStyle")?;
    if own != JsValue::Undefined {
        return Ok(own);
    }
    for key in FACE_KEYS {
        if ops::get(style, key)? != JsValue::Undefined {
            return Ok(JsValue::Null);
        }
    }
    ops::get(node, "fontStyle")
}

fn name_face(weight: &JsValue, italic: &JsValue, faces: &JsValue) -> Result<String, String> {
    match faces {
        JsValue::Undefined => {}
        JsValue::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'find')".into());
        }
        JsValue::Array(list) => {
            for face in list {
                let fw = ops::get(face, "weight")?;
                let fi = ops::get(face, "italic")?;
                if ops::strict_equals(&fw, weight) && ops::strict_equals(&fi, italic) {
                    let style = ops::get(face, "style")?;
                    if !nullish(&style) {
                        return Ok(String::from_utf16_lossy(&ops::to_js_string(&style)?));
                    }
                }
            }
        }
        _ => return Err("TypeError: faces.find is not a function".into()),
    }
    let w = ops::to_number(weight)?;
    let it = ops::truthy(italic);
    Ok(sg_font_style::standard_style_name(w, it))
}

fn require_family_string(family: &JsValue) -> Result<String, String> {
    match family {
        JsValue::String(units) => Ok(String::from_utf16_lossy(units)),
        JsValue::Undefined => {
            Err("TypeError: Cannot read properties of undefined (reading 'replace')".into())
        }
        JsValue::Null => {
            Err("TypeError: Cannot read properties of null (reading 'replace')".into())
        }
        _ => Err("TypeError: family.replace is not a function".into()),
    }
}

/// Port of `resolveFigmaStyleName` (`style-name.ts:33`).
pub fn resolve_figma_style_name(node: Value, style: Value, faces: Value) -> Result<String, String> {
    let node = to_js(&node)?;
    let style = to_js(&style)?;
    let faces = to_js(&faces)?;

    let style_family = ops::get(&style, "fontFamily")?;
    let family = if !nullish(&style_family) {
        style_family
    } else {
        ops::get(&node, "fontFamily")?
    };

    let own = range_font_style(&node, &style)?;
    let name = if !nullish(&own) {
        String::from_utf16_lossy(&ops::to_js_string(&own)?)
    } else {
        let sw = ops::get(&style, "fontWeight")?;
        let weight = if !nullish(&sw) {
            sw
        } else {
            ops::get(&node, "fontWeight")?
        };
        let si = ops::get(&style, "italic")?;
        let italic = if !nullish(&si) {
            si
        } else {
            ops::get(&node, "italic")?
        };
        name_face(&weight, &italic, &faces)?
    };

    let family_str = require_family_string(&family)?;
    if sg_font_style::normalize_font_family(&family_str) == "Inter"
        && let Some((_, mapped)) = INTER_STYLE_NAMES.iter().find(|(k, _)| *k == name)
    {
        return Ok((*mapped).to_owned());
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_inter_names_and_respects_range_face_overrides() {
        let inter = json!({
            "fontFamily": "Inter Variable",
            "fontWeight": 600,
            "italic": false,
            "fontStyle": null
        });
        assert_eq!(
            resolve_figma_style_name(inter.clone(), json!({}), json!({ "$undefined": true })),
            Ok("Semi Bold".into())
        );
        assert_eq!(
            resolve_figma_style_name(
                inter,
                json!({ "fontWeight": 800, "italic": true }),
                json!({ "$undefined": true })
            ),
            Ok("Extra Bold Italic".into())
        );

        let avenir = json!({
            "fontFamily": "Avenir",
            "fontWeight": 350,
            "italic": false,
            "fontStyle": "Book"
        });
        assert_eq!(
            resolve_figma_style_name(avenir.clone(), json!({}), json!({ "$undefined": true })),
            Ok("Book".into())
        );
        assert_eq!(
            resolve_figma_style_name(
                avenir,
                json!({ "fontWeight": 700 }),
                json!({ "$undefined": true })
            ),
            Ok("Bold".into())
        );
    }

    #[test]
    fn uses_family_faces_before_standard_style_name() {
        let node = json!({
            "fontFamily": "Avenir",
            "fontWeight": 350,
            "italic": false,
            "fontStyle": null
        });
        let faces = json!([{ "weight": 350, "italic": false, "style": "Book" }]);
        assert_eq!(
            resolve_figma_style_name(node, json!({}), faces),
            Ok("Book".into())
        );
    }
}
