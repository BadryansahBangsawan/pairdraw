//! The Rust port of `packages/core/src/canvas/overlays/`.

#![forbid(unsafe_code)]

/// Port of `computeMeasurementSegments` (`packages/core/src/canvas/overlays/measurement.ts:50`).
pub fn compute_measurement_segments(
    from: serde_json::Value,
    to: serde_json::Value,
) -> Result<Vec<serde_json::Value>, String> {
    canvas_pure::overlays::compute_measurement_segments_value(&from, &to)
}

/// Port of `pixelGridVisible` (`packages/core/src/canvas/overlays/pixel-grid.ts:18`).
pub fn pixel_grid_visible(zoom: f64, dpr: f64) -> Result<bool, String> {
    Ok(canvas_pure::overlays::pixel_grid_visible(zoom, dpr))
}

/// Port of `nextFocus` (`packages/core/src/canvas/overlays/presence.ts:56`).
pub fn next_focus(
    state: serde_json::Value,
    focus: Option<serde_json::Value>,
    now: f64,
) -> Result<serde_json::Value, String> {
    canvas_pure::overlays::next_focus_value(&state, focus.as_ref(), now)
}

/// Port of `focusOutlines` (`packages/core/src/canvas/overlays/presence.ts:67`).
pub fn focus_outlines(
    state: serde_json::Value,
    pulse: Option<bool>,
    now: f64,
) -> Result<Vec<serde_json::Value>, String> {
    canvas_pure::overlays::focus_outlines_value(&state, pulse, now)
}

/// Port of `edgePoint` (`packages/core/src/canvas/overlays/prototype.ts:25`).
pub fn edge_point(
    rect: serde_json::Value,
    toward: serde_json::Value,
) -> Result<serde_json::Value, String> {
    canvas_pure::overlays::edge_point_value(&rect, &toward)
}

/// Port of `spacingGuideLabel` (`packages/core/src/canvas/overlays/spacing.ts:14`).
pub fn spacing_guide_label(guide: serde_json::Value) -> Result<String, String> {
    canvas_pure::overlays::spacing_guide_label_value(&guide)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_overlays() {
        assert_eq!(pixel_grid_visible(4.0, 2.0).ok(), Some(true));
        assert_eq!(pixel_grid_visible(2.0, 2.0).ok(), Some(false));
    }
}
