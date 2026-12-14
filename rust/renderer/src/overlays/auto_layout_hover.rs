//! `canvas/overlays/auto-layout-hover.ts` and `layout/auto-layout-handles.ts`: auto-layout hover
//! ticks, striped padding/gap bands, and value pills.

use canvas_pure::js_helpers::js_math_round;
use scene_graph::scene::Graph;
use scene_graph::scene::values::{bool_truthy, num};
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{Canvas, ClipOp, Color4f, PathBuilder, RRect, Rect};

use crate::SkiaState;
use crate::overlays::layout_outlines::stroke_layout_children;
use crate::overlays::state::AutoLayoutHover;
use crate::overlays::text::{draw_text, value_font};

/// `AUTO_LAYOUT_HOVER_*` (`core/src/constants.ts:87-110`).
const TICK_LENGTH: f64 = 12.0;
const STRIPE_GAP: f32 = 8.0;
const STRIPE_WIDTH: f32 = 1.0;
const STROKE_WIDTH: f32 = 1.5;
const VALUE_OFFSET: f64 = 18.0;
const VALUE_PILL_HEIGHT: f64 = 16.5;
const VALUE_PILL_RADIUS: f64 = 2.5;
const VALUE_PILL_PADDING_X: f64 = 4.5;

const MAGENTA: (f32, f32, f32, f32) = (1.0, 0.32, 0.68, 0.78);
const MAGENTA_FILL: (f32, f32, f32, f32) = (1.0, 0.32, 0.68, 0.1);
const GAP_PILL: (f32, f32, f32, f32) = (0.886, 0.271, 0.686, 1.0);

#[derive(Clone, Copy)]
struct HandleRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Copy)]
struct PaddingHandle {
    side: &'static str,
    rect: HandleRect,
    value: f64,
}

#[derive(Clone, Copy)]
struct GapHandle {
    axis: &'static str,
    index: usize,
    rect: HandleRect,
    value: f64,
}

struct HandleLayout {
    padding: Vec<PaddingHandle>,
    gaps: Vec<GapHandle>,
}

fn is_flow_mode(node: &SceneNode) -> bool {
    matches!(
        node.layout_mode.value().map(|m| m.as_str()),
        Some("HORIZONTAL" | "VERTICAL")
    )
}

fn visible_layout_children<'a>(node: &SceneNode, graph: &'a Graph) -> Vec<&'a SceneNode> {
    let Some(ids) = node.child_ids.value() else {
        return Vec::new();
    };
    ids.iter()
        .filter_map(|id| graph.node(id))
        .filter(|child| {
            bool_truthy(&child.visible)
                && child.layout_positioning.value().map(|p| p.as_str()) != Some("ABSOLUTE")
        })
        .collect()
}

fn primary_gap_rects(node: &SceneNode, children: &[&SceneNode]) -> Vec<(usize, HandleRect)> {
    let item_spacing = num(&node.item_spacing);
    if children.len() < 2
        || item_spacing <= 0.0
        || node.primary_axis_align.value().map(|a| a.as_str()) == Some("SPACE_BETWEEN")
    {
        return Vec::new();
    }
    let is_row = node.layout_mode.value().map(|m| m.as_str()) == Some("HORIZONTAL");
    let pt = num(&node.padding_top);
    let pb = num(&node.padding_bottom);
    let pl = num(&node.padding_left);
    let pr = num(&node.padding_right);
    let nw = num(&node.width);
    let nh = num(&node.height);
    let mut rects = Vec::new();
    for index in 0..children.len() - 1 {
        let prev = children[index];
        let next = children[index + 1];
        let (prev_start, prev_end, next_start, next_end) = if is_row {
            let px = num(&prev.x);
            let nx = num(&next.x);
            (px, px + num(&prev.width), nx, nx + num(&next.width))
        } else {
            let py = num(&prev.y);
            let ny = num(&next.y);
            (py, py + num(&prev.height), ny, ny + num(&next.height))
        };
        let (start, end) = if next_start >= prev_start {
            (prev_end, next_start)
        } else {
            (next_end, prev_start)
        };
        if end <= start {
            continue;
        }
        let rect = if is_row {
            HandleRect {
                x: start,
                y: pt,
                width: end - start,
                height: nh - pt - pb,
            }
        } else {
            HandleRect {
                x: pl,
                y: start,
                width: nw - pl - pr,
                height: end - start,
            }
        };
        rects.push((index, rect));
    }
    rects
}

fn counter_gap_rects(node: &SceneNode, children: &[&SceneNode]) -> Vec<(usize, HandleRect)> {
    let counter_spacing = num(&node.counter_axis_spacing);
    if node.layout_wrap.value().map(|w| w.as_str()) != Some("WRAP")
        || counter_spacing <= 0.0
        || children.len() < 2
    {
        return Vec::new();
    }
    let is_row = node.layout_mode.value().map(|m| m.as_str()) == Some("HORIZONTAL");
    let mut lines: Vec<(f64, f64)> = Vec::new();
    for child in children {
        let (start, end) = if is_row {
            let cy = num(&child.y);
            (cy, cy + num(&child.height))
        } else {
            let cx = num(&child.x);
            (cx, cx + num(&child.width))
        };
        if let Some(line) = lines.iter_mut().find(|(ls, le)| start <= *le && end >= *ls) {
            line.0 = line.0.min(start);
            line.1 = line.1.max(end);
        } else {
            lines.push((start, end));
        }
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let pt = num(&node.padding_top);
    let pb = num(&node.padding_bottom);
    let pl = num(&node.padding_left);
    let pr = num(&node.padding_right);
    let nw = num(&node.width);
    let nh = num(&node.height);
    let mut rects = Vec::new();
    for index in 0..lines.len().saturating_sub(1) {
        let previous = lines[index];
        let next = lines[index + 1];
        if next.0 <= previous.1 {
            continue;
        }
        let rect = if is_row {
            HandleRect {
                x: pl,
                y: previous.1,
                width: nw - pl - pr,
                height: next.0 - previous.1,
            }
        } else {
            HandleRect {
                x: previous.1,
                y: pt,
                width: next.0 - previous.1,
                height: nh - pt - pb,
            }
        };
        rects.push((index, rect));
    }
    rects
}

fn measure_auto_layout_handles(node: &SceneNode, children: &[&SceneNode]) -> Option<HandleLayout> {
    if !is_flow_mode(node) {
        return None;
    }
    let laid_out: Vec<&SceneNode> = children
        .iter()
        .copied()
        .filter(|child| {
            bool_truthy(&child.visible)
                && child.type_.value().map(|t| t.as_str()) != Some("SLICE")
                && child.layout_positioning.value().map(|p| p.as_str()) != Some("ABSOLUTE")
        })
        .collect();
    let nw = num(&node.width);
    let nh = num(&node.height);
    let mut padding = Vec::new();
    let sides: [(&'static str, f64, HandleRect); 4] = [
        (
            "top",
            num(&node.padding_top),
            HandleRect {
                x: 0.0,
                y: 0.0,
                width: nw,
                height: num(&node.padding_top),
            },
        ),
        (
            "right",
            num(&node.padding_right),
            HandleRect {
                x: nw - num(&node.padding_right),
                y: 0.0,
                width: num(&node.padding_right),
                height: nh,
            },
        ),
        (
            "bottom",
            num(&node.padding_bottom),
            HandleRect {
                x: 0.0,
                y: nh - num(&node.padding_bottom),
                width: nw,
                height: num(&node.padding_bottom),
            },
        ),
        (
            "left",
            num(&node.padding_left),
            HandleRect {
                x: 0.0,
                y: 0.0,
                width: num(&node.padding_left),
                height: nh,
            },
        ),
    ];
    for (side, value, rect) in sides {
        if value <= 0.0 {
            continue;
        }
        padding.push(PaddingHandle { side, rect, value });
    }
    let mut gaps = Vec::new();
    let item_spacing = num(&node.item_spacing);
    for (index, rect) in primary_gap_rects(node, &laid_out) {
        gaps.push(GapHandle {
            axis: "primary",
            index,
            rect,
            value: item_spacing,
        });
    }
    let counter_spacing = num(&node.counter_axis_spacing);
    for (index, rect) in counter_gap_rects(node, &laid_out) {
        gaps.push(GapHandle {
            axis: "counter",
            index,
            rect,
            value: counter_spacing,
        });
    }
    Some(HandleLayout { padding, gaps })
}

fn c4f(c: (f32, f32, f32, f32)) -> Color4f {
    Color4f::new(c.0, c.1, c.2, c.3)
}

fn set_stroke(state: &mut SkiaState, color: (f32, f32, f32, f32)) {
    state.paints.aux_stroke.set_stroke_width(STROKE_WIDTH);
    state.paints.aux_stroke.set_color4f(c4f(color), None);
    state.paints.aux_stroke.set_path_effect(None);
}

fn draw_horizontal_tick(state: &SkiaState, canvas: &Canvas, x: f64, y: f64) {
    canvas.draw_line(
        ((x - TICK_LENGTH) as f32, y as f32),
        ((x + TICK_LENGTH) as f32, y as f32),
        &state.paints.aux_stroke,
    );
}

fn draw_vertical_tick(state: &SkiaState, canvas: &Canvas, x: f64, y: f64) {
    canvas.draw_line(
        (x as f32, (y - TICK_LENGTH) as f32),
        (x as f32, (y + TICK_LENGTH) as f32),
        &state.paints.aux_stroke,
    );
}

fn to_screen_rect(state: &SkiaState, r: (f64, f64, f64, f64)) -> Rect {
    Rect::new(
        (r.0 * state.zoom + state.pan_x) as f32,
        (r.1 * state.zoom + state.pan_y) as f32,
        ((r.0 + r.2) * state.zoom + state.pan_x) as f32,
        ((r.1 + r.3) * state.zoom + state.pan_y) as f32,
    )
}

fn draw_striped_rect(
    state: &mut SkiaState,
    canvas: &Canvas,
    rect_tuple: (f64, f64, f64, f64),
    color: (f32, f32, f32, f32),
    fill: (f32, f32, f32, f32),
) {
    if rect_tuple.2 <= 0.0 || rect_tuple.3 <= 0.0 {
        return;
    }
    let rect = to_screen_rect(state, rect_tuple);
    state.paints.aux_fill.set_color4f(c4f(fill), None);
    canvas.draw_rect(rect, &state.paints.aux_fill);

    let mut pb = PathBuilder::new();
    let left = rect.left;
    let top = rect.top;
    let right = rect.right;
    let bottom = rect.bottom;
    let mut sx = left - (bottom - top);
    while sx < right {
        pb.move_to((sx, bottom));
        pb.line_to((sx + (bottom - top), top));
        sx += STRIPE_GAP;
    }
    state.paints.aux_stroke.set_stroke_width(STRIPE_WIDTH);
    state.paints.aux_stroke.set_color4f(c4f(color), None);
    state.paints.aux_stroke.set_path_effect(None);
    canvas.save();
    canvas.clip_rect(rect, ClipOp::Intersect, true);
    let path = pb.detach();
    canvas.draw_path(&path, &state.paints.aux_stroke);
    canvas.restore();
}

fn draw_value_pill(
    state: &mut SkiaState,
    canvas: &Canvas,
    text: &str,
    x: f64,
    y: f64,
    color: (f32, f32, f32, f32),
) {
    let Some(font) = value_font(state) else {
        return;
    };
    let glyphs = font.text_to_glyphs_vec(text);
    let mut widths = vec![0.0f32; glyphs.len()];
    font.get_widths(&glyphs, &mut widths);
    let advance: f64 = widths.iter().map(|w| f64::from(*w)).sum();

    let mut bounds = vec![Rect::new_empty(); glyphs.len()];
    font.get_bounds(&glyphs, &mut bounds, None);
    let mut top = 0.0f64;
    let mut bottom = 0.0f64;
    for b in &bounds {
        top = top.min(f64::from(b.top));
        bottom = bottom.max(f64::from(b.bottom));
    }

    let width = advance + VALUE_PILL_PADDING_X * 2.0;
    let height = VALUE_PILL_HEIGHT;
    let rrect = RRect::new_rect_xy(
        Rect::new(
            (x - width / 2.0) as f32,
            (y - height / 2.0) as f32,
            (x + width / 2.0) as f32,
            (y + height / 2.0) as f32,
        ),
        VALUE_PILL_RADIUS as f32,
        VALUE_PILL_RADIUS as f32,
    );
    state.paints.aux_fill.set_color4f(c4f(color), None);
    canvas.draw_rrect(rrect, &state.paints.aux_fill);
    state
        .paints
        .aux_fill
        .set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    draw_text(
        canvas,
        text,
        x - advance / 2.0,
        y - (top + bottom) / 2.0,
        &state.paints.aux_fill,
        &font,
    );
}

fn absolute_rect(graph: &Graph, node: &SceneNode, rect: HandleRect) -> (f64, f64, f64, f64) {
    let (ax, ay) = graph.absolute_position_of(node);
    (ax + rect.x, ay + rect.y, rect.width, rect.height)
}

fn draw_baseline_ticks(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    layout: &HandleLayout,
) {
    let (ax, ay) = graph.absolute_position_of(node);
    let nw = num(&node.width);
    let nh = num(&node.height);
    let x_center = (ax + nw / 2.0) * state.zoom + state.pan_x;
    let y_center = (ay + nh / 2.0) * state.zoom + state.pan_y;

    set_stroke(state, MAGENTA);
    let pt = num(&node.padding_top);
    let pb = num(&node.padding_bottom);
    let pl = num(&node.padding_left);
    let pr = num(&node.padding_right);
    if pt > 0.0 {
        draw_horizontal_tick(
            state,
            canvas,
            x_center,
            (ay + pt / 2.0) * state.zoom + state.pan_y,
        );
    }
    if pb > 0.0 {
        draw_horizontal_tick(
            state,
            canvas,
            x_center,
            (ay + nh - pb / 2.0) * state.zoom + state.pan_y,
        );
    }
    if pl > 0.0 {
        draw_vertical_tick(
            state,
            canvas,
            (ax + pl / 2.0) * state.zoom + state.pan_x,
            y_center,
        );
    }
    if pr > 0.0 {
        draw_vertical_tick(
            state,
            canvas,
            (ax + nw - pr / 2.0) * state.zoom + state.pan_x,
            y_center,
        );
    }

    set_stroke(state, MAGENTA);
    for gap in &layout.gaps {
        let (x, y, width, height) = absolute_rect(graph, node, gap.rect);
        if width <= height {
            draw_vertical_tick(
                state,
                canvas,
                (x + width / 2.0) * state.zoom + state.pan_x,
                y_center,
            );
        } else {
            draw_horizontal_tick(
                state,
                canvas,
                x_center,
                (y + height / 2.0) * state.zoom + state.pan_y,
            );
        }
    }
}

fn draw_spacing_hover(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    layout: &HandleLayout,
    hover: &AutoLayoutHover,
    show_value: bool,
) {
    let target_axis = hover.axis.as_deref().unwrap_or("primary");
    let shown = layout
        .gaps
        .iter()
        .find(|gap| gap.axis == target_axis && Some(gap.index) == hover.index)
        .or_else(|| layout.gaps.first());
    let Some(shown) = shown else {
        return;
    };
    let rect = absolute_rect(graph, node, shown.rect);
    draw_striped_rect(state, canvas, rect, MAGENTA, MAGENTA_FILL);
    if !show_value {
        return;
    }
    let (x, y, width, height) = rect;
    let label = format!("{}", js_math_round(shown.value) as i64);
    draw_value_pill(
        state,
        canvas,
        &label,
        (x + width / 2.0) * state.zoom + state.pan_x + VALUE_OFFSET,
        (y + height / 2.0) * state.zoom + state.pan_y - VALUE_OFFSET,
        GAP_PILL,
    );
}

fn draw_padding_hover(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    layout: &HandleLayout,
    hover: &AutoLayoutHover,
    show_value: bool,
) {
    let Some(handle) = layout
        .padding
        .iter()
        .find(|p| Some(p.side) == hover.side.as_deref())
    else {
        return;
    };
    let rect = absolute_rect(graph, node, handle.rect);
    draw_striped_rect(state, canvas, rect, MAGENTA, MAGENTA_FILL);
    if !show_value {
        return;
    }
    let (x, y, width, height) = rect;
    let label = format!("{}", js_math_round(handle.value) as i64);
    draw_value_pill(
        state,
        canvas,
        &label,
        (x + width / 2.0) * state.zoom + state.pan_x + VALUE_OFFSET,
        (y + height / 2.0) * state.zoom + state.pan_y - VALUE_OFFSET,
        GAP_PILL,
    );
}

/// `drawAutoLayoutSpacing(r, canvas, graph, nodeId)` (`auto-layout-hover.ts:270`).
pub fn draw_auto_layout_spacing(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node_id: &JsString,
) {
    let Some(node) = graph.node(node_id) else {
        return;
    };
    if !is_flow_mode(node) {
        return;
    }
    let children = visible_layout_children(node, graph);
    let Some(layout) = measure_auto_layout_handles(node, &children) else {
        return;
    };
    for band in layout
        .padding
        .iter()
        .map(|p| (p.rect, p.value))
        .chain(layout.gaps.iter().map(|g| (g.rect, g.value)))
    {
        let rect = absolute_rect(graph, node, band.0);
        draw_striped_rect(state, canvas, rect, MAGENTA, MAGENTA_FILL);
        let (x, y, width, height) = rect;
        let label = format!("{}", js_math_round(band.1) as i64);
        draw_value_pill(
            state,
            canvas,
            &label,
            (x + width / 2.0) * state.zoom + state.pan_x + VALUE_OFFSET,
            (y + height / 2.0) * state.zoom + state.pan_y - VALUE_OFFSET,
            GAP_PILL,
        );
    }
}

/// `drawAutoLayoutHover(r, canvas, graph, hover)` (`auto-layout-hover.ts:294`).
pub fn draw_auto_layout_hover(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    hover: Option<&AutoLayoutHover>,
) {
    let Some(hover) = hover else {
        return;
    };
    let Some(node) = graph.node(&hover.node_id) else {
        return;
    };
    if !is_flow_mode(node) {
        return;
    }
    let children = visible_layout_children(node, graph);
    let Some(layout) = measure_auto_layout_handles(node, &children) else {
        return;
    };

    if hover.kind == "children" {
        stroke_layout_children(state, canvas, graph, node, None);
    }
    if hover.kind == "spacing" || hover.kind == "spacing-value" {
        draw_spacing_hover(
            state,
            canvas,
            graph,
            node,
            &layout,
            hover,
            hover.kind == "spacing-value",
        );
    }
    if hover.kind == "padding" || hover.kind == "padding-value" {
        draw_padding_hover(
            state,
            canvas,
            graph,
            node,
            &layout,
            hover,
            hover.kind == "padding-value",
        );
    }
    draw_baseline_ticks(state, canvas, graph, node, &layout);
}
