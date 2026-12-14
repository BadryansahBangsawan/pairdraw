//! `canvas/renderer/visual-bounds.ts`: the box a node and its descendants draw, which an opacity
//! or blend layer is clipped to.

use scene_graph::matrix::{Mat3, map_point, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{Bounds, js_max, js_min, node_local_matrix};
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::scene::geometry::text_overflow::text_lines_reach;
use scene_graph::scene::geometry::visual::{
    effect_overflow, geometry_blob_bounds, stroke_overflow, text_decoration_overflow,
    union_visual_bounds,
};
use scene_graph::scene::values::num;
use scene_graph::types::{Field, GeometryPath, SceneNode};

use crate::scene::{RotationPreview, projected_node};

fn items<T>(field: &Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], Vec::as_slice)
}

fn is_visible(node: &SceneNode) -> bool {
    node.visible.value().copied().unwrap_or(false)
}

/// The axis-aligned box around `bounds` once `matrix` maps it.
pub fn map_visual_bounds(matrix: &Mat3, bounds: &VisualBounds) -> VisualBounds {
    let corners = [
        (bounds.min_x, bounds.min_y),
        (bounds.max_x, bounds.min_y),
        (bounds.max_x, bounds.max_y),
        (bounds.min_x, bounds.max_y),
    ];
    let mapped: Vec<(f64, f64)> = corners
        .iter()
        .map(|(x, y)| map_point(matrix, *x, *y))
        .collect();
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in mapped {
        min_x = js_min(min_x, x);
        min_y = js_min(min_y, y);
        max_x = js_max(max_x, x);
        max_y = js_max(max_y, y);
    }
    VisualBounds {
        min_x,
        min_y,
        max_x,
        max_y,
    }
}

/// What a node draws itself, in its own axes before position, rotation, and flips: the box grown
/// by strokes and effects, its path geometry, and text lines and decoration. Children are not
/// included.
fn local_visual_bounds(node: &SceneNode) -> Result<VisualBounds, String> {
    let stroke = stroke_overflow(node)?;
    let effects = effect_overflow(items(&node.effects));
    let reach = text_lines_reach(node);
    let width = num(&node.width);
    let box_ = VisualBounds {
        min_x: -stroke - effects[0],
        min_y: reach.0 - stroke - effects[2],
        max_x: width + stroke + effects[1],
        max_y: reach.1 + stroke + effects[3] + text_decoration_overflow(node),
    };
    let has_non_inside_stroke = items(&node.strokes)
        .iter()
        .any(|stroke| stroke.visible && stroke.align.as_str() != "INSIDE");
    let mut paths: Vec<&GeometryPath> = items(&node.fill_geometry).iter().collect();
    if has_non_inside_stroke {
        paths.extend(items(&node.stroke_geometry));
    }
    let Some(geometry) = geometry_blob_bounds(&paths) else {
        return Ok(box_);
    };
    Ok(VisualBounds {
        min_x: js_min(box_.min_x, geometry.x),
        min_y: js_min(box_.min_y, geometry.y),
        max_x: js_max(box_.max_x, geometry.x + geometry.width),
        max_y: js_max(box_.max_y, geometry.y + geometry.height),
    })
}

pub(crate) fn clips_children(node: &SceneNode) -> bool {
    node.clips_content.value().copied().unwrap_or(false)
        && matches!(
            node.type_.value().map_or("", |kind| kind.as_str()),
            "FRAME" | "COMPONENT" | "INSTANCE"
        )
}

/// What a node and its visible descendants draw, in the frame `to_frame` maps the node's own axes
/// into (`subtreeVisualBounds`, `visual-bounds.ts:94`). One pass down the subtree composes each
/// child's local matrix, so no node walks its ancestors. A container that clips its content ends
/// the walk: its children draw inside its box, which its own bounds already hold.
pub fn subtree_visual_bounds(
    graph: &Graph,
    node: &SceneNode,
    to_frame: &Mat3,
    preview: Option<RotationPreview>,
) -> Result<VisualBounds, String> {
    let mut bounds = map_visual_bounds(to_frame, &local_visual_bounds(node)?);
    let mut pending: Vec<(&SceneNode, Mat3)> = vec![(node, *to_frame)];
    while let Some((entry, matrix)) = pending.pop() {
        if clips_children(entry) {
            continue;
        }
        for child_id in items(&entry.child_ids) {
            let Some(child) = graph.node(child_id) else {
                continue;
            };
            if !is_visible(child) {
                continue;
            }
            let local = node_local_matrix(&projected_node(child, preview));
            let child_matrix = multiply(&matrix, &local);
            bounds = union_visual_bounds(
                bounds,
                map_visual_bounds(&child_matrix, &local_visual_bounds(child)?),
            );
            pending.push((child, child_matrix));
        }
    }
    Ok(bounds)
}

/// The box `bounds` as Skia's rectangle.
pub fn sk_rect(bounds: &VisualBounds) -> skia_safe::Rect {
    skia_safe::Rect::new(
        bounds.min_x as f32,
        bounds.min_y as f32,
        bounds.max_x as f32,
        bounds.max_y as f32,
    )
}

/// A `Bounds` as Skia's rectangle.
pub fn sk_rect_of(bounds: &Bounds) -> skia_safe::Rect {
    skia_safe::Rect::new(
        bounds.x as f32,
        bounds.y as f32,
        (bounds.x + bounds.width) as f32,
        (bounds.y + bounds.height) as f32,
    )
}
