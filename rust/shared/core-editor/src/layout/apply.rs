//! `layout/apply.ts`: writing a laid-out tree back to the graph, and the constraints layout runs
//! on the children of a frame it resized.

use scene_graph::scene::Graph;
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::layout::enforced_aspect_ratio;
use scene_graph::scene::resize::{layout_constrained_child_rect, shape_geometry_changes};
use scene_graph::types::{AxisSizingMode, Field, JsString, NodeField, NodePatch, SceneNode, Slot};

use super::build::{Axis, axis_key, content_insets_size, derived, js_max, laid_out_flow_box};
use super::derived::{
    from_fig, keeps_saved_frame_size, keeps_saved_layout, uses_detached_derived_layout,
};
use super::yoga::YNode;
use super::{State, children_of, compute_layout, e, flag, kind, mode, num};
use crate::R;

/// `Partial<Pick<SceneNode, 'x' | 'y' | 'width' | 'height'>>`.
#[derive(Clone, Copy, Debug, Default)]
struct Geometry {
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
}

impl Geometry {
    fn is_empty(&self) -> bool {
        self.x.is_none() && self.y.is_none() && self.width.is_none() && self.height.is_none()
    }

    fn set(&mut self, axis: Axis, value: f64) {
        match axis {
            Axis::Width => self.width = Some(value),
            Axis::Height => self.height = Some(value),
        }
    }
}

fn size_of(node: &SceneNode) -> (f64, f64) {
    (num(&node.width), num(&node.height))
}

fn axis_size(node: &SceneNode, axis: Axis) -> f64 {
    match axis {
        Axis::Width => num(&node.width),
        Axis::Height => num(&node.height),
    }
}

fn is_constraint_parent(node: &SceneNode) -> bool {
    matches!(
        kind(node),
        "FRAME" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
    )
}

/// `writeLayoutGeometry(graph, id, geometry, computeLayout, before, constrained)`.
fn write_layout_geometry(
    st: &mut State,
    g: &mut Graph,
    id: &JsString,
    geometry: Geometry,
    before: Option<(f64, f64)>,
    constrained: bool,
) -> R<()> {
    let Some(node) = g.node(id) else {
        return Ok(());
    };
    let from = before.unwrap_or_else(|| size_of(node));
    let mut changes = NodePatch::default();
    type Field = (Option<f64>, f64, fn(f64) -> NodeField);
    let fields: [Field; 4] = [
        (geometry.x, num(&node.x), |v| NodeField::X(Slot::Value(v))),
        (geometry.y, num(&node.y), |v| NodeField::Y(Slot::Value(v))),
        (geometry.width, num(&node.width), |v| {
            NodeField::Width(Slot::Value(v))
        }),
        (geometry.height, num(&node.height), |v| {
            NodeField::Height(Slot::Value(v))
        }),
    ];
    let mut new_size = (None, None);
    for (at, (value, current, make)) in fields.into_iter().enumerate() {
        let Some(value) = value else { continue };
        // A size no arithmetic can use leaves the layer where it was.
        if !value.is_finite() || value == current {
            continue;
        }
        if at == 2 {
            new_size.0 = Some(value);
        }
        if at == 3 {
            new_size.1 = Some(value);
        }
        changes.put(make(value));
    }
    let resized = new_size.0.is_some() || new_size.1.is_some();
    if resized {
        let outlines = shape_geometry_changes(
            node,
            new_size.0.unwrap_or(num(&node.width)),
            new_size.1.unwrap_or(num(&node.height)),
        )?;
        for field in outlines.0 {
            changes.put(field);
        }
    }
    let constraint_parent = is_constraint_parent(node);
    if !changes.0.is_empty() {
        g.update_node(id, changes)?;
    }
    if !constraint_parent {
        return Ok(());
    }
    if g.flags().derived_layout && !constrained {
        return Ok(());
    }
    let Some(now) = g.node(id).cloned() else {
        return Ok(());
    };
    if from.0 != num(&now.width) || from.1 != num(&now.height) {
        constrain_children(st, g, &now, from)?;
        if let Some(placed) = st.hugged.get_mut(id) {
            *placed = size_of(&now);
        }
    }
    Ok(())
}

/// `constrainChildren(graph, frame, before, computeLayout)`.
fn constrain_children(
    st: &mut State,
    g: &mut Graph,
    frame: &SceneNode,
    before: (f64, f64),
) -> R<()> {
    let frame_id = crate::node_id(frame);
    // The children as they were before any of them moved: id, slice, absolutely positioned.
    let children: Vec<(JsString, bool, bool)> = children_of(g, frame)
        .into_iter()
        .map(|child| {
            (
                crate::node_id(child),
                kind(child) == "SLICE",
                e(&child.layout_positioning, |p| p.as_str()) == "ABSOLUTE",
            )
        })
        .collect();
    for (child_id, slice, absolute) in children {
        if slice {
            continue;
        }
        let Some(live_frame) = g.node(&frame_id) else {
            continue;
        };
        if mode(live_frame) != "NONE" && !absolute {
            continue;
        }
        let Some(child) = g.node(&child_id).cloned() else {
            continue;
        };
        let size = size_of(&child);
        let after = size_of(live_frame);
        let (x, y, w, h) = layout_constrained_child_rect(
            (num(&child.x), num(&child.y), size.0, size.1),
            before,
            after,
            child.horizontal_constraint.value().copied(),
            child.vertical_constraint.value().copied(),
            enforced_aspect_ratio(&child),
            Some(&child),
        );
        let geometry = Geometry {
            x: Some(x),
            y: Some(y),
            width: Some(w),
            height: Some(h),
        };
        write_layout_geometry(st, g, &child_id, geometry, None, true)?;
        let Some(now) = g.node(&child_id) else {
            continue;
        };
        let resized = num(&now.width) != size.0 || num(&now.height) != size.1;
        if resized && mode(now) != "NONE" {
            compute_layout(st, g, &child_id)?;
        }
    }
    Ok(())
}

/// `hugStart(frame)`.
fn hug_start(st: &mut State, frame: &SceneNode) -> Option<(f64, f64)> {
    let row = mode(frame) == "HORIZONTAL";
    let primary = e(&frame.primary_axis_sizing, |s| s.as_str());
    let counter = e(&frame.counter_axis_sizing, |s| s.as_str());
    let hugs_width = (if row { primary } else { counter }) == "HUG";
    let hugs_height = (if row { counter } else { primary }) == "HUG";
    let id = crate::node_id(frame);
    if !hugs_width && !hugs_height {
        st.hugged.shift_remove(&id);
        return None;
    }
    let hugged = st.hugged.get(&id).copied();
    Some((
        match hugged {
            Some(h) if hugs_width => h.0,
            _ => num(&frame.width),
        },
        match hugged {
            Some(h) if hugs_height => h.1,
            _ => num(&frame.height),
        },
    ))
}

/// `heldFrameSize(frame, yogaNode, holdsSavedSize)`.
fn held_frame_size(frame: &SceneNode, y: &YNode, holds: bool) -> (f64, f64) {
    let insets = (!holds).then(|| content_insets_size(frame));
    (
        js_max(y.computed_width, insets.map_or(0.0, |i| i.0)),
        js_max(y.computed_height, insets.map_or(0.0, |i| i.1)),
    )
}

fn pick(axis: Axis, pair: (f64, f64)) -> f64 {
    match axis {
        Axis::Width => pair.0,
        Axis::Height => pair.1,
    }
}

/// `applyGridFrameSize(graph, frame, yogaNode, computeLayout)`.
fn apply_grid_frame_size(st: &mut State, g: &mut Graph, frame: &SceneNode, y: &YNode) -> R<()> {
    let mut updates = Geometry::default();
    let holds = keeps_saved_frame_size(g, frame)?;
    let held = held_frame_size(frame, y, holds);
    let primary = e(&frame.primary_axis_sizing, |s| s.as_str());
    let counter = e(&frame.counter_axis_sizing, |s| s.as_str());
    if primary == "HUG" || (!holds && held.0 > num(&frame.width)) {
        updates.width = Some(held.0);
    }
    let automatic_rows = frame.grid_template_rows.value().is_none_or(Vec::is_empty);
    if automatic_rows || counter == "HUG" || (!holds && held.1 > num(&frame.height)) {
        updates.height = Some(held.1);
    }
    write_layout_geometry(st, g, &crate::node_id(frame), updates, None, false)
}

/// `preservesImportedHugCrossSize(graph, frame, axis)`.
fn preserves_imported_hug_cross_size(g: &Graph, frame: &SceneNode, axis: Axis) -> bool {
    if !from_fig(frame) || e(&frame.counter_axis_sizing, |s| s.as_str()) != "HUG" {
        return false;
    }
    let expected = if axis == Axis::Width {
        "VERTICAL"
    } else {
        "HORIZONTAL"
    };
    if mode(frame) != expected {
        return false;
    }
    children_of(g, frame).iter().any(|child| {
        e(&child.layout_align_self, |a| a.as_str()) == "STRETCH"
            && derived(child, axis_key(axis)).is_some()
    })
}

/// `applyFrameSize(graph, frame, yogaNode, keepsSaved, computeLayout)` with
/// `flexFrameSizeUpdates`.
fn apply_frame_size(
    st: &mut State,
    g: &mut Graph,
    frame: &SceneNode,
    y: &YNode,
    keeps_saved: bool,
) -> R<()> {
    if mode(frame) == "GRID" {
        return apply_grid_frame_size(st, g, frame, y);
    }
    let before = hug_start(st, frame);
    let holds = keeps_saved_frame_size(g, frame)?;
    let held = held_frame_size(frame, y, holds);
    let computed = (y.computed_width, y.computed_height);
    let primary = if mode(frame) == "HORIZONTAL" {
        Axis::Width
    } else {
        Axis::Height
    };
    let counter = if primary == Axis::Width {
        Axis::Height
    } else {
        Axis::Width
    };
    let primary_sizing = e(&frame.primary_axis_sizing, |s| s.as_str());
    let counter_sizing = e(&frame.counter_axis_sizing, |s| s.as_str());
    let derived_of = |axis: Axis| {
        if keeps_saved {
            derived(frame, axis_key(axis))
        } else {
            None
        }
    };
    let mut updates = Geometry::default();
    if primary_sizing == "FIXED" && !holds && pick(primary, held) > axis_size(frame, primary) {
        updates.set(primary, pick(primary, held));
    }
    if counter_sizing == "FIXED" && !holds && pick(counter, held) > axis_size(frame, counter) {
        updates.set(counter, pick(counter, held));
    }
    if primary_sizing == "HUG" {
        let floor = if holds { 0.0 } else { pick(primary, held) };
        let value = derived_of(primary).unwrap_or(pick(primary, computed));
        updates.set(primary, js_max(value, floor));
    }
    if counter_sizing == "HUG" {
        let floor = if holds { 0.0 } else { pick(counter, held) };
        let value = if keeps_saved && preserves_imported_hug_cross_size(g, frame, counter) {
            axis_size(frame, counter)
        } else {
            derived_of(counter).unwrap_or(pick(counter, computed))
        };
        updates.set(counter, js_max(value, floor));
    }
    if updates.is_empty() {
        return Ok(());
    }
    let id = crate::node_id(frame);
    write_layout_geometry(st, g, &id, updates, before, false)?;
    if before.is_some()
        && let Some(now) = g.node(&id)
    {
        let size = size_of(now);
        st.hugged.insert(id, size);
    }
    Ok(())
}

/// The box of the layer a grid cell wrapper holds, or the node itself (`gridChildBox`).
fn layer_box(y: &YNode) -> &YNode {
    if y.cell_wrapper {
        y.children.first().unwrap_or(y)
    } else {
        y
    }
}

fn computed_child_position(
    child: &SceneNode,
    y: &YNode,
    x_axis: bool,
    origin: f64,
    preserves_imported_geometry: bool,
    keeps_saved: bool,
) -> f64 {
    if preserves_imported_geometry {
        return num(if x_axis { &child.x } else { &child.y });
    }
    let layer = layer_box(y);
    let inner = |n: &YNode| {
        if x_axis {
            n.computed_left
        } else {
            n.computed_top
        }
    };
    let computed = origin
        + inner(y)
        + if std::ptr::eq(layer, y) {
            0.0
        } else {
            inner(layer)
        };
    if kind(child) == "INSTANCE" || !keeps_saved {
        return computed;
    }
    derived(child, if x_axis { "x" } else { "y" }).unwrap_or(computed)
}

/// `preservesStaleImportedTextSize(child, axis)`.
fn preserves_stale_imported_text_size(child: &SceneNode, axis: Axis) -> bool {
    kind(child) == "TEXT"
        && from_fig(child)
        && derived(child, axis_key(axis))
            .is_some_and(|d| (axis_size(child, axis) - d).abs() > 0.001)
}

fn computed_child_size(
    child: &SceneNode,
    y: &YNode,
    axis: Axis,
    preserves_imported_frame_geometry: bool,
    keeps_saved: bool,
) -> f64 {
    if preserves_imported_frame_geometry
        || (keeps_saved && preserves_stale_imported_text_size(child, axis))
    {
        return axis_size(child, axis);
    }
    let layer = layer_box(y);
    let computed = match axis {
        Axis::Width => layer.computed_width,
        Axis::Height => layer.computed_height,
    };
    if kind(child) == "TEXT" && from_fig(child) {
        return if computed > 0.0 {
            computed
        } else {
            axis_size(child, axis)
        };
    }
    if !keeps_saved {
        return computed;
    }
    derived(child, axis_key(axis)).unwrap_or(computed)
}

/// `updateChildFromYoga(graph, frame, child, yogaChild, origin, keepsSaved, computeLayout)`.
fn update_child_from_yoga(
    st: &mut State,
    g: &mut Graph,
    frame: &SceneNode,
    child_id: &JsString,
    y: &YNode,
    origin: (f64, f64),
    keeps_saved: bool,
) -> R<()> {
    let Some(child) = g.node(child_id) else {
        return Ok(());
    };
    if !flag(&child.visible) || e(&child.layout_positioning, |p| p.as_str()) == "ABSOLUTE" {
        return Ok(());
    }
    let saved_fig = keeps_saved && from_fig(child);
    let preserves_frame = saved_fig && from_fig(frame) && matches!(kind(child), "FRAME" | "LINE");
    let preserves_position = preserves_frame || (saved_fig && num(&child.rotation).abs() > 0.001);
    let geometry = Geometry {
        x: Some(computed_child_position(
            child,
            y,
            true,
            origin.0,
            preserves_position,
            keeps_saved,
        )),
        y: Some(computed_child_position(
            child,
            y,
            false,
            origin.1,
            preserves_position,
            keeps_saved,
        )),
        width: Some(computed_child_size(
            child,
            y,
            Axis::Width,
            preserves_frame,
            keeps_saved,
        )),
        height: Some(computed_child_size(
            child,
            y,
            Axis::Height,
            preserves_frame,
            keeps_saved,
        )),
    };
    write_layout_geometry(st, g, child_id, geometry, None, false)
}

fn sizing_field(primary: bool, value: AxisSizingMode) -> NodeField {
    if primary {
        NodeField::Primaryaxissizing(Slot::Value(value))
    } else {
        NodeField::Counteraxissizing(Slot::Value(value))
    }
}

/// `recomputeGridChild(graph, child, computeLayout)`.
fn recompute_grid_child(st: &mut State, g: &mut Graph, id: &JsString) -> R<()> {
    let Some(updated) = g.node(id).cloned() else {
        return Ok(());
    };
    if mode(&updated) == "NONE" {
        return Ok(());
    }
    let saved_primary = updated.primary_axis_sizing.clone();
    let saved_counter = updated.counter_axis_sizing.clone();
    let hug = |f: &Field<AxisSizingMode>| f.value().is_some_and(|s| s.as_str() == "HUG");
    let mut updates = NodePatch::default();
    if hug(&saved_primary) {
        updates.put(sizing_field(true, AxisSizingMode::Fixed));
    }
    if hug(&saved_counter) {
        updates.put(sizing_field(false, AxisSizingMode::Fixed));
    }
    let changed = !updates.0.is_empty();
    if changed {
        g.update_node(id, updates.clone())?;
    }
    compute_layout(st, g, id)?;
    let mut restore = NodePatch::default();
    if updates.has("primaryAxisSizing")
        && let Some(v) = saved_primary.value()
    {
        restore.put(sizing_field(true, *v));
    }
    if updates.has("counterAxisSizing")
        && let Some(v) = saved_counter.value()
    {
        restore.put(sizing_field(false, *v));
    }
    if !restore.0.is_empty() {
        g.update_node(id, restore)?;
    }
    Ok(())
}

/// `applyYogaLayout(graph, frame, yogaNode, computeLayout)`.
pub(super) fn apply_yoga_layout(
    st: &mut State,
    g: &mut Graph,
    frame_id: &JsString,
    y: &YNode,
) -> R<()> {
    let Some(frame) = g.node(frame_id).cloned() else {
        return Ok(());
    };
    let keeps_saved = keeps_saved_layout(g, &frame)?;
    apply_frame_size(st, g, &frame, y, keeps_saved)?;
    let Some(frame) = g.node(frame_id).cloned() else {
        return Ok(());
    };
    let children: Vec<JsString> = children_of(g, &frame)
        .into_iter()
        .filter(|c| kind(c) != "SLICE")
        .map(crate::node_id)
        .collect();
    let (flow, origin) = laid_out_flow_box(y, &frame);
    let frame_grid = mode(&frame) == "GRID";
    for (at, child_id) in children.iter().enumerate() {
        let Some(yc) = flow.children.get(at) else {
            continue;
        };
        if g.node(child_id).is_none() {
            continue;
        }
        update_child_from_yoga(st, g, &frame, child_id, yc, origin, keeps_saved)?;
        /// What the child's own layout takes next.
        enum Inner {
            None,
            Compute,
            Grid,
            Yoga,
        }
        let inner = {
            let Some(child) = g.node(child_id) else {
                continue;
            };
            if !flag(&child.visible)
                || e(&child.layout_positioning, |p| p.as_str()) == "ABSOLUTE"
                || (kind(child) == "INSTANCE" && from_fig(child))
            {
                Inner::None
            } else if uses_detached_derived_layout(g, child)? {
                Inner::Compute
            } else {
                match mode(child) {
                    "NONE" => Inner::None,
                    "GRID" => Inner::Compute,
                    _ if frame_grid => Inner::Grid,
                    _ => Inner::Yoga,
                }
            }
        };
        match inner {
            Inner::None => {}
            Inner::Compute => compute_layout(st, g, child_id)?,
            Inner::Grid => recompute_grid_child(st, g, child_id)?,
            Inner::Yoga => apply_yoga_layout(st, g, child_id, yc)?,
        }
    }
    Ok(())
}
