//! `canvas/overlays/selection.ts`: the selection outline, its corner handles and rotation stalk,
//! the dashed group bounds of a multi-selection, and the size pill the labels pass draws under
//! them. Every width is in screen pixels, divided by the zoom where the draw runs in node space.

use std::collections::BTreeSet;

use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{Bounds, axis_aligned_bounds_at};
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::scene::values::{bool_truthy, num};
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{Canvas, Rect};

use crate::SkiaState;
use crate::overlays::node_look;
use crate::overlays::outline::{viewport_matrix, with_screen_stroke};
use crate::overlays::state::ScreenOverlays;

/// `HANDLE_HALF_SIZE` (`core/src/constants.ts:70`).
pub const HANDLE_HALF_SIZE: f64 = 3.0;
/// `ROTATION_HANDLE_DISTANCE` (`constants.ts:303`).
pub const ROTATION_HANDLE_DISTANCE: f64 = 24.0;
/// `SELECTION_DASH_ALPHA` (`constants.ts:80`).
pub const SELECTION_DASH_ALPHA: f64 = 0.6;
/// `TRANSFORM_ZONE.minSide` (`geometry/transform-zones.ts:18`): a layer with both sides shorter
/// takes no resize or rotation handles.
const TRANSFORM_MIN_SIDE: f64 = 10.0;

/// `hasTransformHandles(width, height)` (`transform-zones.ts:113`).
pub fn has_transform_handles(width: f64, height: f64) -> bool {
    width >= TRANSFORM_MIN_SIDE || height >= TRANSFORM_MIN_SIDE
}

/// `panelNumber(value)` (`geometry/figma.ts:11`): two decimals with `Math.round`'s halves toward
/// `+∞`, and `0` for a small negative value that rounds to `-0`.
pub fn panel_number(value: f64) -> f64 {
    canvas_pure::js_helpers::js_math_round(value * 100.0) / 100.0 + 0.0
}

/// A JS number as `String(value)` prints it, which the size label and the pill agree on.
pub fn panel_text(value: f64) -> String {
    format!("{}", panel_number(value))
}

/// `isLineLike(node)` (`geometry/line-ends.ts:21`): one side of its box is zero.
fn is_line_like(node: &SceneNode) -> bool {
    (num(&node.width) == 0.0) != (num(&node.height) == 0.0)
}

fn kind(node: &SceneNode) -> String {
    node.type_
        .value()
        .map(|kind| kind.as_str().to_owned())
        .unwrap_or_default()
}

/// `layerRotates(node)` (`scene-graph/src/generated/index.ts:65`): a sticky note and a connector
/// stay upright; every other layer turns.
fn layer_rotates(node: &SceneNode) -> bool {
    !matches!(kind(node).as_str(), "STICKY" | "CONNECTOR")
}

/// `createSceneGeometry(graph, preview).bounds(node)`: the layer's axis-aligned world box.
pub fn world_bounds(
    graph: &Graph,
    node: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
) -> Bounds {
    axis_aligned_bounds_at(node, &crate::scene::world_matrix(graph, node, preview))
}

/// `createSceneGeometry(graph, preview).reflections(node).y`: the product of the flips between the
/// page and the layer, which keeps the stalk on the unreflected top edge.
fn reflection_y(graph: &Graph, node: &SceneNode) -> f64 {
    let mut direction = 1.0;
    let mut current = Some(node);
    let mut steps = 0;
    while let Some(layer) = current {
        if bool_truthy(&layer.flip_y) {
            direction = -direction;
        }
        current = layer
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|id| graph.node(id));
        steps += 1;
        if steps > graph.nodes().count() {
            break;
        }
    }
    direction
}

/// `rotationHandleLayout(node, geometry, zoom, rect)` (`geometry/selection.ts:30`).
fn rotation_handle_layout(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
    rect: (f64, f64, f64, f64),
) -> ((f64, f64), (f64, f64)) {
    let direction = reflection_y(graph, node);
    let x = rect.0 + rect.2 / 2.0;
    let y = if direction < 0.0 {
        rect.1 + rect.3
    } else {
        rect.1
    };
    (
        (x, y),
        (x, y - (direction * ROTATION_HANDLE_DISTANCE) / state.zoom),
    )
}

/// `drawHandle` (`selection.ts:404`): a white square with the selection stroke around it, half
/// `HANDLE_HALF_SIZE` wide in node space.
pub fn draw_handle(state: &mut SkiaState, canvas: &Canvas, x: f64, y: f64) {
    state.paints.aux_fill.set_color4f(state.handle_fill(), None);
    let s = HANDLE_HALF_SIZE / state.zoom;
    let rect = Rect::new(
        (x - s) as f32,
        (y - s) as f32,
        (x + s) as f32,
        (y + s) as f32,
    );
    canvas.draw_rect(rect, &state.paints.aux_fill);
    canvas.draw_rect(rect, &state.paints.selection);
}

/// `drawHandleScreenSpace` (`selection.ts:412`): the same square, its size in screen pixels.
fn draw_handle_screen_space(state: &mut SkiaState, canvas: &Canvas, x: f64, y: f64) {
    state.paints.aux_fill.set_color4f(state.handle_fill(), None);
    let rect = Rect::new(
        (x - HANDLE_HALF_SIZE) as f32,
        (y - HANDLE_HALF_SIZE) as f32,
        (x + HANDLE_HALF_SIZE) as f32,
        (y + HANDLE_HALF_SIZE) as f32,
    );
    canvas.draw_rect(rect, &state.paints.aux_fill);
    canvas.draw_rect(rect, &state.paints.selection);
}

/// `drawBoundsHandles` (`selection.ts:262`): four corners, then the stalk and its handle.
fn draw_bounds_handles(
    state: &mut SkiaState,
    canvas: &Canvas,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
    stalk: Option<((f64, f64), (f64, f64))>,
) {
    if !state.edit_handles
        || !has_transform_handles((max_x - min_x) * state.zoom, (max_y - min_y) * state.zoom)
    {
        return;
    }
    draw_handle(state, canvas, min_x, min_y);
    draw_handle(state, canvas, max_x, min_y);
    draw_handle(state, canvas, min_x, max_y);
    draw_handle(state, canvas, max_x, max_y);
    let Some((edge, handle)) = stalk else {
        return;
    };
    canvas.draw_line(
        (edge.0 as f32, edge.1 as f32),
        (handle.0 as f32, handle.1 as f32),
        &state.paints.selection,
    );
    draw_handle(state, canvas, handle.0, handle.1);
}

/// `drawBoundsHandlesScreenSpace` (`selection.ts:427`).
fn draw_bounds_handles_screen_space(
    state: &mut SkiaState,
    canvas: &Canvas,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
) {
    if !has_transform_handles(max_x - min_x, max_y - min_y) {
        return;
    }
    draw_handle_screen_space(state, canvas, min_x, min_y);
    draw_handle_screen_space(state, canvas, max_x, min_y);
    draw_handle_screen_space(state, canvas, min_x, max_y);
    draw_handle_screen_space(state, canvas, max_x, max_y);
    let mid_x = (min_x + max_x) / 2.0;
    let rotation_handle_y = min_y - ROTATION_HANDLE_DISTANCE;
    canvas.draw_line(
        (mid_x as f32, min_y as f32),
        (mid_x as f32, rotation_handle_y as f32),
        &state.paints.selection,
    );
    draw_handle_screen_space(state, canvas, mid_x, rotation_handle_y);
}

/// `withNodeBounds` (`selection.ts:171`): draw the layer's box in its own coordinates.
fn with_node_bounds(
    canvas: &Canvas,
    matrix: &[f64; 9],
    node: &SceneNode,
    draw: impl FnOnce(f64, f64, f64, f64),
) {
    canvas.save();
    canvas.concat(&crate::sk_matrix(matrix));
    draw(0.0, 0.0, num(&node.width), num(&node.height));
    canvas.restore();
}

/// The own look's outline of a layer.
fn draw_own_outline(state: &SkiaState, canvas: &Canvas, node: &SceneNode, matrix: &[f64; 9]) {
    with_node_bounds(canvas, matrix, node, |_, _, width, height| {
        node_look::draw_outline(state, canvas, width, height, node_look::outline_radii(node));
    });
}

/// `drawNodeSelection(r, canvas, node, rotation, graph, preview)` (`selection.ts:326`).
pub fn draw_node_selection(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
    preview: Option<crate::RotationPreview<'_>>,
    held: Option<(f64, f64)>,
) {
    let matrix = crate::overlays::outline::screen_matrix(
        graph,
        node,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    if state.selection_theme.look.is_some() {
        draw_own_outline(state, canvas, node, &matrix);
        let id = node.id.value();
        let (width, height) = (num(&node.width), num(&node.height));
        if state.edit_handles
            && id.is_some_and(|id| graph.takes_own_size(id))
            && has_transform_handles(width * state.zoom, height * state.zoom)
        {
            let points = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
                .map(|(x, y)| map_point(&matrix, x, y));
            node_look::draw_nodes(state, canvas, &points, &matrix, held);
        }
        return;
    }
    with_node_bounds(canvas, &matrix, node, |x1, y1, x2, y2| {
        canvas.draw_rect(
            Rect::new(x1 as f32, y1 as f32, x2 as f32, y2 as f32),
            &state.paints.selection,
        );
        // A layer inside an instance takes its component's size, so Figma draws no handles on it.
        let own_size = node.id.value().is_some_and(|id| graph.takes_own_size(id));
        if !own_size {
            return;
        }
        let stalk = if !layer_rotates(node) || is_line_like(node) {
            None
        } else {
            Some(rotation_handle_layout(
                state,
                graph,
                node,
                (x1, y1, x2 - x1, y2 - y1),
            ))
        };
        draw_bounds_handles(state, canvas, x1, y1, x2, y2, stalk);
    });
}

/// `drawNodeOutline(r, canvas, node, rotation, graph, preview)` (`selection.ts:357`).
pub fn draw_node_outline(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let matrix = crate::overlays::outline::screen_matrix(
        graph,
        node,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    if state.selection_theme.look.is_some() {
        draw_own_outline(state, canvas, node, &matrix);
        return;
    }
    with_node_bounds(canvas, &matrix, node, |x1, y1, x2, y2| {
        canvas.draw_rect(
            Rect::new(x1 as f32, y1 as f32, x2 as f32, y2 as f32),
            &state.paints.selection,
        );
    });
}

/// `drawTextPathSelection` (`selection.ts:195`): the sampled curve the lettering follows, the
/// fitted dashed box with its handles and crosshair, and the start marker.
fn draw_text_path_selection(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
    editing: bool,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some((box_, sampled, start_arc)) = scene_graph::text_path::selection_path(node) else {
        draw_node_selection(state, canvas, node, graph, preview, None);
        return;
    };
    let matrix = crate::overlays::outline::screen_matrix(
        graph,
        node,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    canvas.save();
    canvas.concat(&crate::sk_matrix(&matrix));
    if !editing {
        let color = state.sel_color(SELECTION_DASH_ALPHA);
        with_screen_stroke(state, color, 1.0, Some([4.0, 4.0]), |paint| {
            canvas.draw_rect(
                Rect::new(
                    box_.x as f32,
                    box_.y as f32,
                    (box_.x + box_.width) as f32,
                    (box_.y + box_.height) as f32,
                ),
                paint,
            );
        });
        let stalk = rotation_handle_layout(
            state,
            graph,
            node,
            (box_.x, box_.y, box_.width, box_.height),
        );
        draw_bounds_handles(
            state,
            canvas,
            box_.x,
            box_.y,
            box_.x + box_.width,
            box_.y + box_.height,
            Some(stalk),
        );
    }

    // The path itself, sampled from the headless path metrics only for drawing.
    let steps = (sampled.length.ceil()).clamp(64.0, 1024.0) as usize;
    let first = scene_graph::text_path::point_at_arc(&sampled, 0.0);
    let mut path = skia_safe::PathBuilder::new();
    path.move_to((first.x as f32, first.y as f32));
    for index in 1..=steps {
        let point = scene_graph::text_path::point_at_arc(
            &sampled,
            sampled.length * index as f64 / steps as f64,
        );
        path.line_to((point.x as f32, point.y as f32));
    }
    if sampled.closed {
        path.close();
    }
    canvas.draw_path(&path.detach(), &state.paints.selection);

    if !editing {
        // Center crosshair at the fitted box center, screen-constant size.
        let cx = box_.x + box_.width / 2.0;
        let cy = box_.y + box_.height / 2.0;
        let arm = (HANDLE_HALF_SIZE * 2.0) / state.zoom;
        canvas.draw_line(
            ((cx - arm) as f32, cy as f32),
            ((cx + arm) as f32, cy as f32),
            &state.paints.selection,
        );
        canvas.draw_line(
            (cx as f32, (cy - arm) as f32),
            (cx as f32, (cy + arm) as f32),
            &state.paints.selection,
        );
    }

    // Start-point marker where aligned text is laid out from.
    let start = scene_graph::text_path::point_at_arc(&sampled, start_arc);
    draw_handle(state, canvas, start.x, start.y);
    canvas.restore();
}

/// The held corner on the screen.
fn held_point(state: &SkiaState, overlays: &ScreenOverlays) -> Option<(f64, f64)> {
    let view = viewport_matrix(state.pan_x, state.pan_y, state.zoom);
    overlays
        .held_corner
        .as_ref()
        .map(|point| map_point(&view, point.x, point.y))
}

/// `drawGroupBounds(r, canvas, nodes, graph, preview)` (`selection.ts:367`).
pub fn draw_group_bounds(
    state: &mut SkiaState,
    canvas: &Canvas,
    nodes: &[&SceneNode],
    graph: &Graph,
    preview: Option<crate::RotationPreview<'_>>,
    held: Option<(f64, f64)>,
) {
    let bounds: Vec<Bounds> = nodes
        .iter()
        .map(|node| world_bounds(graph, node, preview))
        .collect();
    let union = compute_bounds(&bounds);
    let view = viewport_matrix(state.pan_x, state.pan_y, state.zoom);
    let (min_x, min_y) = map_point(&view, union.x, union.y);
    let (max_x, max_y) = map_point(&view, union.x + union.width, union.y + union.height);
    // The own look has no box around the layers: their outlines and the four nodes say it.
    if state.selection_theme.look.is_some() {
        if has_transform_handles(max_x - min_x, max_y - min_y) {
            let points = [
                (min_x, min_y),
                (max_x, min_y),
                (max_x, max_y),
                (min_x, max_y),
            ];
            node_look::draw_nodes(state, canvas, &points, &view, held);
        }
        return;
    }
    let color = state.sel_color(SELECTION_DASH_ALPHA);
    state.paints.aux_stroke.set_stroke_width(1.0);
    state.paints.aux_stroke.set_color4f(color, None);
    state.paints.aux_stroke.set_path_effect(None);
    canvas.draw_rect(
        Rect::new(min_x as f32, min_y as f32, max_x as f32, max_y as f32),
        &state.paints.aux_stroke,
    );
    draw_bounds_handles_screen_space(state, canvas, min_x, min_y, max_x, max_y);
}

/// `drawSingleSelection` (`selection.ts:81`): the outline, handles and size pill of one layer.
/// Text-on-path selection and the connector overlay are not ported yet; a plain layer draws here.
fn draw_single_selection(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    id: &JsString,
    selected_ids: &BTreeSet<JsString>,
    overlays: &ScreenOverlays,
) {
    let Some(node) = graph.node(id) else {
        return;
    };
    let preview = overlays.rotation_preview();
    let editing = overlays.editing_text_id.as_ref() == Some(id);
    // While editing, normal text hands off to the flat text-edit overlay; path text keeps its
    // path and start point, as in Figma.
    let is_path_text = node.text_path_data.value().is_some_and(Option::is_some)
        && node.text_path_box.value().is_some_and(Option::is_some);
    if editing && !is_path_text {
        return;
    }
    let color = state.outline_color(node, graph);
    state.paints.selection.set_color4f(color, None);
    state
        .paints
        .selection
        .set_stroke_width((1.0 / state.zoom) as f32);
    if kind(node) == "CONNECTOR" {
        // While its label is typed into, FigJam shows only the label's box.
        let label = overlays
            .editing_text_id
            .as_ref()
            .and_then(|id| graph.node(id));
        let label_parent = label
            .and_then(|label| label.parent_id.value().cloned())
            .flatten();
        if label_parent.as_ref() != node.id.value() {
            crate::overlays::connectors::draw_connector_selection(
                state, canvas, graph, node, preview,
            );
        }
    } else if is_path_text {
        draw_text_path_selection(state, canvas, node, graph, editing, preview);
        if !editing {
            crate::labels::selection::draw_selection_labels(
                state,
                canvas,
                graph,
                selected_ids,
                overlays,
                preview,
            );
        }
    } else {
        let held = held_point(state, overlays);
        draw_node_selection(state, canvas, node, graph, preview, held);
        crate::labels::selection::draw_selection_labels(
            state,
            canvas,
            graph,
            selected_ids,
            overlays,
            preview,
        );
    }
    let selection = state.sel_color(1.0);
    state.paints.selection.set_color4f(selection, None);
    state.paints.selection.set_stroke_width(1.0);
}

/// `drawSelection(r, canvas, graph, selectedIds, overlays)` (`selection.ts:127`).
pub fn draw_selection(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    selected_ids: &BTreeSet<JsString>,
    overlays: &ScreenOverlays,
) {
    if selected_ids.is_empty() {
        return;
    }
    let node_edit_id = overlays.node_edit_state.as_ref().map(|edit| &edit.node_id);
    let preview = overlays.rotation_preview();

    if selected_ids.len() == 1 {
        let id = selected_ids.iter().next().expect("one selected id");
        if node_edit_id != Some(id) {
            draw_single_selection(state, canvas, graph, id, selected_ids, overlays);
        }
        return;
    }

    for id in selected_ids {
        if node_edit_id == Some(id) {
            continue;
        }
        let Some(node) = graph.node(id) else {
            continue;
        };
        let color = state.outline_color(node, graph);
        state.paints.selection.set_color4f(color, None);
        state
            .paints
            .selection
            .set_stroke_width((1.0 / state.zoom) as f32);
        draw_node_outline(state, canvas, node, graph, preview);
    }

    let selection = state.sel_color(1.0);
    state.paints.selection.set_color4f(selection, None);
    state.paints.selection.set_stroke_width(1.0);

    let nodes: Vec<&SceneNode> = selected_ids
        .iter()
        .filter(|id| node_edit_id != Some(*id))
        .filter_map(|id| graph.node(id))
        .collect();
    if nodes.is_empty() {
        return;
    }
    let held = held_point(state, overlays);
    draw_group_bounds(state, canvas, &nodes, graph, preview, held);
    crate::labels::selection::draw_selection_labels(
        state,
        canvas,
        graph,
        selected_ids,
        overlays,
        preview,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_numbers_read_as_the_properties_panel() {
        assert_eq!(panel_text(180.0), "180");
        assert_eq!(panel_text(90.5), "90.5");
        assert_eq!(panel_text(0.0625), "0.06");
        // `Math.round` sends a half toward +∞: -2.5 is -2, so -0.025 is -0.02, not -0.03.
        assert_eq!(panel_text(-0.025), "-0.02");
        // A small negative value rounds to -0, which the panel shows as 0.
        assert_eq!(panel_text(-0.001), "0");
    }

    #[test]
    fn handle_gate_needs_one_side_of_ten_pixels() {
        assert!(!has_transform_handles(9.99, 9.99));
        assert!(has_transform_handles(10.0, 1.0));
        assert!(has_transform_handles(0.0, 10.0));
    }
}
