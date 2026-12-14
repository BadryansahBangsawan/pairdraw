//! The Rust port of `packages/core/src/canvas/guides/`.

#![forbid(unsafe_code)]

/// Port of `distanceToGuideSegment` (`packages/core/src/canvas/guides/geometry.ts:55`).
pub fn distance_to_guide_segment(
    x: f64,
    y: f64,
    segment: serde_json::Value,
) -> Result<f64, String> {
    canvas_pure::guides::distance_to_guide_segment_value(x, y, &segment)
}

/// Port of `createGuideOverlayState` (`packages/core/src/canvas/guides/types.ts:31`).
pub fn create_guide_overlay_state() -> Result<serde_json::Value, String> {
    Ok(canvas_pure::guides::create_guide_overlay_state())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn basic_guides() {
        let d = distance_to_guide_segment(5.0, 5.0, json!({"x1": 0, "y1": 0, "x2": 10, "y2": 0}));
        assert_eq!(d.ok(), Some(5.0));
        let st = create_guide_overlay_state();
        assert_eq!(
            st.ok(),
            Some(json!({"preview": null, "hovered": null, "selected": null, "redline": null}))
        );
    }
}
