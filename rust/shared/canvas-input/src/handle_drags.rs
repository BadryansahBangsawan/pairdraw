//! The canvas handle drags that are not a resize or rotation (`shape-handles.ts`,
//! `auto-layout/drag.ts`, `line/end.ts`, `sticky/scale.ts`), the auto layout value popover
//! (`canvas/auto-layout/value-edit.ts`), and the cursor over them (`select/hover.ts`).

use crate::edit_handles::{self, GradientHit, ImageCropHit, Vec2};
use core_editor::canvas_input::{Handle, Pointer, Rect, calculate_resize_rect};
use core_editor::e5::connector_line::LinePart;
use core_editor::e5::connectors::AttachModifiers;
use core_editor::e5::gradient_edit::{self, PaintList};
use core_editor::view::AutoLayoutHover as ViewHover;
use core_editor::{Editor, R};
use scene_graph::scene::Graph;
use scene_graph::scene::scaling::scale_node_changes;
use scene_graph::scene::sticky::{STICKY_SIZE, STICKY_WIDE_WIDTH, sticky_scale, sticky_width};
use scene_graph::types::{
    ArcData as SceneArcData, Field, Fill, GradientStop, JsString, NodeField, NodePatch, SceneNode,
    Slot, Stroke,
};

use crate::auto_layout::{
    AutoLayoutHover, DragInput, HandleHit, HandleLayout, auto_layout_drag_changes,
    auto_layout_value_field, hit_auto_layout_handle, measure_auto_layout_handles,
    resolve_auto_layout_hover,
};
use crate::drag_threshold::is_past_pointer_drag_threshold;
use crate::gesture::{Gesture, is_line_like, layer_rotates_node};
use crate::handles::{
    self, HandleKind, ShapeHandleHover, TransformZone, Viewport, arc_at_point, build_resize_cursor,
    corner_radius_at_point, corner_radius_changes, move_cursor, point_count_at_point,
    screen_to_local, shape_handle_layout, star_ratio_at_point, transform_zone_at,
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
pub struct GradientDrag {
    pub node_id: JsString,
    pub paint: PaintList,
    pub paint_index: usize,
    pub kind: &'static str,
    pub original_fill: Option<Fill>,
    pub original_stroke: Option<Stroke>,
    pub hit: GradientHit,
    pub original_stop: f64,
}

#[derive(Debug, Clone)]
pub struct ImageCropDrag {
    pub node_id: JsString,
    pub node: SceneNode,
    pub fill: Fill,
    pub index: usize,
    pub image: (f64, f64),
    pub transform: [f64; 6],
    pub croppable: bool,
    pub hit: ImageCropHit,
    pub start: (f64, f64),
}

#[derive(Debug, Clone)]
pub struct ConnectorEndDrag {
    pub connector_id: JsString,
    pub end: bool,
}

#[derive(Debug, Clone)]
pub struct ConnectorLineDrag {
    pub connector_id: JsString,
}

#[derive(Debug, Clone)]
pub enum Handled {
    Shape(Box<ShapeHandleDrag>),
    AutoLayout(Box<AutoLayoutDrag>),
    LineEnd(Box<LineEndDrag>),
    Sticky(Box<StickyScaleDrag>),
    Gradient(Box<GradientDrag>),
    ImageCrop(Box<ImageCropDrag>),
    ConnectorEnd(Box<ConnectorEndDrag>),
    ConnectorLine(Box<ConnectorLineDrag>),
}

impl Handled {
    pub fn kind(&self) -> &'static str {
        match self {
            Handled::Shape(_) => "shape-handle",
            Handled::AutoLayout(_) => "auto-layout",
            Handled::LineEnd(_) => "line-end",
            Handled::Sticky(_) => "sticky-scale",
            Handled::Gradient(_) => "gradient",
            Handled::ImageCrop(_) => "image-crop",
            Handled::ConnectorEnd(_) => "connector-end",
            Handled::ConnectorLine(_) => "connector-line",
        }
    }

    pub fn is_escapable(&self) -> bool {
        matches!(
            self,
            Handled::LineEnd(_)
                | Handled::Gradient(_)
                | Handled::ImageCrop(_)
                | Handled::ConnectorEnd(_)
                | Handled::ConnectorLine(_)
        )
    }
}

fn editor_accepts_handles(editor: &Editor) -> bool {
    editor.view.active_tool == "SELECT"
        && !editor.view.host.read_only
        && editor.e6.editing_text_id.is_none()
        && editor.pen_shape().is_none()
}

/// Whether an image edit state points at a live editable image.
pub fn edited_image_live(editor: &Editor, g: &Graph) -> bool {
    let image_state = editor.image_edit_state();
    edit_handles::edited_image(g, image_state.as_ref()).is_some()
}

/// An open gradient or image edit takes the selection's handles out of play.
pub fn handles_suppressed(editor: &Editor, g: &Graph) -> bool {
    let image_state = editor.image_edit_state();
    gradient_edit::edited_gradient(g, editor.gradient_edit_state()).is_some()
        || edit_handles::edited_image(g, image_state.as_ref()).is_some()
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
    if let Some(drag) = try_start_gradient(gesture, editor, g, p)? {
        return Ok(Some(Handled::Gradient(Box::new(drag))));
    }
    if gradient_edit::edited_gradient(g, editor.gradient_edit_state()).is_some() {
        return Ok(None);
    }
    if let Some(drag) = try_start_image_crop(gesture, editor, g, p)? {
        return Ok(Some(Handled::ImageCrop(Box::new(drag))));
    }
    let image_state = editor.image_edit_state();
    if edit_handles::edited_image(g, image_state.as_ref()).is_some() {
        return Ok(None);
    }
    if let Some(drag) = try_start_shape(gesture, editor, g, p)? {
        return Ok(Some(Handled::Shape(Box::new(drag))));
    }
    if let Some(drag) = try_start_auto_layout(editor, g, p)? {
        return Ok(Some(Handled::AutoLayout(Box::new(drag))));
    }
    if let Some(drag) = try_start_connector_end(gesture, editor, g, p) {
        return Ok(Some(Handled::ConnectorEnd(Box::new(drag))));
    }
    if let Some(drag) = try_start_connector_line(gesture, editor, g, p)? {
        return Ok(Some(Handled::ConnectorLine(Box::new(drag))));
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

fn gradient_paint_patch(
    node: &SceneNode,
    drag: &GradientDrag,
    transform: Option<[f64; 6]>,
    stops: Option<Vec<GradientStop>>,
) -> NodePatch {
    let to_matrix = |t: [f64; 6]| scene_graph::types::Matrix {
        m00: t[0],
        m01: t[1],
        m02: t[2],
        m10: t[3],
        m11: t[4],
        m12: t[5],
    };
    match drag.paint {
        PaintList::Fills => {
            let mut fills = node.fills.value().cloned().unwrap_or_default();
            let Some(mut fill) = drag.original_fill.clone() else {
                return NodePatch::default();
            };
            if let Some(t) = transform {
                fill.gradient_transform = Field::Value(to_matrix(t));
            }
            if let Some(stops) = stops {
                fill.gradient_stops = Field::Value(stops);
            }
            if let Some(slot) = fills.get_mut(drag.paint_index) {
                *slot = fill;
            }
            NodePatch(vec![NodeField::Fills(Slot::Value(fills))])
        }
        PaintList::Strokes => {
            let mut strokes = node.strokes.value().cloned().unwrap_or_default();
            let Some(mut stroke) = drag.original_stroke.clone() else {
                return NodePatch::default();
            };
            if let Some(t) = transform {
                stroke.gradient_transform = Field::Value(to_matrix(t));
            }
            if let Some(stops) = stops {
                stroke.gradient_stops = Field::Value(stops);
            }
            if let Some(slot) = strokes.get_mut(drag.paint_index) {
                *slot = stroke;
            }
            NodePatch(vec![NodeField::Strokes(Slot::Value(strokes))])
        }
    }
}

fn try_start_gradient(
    _gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
) -> R<Option<GradientDrag>> {
    let Some(edit) = editor.gradient_edit_state().cloned() else {
        return Ok(None);
    };
    let Some(edited) = gradient_edit::edited_gradient(g, Some(&edit)) else {
        return Ok(None);
    };
    let viewport = viewport_of(editor);
    let tuple = (viewport.pan_x, viewport.pan_y, viewport.zoom);
    let Some(layout) = edit_handles::edited_gradient_layout(g, Some(&edit), tuple, None) else {
        return Ok(None);
    };
    let Some(found) = edit_handles::hit_test_gradient_handles(&layout, Vec2 { x: p.sx, y: p.sy })
    else {
        return Ok(None);
    };
    let paint_index = if edit.index.fract() == 0.0 && edit.index >= 0.0 {
        edit.index as usize
    } else {
        return Ok(None);
    };
    let node: SceneNode = edited.node.clone();
    let edited_kind = edited.kind;
    let (original_fill, original_stroke) = match edit.paint {
        PaintList::Fills => {
            let Some(fill) = node.fills.value().and_then(|f| f.get(paint_index)).cloned() else {
                return Ok(None);
            };
            (Some(fill), None)
        }
        PaintList::Strokes => {
            let Some(stroke) = node
                .strokes
                .value()
                .and_then(|s| s.get(paint_index))
                .cloned()
            else {
                return Ok(None);
            };
            (None, Some(stroke))
        }
    };
    let original_stop = edit.stop;
    if let GradientHit::Stop(index) = found {
        editor.set_gradient_edit_stop(index as f64);
    }
    editor.begin_node_preview(g, JsString::from("Edit gradient"))?;
    Ok(Some(GradientDrag {
        node_id: node.id.value().cloned().unwrap_or_default(),
        paint: edit.paint,
        paint_index,
        kind: edited_kind,
        original_fill,
        original_stroke,
        hit: found,
        original_stop,
    }))
}

fn try_start_image_crop(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
) -> R<Option<ImageCropDrag>> {
    let _gesture = gesture;
    let Some((node_id, index)) = editor.image_edit_state() else {
        return Ok(None);
    };
    let live = {
        let Some(edited) = edit_handles::edited_image(g, Some(&(node_id.clone(), index))) else {
            return Ok(None);
        };
        (
            edited.node.clone(),
            edited.fill.clone(),
            edited.image,
            edited.transform,
            edited.croppable,
        )
    };
    let viewport = viewport_of(editor);
    let tuple = (viewport.pan_x, viewport.pan_y, viewport.zoom);
    let layout = edit_handles::edited_image_layout(g, Some(&(node_id.clone(), index)), tuple, None);
    let hit = layout
        .and_then(|layout| edit_handles::hit_test_image_crop(&layout, Vec2 { x: p.sx, y: p.sy }));
    let Some(hit) = hit else {
        editor.end_image_edit();
        return Ok(None);
    };
    if !editor.can_edit_image(g, &node_id, Some(index as f64)) {
        editor.end_image_edit();
        return Ok(None);
    }
    let (node, fill, image, transform, croppable) = live;
    let Some(start) = screen_to_local(g, &node, (p.sx, p.sy), viewport) else {
        return Ok(None);
    };
    let label = match hit {
        ImageCropHit::Crop(_) => "Crop image",
        _ => "Reframe image",
    };
    editor.begin_node_preview(g, JsString::from(label))?;
    Ok(Some(ImageCropDrag {
        node_id,
        node,
        fill,
        index,
        image,
        transform,
        croppable,
        hit,
        start,
    }))
}

fn try_start_connector_end(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
) -> Option<ConnectorEndDrag> {
    if editor.state.selected_ids.len() != 1 {
        return None;
    }
    let id = editor.state.selected_ids[0].clone();
    let connector = g.node(&id)?.clone();
    if crate::world::kind_of(&connector) != "CONNECTOR"
        || connector.locked.value().copied().unwrap_or(false)
    {
        return None;
    }
    let viewport = viewport_of(editor);
    let tuple = (viewport.pan_x, viewport.pan_y, viewport.zoom);
    let preview = gesture
        .canvas
        .rotation_preview
        .as_ref()
        .map(|(node, angle)| (node, *angle));
    let (start, end) = edit_handles::connector_screen_ends(g, &connector, tuple, preview)?;
    let near = |point: Vec2| js_hypot(point.x - p.sx, point.y - p.sy) <= 8.0;
    let moving_end = if near(end) {
        true
    } else if near(start) {
        false
    } else {
        return None;
    };
    editor.connector_endpoint_begin(g, &id, moving_end).ok()?;
    gesture.sync_connector_target(editor);
    Some(ConnectorEndDrag {
        connector_id: id,
        end: moving_end,
    })
}

#[derive(Clone, Debug)]
struct ConnectorLineHit {
    part: LinePart,
    vertical: bool,
}

fn connector_line_at(
    gesture: &Gesture,
    editor: &Editor,
    g: &Graph,
    sx: f64,
    sy: f64,
) -> Option<(JsString, ConnectorLineHit)> {
    if editor.state.selected_ids.len() != 1 {
        return None;
    }
    let id = editor.state.selected_ids[0].clone();
    let connector = g.node(&id)?;
    if crate::world::kind_of(connector) != "CONNECTOR"
        || connector.locked.value().copied().unwrap_or(false)
    {
        return None;
    }
    let viewport = viewport_of(editor);
    let tuple = (viewport.pan_x, viewport.pan_y, viewport.zoom);
    let preview = gesture
        .canvas
        .rotation_preview
        .as_ref()
        .map(|(node, angle)| (node, *angle));
    if let Some((x, y, w, h)) = edit_handles::connector_screen_label(g, connector, tuple, preview)
        && sx >= x
        && sx <= x + w
        && sy >= y
        && sy <= y + h
    {
        return Some((
            id,
            ConnectorLineHit {
                part: LinePart::Label,
                vertical: false,
            },
        ));
    }
    let handles = edit_handles::connector_route_handles(g, connector, tuple, preview);
    let mut found: Option<ConnectorLineHit> = None;
    for handle in handles {
        let hit = match handle {
            edit_handles::ConnectorRouteHandle::Curve { at } => {
                if js_hypot(sx - at.x, sy - at.y) <= 8.0 {
                    Some(ConnectorLineHit {
                        part: LinePart::Curve,
                        vertical: false,
                    })
                } else {
                    None
                }
            }
            edit_handles::ConnectorRouteHandle::Segment {
                index,
                at,
                vertical,
                length,
            } => {
                let dx = (sx - at.x).abs();
                let dy = (sy - at.y).abs();
                let along = 20.0_f64.min(length) / 2.0 + 3.0;
                let across = 6.0 / 2.0 + 3.0;
                if if vertical {
                    dx <= across && dy <= along
                } else {
                    dx <= along && dy <= across
                } {
                    Some(ConnectorLineHit {
                        part: LinePart::Segment(index as f64),
                        vertical,
                    })
                } else {
                    None
                }
            }
        };
        if hit.is_some() {
            found = hit;
            break;
        }
    }
    found.map(|hit| (id, hit))
}

fn try_start_connector_line(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
) -> R<Option<ConnectorLineDrag>> {
    let Some((id, hit)) = connector_line_at(gesture, editor, g, p.sx, p.sy) else {
        return Ok(None);
    };
    editor.connector_line_begin(g, &id, hit.part, p.cx, p.cy)?;
    Ok(Some(ConnectorLineDrag { connector_id: id }))
}

pub fn refresh_connector_routing(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    connector_id: &JsString,
) -> R<()> {
    let _ = gesture;
    apply_connector_routing(editor, g, connector_id, true, true)
}

/// `carryFreeEnds` for a connector preview-moved by x/y: its free ends follow where the line
/// now draws. Attached ends follow their layers.
pub fn carry_free_connector(g: &mut Graph, id: &JsString) -> R<()> {
    let Some(node) = g.node(id).cloned() else {
        return Ok(());
    };
    if crate::world::kind_of(&node) != "CONNECTOR" {
        return Ok(());
    }
    let Some((start, end)) = g.connector_route_ends(&node) else {
        return Ok(());
    };
    let free = |endpoint: Option<&scene_graph::types::ConnectorEndpoint>,
                at: scene_graph::scene::connectors::Pt| {
        match endpoint {
            Some(e) if e.node_id.is_none() => Some(scene_graph::types::ConnectorEndpoint {
                magnet: scene_graph::types::ConnectorMagnet::None,
                node_id: None,
                position: scene_graph::types::Vector { x: at.x, y: at.y },
            }),
            other => other.cloned(),
        }
    };
    let before_start = node.connector_start.value().and_then(Option::as_ref);
    let before_end = node.connector_end.value().and_then(Option::as_ref);
    let after_start = free(before_start, start);
    let after_end = free(before_end, end);
    if after_start.as_ref() == before_start && after_end.as_ref() == before_end {
        return Ok(());
    }
    let mut fields = Vec::new();
    if after_start.as_ref() != before_start {
        fields.push(NodeField::Connectorstart(Slot::Value(after_start)));
    }
    if after_end.as_ref() != before_end {
        fields.push(NodeField::Connectorend(Slot::Value(after_end)));
    }
    if fields.is_empty() {
        return Ok(());
    }
    g.update_node_preview(id, NodePatch(fields))
        .map_err(|e| e.to_string())
}

/// The cursor over a selected connector's line handles (`connectorLineCursor`).
pub fn connector_line_cursor(
    gesture: &Gesture,
    editor: &Editor,
    g: &Graph,
    cx: f64,
    cy: f64,
) -> Option<String> {
    let zoom = editor.view.place.zoom;
    let sx = cx * zoom + editor.view.place.pan_x;
    let sy = cy * zoom + editor.view.place.pan_y;
    let (_, hit) = connector_line_at(gesture, editor, g, sx, sy)?;
    if matches!(hit.part, LinePart::Label) {
        return None;
    }
    if matches!(hit.part, LinePart::Curve) {
        return Some(move_cursor());
    }
    Some(build_resize_cursor(if hit.vertical { 0.0 } else { 90.0 }))
}

/// The cursor over an edited image (`imageCropCursor`).
pub fn image_crop_cursor(editor: &Editor, g: &Graph, sx: f64, sy: f64) -> Option<String> {
    let state = editor.image_edit_state()?;
    let viewport = viewport_of(editor);
    let layout = edit_handles::edited_image_layout(
        g,
        Some(&state),
        (viewport.pan_x, viewport.pan_y, viewport.zoom),
        None,
    )?;
    let hit = edit_handles::hit_test_image_crop(&layout, Vec2 { x: sx, y: sy })?;
    let Some(direction) = edit_handles::image_crop_hit_direction(&layout, &hit) else {
        return Some(move_cursor());
    };
    let angle =
        ferrigura_jsmath::node::atan2(direction.y, direction.x) * 180.0 / std::f64::consts::PI;
    Some(build_resize_cursor(angle))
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

fn apply_connector_routing(
    editor: &mut Editor,
    g: &mut Graph,
    connector_id: &JsString,
    keep_box: bool,
    preview: bool,
) -> R<()> {
    let Some(writes) = edit_handles::connector_layout_writes(g, connector_id, keep_box, !preview)
    else {
        return Ok(());
    };
    for (id, patch) in writes {
        let Some(node) = g.node(&id).cloned() else {
            continue;
        };
        let differing: Vec<NodeField> = patch
            .0
            .into_iter()
            .filter(|change| {
                let name = change.name();
                let current = scene_graph::scene::fields::get(&node, name)
                    .or_else(|| scene_graph::scene::fields::undefined_field(name));
                !current.as_ref().is_some_and(|c| c == change)
            })
            .collect();
        if differing.is_empty() {
            continue;
        }
        let patch = NodePatch(differing);
        if preview {
            // The routing pass writes previews through the graph, not through the node
            // preview, so derived changes stay out of the captured undo delta.
            let _ = editor;
            g.with_layout_mutations(|g| g.update_node_preview(&id, patch.clone()))?;
        } else {
            g.with_layout_mutations(|g| editor.update_node(g, &id, &patch))?;
        }
    }
    Ok(())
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
        Handled::Gradient(drag) => gradient_drag_update(editor, g, drag, p),
        Handled::ImageCrop(drag) => image_crop_drag_update(editor, g, drag, p),
        Handled::ConnectorEnd(drag) => {
            editor.connector_endpoint_drag(
                g,
                p.cx,
                p.cy,
                AttachModifiers {
                    pin: p.meta || p.ctrl,
                    centre: p.shift,
                },
            )?;
            gesture.sync_connector_target(editor);
            apply_connector_routing(editor, g, &drag.connector_id, true, true)
        }
        Handled::ConnectorLine(drag) => {
            editor.connector_line_drag(g, p.cx, p.cy)?;
            apply_connector_routing(editor, g, &drag.connector_id, true, true)
        }
    }
}

fn gradient_drag_update(
    editor: &mut Editor,
    g: &mut Graph,
    drag: &GradientDrag,
    p: &Pointer,
) -> R<()> {
    let Some(node) = g.node(&drag.node_id).cloned() else {
        return Ok(());
    };
    let viewport = viewport_of(editor);
    let Some(local) = screen_to_local(g, &node, (p.sx, p.sy), viewport) else {
        return Ok(());
    };
    let width = n(&node.width);
    let height = n(&node.height);
    let stops = drag
        .original_fill
        .as_ref()
        .and_then(|f| f.gradient_stops.value().cloned())
        .or_else(|| {
            drag.original_stroke
                .as_ref()
                .and_then(|s| s.gradient_stops.value().cloned())
        })
        .unwrap_or_default();
    let transform = drag
        .original_fill
        .as_ref()
        .and_then(|f| f.gradient_transform.value().cloned())
        .or_else(|| {
            drag.original_stroke
                .as_ref()
                .and_then(|s| s.gradient_transform.value().cloned())
        });
    let Some(t) = transform else {
        return Ok(());
    };
    let t6 = [t.m00, t.m01, t.m02, t.m10, t.m11, t.m12];
    let local = Vec2 {
        x: local.0,
        y: local.1,
    };
    match &drag.hit {
        GradientHit::Handle(handle) => {
            let moved = edit_handles::move_gradient_handle(
                drag.kind, t6, width, height, handle, local, p.shift,
            );
            let patch = gradient_paint_patch(&node, drag, Some(moved), None);
            editor.preview_update(g, &drag.node_id, patch)
        }
        GradientHit::Stop(index) => {
            let position =
                edit_handles::gradient_stop_position(drag.kind, t6, width, height, local);
            let Some(moving) = stops.get(*index).cloned() else {
                return Ok(());
            };
            let mut entries: Vec<(GradientStop, usize)> = stops
                .into_iter()
                .enumerate()
                .map(|(i, stop)| {
                    (
                        if i == *index {
                            GradientStop {
                                position,
                                ..moving.clone()
                            }
                        } else {
                            stop
                        },
                        i,
                    )
                })
                .collect();
            entries.sort_by(|a, b| {
                a.0.position
                    .partial_cmp(&b.0.position)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let new_index = entries.iter().position(|(_, i)| *i == *index).unwrap_or(0);
            let new_stops: Vec<GradientStop> = entries.into_iter().map(|(s, _)| s).collect();
            let patch = gradient_paint_patch(&node, drag, None, Some(new_stops));
            editor.preview_update(g, &drag.node_id, patch)?;
            editor.set_gradient_edit_stop(new_index as f64);
            Ok(())
        }
    }
}

fn image_crop_drag_update(
    editor: &mut Editor,
    g: &mut Graph,
    drag: &ImageCropDrag,
    p: &Pointer,
) -> R<()> {
    let viewport = viewport_of(editor);
    let Some(to) = screen_to_local(g, &drag.node, (p.sx, p.sy), viewport) else {
        return Ok(());
    };
    let edited = edit_handles::EditedImage {
        node: &drag.node,
        fill: &drag.fill,
        index: drag.index,
        image: drag.image,
        transform: drag.transform,
        croppable: drag.croppable,
    };
    let patch = edit_handles::image_edit_changes(
        &edited,
        &drag.hit,
        Vec2 {
            x: drag.start.0,
            y: drag.start.1,
        },
        Vec2 { x: to.0, y: to.1 },
        p.shift,
        p.alt,
    );
    if !patch.0.is_empty() {
        editor.preview_update(g, &drag.node_id, patch)?;
    }
    Ok(())
}

pub fn commit(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    handled: &Handled,
) -> R<()> {
    match handled {
        Handled::Shape(_) | Handled::AutoLayout(_) => editor.commit_preview(g),
        Handled::LineEnd(_) => editor.line_end_commit(g),
        Handled::Gradient(_) | Handled::ImageCrop(_) => editor.commit_preview(g),
        Handled::ConnectorEnd(drag) => {
            editor.connector_endpoint_commit(g)?;
            gesture.sync_connector_target(editor);
            apply_connector_routing(editor, g, &drag.connector_id, false, false)
        }
        Handled::ConnectorLine(drag) => {
            editor.connector_line_commit(g)?;
            apply_connector_routing(editor, g, &drag.connector_id, false, false)
        }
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
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    handled: &Handled,
) -> R<()> {
    match handled {
        Handled::Shape(_) | Handled::AutoLayout(_) => editor.cancel_preview(g),
        Handled::LineEnd(_) => editor.line_end_cancel(g),
        Handled::Gradient(drag) => {
            editor.cancel_preview(g)?;
            editor.set_gradient_edit_stop(drag.original_stop);
            Ok(())
        }
        Handled::ImageCrop(_) => editor.cancel_preview(g),
        Handled::ConnectorEnd(drag) => {
            editor.connector_endpoint_cancel(g)?;
            gesture.sync_connector_target(editor);
            apply_connector_routing(editor, g, &drag.connector_id, true, true)
        }
        Handled::ConnectorLine(drag) => {
            editor.connector_line_cancel(g)?;
            apply_connector_routing(editor, g, &drag.connector_id, true, true)
        }
        Handled::Sticky(drag) => {
            restore_sticky_scale(g, drag)?;
            editor.request_render();
            Ok(())
        }
    }
}
