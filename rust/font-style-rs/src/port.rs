//! The Rust port of `packages/scene-graph/src/font-style.ts`: a thin layer over
//! `rust/shared/sg-font-style`, which holds the port itself.

#![forbid(unsafe_code)]

use serde_json::{Value, json};
use sg_font_style::{is_js_space, load_key, spells_weight};

use crate::js;

/// Port of `parseFontStyle` (`packages/scene-graph/src/font-style.ts:82`).
pub fn parse_font_style(style: Option<String>) -> Result<Value, String> {
    let (weight, italic) = sg_font_style::parse(style.as_deref().unwrap_or(""));
    Ok(json!({ "weight": js::number(weight), "italic": italic }))
}

/// Port of `namesWidth` (`packages/scene-graph/src/font-style.ts:91`).
pub fn names_width(style: String) -> Result<bool, String> {
    Ok(sg_font_style::names_width(&style))
}

/// Port of `styleToWeight` (`packages/scene-graph/src/font-style.ts:95`).
pub fn style_to_weight(style: Option<String>) -> Result<f64, String> {
    Ok(sg_font_style::style_to_weight(
        style.as_deref().unwrap_or(""),
    ))
}

/// Port of `normalizeFontFamily` (`packages/scene-graph/src/font-style.ts:99`).
pub fn normalize_font_family(family: String) -> Result<String, String> {
    Ok(sg_font_style::normalize_font_family(&family))
}

/// Port of `faceLoadKey` (`packages/scene-graph/src/font-style.ts:103`).
pub fn face_load_key(weight: f64, italic: Option<bool>) -> Result<String, String> {
    Ok(sg_font_style::face_load_key(
        weight,
        italic.unwrap_or(false),
    ))
}

/// Port of `standardStyleName` (`packages/scene-graph/src/font-style.ts:113`).
pub fn standard_style_name(weight: f64, italic: Option<bool>) -> Result<String, String> {
    Ok(sg_font_style::standard_style_name(
        weight,
        italic.unwrap_or(false),
    ))
}

/// Port of `styleSpelling` (`packages/scene-graph/src/font-style.ts:120`).
pub fn style_spelling(style: String) -> Result<String, String> {
    Ok(sg_font_style::style_spelling(&style))
}

/// Port of `namesWeight` (`packages/scene-graph/src/font-style.ts:128`).
pub fn names_weight(style: String) -> Result<bool, String> {
    Ok(sg_font_style::names_weight(&style))
}

/// JavaScript truthiness of a received value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        other if js::is_undefined(other) => false,
        other => js::as_number(other).is_none_or(|n| n != 0.0 && !n.is_nan()),
    }
}

/// `ToNumber` for the values a caller can pass as `fontWeight`.
fn to_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::String(s)) => {
            let trimmed = s.trim_matches(is_js_space);
            let lower = trimmed.to_ascii_lowercase();
            if trimmed.is_empty() {
                0.0
            } else if lower.contains("inf") || lower.contains("nan") {
                match trimmed {
                    "Infinity" | "+Infinity" => f64::INFINITY,
                    "-Infinity" => f64::NEG_INFINITY,
                    _ => f64::NAN,
                }
            } else {
                trimmed.parse().unwrap_or(f64::NAN)
            }
        }
        Some(other) => js::as_number(other).unwrap_or(f64::NAN),
    }
}

/// Port of `faceStyleKey` (`packages/scene-graph/src/font-style.ts:149`).
pub fn face_style_key(arg0: Value) -> Result<String, String> {
    if arg0.is_null() || js::is_undefined(&arg0) {
        let (shown, what) = if arg0.is_null() {
            ("object null", "null")
        } else {
            ("undefined", "undefined")
        };
        return Err(format!(
            "TypeError: Cannot destructure property 'fontWeight' of '{shown}' as it is {what}."
        ));
    }
    let field = |name: &str| arg0.as_object().and_then(|o| o.get(name));
    let font_weight = to_number(field("fontWeight"));
    let italic = field("italic").is_some_and(truthy);
    let key = load_key(font_weight, italic);
    let Some(font_style) = field("fontStyle").filter(|v| truthy(v)) else {
        return Ok(key);
    };
    let Some(font_style) = font_style.as_str() else {
        return Err("TypeError: style.toLowerCase is not a function".into());
    };
    if spells_weight(font_style, font_weight, italic) {
        Ok(key)
    } else {
        Ok(font_style.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_parse_to_weight_and_slant() {
        assert_eq!(style_to_weight(Some("Semi Bold Italic".into())), Ok(600.0));
        assert_eq!(style_to_weight(Some("Condensed 300".into())), Ok(300.0));
        assert_eq!(
            style_to_weight(Some("ExtraCondensed Bold".into())),
            Ok(700.0)
        );
        assert_eq!(names_width("Semi Condensed".into()), Ok(true));
        assert_eq!(names_weight("Bold Italic".into()), Ok(true));
        assert_eq!(names_weight("Book".into()), Ok(false));
    }

    #[test]
    fn families_drop_variable_and_size_suffixes() {
        assert_eq!(
            normalize_font_family("Inter Variable".into()),
            Ok("Inter".into())
        );
        assert_eq!(
            normalize_font_family("Inter  12PT".into()),
            Ok("Inter".into())
        );
        assert_eq!(
            normalize_font_family("Inter12pt".into()),
            Ok("Inter12pt".into())
        );
    }

    #[test]
    fn face_keys_round_weights() {
        assert_eq!(face_load_key(650.0, Some(true)), Ok("Bold Italic".into()));
        assert_eq!(standard_style_name(420.0, Some(true)), Ok("Italic".into()));
        let face = json!({ "fontWeight": 600, "italic": false, "fontStyle": "Semi Bold" });
        assert_eq!(face_style_key(face), Ok("SemiBold".into()));
        assert!(face_style_key(Value::Null).is_err());
    }
}
