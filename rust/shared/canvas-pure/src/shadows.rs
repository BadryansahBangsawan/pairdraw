//! Port of `packages/core/src/canvas/shadows/{shape,silhouette}.ts` pure helpers.

use serde_json::Value;

use crate::js_helpers::{
    is_js_strict_zero, is_js_truthy, is_nullish, prop, prop_f64, value_to_f64,
};
use crate::strokes::stroke_align_share_value;

/// `strokeGrowsOutline` (`shadows/shape.ts:162`).
pub fn stroke_grows_outline_value(outline: &Value) -> Result<bool, String> {
    let outset = prop(outline, "outset")?.ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'some')".to_owned()
    })?;
    let arr = outset
        .as_array()
        .ok_or_else(|| "TypeError: outline.outset.some is not a function".to_owned())?;
    Ok(arr.iter().any(|d| value_to_f64(d) > 0.0))
}

/// `paintCastsShadow` (`shadows/silhouette.ts:45`).
pub fn paint_casts_shadow_value(paint: &Value) -> Result<bool, String> {
    let visible = prop(paint, "visible")?;
    if visible.is_none_or(|v| !is_js_truthy(v)) {
        return Ok(false);
    }
    let opacity = prop(paint, "opacity")?;
    if opacity.is_some_and(is_js_strict_zero) {
        return Ok(false);
    }
    let Some(stops_val) = prop(paint, "gradientStops")? else {
        return Ok(true);
    };
    if is_nullish(stops_val) {
        return Ok(true);
    }
    let stops = stops_val
        .as_array()
        .ok_or_else(|| "TypeError: paint.gradientStops.some is not a function".to_owned())?;
    for stop in stops {
        let color = prop(stop, "color")?.ok_or_else(|| {
            "TypeError: Cannot read properties of undefined (reading 'a')".to_owned()
        })?;
        if prop_f64(color, "a")? > 0.0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `strokeOutset` (`shadows/silhouette.ts:167`).
pub fn stroke_outset_value(stroke: &Value) -> Result<f64, String> {
    let weight = prop_f64(stroke, "weight")?;
    let align = prop(stroke, "align")?;
    let share = align.map_or(0.0, stroke_align_share_value);
    Ok(weight * share)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shadow_helpers() {
        assert_eq!(
            stroke_grows_outline_value(&json!({"outset": [0, 2, 0, 0]})).ok(),
            Some(true)
        );
        assert_eq!(
            paint_casts_shadow_value(&json!({"visible": true, "opacity": 1})).ok(),
            Some(true)
        );
        assert_eq!(
            paint_casts_shadow_value(&json!({"visible": true, "opacity": 0})).ok(),
            Some(false)
        );
        assert_eq!(
            stroke_outset_value(&json!({"weight": 4, "align": "CENTER"})).ok(),
            Some(2.0)
        );
    }
}
