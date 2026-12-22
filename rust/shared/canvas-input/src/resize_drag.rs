//! The resize drag (`resize.ts`, `resize/start.ts`, `resize/sizing.ts`, `resize/snap.ts`):
//! children's constraints, sizing modes, snapping, aspect ratio locks, Shift, Alt, the negative
//! side, and the commit undo step.

use core_editor::canvas_input::{Handle, Pointer, Rect, ResizeDrag, calculate_resize_rect};
use core_editor::layout::compute_all_layouts;
use core_editor::{Editor, R};
use scene_graph::scene::Graph;
use scene_graph::scene::fields::{get as field_get, undefined_field};
use scene_graph::scene::layout::{enforced_aspect_ratio, recaptured_aspect_ratio};
use scene_graph::scene::resize::{
    create_resize_snapshot, scaled_geometry_changes, snapshot_fields,
};
use scene_graph::types::{
    AxisSizingMode, Field, JsString, LayoutAlignSelf, NodeField, NodePatch, SceneNode, Slot,
};

use crate::gesture::Gesture;
use crate::move_snap::{self, Guide};
use crate::snap::snap_grid_step;
use crate::world::{f64_field, kind_of, visible};

/// The resize drag (`DragResize` in `shared/input/types.ts`), with what the commit restores.
#[derive(Clone, Debug)]
pub struct ResizeState {
    pub handle: Handle,
    pub node_id: JsString,
    pub start_x: f64,
    pub start_y: f64,
    pub orig: Rect,
    pub orig_node: SceneNode,
    pub orig_children: Option<Vec<(JsString, SceneNode)>>,
    pub orig_edited_fields: Option<Vec<JsString>>,
    pub applied: Rect,
    pub dragged: bool,
    pub locked_aspect_ratio: Option<f64>,
    pub frees_lock: bool,
    pub orig_sizing: Option<LayerSizing>,
    pub applied_sizing: Option<LayerSizing>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerSizing {
    primary_axis_sizing: AxisSizingMode,
    counter_axis_sizing: AxisSizingMode,
    layout_grow: f64,
    layout_align_self: LayoutAlignSelf,
}

fn layer_sizing(node: &SceneNode) -> LayerSizing {
    LayerSizing {
        primary_axis_sizing: node
            .primary_axis_sizing
            .value()
            .copied()
            .unwrap_or(AxisSizingMode::Fixed),
        counter_axis_sizing: node
            .counter_axis_sizing
            .value()
            .copied()
            .unwrap_or(AxisSizingMode::Fixed),
        layout_grow: f64_field(&node.layout_grow),
        layout_align_self: node
            .layout_align_self
            .value()
            .copied()
            .unwrap_or(LayoutAlignSelf::Auto),
    }
}

fn sizing_patch(sizing: LayerSizing) -> NodePatch {
    NodePatch(vec![
        NodeField::Primaryaxissizing(Slot::Value(sizing.primary_axis_sizing)),
        NodeField::Counteraxissizing(Slot::Value(sizing.counter_axis_sizing)),
        NodeField::Layoutgrow(Slot::Value(sizing.layout_grow)),
        NodeField::Layoutalignself(Slot::Value(sizing.layout_align_self)),
    ])
}

fn sized_node(node: &SceneNode, sizing: LayerSizing) -> SceneNode {
    let mut out = node.clone();
    out.primary_axis_sizing = Field::Value(sizing.primary_axis_sizing);
    out.counter_axis_sizing = Field::Value(sizing.counter_axis_sizing);
    out.layout_grow = Field::Value(sizing.layout_grow);
    out.layout_align_self = Field::Value(sizing.layout_align_self);
    out
}

/// `draggedSizing` (`resize/sizing.ts:27`).
fn dragged_sizing(
    g: &Graph,
    node: &SceneNode,
    original: LayerSizing,
    orig_rect: Rect,
    rect: Rect,
) -> LayerSizing {
    if kind_of(node) == "TEXT" {
        return original;
    }
    let base = sized_node(node, original);
    let mut sizing = original;
    for (dimension, axis) in [
        (rect.width != orig_rect.width, "HORIZONTAL"),
        (rect.height != orig_rect.height, "VERTICAL"),
    ] {
        if !dimension || g.layout_sizing(&base, axis) == "FIXED" {
            continue;
        }
        for field in g.layout_sizing_updates(&base, axis, "FIXED").0 {
            match field {
                NodeField::Primaryaxissizing(Slot::Value(value)) => {
                    sizing.primary_axis_sizing = value;
                }
                NodeField::Counteraxissizing(Slot::Value(value)) => {
                    sizing.counter_axis_sizing = value;
                }
                NodeField::Layoutgrow(Slot::Value(value)) => sizing.layout_grow = value,
                NodeField::Layoutalignself(Slot::Value(value)) => {
                    sizing.layout_align_self = value;
                }
                _ => {}
            }
        }
    }
    sizing
}

fn rect_of(node: &SceneNode) -> Rect {
    Rect {
        x: f64_field(&node.x),
        y: f64_field(&node.y),
        width: f64_field(&node.width),
        height: f64_field(&node.height),
    }
}

fn rect_patch(rect: Rect) -> NodePatch {
    NodePatch(vec![
        NodeField::X(Slot::Value(rect.x)),
        NodeField::Y(Slot::Value(rect.y)),
        NodeField::Width(Slot::Value(rect.width)),
        NodeField::Height(Slot::Value(rect.height)),
    ])
}

fn same_rect(a: Rect, b: Rect) -> bool {
    a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height
}

fn handle_moves_left(handle: Handle) -> bool {
    matches!(handle, Handle::Nw | Handle::Sw | Handle::W)
}

fn handle_moves_right(handle: Handle) -> bool {
    matches!(handle, Handle::Ne | Handle::Se | Handle::E)
}

fn handle_moves_top(handle: Handle) -> bool {
    matches!(handle, Handle::Nw | Handle::N | Handle::Ne)
}

fn handle_moves_bottom(handle: Handle) -> bool {
    matches!(handle, Handle::Sw | Handle::S | Handle::Se)
}

fn active_edge_bounds(
    handle: Handle,
    rect: scene_graph::scene::coordinate::Bounds,
) -> scene_graph::scene::coordinate::Bounds {
    let horizontal = handle_moves_left(handle) || handle_moves_right(handle);
    let vertical = handle_moves_top(handle) || handle_moves_bottom(handle);
    let mut x = rect.x;
    let mut y = rect.y;
    if handle_moves_right(handle) {
        x += rect.width;
    }
    if handle_moves_bottom(handle) {
        y += rect.height;
    }
    scene_graph::scene::coordinate::Bounds {
        x,
        y,
        width: if horizontal { 0.0 } else { rect.width },
        height: if vertical { 0.0 } else { rect.height },
    }
}

fn apply_edge_delta(handle: Handle, rect: Rect, dx: f64, dy: f64) -> Rect {
    let (mut x, mut y, mut width, mut height) = (rect.x, rect.y, rect.width, rect.height);
    if handle_moves_left(handle) {
        x += dx;
        width -= dx;
    } else if handle_moves_right(handle) {
        width += dx;
    }
    if handle_moves_top(handle) {
        y += dy;
        height -= dy;
    } else if handle_moves_bottom(handle) {
        height += dy;
    }
    Rect {
        x,
        y,
        width: width.max(1.0),
        height: height.max(1.0),
    }
}

fn world_bounds_node(g: &Graph, node: &SceneNode) -> SceneNode {
    let bounds = g.axis_aligned_world_bounds(node);
    let mut out = node.clone();
    out.x = Field::Value(bounds.x);
    out.y = Field::Value(bounds.y);
    out.width = Field::Value(bounds.width);
    out.height = Field::Value(bounds.height);
    out.rotation = Field::Value(0.0);
    out.flip_x = Field::Value(false);
    out.flip_y = Field::Value(false);
    out
}

fn world_delta_to_parent_local(
    g: &Graph,
    delta: (f64, f64),
    parent_id: Option<&JsString>,
) -> (f64, f64) {
    let Some(parent_id) = parent_id else {
        return delta;
    };
    let Some(parent) = g.node(parent_id) else {
        return delta;
    };
    if kind_of(parent) == "CANVAS" {
        return delta;
    }
    let Some(inverse) = scene_graph::matrix::invert(&g.world_matrix_of(parent)) else {
        return delta;
    };
    let origin = scene_graph::matrix::map_point(&inverse, 0.0, 0.0);
    let moved = scene_graph::matrix::map_point(&inverse, delta.0, delta.1);
    (moved.0 - origin.0, moved.1 - origin.1)
}

/// `tryStartResize` (`resize/start.ts:12`) once `core_editor` found the handle.
pub fn start(g: &Graph, core: ResizeDrag) -> R<ResizeState> {
    let Some(node) = g.node(&core.node_id).cloned() else {
        return Err("resize node missing".to_owned());
    };
    let orig_node = create_resize_snapshot(&node).map_err(|e| e.to_string())?;
    let orig_children = g
        .collect_resize_descendants(&core.node_id)
        .map_err(|e| e.to_string())?;
    Ok(ResizeState {
        handle: core.handle,
        node_id: core.node_id,
        start_x: core.start_x,
        start_y: core.start_y,
        orig: core.orig,
        orig_node,
        orig_children,
        orig_edited_fields: None,
        applied: core.orig,
        dragged: false,
        locked_aspect_ratio: enforced_aspect_ratio(&node),
        frees_lock: false,
        orig_sizing: None,
        applied_sizing: None,
    })
}

/// `keptAspectRatio` (`resize.ts:104`).
fn kept_aspect_ratio(state: &ResizeState, shift: bool, primary: bool) -> Option<f64> {
    if let Some(locked) = state.locked_aspect_ratio
        && !primary
    {
        return Some(locked);
    }
    let (width, height) = (state.orig.width, state.orig.height);
    (shift && width > 0.0 && height > 0.0).then(|| width / height)
}

fn run_layout_preview(editor: &mut Editor, g: &mut Graph, node_id: &JsString) -> R<()> {
    g.run_preview_updates(false, |g| {
        compute_all_layouts(&mut editor.layout, g, Some(node_id))
    })
}

fn apply_constrained_children(
    g: &mut Graph,
    state: &ResizeState,
    new_rect: Rect,
    ignoring: bool,
) -> R<()> {
    if ignoring || state.orig.width <= 0.0 || state.orig.height <= 0.0 {
        return Ok(());
    }
    let Some(children) = &state.orig_children else {
        return Ok(());
    };
    let changes = g
        .compute_constrained_resize_changes(
            &state.node_id,
            (state.orig.width, state.orig.height),
            (new_rect.width, new_rect.height),
            children,
        )
        .map_err(|e| e.to_string())?;
    for (child_id, patch) in changes {
        g.update_node_preview(&child_id, patch)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `applyResizeSnap` (`resize/snap.ts:70`).
fn resize_snap(
    gesture: &mut Gesture,
    editor: &Editor,
    g: &mut Graph,
    state: &ResizeState,
    rect: Rect,
    disable: bool,
) -> R<Rect> {
    if disable {
        gesture.guide_guides.clear();
        return Ok(rect);
    }
    let Some(node) = g.node(&state.node_id).cloned() else {
        return Ok(rect);
    };
    let matrix = g.world_matrix_of(&node);
    if matrix[1].abs() > 1e-6 || matrix[3].abs() > 1e-6 {
        gesture.guide_guides.clear();
        return Ok(rect);
    }
    let parent_id = node
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .cloned()
        .unwrap_or_else(|| editor.state.current_page_id.clone());
    let mut candidate = node.clone();
    candidate.x = Field::Value(rect.x);
    candidate.y = Field::Value(rect.y);
    candidate.width = Field::Value(rect.width);
    candidate.height = Field::Value(rect.height);
    let world = g.axis_aligned_world_bounds(&candidate);
    let active = active_edge_bounds(state.handle, world);
    let targets: Vec<SceneNode> = g
        .get_children(&parent_id)
        .iter()
        .filter(|id| **id != state.node_id)
        .filter_map(|id| g.node(id).cloned())
        .filter(visible)
        .map(|target| world_bounds_node(g, &target))
        .collect();
    let mut explicit: Vec<Guide> = Vec::new();
    if let Some(page) = g.node(&editor.state.current_page_id).cloned()
        && let Some(guides) = page.guides.value()
    {
        for guide in guides {
            let axis = match guide.axis.as_str() {
                "X" => "x",
                _ => "y",
            };
            explicit.push(Guide {
                axis,
                position: guide.position,
                from: -1_000_000.0,
                to: 1_000_000.0,
                marks: None,
                spacing: false,
            });
        }
    }
    let zoom = editor.view.place.zoom;
    let grid = snap_grid_step(
        if editor.view.document_kind == "board" {
            16.0
        } else {
            1.0
        },
        gesture.snapping.half_pixel,
    );
    let moving_ids = [state.node_id.clone()];
    let (cx, cy, guides) = move_snap::resolve_object_pixel_snap(
        &moving_ids,
        &active,
        &targets,
        g,
        &[],
        &explicit,
        gesture.snapping,
        zoom,
        grid,
        false,
    );
    gesture.guide_guides = guides;
    let local = world_delta_to_parent_local(g, (cx, cy), Some(&parent_id));
    let horizontal = handle_moves_left(state.handle) || handle_moves_right(state.handle);
    let vertical = handle_moves_top(state.handle) || handle_moves_bottom(state.handle);
    Ok(apply_edge_delta(
        state.handle,
        rect,
        if horizontal { local.0 } else { 0.0 },
        if vertical { local.1 } else { 0.0 },
    ))
}

/// `applyResize` (`resize.ts:186`).
pub fn resize_move(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    state: &mut ResizeState,
    p: &Pointer,
) -> R<()> {
    if g.node(&state.node_id).is_none() {
        return Ok(());
    }
    let primary = p.ctrl || p.meta;
    let aspect = kept_aspect_ratio(state, p.shift, primary);
    state.frees_lock = state.locked_aspect_ratio.is_some() && primary;
    let calculated = calculate_resize_rect(
        state.handle,
        state.orig,
        p.cx - state.start_x,
        p.cy - state.start_y,
        aspect,
    );
    let dragged = if aspect.is_some() {
        calculated
    } else {
        resize_snap(gesture, editor, g, state, calculated, primary)?
    };
    let new_rect = if p.alt {
        Rect {
            x: state.orig.x + (state.orig.width - dragged.width) / 2.0,
            y: state.orig.y + (state.orig.height - dragged.height) / 2.0,
            width: dragged.width,
            height: dragged.height,
        }
    } else {
        dragged
    };
    let Some(node) = g.node(&state.node_id).cloned() else {
        return Ok(());
    };
    if state.orig_sizing.is_none() {
        state.orig_sizing = Some(layer_sizing(&node));
    }
    let orig_sizing = state.orig_sizing.unwrap_or_else(|| layer_sizing(&node));
    let applied_sizing = dragged_sizing(g, &node, orig_sizing, state.orig, new_rect);
    state.applied_sizing = Some(applied_sizing);
    if !same_rect(new_rect, state.orig) {
        state.dragged = true;
        if state.orig_edited_fields.is_none() {
            let current = node
                .source
                .value()
                .map(|source| source.edited_fields.clone())
                .unwrap_or_default();
            state.orig_edited_fields = Some(current);
            g.mark_edited_fields(&state.node_id, &["width".to_owned(), "height".to_owned()])
                .map_err(|e| e.to_string())?;
        }
    }
    state.applied = new_rect;
    let mut fields = rect_patch(new_rect);
    if let Ok(geometry) = scaled_geometry_changes(
        &state.orig_node,
        state.orig.width,
        state.orig.height,
        new_rect.width,
        new_rect.height,
    ) {
        fields.0.extend(geometry);
    }
    for field in sizing_patch(applied_sizing).0 {
        set_field(&mut fields.0, field);
    }
    g.update_node_preview(&state.node_id, fields)
        .map_err(|e| e.to_string())?;
    apply_constrained_children(g, state, new_rect, primary)?;
    run_layout_preview(editor, g, &state.node_id)?;
    apply_constrained_children(g, state, new_rect, primary)?;
    run_layout_preview(editor, g, &state.node_id)?;
    editor.request_repaint();
    Ok(())
}

fn set_field(fields: &mut Vec<NodeField>, field: NodeField) {
    let name = field.name();
    match fields.iter_mut().find(|existing| existing.name() == name) {
        Some(slot) => *slot = field,
        None => fields.push(field),
    }
}

fn snapshot_names(names: &[&str], snapshot: &SceneNode) -> NodePatch {
    NodePatch(
        names
            .iter()
            .filter_map(|name| field_get(snapshot, name).or_else(|| undefined_field(name)))
            .collect(),
    )
}

const CHILD_RESTORE_FIELDS: [&str; 11] = [
    "x",
    "y",
    "width",
    "height",
    "vectorNetwork",
    "fillGeometry",
    "strokeGeometry",
    "derivedTextGlyphs",
    "strokes",
    "textPathData",
    "textPathBox",
];

const GEOMETRY_FIELDS: [&str; 7] = [
    "vectorNetwork",
    "fillGeometry",
    "strokeGeometry",
    "derivedTextGlyphs",
    "strokes",
    "textPathData",
    "textPathBox",
];

fn restore_resize_preview(g: &mut Graph, state: &ResizeState) -> R<()> {
    g.update_node_preview(&state.node_id, rect_patch(state.orig))
        .map_err(|e| e.to_string())?;
    if let Some(children) = &state.orig_children {
        for (child_id, original) in children {
            g.update_node_preview(child_id, snapshot_names(&CHILD_RESTORE_FIELDS, original))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn restore_resize_edited_fields(g: &mut Graph, state: &ResizeState) {
    if let Some(original) = &state.orig_edited_fields
        && let Some(node) = g.node_mut(&state.node_id)
        && let Field::Value(source) = &mut node.source
    {
        source.edited_fields = original.clone();
    }
}

/// `snapshotResizeFinal` (`resize.ts:265`).
fn snapshot_resize_final(node: &SceneNode, had_stroke_geometry: bool) -> NodePatch {
    let mut fields = vec![
        NodeField::X(Slot::Value(f64_field(&node.x))),
        NodeField::Y(Slot::Value(f64_field(&node.y))),
        NodeField::Width(Slot::Value(f64_field(&node.width))),
        NodeField::Height(Slot::Value(f64_field(&node.height))),
    ];
    if let Field::Value(Some(network)) = &node.vector_network {
        fields.push(NodeField::Vectornetwork(Slot::Value(Some(network.clone()))));
    }
    if let Some(fill) = node.fill_geometry.value()
        && !fill.is_empty()
    {
        fields.push(NodeField::Fillgeometry(Slot::Value(fill.clone())));
    }
    let stroke_geometry = node.stroke_geometry.value();
    let has_path_box = node
        .text_path_box
        .value()
        .is_some_and(|box_value| box_value.is_some());
    if stroke_geometry.is_some_and(|list| !list.is_empty()) || has_path_box || had_stroke_geometry {
        fields.push(NodeField::Strokegeometry(Slot::Value(
            stroke_geometry.cloned().unwrap_or_default(),
        )));
    }
    if let Some(glyphs) = node.derived_text_glyphs.value().and_then(Option::as_ref)
        && !glyphs.is_empty()
    {
        fields.push(NodeField::Derivedtextglyphs(Slot::Value(Some(
            glyphs.clone(),
        ))));
    }
    if let Some(box_value) = node.text_path_box.value().and_then(Option::as_ref) {
        fields.push(NodeField::Textpathbox(Slot::Value(Some(box_value.clone()))));
    }
    if let Some(data) = node.text_path_data.value().and_then(Option::as_ref) {
        fields.push(NodeField::Textpathdata(Slot::Value(Some(data.clone()))));
    }
    if let Some(strokes) = node.strokes.value()
        && !strokes.is_empty()
    {
        fields.push(NodeField::Strokes(Slot::Value(strokes.clone())));
    }
    NodePatch(fields)
}

fn had_stroke_geometry(snapshot: &SceneNode) -> bool {
    snapshot
        .stroke_geometry
        .value()
        .is_some_and(|list| !list.is_empty())
}

/// `commitGroupResize` (`editor/undo.ts:181`).
fn commit_group_resize(
    editor: &mut Editor,
    g: &mut Graph,
    state: &ResizeState,
    final_rect: Rect,
    orig_children: &[(JsString, SceneNode)],
    final_children: Vec<(JsString, NodePatch)>,
) -> R<()> {
    let mut originals: Vec<(JsString, NodePatch)> = Vec::new();
    for (child_id, original) in orig_children {
        originals.push((child_id.clone(), snapshot_fields(original)));
    }
    let forward_root = state.node_id.clone();
    let forward_children = final_children;
    let inverse_root = state.node_id.clone();
    let inverse_children = originals;
    let inverse_rect = state.orig;
    editor.push_undo_entry(
        g,
        &JsString::from("Resize"),
        move |e, g| {
            g.preserve_source_metadata_during(|g| -> R<()> {
                e.update_node(g, &forward_root, &rect_patch(final_rect))?;
                for (child_id, patch) in &forward_children {
                    e.update_node(g, child_id, patch)?;
                }
                Ok(())
            })?;
            e.run_layout_for_node(g, &forward_root)
        },
        move |e, g| {
            g.preserve_source_metadata_during(|g| -> R<()> {
                e.update_node(g, &inverse_root, &rect_patch(inverse_rect))?;
                for (child_id, patch) in &inverse_children {
                    e.update_node(g, child_id, patch)?;
                }
                Ok(())
            })?;
            e.run_layout_for_node(g, &inverse_root)
        },
    );
    Ok(())
}

/// `commitResizeGeometry` (`resize.ts:373`).
fn commit_resize_geometry(editor: &mut Editor, g: &mut Graph, state: &ResizeState) -> R<()> {
    let Some(node) = g.node(&state.node_id).cloned() else {
        return Ok(());
    };
    if same_rect(state.applied, state.orig) {
        restore_resize_edited_fields(g, state);
    }
    let final_changes = snapshot_resize_final(&node, had_stroke_geometry(&state.orig_node));
    if let Some(orig_children) = &state.orig_children {
        let mut final_children: Vec<(JsString, NodePatch)> = Vec::new();
        for (child_id, original) in orig_children {
            if let Some(child) = g.node(child_id) {
                let had = had_stroke_geometry(original);
                let snapshot = create_resize_snapshot(child).map_err(|e| e.to_string())?;
                final_children.push((child_id.clone(), snapshot_resize_final(&snapshot, had)));
            }
        }
        restore_resize_preview(g, state)?;
        let root_id = state.node_id.clone();
        g.preserve_source_metadata_during(|g| -> R<()> {
            editor.update_node(g, &root_id, &final_changes)?;
            for (child_id, patch) in &final_children {
                editor.update_node(g, child_id, patch)?;
            }
            Ok(())
        })?;
        let final_rect = g.node(&state.node_id).map(rect_of).unwrap_or(state.orig);
        let undo_children: Vec<(JsString, NodePatch)> = orig_children
            .iter()
            .filter_map(|(child_id, _)| {
                g.node(child_id).map(|child| {
                    let snapshot = create_resize_snapshot(child).ok()?;
                    Some((child_id.clone(), snapshot_fields(&snapshot)))
                })
            })
            .flatten()
            .collect();
        commit_group_resize(editor, g, state, final_rect, orig_children, undo_children)?;
        editor.request_repaint();
        return Ok(());
    }
    g.update_node_preview(&state.node_id, rect_patch(state.orig))
        .map_err(|e| e.to_string())?;
    g.preserve_source_metadata_during(|g| editor.update_node(g, &state.node_id, &final_changes))?;
    editor.commit_resize(g, &state.node_id, state.orig)?;
    editor.request_repaint();
    Ok(())
}

/// `commitResizePreview` (`resize.ts:337`).
pub fn resize_up(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    state: &ResizeState,
) -> R<()> {
    gesture.guide_guides.clear();
    let Some(node) = g.node(&state.node_id).cloned() else {
        return Ok(());
    };
    let adopts_layers = kind_of(&node) == "SECTION";
    let recaptured = if state.frees_lock {
        recaptured_aspect_ratio(&node, f64_field(&node.width), f64_field(&node.height))
    } else {
        NodePatch::default()
    };
    let fixes_sizing = state.orig_sizing.is_some()
        && state.applied_sizing.is_some()
        && state.orig_sizing != state.applied_sizing;
    if !adopts_layers && recaptured.0.is_empty() && !fixes_sizing {
        commit_resize_geometry(editor, g, state)?;
        return Ok(());
    }
    let label = JsString::from("Resize");
    editor.run_batch(g, &label, |e, g| {
        if fixes_sizing
            && let (Some(orig), Some(applied)) = (state.orig_sizing, state.applied_sizing)
        {
            g.update_node_preview(&state.node_id, sizing_patch(orig))
                .map_err(|error| error.to_string())?;
            e.update_node_with_undo(g, &state.node_id, &sizing_patch(applied), label.clone())?;
        }
        commit_resize_geometry(e, g, state)?;
        if !recaptured.0.is_empty() {
            e.update_node_with_undo(g, &state.node_id, &recaptured, label.clone())?;
        }
        if adopts_layers {
            e.adopt_covered_layers(g, &state.node_id)?;
        }
        Ok(())
    })?;
    Ok(())
}

/// `cancelResizePreview` (`resize.ts:307`).
pub fn resize_cancel(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    state: &ResizeState,
) -> R<()> {
    gesture.guide_guides.clear();
    restore_resize_preview(g, state)?;
    g.update_node_preview(
        &state.node_id,
        snapshot_names(&GEOMETRY_FIELDS, &state.orig_node),
    )
    .map_err(|e| e.to_string())?;
    if let Some(orig_sizing) = state.orig_sizing {
        g.update_node_preview(&state.node_id, sizing_patch(orig_sizing))
            .map_err(|e| e.to_string())?;
    }
    restore_resize_edited_fields(g, state);
    run_layout_preview(editor, g, &state.node_id)?;
    editor.request_render();
    Ok(())
}
