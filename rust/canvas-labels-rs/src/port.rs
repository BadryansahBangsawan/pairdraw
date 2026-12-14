//! The Rust port of `packages/core/src/canvas/labels/`.

#![forbid(unsafe_code)]

/// Port of `canvasLabelForeground` (`packages/core/src/canvas/labels/color.ts:5`).
pub fn canvas_label_foreground(
    background: serde_json::Value,
    canvas_background: serde_json::Value,
) -> Result<serde_json::Value, String> {
    canvas_pure::labels::canvas_label_foreground_value(background, Some(canvas_background))
}

/// Port of `labelViewport` (`packages/core/src/canvas/labels/layout.ts:150`).
pub fn label_viewport(viewport: serde_json::Value, zoom: f64) -> Result<serde_json::Value, String> {
    canvas_pure::labels::label_viewport_value(&viewport, zoom)
}

/// Port of `hitTestStatusLabels` (`packages/core/src/canvas/labels/status.ts:47`).
pub fn hit_test_status_labels(
    placed: Vec<serde_json::Value>,
    x: f64,
    y: f64,
) -> Result<Option<serde_json::Value>, String> {
    canvas_pure::labels::hit_test_status_labels_value(&placed, x, y)
}

/// Port of `statusDotCenter` (`packages/core/src/canvas/labels/status.ts:101`).
pub fn status_dot_center(
    text_x: f64,
    text_y: f64,
    text_width: f64,
    font_size: f64,
    screen_width: f64,
) -> Result<Option<serde_json::Value>, String> {
    Ok(canvas_pure::labels::status_dot_center_value(
        text_x,
        text_y,
        text_width,
        font_size,
        screen_width,
    ))
}

/// Port of `statusDotHitRect` (`packages/core/src/canvas/labels/status.ts:114`).
pub fn status_dot_hit_rect(center: serde_json::Value) -> Result<serde_json::Value, String> {
    canvas_pure::labels::status_dot_hit_rect_value(&center)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn basic_labels() {
        assert!(
            status_dot_center(10.0, 20.0, 40.0, 11.0, 100.0)
                .ok()
                .flatten()
                .is_some()
        );
        assert!(status_dot_hit_rect(json!({"x": 50, "y": 30})).is_ok());
    }
}
