//! The Rust port of `packages/core/src/canvas/shadows/`.

#![forbid(unsafe_code)]

/// Port of `strokeGrowsOutline` (`packages/core/src/canvas/shadows/shape.ts:162`).
pub fn stroke_grows_outline(outline: serde_json::Value) -> Result<bool, String> {
    canvas_pure::shadows::stroke_grows_outline_value(&outline)
}

/// Port of `paintCastsShadow` (`packages/core/src/canvas/shadows/silhouette.ts:45`).
pub fn paint_casts_shadow(paint: serde_json::Value) -> Result<bool, String> {
    canvas_pure::shadows::paint_casts_shadow_value(&paint)
}

/// Port of `strokeOutset` (`packages/core/src/canvas/shadows/silhouette.ts:167`).
pub fn stroke_outset(stroke: serde_json::Value) -> Result<f64, String> {
    canvas_pure::shadows::stroke_outset_value(&stroke)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn basic_shadows() {
        assert_eq!(
            stroke_grows_outline(json!({"outset": [0, 1, 0, 0]})).ok(),
            Some(true)
        );
        assert_eq!(
            paint_casts_shadow(json!({"visible": true, "opacity": 1})).ok(),
            Some(true)
        );
        assert_eq!(
            stroke_outset(json!({"weight": 4, "align": "CENTER"})).ok(),
            Some(2.0)
        );
    }
}
