//! `text/overflow.ts`: the rows a text's lines reach past its box, on typed nodes.

use super::super::kind_of;
use super::super::values::num;
use crate::types::{Field, SceneNode};

/// `textVerticalOffset(node, contentHeight)` (overflow.ts:11).
pub fn text_vertical_offset(node: &SceneNode, content_height: f64) -> f64 {
    let available = num(&node.height) - content_height;
    match node.text_align_vertical.value().map(|a| a.as_str()) {
        Some("CENTER") => available / 2.0,
        Some("BOTTOM") => available,
        _ => 0.0,
    }
}

/// `textLinesReach(node)` (overflow.ts:26): `(minY, maxY)` in the text's own axes.
pub fn text_lines_reach(node: &SceneNode) -> (f64, f64) {
    let height = num(&node.height);
    let derived = match node.derived_text_height {
        Field::Value(Some(h)) if h != 0.0 && !h.is_nan() => h,
        _ => return (0.0, height),
    };
    if kind_of(node) != "TEXT" {
        return (0.0, height);
    }
    let lines_top = text_vertical_offset(node, derived);
    (
        super::super::coordinate::js_min(0.0, lines_top),
        super::super::coordinate::js_max(height, lines_top + derived),
    )
}
