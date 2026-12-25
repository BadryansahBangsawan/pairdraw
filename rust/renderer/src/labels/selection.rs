//! `canvas/labels/selection.ts`: the size pill under a selected layer or group, in the size
//! font's screen pixels.

use std::collections::BTreeSet;

use scene_graph::scene::Graph;
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::scene::values::num;
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{Canvas, Color4f, RRect, Rect};

use crate::SkiaState;
use crate::labels::transform::{LabelTransform, frame_label_placement, label_screen_matrix};
use crate::overlays::selection::{has_transform_handles, panel_text, world_bounds};
use crate::overlays::state::ScreenOverlays;
use crate::overlays::text::{draw_text, measure_label_text, size_font};

/// `SIZE_PILL_PADDING_X` (`core/src/constants.ts:73`).
const SIZE_PILL_PADDING_X: f64 = 6.0;
/// `SIZE_PILL_PADDING_Y` (`constants.ts:74`).
const SIZE_PILL_PADDING_Y: f64 = 6.0;
/// `SIZE_PILL_HEIGHT` (`constants.ts:75`).
const SIZE_PILL_HEIGHT: f64 = 18.0;
/// `SIZE_PILL_RADIUS` (`constants.ts:76`).
const SIZE_PILL_RADIUS: f64 = 4.0;
/// `SIZE_PILL_TEXT_OFFSET_Y` (`constants.ts:77`).
const SIZE_PILL_TEXT_OFFSET_Y: f64 = 13.0;

/// `drawSizePill` (`labels/selection.ts:36`): a rounded plate centred at `x` with the size on it.
fn draw_size_pill(
    state: &mut SkiaState,
    canvas: &Canvas,
    text: &str,
    x: f64,
    y: f64,
    color: Color4f,
    text_color: Color4f,
) {
    if state.selection_theme.look.is_some() {
        crate::overlays::node_look::draw_pill(state, canvas, text, x, y);
        return;
    }
    let Some(font) = size_font(state) else {
        return;
    };
    let pill_w = measure_label_text(&font, text) + SIZE_PILL_PADDING_X * 2.0;
    let pill_x = x - pill_w / 2.0;
    let pill_y = y + SIZE_PILL_PADDING_Y;
    state.paints.aux_fill.set_color4f(color, None);
    let rrect = RRect::new_rect_xy(
        Rect::new(
            pill_x as f32,
            pill_y as f32,
            (pill_x + pill_w) as f32,
            (pill_y + SIZE_PILL_HEIGHT) as f32,
        ),
        SIZE_PILL_RADIUS as f32,
        SIZE_PILL_RADIUS as f32,
    );
    canvas.draw_rrect(rrect, &state.paints.aux_fill);

    state.paints.aux_fill.set_color4f(text_color, None);
    draw_text(
        canvas,
        text,
        pill_x + SIZE_PILL_PADDING_X,
        pill_y + SIZE_PILL_TEXT_OFFSET_Y,
        &state.paints.aux_fill,
        &font,
    );
}

/// `drawSingleSelectionSize` (`labels/selection.ts:64`): the layer's own size under it.
fn draw_single_selection_size(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let size_text = format!(
        "{} × {}",
        panel_text(num(&node.width)),
        panel_text(num(&node.height))
    );
    let pill_color = state.outline_color(node, graph);
    let transform = frame_label_placement(graph, node, preview, (0.5, 1.0));
    // Keep the label's typography and gap in screen pixels rather than scaling them.
    let matrix = label_screen_matrix(
        &LabelTransform {
            x: transform.x,
            y: transform.y,
            rotation: transform.rotation,
        },
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    let text_color = state.outline_foreground_color(node, graph);
    canvas.save();
    canvas.concat(&crate::sk_matrix(&matrix));
    draw_size_pill(state, canvas, &size_text, 0.0, 0.0, pill_color, text_color);
    canvas.restore();
}

/// `drawMultiSelectionSize` (`labels/selection.ts:94`): the group's size under its bounds,
/// `(minX, minY, maxX, maxY)` in world space.
fn draw_multi_selection_size(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    nodes: &[&SceneNode],
    bounds: (f64, f64, f64, f64),
) {
    let (min_x, min_y, max_x, max_y) = bounds;
    let size_text = format!(
        "{} × {}",
        panel_text(max_x - min_x),
        panel_text(max_y - min_y)
    );
    let sx1 = min_x * state.zoom + state.pan_x;
    let sx2 = max_x * state.zoom + state.pan_x;
    let sy2 = max_y * state.zoom + state.pan_y;
    let smx = (sx1 + sx2) / 2.0;
    let all_components = !nodes.is_empty() && nodes.iter().all(|n| state.is_in_component(n, graph));
    let (pill_color, text_color) = if all_components {
        (
            state.comp_color(1.0),
            skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0),
        )
    } else {
        (state.sel_color(1.0), state.selection_foreground())
    };
    draw_size_pill(state, canvas, &size_text, smx, sy2, pill_color, text_color);
}

/// `drawSelectionLabels(r, canvas, graph, selectedIds, overlays)` (`labels/selection.ts:115`).
pub fn draw_selection_labels(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    selected_ids: &BTreeSet<JsString>,
    _overlays: &ScreenOverlays,
    preview: Option<crate::RotationPreview<'_>>,
) {
    if state.font_host.is_none() || size_font(state).is_none() {
        return;
    }
    let nodes: Vec<&SceneNode> = selected_ids
        .iter()
        .filter_map(|id| graph.node(id))
        .collect();
    if nodes.is_empty() {
        return;
    }
    let bounds: Vec<_> = nodes
        .iter()
        .map(|node| world_bounds(graph, node, preview))
        .collect();
    let union = compute_bounds(&bounds);
    // A selection too small on screen for handles has no size label either, as in Figma.
    let (width, height) = if nodes.len() == 1 {
        (num(&nodes[0].width), num(&nodes[0].height))
    } else {
        (union.width, union.height)
    };
    if !has_transform_handles(width * state.zoom, height * state.zoom) {
        return;
    }

    if nodes.len() == 1 {
        draw_single_selection_size(state, canvas, graph, nodes[0], preview);
        return;
    }

    draw_multi_selection_size(
        state,
        canvas,
        graph,
        &nodes,
        (
            union.x,
            union.y,
            union.x + union.width,
            union.y + union.height,
        ),
    );
}
