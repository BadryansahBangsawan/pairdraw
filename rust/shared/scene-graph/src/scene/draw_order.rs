//! Child draw order: `layout/draw-order.ts` (slice S2).

use crate::types::{JsString, SceneNode};

/// `drawnChildIds(parent)` (layout/draw-order.ts:8): back to front, reversed for an auto layout
/// frame with Figma's "Reverse Z-index".
pub fn drawn_child_ids(parent: &SceneNode) -> Vec<JsString> {
    drawn_children(parent).into_iter().cloned().collect()
}

/// [`drawn_child_ids`] without copying the ids.
pub fn drawn_children(parent: &SceneNode) -> Vec<&JsString> {
    let ids = parent.child_ids.value().map_or(&[][..], Vec::as_slice);
    let none = parent
        .layout_mode
        .value()
        .is_some_and(|m| m.as_str() == "NONE");
    if none
        || !parent
            .item_reverse_z_index
            .value()
            .copied()
            .unwrap_or(false)
    {
        return ids.iter().collect();
    }
    ids.iter().rev().collect()
}
