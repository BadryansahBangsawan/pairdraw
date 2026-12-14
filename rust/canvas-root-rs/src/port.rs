//! The Rust port of `packages/core/src/canvas/`.

#![forbid(unsafe_code)]

/// Port of `needsIsolatedBlendLayer` (`packages/core/src/canvas/blend.ts:90`).
pub fn needs_isolated_blend_layer(mode: serde_json::Value) -> Result<bool, String> {
    Ok(canvas_pure::root::needs_isolated_blend_layer_value(&mode))
}

/// Port of `isHardwareRenderer` (`packages/core/src/canvas/color-space.ts:35`).
pub fn is_hardware_renderer(renderer: Option<String>) -> Result<bool, String> {
    Ok(canvas_pure::root::is_hardware_renderer(renderer.as_deref()))
}

/// Port of `isSoftwareRenderer` (`packages/core/src/canvas/color-space.ts:41`).
pub fn is_software_renderer(renderer: Option<String>) -> Result<bool, String> {
    Ok(canvas_pure::root::is_software_renderer(renderer.as_deref()))
}

/// Port of `computeHandleVisibleVertices` (`packages/core/src/canvas/node-edit-overlay.ts:53`).
pub fn compute_handle_visible_vertices(
    selected_vertex_indices: serde_json::Value,
    selected_handles: serde_json::Value,
    segments: serde_json::Value,
) -> Result<serde_json::Value, String> {
    canvas_pure::root::compute_handle_visible_vertices_value(
        &selected_vertex_indices,
        &selected_handles,
        &segments,
    )
}

/// Port of `separatedBadgeCenters` (`packages/core/src/canvas/rulers.ts:291`).
pub fn separated_badge_centers(
    edges: serde_json::Value,
    widths: serde_json::Value,
) -> Result<serde_json::Value, String> {
    canvas_pure::root::separated_badge_centers_value(&edges, &widths)
}

/// Port of `rulerEdgeLabel` (`packages/core/src/canvas/rulers.ts:386`).
pub fn ruler_edge_label(value: f64) -> Result<String, String> {
    Ok(canvas_pure::root::ruler_edge_label(value))
}

/// Port of `rulerLabel` (`packages/core/src/canvas/rulers.ts:390`).
pub fn ruler_label(value: f64) -> Result<String, String> {
    Ok(canvas_pure::root::ruler_label(value))
}

/// Port of `normalizeDashPattern` (`packages/core/src/canvas/strokes.ts:46`).
pub fn normalize_dash_pattern(dash: Option<Vec<f64>>) -> Result<Vec<f64>, String> {
    Ok(canvas_pure::root::normalize_dash_pattern(dash.as_deref()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn basic_root() {
        assert_eq!(
            needs_isolated_blend_layer(json!("MULTIPLY")).ok(),
            Some(true)
        );
        assert_eq!(ruler_edge_label(8000.375).ok(), Some("8000.375".to_owned()));
        assert_eq!(ruler_label(12.4).ok(), Some("12".to_owned()));
        assert_eq!(
            normalize_dash_pattern(Some(vec![5.0])).ok(),
            Some(vec![5.0, 5.0])
        );
    }
}
