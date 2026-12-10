//! `borderWidths` and `strokeColorToCSS` (`export/css.ts`).

use scene_graph::types::{SceneNode, Stroke};
use serde_json::json;

use crate::read::{R, number};

/// `cssColor({...stroke.color, a: stroke.opacity}, 'srgb')` of a visible stroke.
fn stroke_color_css(stroke: Option<&Stroke>) -> R<Option<String>> {
    let Some(stroke) = stroke.filter(|s| s.visible) else {
        return Ok(None);
    };
    let color = json!({
        "r": stroke.color.r, "g": stroke.color.g, "b": stroke.color.b, "a": stroke.opacity
    });
    sg_color::color_to_document_css(color, Some("srgb".into())).map(Some)
}

/// `borderWidths(node)`: top, right, bottom, left.
pub fn border_widths(node: &SceneNode) -> R<[f64; 4]> {
    let strokes = node.strokes.value().map(Vec::as_slice).unwrap_or_default();
    let stroke = strokes.iter().find(|s| s.visible);
    if stroke_color_css(stroke)?.is_none_or(|css| css.is_empty()) {
        return Ok([0.0; 4]);
    }
    if node.independent_stroke_weights.value() != Some(&true) {
        let weight = stroke.map_or(0.0, |s| s.weight);
        return Ok([weight; 4]);
    }
    Ok([
        number(&node.border_top_weight),
        number(&node.border_right_weight),
        number(&node.border_bottom_weight),
        number(&node.border_left_weight),
    ])
}
