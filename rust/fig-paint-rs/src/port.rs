//! The Rust port of `packages/fig/src/node-change/paint.ts`: a thin layer over
//! `rust/shared/fig-paint`, which holds the port itself.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `safeColor` (`packages/fig/src/node-change/paint.ts:59`).
pub fn safe_color(color: Value) -> Result<Value, String> {
    fig_paint::safe_color(color)
}

/// Port of `fillToKiwiPaint` (`packages/fig/src/node-change/paint.ts:75`).
pub fn fill_to_kiwi_paint(fill: Value) -> Result<Value, String> {
    fig_paint::fill_to_kiwi_paint(fill)
}

/// Port of `convertStrokeAlign` (`packages/fig/src/node-change/paint.ts:225`).
pub fn convert_stroke_align(align: Option<String>) -> Result<Value, String> {
    fig_paint::convert_stroke_align(align)
}

/// Port of `modeledEffectType` (`packages/fig/src/node-change/paint.ts:262`).
pub fn modeled_effect_type(r#type: String) -> Result<Option<Value>, String> {
    fig_paint::modeled_effect_type(r#type)
}

/// Port of `modeledEffectIndexes` (`packages/fig/src/node-change/paint.ts:271`).
pub fn modeled_effect_indexes(effects: Value) -> Result<Vec<Option<f64>>, String> {
    fig_paint::modeled_effect_indexes(effects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_hex_prefixes_via_fill_to_kiwi_paint() {
        let base = |hash: &str| {
            fill_to_kiwi_paint(json!({
                "type": "IMAGE",
                "color": { "r": 0, "g": 0, "b": 0, "a": 1 },
                "opacity": 1,
                "visible": true,
                "imageHash": hash
            }))
        };
        assert_eq!(
            base("e\u{301}").unwrap()["image"]["hash"],
            json!({ "$bytes": [14] })
        );
        assert_eq!(
            base("-f0a").unwrap()["image"]["hash"],
            json!({ "$bytes": [241, 10] })
        );
        assert!(base("zz").is_err());
        assert!(base("abc").is_err());
    }

    #[test]
    fn reads_guids_via_fill_to_kiwi_paint() {
        let with_source = |id: &str| {
            fill_to_kiwi_paint(json!({
                "type": "SOLID",
                "color": { "r": 0, "g": 0, "b": 0, "a": 1 },
                "opacity": 1,
                "visible": true,
                "sourceNodeId": id
            }))
        };
        assert_eq!(
            with_source("VariableID:12:3").unwrap()["sourceNodeId"],
            json!({ "sessionID": 12, "localID": 3 })
        );
        assert_eq!(
            with_source(" 4x:-0").unwrap()["sourceNodeId"],
            json!({ "sessionID": 4, "localID": { "$num": "-0" } })
        );
        assert_eq!(
            with_source("a").unwrap()["sourceNodeId"],
            json!({ "sessionID": { "$num": "NaN" }, "localID": { "$num": "NaN" } })
        );
    }

    #[test]
    fn counts_modeled_effects() {
        let effects = json!([{ "type": "GRAIN" }, { "type": "REPEAT" }, 3, { "type": "NOISE" }]);
        assert_eq!(
            modeled_effect_indexes(effects),
            Ok(vec![Some(0.0), None, None, Some(1.0)])
        );
        assert!(modeled_effect_indexes(json!("x")).is_err());
    }

    #[test]
    fn safe_color_checks_like_in() {
        assert_eq!(
            safe_color(json!({ "r": 1, "g": 2, "b": 3 })),
            Ok(json!({ "r": 1, "g": 2, "b": 3, "a": 1 }))
        );
        assert!(safe_color(json!(true)).is_err());
        assert!(safe_color(Value::Null).is_err());
    }
}
