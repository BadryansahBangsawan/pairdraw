//! The canvas handle drags that are not a resize or rotation (`shape-handles.ts`,
//! `auto-layout/drag.ts`, `line/end.ts`, `sticky/scale.ts`), the auto layout value popover
//! (`canvas/auto-layout/value-edit.ts`), and the cursor over them (`select/hover.ts`).

use core_editor::canvas_input::{Handle, Pointer, Rect, calculate_resize_rect};
use core_editor::view::AutoLayoutHover as ViewHover;
use core_editor::{Editor, R};
use scene_graph::scene::Graph;
use scene_graph::scene::scaling::scale_node_changes;
use scene_graph::scene::sticky::{STICKY_SIZE, STICKY_WIDE_WIDTH, sticky_scale, sticky_width};
use scene_graph::types::{
    ArcData as SceneArcData, Field, JsString, NodeField, NodePatch, SceneNode, Slot,
};

use crate::auto_layout::{
    AutoLayoutHover, DragInput, HandleHit, HandleLayout, auto_layout_drag_changes,
    auto_layout_value_field, hit_auto_layout_handle, measure_auto_layout_handles,
    resolve_auto_layout_hover,
};
use crate::drag_threshold::is_past_pointer_drag_threshold;
use crate::gesture::{Gesture, is_line_like, layer_rotates_node};
use crate::handles::{
    self, HandleKind, ShapeHandleHover, TransformZone, Viewport, arc_at_point,
    corner_radius_at_point, corner_radius_changes, point_count_at_point, screen_to_local,
    shape_handle_layout, star_ratio_at_point, transform_zone_at,
};
use crate::world::{f64_field, is_generated_frame, kind_of};
use scene_graph::matrix::invert;
use scene_graph::matrix::map_point;

const HANDLE_DRAG_THRESHOLD_PX: f64 = 5.0;
const MIN_STICKY_SCALE: f64 = 0.1;

fn n(field: &Field<f64>) -> f64 {
    f64_field(field)
}

fn truthy(field: &Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}

fn js_hypot(x: f64, y: f64) -> f64 {
    ferrigura_jsmath::node::hypot(x, y)
}

fn viewport_of(editor: &Editor) -> Viewport {
    Viewport {
        pan_x: editor.view.place.pan_x,
        pan_y: editor.view.place.pan_y,
        zoom: editor.view.place.zoom,
    }
}

// --- Auto layout value popover (`canvas/auto-layout/value-edit.ts`) --------------------------

#[derive(Clone, Debug)]
pub struct ValueEdit {
    pub node_id: JsString,
    pub field: &'static str,
    pub gap: f64,
    pub value: f64,
}

fn auto_layout_field_patch(field: &str, value: f64) -> NodePatch {
    let field = match field {
        "paddingTop" => NodeField::Paddingtop(Slot::Value(value)),
        "paddingRight" => NodeField::Paddingright(Slot::Value(value)),
        "paddingBottom" => NodeField::Paddingbottom(Slot::Value(value)),
        "paddingLeft" => NodeField::Paddingleft(Slot::Value(value)),
        "itemSpacing" => NodeField::Itemspacing(Slot::Value(value)),
        "counterAxisSpacing" => NodeField::Counteraxisspacing(Slot::Value(value)),
        _ => return NodePatch::default(),
    };
    NodePatch(vec![field])
}

fn auto_layout_field_value(node: &SceneNode, field: &str) -> f64 {
    match field {
        "paddingTop" => n(&node.padding_top),
        "paddingRight" => n(&node.padding_right),
        "paddingBottom" => n(&node.padding_bottom),
        "paddingLeft" => n(&node.padding_left),
        "itemSpacing" => n(&node.item_spacing),
        "counterAxisSpacing" => n(&node.counter_axis_spacing),
        _ => 0.0,
    }
}

fn auto_layout_hover_node_id(hover: &AutoLayoutHover) -> String {
    match hover {
        AutoLayoutHover::Frame { node_id }
        | AutoLayoutHover::Children { node_id, .. }
        | AutoLayoutHover::Spacing { node_id, .. }
        | AutoLayoutHover::Padding { node_id, .. } => node_id.clone(),
    }
}

fn auto_layout_hover_gap(hover: &AutoLayoutHover) -> f64 {
    match hover {
        AutoLayoutHover::Children { index, .. } | AutoLayoutHover::Spacing { index, .. } => {
            *index as f64
        }
        _ => 0.0,
    }
}

/// `onDblClick` → `valueEdit.start(cx, cy)`.
pub fn start_value_edit(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    cx: f64,
    cy: f64,
) -> R<bool> {
    if editor.view.host.read_only {
        return Ok(false);
    }
    let selected = if editor.state.selected_ids.len() == 1 {
        Some(String::from_utf16_lossy(&editor.state.selected_ids[0].0))
    } else {
        None
    };
    let Some(hover) = resolve_auto_layout_hover(g, selected.as_deref(), cx, cy)? else {
        return Ok(false);
    };
    let Some(field) = auto_layout_value_field(&hover) else {
        return Ok(false);
    };
    let node_id = auto_layout_hover_node_id(&hover);
    let Some(node) = g.node(&JsString::from(node_id.as_str())).cloned() else {
        return Ok(false);
    };
    let label = if field == "itemSpacing" {
        "Update gap"
    } else {
        "Update padding"
    };
    editor.begin_node_preview(g, JsString::from(label))?;
    let value = auto_layout_field_value(&node, field);
    let gap = auto_layout_hover_gap(&hover);
    gesture.value_edit = Some(ValueEdit {
        node_id: JsString::from(node_id.as_str()),
        field,
        gap,
        value,
    });
    Ok(true)
}

/// `onMouseDown` → commit the open value popover before the press acts.
pub fn commit_open_value_edit(gesture: &mut Gesture, editor: &mut Editor, g: &mut Graph) -> R<()> {
    if let Some(edit) = gesture.value_edit.clone() {
        value_edit_commit(gesture, editor, g, edit.value)?;
    }
    Ok(())
}

/// `updateAutoLayoutValueEdit(value)`.
pub fn value_edit_update(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    value: f64,
) -> R<()> {
    let Some(edit) = gesture.value_edit.as_mut() else {
        return Ok(());
    };
    if !value.is_finite() {
        return Ok(());
    }
    let next = value.max(0.0);
    edit.value = next;
    let node_id = edit.node_id.clone();
    let field = edit.field;
    editor.preview_update(g, &node_id, auto_layout_field_patch(field, next))
}

/// `commitAutoLayoutValueEdit(value)`.
pub fn value_edit_commit(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    value: f64,
) -> R<()> {
    let Some(edit) = gesture.value_edit.take() else {
        return Ok(());
    };
    if value.is_finite() {
        editor.preview_update(
            g,
            &edit.node_id,
            auto_layout_field_patch(edit.field, value.max(0.0)),
        )?;
        editor.commit_preview(g)?;
    } else {
        editor.cancel_preview(g)?;
    }
    Ok(())
}

/// `cancelAutoLayoutValueEdit()`.
pub fn value_edit_cancel(gesture: &mut Gesture, editor: &mut Editor, g: &mut Graph) -> R<()> {
    if gesture.value_edit.take().is_some() {
        editor.cancel_preview(g)?;
    }
    Ok(())
}

/// A selection change cancels the preview and closes the value popover.
pub fn value_edit_on_selection_change(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
) -> R<()> {
    if gesture.value_edit.take().is_some() {
        editor.cancel_preview(g)?;
    }
    Ok(())
}

// --- Shape handles (`shape-handles.ts`) ------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ShapeHandleDrag {
    pub node_id: JsString,
    pub handle: HandleKind,
    pub single: bool,
    pub hover: ShapeHandleHover,
    pub offset: (f64, f64),
    pub start_x: f64,
    pub start_y: f64,
    pub moved: bool,
}

fn shape_undo_label(handle: HandleKind) -> &'static str {
    match handle {
        HandleKind::ArcStart => "Change arc start",
        HandleKind::ArcEnd => "Change arc sweep",
        HandleKind::ArcRatio => "Change arc ratio",
        HandleKind::Count => "Change point count",
        HandleKind::Ratio => "Change star ratio",
        HandleKind::Corner(_) => "Change corner radius",
    }
}

fn grab_offset(
    g: &Graph,
    node: &SceneNode,
    handle: HandleKind,
    screen: (f64, f64),
    viewport: Viewport,
) -> (f64, f64) {
    if !matches!(handle, HandleKind::Count | HandleKind::Ratio) {
        return (0.0, 0.0);
    }
    let centre = shape_handle_layout(g, node, viewport).and_then(|handles| {
        handles
            .into_iter()
            .find(|(candidate, _)| *candidate == handle)
            .map(|(_, point)| point)
    });
    let grabbed = screen_to_local(g, node, screen, viewport);
    let held = centre.and_then(|point| screen_to_local(g, node, point, viewport));
    match (grabbed, held) {
        (Some(grabbed), Some(held)) => (held.0 - grabbed.0, held.1 - grabbed.1),
        _ => (0.0, 0.0),
    }
}

fn set_field(fields: &mut Vec<NodeField>, field: NodeField) {
    let name = field.name();
    match fields.iter_mut().find(|existing| existing.name() == name) {
        Some(slot) => *slot = field,
        None => fields.push(field),
    }
}

fn shape_handle_changes(
    node: &SceneNode,
    handle: HandleKind,
    local: (f64, f64),
    single: bool,
    shift: bool,
) -> NodePatch {
    match handle {
        HandleKind::ArcStart | HandleKind::ArcEnd | HandleKind::ArcRatio => {
            let arc = arc_at_point(node, handle, local, shift);
            NodePatch(vec![
                NodeField::Arcdata(Slot::Value(Some(SceneArcData {
                    starting_angle: arc.starting_angle,
                    ending_angle: arc.ending_angle,
                    inner_radius: arc.inner_radius,
                }))),
                NodeField::Fillgeometry(Slot::Value(Vec::new())),
                NodeField::Strokegeometry(Slot::Value(Vec::new())),
            ])
        }
        HandleKind::Count => NodePatch(vec![NodeField::Pointcount(Slot::Value(
            point_count_at_point(node, local),
        ))]),
        HandleKind::Ratio => NodePatch(vec![NodeField::Starinnerradius(Slot::Value(
            star_ratio_at_point(node, local),
        ))]),
        HandleKind::Corner(corner) => {
            let radius = corner_radius_at_point(node, corner, local, shift);
            let mut fields = Vec::new();
            for (name, value) in corner_radius_changes(node, corner, radius, single) {
                let field = match name {
                    "cornerRadius" => NodeField::Cornerradius(Slot::Value(value)),
                    "independentCorners" => {
                        NodeField::Independentcorners(Slot::Value(value != 0.0))
                    }
                    "topLeftRadius" => NodeField::Topleftradius(Slot::Value(value)),
                    "topRightRadius" => NodeField::Toprightradius(Slot::Value(value)),
                    "bottomLeftRadius" => NodeField::Bottomleftradius(Slot::Value(value)),
                    "bottomRightRadius" => NodeField::Bottomrightradius(Slot::Value(value)),
                    _ => continue,
                };
                set_field(&mut fields, field);
            }
            NodePatch(fields)
        }
    }
}

// --- Auto layout handle drag (`auto-layout/drag.ts`) -----------------------------------------

#[derive(Debug, Clone)]
pub struct AutoLayoutDrag {
    pub node_id: JsString,
    pub layout: HandleLayout,
    pub hit: HandleHit,
    pub start_x: f64,
    pub start_y: f64,
    pub moved: bool,
}

fn drag_hover(node_id: &str, hit: HandleHit) -> ViewHover {
    match hit {
        HandleHit::Padding(side) => ViewHover {
            node_id: JsString::from(node_id),
            kind: "padding-value",
            axis: None,
            index: None,
            side: Some(side),
        },
        HandleHit::Gap { axis, index } => ViewHover {
            node_id: JsString::from(node_id),
            kind: "spacing-value",
            axis: Some(axis),
            index: Some(index as f64),
            side: None,
        },
    }
}

fn auto_layout_changes_patch(changes: &[(&'static str, f64)]) -> NodePatch {
    NodePatch(
        changes
            .iter()
            .map(|(field, value)| match *field {
                "paddingTop" => NodeField::Paddingtop(Slot::Value(*value)),
                "paddingRight" => NodeField::Paddingright(Slot::Value(*value)),
                "paddingBottom" => NodeField::Paddingbottom(Slot::Value(*value)),
                "paddingLeft" => NodeField::Paddingleft(Slot::Value(*value)),
                "itemSpacing" => NodeField::Itemspacing(Slot::Value(*value)),
                "counterAxisSpacing" => NodeField::Counteraxisspacing(Slot::Value(*value)),
                _ => NodeField::Itemspacing(Slot::Value(*value)),
            })
            .collect(),
    )
}

// --- Line ends (`line/end.ts`) ---------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LineEndDrag;

fn line_end_points(node: &SceneNode) -> [(f64, f64); 2] {
    if n(&node.height) == 0.0 {
        [(0.0, 0.0), (n(&node.width), 0.0)]
    } else {
        [(0.0, 0.0), (0.0, n(&node.height))]
    }
}

/// `lineEndAt(editor, cx, cy)`.
pub fn line_end_at(editor: &Editor, g: &Graph, cx: f64, cy: f64) -> Option<(JsString, bool)> {
    if editor.state.selected_ids.len() != 1 {
        return None;
    }
    let id = editor.state.selected_ids[0].clone();
    let node = g.node(&id)?;
    if truthy(&node.locked) || !is_line_like(node) || !layer_rotates_node(node) {
        return None;
    }
    let reach = handles::TRANSFORM_RESIZE_REACH / editor.view.place.zoom;
    let world = g.world_matrix_of(node);
    let [start_local, end_local] = line_end_points(node);
    let start = map_point(&world, start_local.0, start_local.1);
    let end = map_point(&world, end_local.0, end_local.1);
    let to_start = js_hypot(start.0 - cx, start.1 - cy);
    let to_end = js_hypot(end.0 - cx, end.1 - cy);
    if to_start.min(to_end) > reach {
        return None;
    }
    Some((id, to_end <= to_start))
}

// --- Sticky notes scale (`sticky/scale.ts`) --------------------------------------------------

#[derive(Debug, Clone)]
pub struct StickyScaleDrag {
    pub mode_wide: bool,
    pub handle: Handle,
    pub start_x: f64,
    pub start_y: f64,
    pub node_id: JsString,
    pub orig_rect: Rect,
    pub originals: Vec<(JsString, SceneNode)>,
    pub scale: f64,
    pub position: (f64, f64),
    pub wide: bool,
}

pub fn scales_by_handles(node: &SceneNode) -> bool {
    kind_of(node) == "STICKY" && !truthy(&node.locked)
}

fn subtree(g: &Graph, root: &SceneNode) -> Vec<(JsString, SceneNode)> {
    fn visit(g: &Graph, node: &SceneNode, out: &mut Vec<(JsString, SceneNode)>) {
        let id = node.id.value().cloned().unwrap_or_default();
        out.push((id.clone(), node.clone()));
        for child_id in g.get_children(&id) {
            if let Some(child) = g.node(&child_id) {
                visit(g, child, out);
            }
        }
    }
    let mut out = Vec::new();
    visit(g, root, &mut out);
    out
}

fn sticky_author_font_size(g: &Graph, id: &JsString) -> Option<f64> {
    let (_, author) = g.sticky_sublayers(id)?;
    g.node(&author).map(|node| n(&node.font_size))
}

fn is_wide_sticky(g: &Graph, node: &SceneNode) -> bool {
    let id = node.id.value().cloned().unwrap_or_default();
    let scale = sticky_scale(sticky_author_font_size(g, &id));
    n(&node.width) > ((STICKY_SIZE + STICKY_WIDE_WIDTH) / 2.0) * scale
}

fn handle_from_name(name: &str) -> Option<Handle> {
    Some(match name {
        "nw" => Handle::Nw,
        "n" => Handle::N,
        "ne" => Handle::Ne,
        "e" => Handle::E,
        "se" => Handle::Se,
        "s" => Handle::S,
        "sw" => Handle::Sw,
        "w" => Handle::W,
        _ => return None,
    })
}

fn restore_sticky_scale(g: &mut Graph, drag: &StickyScaleDrag) -> R<()> {
    for (id, original) in &drag.originals {
        let root = *id == drag.node_id;
        let mut patch = scale_node_changes(original, 1.0, !root).map_err(|e| e.to_string())?;
        if root {
            set_field(&mut patch.0, NodeField::X(Slot::Value(n(&original.x))));
            set_field(&mut patch.0, NodeField::Y(Slot::Value(n(&original.y))));
        }
        set_field(
            &mut patch.0,
            NodeField::Width(Slot::Value(n(&original.width))),
        );
        g.update_node_preview(id, patch)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn apply_sticky_wide(
    editor: &mut Editor,
    g: &mut Graph,
    drag: &mut StickyScaleDrag,
    cx: f64,
) -> R<()> {
    let orig = drag.orig_rect;
    let author = sticky_author_font_size(g, &drag.node_id);
    let scale = sticky_scale(author);
    let dragged = orig.width
        + if drag.handle == Handle::E {
            cx - drag.start_x
        } else {
            drag.start_x - cx
        };
    let square = sticky_width(scale, false);
    let wide_width = sticky_width(scale, true);
    drag.wide = (dragged - wide_width).abs() < (dragged - square).abs();
    let width = if drag.wide { wide_width } else { square };
    let x = if drag.handle == Handle::W {
        orig.x + orig.width - width
    } else {
        orig.x
    };
    g.update_node_preview(
        &drag.node_id,
        NodePatch(vec![
            NodeField::X(Slot::Value(x)),
            NodeField::Width(Slot::Value(width)),
        ]),
    )
    .map_err(|e| e.to_string())?;
    for (id, original) in &drag.originals {
        if *id != drag.node_id {
            g.update_node_preview(
                id,
                NodePatch(vec![NodeField::Width(Slot::Value(
                    n(&original.width) + width - orig.width,
                ))]),
            )
            .map_err(|e| e.to_string())?;
        }
    }
    editor.request_repaint();
    Ok(())
}

fn apply_sticky_scale(
    editor: &mut Editor,
    g: &mut Graph,
    drag: &mut StickyScaleDrag,
    cx: f64,
    cy: f64,
) -> R<()> {
    if drag.mode_wide {
        return apply_sticky_wide(editor, g, drag, cx);
    }
    let orig = drag.orig_rect;
    let rect = calculate_resize_rect(
        drag.handle,
        orig,
        cx - drag.start_x,
        cy - drag.start_y,
        Some(orig.width / orig.height),
    );
    drag.scale = (rect.width / orig.width).max(MIN_STICKY_SCALE);
    drag.position = (rect.x, rect.y);
    for (id, original) in &drag.originals {
        let root = *id == drag.node_id;
        let mut patch =
            scale_node_changes(original, drag.scale, !root).map_err(|e| e.to_string())?;
        if root {
            set_field(&mut patch.0, NodeField::X(Slot::Value(drag.position.0)));
            set_field(&mut patch.0, NodeField::Y(Slot::Value(drag.position.1)));
        }
        g.update_node_preview(id, patch)
            .map_err(|e| e.to_string())?;
    }
    editor.request_repaint();
    Ok(())
}

// --- The handle drag union and its press chain -----------------------------------------------

#[derive(Debug, Clone)]
pub enum Handled {
    Shape(Box<ShapeHandleDrag>),
    AutoLayout(Box<AutoLayoutDrag>),
    LineEnd(Box<LineEndDrag>),
    Sticky(Box<StickyScaleDrag>),
}

impl Handled {
    pub fn kind(&self) -> &'static str {
        match self {
            Handled::Shape(_) => "shape-handle",
            Handled::AutoLayout(_) => "auto-layout",
            Handled::LineEnd(_) => "line-end",
            Handled::Sticky(_) => "sticky-scale",
        }
    }

    pub fn is_escapable(&self) -> bool {
        matches!(self, Handled::LineEnd(_))
    }
}

fn editor_accepts_handles(editor: &Editor) -> bool {
    editor.view.active_tool == "SELECT"
        && !editor.view.host.read_only
        && editor.e6.editing_text_id.is_none()
        && editor.pen_shape().is_none()
}

/// `tryStartHandleDrag` (`select.ts:85`), for the handle kinds the gesture owns.
pub fn try_start(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
) -> R<Option<Handled>> {
    if !editor_accepts_handles(editor) {
        return Ok(None);
    }
    if let Some(drag) = try_start_shape(gesture, editor, g, p)? {
        return Ok(Some(Handled::Shape(Box::new(drag))));
    }
    if let Some(drag) = try_start_auto_layout(editor, g, p)? {
        return Ok(Some(Handled::AutoLayout(Box::new(drag))));
    }
    if let Some((id, moving_end)) = line_end_at(editor, g, p.cx, p.cy) {
        editor.line_end_begin(g, &id, moving_end, p.cx, p.cy)?;
        return Ok(Some(Handled::LineEnd(Box::new(LineEndDrag))));
    }
    if let Some(drag) = try_start_sticky(editor, g, p)? {
        return Ok(Some(Handled::Sticky(Box::new(drag))));
    }
    Ok(None)
}

fn try_start_shape(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
) -> R<Option<ShapeHandleDrag>> {
    if editor.state.selected_ids.len() != 1 {
        return Ok(None);
    }
    let id = editor.state.selected_ids[0].clone();
    let id_string = String::from_utf16_lossy(&id.0);
    let viewport = viewport_of(editor);
    let Some(hover) =
        handles::resolve_shape_handle_hover(g, &id_string, p.sx, p.sy, p.alt, viewport)?
    else {
        return Ok(None);
    };
    let Some(handle) = hover.handle else {
        return Ok(None);
    };
    let Some(start) = g.node(&id).cloned() else {
        return Ok(None);
    };
    let offset = grab_offset(g, &start, handle, (p.sx, p.sy), viewport);
    editor.begin_node_preview(g, JsString::from(shape_undo_label(handle)))?;
    gesture.shape_handle_hover = Some(hover.clone());
    Ok(Some(ShapeHandleDrag {
        node_id: id,
        handle,
        single: hover.single,
        hover,
        offset,
        start_x: p.sx,
        start_y: p.sy,
        moved: false,
    }))
}

fn try_start_auto_layout(
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
) -> R<Option<AutoLayoutDrag>> {
    if editor.state.selected_ids.len() != 1 {
        return Ok(None);
    }
    let id = editor.state.selected_ids[0].clone();
    let Some(node) = g.node(&id).cloned() else {
        return Ok(None);
    };
    if is_generated_frame(&node) {
        return Ok(None);
    }
    let mode = crate::world::layout_mode(&node);
    if mode != "HORIZONTAL" && mode != "VERTICAL" {
        return Ok(None);
    }
    let id_string = String::from_utf16_lossy(&id.0);
    let Some(layout) = measure_auto_layout_handles(g, &id_string)? else {
        return Ok(None);
    };
    if !layout.editable {
        return Ok(None);
    }
    let abs = g.get_absolute_position(&id);
    let local_x = p.cx - abs.0;
    let local_y = p.cy - abs.1;
    let Some(hit) = hit_auto_layout_handle(Some(&layout), local_x, local_y) else {
        return Ok(None);
    };
    editor.begin_node_preview(g, JsString::from("Adjust auto layout"))?;
    editor.set_auto_layout_hover(Some(drag_hover(&id_string, hit)));
    Ok(Some(AutoLayoutDrag {
        node_id: JsString::from(id_string.as_str()),
        layout,
        hit,
        start_x: p.sx,
        start_y: p.sy,
        moved: false,
    }))
}

fn try_start_sticky(editor: &Editor, g: &Graph, p: &Pointer) -> R<Option<StickyScaleDrag>> {
    if editor.state.selected_ids.len() != 1 {
        return Ok(None);
    }
    let id = editor.state.selected_ids[0].clone();
    let Some(node) = g.node(&id).cloned() else {
        return Ok(None);
    };
    if !scales_by_handles(&node) {
        return Ok(None);
    }
    let zoom = editor.view.place.zoom;
    let local = invert(&g.world_matrix_of(&node)).map(|inverse| map_point(&inverse, p.cx, p.cy));
    let Some(local) = local else {
        return Ok(None);
    };
    let rect = handles::Rect {
        x: 0.0,
        y: 0.0,
        width: n(&node.width),
        height: n(&node.height),
    };
    let Some(TransformZone::Resize(name)) = transform_zone_at(local, rect, zoom) else {
        return Ok(None);
    };
    let Some(handle) = handle_from_name(name) else {
        return Ok(None);
    };
    let wide = is_wide_sticky(g, &node);
    let originals = subtree(g, &node);
    Ok(Some(StickyScaleDrag {
        mode_wide: matches!(handle, Handle::E | Handle::W),
        handle,
        start_x: p.cx,
        start_y: p.cy,
        node_id: id,
        orig_rect: Rect {
            x: n(&node.x),
            y: n(&node.y),
            width: n(&node.width),
            height: n(&node.height),
        },
        originals,
        scale: 1.0,
        position: (n(&node.x), n(&node.y)),
        wide,
    }))
}

/// `moveDrag` for the handle drags this module owns.
pub fn update(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    handled: &mut Handled,
    p: &Pointer,
) -> R<()> {
    match handled {
        Handled::Shape(drag) => {
            if !drag.moved {
                drag.moved = is_past_pointer_drag_threshold(
                    drag.start_x,
                    drag.start_y,
                    p.sx,
                    p.sy,
                    HANDLE_DRAG_THRESHOLD_PX,
                );
            }
            if !drag.moved {
                return Ok(());
            }
            let Some(node) = g.node(&drag.node_id).cloned() else {
                return Ok(());
            };
            let viewport = viewport_of(editor);
            let Some(local) = screen_to_local(g, &node, (p.sx, p.sy), viewport) else {
                return Ok(());
            };
            let target = (local.0 + drag.offset.0, local.1 + drag.offset.1);
            let patch = shape_handle_changes(&node, drag.handle, target, drag.single, p.shift);
            editor.preview_update(g, &drag.node_id, patch)?;
            let mut hover = drag.hover.clone();
            hover.pointer = (p.sx, p.sy);
            gesture.shape_handle_hover = Some(hover);
            Ok(())
        }
        Handled::AutoLayout(drag) => {
            if !drag.moved {
                drag.moved = is_past_pointer_drag_threshold(
                    drag.start_x,
                    drag.start_y,
                    p.sx,
                    p.sy,
                    HANDLE_DRAG_THRESHOLD_PX,
                );
            }
            if !drag.moved {
                return Ok(());
            }
            if g.node(&drag.node_id).is_none() {
                return Ok(());
            }
            let (_, changes) = auto_layout_drag_changes(
                &drag.layout,
                drag.hit,
                DragInput {
                    dx: p.sx - drag.start_x,
                    dy: p.sy - drag.start_y,
                    zoom: editor.view.place.zoom,
                    alt: p.alt,
                    shift: p.shift,
                    big_nudge: None,
                },
            );
            editor.preview_update(g, &drag.node_id, auto_layout_changes_patch(&changes))?;
            let node_id = String::from_utf16_lossy(&drag.node_id.0);
            editor.set_auto_layout_hover(Some(drag_hover(&node_id, drag.hit)));
            Ok(())
        }
        Handled::LineEnd(_) => editor.line_end_drag(g, p.cx, p.cy, p.shift, p.alt),
        Handled::Sticky(drag) => apply_sticky_scale(editor, g, drag, p.cx, p.cy),
    }
}

pub fn commit(
    _gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    handled: &Handled,
) -> R<()> {
    match handled {
        Handled::Shape(_) | Handled::AutoLayout(_) => editor.commit_preview(g),
        Handled::LineEnd(_) => editor.line_end_commit(g),
        Handled::Sticky(drag) => {
            restore_sticky_scale(g, drag)?;
            if drag.mode_wide {
                editor.set_sticky_wide(g, &drag.node_id, drag.wide, drag.handle == Handle::W)?;
            } else if drag.scale != 1.0 {
                editor.scale_sticky_note(
                    g,
                    &drag.node_id,
                    drag.scale,
                    drag.position.0,
                    drag.position.1,
                )?;
            }
            editor.request_render();
            Ok(())
        }
    }
}

pub fn cancel(
    _gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    handled: &Handled,
) -> R<()> {
    match handled {
        Handled::Shape(_) | Handled::AutoLayout(_) => editor.cancel_preview(g),
        Handled::LineEnd(_) => editor.line_end_cancel(g),
        Handled::Sticky(drag) => {
            restore_sticky_scale(g, drag)?;
            editor.request_render();
            Ok(())
        }
    }
}
