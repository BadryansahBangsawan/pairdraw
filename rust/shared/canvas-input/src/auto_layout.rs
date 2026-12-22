//! `packages/vue/src/shared/input/auto-layout/{index,drag,hover}.ts` and the handle layout,
//! hit test and drag changes of `packages/core/src/layout/auto-layout-handles.ts`.

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};
use serde_json::Value;

use crate::world::{
    f64_field, is_generated_frame, kind_of, layout_mode, layout_positioning, layout_wrap, visible,
};

const TICK_TOLERANCE: f64 = 8.0;

fn id_of(node: &SceneNode) -> String {
    node.id
        .value()
        .map(|id| String::from_utf16_lossy(&id.0))
        .unwrap_or_default()
}

fn parent_of(node: &SceneNode) -> Option<String> {
    node.parent_id
        .value()
        .and_then(|p| p.as_ref())
        .map(|id| String::from_utf16_lossy(&id.0))
}

fn height_of(node: &SceneNode) -> f64 {
    f64_field(&node.height)
}
fn width_of(node: &SceneNode) -> f64 {
    f64_field(&node.width)
}
fn x_of(node: &SceneNode) -> f64 {
    f64_field(&node.x)
}
fn y_of(node: &SceneNode) -> f64 {
    f64_field(&node.y)
}

fn resolve_layout_direction(node: &SceneNode, inherited: &str) -> String {
    let own = node
        .layout_direction
        .value()
        .map(|d| d.as_str())
        .unwrap_or("AUTO");
    if own == "AUTO" {
        inherited.to_owned()
    } else {
        own.to_owned()
    }
}

fn layout_direction_for(graph: &Graph, node: &SceneNode) -> String {
    match parent_of(node).and_then(|id| graph.node(&JsString::from(id.as_str()))) {
        Some(parent) => {
            let inherited = layout_direction_for(graph, parent);
            resolve_layout_direction(node, &inherited)
        }
        None => resolve_layout_direction(node, "LTR"),
    }
}

fn is_rtl_row(graph: &Graph, parent: &SceneNode, is_row: bool) -> bool {
    is_row && layout_direction_for(graph, parent) == "RTL"
}

fn absolute_position(graph: &mut Graph, id: &str) -> (f64, f64) {
    graph.get_absolute_position(&JsString::from(id))
}

fn children_nodes(graph: &Graph, id: &str) -> Vec<SceneNode> {
    graph
        .get_children(&JsString::from(id))
        .iter()
        .filter_map(|child| graph.node(child).cloned())
        .collect()
}

/// `computeIndicatorPosition(children, insertIndex, parent, parentAbs, isRow, editor)`.
pub fn compute_indicator_position(
    graph: &mut Graph,
    parent: &SceneNode,
    parent_abs: (f64, f64),
    children: &[SceneNode],
    insert_index: i64,
    is_row: bool,
) -> f64 {
    let rtl_row = is_rtl_row(graph, parent, is_row);
    if children.is_empty() {
        if is_row {
            return if rtl_row {
                parent_abs.0 + width_of(parent) - f64_field(&parent.padding_right)
            } else {
                parent_abs.0 + f64_field(&parent.padding_left)
            };
        }
        return parent_abs.1 + f64_field(&parent.padding_top);
    }
    let item_spacing = f64_field(&parent.item_spacing);
    if insert_index == 0 {
        let first = &children[0];
        let first_abs = absolute_position(graph, &id_of(first));
        if is_row {
            return if rtl_row {
                first_abs.0 + width_of(first) + item_spacing / 2.0
            } else {
                first_abs.0 - item_spacing / 2.0
            };
        }
        return first_abs.1 - item_spacing / 2.0;
    }
    if insert_index >= children.len() as i64 {
        let last = &children[children.len() - 1];
        let last_abs = absolute_position(graph, &id_of(last));
        if is_row {
            return if rtl_row {
                last_abs.0 - item_spacing / 2.0
            } else {
                last_abs.0 + width_of(last) + item_spacing / 2.0
            };
        }
        return last_abs.1 + height_of(last) + item_spacing / 2.0;
    }
    let prev = &children[(insert_index - 1) as usize];
    let next = &children[insert_index as usize];
    let prev_abs = absolute_position(graph, &id_of(prev));
    let next_abs = absolute_position(graph, &id_of(next));
    if is_row {
        if rtl_row {
            (prev_abs.0 + next_abs.0 + width_of(next)) / 2.0
        } else {
            (prev_abs.0 + width_of(prev) + next_abs.0) / 2.0
        }
    } else {
        (prev_abs.1 + height_of(prev) + next_abs.1) / 2.0
    }
}

fn filtered_to_real_index(
    graph: &Graph,
    parent_id: &str,
    insert_index: i64,
    moving_ids: &[String],
) -> i64 {
    let all_children = children_nodes(graph, parent_id);
    let mut real_index = 0i64;
    let mut filtered_count = 0i64;
    for child in &all_children {
        if moving_ids.contains(&id_of(child)) {
            continue;
        }
        if layout_positioning(child) == "ABSOLUTE" {
            real_index += 1;
            continue;
        }
        if filtered_count == insert_index {
            break;
        }
        filtered_count += 1;
        real_index += 1;
    }
    real_index
}

struct FlowLine {
    offset: i64,
    children: Vec<SceneNode>,
    cross_start: f64,
    cross_end: f64,
}

fn flow_lines(
    graph: &mut Graph,
    parent: &SceneNode,
    children: &[SceneNode],
    is_row: bool,
) -> Vec<FlowLine> {
    let mut lines: Vec<FlowLine> = Vec::new();
    for (index, child) in children.iter().enumerate() {
        let abs = absolute_position(graph, &id_of(child));
        let start = if is_row { abs.1 } else { abs.0 };
        let size = if is_row {
            height_of(child)
        } else {
            width_of(child)
        };
        let end = start + size;
        let wrap = layout_wrap(parent) == "WRAP";
        let line = if wrap {
            lines.last_mut()
        } else {
            lines.first_mut()
        };
        if let Some(line) = line
            && (!wrap || start < line.cross_end)
        {
            line.children.push(child.clone());
            line.cross_start = line.cross_start.min(start);
            line.cross_end = line.cross_end.max(end);
            continue;
        }
        lines.push(FlowLine {
            offset: index as i64,
            children: vec![child.clone()],
            cross_start: start,
            cross_end: end,
        });
    }
    lines
}

fn line_at(lines: &[FlowLine], cross: f64) -> Option<&FlowLine> {
    for (i, line) in lines.iter().enumerate() {
        match lines.get(i + 1) {
            Some(next) => {
                if cross < (line.cross_end + next.cross_start) / 2.0 {
                    return Some(line);
                }
            }
            None => return Some(line),
        }
    }
    None
}

struct Insertion<'a> {
    line: Option<&'a FlowLine>,
    line_index: i64,
    real_index: i64,
}

fn auto_layout_insertion<'a>(
    graph: &mut Graph,
    parent: &SceneNode,
    cx: f64,
    cy: f64,
    moving_ids: &[String],
    lines: &'a [FlowLine],
) -> Insertion<'a> {
    let is_row = layout_mode(parent) == "HORIZONTAL";
    let rtl_row = is_rtl_row(graph, parent, is_row);
    let line = line_at(lines, if is_row { cy } else { cx });
    let line_children: &[SceneNode] = line.map_or(&[], |l| l.children.as_slice());
    let mut line_index = line_children.len() as i64;
    for (i, child) in line_children.iter().enumerate() {
        let child_abs = absolute_position(graph, &id_of(child));
        let mid = if is_row {
            child_abs.0 + width_of(child) / 2.0
        } else {
            child_abs.1 + height_of(child) / 2.0
        };
        let cursor = if is_row { cx } else { cy };
        let should_insert_before = if rtl_row { cursor > mid } else { cursor < mid };
        if should_insert_before {
            line_index = i as i64;
            break;
        }
    }
    let insert_index = line.map_or(0, |l| l.offset) + line_index;
    let real_index = filtered_to_real_index(graph, &id_of(parent), insert_index, moving_ids);
    Insertion {
        line,
        line_index,
        real_index,
    }
}

fn flow_children(graph: &Graph, parent_id: &str, moving_ids: &[String]) -> Vec<SceneNode> {
    children_nodes(graph, parent_id)
        .into_iter()
        .filter(|c| layout_positioning(c) != "ABSOLUTE" && !moving_ids.contains(&id_of(c)))
        .collect()
}

/// `autoLayoutInsertIndex(parent, cx, cy, editor, movingIds)`.
pub fn auto_layout_insert_index(
    graph: &mut Graph,
    parent_id: &str,
    cx: f64,
    cy: f64,
    moving_ids: &[String],
) -> Result<i64, String> {
    let parent = graph
        .node(&JsString::from(parent_id))
        .cloned()
        .ok_or_else(|| "no parent".to_owned())?;
    let children = flow_children(graph, parent_id, moving_ids);
    let is_row = layout_mode(&parent) == "HORIZONTAL";
    let lines = flow_lines(graph, &parent, &children, is_row);
    let insertion = auto_layout_insertion(graph, &parent, cx, cy, moving_ids, &lines);
    Ok(insertion.real_index)
}

/// The layout insert indicator `computeAutoLayoutIndicatorForFrame` sets: `None` is null.
pub struct Indicator {
    pub parent_id: String,
    pub index: i64,
    pub x: f64,
    pub y: f64,
    pub length: f64,
    pub direction: &'static str,
}

/// `computeAutoLayoutIndicatorForFrame(parent, cx, cy, editor, movingIds)`.
pub fn indicator_for_frame(
    graph: &mut Graph,
    parent_id: &str,
    cx: f64,
    cy: f64,
    moving_ids: &[String],
) -> Result<Option<Indicator>, String> {
    let parent = graph
        .node(&JsString::from(parent_id))
        .cloned()
        .ok_or_else(|| "no parent".to_owned())?;
    let children = flow_children(graph, parent_id, moving_ids);
    let is_row = layout_mode(&parent) == "HORIZONTAL";
    let lines = flow_lines(graph, &parent, &children, is_row);
    let insertion = auto_layout_insertion(graph, &parent, cx, cy, moving_ids, &lines);
    let parent_abs = absolute_position(graph, &id_of(&parent));
    if moving_ids.len() == 1 {
        let moving_id = &moving_ids[0];
        let moving_node = graph.node(&JsString::from(moving_id.as_str())).cloned();
        let current_index = parent
            .child_ids
            .value()
            .map(|ids| {
                ids.iter()
                    .position(|id| String::from_utf16_lossy(&id.0) == *moving_id)
                    .map(|i| i as i64)
                    .unwrap_or(-1)
            })
            .unwrap_or(-1);
        if let Some(node) = moving_node
            && parent_of(&node).as_deref() == Some(parent_id)
            && insertion.real_index == current_index
        {
            return Ok(None);
        }
    }
    let indicator_pos = compute_indicator_position(
        graph,
        &parent,
        parent_abs,
        insertion.line.map_or(&[], |l| l.children.as_slice()),
        insertion.line_index,
        is_row,
    );
    let (cross_start, cross_length) = if layout_wrap(&parent) == "WRAP" {
        match insertion.line {
            Some(line) => (line.cross_start, line.cross_end - line.cross_start),
            None => default_cross_extent(&parent, parent_abs, is_row),
        }
    } else {
        default_cross_extent(&parent, parent_abs, is_row)
    };
    Ok(Some(Indicator {
        parent_id: parent_id.to_owned(),
        index: insertion.real_index,
        x: if is_row { indicator_pos } else { cross_start },
        y: if is_row { cross_start } else { indicator_pos },
        length: cross_length,
        direction: if is_row { "VERTICAL" } else { "HORIZONTAL" },
    }))
}

fn default_cross_extent(parent: &SceneNode, parent_abs: (f64, f64), is_row: bool) -> (f64, f64) {
    if is_row {
        (
            parent_abs.1 + f64_field(&parent.padding_top),
            height_of(parent) - f64_field(&parent.padding_top) - f64_field(&parent.padding_bottom),
        )
    } else {
        (
            parent_abs.0 + f64_field(&parent.padding_left),
            width_of(parent) - f64_field(&parent.padding_left) - f64_field(&parent.padding_right),
        )
    }
}

// ---------------------------------------------------------------------------------------------
// Auto layout handles (`packages/core/src/layout/auto-layout-handles.ts`)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone)]
pub struct PaddingHandle {
    pub side: &'static str,
    pub rect: Rect,
    pub value: f64,
}

#[derive(Debug, Clone)]
pub struct GapHandle {
    pub axis: &'static str,
    pub index: i64,
    pub rect: Rect,
    pub value: f64,
}

#[derive(Debug, Clone)]
pub struct HandleLayout {
    pub node_id: String,
    pub layout_mode: &'static str,
    pub editable: bool,
    pub padding: Vec<PaddingHandle>,
    pub gaps: Vec<GapHandle>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleHit {
    Padding(&'static str),
    Gap { axis: &'static str, index: i64 },
}

fn laid_out_children(graph: &Graph, node_id: &str) -> Vec<SceneNode> {
    children_nodes(graph, node_id)
        .into_iter()
        .filter(|child| {
            visible(child) && kind_of(child) != "SLICE" && layout_positioning(child) != "ABSOLUTE"
        })
        .collect()
}

fn primary_gap_rects(node: &SceneNode, children: &[SceneNode]) -> Vec<(i64, Rect)> {
    let item_spacing = f64_field(&node.item_spacing);
    if children.len() < 2
        || item_spacing <= 0.0
        || node.primary_axis_align.value().map(|a| a.as_str()) == Some("SPACE_BETWEEN")
    {
        return Vec::new();
    }
    let is_row = layout_mode(node) == "HORIZONTAL";
    let mut rects = Vec::new();
    for index in 0..children.len() - 1 {
        let prev = &children[index];
        let next = &children[index + 1];
        let prev_start = if is_row { x_of(prev) } else { y_of(prev) };
        let prev_end = if is_row {
            x_of(prev) + width_of(prev)
        } else {
            y_of(prev) + height_of(prev)
        };
        let next_start = if is_row { x_of(next) } else { y_of(next) };
        let next_end = if is_row {
            x_of(next) + width_of(next)
        } else {
            y_of(next) + height_of(next)
        };
        let start = if next_start >= prev_start {
            prev_end
        } else {
            next_end
        };
        let end = if next_start >= prev_start {
            next_start
        } else {
            prev_start
        };
        if end <= start {
            continue;
        }
        rects.push((
            index as i64,
            if is_row {
                Rect {
                    x: start,
                    y: f64_field(&node.padding_top),
                    width: end - start,
                    height: height_of(node)
                        - f64_field(&node.padding_top)
                        - f64_field(&node.padding_bottom),
                }
            } else {
                Rect {
                    x: f64_field(&node.padding_left),
                    y: start,
                    width: width_of(node)
                        - f64_field(&node.padding_left)
                        - f64_field(&node.padding_right),
                    height: end - start,
                }
            },
        ));
    }
    rects
}

fn counter_gap_rects(node: &SceneNode, children: &[SceneNode]) -> Vec<(i64, Rect)> {
    let counter_spacing = f64_field(&node.counter_axis_spacing);
    if layout_wrap(node) != "WRAP" || counter_spacing <= 0.0 || children.len() < 2 {
        return Vec::new();
    }
    let is_row = layout_mode(node) == "HORIZONTAL";
    let mut lines: Vec<(f64, f64)> = Vec::new();
    for child in children {
        let start = if is_row { y_of(child) } else { x_of(child) };
        let end = if is_row {
            y_of(child) + height_of(child)
        } else {
            x_of(child) + width_of(child)
        };
        if let Some(line) = lines.iter_mut().find(|(candidate_start, candidate_end)| {
            start <= *candidate_end && end >= *candidate_start
        }) {
            line.0 = line.0.min(start);
            line.1 = line.1.max(end);
        } else {
            lines.push((start, end));
        }
    }
    lines.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut rects = Vec::new();
    for index in 0..lines.len().saturating_sub(1) {
        let previous = lines[index];
        let next = lines[index + 1];
        if next.0 <= previous.1 {
            continue;
        }
        rects.push((
            index as i64,
            if is_row {
                Rect {
                    x: f64_field(&node.padding_left),
                    y: previous.1,
                    width: width_of(node)
                        - f64_field(&node.padding_left)
                        - f64_field(&node.padding_right),
                    height: next.0 - previous.1,
                }
            } else {
                Rect {
                    x: previous.1,
                    y: f64_field(&node.padding_top),
                    width: next.0 - previous.1,
                    height: height_of(node)
                        - f64_field(&node.padding_top)
                        - f64_field(&node.padding_bottom),
                }
            },
        ));
    }
    rects
}

fn padding_band(node: &SceneNode, side: &'static str, value: f64) -> Rect {
    match side {
        "top" => Rect {
            x: 0.0,
            y: 0.0,
            width: width_of(node),
            height: value,
        },
        "right" => Rect {
            x: width_of(node) - value,
            y: 0.0,
            width: value,
            height: height_of(node),
        },
        "bottom" => Rect {
            x: 0.0,
            y: height_of(node) - value,
            width: width_of(node),
            height: value,
        },
        _ => Rect {
            x: 0.0,
            y: 0.0,
            width: value,
            height: height_of(node),
        },
    }
}

/// `measureAutoLayoutHandles(node, children)`.
pub fn measure_auto_layout_handles(
    graph: &Graph,
    node_id: &str,
) -> Result<Option<HandleLayout>, String> {
    let node = graph
        .node(&JsString::from(node_id))
        .ok_or_else(|| "no node".to_owned())?;
    let lay = laid_out_children(graph, node_id);
    Ok(measure_auto_layout_handles_of(node, &lay))
}

/// `measureAutoLayoutHandles(node, children)` on nodes directly.
pub fn measure_auto_layout_handles_of(
    node: &SceneNode,
    children: &[SceneNode],
) -> Option<HandleLayout> {
    let mode = layout_mode(node);
    if mode != "HORIZONTAL" && mode != "VERTICAL" {
        return None;
    }
    let lay: Vec<SceneNode> = children
        .iter()
        .filter(|child| {
            visible(child) && kind_of(child) != "SLICE" && layout_positioning(child) != "ABSOLUTE"
        })
        .cloned()
        .collect();
    let mut padding = Vec::new();
    for side in ["top", "right", "bottom", "left"] {
        let value = match side {
            "top" => f64_field(&node.padding_top),
            "right" => f64_field(&node.padding_right),
            "bottom" => f64_field(&node.padding_bottom),
            _ => f64_field(&node.padding_left),
        };
        if value <= 0.0 {
            continue;
        }
        padding.push(PaddingHandle {
            side,
            rect: padding_band(node, side, value),
            value,
        });
    }
    let mut gaps = Vec::new();
    for (index, rect) in primary_gap_rects(node, &lay) {
        gaps.push(GapHandle {
            axis: "primary",
            index,
            rect,
            value: f64_field(&node.item_spacing),
        });
    }
    for (index, rect) in counter_gap_rects(node, &lay) {
        gaps.push(GapHandle {
            axis: "counter",
            index,
            rect,
            value: f64_field(&node.counter_axis_spacing),
        });
    }
    Some(HandleLayout {
        node_id: id_of(node),
        layout_mode: if mode == "HORIZONTAL" {
            "HORIZONTAL"
        } else {
            "VERTICAL"
        },
        editable: !is_generated_frame(node),
        padding,
        gaps,
    })
}

fn contains(rect: Rect, x: f64, y: f64) -> bool {
    x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height
}

fn edge_distance(handle: &PaddingHandle, x: f64, y: f64) -> f64 {
    match handle.side {
        "top" => y,
        "bottom" => handle.rect.y + handle.rect.height - y,
        "left" => x,
        _ => handle.rect.x + handle.rect.width - x,
    }
}

/// `hitAutoLayoutHandle(layout, x, y)`.
pub fn hit_auto_layout_handle(layout: Option<&HandleLayout>, x: f64, y: f64) -> Option<HandleHit> {
    let layout = layout?;
    let mut nearest: Option<&PaddingHandle> = None;
    for handle in &layout.padding {
        if !contains(handle.rect, x, y) {
            continue;
        }
        if nearest.is_none_or(|current| edge_distance(handle, x, y) <= edge_distance(current, x, y))
        {
            nearest = Some(handle);
        }
    }
    if let Some(handle) = nearest {
        return Some(HandleHit::Padding(handle.side));
    }
    for handle in &layout.gaps {
        if contains(handle.rect, x, y) {
            return Some(HandleHit::Gap {
                axis: handle.axis,
                index: handle.index,
            });
        }
    }
    None
}

/// The drag input (`AutoLayoutDragInput`).
#[derive(Debug, Clone, Copy)]
pub struct DragInput {
    pub dx: f64,
    pub dy: f64,
    pub zoom: f64,
    pub alt: bool,
    pub shift: bool,
    pub big_nudge: Option<f64>,
}

fn js_round(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

fn padding_delta(side: &str, dx: f64, dy: f64) -> f64 {
    match side {
        "top" => dy,
        "bottom" => -dy,
        "left" => dx,
        _ => -dx,
    }
}

fn gap_delta(layout_mode: &str, axis: &str, dx: f64, dy: f64) -> f64 {
    let horizontal = layout_mode == "HORIZONTAL";
    if axis == "counter" {
        if horizontal { dy } else { dx }
    } else if horizontal {
        dx
    } else {
        dy
    }
}

/// The properties `autoLayoutDragChanges` writes, in JS insertion order as `(field, value)`.
pub fn auto_layout_drag_changes(
    layout: &HandleLayout,
    hit: HandleHit,
    input: DragInput,
) -> (f64, Vec<(&'static str, f64)>) {
    let (value, handle_value, kind) = match hit {
        HandleHit::Padding(side) => (
            layout
                .padding
                .iter()
                .find(|h| h.side == side)
                .map_or(0.0, |h| h.value),
            layout
                .padding
                .iter()
                .find(|h| h.side == side)
                .map_or(0.0, |h| h.value),
            "padding",
        ),
        HandleHit::Gap { axis, index } => (
            layout
                .gaps
                .iter()
                .find(|h| h.axis == axis && h.index == index)
                .map_or(0.0, |h| h.value),
            layout
                .gaps
                .iter()
                .find(|h| h.axis == axis && h.index == index)
                .map_or(0.0, |h| h.value),
            "gap",
        ),
    };
    let _ = handle_value;
    let delta = match hit {
        HandleHit::Padding(side) => padding_delta(side, input.dx, input.dy),
        HandleHit::Gap { axis, .. } => gap_delta(layout.layout_mode, axis, input.dx, input.dy),
    };
    let zoom = if input.zoom > 0.0 { input.zoom } else { 1.0 };
    let raw = value + delta / zoom;
    let step = match input.big_nudge {
        Some(nudge) if nudge > 0.0 => nudge,
        _ => 10.0,
    };
    let value = if input.shift {
        (js_round(raw / step) * step).max(0.0)
    } else {
        js_round(raw).max(0.0)
    };
    if kind == "padding"
        && let HandleHit::Padding(side) = hit
    {
        if input.alt && input.shift {
            return (
                value,
                vec![
                    ("paddingTop", value),
                    ("paddingRight", value),
                    ("paddingBottom", value),
                    ("paddingLeft", value),
                ],
            );
        }
        if input.alt {
            return match side {
                "top" | "bottom" => (value, vec![("paddingTop", value), ("paddingBottom", value)]),
                _ => (value, vec![("paddingLeft", value), ("paddingRight", value)]),
            };
        }
        return match side {
            "top" => (value, vec![("paddingTop", value)]),
            "right" => (value, vec![("paddingRight", value)]),
            "bottom" => (value, vec![("paddingBottom", value)]),
            _ => (value, vec![("paddingLeft", value)]),
        };
    }
    if let HandleHit::Gap { axis, .. } = hit
        && axis == "counter"
    {
        return (value, vec![("counterAxisSpacing", value)]);
    }
    (value, vec![("itemSpacing", value)])
}

// ---------------------------------------------------------------------------------------------
// Auto layout hover (`packages/vue/src/shared/input/auto-layout/hover.ts`)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum AutoLayoutHover {
    Padding {
        node_id: String,
        kind: &'static str,
        side: &'static str,
    },
    Spacing {
        node_id: String,
        kind: &'static str,
        axis: &'static str,
        index: i64,
    },
    Children {
        node_id: String,
        index: i64,
    },
    Frame {
        node_id: String,
    },
}

impl AutoLayoutHover {
    pub fn to_json(&self) -> Value {
        match self {
            AutoLayoutHover::Padding {
                node_id,
                kind,
                side,
            } => serde_json::json!({ "nodeId": node_id, "kind": kind, "side": side }),
            AutoLayoutHover::Spacing {
                node_id,
                kind,
                axis,
                index,
            } => serde_json::json!({
                "nodeId": node_id, "kind": kind, "axis": axis, "index": index
            }),
            AutoLayoutHover::Children { node_id, index } => {
                serde_json::json!({ "nodeId": node_id, "kind": "children", "index": index })
            }
            AutoLayoutHover::Frame { node_id } => {
                serde_json::json!({ "nodeId": node_id, "kind": "frame" })
            }
        }
    }
}

fn visible_layout_children(graph: &Graph, node: &SceneNode) -> Vec<SceneNode> {
    children_nodes(graph, &id_of(node))
        .into_iter()
        .filter(|child| visible(child) && layout_positioning(child) != "ABSOLUTE")
        .collect()
}

fn is_near(value: f64, target: f64) -> bool {
    (value - target).abs() <= TICK_TOLERANCE
}

fn resolve_padding_hover(
    graph: &Graph,
    node: &SceneNode,
    local_x: f64,
    local_y: f64,
) -> Option<AutoLayoutHover> {
    let layout = measure_auto_layout_handles(graph, &id_of(node)).ok()??;
    let HandleHit::Padding(side) = hit_auto_layout_handle(Some(&layout), local_x, local_y)? else {
        return None;
    };
    let handle = layout.padding.iter().find(|p| p.side == side)?;
    let vertical = side == "left" || side == "right";
    let tick_x = handle.rect.x + handle.rect.width / 2.0;
    let tick_y = handle.rect.y + handle.rect.height / 2.0;
    let at_tick = if vertical {
        is_near(local_y, height_of(node) / 2.0) && is_near(local_x, tick_x)
    } else {
        is_near(local_x, width_of(node) / 2.0) && is_near(local_y, tick_y)
    };
    Some(AutoLayoutHover::Padding {
        node_id: id_of(node),
        kind: if at_tick { "padding-value" } else { "padding" },
        side,
    })
}

fn resolve_spacing_hover(
    graph: &Graph,
    node: &SceneNode,
    local_x: f64,
    local_y: f64,
) -> Option<AutoLayoutHover> {
    let layout = measure_auto_layout_handles(graph, &id_of(node)).ok()??;
    let HandleHit::Gap { axis, index } = hit_auto_layout_handle(Some(&layout), local_x, local_y)?
    else {
        return None;
    };
    let handle = layout
        .gaps
        .iter()
        .find(|g| g.axis == axis && g.index == index)?;
    let at_tick = is_near(local_x, handle.rect.x + handle.rect.width / 2.0)
        && is_near(local_y, handle.rect.y + handle.rect.height / 2.0);
    Some(AutoLayoutHover::Spacing {
        node_id: id_of(node),
        kind: if at_tick { "spacing-value" } else { "spacing" },
        axis,
        index,
    })
}

fn resolve_children_hover(
    node: &SceneNode,
    children: &[SceneNode],
    local_x: f64,
    local_y: f64,
) -> Option<AutoLayoutHover> {
    for (i, child) in children.iter().enumerate() {
        if local_x >= x_of(child)
            && local_x <= x_of(child) + width_of(child)
            && local_y >= y_of(child)
            && local_y <= y_of(child) + height_of(child)
        {
            return Some(AutoLayoutHover::Children {
                node_id: id_of(node),
                index: i as i64,
            });
        }
    }
    None
}

/// `resolveAutoLayoutHover(cx, cy, editor)` with one selected id.
pub fn resolve_auto_layout_hover(
    graph: &mut Graph,
    selected: Option<&str>,
    cx: f64,
    cy: f64,
) -> Result<Option<AutoLayoutHover>, String> {
    let Some(node_id) = selected else {
        return Ok(None);
    };
    let Some(node) = graph.node(&JsString::from(node_id)).cloned() else {
        return Ok(None);
    };
    let mode = layout_mode(&node);
    if mode != "HORIZONTAL" && mode != "VERTICAL" {
        return Ok(None);
    }
    if is_generated_frame(&node) {
        return Ok(None);
    }
    let abs = absolute_position(graph, node_id);
    let local_x = cx - abs.0;
    let local_y = cy - abs.1;
    if local_x < 0.0 || local_y < 0.0 || local_x > width_of(&node) || local_y > height_of(&node) {
        return Ok(None);
    }
    let children = visible_layout_children(graph, &node);
    Ok(resolve_padding_hover(graph, &node, local_x, local_y)
        .or_else(|| resolve_spacing_hover(graph, &node, local_x, local_y))
        .or_else(|| resolve_children_hover(&node, &children, local_x, local_y))
        .or(Some(AutoLayoutHover::Frame {
            node_id: id_of(&node),
        })))
}

/// `autoLayoutValueField(hover)`.
pub fn auto_layout_value_field(hover: &AutoLayoutHover) -> Option<&'static str> {
    match hover {
        AutoLayoutHover::Padding { side, .. } => match *side {
            "top" => Some("paddingTop"),
            "right" => Some("paddingRight"),
            "bottom" => Some("paddingBottom"),
            "left" => Some("paddingLeft"),
            _ => None,
        },
        AutoLayoutHover::Spacing { axis, .. } => Some(if *axis == "counter" {
            "counterAxisSpacing"
        } else {
            "itemSpacing"
        }),
        _ => None,
    }
}

/// `Array.prototype.at(index)` on `len` items: truncates toward zero and counts negatives from
/// the end; `None` is `undefined`.
fn js_at_index(len: usize, index: f64) -> Option<usize> {
    let integer = if index.is_nan() { 0.0 } else { index.trunc() };
    let at = if integer >= 0.0 {
        integer
    } else {
        len as f64 + integer
    };
    if at < 0.0 || at >= len as f64 {
        None
    } else {
        Some(at as usize)
    }
}

/// `autoLayoutValueAnchor(editor, nodeId, field, gap)`.
pub fn auto_layout_value_anchor(
    graph: &mut Graph,
    node_id: &str,
    field: &str,
    gap: f64,
) -> Result<Option<(f64, f64)>, String> {
    let Some(node) = graph.node(&JsString::from(node_id)).cloned() else {
        return Ok(None);
    };
    let abs = absolute_position(graph, node_id);
    let middle = (
        abs.0 + width_of(&node) / 2.0,
        abs.1 + height_of(&node) / 2.0,
    );
    Ok(match field {
        "paddingTop" => Some((middle.0, abs.1 + f64_field(&node.padding_top) / 2.0)),
        "paddingBottom" => Some((
            middle.0,
            abs.1 + height_of(&node) - f64_field(&node.padding_bottom) / 2.0,
        )),
        "paddingLeft" => Some((abs.0 + f64_field(&node.padding_left) / 2.0, middle.1)),
        "paddingRight" => Some((
            abs.0 + width_of(&node) - f64_field(&node.padding_right) / 2.0,
            middle.1,
        )),
        _ => {
            let children = visible_layout_children(graph, &node);
            if field == "counterAxisSpacing" {
                let layout = measure_auto_layout_handles(graph, node_id).ok().flatten();
                if let Some(handle) = layout.as_ref().and_then(|l| {
                    l.gaps.iter().find(|candidate| {
                        candidate.axis == "counter" && candidate.index as f64 == gap
                    })
                }) {
                    Some((
                        abs.0 + handle.rect.x + handle.rect.width / 2.0,
                        abs.1 + handle.rect.y + handle.rect.height / 2.0,
                    ))
                } else {
                    Some(middle)
                }
            } else {
                let prev = js_at_index(children.len(), gap).and_then(|index| children.get(index));
                let next =
                    js_at_index(children.len(), gap + 1.0).and_then(|index| children.get(index));
                match (prev, next) {
                    (Some(prev), Some(next)) => {
                        if layout_mode(&node) == "HORIZONTAL" {
                            let y = abs.1
                                + (f64_field(&node.padding_top) + height_of(&node)
                                    - f64_field(&node.padding_bottom))
                                    / 2.0;
                            Some((abs.0 + (x_of(prev) + width_of(prev) + x_of(next)) / 2.0, y))
                        } else {
                            let x = abs.0
                                + (f64_field(&node.padding_left) + width_of(&node)
                                    - f64_field(&node.padding_right))
                                    / 2.0;
                            Some((x, abs.1 + (y_of(prev) + height_of(prev) + y_of(next)) / 2.0))
                        }
                    }
                    _ => Some(middle),
                }
            }
        }
    })
}
