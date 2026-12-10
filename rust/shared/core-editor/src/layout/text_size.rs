//! `estimateTextSize(node, maxWidth)` (`layout/text-measurement.ts`) as a headless editor runs
//! it: HarfBuzz is not loaded there, so `measureTextWithFont` gives null and the size comes from
//! the glyph-width estimate.

use scene_graph::types::SceneNode;

use super::{num, text_len};

const GLYPH_WIDTH_FACTOR: f64 = 0.6;

/// `Math.round(x)`.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `lineStepPixels(lineHeight, fontSize)` (scene-graph `text/lengths.ts:20`).
fn line_step_pixels(node: &SceneNode, font_size: f64) -> Option<f64> {
    let length = node.line_height.value()?.as_ref()?;
    if length.unit.as_str() == "PIXELS" {
        Some(length.value)
    } else {
        Some(js_round(length.value / 100.0 * font_size))
    }
}

/// `estimateTextSize(node, maxWidth)`: `(width, height)`.
pub(super) fn estimate(node: &SceneNode, max_width: Option<f64>) -> (f64, f64) {
    let size = num(&node.font_size);
    // `node.fontSize || 14`: zero and NaN fall back.
    let font_size = if size == 0.0 || size.is_nan() {
        14.0
    } else {
        size
    };
    let own = line_step_pixels(node, font_size).unwrap_or(0.0);
    let explicit = (own > 0.0).then_some(own);
    let char_width = font_size * GLYPH_WIDTH_FACTOR;
    let single = (text_len(node) * char_width).ceil();
    let line_h = explicit.unwrap_or_else(|| (font_size * 1.4).ceil());
    if let Some(max) = max_width
        && max > 0.0
        && single > max
    {
        let lines = (single / max).ceil();
        return (max, (lines * line_h).ceil());
    }
    (single, line_h)
}
