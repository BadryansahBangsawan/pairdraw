//! `canvas/overlays/prototype.ts`: the dashed arrow a selected layer's prototype reactions draw
//! to the frame each action shows.

use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::values::num;
use scene_graph::types::{JsString, PrototypeAction, SceneNode};
use skia_safe::{Canvas, PathBuilder};

use crate::SkiaState;

/// `CONNECTION_DASH` and `CONNECTION_WEIGHT` (`prototype.ts:11`).
const CONNECTION_DASH: [f32; 2] = [6.0, 4.0];
const CONNECTION_WEIGHT: f32 = 1.5;

/// `nodeScreenBounds(graph, node, viewport, preview)` (`geometry/scene.ts:31`).
fn node_screen_bounds(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
) -> Bounds {
    let matrix = crate::overlays::outline::screen_matrix(
        graph,
        node,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    let (x0, y0) = map_point(&matrix, 0.0, 0.0);
    let (x1, y1) = map_point(&matrix, num(&node.width), num(&node.height));
    Bounds {
        x: x0.min(x1),
        y: y0.min(y1),
        width: (x1 - x0).abs(),
        height: (y1 - y0).abs(),
    }
}

fn center(bounds: &Bounds) -> (f64, f64) {
    (
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    )
}

/// `edgePoint(rect, toward)` (`prototype.ts:23`): where the ray from a box's centre leaves it.
fn edge_point(bounds: &Bounds, toward: (f64, f64)) -> (f64, f64) {
    let origin = center(bounds);
    let dx = toward.0 - origin.0;
    let dy = toward.1 - origin.1;
    if dx == 0.0 && dy == 0.0 {
        return origin;
    }
    let half_width = bounds.width / 2.0;
    let half_height = bounds.height / 2.0;
    let to_x = if dx == 0.0 {
        f64::INFINITY
    } else {
        half_width / dx.abs()
    };
    let to_y = if dy == 0.0 {
        f64::INFINITY
    } else {
        half_height / dy.abs()
    };
    let t = to_x.min(to_y);
    (origin.0 + dx * t, origin.1 + dy * t)
}

/// `prototypeConnections(graph, nodes, viewport, preview)` (`prototype.ts:47`).
fn prototype_connections(
    state: &SkiaState,
    graph: &Graph,
    nodes: &[&SceneNode],
    preview: Option<crate::RotationPreview<'_>>,
) -> Vec<((f64, f64), (f64, f64))> {
    let mut connections = Vec::new();
    for node in nodes {
        let source_box = node_screen_bounds(state, graph, node, preview);
        for reaction in node
            .prototype_reactions
            .value()
            .map_or(&[][..], Vec::as_slice)
        {
            for action in &reaction.actions {
                let PrototypeAction::PrototypeNodeAction(action) = action else {
                    continue;
                };
                let Some(target_id) = action.node_id.as_ref() else {
                    continue;
                };
                let Some(target) = graph.node(target_id) else {
                    continue;
                };
                if node.id.value() == Some(target_id) {
                    continue;
                }
                let target_box = node_screen_bounds(state, graph, target, preview);
                connections.push((
                    edge_point(&source_box, center(&target_box)),
                    edge_point(&target_box, center(&source_box)),
                ));
            }
        }
    }
    connections
}

/// `drawPrototypeConnections(r, canvas, graph, selectedIds, preview)` (`prototype.ts:82`).
pub fn draw_prototype_connections(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    selected_ids: &std::collections::BTreeSet<JsString>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    if selected_ids.is_empty() {
        return;
    }
    let nodes: Vec<&SceneNode> = selected_ids
        .iter()
        .filter_map(|id| graph.node(id))
        .filter(|node| {
            node.prototype_reactions
                .value()
                .is_some_and(|reactions| !reactions.is_empty())
        })
        .collect();
    if nodes.is_empty() {
        return;
    }
    let connections = prototype_connections(state, graph, &nodes, preview);
    if connections.is_empty() {
        return;
    }

    let effect = skia_safe::PathEffect::dash(&CONNECTION_DASH, 0.0);
    state.paints.aux_stroke.set_path_effect(effect);
    state.paints.aux_stroke.set_stroke_width(CONNECTION_WEIGHT);
    state
        .paints
        .aux_stroke
        .set_stroke_cap(skia_safe::PaintCap::Round);
    state
        .paints
        .aux_stroke
        .set_color4f(state.accent_color(1.0), None);
    for ((from_x, from_y), (to_x, to_y)) in &connections {
        canvas.draw_line(
            (*from_x as f32, *from_y as f32),
            (*to_x as f32, *to_y as f32),
            &state.paints.aux_stroke,
        );
    }
    state.paints.aux_stroke.set_path_effect(None);

    state.paints.aux_fill.set_mask_filter(None);
    state
        .paints
        .aux_fill
        .set_color4f(state.accent_color(1.0), None);
    for ((from_x, from_y), (to_x, to_y)) in &connections {
        let angle = (to_y - from_y).atan2(to_x - from_x);
        let mut head = PathBuilder::new();
        let reach = 9.0 * f64::from(CONNECTION_WEIGHT);
        head.move_to((*to_x as f32, *to_y as f32));
        head.line_to((
            (to_x - reach * (angle - std::f64::consts::PI / 7.0).cos()) as f32,
            (to_y - reach * (angle - std::f64::consts::PI / 7.0).sin()) as f32,
        ));
        head.line_to((
            (to_x - reach * (angle + std::f64::consts::PI / 7.0).cos()) as f32,
            (to_y - reach * (angle + std::f64::consts::PI / 7.0).sin()) as f32,
        ));
        head.close();
        canvas.draw_path(&head.detach(), &state.paints.aux_fill);
    }
}

#[cfg(test)]
mod tests {
    use super::edge_point;
    use scene_graph::scene::coordinate::Bounds;

    #[test]
    fn a_connection_leaves_each_box_at_its_edge() {
        let source = Bounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        };
        // Due right of the box's centre: the right edge.
        assert_eq!(edge_point(&source, (200.0, 25.0)), (100.0, 25.0));
        // Due below: the bottom edge.
        assert_eq!(edge_point(&source, (50.0, 200.0)), (50.0, 50.0));
        // The same point: the centre.
        assert_eq!(edge_point(&source, (50.0, 25.0)), (50.0, 25.0));
    }
}
