//! Building the layout tree of an auto-layout frame: `layout.ts` (`buildYogaTree` and the child
//! configuration), `layout/flow-edges.ts`, `layout/axis-sizing.ts`, `layout/strokes.ts`,
//! `layout/yoga-helpers.ts` and `layout/grid.ts`, on the Yoga-shaped [`YNode`].

use scene_graph::scene::Graph;
use scene_graph::scene::layout::{enforced_aspect_ratio, layout_sizing_in_parent};
use scene_graph::types::{Field, SceneNode};

use super::derived::{keeps_saved_frame_size, keeps_saved_layout, uses_detached_derived_layout};
use super::yoga::{
    BOTTOM, Dim, LEFT, RIGHT, YAlign, YDisplay, YJustify, YMeasure, YNode, YPlace, YTrack, f,
};
use super::{children_of, e, flag, kind, mode, num, opt};
use crate::R;

pub(super) const MAX_LAYOUT_DEPTH: usize = 128;

fn depth_error() -> String {
    format!(
        "RangeError: Layers nest more than {MAX_LAYOUT_DEPTH} auto-layout frames deep, which the layout engine cannot lay out."
    )
}

/// `resolveNodeLayoutDirection(node, inherited)` (text/direction.ts:30): true for RTL.
pub(super) fn resolve_direction(node: &SceneNode, inherited_rtl: bool) -> bool {
    match e(&node.layout_direction, |d| d.as_str()) {
        "" | "AUTO" => inherited_rtl,
        other => other == "RTL",
    }
}

fn align_self_of(node: &SceneNode) -> &'static str {
    e(&node.layout_align_self, |a| a.as_str())
}

fn counter_align(node: &SceneNode) -> &'static str {
    e(&node.counter_axis_align, |a| a.as_str())
}

fn primary_sizing(node: &SceneNode) -> &'static str {
    e(&node.primary_axis_sizing, |a| a.as_str())
}

fn counter_sizing(node: &SceneNode) -> &'static str {
    e(&node.counter_axis_sizing, |a| a.as_str())
}

fn positioning(node: &SceneNode) -> &'static str {
    e(&node.layout_positioning, |a| a.as_str())
}

fn absolute(node: &SceneNode) -> bool {
    positioning(node) == "ABSOLUTE"
}

fn visible(node: &SceneNode) -> bool {
    flag(&node.visible)
}

fn grow(node: &SceneNode) -> f64 {
    num(&node.layout_grow)
}

fn width(node: &SceneNode) -> f64 {
    num(&node.width)
}

fn height(node: &SceneNode) -> f64 {
    num(&node.height)
}

fn axis_size(node: &SceneNode, axis: Axis) -> f64 {
    match axis {
        Axis::Width => width(node),
        Axis::Height => height(node),
    }
}

/// A screen axis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Axis {
    Width,
    Height,
}

/// `child.derivedLayout?.[axis]`.
pub(super) fn derived(node: &SceneNode, key: &str) -> Option<f64> {
    use scene_graph::types::{SceneNodeDerivedLayoutEntry as E, Slot};
    let layout = node.derived_layout.value()?.as_ref()?;
    layout.0.iter().find_map(|entry| match (entry, key) {
        (E::X(Slot::Value(v)), "x")
        | (E::Y(Slot::Value(v)), "y")
        | (E::Width(Slot::Value(v)), "width")
        | (E::Height(Slot::Value(v)), "height") => Some(*v),
        _ => None,
    })
}

pub(super) fn axis_key(axis: Axis) -> &'static str {
    match axis {
        Axis::Width => "width",
        Axis::Height => "height",
    }
}

// --- yoga-helpers.ts ----------------------------------------------------------------------

/// `configureAbsoluteChild(yogaChild, child)`.
fn configure_absolute_child(y: &mut YNode, child: &SceneNode) {
    y.absolute = true;
    y.left = Some(f(num(&child.x)));
    y.top = Some(f(num(&child.y)));
    y.width = Dim::Points(f(width(child)));
    y.height = Dim::Points(f(height(child)));
}

fn configure_non_text_leaf(y: &mut YNode, child: &SceneNode, is_row: bool, stretch_cross: bool) {
    let w = Dim::Points(f(width(child)));
    let h = Dim::Points(f(height(child)));
    if grow(child) > 0.0 {
        y.grow = f(grow(child));
        if !stretch_cross {
            if is_row {
                y.height = h;
            } else {
                y.width = w;
            }
        }
    } else if is_row {
        y.width = w;
        if !stretch_cross {
            y.height = h;
        }
    } else {
        y.height = h;
        if !stretch_cross {
            y.width = w;
        }
    }
}

/// `applyLockedAspectRatio(yogaNode, node, parent)`.
fn apply_locked_aspect_ratio(y: &mut YNode, node: &SceneNode, parent: &SceneNode) {
    let Some(ratio) = enforced_aspect_ratio(node) else {
        return;
    };
    let w = layout_sizing_in_parent(Some(parent), node, "HORIZONTAL");
    let h = layout_sizing_in_parent(Some(parent), node, "VERTICAL");
    let primary_is_width = mode(parent) != "VERTICAL";
    let (primary, cross) = if primary_is_width { (w, h) } else { (h, w) };
    let drives_width = if primary == "FILL" {
        primary_is_width
    } else if cross == "FILL" {
        !primary_is_width
    } else {
        return;
    };
    if (if drives_width { h } else { w }) == "HUG" {
        return;
    }
    y.aspect_ratio = Some(f(ratio));
    if drives_width {
        y.height = Dim::Auto;
    } else {
        y.width = Dim::Auto;
    }
}

/// `applyMinMaxConstraints(yogaNode, node)`.
fn apply_min_max(y: &mut YNode, node: &SceneNode) {
    if let Some(v) = opt(&node.min_width) {
        y.min_width = Some(f(v));
    }
    if let Some(v) = opt(&node.max_width) {
        y.max_width = Some(f(v));
    }
    if let Some(v) = opt(&node.min_height) {
        y.min_height = Some(f(v));
    }
    if let Some(v) = opt(&node.max_height) {
        y.max_height = Some(f(v));
    }
}

fn map_grid_track(track: &scene_graph::types::GridTrack) -> YTrack {
    match track.sizing.as_str() {
        "FR" => YTrack::Fr(f(track.value)),
        "FIXED" => YTrack::Points(f(track.value)),
        _ => YTrack::Auto,
    }
}

fn map_justify(align: &str) -> YJustify {
    match align {
        "CENTER" => YJustify::Center,
        "MAX" => YJustify::FlexEnd,
        "SPACE_BETWEEN" => YJustify::SpaceBetween,
        "SPACE_AROUND" => YJustify::SpaceAround,
        _ => YJustify::FlexStart,
    }
}

fn map_align(align: &str) -> YAlign {
    match align {
        "CENTER" => YAlign::Center,
        "MAX" => YAlign::FlexEnd,
        "STRETCH" => YAlign::Stretch,
        "BASELINE" => YAlign::Baseline,
        _ => YAlign::FlexStart,
    }
}

fn map_align_self(align: &str) -> Option<YAlign> {
    match align {
        "MIN" => Some(YAlign::FlexStart),
        "CENTER" => Some(YAlign::Center),
        "MAX" => Some(YAlign::FlexEnd),
        "STRETCH" => Some(YAlign::Stretch),
        "BASELINE" => Some(YAlign::Baseline),
        _ => None,
    }
}

/// `parentStretchedAxis(graph, frame)`.
fn parent_stretched_axis(g: &Graph, frame: &SceneNode) -> Option<Axis> {
    let parent = parent_of(g, frame)?;
    if absolute(frame) {
        return None;
    }
    let pm = mode(parent);
    if pm != "HORIZONTAL" && pm != "VERTICAL" {
        return None;
    }
    let stretched = align_self_of(frame) == "STRETCH"
        || (align_self_of(frame) == "AUTO" && counter_align(parent) == "STRETCH");
    if !stretched {
        return None;
    }
    Some(if pm == "VERTICAL" {
        Axis::Width
    } else {
        Axis::Height
    })
}

pub(super) fn parent_of<'g>(g: &'g Graph, node: &SceneNode) -> Option<&'g SceneNode> {
    let parent = node.parent_id.value()?.as_ref()?;
    if parent.0.is_empty() {
        return None;
    }
    g.node(parent)
}

// --- axis-sizing.ts -----------------------------------------------------------------------

/// `asLaidOutIn(graph, child, parent)`.
fn as_laid_out_in(g: &Graph, child: &SceneNode, parent: &SceneNode) -> SceneNode {
    let mut out = child.clone();
    if grow(child) <= 0.0 {
        return out;
    }
    let pm = mode(parent);
    if pm != "HORIZONTAL" && pm != "VERTICAL" {
        return out;
    }
    if g.layout_sizing(parent, pm) == "HUG" {
        out.layout_grow = Field::Value(0.0);
    }
    out
}

/// `asFlatLeaf(child, parent)`.
fn as_flat_leaf(child: &SceneNode, parent: &SceneNode) -> SceneNode {
    let mut out = child.clone();
    if kind(child) != "LINE" && kind(child) != "VECTOR" {
        return out;
    }
    if num(&child.rotation) != 0.0 {
        return out;
    }
    let is_row = mode(parent) == "HORIZONTAL";
    let (main, cross) = if is_row {
        (width(child), height(child))
    } else {
        (height(child), width(child))
    };
    if main != 0.0 && cross != 0.0 {
        return out;
    }
    let align = if counter_align(parent) == "STRETCH" {
        "MIN"
    } else {
        counter_align(parent)
    };
    if main == 0.0 {
        out.layout_grow = Field::Value(0.0);
    }
    if cross == 0.0 {
        out.layout_align_self = match align {
            "MIN" => Field::Value(scene_graph::types::LayoutAlignSelf::Min),
            "CENTER" => Field::Value(scene_graph::types::LayoutAlignSelf::Center),
            "MAX" => Field::Value(scene_graph::types::LayoutAlignSelf::Max),
            "BASELINE" => Field::Value(scene_graph::types::LayoutAlignSelf::Baseline),
            "STRETCH" => Field::Value(scene_graph::types::LayoutAlignSelf::Stretch),
            _ => Field::Undefined,
        };
    }
    out
}

fn flow_children(g: &Graph, frame: &SceneNode) -> Vec<SceneNode> {
    children_of(g, frame)
        .into_iter()
        .filter(|c| visible(c) && kind(c) != "SLICE" && !absolute(c))
        .collect()
}

/// `heldHugAxis(graph, frame)`.
fn held_hug_axis(g: &Graph, frame: &SceneNode) -> Option<Axis> {
    if counter_sizing(frame) != "HUG" {
        return None;
    }
    let fm = mode(frame);
    if fm != "HORIZONTAL" && fm != "VERTICAL" {
        return None;
    }
    let flow = flow_children(g, frame);
    let holds = !flow.is_empty()
        && flow.iter().all(|child| {
            mode(child) == "NONE"
                && kind(child) != "TEXT"
                && (align_self_of(child) == "STRETCH"
                    || (align_self_of(child) == "AUTO" && counter_align(frame) == "STRETCH"))
        });
    if !holds {
        return None;
    }
    Some(if fm == "HORIZONTAL" {
        Axis::Height
    } else {
        Axis::Width
    })
}

const SIZING_FIELDS: [&str; 4] = [
    "layoutGrow",
    "layoutAlignSelf",
    "primaryAxisSizing",
    "counterAxisSizing",
];

/// `fillKeepsSizeInHuggingParent(child, parent, axis)`.
fn fill_keeps_size(child: &SceneNode, parent: &SceneNode, axis: Axis) -> bool {
    counter_sizing(parent) == "HUG"
        && own_axis_sizing(child, axis) == "FIXED"
        && !child.source.value().is_some_and(|s| {
            s.edited_fields
                .iter()
                .any(|field| SIZING_FIELDS.iter().any(|k| field == *k))
        })
}

/// `ownAxisSizing(child, axis)`.
pub(super) fn own_axis_sizing(child: &SceneNode, axis: Axis) -> &'static str {
    let primary = if mode(child) == "VERTICAL" {
        Axis::Height
    } else {
        Axis::Width
    };
    if axis == primary {
        primary_sizing(child)
    } else {
        counter_sizing(child)
    }
}

fn set_axis(y: &mut YNode, axis: Axis, value: f64) {
    match axis {
        Axis::Width => y.width = Dim::Points(f(value)),
        Axis::Height => y.height = Dim::Points(f(value)),
    }
}

fn set_min(y: &mut YNode, axis: Axis, value: f64) {
    match axis {
        Axis::Width => y.min_width = Some(f(value)),
        Axis::Height => y.min_height = Some(f(value)),
    }
}

fn fill_main(y: &mut YNode, grow: f64) {
    y.grow = f(grow);
    y.shrink = 1.0;
    y.basis = Some(0.0);
}

fn set_main_axis_sizing(y: &mut YNode, axis: Axis, sizing: &str, fixed: f64, grow: f64) {
    if grow > 0.0 {
        fill_main(y, grow);
        return;
    }
    match sizing {
        "FIXED" => set_axis(y, axis, fixed),
        "FILL" => fill_main(y, 1.0),
        _ => {}
    }
}

fn set_cross_axis_sizing(y: &mut YNode, axis: Axis, sizing: &str, fixed: f64, keeps: bool) {
    match sizing {
        "FIXED" => set_axis(y, axis, fixed),
        "FILL" => {
            y.align_self = Some(YAlign::Stretch);
            if keeps {
                set_min(y, axis, fixed);
            }
        }
        _ => {}
    }
}

// --- strokes.ts ---------------------------------------------------------------------------

/// `strokeExtent(node, part)`: top, right, bottom, left.
fn stroke_extent(node: &SceneNode, outside_part: bool) -> Option<[f64; 4]> {
    let strokes: Vec<_> = node
        .strokes
        .value()
        .map(|list| list.iter().filter(|s| s.visible).collect())
        .unwrap_or_default();
    if strokes.is_empty() {
        return None;
    }
    let mut extent = [0.0_f64; 4];
    for stroke in strokes {
        let outside = match stroke.align.as_str() {
            "OUTSIDE" => 1.0,
            "CENTER" => 0.5,
            _ => 0.0,
        };
        let share = if outside_part { outside } else { 1.0 - outside };
        let weights = if flag(&node.independent_stroke_weights) {
            [
                num(&node.border_top_weight),
                num(&node.border_right_weight),
                num(&node.border_bottom_weight),
                num(&node.border_left_weight),
            ]
        } else {
            [stroke.weight; 4]
        };
        for (side, weight) in weights.into_iter().enumerate() {
            extent[side] = js_max(extent[side], js_max(0.0, weight) * share);
        }
    }
    extent.iter().any(|w| *w > 0.0).then_some(extent)
}

/// `Math.max(a, b)` for two numbers.
pub(super) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b && a == 0.0 {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b && a == 0.0 {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

fn stroke_takes_room(child: &SceneNode, parent: &SceneNode) -> bool {
    flag(&parent.strokes_included_in_layout)
        && kind(child) != "TEXT"
        && visible(child)
        && !absolute(child)
}

fn apply_stroke_borders(y: &mut YNode, node: &SceneNode) {
    if !flag(&node.strokes_included_in_layout) {
        return;
    }
    if let Some(inside) = stroke_extent(node, false) {
        for (side, v) in inside.into_iter().enumerate() {
            y.border[side] = f(v);
        }
    }
}

fn padding(node: &SceneNode) -> [f64; 4] {
    [
        num(&node.padding_top),
        num(&node.padding_right),
        num(&node.padding_bottom),
        num(&node.padding_left),
    ]
}

/// `applyContentInsets(yogaNode, node)`.
fn apply_content_insets(y: &mut YNode, node: &SceneNode) {
    for (side, v) in padding(node).into_iter().enumerate() {
        y.padding[side] = yoga_padding(v);
    }
    apply_stroke_borders(y, node);
}

/// Yoga keeps a negative padding as given but lays it out as zero.
fn yoga_padding(value: f64) -> f32 {
    let v = f(value);
    if v < 0.0 { 0.0 } else { v }
}

/// `contentInsetsSize(node)`.
pub(super) fn content_insets_size(node: &SceneNode) -> (f64, f64) {
    let inside = if flag(&node.strokes_included_in_layout) {
        stroke_extent(node, false)
    } else {
        None
    };
    let [t, r, b, l] = padding(node);
    let (iw, ih) = inside.map_or((0.0, 0.0), |s| (s[1] + s[3], s[0] + s[2]));
    (l + r + iw, t + b + ih)
}

/// `applyStrokeMargins(yogaChild, child, parent)`.
fn apply_stroke_margins(y: &mut YNode, child: &SceneNode, parent: &SceneNode) {
    if !stroke_takes_room(child, parent) {
        return;
    }
    if let Some(outside) = stroke_extent(child, true) {
        for (side, v) in outside.into_iter().enumerate() {
            y.margin[side] = f(v);
        }
    }
}

/// `strokeRoom(parent, children, axis)`.
fn stroke_room(parent: &SceneNode, children: &[SceneNode], axis: Axis) -> f64 {
    if !flag(&parent.strokes_included_in_layout) {
        return 0.0;
    }
    let (start, end) = match axis {
        Axis::Width => (3, 1),
        Axis::Height => (0, 2),
    };
    let across = |sides: Option<[f64; 4]>| sides.map_or(0.0, |s| s[start] + s[end]);
    let mut room = across(stroke_extent(parent, false));
    for child in children {
        if stroke_takes_room(child, parent) {
            room += across(stroke_extent(child, true));
        }
    }
    room
}

// --- flow-edges.ts ------------------------------------------------------------------------

fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(kind(node), "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR")
}

fn primary_axis_spacing(frame: &SceneNode) -> f64 {
    if e(&frame.primary_axis_align, |a| a.as_str()) == "SPACE_BETWEEN" && !is_generated_frame(frame)
    {
        0.0
    } else {
        num(&frame.item_spacing)
    }
}

fn sibling_overlap(frame: &SceneNode) -> f64 {
    js_max(0.0, -primary_axis_spacing(frame))
}

fn trailing_side(frame: &SceneNode, rtl: bool) -> usize {
    if mode(frame) != "HORIZONTAL" {
        BOTTOM
    } else if rtl {
        LEFT
    } else {
        RIGHT
    }
}

/// `setFlexFlow(yogaNode, frame)`.
fn set_flex_flow(y: &mut YNode, frame: &SceneNode) {
    let horizontal = mode(frame) == "HORIZONTAL";
    let wrap = e(&frame.layout_wrap, |w| w.as_str()) == "WRAP";
    let space_between_lines =
        wrap && e(&frame.counter_axis_align_content, |a| a.as_str()) == "SPACE_BETWEEN";
    y.row = horizontal;
    y.wrap = wrap;
    y.justify = map_justify(e(&frame.primary_axis_align, |a| a.as_str()));
    y.align_items = map_align(counter_align(frame));
    if wrap {
        let align = map_align(counter_align(frame));
        let fallback = if align == YAlign::Baseline {
            YAlign::FlexStart
        } else {
            align
        };
        y.align_content = if space_between_lines {
            YAlign::SpaceBetween
        } else {
            fallback
        };
    }
    let primary_gap = f(js_max(0.0, primary_axis_spacing(frame)));
    let counter_gap = if space_between_lines {
        0.0
    } else {
        yoga_gap(num(&frame.counter_axis_spacing))
    };
    y.gap_column = if horizontal { primary_gap } else { counter_gap };
    y.gap_row = if horizontal { counter_gap } else { primary_gap };
}

/// Yoga lays a negative gap out as none.
fn yoga_gap(value: f64) -> f32 {
    let v = f(value);
    if v < 0.0 { 0.0 } else { v }
}

fn lays_out_in_flow_box(frame: &SceneNode) -> bool {
    mode(frame) != "GRID" && padding(frame).iter().any(|v| *v < 0.0)
}

/// `setFlowEdges(yogaFrame, box, frame, flow, direction)`, with the box as `y.children[0]` when
/// there is one and `flow` as the indexes of the in-flow children in the box.
fn set_flow_edges(y: &mut YNode, has_box: bool, frame: &SceneNode, flow: &[usize], rtl: bool) {
    let overlap = if flow.len() > 1 {
        sibling_overlap(frame)
    } else {
        0.0
    };
    let mut pad = padding(frame);
    if overlap == 0.0 && !has_box {
        return;
    }
    let trailing = trailing_side(frame, rtl);
    pad[trailing] += overlap;
    for (side, value) in pad.into_iter().enumerate() {
        y.padding[side] = f(js_max(0.0, value));
        if has_box {
            y.children[0].margin[side] = f(js_min(0.0, value));
        }
    }
    if overlap == 0.0 {
        return;
    }
    let target = if has_box { &mut y.children[0] } else { y };
    for &i in flow {
        target.children[i].margin[trailing] = f(-overlap);
    }
}

// --- layout.ts ----------------------------------------------------------------------------

/// `buildYogaTree(graph, frame, inheritedDirection)`.
pub(super) fn build_yoga_tree(
    g: &Graph,
    frame: &SceneNode,
    inherited_rtl: bool,
    fonts: Option<&crate::e10::Fonts>,
) -> R<YNode> {
    let mut root = YNode::default();
    let rtl = resolve_direction(frame, inherited_rtl);
    let insets = if keeps_saved_frame_size(g, frame)? {
        None
    } else {
        Some(content_insets_size(frame))
    };
    let w = insets.map_or(width(frame), |i| js_max(width(frame), i.0));
    let h = insets.map_or(height(frame), |i| js_max(height(frame), i.1));
    let horizontal = mode(frame) == "HORIZONTAL";
    if primary_sizing(frame) == "FIXED" {
        if horizontal {
            root.width = Dim::Points(f(w));
        } else {
            root.height = Dim::Points(f(h));
        }
    }
    if counter_sizing(frame) == "FIXED" {
        if horizontal {
            root.height = Dim::Points(f(h));
        } else {
            root.width = Dim::Points(f(w));
        }
    }
    match parent_stretched_axis(g, frame) {
        Some(Axis::Width) => root.width = Dim::Points(f(w)),
        Some(Axis::Height) => root.height = Dim::Points(f(h)),
        None => {}
    }
    match held_hug_axis(g, frame) {
        Some(Axis::Width) => root.width = Dim::Points(f(w)),
        Some(Axis::Height) => root.height = Dim::Points(f(h)),
        None => {}
    }
    configure_flex_container(&mut root, frame, rtl);
    insert_flex_children(&mut root, frame, g, rtl, 1, fonts)?;
    Ok(root)
}

fn configure_flex_container(y: &mut YNode, node: &SceneNode, rtl: bool) {
    y.rtl = Some(rtl);
    set_flex_flow(y, node);
    apply_content_insets(y, node);
    apply_min_max(y, node);
}

fn apply_grid_child_box(y: &mut YNode, child: &SceneNode, parent: &SceneNode) {
    let is_parent_row = mode(parent) == "HORIZONTAL";
    let stretch_cross = if align_self_of(child) != "AUTO" {
        align_self_of(child) == "STRETCH"
    } else {
        counter_align(parent) == "STRETCH"
    };
    let hug_w = own_axis_sizing(child, Axis::Width) == "HUG";
    let hug_h = own_axis_sizing(child, Axis::Height) == "HUG";
    if grow(child) > 0.0 {
        fill_main(y, grow(child));
        if stretch_cross {
            return;
        }
        if is_parent_row {
            if !hug_h {
                y.height = Dim::Points(f(height(child)));
            }
        } else if !hug_w {
            y.width = Dim::Points(f(width(child)));
        }
        return;
    }
    if is_parent_row {
        if !hug_w {
            y.width = Dim::Points(f(width(child)));
        }
        if !stretch_cross && !hug_h {
            y.height = Dim::Points(f(height(child)));
        }
        return;
    }
    let rows = child.grid_template_rows.value().map_or(0, Vec::len);
    if rows > 0 && !hug_h {
        y.height = Dim::Points(f(height(child)));
    }
    if !stretch_cross && !hug_w {
        y.width = Dim::Points(f(width(child)));
    }
}

/// `gridTracksForAxis(node, axis)`.
fn grid_tracks(node: &SceneNode, axis: Axis) -> Vec<YTrack> {
    let tracks = match axis {
        Axis::Width => node.grid_template_columns.value(),
        Axis::Height => node.grid_template_rows.value(),
    };
    let hug = own_axis_sizing(node, axis) == "HUG";
    tracks
        .map(|list| {
            list.iter()
                .map(|t| {
                    if hug && t.sizing.as_str() == "FR" {
                        YTrack::Auto
                    } else {
                        map_grid_track(t)
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn has_tracks(node: &SceneNode, axis: Axis) -> bool {
    let tracks = match axis {
        Axis::Width => node.grid_template_columns.value(),
        Axis::Height => node.grid_template_rows.value(),
    };
    tracks.is_some_and(|t| !t.is_empty())
}

fn configure_child_as_grid(
    g: &Graph,
    y: &mut YNode,
    child: &SceneNode,
    parent: &SceneNode,
    inherited_rtl: bool,
) {
    let rtl = resolve_direction(child, inherited_rtl);
    y.display = YDisplay::Grid;
    y.rtl = Some(rtl);
    if has_tracks(child, Axis::Width) {
        y.columns = Some(grid_tracks(child, Axis::Width));
    }
    if has_tracks(child, Axis::Height) {
        y.rows = Some(grid_tracks(child, Axis::Height));
    }
    y.gap_column = yoga_gap(num(&child.grid_column_gap));
    y.gap_row = yoga_gap(num(&child.grid_row_gap));
    apply_content_insets(y, child);
    apply_grid_child_box(y, child, parent);
    if let Some(a) = map_align_self(align_self_of(child)) {
        y.align_self = Some(a);
    }
    apply_locked_aspect_ratio(y, child, parent);
    apply_min_max(y, child);
    for gc in children_of(g, child) {
        if kind(&gc) == "SLICE" {
            continue;
        }
        if absolute(&gc) {
            let mut ygc = YNode::default();
            configure_absolute_child(&mut ygc, &gc);
            y.children.push(ygc);
        } else {
            let mut ygc = create_grid_child_node(g, &gc);
            apply_stroke_margins(&mut ygc, &gc, child);
            y.children.push(ygc);
        }
    }
}

fn sizes_fit_parent(
    parent: &SceneNode,
    children: &[SceneNode],
    sizes: &[Option<f64>],
    axis: Axis,
) -> bool {
    if sizes.iter().any(Option::is_none) {
        return false;
    }
    let pad = match axis {
        Axis::Width => num(&parent.padding_left) + num(&parent.padding_right),
        Axis::Height => num(&parent.padding_top) + num(&parent.padding_bottom),
    } + stroke_room(parent, children, axis);
    let gap = if e(&parent.primary_axis_align, |a| a.as_str()) == "SPACE_BETWEEN" {
        0.0
    } else {
        num(&parent.item_spacing) * js_max(0.0, children.len() as f64 - 1.0)
    };
    let available = axis_size(parent, axis);
    let total = sizes
        .iter()
        .fold(pad + gap, |sum, s| sum + s.unwrap_or(0.0));
    (total - available).abs() < 0.001
}

fn derived_main_axis_fits_parent(
    g: &Graph,
    parent: &SceneNode,
    child: &SceneNode,
    axis: Axis,
) -> R<bool> {
    if !keeps_saved_layout(g, parent)? {
        return Ok(false);
    }
    let children = flow_children(g, parent);
    if children.is_empty() {
        return Ok(false);
    }
    let key = axis_key(axis);
    let sizes: Vec<_> = children.iter().map(|c| derived(c, key)).collect();
    Ok(sizes_fit_parent(parent, &children, &sizes, axis) && derived(child, key).is_some())
}

fn configure_auto_layout_child_sizing(
    g: &Graph,
    y: &mut YNode,
    child: &SceneNode,
    parent: &SceneNode,
    w_sizing: &str,
    h_sizing: &str,
) -> R<()> {
    let is_row = mode(parent) == "HORIZONTAL";
    let main = if is_row { Axis::Width } else { Axis::Height };
    let fixed_derived = derived_main_axis_fits_parent(g, parent, child, main)?;
    if is_row {
        if fixed_derived {
            y.width = Dim::Points(f(derived(child, "width").unwrap_or(width(child))));
        } else {
            set_main_axis_sizing(y, Axis::Width, w_sizing, width(child), grow(child));
        }
        let keeps = fill_keeps_size(child, parent, Axis::Height);
        set_cross_axis_sizing(y, Axis::Height, h_sizing, height(child), keeps);
        return Ok(());
    }
    let keeps = fill_keeps_size(child, parent, Axis::Width);
    set_cross_axis_sizing(y, Axis::Width, w_sizing, width(child), keeps);
    if fixed_derived {
        y.height = Dim::Points(f(derived(child, "height").unwrap_or(height(child))));
    } else {
        set_main_axis_sizing(y, Axis::Height, h_sizing, height(child), grow(child));
    }
    Ok(())
}

fn places_from_size(child: &SceneNode, parent: &SceneNode, w_sizing: &str, h_sizing: &str) -> bool {
    w_sizing == "FIXED"
        && h_sizing == "FIXED"
        && grow(child) == 0.0
        && counter_align(parent) != "BASELINE"
        && align_self_of(child) != "BASELINE"
        && enforced_aspect_ratio(child).is_none()
        && opt(&child.min_width).is_none()
        && opt(&child.max_width).is_none()
        && opt(&child.min_height).is_none()
        && opt(&child.max_height).is_none()
}

fn assert_layout_depth(g: &Graph, frame: &SceneNode, depth: usize) -> R<()> {
    if depth > MAX_LAYOUT_DEPTH {
        return Err(depth_error());
    }
    for child in children_of(g, frame) {
        if mode(&child) == "NONE" || !visible(&child) || absolute(&child) {
            continue;
        }
        assert_layout_depth(g, &child, depth + 1)?;
    }
    Ok(())
}

fn configure_child_as_auto_layout(
    g: &Graph,
    y: &mut YNode,
    child: &SceneNode,
    parent: &SceneNode,
    inherited_rtl: bool,
    depth: usize,
    fonts: Option<&crate::e10::Fonts>,
) -> R<()> {
    if depth > MAX_LAYOUT_DEPTH {
        return Err(depth_error());
    }
    let rtl = resolve_direction(child, inherited_rtl);
    let w_sizing = g.layout_sizing(child, "HORIZONTAL");
    let h_sizing = g.layout_sizing(child, "VERTICAL");
    configure_auto_layout_child_sizing(g, y, child, parent, w_sizing, h_sizing)?;
    if let Some(a) = map_align_self(align_self_of(child)) {
        y.align_self = Some(a);
    }
    apply_locked_aspect_ratio(y, child, parent);
    if uses_detached_derived_layout(g, child)? {
        if own_axis_sizing(child, Axis::Width) == "HUG" {
            y.width = Dim::Points(f(derived(child, "width").unwrap_or(width(child))));
        }
        if own_axis_sizing(child, Axis::Height) == "HUG" {
            y.height = Dim::Points(f(derived(child, "height").unwrap_or(height(child))));
        }
        apply_min_max(y, child);
        return Ok(());
    }
    if places_from_size(child, parent, w_sizing, h_sizing) {
        return assert_layout_depth(g, child, depth + 1);
    }
    configure_flex_container(y, child, rtl);
    match held_hug_axis(g, child) {
        Some(Axis::Width) if w_sizing == "HUG" => y.width = Dim::Points(f(width(child))),
        Some(Axis::Height) if h_sizing == "HUG" => y.height = Dim::Points(f(height(child))),
        _ => {}
    }
    insert_flex_children(y, child, g, rtl, depth + 1, fonts)
}

/// `insertFlexChildren(yogaParent, parent, graph, direction, depth)`.
fn insert_flex_children(
    y: &mut YNode,
    parent: &SceneNode,
    g: &Graph,
    rtl: bool,
    depth: usize,
    fonts: Option<&crate::e10::Fonts>,
) -> R<()> {
    let has_box = lays_out_in_flow_box(parent);
    if has_box {
        let mut flow_box = YNode::default();
        set_flex_flow(&mut flow_box, parent);
        flow_box.grow = 1.0;
        flow_box.shrink = 1.0;
        y.wrap = false;
        y.justify = YJustify::FlexStart;
        y.align_items = YAlign::Stretch;
        y.align_content = YAlign::FlexStart;
        y.gap_column = 0.0;
        y.gap_row = 0.0;
        y.children.insert(0, flow_box);
    }
    let mut flow = Vec::new();
    for raw in children_of(g, parent) {
        let child = as_laid_out_in(g, &raw, parent);
        if kind(&child) == "SLICE" {
            continue;
        }
        let mut yc = YNode::default();
        if absolute(&child) {
            configure_absolute_child(&mut yc, &child);
        } else if !visible(&child) {
            yc.display = YDisplay::None;
        } else {
            match mode(&child) {
                "GRID" => configure_child_as_grid(g, &mut yc, &child, parent, rtl),
                "NONE" => configure_child_as_leaf(g, &mut yc, &child, parent, fonts)?,
                _ => configure_child_as_auto_layout(g, &mut yc, &child, parent, rtl, depth, fonts)?,
            }
            let target = if has_box { &y.children[0] } else { &*y };
            flow.push(target.children.len());
        }
        apply_stroke_margins(&mut yc, &child, parent);
        if has_box {
            y.children[0].children.push(yc);
        } else {
            y.children.push(yc);
        }
    }
    set_flow_edges(y, has_box, parent, &flow, rtl);
    Ok(())
}

fn derived_growing_leaf_fits_parent(
    g: &Graph,
    parent: &SceneNode,
    child: &SceneNode,
    axis: Axis,
) -> bool {
    let key = axis_key(axis);
    if kind(child) != "TEXT" || grow(child) <= 0.0 || derived(child, key).is_none() {
        return false;
    }
    let children = flow_children(g, parent);
    let sizes: Vec<_> = children
        .iter()
        .map(|c| {
            if grow(c) > 0.0 {
                derived(c, key)
            } else {
                Some(axis_size(c, axis))
            }
        })
        .collect();
    sizes_fit_parent(parent, &children, &sizes, axis)
}

fn configure_growing_text(
    y: &mut YNode,
    child: &SceneNode,
    parent: &SceneNode,
    fixed: bool,
) -> bool {
    if grow(child) <= 0.0 || fixed {
        return false;
    }
    fill_main(y, grow(child));
    mode(parent) == "HORIZONTAL"
}

/// Whether layout measures a text to size it (`growsText`, `layout.ts:704`): only the two
/// growing modes need it.
fn grows_text(node: &SceneNode) -> bool {
    matches!(
        e(&node.text_auto_resize, |t| t.as_str()),
        "WIDTH_AND_HEIGHT" | "HEIGHT"
    )
}

/// `configureTextLeaf` (`layout.ts:708`) with a text measurer installed: the measure callback
/// sizes the text, and a fill-width text lets Yoga stretch or grow it.
fn configure_text_leaf(
    y: &mut YNode,
    child: &SceneNode,
    parent: &SceneNode,
    fixed: bool,
    fonts: Option<&crate::e10::Fonts>,
) {
    let auto_resize = e(&child.text_auto_resize, |t| t.as_str());
    let is_row = mode(parent) == "HORIZONTAL";
    let grows_width = configure_growing_text(y, child, parent, fixed);
    let stretches_cross = align_self_of(child) == "STRETCH"
        || (align_self_of(child) == "AUTO" && counter_align(parent) == "STRETCH");
    // Layout sets the width of text that grows along a row or stretches across a column.
    let fills_width = (!is_row && stretches_cross) || grows_width;
    if auto_resize == "WIDTH_AND_HEIGHT" {
        // An imported text keeps the size the import gave it.
        if let (Some(_), Some(_)) = (derived(child, "width"), derived(child, "height")) {
            y.width = Dim::Points(f(width(child)));
            y.height = Dim::Points(f(height(child)));
            return;
        }
        // Auto-width text keeps each line whole; only a width that layout or a max width sets
        // wraps it.
        let wraps = fills_width || child.max_width.value().is_some_and(|value| value.is_some());
        y.measure = Some(YMeasure::AutoWidth {
            node: child.clone(),
            wraps,
            fonts: fonts.cloned(),
        });
    } else if auto_resize == "HEIGHT" {
        let fixed_width = if fixed {
            derived(child, "width").unwrap_or_else(|| width(child))
        } else {
            width(child)
        };
        // Let Yoga stretch or grow fill-width text instead of fixing its stored width.
        if grow(child) <= 0.0 && !fills_width {
            y.width = Dim::Points(f(fixed_width));
        }
        y.measure = Some(YMeasure::Height {
            node: child.clone(),
            fixed_width,
            fills_width,
            fonts: fonts.cloned(),
        });
    }
}

fn configure_text_leaf_without_measurer(
    y: &mut YNode,
    child: &SceneNode,
    parent: &SceneNode,
    fixed: bool,
    fonts: Option<&crate::e10::Fonts>,
) {
    let (w, h) = (width(child), height(child));
    let has_stored = w > 0.0 && h > 0.0 && !(w == 100.0 && h == 100.0);
    let resize = e(&child.text_auto_resize, |t| t.as_str());
    if resize == "WIDTH_AND_HEIGHT" {
        let (ew, eh) = if has_stored {
            (w, h)
        } else {
            crate::e6::text_size_with(child, None, fonts)
        };
        y.width = Dim::Points(f(ew));
        y.height = Dim::Points(f(eh));
        return;
    }
    if resize != "HEIGHT" {
        if w > 0.0 && h > 0.0 {
            y.width = Dim::Points(f(w));
            y.height = Dim::Points(f(h));
        }
        return;
    }
    let grows_width = configure_growing_text(y, child, parent, fixed);
    let is_row = mode(parent) == "HORIZONTAL";
    let measurement_width = if fixed {
        derived(child, "width").unwrap_or(w)
    } else {
        w
    };
    let stretches = align_self_of(child) == "STRETCH"
        || (align_self_of(child) == "AUTO" && counter_align(parent) == "STRETCH");
    if !(!is_row && stretches) && !fixed && !grows_width {
        y.width = Dim::Points(f(w));
    }
    if has_stored {
        y.height = Dim::Points(f(h));
    } else {
        y.height = Dim::Points(f(crate::e6::text_size_with(
            child,
            Some(measurement_width),
            fonts,
        )
        .1));
    }
}

fn configure_child_as_leaf(
    g: &Graph,
    y: &mut YNode,
    node: &SceneNode,
    parent: &SceneNode,
    fonts: Option<&crate::e10::Fonts>,
) -> R<()> {
    let child = as_flat_leaf(node, parent);
    let is_row = mode(parent) == "HORIZONTAL";
    let stretch_cross = if align_self_of(&child) != "AUTO" {
        align_self_of(&child) == "STRETCH"
    } else {
        counter_align(parent) == "STRETCH"
    };
    let is_text = kind(&child) == "TEXT";
    let main = if is_row { Axis::Width } else { Axis::Height };
    let fixed = derived_growing_leaf_fits_parent(g, parent, &child, main);
    if fixed {
        let key = axis_key(main);
        set_axis(
            y,
            main,
            derived(&child, key).unwrap_or(axis_size(&child, main)),
        );
    }
    let text_measurer = core_text::measure::current().is_some();
    // A truncating or fixed text keeps its box, so Yoga measures only text that grows.
    if is_text && text_measurer && grows_text(&child) {
        configure_text_leaf(y, &child, parent, fixed, fonts);
    } else if is_text && !text_measurer && e(&child.text_auto_resize, |t| t.as_str()) != "NONE" {
        // No text measurer is installed: growing text is sized from its stored box or the
        // estimate, as a headless TS editor sizes it.
        configure_text_leaf_without_measurer(y, &child, parent, fixed, fonts);
    } else {
        configure_non_text_leaf(y, &child, is_row, stretch_cross);
        if is_text && stretch_cross && counter_sizing(parent) == "HUG" {
            if is_row {
                y.min_height = Some(f(height(&child)));
            } else {
                y.min_width = Some(f(width(&child)));
            }
        }
    }
    if let Some(a) = map_align_self(align_self_of(&child)) {
        y.align_self = Some(a);
    }
    apply_locked_aspect_ratio(y, &child, parent);
    apply_min_max(y, &child);
    Ok(())
}

// --- grid.ts ------------------------------------------------------------------------------

fn configure_as_grid(g: &Graph, y: &mut YNode, node: &SceneNode, rtl: bool) -> R<()> {
    y.display = YDisplay::Grid;
    y.rtl = Some(rtl);
    let insets = if keeps_saved_frame_size(g, node)? {
        None
    } else {
        Some(content_insets_size(node))
    };
    if own_axis_sizing(node, Axis::Width) != "HUG" {
        y.width = Dim::Points(f(insets.map_or(width(node), |i| js_max(width(node), i.0))));
    }
    if own_axis_sizing(node, Axis::Height) != "HUG"
        && (has_tracks(node, Axis::Height) || height(node) > 0.0)
    {
        y.height = Dim::Points(f(insets.map_or(height(node), |i| js_max(height(node), i.1))));
    }
    if has_tracks(node, Axis::Width) {
        y.columns = Some(grid_tracks(node, Axis::Width));
    }
    if has_tracks(node, Axis::Height) {
        y.rows = Some(grid_tracks(node, Axis::Height));
    }
    y.gap_column = yoga_gap(num(&node.grid_column_gap));
    y.gap_row = yoga_gap(num(&node.grid_row_gap));
    apply_content_insets(y, node);
    apply_min_max(y, node);
    Ok(())
}

fn grid_placement(y: &mut YNode, pos: &scene_graph::types::GridPosition) {
    if pos.column > 0.0 {
        y.column_place = YPlace::StartEndSpan(
            crate::layout::yoga::placement_line(pos.column),
            crate::layout::yoga::placement_line(pos.column_span),
        );
    } else if pos.column_span > 1.0 {
        y.column_place = YPlace::StartSpan(crate::layout::yoga::placement_line(pos.column_span));
    }
    if pos.row > 0.0 {
        y.row_place = YPlace::StartEndSpan(
            crate::layout::yoga::placement_line(pos.row),
            crate::layout::yoga::placement_line(pos.row_span),
        );
    } else if pos.row_span > 1.0 {
        y.row_place = YPlace::StartSpan(crate::layout::yoga::placement_line(pos.row_span));
    }
}

/// `createGridChildNode(graph, child)`.
fn create_grid_child_node(g: &Graph, child: &SceneNode) -> YNode {
    let mut y = YNode::default();
    if !visible(child) {
        y.display = YDisplay::None;
        return y;
    }
    if let Some(Some(pos)) = child.grid_position.value() {
        grid_placement(&mut y, pos);
    }
    y.width = if g.layout_sizing(child, "HORIZONTAL") == "FILL" {
        Dim::Stretch
    } else {
        Dim::Points(f(width(child)))
    };
    y.height = if g.layout_sizing(child, "VERTICAL") == "FILL" {
        Dim::Stretch
    } else {
        Dim::Points(f(height(child)))
    };
    y
}

fn grid_align(node: &SceneNode, horizontal: bool) -> &'static str {
    let field = if horizontal {
        &node.grid_child_horizontal_align
    } else {
        &node.grid_child_vertical_align
    };
    match field.value() {
        Some(a) => a.as_str(),
        None => "AUTO",
    }
}

fn needs_cell_wrapper(child: &SceneNode) -> bool {
    visible(child)
        && !absolute(child)
        && (grid_align(child, true) != "AUTO" || grid_align(child, false) != "AUTO")
}

fn wrap_grid_child(child: &SceneNode, inner: YNode) -> YNode {
    let mut wrapper = YNode {
        display: YDisplay::Flex,
        row: true,
        width: Dim::Stretch,
        height: Dim::Stretch,
        cell_wrapper: true,
        ..YNode::default()
    };
    wrapper.justify = match grid_align(child, true) {
        "CENTER" => YJustify::Center,
        "MAX" => YJustify::FlexEnd,
        _ => YJustify::FlexStart,
    };
    wrapper.align_items = match grid_align(child, false) {
        "CENTER" => YAlign::Center,
        "MAX" => YAlign::FlexEnd,
        _ => YAlign::FlexStart,
    };
    if let Some(Some(pos)) = child.grid_position.value() {
        grid_placement(&mut wrapper, pos);
    }
    wrapper.children.push(inner);
    wrapper
}

/// `buildGridTree(graph, frame, inheritedDirection)`.
pub(super) fn build_grid_tree(g: &Graph, frame: &SceneNode, inherited_rtl: bool) -> R<YNode> {
    let mut root = YNode::default();
    let rtl = resolve_direction(frame, inherited_rtl);
    configure_as_grid(g, &mut root, frame, rtl)?;
    for child in children_of(g, frame) {
        if kind(&child) == "SLICE" {
            continue;
        }
        if absolute(&child) {
            let mut yc = YNode::default();
            configure_absolute_child(&mut yc, &child);
            root.children.push(yc);
            continue;
        }
        let mut yc = create_grid_child_node(g, &child);
        if needs_cell_wrapper(&child) {
            yc = wrap_grid_child(&child, yc);
        }
        apply_stroke_margins(&mut yc, &child, frame);
        if matches!(mode(&child), "GRID" | "HORIZONTAL" | "VERTICAL") {
            yc.rtl = Some(resolve_direction(&child, rtl));
        }
        root.children.push(yc);
    }
    Ok(root)
}

/// `laidOutFlowBox(yogaFrame, frame)`: the node holding the frame's children and its origin.
pub(super) fn laid_out_flow_box<'y>(y: &'y YNode, frame: &SceneNode) -> (&'y YNode, (f64, f64)) {
    if !lays_out_in_flow_box(frame) || y.children.is_empty() {
        return (y, (0.0, 0.0));
    }
    let flow_box = &y.children[0];
    (flow_box, (flow_box.computed_left, flow_box.computed_top))
}
