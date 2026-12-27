//! The Rust port of `packages/fig/src/node-change/font/`: a thin layer over `rust/shared/fig-font`.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `convertFontFeatures` (`packages/fig/src/node-change/font/features.ts:70`).
pub fn convert_font_features(nc: Value) -> Result<Vec<Value>, String> {
    fig_font::convert_font_features(&nc)
}

/// Port of `applyFontFeaturesToKiwi` (`packages/fig/src/node-change/font/features.ts:122`).
///
/// The original changes `nc` in place: this port takes it by `&mut` and must leave it as the original does. `record` keeps the arguments after each call and the output; `diff` compares both.
pub fn apply_font_features_to_kiwi(nc: &mut Value, features: Value) -> Result<(), String> {
    fig_font::apply_font_features_to_kiwi(nc, features)
}

/// Port of `standardStyleNamer` (`packages/fig/src/node-change/font/style.ts:14`).
pub fn standard_style_namer(family: Value, weight: Value, italic: Value) -> Result<Value, String> {
    fig_font::standard_style_namer(family, weight, italic)
}

/// Port of `savedFace` (`packages/fig/src/node-change/font/style.ts:54`).
pub fn saved_face(text: Value, font_name: Value) -> Result<Value, String> {
    fig_font::saved_face(text, font_name)
}

/// Port of `figmaAxisTagToString` (`packages/fig/src/node-change/font/variations.ts:4`).
pub fn figma_axis_tag_to_string(axis_tag: f64) -> Result<String, String> {
    fig_font::figma_axis_tag_to_string(axis_tag)
}

/// Port of `stringToFigmaAxisTag` (`packages/fig/src/node-change/font/variations.ts:13`).
pub fn string_to_figma_axis_tag(axis: String) -> Result<Option<f64>, String> {
    fig_font::string_to_figma_axis_tag(axis)
}

/// Port of `convertFontVariations` (`packages/fig/src/node-change/font/variations.ts:24`).
pub fn convert_font_variations(nc: Value) -> Result<Vec<Value>, String> {
    fig_font::convert_font_variations(&nc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn features_round_trip() {
        let nc = json!({ "fontVariantCaps": "ALL_SMALL", "fontVariantCommonLigatures": false,
            "toggledOnOTFeatures": ["ss01", "SMCP"] });
        let features = convert_font_features(nc).unwrap_or_default();
        assert_eq!(
            features,
            vec![
                json!({ "tag": "LIGA", "enabled": false }),
                json!({ "tag": "SMCP", "enabled": true }),
                json!({ "tag": "C2SC", "enabled": true }),
                json!({ "tag": "SS01", "enabled": true }),
            ]
        );
        for key in js_object::OBJECT_PROTOTYPE_KEYS {
            assert!(convert_font_features(json!({ "fontVariantCaps": key })).is_err());
        }
        let mut out = json!({});
        let tags = json!([{ "tag": "pnum", "enabled": false }, { "tag": "tnum", "enabled": true },
            { "tag": "ss02", "enabled": 0 }, { "tag": "xxxx", "enabled": true }]);
        assert_eq!(apply_font_features_to_kiwi(&mut out, tags), Ok(()));
        assert_eq!(
            out,
            json!({ "fontVariantNumericSpacing": "TABULAR", "toggledOffOTFeatures": ["SS02"] })
        );
    }

    #[test]
    fn faces_and_axes() {
        assert_eq!(
            saved_face(
                json!({}),
                json!({ "family": "X", "style": "Semi Bold Italic" })
            ),
            Ok(json!({ "fontWeight": 600, "italic": true }))
        );
        assert_eq!(
            standard_style_namer(json!("X"), json!(350), json!(true)),
            Ok(json!("Italic"))
        );
        assert_eq!(figma_axis_tag_to_string(2003265652.0), Ok("wght".into()));
        assert_eq!(
            string_to_figma_axis_tag("wght".into()),
            Ok(Some(2003265652.0))
        );
        assert_eq!(string_to_figma_axis_tag("abc".into()), Ok(None));
    }
}
