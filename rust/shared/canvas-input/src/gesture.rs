//! Whole pointer gestures (`useCanvasInput.ts`, `select.ts`, `move/drag.ts`, `duplicate-drag.ts`,
//! `drop-target.ts`, `flow-reorder.ts`) over a `core_editor::Editor` and a `Graph`.
//!
//! The state lives here for the moving drag; presses that start another drag (resize, rotate,
//! marquee, tool draw, pen, pan) stay in `core_editor::canvas_input::CanvasInput` and their
//! events are passed through to it.

use core_editor::canvas_input::{
    CanvasInput, Drag, Handle, LAYER_HIT_PAD, MoveDrag, Pointer, ROTATION_SNAP_DEGREES,
};
use core_editor::e5::connectors::AttachModifiers;
use core_editor::view::{AutoLayoutHover as ViewHover, InsertIndicator};
use core_editor::{Editor, R};
use ferrigura_jsmath::node::atan2 as js_atan2;
use indexmap::IndexMap;
use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::extra::layer_resizes;
use scene_graph::scene::fields::to_patch;
use scene_graph::types::{Field, JsString, NodeField, NodePatch, NodeType, SceneNode, Slot};

use crate::auto_layout::{self, AutoLayoutHover};
use crate::click_count::ClickCounter;
use crate::drag_threshold::{POINTER_DRAG_START_THRESHOLD_PX, is_past_pointer_drag_threshold};
use crate::guide_drags::{self, GuideDrag, GuidePreview, GuideSelection};
use crate::handle_drags::{self, Handled, ValueEdit};
use crate::handles::{
    ShapeHandleHover, TransformZone, build_resize_cursor, build_rotation_cursor, move_cursor,
    resolve_shape_handle_hover, transform_zone_at,
};
use crate::move_snap::{self, Guide, MoveOriginal as SnapOriginal, SnapPrefs};
use crate::moving::{
    FlowDrag, collect_flow_drags, find_move_drop_target, flow_block_bounds, flow_order, flow_slot,
    lock_to_axis, stays_in_auto_layout,
};
use crate::resize_drag::{self, ResizeState};
use crate::scale_drag;
use crate::snap::{js_round, snap_grid_step};
use crate::vector_engine::{self, NodeEditState};
use crate::vector_gesture::{self, Mods, VectorDrag};
use crate::world::{f64_field, kind_of, layout_mode, layout_positioning, visible};

const AUTO_LAYOUT_REORDER_CLICK_SLOP: f64 = 3.0;

/// A moved layer's original place (`MovePlace` from `select/move.ts`).
#[derive(Clone, Debug)]
pub struct Original {
    pub id: JsString,
    pub x: f64,
    pub y: f64,
    pub parent_id: JsString,
    pub index: Option<f64>,
}

/// The moving drag (`DragMove` in `shared/input/types.ts`) with the fields the move commits use.
#[derive(Clone, Debug)]
pub struct MoveState {
    pub start_x: f64,
    pub start_y: f64,
    pub current_x: f64,
    pub current_y: f64,
    pub applied_dx: f64,
    pub applied_dy: f64,
    pub start_screen_x: f64,
    pub start_screen_y: f64,
    pub drag_started: bool,
    pub originals: Vec<Original>,
    pub auto_layout_parent_id: Option<JsString>,
    pub flows: Option<Vec<FlowDrag>>,
    pub duplicated: bool,
    pub duplicated_previous_selection: Vec<JsString>,
    pub click_deselects_id: Option<JsString>,
    pub select_on_click: Option<JsString>,
    pub keep_parents: bool,
    pub ignore_auto_layout: bool,
    pub flow_slots: Option<Vec<f64>>,
    pub broke_from_auto_layout: bool,
    pub absolute_insert_index: Option<f64>,
}

/// A drag selecting text in the edited layer (`DragTextSelect`).
#[derive(Clone, Debug)]
pub struct TextSelectDrag {
    pub start_x: f64,
    pub start_y: f64,
}

/// One keyboard event the selection keys read (the app's `KeyboardEvent` fields, plain).
#[derive(Clone, Debug, Default)]
pub struct KeyChord {
    pub code: String,
    pub key: String,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    pub ctrl: bool,
}

/// A rotation drag taken over so its angles use the JS `Math.atan2` bits.
#[derive(Clone, Debug)]
pub struct RotateState {
    pub node_id: JsString,
    pub center_x: f64,
    pub center_y: f64,
    pub start_angle: f64,
    pub orig_rotation: f64,
    pub rotation_direction: f64,
}

/// The state of the edited text (`TextEditorState` of `editor.ts`).
#[derive(Clone, Debug)]
pub struct TextEditState {
    pub node_id: JsString,
    pub text: Vec<u16>,
    pub cursor: usize,
    pub anchor: Option<usize>,
}

/// What a gesture is doing: a moving drag or a drag the core canvas input owns.
#[derive(Clone, Debug)]
pub enum GestureDrag {
    Move(Box<MoveState>),
    Resize(Box<ResizeState>),
    Rotate(RotateState),
    TextSelect(TextSelectDrag),
    Handled(Box<Handled>),
    Guide(Box<GuideDrag>),
    Vector(Box<VectorDrag>),
    ConnectorDraw(Box<ConnectorDrawDrag>),
}

/// The connector tool's draft drag (`DragConnectorDraw`).
#[derive(Clone, Debug)]
pub struct ConnectorDrawDrag {
    pub start_sx: f64,
    pub start_sy: f64,
    pub x: f64,
    pub y: f64,
    pub moved: bool,
    pub pin: bool,
    pub centre: bool,
}

/// Canvas input of one editor, plus the modifier state the composable tracks.
#[derive(Clone, Debug)]
pub struct Gesture {
    pub canvas: CanvasInput,
    pub drag: Option<GestureDrag>,
    pub cursor: Option<String>,
    pub snapping: SnapPrefs,
    /// Settings › Canvas › Arrow keys: how far Shift moves (`bigNudge`), 10 when unset.
    pub big_nudge: Option<f64>,
    pub alt_held: bool,
    pub meta_held: bool,
    pub control_held: bool,
    pub guide_guides: Vec<Guide>,
    pub last_pointer: Option<Pointer>,
    pub pointer_inside: bool,
    pub shape_handle_hover: Option<ShapeHandleHover>,
    pub click: ClickCounter,
    pub now: f64,
    pub click_count: i32,
    pub selected_before_click_sequence: Vec<JsString>,
    pub text_edit: Option<TextEditState>,
    /// The opacity digits typed so far and when the buffer resets (`actions.ts:168`).
    pub opacity_buffer: String,
    pub opacity_selection_key: Vec<u16>,
    pub opacity_coalesce_key: Option<String>,
    pub opacity_reset_at: Option<f64>,
    pub opacity_key_seq: u64,
    /// When the pending nudge commits (`nudge.ts:54`, 300 ms).
    pub nudge_commit_at: Option<f64>,
    /// The open auto layout padding or gap value popover (`canvas/auto-layout/value-edit.ts`).
    pub value_edit: Option<ValueEdit>,
    pub show_rulers: bool,
    pub guide_hovered: Option<GuideSelection>,
    pub guide_selected: Option<GuideSelection>,
    pub guide_preview: Option<GuidePreview>,
    pub guide_redline: Option<crate::guides::GuideRedline>,
    pub node_edit: Option<NodeEditState>,
    /// The canvas box in screen pixels (`canvasRef` size). Default 800 x 600.
    pub canvas_size: (f64, f64),
    /// `state.connectorTarget`: the layer a connector end would attach to.
    pub connector_target: Option<(JsString, String)>,
}

impl Default for Gesture {
    fn default() -> Self {
        Self {
            canvas: CanvasInput::default(),
            drag: None,
            cursor: None,
            snapping: SnapPrefs::default(),
            big_nudge: None,
            alt_held: false,
            meta_held: false,
            control_held: false,
            guide_guides: Vec::new(),
            last_pointer: None,
            pointer_inside: false,
            shape_handle_hover: None,
            click: ClickCounter::default(),
            now: 0.0,
            click_count: 0,
            selected_before_click_sequence: Vec::new(),
            text_edit: None,
            opacity_buffer: String::new(),
            opacity_selection_key: Vec::new(),
            opacity_coalesce_key: None,
            opacity_reset_at: None,
            opacity_key_seq: 0,
            nudge_commit_at: None,
            value_edit: None,
            show_rulers: false,
            guide_hovered: None,
            guide_selected: None,
            guide_preview: None,
            guide_redline: None,
            node_edit: None,
            canvas_size: (800.0, 600.0),
            connector_target: None,
        }
    }
}

fn is_canvas_tool(tool: &str) -> bool {
    matches!(
        tool,
        "SELECT"
            | "SCALE"
            | "ZOOM"
            | "HAND"
            | "COMMENT"
            | "EYEDROPPER"
            | "PEN"
            | "PENCIL"
            | "TEXT"
            | "CONNECTOR"
            | "STICKY"
            | "FRAME"
            | "SECTION"
            | "SLICE"
            | "RECTANGLE"
            | "ELLIPSE"
            | "LINE"
            | "POLYGON"
            | "STAR"
            | "SHAPE_WITH_TEXT"
    )
}

const PEN_SVG: &str = include_str!("assets/pen.svg");

fn pen_cursor() -> String {
    format!(
        "url(\"data:image/svg+xml,{}\") 4 4, crosshair",
        crate::handles::encode_uri_component(PEN_SVG)
    )
}

fn node_id(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn parent_of(node: &SceneNode) -> Option<JsString> {
    node.parent_id.value().and_then(Option::clone)
}

fn n(field: &Field<f64>) -> f64 {
    f64_field(field)
}

fn truthy_field(field: &Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}

fn locked_in_tree(g: &Graph, id: &JsString) -> bool {
    let mut current = Some(id.clone());
    while let Some(id) = current {
        let Some(node) = g.node(&id) else { break };
        if truthy_field(&node.locked) {
            return true;
        }
        current = parent_of(node);
    }
    false
}

fn index_in_parent(g: &Graph, parent_id: &JsString, id: &JsString) -> Option<f64> {
    g.get_children(parent_id)
        .iter()
        .position(|child| child == id)
        .map(|index| index as f64)
}

/// `autoLayoutMoveTarget(id, editor)` (`select/move.ts:55`).
fn auto_layout_move_target(g: &Graph, id: &JsString) -> JsString {
    let Some(mut current) = g.node(id).cloned() else {
        return id.clone();
    };
    let mut target = current.clone();
    while let Some(parent_id) = parent_of(&current) {
        let Some(parent) = g.node(&parent_id).cloned() else {
            break;
        };
        if kind_of(&current) == "INSTANCE"
            && layout_mode(&parent) != "NONE"
            && layout_positioning(&current) != "ABSOLUTE"
        {
            target = current.clone();
        }
        current = parent;
    }
    node_id(&target)
}

fn generated_frame_owner(g: &Graph, id: &JsString) -> Option<JsString> {
    let node = g.node(id)?;
    let mut parent = parent_of(node);
    while let Some(pid) = parent {
        let node = g.node(&pid)?;
        if matches!(kind_of(node), "STICKY" | "CONNECTOR" | "SHAPE_WITH_TEXT") {
            return Some(pid);
        }
        parent = parent_of(node);
    }
    None
}

pub(crate) fn is_line_like(node: &SceneNode) -> bool {
    (n(&node.width) == 0.0) != (n(&node.height) == 0.0)
}

pub(crate) fn layer_rotates_node(node: &SceneNode) -> bool {
    !matches!(
        node.type_.value().copied(),
        Some(NodeType::Sticky | NodeType::Connector)
    )
}

fn joins_layer(node: &SceneNode) -> bool {
    if kind_of(node) != "CONNECTOR" {
        return false;
    }
    let start = node
        .connector_start
        .value()
        .and_then(|end| end.as_ref())
        .and_then(|end| end.node_id.clone());
    let end = node
        .connector_end
        .value()
        .and_then(|end| end.as_ref())
        .and_then(|end| end.node_id.clone());
    start.is_some() || end.is_some()
}

fn collect_move_originals(editor: &Editor, g: &Graph) -> Vec<Original> {
    let mut originals: IndexMap<JsString, Original> = IndexMap::new();
    for selected_id in &editor.state.selected_ids {
        if locked_in_tree(g, selected_id) {
            continue;
        }
        let id = auto_layout_move_target(g, selected_id);
        let Some(node) = g.node(&id) else { continue };
        let parent_id = parent_of(node).unwrap_or_else(|| editor.state.current_page_id.clone());
        let index = index_in_parent(g, &parent_id, &id);
        originals.insert(
            id.clone(),
            Original {
                id,
                x: n(&node.x),
                y: n(&node.y),
                parent_id,
                index,
            },
        );
    }
    if originals.len() == 1
        && let Some((_, only)) = originals.iter().next()
        && let Some(node) = g.node(&only.id)
        && joins_layer(node)
    {
        originals.clear();
    }
    originals.into_values().collect()
}

fn detect_auto_layout_parent(originals: &[Original], g: &Graph) -> Option<JsString> {
    if originals.len() != 1 {
        return None;
    }
    let original = &originals[0];
    let node = g.node(&original.id)?;
    let parent = g.node(&original.parent_id)?;
    if layout_mode(parent) != "NONE" && layout_positioning(node) != "ABSOLUTE" {
        Some(node_id(parent))
    } else {
        None
    }
}

fn collect_flows(originals: &[Original], g: &Graph) -> Result<Option<Vec<FlowDrag>>, String> {
    let pairs: Vec<(String, String)> = originals
        .iter()
        .map(|o| {
            (
                String::from_utf16_lossy(&o.id.0),
                String::from_utf16_lossy(&o.parent_id.0),
            )
        })
        .collect();
    collect_flow_drags(g, &pairs)
}

/// `duplicateNode(ctx, node, parentId, position)` (`clipboard.ts:83`).
fn duplicate_node(
    g: &mut Graph,
    node: &SceneNode,
    parent: &JsString,
    x: f64,
    y: f64,
) -> R<Option<JsString>> {
    g.assert_child_placement(parent, "duplicate")
        .map_err(|e| e.to_string())?;
    let parent_kind = g.node(parent).map(kind_of);
    let overrides = NodePatch(vec![
        NodeField::Name(match node.name.value() {
            Some(name) => Slot::Value(name.clone()),
            None => Slot::Undefined,
        }),
        NodeField::X(Slot::Value(x)),
        NodeField::Y(Slot::Value(y)),
    ]);
    if kind_of(node) == "COMPONENT" && parent_kind != Some("COMPONENT_SET") {
        return g
            .create_instance(&node_id(node), parent, &overrides)
            .map_err(|e| e.to_string());
    }
    g.clone_tree(&node_id(node), parent, &overrides)
        .map_err(|e| e.to_string())
}

fn duplicate_and_drag(
    editor: &mut Editor,
    g: &mut Graph,
    cx: f64,
    cy: f64,
    sx: f64,
    sy: f64,
) -> R<MoveState> {
    let previous_selection = editor.state.selected_ids.clone();
    let mut new_ids: Vec<JsString> = Vec::new();
    let mut originals: Vec<Original> = Vec::new();
    for id in &previous_selection {
        let Some(source) = g.node(id).cloned() else {
            continue;
        };
        let parent_id = parent_of(&source).unwrap_or_else(|| editor.state.current_page_id.clone());
        let Some(clone) = duplicate_node(g, &source, &parent_id, n(&source.x), n(&source.y))?
        else {
            continue;
        };
        let index = index_in_parent(g, &parent_id, &clone);
        new_ids.push(clone.clone());
        originals.push(Original {
            id: clone,
            x: n(&source.x),
            y: n(&source.y),
            parent_id,
            index,
        });
    }
    editor.select(g, &new_ids, false)?;
    editor.request_render();
    Ok(MoveState {
        start_x: cx,
        start_y: cy,
        current_x: cx,
        current_y: cy,
        applied_dx: 0.0,
        applied_dy: 0.0,
        start_screen_x: sx,
        start_screen_y: sy,
        drag_started: true,
        originals,
        auto_layout_parent_id: None,
        flows: None,
        duplicated: true,
        duplicated_previous_selection: previous_selection,
        click_deselects_id: None,
        select_on_click: None,
        keep_parents: false,
        ignore_auto_layout: false,
        flow_slots: None,
        broke_from_auto_layout: false,
        absolute_insert_index: None,
    })
}

fn build_move_state(
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
    core: MoveDrag,
) -> R<MoveState> {
    if p.alt && !editor.state.selected_ids.is_empty() {
        let mut state = duplicate_and_drag(editor, g, p.cx, p.cy, p.sx, p.sy)?;
        state.click_deselects_id = core.click_deselects_id;
        state.select_on_click = core.select_on_click;
        return Ok(state);
    }
    let originals = collect_move_originals(editor, g);
    let auto_layout_parent_id = detect_auto_layout_parent(&originals, g);
    let flows = collect_flows(&originals, g)?;
    Ok(MoveState {
        start_x: core.start_x,
        start_y: core.start_y,
        current_x: core.current_x,
        current_y: core.current_y,
        applied_dx: core.applied_dx,
        applied_dy: core.applied_dy,
        start_screen_x: core.start_screen_x,
        start_screen_y: core.start_screen_y,
        drag_started: core.drag_started,
        originals,
        auto_layout_parent_id,
        flows,
        duplicated: false,
        duplicated_previous_selection: Vec::new(),
        click_deselects_id: core.click_deselects_id,
        select_on_click: core.select_on_click,
        keep_parents: false,
        ignore_auto_layout: false,
        flow_slots: None,
        broke_from_auto_layout: false,
        absolute_insert_index: None,
    })
}

const TEXT_CHAR_WIDTH: f64 = 10.0;
const TEXT_LINE_HEIGHT: f64 = 20.0;

fn is_transforming_drag(kind: Option<&str>) -> bool {
    matches!(kind, Some("move" | "resize" | "rotate"))
}

fn cancels_on_selection_change(kind: &str) -> bool {
    matches!(
        kind,
        "draw"
            | "sticky-draw"
            | "rotate"
            | "shape-handle"
            | "image-crop"
            | "sticky-scale"
            | "scale"
    )
}

fn normalize_rotation(angle: f64) -> f64 {
    (((angle + 180.0) % 360.0) + 360.0) % 360.0 - 180.0
}

fn nudge_delta(code: &str) -> Option<(f64, f64)> {
    match code {
        "ArrowUp" => Some((0.0, -1.0)),
        "ArrowDown" => Some((0.0, 1.0)),
        "ArrowLeft" => Some((-1.0, 0.0)),
        "ArrowRight" => Some((1.0, 0.0)),
        _ => None,
    }
}

/// `opacityFromBuffer(buffer)` (`editor/nodes.ts:35`).
pub fn opacity_from_buffer(buffer: &str) -> f64 {
    if buffer == "0" || buffer.is_empty() || !buffer.bytes().all(|byte| byte.is_ascii_digit()) {
        return 1.0;
    }
    let Ok(value) = buffer.parse::<f64>() else {
        return 1.0;
    };
    if !value.is_finite() {
        return 1.0;
    }
    let percent = if buffer.len() == 1 {
        value * 10.0
    } else {
        value
    };
    percent.clamp(0.0, 100.0) / 100.0
}

/// `setOpacity(opacity, coalesceKey)` (`editor/nodes.ts:179`).
pub fn set_selection_opacity(
    editor: &mut Editor,
    g: &mut Graph,
    opacity: f64,
    coalesce_key: Option<JsString>,
) -> R<usize> {
    if !opacity.is_finite() {
        return Ok(0);
    }
    let clamped = opacity.clamp(0.0, 1.0);
    let ids = editor.state.selected_ids.clone();
    if ids.is_empty() {
        return Ok(0);
    }
    let changed: Vec<(JsString, f64)> = ids
        .iter()
        .filter_map(|id| {
            let node = g.node(id)?;
            let current = f64_field(&node.opacity);
            (current != clamped).then(|| (id.clone(), current))
        })
        .collect();
    if changed.is_empty() {
        return Ok(0);
    }
    let label = JsString::from("Set opacity");
    editor.undo.begin_batch(label.clone(), coalesce_key);
    for (applied, (id, _)) in changed.iter().enumerate() {
        let patch = NodePatch(vec![NodeField::Opacity(Slot::Value(clamped))]);
        if let Err(error) = editor.update_node_with_undo(g, id, &patch, label.clone()) {
            let _ = editor.undo.rollback_batch();
            for (id, previous) in &changed[..applied] {
                let patch = NodePatch(vec![NodeField::Opacity(Slot::Value(*previous))]);
                let _ = g.update_node(id, patch);
            }
            return Err(error);
        }
    }
    editor.undo.commit_batch();
    Ok(changed.len())
}

fn text_lines(text: &[u16]) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for i in 0..=text.len() {
        if i == text.len() || text[i] == 10 {
            lines.push((start, i));
            start = i + 1;
        }
    }
    lines
}

fn text_index_at(text: &[u16], x: f64, y: f64) -> usize {
    let lines = text_lines(text);
    let line_index = (y / TEXT_LINE_HEIGHT)
        .floor()
        .max(0.0)
        .min((lines.len().saturating_sub(1)) as f64) as usize;
    let (start, end) = lines[line_index];
    let mut relative = (x / TEXT_CHAR_WIDTH + 0.5).floor();
    if relative < 0.0 || relative.is_nan() {
        relative = 0.0;
    }
    relative = relative.min((end - start) as f64);
    start + relative as usize
}

fn is_word_boundary(unit: u16) -> bool {
    // JavaScript's `\s`: WhiteSpace plus LineTerminator without U+0085 (Rust's
    // `char::is_whitespace` includes it) and with U+FEFF.
    if matches!(
        unit,
        0x0009..=0x000D
            | 0x0020
            | 0x00A0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
            | 0xFEFF
    ) {
        return true;
    }
    matches!(
        unit,
        0x2C | 0x2E
            | 0x3B
            | 0x3A
            | 0x21
            | 0x3F
            | 0x28
            | 0x29
            | 0x5B
            | 0x5D
            | 0x7B
            | 0x7D
            | 0x22
            | 0x27
            | 0x60
            | 0x3C
            | 0x3E
            | 0x2F
            | 0x5C
            | 0x7C
            | 0x40
            | 0x23
            | 0x24
            | 0x25
            | 0x5E
            | 0x26
            | 0x2A
            | 0x7E
            | 0x2B
            | 0x3D
            | 0x2D
            | 0x5F
    )
}

fn select_word(text: &[u16], pos: usize) -> (usize, usize) {
    let pos = pos.min(text.len());
    let mut start = pos;
    let mut end = pos;
    while start > 0 && !is_word_boundary(text[start - 1]) {
        start -= 1;
    }
    while end < text.len() && !is_word_boundary(text[end]) {
        end += 1;
    }
    (start, end)
}

fn moving_ids(d: &MoveState) -> Vec<String> {
    d.originals
        .iter()
        .map(|o| String::from_utf16_lossy(&o.id.0))
        .collect()
}

fn distance(d: &MoveState) -> f64 {
    (d.current_x - d.start_x).hypot(d.current_y - d.start_y)
}

fn has_moved(d: &MoveState, g: &Graph) -> bool {
    d.originals.iter().any(|orig| {
        g.node(&orig.id)
            .is_some_and(|node| n(&node.x) != orig.x || n(&node.y) != orig.y)
    })
}

fn restore_original_positions(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
    for orig in &d.originals {
        g.update_node_position_preview(&orig.id, orig.x, orig.y)
            .map_err(|e| e.to_string())?;
        // `carryFreeEnds` runs on the restored `x`/`y` preview: a connector's free ends follow
        // the line back to where it was drawn before the move.
        editor.carry_free_ends(g, &orig.id, false)?;
    }
    Ok(())
}

fn patch_xy(x: f64, y: f64) -> NodePatch {
    NodePatch(vec![
        NodeField::X(Slot::Value(x)),
        NodeField::Y(Slot::Value(y)),
    ])
}

impl Gesture {
    pub fn new() -> Self {
        Self {
            snapping: SnapPrefs {
                objects: true,
                pixel_grid: true,
                half_pixel: false,
            },
            ..Self::default()
        }
    }

    /// The drag's TS `type` name: the gesture's own drag first, else `CanvasInput`'s.
    pub fn drag_kind(&self) -> Option<&'static str> {
        match &self.drag {
            Some(GestureDrag::Move(_)) => Some("move"),
            Some(GestureDrag::Resize(_)) => Some("resize"),
            Some(GestureDrag::Rotate(_)) => Some("rotate"),
            Some(GestureDrag::TextSelect(_)) => Some("text-select"),
            Some(GestureDrag::Handled(handled)) => Some(handled.kind()),
            Some(GestureDrag::Guide(_)) => Some("guide"),
            Some(GestureDrag::Vector(drag)) => Some(drag.kind()),
            Some(GestureDrag::ConnectorDraw(_)) => Some("connector-draw"),
            None => self.canvas.drag.as_ref().map(Drag::kind),
        }
    }

    /// `state.connectorTarget`: the layer and magnet a connector end would attach to.
    pub fn connector_target(&self) -> Option<(JsString, String)> {
        self.connector_target.clone()
    }

    /// Where the pointer is, in canvas coordinates, while it drags a corner of the selection.
    pub fn held_corner(&self) -> Option<(f64, f64)> {
        let handle = match &self.drag {
            Some(GestureDrag::Resize(drag)) => drag.handle,
            Some(GestureDrag::Handled(handled)) => match &**handled {
                Handled::Scale(drag) => drag.handle,
                _ => return None,
            },
            _ => return None,
        };
        matches!(handle, Handle::Nw | Handle::Ne | Handle::Se | Handle::Sw)
            .then_some(self.last_pointer)
            .flatten()
            .map(|pointer| (pointer.cx, pointer.cy))
    }

    pub(crate) fn sync_connector_target(&mut self, editor: &Editor) {
        self.connector_target = editor.connector_target();
    }

    /// `onMouseDown` + `pressCanvasTool`: starts the drag the press reaches.
    pub fn press(&mut self, editor: &mut Editor, g: &mut Graph, p: Pointer) -> R<bool> {
        let old_kind = self.drag_kind();
        let selected_before = editor.state.selected_ids.clone();
        let result = self.press_tool(editor, g, p);
        if let Some(old) = old_kind
            && cancels_on_selection_change(old)
            && editor.state.selected_ids != selected_before
        {
            // The `selection:changed` listener ran while the old drag was still current, before
            // the press installed its own drag.
            self.cancel_old_drag_for_selection(editor, old, true);
        }
        result
    }

    /// The `selection:changed` listener of `useCanvasInput.ts:478`.
    pub fn cancel_on_selection_change(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        old_kind: Option<&str>,
        replaced: bool,
    ) -> R<()> {
        let Some(old) = old_kind else {
            return Ok(());
        };
        if !cancels_on_selection_change(old) {
            return Ok(());
        }
        if !replaced {
            if let Some(GestureDrag::Handled(handled)) = self.drag.take() {
                handle_drags::cancel(self, editor, g, &handled)?;
            } else {
                self.drag = None;
            }
            self.canvas.drag = None;
            editor.set_transforming(false);
        }
        self.cancel_old_drag_for_selection(editor, old, replaced);
        Ok(())
    }

    fn cancel_old_drag_for_selection(
        &mut self,
        editor: &mut Editor,
        old_kind: &str,
        replaced: bool,
    ) {
        if old_kind == "rotate" && !(replaced && self.drag_kind() == Some("rotate")) {
            self.canvas.rotation_preview = None;
        }
        self.cursor = None;
        self.guide_guides.clear();
        editor.set_layout_insert_indicator(None);
        editor.set_overlay_id("setDropTarget", None);
        self.shape_handle_hover = None;
    }

    fn press_tool(&mut self, editor: &mut Editor, g: &mut Graph, p: Pointer) -> R<bool> {
        editor.set_measurement_mode("off");
        editor.set_overlay_id("setHoveredNode", None);
        self.canvas.snapping = core_editor::canvas_input::Snapping {
            geometry: true,
            objects: self.snapping.objects,
            pixel_grid: self.snapping.pixel_grid,
            half_pixel: self.snapping.half_pixel,
        };
        self.canvas.space_held = false;
        handle_drags::commit_open_value_edit(self, editor, g)?;
        if p.button == 0 && !editor.view.host.read_only {
            if guide_drags::try_start_existing(self, editor, g, p.sx, p.sy, p.alt) {
                editor.set_transforming(false);
                return Ok(true);
            }
            if guide_drags::try_start_from_ruler(self, editor, g, p.sx, p.sy, p.cx, p.cy) {
                editor.set_transforming(false);
                return Ok(true);
            }
        }
        guide_drags::set_selected_guide(editor, self, None);
        self.click_count = self.click.record_click(self.now, p.sx, p.sy);
        if self.click_count == 1 {
            self.selected_before_click_sequence = editor.state.selected_ids.clone();
        }
        if editor.view.active_tool == "CONNECTOR" {
            let mods = AttachModifiers {
                pin: p.meta || p.ctrl,
                centre: p.shift,
            };
            editor.connector_begin(g, p.cx, p.cy, mods);
            self.sync_connector_target(editor);
            self.drag = Some(GestureDrag::ConnectorDraw(Box::new(ConnectorDrawDrag {
                start_sx: p.sx,
                start_sy: p.sy,
                x: p.cx,
                y: p.cy,
                moved: false,
                pin: mods.pin,
                centre: mods.centre,
            })));
            editor.set_transforming(false);
            return Ok(true);
        }
        if editor.view.active_tool == "SCALE" && p.button != 1 {
            if let Some((drag, cursor)) = scale_drag::try_start(self, editor, g, &p)? {
                editor.stop_viewport_tween(false);
                self.drag = Some(GestureDrag::Handled(Box::new(Handled::Scale(Box::new(
                    drag,
                )))));
                self.cursor = Some(cursor);
                editor.set_transforming(false);
                return Ok(true);
            }
            if scale_drag::on_selection_handle(self, editor, g, &p) {
                return Ok(false);
            }
        }
        // Away from the handles the Scale tool's press is the Move tool's (`tools/registry.ts`).
        let selects = matches!(editor.view.active_tool, "SELECT" | "SCALE");
        if selects && self.node_edit.is_some() {
            let mods = Mods {
                shift: p.shift,
                alt: p.alt,
                meta: p.meta,
                ctrl: p.ctrl,
            };
            vector_gesture::press(self, editor, p.cx, p.cy, &mods)?;
            editor.set_transforming(false);
            return Ok(self.drag.is_some());
        }
        if editor.view.active_tool == "PEN" && self.node_edit.is_some() {
            vector_gesture::pen_press(self, editor, g, p.cx, p.cy, p.alt)?;
            return Ok(false);
        }
        if selects && editor.e6.editing_text_id.is_some() {
            let handled = self.handle_text_edit_click(editor, g, p.cx, p.cy, p.shift)?;
            if handled {
                editor.set_transforming(is_transforming_drag(self.drag_kind()));
                return Ok(self.drag.is_some());
            }
        }
        if selects && let Some(handled) = handle_drags::try_start(self, editor, g, &p)? {
            self.drag = Some(GestureDrag::Handled(Box::new(handled)));
            editor.set_transforming(false);
            return Ok(true);
        }
        let core_pointer = if selects && p.button == 2 {
            // The Select tool treats a right press as a left one (`handleSelectDown`).
            Pointer { button: 0, ..p }
        } else {
            p
        };
        let suppress_handles = selects && handle_drags::handles_suppressed(editor, g);
        let mut started = false;
        if suppress_handles {
            // TS `tryStartHandleDrag` stops before the layer's resize and rotation handles.
            started = self.canvas.press_without_handles(editor, g, core_pointer)?;
        }
        if p.button != 1 && !is_canvas_tool(editor.view.active_tool) {
            return Err("TypeError: unknown canvas tool".to_owned());
        }
        if !suppress_handles {
            started = self.canvas.press(editor, g, core_pointer)?;
        }
        if editor.view.active_tool == "PEN" && matches!(self.canvas.drag, Some(Drag::Pen(_))) {
            self.cursor = Some(pen_cursor());
        }
        if matches!(self.canvas.drag, Some(Drag::Move(_)))
            && let Some(Drag::Move(core)) = self.canvas.drag.take()
        {
            let state = build_move_state(editor, g, &p, core)?;
            self.drag = Some(GestureDrag::Move(Box::new(state)));
            editor.set_transforming(true);
            return Ok(true);
        }
        if matches!(self.canvas.drag, Some(Drag::Resize(_)))
            && let Some(Drag::Resize(core)) = self.canvas.drag.take()
        {
            let state = resize_drag::start(g, core)?;
            self.drag = Some(GestureDrag::Resize(Box::new(state)));
            editor.set_transforming(true);
            return Ok(true);
        }
        if matches!(self.canvas.drag, Some(Drag::Rotate(_)))
            && let Some(Drag::Rotate(core)) = self.canvas.drag.take()
        {
            let start_angle = js_atan2(p.cy - core.center_y, p.cx - core.center_x)
                * (180.0 / std::f64::consts::PI);
            self.drag = Some(GestureDrag::Rotate(RotateState {
                node_id: core.node_id,
                center_x: core.center_x,
                center_y: core.center_y,
                start_angle,
                orig_rotation: core.orig_rotation,
                rotation_direction: core.rotation_direction,
            }));
            editor.set_transforming(true);
            return Ok(true);
        }
        // A new drag held in `CanvasInput` replaces the gesture's own single drag slot.
        if started {
            self.drag = None;
        }
        // `watch(() => drag.value?.type)` in `useCanvasInput.ts:79`.
        editor.set_transforming(is_transforming_drag(self.drag_kind()));
        Ok(started)
    }

    /// `onMouseMove` with no drag held: hover feedback.
    pub fn hover(&mut self, editor: &mut Editor, g: &mut Graph, p: &Pointer) -> R<()> {
        self.last_pointer = Some(*p);
        self.pointer_inside = true;
        if self.drag.is_some() || self.canvas.drag.is_some() {
            return Ok(());
        }
        if !is_canvas_tool(editor.view.active_tool) {
            return Err("TypeError: unknown canvas tool".to_owned());
        }
        vector_gesture::hover(self, editor, p.cx, p.cy);
        if editor.view.active_tool == "PEN" && self.node_edit.is_some() {
            vector_gesture::pen_hover(self, editor, p.cx, p.cy);
        }
        self.hover_state(editor, g, p, true, false)
    }

    fn hover_state(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        p: &Pointer,
        with_guides: bool,
        refresh: bool,
    ) -> R<()> {
        if editor.view.active_tool == "CONNECTOR" {
            let mods = AttachModifiers {
                pin: p.meta || p.ctrl,
                centre: p.shift,
            };
            editor.connector_hover(g, p.cx, p.cy, mods)?;
            self.sync_connector_target(editor);
        }
        let select_hover = matches!(editor.view.active_tool, "SELECT" | "SCALE");
        if select_hover {
            let guide_cursor = if with_guides {
                guide_drags::hover_cursor(self, editor, g, p.sx, p.sy)
            } else {
                None
            };
            if let Some(cursor) = guide_cursor {
                self.cursor = Some(cursor);
            } else if self.node_edit.is_some() {
                editor.set_overlay_id("setHoveredNode", None);
                let deep = editor.view.measurement_mode == "deep" || p.meta || p.ctrl;
                self.cursor = vector_gesture::cursor(self, editor, p.cx, p.cy, deep);
            } else if handle_drags::edited_image_live(editor, g) {
                editor.set_overlay_id("setHoveredNode", None);
                self.cursor = handle_drags::image_crop_cursor(editor, g, p.sx, p.sy);
            } else {
                self.canvas.hover(editor, g, p)?;
                let hovered = self
                    .canvas
                    .hovered
                    .clone()
                    .filter(|id| !editor.state.selected_ids.contains(id));
                editor.set_overlay_id("setHoveredNode", hovered);
                self.cursor = self.hover_cursor(editor, g, p);
            }
            if editor.view.active_tool == "SCALE" {
                if let Some(cursor) = scale_drag::hover_cursor(self, editor, g, p) {
                    self.cursor = Some(cursor);
                } else if scale_drag::on_selection_handle(self, editor, g, p) {
                    self.cursor = None;
                }
            }
        }
        let alt_key = if refresh { self.alt_held } else { p.alt };
        self.shape_handle_hover = self.shape_handle_hover_at(editor, g, p, alt_key);
        if !select_hover {
            return Ok(());
        }
        let selected = if editor.state.selected_ids.len() == 1 {
            let id = &editor.state.selected_ids[0];
            Some(String::from_utf16_lossy(&id.0))
        } else {
            None
        };
        let hover = if editor.view.measurement_mode == "off" {
            auto_layout::resolve_auto_layout_hover(g, selected.as_deref(), p.cx, p.cy)?
        } else {
            None
        };
        editor.set_auto_layout_hover(hover.map(|hover| match hover {
            AutoLayoutHover::Frame { node_id } => ViewHover {
                node_id: JsString::from(node_id.as_str()),
                kind: "frame",
                axis: None,
                index: None,
                side: None,
            },
            AutoLayoutHover::Children { node_id, index } => ViewHover {
                node_id: JsString::from(node_id.as_str()),
                kind: "children",
                axis: None,
                index: Some(index as f64),
                side: None,
            },
            AutoLayoutHover::Spacing {
                node_id,
                kind,
                axis,
                index,
            } => ViewHover {
                node_id: JsString::from(node_id.as_str()),
                kind,
                axis: Some(axis),
                index: Some(index as f64),
                side: None,
            },
            AutoLayoutHover::Padding {
                node_id,
                kind,
                side,
            } => ViewHover {
                node_id: JsString::from(node_id.as_str()),
                kind,
                axis: None,
                index: None,
                side: Some(side),
            },
        }));
        Ok(())
    }

    pub fn move_to(&mut self, editor: &mut Editor, g: &mut Graph, p: Pointer) -> R<()> {
        self.last_pointer = Some(p);
        self.pointer_inside = true;
        if matches!(self.drag, Some(GestureDrag::Vector(_))) {
            let mods = Mods {
                shift: p.shift,
                alt: p.alt,
                meta: p.meta,
                ctrl: p.ctrl,
            };
            return vector_gesture::move_drag(self, editor, g, &p, &mods);
        }
        match self.drag.take() {
            Some(GestureDrag::Move(mut state)) => {
                let result = self.move_move(editor, g, &mut state, &p);
                if result.is_ok() {
                    self.drag = Some(GestureDrag::Move(state));
                }
                result
            }
            Some(GestureDrag::Resize(mut state)) => {
                let result = resize_drag::resize_move(self, editor, g, &mut state, &p);
                if result.is_ok() {
                    self.drag = Some(GestureDrag::Resize(state));
                }
                result
            }
            Some(GestureDrag::Rotate(state)) => {
                let result = self.rotate_move(editor, &state, &p);
                if result.is_ok() {
                    self.drag = Some(GestureDrag::Rotate(state));
                }
                result
            }
            Some(GestureDrag::TextSelect(state)) => {
                self.drag = Some(GestureDrag::TextSelect(state));
                self.text_select_move(editor, g, p.cx, p.cy)
            }
            Some(GestureDrag::Handled(mut handled)) => {
                let result = handle_drags::update(self, editor, g, &mut handled, &p);
                if result.is_ok() {
                    self.drag = Some(GestureDrag::Handled(handled));
                }
                result
            }
            Some(GestureDrag::Guide(mut state)) => {
                let result = guide_drags::move_guide(
                    self, editor, g, &mut state, p.sx, p.sy, p.cx, p.cy, p.alt, p.meta, p.ctrl,
                );
                if result.is_ok() {
                    self.drag = Some(GestureDrag::Guide(state));
                }
                result
            }
            Some(GestureDrag::Vector(drag)) => {
                self.drag = Some(GestureDrag::Vector(drag));
                Ok(())
            }
            Some(GestureDrag::ConnectorDraw(mut drag)) => {
                drag.x = p.cx;
                drag.y = p.cy;
                drag.pin = p.meta || p.ctrl;
                drag.centre = p.shift;
                drag.moved = drag.moved
                    || is_past_pointer_drag_threshold(
                        drag.start_sx,
                        drag.start_sy,
                        p.sx,
                        p.sy,
                        POINTER_DRAG_START_THRESHOLD_PX,
                    );
                if drag.moved {
                    let result = editor.connector_drag(
                        g,
                        p.cx,
                        p.cy,
                        AttachModifiers {
                            pin: drag.pin,
                            centre: drag.centre,
                        },
                    );
                    self.sync_connector_target(editor);
                    result?;
                }
                self.drag = Some(GestureDrag::ConnectorDraw(drag));
                Ok(())
            }
            None => self.canvas.move_to(editor, g, p),
        }
    }

    pub fn release(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        if self.drag.is_none() && self.canvas.drag.is_none() {
            return Ok(());
        }
        if matches!(self.drag, Some(GestureDrag::Vector(_)))
            && vector_gesture::release(self, editor, g)?
        {
            return Ok(());
        }
        let releasing_pen = self.drag.is_none() && matches!(self.canvas.drag, Some(Drag::Pen(_)));
        match self.drag.take() {
            Some(GestureDrag::Move(state)) => {
                self.move_up(editor, g, *state)?;
            }
            Some(GestureDrag::Resize(state)) => {
                resize_drag::resize_up(self, editor, g, &state)?;
            }
            Some(GestureDrag::Rotate(state)) => {
                self.rotate_up(editor, g, &state)?;
            }
            Some(GestureDrag::TextSelect(_)) => {
                return Ok(());
            }
            Some(GestureDrag::Handled(handled)) => {
                handle_drags::commit(self, editor, g, &handled)?;
            }
            Some(GestureDrag::Guide(state)) => {
                guide_drags::finish(self, editor, g, &state)?;
            }
            Some(GestureDrag::Vector(drag)) => {
                self.drag = Some(GestureDrag::Vector(drag));
            }
            Some(GestureDrag::ConnectorDraw(drag)) => {
                let result = editor.connector_release(
                    g,
                    drag.x,
                    drag.y,
                    drag.moved,
                    AttachModifiers {
                        pin: drag.pin,
                        centre: drag.centre,
                    },
                );
                self.sync_connector_target(editor);
                result?;
            }
            None => {
                self.canvas.release(editor, g)?;
            }
        }
        editor.set_transforming(false);
        if releasing_pen {
            // onMouseUp returns from its pen-drag branch before clearing the cursor or refreshing.
            return Ok(());
        }
        self.cursor = None;
        let mode = self.measurement_mode(editor);
        editor.set_measurement_mode(mode);
        self.refresh_hover(editor, g)
    }

    /// Recomputes hover and cursor after image edit mode closed on its own.
    pub fn refresh_after_image_edit(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        self.refresh_hover(editor, g)
    }

    fn refresh_hover(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        if self.drag.is_some() || self.canvas.drag.is_some() || !self.pointer_inside {
            return Ok(());
        }
        if editor.view.active_tool != "SELECT" {
            return Ok(());
        }
        let Some(mut pointer) = self.last_pointer else {
            return Ok(());
        };
        // refreshMeasurement redraws the hover from the keyboard-tracked modifiers, not the last
        // mouse event's flags (`hoverDeep()` reads metaHeld/controlHeld).
        pointer.meta = self.meta_held;
        pointer.ctrl = self.control_held;
        self.hover_state(editor, g, &pointer, false, true)
    }

    pub fn cancel(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let result = match self.drag.take() {
            Some(GestureDrag::Move(state)) => self.cancel_move(editor, g, &state),
            Some(GestureDrag::Resize(state)) => resize_drag::resize_cancel(self, editor, g, &state),
            Some(GestureDrag::Rotate(_)) => {
                self.canvas.rotation_preview = None;
                Ok(())
            }
            Some(GestureDrag::TextSelect(_)) => Ok(()),
            Some(GestureDrag::Handled(handled)) => handle_drags::cancel(self, editor, g, &handled),
            Some(GestureDrag::Guide(_)) => Ok(()),
            Some(GestureDrag::Vector(drag)) => {
                self.drag = Some(GestureDrag::Vector(drag));
                vector_gesture::cancel(self, editor);
                Ok(())
            }
            Some(GestureDrag::ConnectorDraw(_)) => {
                let result = editor.connector_cancel(g);
                self.sync_connector_target(editor);
                result
            }
            None => self.canvas.cancel(editor, g),
        };
        editor.set_transforming(false);
        result
    }

    pub fn set_now(&mut self, now: f64) {
        self.now = now;
    }

    pub fn value_edit_update(&mut self, editor: &mut Editor, g: &mut Graph, value: f64) -> R<()> {
        handle_drags::value_edit_update(self, editor, g, value)
    }

    pub fn value_edit_commit(&mut self, editor: &mut Editor, g: &mut Graph, value: f64) -> R<()> {
        handle_drags::value_edit_commit(self, editor, g, value)
    }

    pub fn value_edit_cancel(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        handle_drags::value_edit_cancel(self, editor, g)
    }

    pub fn value_edit_on_selection_change(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        handle_drags::value_edit_on_selection_change(self, editor, g)
    }

    /// Moves the clock to `now` and runs the timers that fell due, as the event loop would
    /// between the previous event and this one.
    pub fn advance_time(&mut self, editor: &mut Editor, g: &mut Graph, now: f64) -> R<()> {
        self.now = now;
        loop {
            let nudge_at = self.nudge_commit_at.filter(|due| *due <= now);
            let opacity_at = self.opacity_reset_at.filter(|due| *due <= now);
            match (nudge_at, opacity_at) {
                (Some(nudge), Some(opacity)) if opacity < nudge => self.reset_opacity(),
                (Some(_), _) => {
                    self.nudge_commit_at = None;
                    editor.flush_nudge(g)?;
                }
                (None, Some(_)) => self.reset_opacity(),
                (None, None) => break,
            }
        }
        Ok(())
    }

    /// The app keyboard bindings for selection (`shell/keyboard/registry.ts`): Enter,
    /// Shift+Enter, Backslash, Tab, Shift+Tab, opacity digits and arrow nudges.
    pub fn selection_key_down(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        chord: &KeyChord,
    ) -> R<bool> {
        let code = chord.code.as_str();
        let no_mods = !chord.meta && !chord.ctrl && !chord.alt;
        if code == "Enter" && chord.shift && no_mods {
            editor.select_parent(g)?;
            return Ok(true);
        }
        if code == "Backslash" && no_mods && !chord.shift {
            editor.select_parent(g)?;
            return Ok(true);
        }
        if code == "Tab" && no_mods {
            editor.select_sibling(g, if chord.shift { -1 } else { 1 })?;
            return Ok(true);
        }
        if code == "Enter" && no_mods && !chord.shift {
            self.confirm_or_edit_selection(editor, g)?;
            return Ok(true);
        }
        let digit_bytes = chord.key.as_bytes();
        if digit_bytes.len() == 1 && digit_bytes[0].is_ascii_digit() && no_mods && !chord.shift {
            self.opacity_digit(editor, g, &chord.key)?;
            return Ok(true);
        }
        if let Some((dx, dy)) = nudge_delta(code)
            && no_mods
            && editor.e6.editing_text_id.is_none()
            && !editor.state.selected_ids.is_empty()
        {
            let step = if chord.shift { 10.0 } else { 1.0 };
            editor.nudge_selected(g, dx * step, dy * step)?;
            self.nudge_commit_at = Some(self.now + 300.0);
            return Ok(true);
        }
        Ok(false)
    }

    /// `confirmOrEditSelection` (`shell/keyboard/actions.ts:44`).
    fn confirm_or_edit_selection(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        if editor.image_edit_state().is_some() {
            editor.end_image_edit();
            return Ok(());
        }
        if self.node_edit.is_some() {
            let Some(mut es) = self.node_edit.take() else {
                return Ok(());
            };
            vector_engine::exit_node_edit(editor, g, &mut es, true)?;
            return Ok(());
        }
        if editor.pen_shape().is_some() {
            editor.pen_commit(g, false)?;
            return Ok(());
        }
        let node = if editor.state.selected_ids.len() == 1 {
            g.node(&editor.state.selected_ids[0]).cloned()
        } else {
            None
        };
        if let Some(node) = &node {
            if kind_of(node) == "VECTOR" {
                let id = node_id(node);
                if let Some(es) = vector_engine::enter_node_edit(editor, g, &id)? {
                    self.node_edit = Some(es);
                    self.guide_guides.clear();
                }
                return Ok(());
            }
            let id = node_id(node);
            let leaf = node.child_ids.value().is_none_or(|ids| ids.is_empty());
            if leaf && editor.can_edit_image(g, &id, None) {
                editor.start_image_edit(g, Some(&id), None)?;
                return Ok(());
            }
        }
        let text_layer = node.as_ref().and_then(|node| {
            g.generated_frame_text(node).or_else(|| {
                if kind_of(node) == "TEXT" {
                    Some(node_id(node))
                } else {
                    None
                }
            })
        });
        if let Some(id) = text_layer {
            self.start_text_editing_select_all(editor, g, &id);
            return Ok(());
        }
        editor.select_children(g)?;
        Ok(())
    }

    fn start_text_editing_select_all(&mut self, editor: &mut Editor, g: &mut Graph, id: &JsString) {
        self.canvas.start_text_editing(editor, g, id);
        if editor.e6.editing_text_id.as_ref() != Some(id) {
            self.text_edit = None;
            return;
        }
        let text = g
            .node(id)
            .and_then(|node| node.text.value().cloned())
            .map(|text| text.0)
            .unwrap_or_default();
        let cursor = text.len();
        self.text_edit = Some(TextEditState {
            node_id: id.clone(),
            text,
            cursor,
            anchor: Some(0),
        });
        editor.text_selection_changed();
    }

    fn reset_opacity(&mut self) {
        self.opacity_buffer.clear();
        self.opacity_selection_key.clear();
        self.opacity_coalesce_key = None;
        self.opacity_reset_at = None;
    }

    /// `opacityDigit` (`shell/keyboard/actions.ts:168`).
    fn opacity_digit(&mut self, editor: &mut Editor, g: &mut Graph, digit: &str) -> R<()> {
        if editor.state.selected_ids.is_empty() {
            return Ok(());
        }
        let mut ids: Vec<&JsString> = editor.state.selected_ids.iter().collect();
        ids.sort_by(|a, b| a.0.cmp(&b.0));
        let mut selection_key: Vec<u16> = Vec::new();
        for (index, id) in ids.iter().enumerate() {
            if index > 0 {
                selection_key.push(0);
            }
            selection_key.extend_from_slice(&id.0);
        }
        if selection_key != self.opacity_selection_key {
            self.reset_opacity();
        }
        if self.opacity_buffer.is_empty() {
            self.opacity_selection_key = selection_key;
            self.opacity_key_seq += 1;
            self.opacity_coalesce_key = Some(format!("opacity-{}", self.opacity_key_seq));
        }
        self.opacity_buffer.push_str(digit);
        if self.opacity_buffer.len() > 3 {
            let cut = self.opacity_buffer.len() - 3;
            self.opacity_buffer.drain(..cut);
        }
        let opacity = opacity_from_buffer(&self.opacity_buffer);
        let coalesce = self.opacity_coalesce_key.as_deref().map(JsString::from);
        set_selection_opacity(editor, g, opacity, coalesce)?;
        self.opacity_reset_at = Some(self.now + 800.0);
        Ok(())
    }

    /// `handleRotateMove` (`transform/rotation.ts:43`) with the JS `Math.atan2` bits.
    fn rotate_move(&mut self, editor: &mut Editor, d: &RotateState, p: &Pointer) -> R<()> {
        let current =
            js_atan2(p.cy - d.center_y, p.cx - d.center_x) * (180.0 / std::f64::consts::PI);
        let delta = normalize_rotation(current - d.start_angle);
        let mut rotation = d.orig_rotation + delta * d.rotation_direction;
        if p.shift {
            rotation = js_round(rotation / ROTATION_SNAP_DEGREES) * ROTATION_SNAP_DEGREES;
        }
        self.canvas.rotation_preview = Some((d.node_id.clone(), normalize_rotation(rotation)));
        editor.request_repaint();
        Ok(())
    }

    /// `onMouseUp` for a rotation drag (`useCanvasInput.ts:321`).
    fn rotate_up(&mut self, editor: &mut Editor, g: &mut Graph, d: &RotateState) -> R<()> {
        if let Some((id, angle)) = self.canvas.rotation_preview.clone()
            && id == d.node_id
            && angle != d.orig_rotation
        {
            editor.update_node(
                g,
                &d.node_id,
                &NodePatch(vec![NodeField::Rotation(Slot::Value(angle))]),
            )?;
            editor.commit_rotation(g, &d.node_id, d.orig_rotation)?;
        }
        self.canvas.rotation_preview = None;
        editor.request_repaint();
        Ok(())
    }

    fn commit_text_edit(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        if self.canvas.text.is_some() {
            self.canvas.commit_text(editor, g)?;
        } else {
            editor.commit_text_edit();
        }
        self.text_edit = None;
        Ok(())
    }

    fn hit_in_scope_deep(
        &self,
        editor: &Editor,
        g: &mut Graph,
        cx: f64,
        cy: f64,
    ) -> R<Option<JsString>> {
        let scope = editor
            .state
            .entered_container_id
            .clone()
            .unwrap_or_else(|| editor.state.current_page_id.clone());
        let pad = LAYER_HIT_PAD / editor.view.place.zoom;
        g.hit_test_deep(cx, cy, Some(&scope), pad)
            .map_err(|e| e.to_string())
    }

    fn start_text_editing_at(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        id: &JsString,
        cx: f64,
        cy: f64,
    ) -> R<()> {
        editor.select(g, std::slice::from_ref(id), false)?;
        self.canvas.start_text_editing(editor, g, id);
        if editor.e6.editing_text_id.as_ref() != Some(id) {
            self.text_edit = None;
            return Ok(());
        }
        let text = g
            .node(id)
            .and_then(|node| node.text.value().cloned())
            .map(|text| text.0)
            .unwrap_or_default();
        let cursor = text.len();
        self.text_edit = Some(TextEditState {
            node_id: id.clone(),
            text,
            cursor,
            anchor: None,
        });
        let abs = g.get_absolute_position(id);
        self.select_word_at(cx - abs.0, cy - abs.1);
        editor.text_selection_changed();
        Ok(())
    }

    fn start_generated_text_editing(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        frame: &SceneNode,
    ) -> R<()> {
        let Some(body) = g.generated_frame_text(frame) else {
            return Ok(());
        };
        let frame_id = node_id(frame);
        editor.select(g, std::slice::from_ref(&frame_id), false)?;
        self.canvas.start_text_editing(editor, g, &body);
        if editor.e6.editing_text_id.as_ref() != Some(&body) {
            self.text_edit = None;
            return Ok(());
        }
        let text = g
            .node(&body)
            .and_then(|node| node.text.value().cloned())
            .map(|text| text.0)
            .unwrap_or_default();
        let cursor = text.len();
        self.text_edit = Some(TextEditState {
            node_id: body,
            text,
            cursor,
            anchor: Some(0),
        });
        editor.text_selection_changed();
        Ok(())
    }

    fn set_cursor_at(&mut self, x: f64, y: f64, extend: bool) {
        let Some(te) = self.text_edit.as_mut() else {
            return;
        };
        let pos = text_index_at(&te.text, x, y);
        if extend {
            if te.anchor.is_none() {
                te.anchor = Some(te.cursor);
            }
        } else {
            te.anchor = None;
        }
        te.cursor = pos;
    }

    fn select_word_at(&mut self, x: f64, y: f64) {
        let Some(te) = self.text_edit.as_mut() else {
            return;
        };
        let pos = text_index_at(&te.text, x, y);
        let (start, end) = select_word(&te.text, pos);
        te.anchor = Some(start);
        te.cursor = end;
    }

    fn select_all_text(&mut self) {
        if let Some(te) = self.text_edit.as_mut() {
            te.anchor = Some(0);
            te.cursor = te.text.len();
        }
    }

    fn handle_text_edit_click(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        cx: f64,
        cy: f64,
        shift: bool,
    ) -> R<bool> {
        let editing_id = editor.e6.editing_text_id.clone();
        let edit_node = editing_id.as_ref().and_then(|id| g.node(id).cloned());
        if self.text_edit.is_none() || edit_node.is_none() {
            self.commit_text_edit(editor, g)?;
            return Ok(false);
        }
        let edit_node = edit_node.unwrap_or_default();
        let id = node_id(&edit_node);
        let abs = g.get_absolute_position(&id);
        let local_x = cx - abs.0;
        let local_y = cy - abs.1;
        if local_x < 0.0
            || local_y < 0.0
            || local_x > n(&edit_node.width)
            || local_y > n(&edit_node.height)
        {
            self.commit_text_edit(editor, g)?;
            let hit = self.hit_in_scope_deep(editor, g, cx, cy)?;
            if let Some(hit_id) = hit
                && hit_id != id
                && g.node(&hit_id).is_some_and(|node| kind_of(node) == "TEXT")
            {
                self.start_text_editing_at(editor, g, &hit_id, cx, cy)?;
                return Ok(true);
            }
            return Ok(false);
        }
        if self.click_count >= 3 {
            self.select_all_text();
        } else if self.click_count == 2 {
            self.select_word_at(local_x, local_y);
        } else {
            self.set_cursor_at(local_x, local_y, shift);
            self.canvas.drag = None;
            self.drag = Some(GestureDrag::TextSelect(TextSelectDrag {
                start_x: cx,
                start_y: cy,
            }));
        }
        editor.text_selection_changed();
        Ok(true)
    }

    fn text_select_move(&mut self, editor: &mut Editor, g: &mut Graph, cx: f64, cy: f64) -> R<()> {
        let Some(editing_id) = editor.e6.editing_text_id.clone() else {
            return Ok(());
        };
        if g.node(&editing_id).is_none() || self.text_edit.is_none() {
            return Ok(());
        }
        let abs = g.get_absolute_position(&editing_id);
        self.set_cursor_at(cx - abs.0, cy - abs.1, true);
        editor.text_selection_changed();
        Ok(())
    }

    /// `onDblClick` of `useCanvasInput` with `createTextEditInput` (`text-edit/input.ts`).
    pub fn double_click(&mut self, editor: &mut Editor, g: &mut Graph, p: &Pointer) -> R<()> {
        if handle_drags::start_value_edit(self, editor, g, p.cx, p.cy)? {
            return Ok(());
        }
        if self.node_edit.is_some() {
            vector_gesture::double_click(self, editor, p.cx, p.cy, p.meta || p.ctrl);
            return Ok(());
        }
        if editor.e6.editing_text_id.is_some() {
            return Ok(());
        }
        let cx = p.cx;
        let cy = p.cy;
        let read_only = editor.view.host.read_only;
        let selected_id = if editor.state.selected_ids.len() == 1 {
            Some(editor.state.selected_ids[0].clone())
        } else {
            None
        };
        if let Some(id) = selected_id.clone()
            && let Some(node) = g.node(&id).cloned()
            && g.is_container(&id)
            && !truthy_field(&node.locked)
        {
            let scope_id = id.clone();
            let mut hit = g
                .hit_test_selectable(cx, cy, &scope_id, &[], 0.0, false)
                .map_err(|e| e.to_string())?;
            if hit.is_none() && g.is_point_in_node(&id, cx, cy).map_err(|e| e.to_string())? {
                hit = Some(id.clone());
            }
            editor.enter_container(id);
            if let Some(hit_id) = hit {
                let is_text = g.node(&hit_id).is_some_and(|node| kind_of(node) == "TEXT");
                if is_text && !read_only {
                    self.start_text_editing_at(editor, g, &hit_id, cx, cy)?;
                } else {
                    editor.select(g, std::slice::from_ref(&hit_id), false)?;
                }
            } else {
                editor.clear_selection();
            }
            return Ok(());
        }
        let Some(found) = self.hit_in_scope_deep(editor, g, cx, cy)? else {
            return Ok(());
        };
        let hit_id = generated_frame_owner(g, &found).unwrap_or(found);
        if read_only {
            editor.select(g, std::slice::from_ref(&hit_id), false)?;
            return Ok(());
        }
        let Some(hit) = g.node(&hit_id).cloned() else {
            return Ok(());
        };
        if kind_of(&hit) == "TEXT" {
            let is_top_level = parent_of(&hit).as_ref() == Some(&editor.state.current_page_id);
            let was_selected = selected_id.as_ref() == Some(&hit_id)
                || self.selected_before_click_sequence.contains(&hit_id);
            if !is_top_level && !was_selected {
                editor.select(g, std::slice::from_ref(&hit_id), false)?;
                return Ok(());
            }
            self.start_text_editing_at(editor, g, &hit_id, cx, cy)?;
            return Ok(());
        }
        if kind_of(&hit) == "VECTOR" {
            if let Some(es) = vector_engine::enter_node_edit(editor, g, &hit_id)? {
                self.node_edit = Some(es);
                self.guide_guides.clear();
            }
            return Ok(());
        }
        if g.generated_frame_text(&hit).is_some() {
            self.start_generated_text_editing(editor, g, &hit)?;
            return Ok(());
        }
        editor.select(g, std::slice::from_ref(&hit_id), false)?;
        Ok(())
    }

    /// `cancelPointerInteraction` from a blur or pointer cancel: drops the drag and its overlays.
    pub fn cancel_interaction(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let vector_cancel = matches!(self.drag, Some(GestureDrag::Vector(_)));
        let marquee = editor.view.marquee;
        let result = if vector_cancel {
            vector_gesture::cancel(self, editor);
            Ok(())
        } else if self.drag.is_some() || self.canvas.drag.is_some() {
            self.cancel(editor, g)
        } else {
            Ok(())
        };
        if marquee.is_some() && !vector_cancel {
            // A cancelled marquee keeps its rectangle on the editor state, as TS does.
            editor.view.marquee = marquee;
        }
        self.alt_held = false;
        self.meta_held = false;
        self.control_held = false;
        self.pointer_inside = false;
        editor.set_measurement_mode("off");
        self.cursor = None;
        self.guide_guides.clear();
        editor.set_layout_insert_indicator(None);
        editor.set_overlay_id("setDropTarget", None);
        self.shape_handle_hover = None;
        guide_drags::clear_overlays(self);
        result
    }

    /// `mouseleave` with no drag: drops the hover feedback.
    pub fn leave(&mut self, editor: &mut Editor) {
        editor.set_measurement_mode("off");
        self.pointer_inside = false;
        if self.drag.is_none() && self.canvas.drag.is_none() {
            editor.set_overlay_id("setHoveredNode", None);
            self.shape_handle_hover = None;
            guide_drags::clear_hovered(self);
        }
    }

    pub fn key_down(&mut self, editor: &mut Editor, g: &mut Graph, code: &str) -> R<bool> {
        if guide_drags::delete_selected_key(self, editor, g, code)? {
            return Ok(true);
        }
        if code == "Escape" {
            if matches!(self.drag, Some(GestureDrag::ConnectorDraw(_))) {
                self.cancel(editor, g)?;
                self.cursor = None;
                self.guide_guides.clear();
                editor.set_layout_insert_indicator(None);
                editor.set_overlay_id("setDropTarget", None);
                self.shape_handle_hover = None;
                return Ok(true);
            }
            if matches!(self.drag, Some(GestureDrag::Handled(_))) {
                if let Some(GestureDrag::Handled(handled)) = self.drag.take() {
                    if handled.is_escapable() && !editor.view.host.read_only {
                        handle_drags::cancel(self, editor, g, &handled)?;
                        self.cursor = None;
                        self.guide_guides.clear();
                        editor.set_layout_insert_indicator(None);
                        editor.set_overlay_id("setDropTarget", None);
                        self.shape_handle_hover = None;
                        return Ok(true);
                    }
                    self.drag = Some(GestureDrag::Handled(handled));
                }
                return Ok(false);
            }
            if self.drag.is_some() {
                return Ok(false);
            }
            if vector_gesture::escape(self, editor, g)? {
                return Ok(true);
            }
            return self.canvas.escape(editor, g);
        }
        self.update_modifier(editor, g, code, true)?;
        if code == "Space"
            && let Some(GestureDrag::Move(state)) = self.drag.as_mut()
        {
            state.keep_parents = true;
            editor.set_overlay_id("setDropTarget", None);
            return Ok(true);
        }
        Ok(false)
    }

    pub fn node_edit_key(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        chord: &KeyChord,
    ) -> R<bool> {
        vector_gesture::key_down(self, editor, g, chord)
    }

    pub fn node_edit_align(&mut self, editor: &mut Editor, axis: &str, mode: &str) {
        vector_gesture::align(self, editor, axis, mode);
    }

    pub fn key_up(&mut self, editor: &mut Editor, g: &mut Graph, code: &str) -> R<bool> {
        self.update_modifier(editor, g, code, false)?;
        if code == "Space"
            && let Some(GestureDrag::Move(state)) = self.drag.as_mut()
        {
            state.keep_parents = false;
            return Ok(true);
        }
        Ok(false)
    }

    fn measurement_mode(&self, editor: &Editor) -> &'static str {
        let can_measure = self.pointer_inside
            && self.drag.is_none()
            && self.canvas.drag.is_none()
            && editor.view.active_tool == "SELECT"
            && !editor.state.selected_ids.is_empty()
            && editor.e6.editing_text_id.is_none()
            && editor.pen_shape().is_none();
        if self.alt_held && can_measure {
            if self.meta_held || self.control_held {
                "deep"
            } else {
                "shallow"
            }
        } else {
            "off"
        }
    }

    pub(crate) fn projected_node(&self, node: &SceneNode) -> SceneNode {
        let mut projected = node.clone();
        if let Some((id, angle)) = &self.canvas.rotation_preview
            && node.id.value() == Some(id)
        {
            projected.rotation = Field::Value(*angle);
        }
        projected
    }

    fn world_direction(&self, g: &Graph, node: &SceneNode, x: f64, y: f64) -> (f64, f64) {
        let m = g.world_matrix_of(&self.projected_node(node));
        (m[0] * x + m[1] * y, m[3] * x + m[4] * y)
    }

    pub(crate) fn local_point(
        &self,
        g: &Graph,
        node: &SceneNode,
        cx: f64,
        cy: f64,
    ) -> Option<(f64, f64)> {
        let m = g.world_matrix_of(&self.projected_node(node));
        invert(&m).map(|inverse| map_point(&inverse, cx, cy))
    }

    fn handle_cursor_angle(&self, g: &Graph, node: &SceneNode, handle: &str) -> f64 {
        let (bx, by) = match handle {
            "nw" => (1.0, 1.0),
            "ne" => (-1.0, 1.0),
            "se" => (-1.0, -1.0),
            "sw" => (1.0, -1.0),
            "n" => (0.0, 1.0),
            "e" => (1.0, 0.0),
            "s" => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
        let (dx, dy) = self.world_direction(g, node, bx, by);
        let angle = js_atan2(dy, dx) * 180.0 / std::f64::consts::PI;
        (angle + 360.0) % 360.0
    }

    fn resize_cursor_for_selection(
        &self,
        editor: &Editor,
        g: &Graph,
        p: &Pointer,
    ) -> Option<String> {
        let zoom = editor.view.place.zoom;
        for id in &editor.state.selected_ids {
            let Some(node) = g.node(id) else { continue };
            let resizes = node.type_.value().copied().is_none_or(layer_resizes)
                || handle_drags::scales_by_handles(node);
            if !resizes {
                continue;
            }
            let Some(local) = self.local_point(g, node, p.cx, p.cy) else {
                continue;
            };
            let rect = crate::handles::Rect {
                x: 0.0,
                y: 0.0,
                width: n(&node.width),
                height: n(&node.height),
            };
            if let Some(TransformZone::Resize(handle)) = transform_zone_at(local, rect, zoom)
                && !is_line_like(node)
            {
                return Some(build_resize_cursor(
                    self.handle_cursor_angle(g, node, handle),
                ));
            }
        }
        None
    }

    fn rotation_cursor_for_selection(
        &self,
        editor: &Editor,
        g: &Graph,
        p: &Pointer,
    ) -> Option<String> {
        if editor.state.selected_ids.len() != 1 {
            return None;
        }
        let id = &editor.state.selected_ids[0];
        let node = g.node(id)?;
        if !layer_rotates_node(node) {
            return None;
        }
        let zoom = editor.view.place.zoom;
        let local = self.local_point(g, node, p.cx, p.cy)?;
        let rect = crate::handles::Rect {
            x: 0.0,
            y: 0.0,
            width: n(&node.width),
            height: n(&node.height),
        };
        let Some(TransformZone::Rotate(corner)) = transform_zone_at(local, rect, zoom) else {
            return None;
        };
        let (vx, vy) = match corner {
            "nw" => (-1.0, -1.0),
            "ne" => (1.0, -1.0),
            "sw" => (-1.0, 1.0),
            _ => (1.0, 1.0),
        };
        let (dx, dy) = self.world_direction(g, node, vx, vy);
        let angle = js_atan2(dy, dx) * 180.0 / std::f64::consts::PI + 135.0;
        Some(build_rotation_cursor(angle))
    }

    fn shape_handle_hover_at(
        &self,
        editor: &Editor,
        g: &Graph,
        p: &Pointer,
        alt_key: bool,
    ) -> Option<ShapeHandleHover> {
        if editor.view.host.read_only
            || editor.view.active_tool != "SELECT"
            || editor.gradient_edit_state().is_some()
            || self.node_edit.is_some()
            || editor.state.selected_ids.len() != 1
            || editor.e6.editing_text_id.is_some()
            || editor.pen_shape().is_some()
        {
            return None;
        }
        let id = String::from_utf16_lossy(&editor.state.selected_ids[0].0);
        resolve_shape_handle_hover(
            g,
            &id,
            p.sx,
            p.sy,
            alt_key,
            crate::handles::Viewport {
                pan_x: editor.view.place.pan_x,
                pan_y: editor.view.place.pan_y,
                zoom: editor.view.place.zoom,
            },
        )
        .ok()
        .flatten()
    }

    fn hover_cursor(&self, editor: &Editor, g: &Graph, p: &Pointer) -> Option<String> {
        if editor.view.host.read_only {
            return None;
        }
        if handle_drags::line_end_at(editor, g, p.cx, p.cy).is_some() {
            return Some(move_cursor());
        }
        if let Some(cursor) = handle_drags::connector_line_cursor(self, editor, g, p.cx, p.cy) {
            return Some(cursor);
        }
        if let Some(cursor) = self.resize_cursor_for_selection(editor, g, p) {
            return Some(cursor);
        }
        self.rotation_cursor_for_selection(editor, g, p)
    }

    /// `refreshConnectorDrag` on keydown/keyup: Shift, Meta and Control re-attach a dragged end.
    pub fn refresh_connector_drag(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        key: &str,
        shift: bool,
        meta: bool,
        ctrl: bool,
    ) -> R<()> {
        if !matches!(key, "Shift" | "Meta" | "Control") {
            return Ok(());
        }
        let Some(pointer) = self.last_pointer else {
            return Ok(());
        };
        if let Some(GestureDrag::Handled(handled)) = &self.drag
            && let Handled::ConnectorEnd(drag) = &**handled
        {
            let drag_connector_id = Some(drag.connector_id.clone());
            editor.connector_endpoint_drag(
                g,
                pointer.cx,
                pointer.cy,
                AttachModifiers {
                    pin: meta || ctrl,
                    centre: shift,
                },
            )?;
            self.sync_connector_target(editor);
            if let Some(cid) = drag_connector_id {
                handle_drags::refresh_connector_routing(self, editor, g, &cid)?;
            }
        }
        if let Some(GestureDrag::ConnectorDraw(drag)) = self.drag.as_mut() {
            drag.x = pointer.cx;
            drag.y = pointer.cy;
            drag.pin = meta || ctrl;
            drag.centre = shift;
            drag.moved = drag.moved
                || is_past_pointer_drag_threshold(
                    drag.start_sx,
                    drag.start_sy,
                    pointer.sx,
                    pointer.sy,
                    POINTER_DRAG_START_THRESHOLD_PX,
                );
            if drag.moved {
                let mods = AttachModifiers {
                    pin: drag.pin,
                    centre: drag.centre,
                };
                let result = editor.connector_drag(g, pointer.cx, pointer.cy, mods);
                self.sync_connector_target(editor);
                result?;
            }
        }
        Ok(())
    }

    fn update_modifier(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        code: &str,
        held: bool,
    ) -> R<()> {
        if code == "AltLeft" || code == "AltRight" {
            self.alt_held = held;
        }
        if code == "MetaLeft" || code == "MetaRight" {
            self.meta_held = held;
        }
        if code == "ControlLeft" || code == "ControlRight" {
            self.control_held = held;
        }
        if code.starts_with("Alt") || code.starts_with("Meta") || code.starts_with("Control") {
            let mode = self.measurement_mode(editor);
            editor.set_measurement_mode(mode);
            if let Some(pointer) = self.last_pointer
                && self.drag.is_none()
                && self.canvas.drag.is_none()
                && editor.view.active_tool == "SELECT"
                && self.pointer_inside
            {
                let mut refreshed = pointer;
                let deep = mode == "deep" || self.meta_held || self.control_held;
                refreshed.meta = deep;
                refreshed.ctrl = false;
                self.hover_state(editor, g, &refreshed, false, true)?;
            }
        }
        Ok(())
    }
}

fn apply_view_indicator(editor: &mut Editor, indicator: Option<auto_layout::Indicator>) {
    editor.set_layout_insert_indicator(indicator.map(|indicator| InsertIndicator {
        parent_id: JsString::from(indicator.parent_id.as_str()),
        index: indicator.index as f64,
        x: indicator.x,
        y: indicator.y,
        length: indicator.length,
        direction: indicator.direction,
    }));
}

impl Gesture {
    fn move_move(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        d: &mut MoveState,
        p: &Pointer,
    ) -> R<()> {
        d.current_x = p.cx;
        d.current_y = p.cy;
        d.ignore_auto_layout = p.ctrl;
        if !d.drag_started {
            if !is_past_pointer_drag_threshold(
                d.start_screen_x,
                d.start_screen_y,
                p.sx,
                p.sy,
                POINTER_DRAG_START_THRESHOLD_PX,
            ) {
                return Ok(());
            }
            d.drag_started = true;
        }
        let (mut dx, mut dy) = lock_to_axis(p.cx - d.start_x, p.cy - d.start_y, p.shift);
        if !d.broke_from_auto_layout && self.keeps_own_auto_layout(d, dx, dy, p, editor, g)? {
            return Ok(());
        }
        let moving = moving_ids(d);
        let drop_target = if d.keep_parents {
            None
        } else {
            find_move_drop_target(
                g,
                p.cx,
                p.cy,
                &moving,
                &String::from_utf16_lossy(&editor.state.current_page_id.0),
            )?
        };
        d.absolute_insert_index =
            self.absolute_insert_index(d, drop_target.as_deref(), p.cx, p.cy, g, &moving)?;
        if let Some(target_id) = drop_target.clone()
            && g.node(&JsString::from(target_id.as_str()))
                .is_some_and(|target| layout_mode(target) != "NONE")
            && !d.ignore_auto_layout
        {
            let indicator = auto_layout::indicator_for_frame(g, &target_id, p.cx, p.cy, &moving)?;
            apply_view_indicator(editor, indicator);
            editor.set_overlay_id("setDropTarget", Some(JsString::from(target_id.as_str())));
            let mut first_applied: Option<(f64, f64)> = None;
            for orig in &d.originals {
                let preview_x = js_round(orig.x + dx);
                let preview_y = js_round(orig.y + dy);
                if first_applied.is_none() {
                    first_applied = Some((preview_x - orig.x, preview_y - orig.y));
                }
                g.update_node_position_preview(&orig.id, preview_x, preview_y)
                    .map_err(|e| e.to_string())?;
                editor.carry_free_ends(g, &orig.id, false)?;
            }
            if let Some((ax, ay)) = first_applied {
                d.applied_dx = ax;
                d.applied_dy = ay;
            }
            editor.request_repaint();
            return Ok(());
        }
        editor.set_layout_insert_indicator(None);
        let snap_originals: Vec<SnapOriginal> = d
            .originals
            .iter()
            .map(|orig| SnapOriginal {
                id: orig.id.clone(),
                x: orig.x,
                y: orig.y,
            })
            .collect();
        let zoom = editor.view.place.zoom;
        let grid = snap_grid_step(
            if editor.view.document_kind == "board" {
                16.0
            } else {
                1.0
            },
            self.snapping.half_pixel,
        );
        let (sdx, sdy, guides) = move_snap::apply_move_snap(
            g,
            &snap_originals,
            &editor.state.selected_ids,
            &editor.state.current_page_id,
            dx,
            dy,
            p.ctrl,
            self.snapping,
            zoom,
            grid,
        );
        self.guide_guides = guides;
        (dx, dy) = lock_to_axis(sdx, sdy, p.shift);
        d.applied_dx = dx;
        d.applied_dy = dy;
        for orig in &d.originals {
            g.update_node_position_preview(&orig.id, orig.x + dx, orig.y + dy)
                .map_err(|e| e.to_string())?;
            editor.carry_free_ends(g, &orig.id, false)?;
        }
        editor.set_overlay_id(
            "setDropTarget",
            drop_target.map(|id| JsString::from(id.as_str())),
        );
        editor.request_repaint();
        Ok(())
    }

    fn keeps_own_auto_layout(
        &mut self,
        d: &mut MoveState,
        dx: f64,
        dy: f64,
        p: &Pointer,
        editor: &mut Editor,
        g: &mut Graph,
    ) -> R<bool> {
        if let Some(flows) = d.flows.clone() {
            if self.drag_along_flows(d, &flows, dx, dy, editor, g)? {
                return Ok(true);
            }
            d.flow_slots = None;
        } else if let Some(parent_id) = d.auto_layout_parent_id.clone()
            && !d.ignore_auto_layout
        {
            let id = d
                .originals
                .first()
                .map(|orig| String::from_utf16_lossy(&orig.id.0));
            let block = FlowDrag {
                parent_id: String::from_utf16_lossy(&parent_id.0),
                ids: id.into_iter().collect(),
                others: Vec::new(),
                start: 0.0,
            };
            let bounds = flow_block_bounds(g, &block, dx, dy);
            if stays_in_auto_layout(g, &block.parent_id, bounds) {
                self.compute_auto_layout_indicator(d, p.cx, p.cy, editor, g)?;
                return Ok(true);
            }
        } else if d.auto_layout_parent_id.is_none() {
            return Ok(false);
        }
        d.broke_from_auto_layout = true;
        editor.set_layout_insert_indicator(None);
        Ok(false)
    }

    fn drag_along_flows(
        &mut self,
        d: &mut MoveState,
        flows: &[FlowDrag],
        dx: f64,
        dy: f64,
        editor: &mut Editor,
        g: &mut Graph,
    ) -> R<bool> {
        if d.ignore_auto_layout {
            return Ok(false);
        }
        for flow in flows {
            let bounds = flow_block_bounds(g, flow, dx, dy);
            if !stays_in_auto_layout(g, &flow.parent_id, bounds) {
                return Ok(false);
            }
        }
        let slots: Vec<f64> = flows
            .iter()
            .map(|flow| flow_slot(g, flow, dx, dy))
            .collect();
        let moved = flows
            .iter()
            .enumerate()
            .find(|(i, flow)| slots.get(*i).copied() != Some(flow.start))
            .map(|(i, _)| i);
        d.flow_slots = Some(slots);
        let Some(index) = moved else {
            editor.set_layout_insert_indicator(None);
            return Ok(true);
        };
        let flow = &flows[index];
        let Some(parent) = g.node(&JsString::from(flow.parent_id.as_str())).cloned() else {
            editor.set_layout_insert_indicator(None);
            return Ok(true);
        };
        let is_row = layout_mode(&parent) == "HORIZONTAL";
        let others: Vec<SceneNode> = flow
            .others
            .iter()
            .filter_map(|id| g.node(&JsString::from(id.as_str())).cloned())
            .collect();
        let parent_abs = g.absolute_position_of(&parent);
        let slot = d
            .flow_slots
            .as_ref()
            .and_then(|s| s.get(index))
            .copied()
            .unwrap_or(flow.start);
        let position = auto_layout::compute_indicator_position(
            g,
            &parent,
            (parent_abs.0, parent_abs.1),
            &others,
            slot as i64,
            is_row,
        );
        let padding_left = n(&parent.padding_left);
        let padding_right = n(&parent.padding_right);
        let padding_top = n(&parent.padding_top);
        let padding_bottom = n(&parent.padding_bottom);
        editor.set_layout_insert_indicator(Some(InsertIndicator {
            parent_id: parent.id.value().cloned().unwrap_or_default(),
            index: slot,
            x: if is_row {
                position
            } else {
                parent_abs.0 + padding_left
            },
            y: if is_row {
                parent_abs.1 + padding_top
            } else {
                position
            },
            length: if is_row {
                n(&parent.height) - padding_top - padding_bottom
            } else {
                n(&parent.width) - padding_left - padding_right
            },
            direction: if is_row { "VERTICAL" } else { "HORIZONTAL" },
        }));
        Ok(true)
    }

    fn compute_auto_layout_indicator(
        &self,
        d: &MoveState,
        cx: f64,
        cy: f64,
        editor: &mut Editor,
        g: &mut Graph,
    ) -> R<()> {
        let moving = moving_ids(d);
        let Some(parent_id) = d.auto_layout_parent_id.clone() else {
            editor.set_layout_insert_indicator(None);
            return Ok(());
        };
        let parent_id_str = String::from_utf16_lossy(&parent_id.0);
        let Some(parent) = g.node(&parent_id).cloned() else {
            editor.set_layout_insert_indicator(None);
            return Ok(());
        };
        if layout_mode(&parent) == "NONE" {
            editor.set_layout_insert_indicator(None);
            return Ok(());
        }
        let index = auto_layout::auto_layout_insert_index(g, &parent_id_str, cx, cy, &moving)?;
        let is_row = layout_mode(&parent) == "HORIZONTAL";
        let others: Vec<SceneNode> = g
            .get_children(&parent_id)
            .iter()
            .filter_map(|id| g.node(id).cloned())
            .filter(visible)
            .filter(|node| layout_positioning(node) != "ABSOLUTE")
            .filter(|node| !moving.contains(&String::from_utf16_lossy(&node_id(node).0)))
            .collect();
        let parent_abs = g.absolute_position_of(&parent);
        let position = auto_layout::compute_indicator_position(
            g,
            &parent,
            (parent_abs.0, parent_abs.1),
            &others,
            index,
            is_row,
        );
        let padding_left = n(&parent.padding_left);
        let padding_right = n(&parent.padding_right);
        let padding_top = n(&parent.padding_top);
        let padding_bottom = n(&parent.padding_bottom);
        editor.set_layout_insert_indicator(Some(InsertIndicator {
            parent_id: parent.id.value().cloned().unwrap_or_default(),
            index: index as f64,
            x: if is_row {
                position
            } else {
                parent_abs.0 + padding_left
            },
            y: if is_row {
                parent_abs.1 + padding_top
            } else {
                position
            },
            length: if is_row {
                n(&parent.height) - padding_top - padding_bottom
            } else {
                n(&parent.width) - padding_left - padding_right
            },
            direction: if is_row { "VERTICAL" } else { "HORIZONTAL" },
        }));
        Ok(())
    }

    fn absolute_insert_index(
        &self,
        d: &MoveState,
        target: Option<&str>,
        cx: f64,
        cy: f64,
        g: &mut Graph,
        moving: &[String],
    ) -> R<Option<f64>> {
        if !d.ignore_auto_layout {
            return Ok(None);
        }
        let Some(target_id) = target else {
            return Ok(None);
        };
        let Some(target_node) = g.node(&JsString::from(target_id)) else {
            return Ok(None);
        };
        if layout_mode(target_node) == "NONE" {
            return Ok(None);
        }
        if d.originals.iter().any(|orig| orig.parent_id == *target_id) {
            return Ok(Some(
                target_node.child_ids.value().map_or(0, |ids| ids.len()) as f64,
            ));
        }
        let index = auto_layout::auto_layout_insert_index(g, target_id, cx, cy, moving)?;
        Ok(Some(index as f64))
    }

    fn move_up(&mut self, editor: &mut Editor, g: &mut Graph, d: MoveState) -> R<()> {
        if !d.drag_started {
            editor.set_layout_insert_indicator(None);
            self.guide_guides.clear();
            editor.set_overlay_id("setDropTarget", None);
            if let Some(id) = d.select_on_click.clone() {
                editor.select(g, std::slice::from_ref(&id), false)?;
            }
            Self::deselect_clicked(&d, editor, g)?;
            return Ok(());
        }
        let indicator = editor.view.layout_insert_indicator.clone();
        editor.set_layout_insert_indicator(None);
        self.guide_guides.clear();

        if let Some(flows) = d.flows.clone()
            && d.flow_slots.is_some()
            && !d.broke_from_auto_layout
        {
            let slots = d.flow_slots.clone().unwrap_or_default();
            Self::drop_along_flows(&flows, &slots, editor, g)?;
            editor.set_overlay_id("setDropTarget", None);
            if Self::is_flow_click(&d, &flows, &slots) {
                Self::deselect_clicked(&d, editor, g)?;
            }
            return Ok(());
        }

        if let Some(indicator) = indicator {
            if distance(&d) < AUTO_LAYOUT_REORDER_CLICK_SLOP {
                if d.duplicated {
                    Self::discard_duplicates(&d, editor, g)?;
                    return Ok(());
                }
                editor.set_overlay_id("setDropTarget", None);
                Self::deselect_clicked(&d, editor, g)?;
                return Ok(());
            }
            let parent_id = indicator.parent_id.clone();
            let index = indicator.index;
            let ids: Vec<JsString> = d.originals.iter().map(|o| o.id.clone()).collect();
            editor.run_batch(g, &JsString::from("Reorder"), |e, g| {
                for id in &ids {
                    Self::reorder_in_auto_layout(e, g, id, &parent_id, index)?;
                }
                Ok(())
            })?;
            editor.set_overlay_id("setDropTarget", None);
            return Ok(());
        }

        let moved = has_moved(&d, g);
        if d.duplicated && !moved {
            Self::discard_duplicates(&d, editor, g)?;
            return Ok(());
        }
        if !moved && !d.duplicated && distance(&d) < AUTO_LAYOUT_REORDER_CLICK_SLOP {
            editor.set_overlay_id("setDropTarget", None);
            Self::deselect_clicked(&d, editor, g)?;
            return Ok(());
        }

        let label = if d.duplicated {
            JsString::from("Duplicate")
        } else {
            JsString::from("Move")
        };
        editor.run_batch(g, &label, |e, g| {
            if moved {
                Self::ignore_target_auto_layout(&d, e, g)?;
                restore_original_positions(&d, e, g)?;
                Self::apply_final_positions(&d, e, g)?;
                if !d.keep_parents {
                    Self::drop_moved_nodes(&d, e, g)?;
                }
                Self::lay_out_original_parents(&d, e, g)?;
            }
            if d.duplicated {
                Self::commit_duplicate_move(&d, e, g, d.duplicated_previous_selection.clone())?;
            } else if moved {
                Self::commit_move_with_reparent(&d, e, g)?;
            }
            if moved && !d.keep_parents {
                Self::place_absolute_drop(&d, e, g)?;
            }
            if moved {
                Self::fit_enclosing_groups(&d, e, g)?;
            }
            Ok(())
        })?;
        editor.set_overlay_id("setDropTarget", None);
        Ok(())
    }

    fn cancel_move(&mut self, editor: &mut Editor, g: &mut Graph, d: &MoveState) -> R<()> {
        if d.duplicated {
            for orig in d.originals.iter().rev() {
                g.delete_node(&orig.id).map_err(|e| e.to_string())?;
            }
            editor.select(g, &d.duplicated_previous_selection, false)?;
        } else {
            restore_original_positions(d, editor, g)?;
        }
        editor.set_overlay_id("setDropTarget", None);
        editor.request_render();
        self.guide_guides.clear();
        Ok(())
    }

    fn deselect_clicked(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
        if let Some(id) = &d.click_deselects_id
            && editor.state.selected_ids.contains(id)
        {
            editor.select(g, std::slice::from_ref(id), true)?;
        }
        Ok(())
    }

    fn discard_duplicates(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
        for orig in d.originals.iter().rev() {
            g.delete_node(&orig.id).map_err(|e| e.to_string())?;
        }
        let remaining: Vec<JsString> = d
            .duplicated_previous_selection
            .iter()
            .filter(|id| Some(*id) != d.click_deselects_id.as_ref())
            .cloned()
            .collect();
        editor.select(g, &remaining, false)?;
        editor.request_render();
        editor.set_overlay_id("setDropTarget", None);
        Ok(())
    }

    fn is_flow_click(d: &MoveState, flows: &[FlowDrag], slots: &[f64]) -> bool {
        let kept = flows
            .iter()
            .enumerate()
            .all(|(i, flow)| slots.get(i).copied() == Some(flow.start));
        kept && distance(d) < AUTO_LAYOUT_REORDER_CLICK_SLOP
    }

    fn drop_along_flows(
        flows: &[FlowDrag],
        slots: &[f64],
        editor: &mut Editor,
        g: &mut Graph,
    ) -> R<()> {
        editor.run_batch(g, &JsString::from("Reorder"), |e, g| {
            for (i, flow) in flows.iter().enumerate() {
                let slot = slots.get(i).copied().unwrap_or(flow.start);
                if slot == flow.start {
                    continue;
                }
                let order = flow_order(g, flow, slot);
                let order_ids: Vec<JsString> =
                    order.iter().map(|id| JsString::from(id.as_str())).collect();
                let parent = JsString::from(flow.parent_id.as_str());
                e.set_child_order(g, &parent, &order_ids, &JsString::from("Reorder"))?;
            }
            Ok(())
        })
    }

    fn ignore_target_auto_layout(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let target_id = editor.view.drop_target_id.clone();
        let Some(target) = target_id.and_then(|id| g.node(&id).cloned()) else {
            return Ok(());
        };
        if d.keep_parents || !d.ignore_auto_layout || layout_mode(&target) == "NONE" {
            return Ok(());
        }
        for orig in &d.originals {
            let Some(node) = g.node(&orig.id) else {
                continue;
            };
            if layout_positioning(node) == "ABSOLUTE" {
                continue;
            }
            editor.update_node_with_undo(
                g,
                &orig.id,
                &NodePatch(vec![NodeField::Layoutpositioning(Slot::Value(
                    scene_graph::types::SceneNodeLayoutPositioning::Absolute,
                ))]),
                JsString::from("Ignore auto layout"),
            )?;
        }
        Ok(())
    }

    fn is_leaving_auto_layout(d: &MoveState, id: &JsString, editor: &Editor, g: &Graph) -> bool {
        let node = g.node(id);
        let parent = node.and_then(parent_of).and_then(|pid| g.node(&pid));
        if d.keep_parents {
            return false;
        }
        let Some(parent) = parent else { return false };
        if layout_mode(parent) == "NONE" {
            return false;
        }
        if node.is_some_and(|node| layout_positioning(node) == "ABSOLUTE") {
            return false;
        }
        let target = editor
            .view
            .drop_target_id
            .clone()
            .unwrap_or_else(|| editor.state.current_page_id.clone());
        target != node_id(parent)
    }

    fn apply_final_positions(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
        for orig in &d.originals {
            let x = orig.x + d.applied_dx;
            let y = orig.y + d.applied_dy;
            if Self::is_leaving_auto_layout(d, &orig.id, editor, g) {
                g.update_node(&orig.id, patch_xy(x, y))
                    .map_err(|e| e.to_string())?;
            } else {
                editor.update_node(g, &orig.id, &patch_xy(x, y))?;
            }
        }
        Ok(())
    }

    fn drop_moved_nodes(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let ids = moving_ids(d);
        let target_id = editor
            .view
            .drop_target_id
            .as_ref()
            .map(|id| String::from_utf16_lossy(&id.0));
        let page_id = String::from_utf16_lossy(&editor.state.current_page_id.0);
        let Some(moving) =
            crate::moving::reparent_dropped_nodes(g, &ids, target_id.as_deref(), &page_id)
        else {
            return Ok(());
        };
        let target = JsString::from(target_id.as_deref().unwrap_or(page_id.as_str()));
        let moving_ids: Vec<JsString> = moving
            .iter()
            .map(|id| JsString::from(id.as_str()))
            .collect();
        editor.reparent_nodes(g, &moving_ids, &target)?;
        for id in &moving_ids {
            if g.node(id).is_some_and(|node| kind_of(node) == "SECTION") {
                editor.adopt_covered_layers(g, id)?;
            }
        }
        Ok(())
    }

    fn lay_out_original_parents(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let mut parents: Vec<JsString> = Vec::new();
        for orig in &d.originals {
            if !parents.contains(&orig.parent_id) {
                parents.push(orig.parent_id.clone());
            }
        }
        for parent in parents {
            if g.node(&parent)
                .is_some_and(|node| layout_mode(node) != "NONE")
            {
                editor.run_layout_for_node(g, &parent)?;
            }
        }
        Ok(())
    }

    fn place_absolute_drop(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let Some(target_id) = editor.view.drop_target_id.clone() else {
            return Ok(());
        };
        let Some(index) = d.absolute_insert_index else {
            return Ok(());
        };
        let ids: Vec<JsString> = d
            .originals
            .iter()
            .filter(|orig| {
                g.node(&orig.id)
                    .is_some_and(|node| parent_of(node) == Some(target_id.clone()))
            })
            .map(|orig| orig.id.clone())
            .collect();
        for (offset, id) in ids.iter().enumerate() {
            editor.reorder_child_with_undo(g, id, &target_id, index + offset as f64)?;
        }
        Ok(())
    }

    fn commit_move_with_reparent(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
        for orig in &d.originals {
            core_editor::assert_node_editable(g, &orig.id)?;
        }
        let originals: Vec<(JsString, f64, f64, JsString, Option<f64>)> = d
            .originals
            .iter()
            .map(|orig| {
                (
                    orig.id.clone(),
                    orig.x,
                    orig.y,
                    orig.parent_id.clone(),
                    orig.index,
                )
            })
            .collect();
        let mut finals: Vec<(JsString, f64, f64, JsString, Option<f64>)> = Vec::new();
        for orig in &d.originals {
            let Some(node) = g.node(&orig.id) else {
                continue;
            };
            let parent_id = parent_of(node).unwrap_or_else(|| editor.state.current_page_id.clone());
            let index = index_in_parent(g, &parent_id, &orig.id);
            finals.push((orig.id.clone(), n(&node.x), n(&node.y), parent_id, index));
        }
        let mut parents: Vec<JsString> = Vec::new();
        for (.., parent, _) in originals.iter().chain(finals.iter()) {
            if !parents.contains(parent) {
                parents.push(parent.clone());
            }
        }
        let mut fits = Vec::new();
        for parent in &parents {
            if g.node(parent)
                .is_some_and(|node| layout_mode(node) == "NONE")
            {
                let mut count = 0.0;
                if let Some(fit) = g
                    .fit_enclosing_groups(std::slice::from_ref(parent), &mut count)
                    .map_err(|e| e.to_string())?
                {
                    fits.push(fit);
                }
            }
        }
        let place = |e: &mut Editor,
                     g: &mut Graph,
                     places: &[(JsString, f64, f64, JsString, Option<f64>)]|
         -> R<()> {
            let mut ordered = places.to_vec();
            ordered.sort_by(|a, b| (a.4.unwrap_or(0.0)).total_cmp(&(b.4.unwrap_or(0.0))));
            for (id, x, y, parent, index) in &ordered {
                g.reparent_node(id, parent).map_err(|e| e.to_string())?;
                if let Some(index) = index
                    && *index >= 0.0
                {
                    g.insert_child_at(id, parent, *index)
                        .map_err(|e| e.to_string())?;
                }
                g.update_node(id, patch_xy(*x, *y))
                    .map_err(|e| e.to_string())?;
            }
            for (id, ..) in places {
                e.run_layout_for_node(g, id)?;
            }
            Ok(())
        };
        let forward_fits = fits.clone();
        let inverse_fits = fits;
        editor.push_undo_entry(
            g,
            &JsString::from("Move"),
            move |e, g| {
                place(e, g, &finals)?;
                for fit in &forward_fits {
                    g.redo_group_fit(fit).map_err(|e| e.to_string())?;
                }
                Ok(())
            },
            move |e, g| {
                for fit in &inverse_fits {
                    g.undo_group_fit(fit).map_err(|e| e.to_string())?;
                }
                place(e, g, &originals)
            },
        );
        Ok(())
    }

    fn snapshot_subtrees(
        g: &Graph,
        roots: &[JsString],
    ) -> Vec<(JsString, Vec<(JsString, SceneNode)>)> {
        fn visit(g: &Graph, id: &JsString, out: &mut Vec<(JsString, SceneNode)>) {
            if let Some(node) = g.node(id) {
                out.push((id.clone(), node.clone()));
                for child in g.get_children(id) {
                    visit(g, &child, out);
                }
            }
        }
        roots
            .iter()
            .map(|root| {
                let mut nodes = Vec::new();
                visit(g, root, &mut nodes);
                (root.clone(), nodes)
            })
            .collect()
    }

    fn restore_subtree(
        g: &mut Graph,
        root: &JsString,
        snapshot: &[(JsString, SceneNode)],
    ) -> R<()> {
        let Some((_, first)) = snapshot.first() else {
            return Ok(());
        };
        let parent = parent_of(first)
            .unwrap_or_else(|| g.get_pages(false).first().cloned().unwrap_or_default());
        for (id, node) in snapshot {
            if g.node(id).is_some() {
                continue;
            }
            let kind = kind_of(node).to_owned();
            let mut patch = to_patch(node);
            patch
                .0
                .retain(|field| !matches!(field, NodeField::Childids(_)));
            if id == root {
                g.create_node_with_id(id, &kind, Some(&parent), &patch)
                    .map_err(|e| e.to_string())?;
            } else {
                let child_parent = parent_of(node).unwrap_or_else(|| root.clone());
                let fresh = g
                    .create_node_with_id(id, &kind, Some(&child_parent), &patch)
                    .map_err(|e| e.to_string())?;
                let _ = fresh;
            }
        }
        Ok(())
    }

    fn commit_duplicate_move(
        d: &MoveState,
        editor: &mut Editor,
        g: &mut Graph,
        previous_selection: Vec<JsString>,
    ) -> R<()> {
        let roots: Vec<JsString> = d.originals.iter().map(|o| o.id.clone()).collect();
        let snapshots = Self::snapshot_subtrees(g, &roots);
        let next_selection: Vec<JsString> =
            snapshots.iter().map(|(root, _)| root.clone()).collect();
        let forward_roots = roots.clone();
        let forward_snapshots = snapshots.clone();
        let inverse_roots = roots;
        editor.push_undo_entry(
            g,
            &JsString::from("Duplicate"),
            move |e, g| {
                for (root, snapshot) in &forward_snapshots {
                    if g.node(root).is_none() {
                        Self::restore_subtree(g, root, snapshot)?;
                        e.run_layout_for_node(g, root)?;
                    }
                }
                e.set_selected_ids(forward_roots.clone());
                Ok(())
            },
            move |e, g| {
                for root in inverse_roots.iter().rev() {
                    if g.node(root).is_some() {
                        g.delete_node(root).map_err(|err| err.to_string())?;
                    }
                }
                e.set_selected_ids(previous_selection.clone());
                Ok(())
            },
        );
        editor.set_selected_ids(next_selection);
        Ok(())
    }

    fn fit_enclosing_groups(d: &MoveState, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let mut parents: Vec<JsString> = Vec::new();
        for orig in &d.originals {
            if !parents.contains(&orig.parent_id) {
                parents.push(orig.parent_id.clone());
            }
            if let Some(parent) = g.node(&orig.id).and_then(parent_of)
                && !parents.contains(&parent)
            {
                parents.push(parent);
            }
        }
        let mut fits = Vec::new();
        for parent in &parents {
            let mut count = 0.0;
            if let Some(fit) = g
                .fit_enclosing_groups(std::slice::from_ref(parent), &mut count)
                .map_err(|e| e.to_string())?
            {
                fits.push(fit);
            }
        }
        if fits.is_empty() {
            return Ok(());
        }
        // The fit is already applied; the step replays it on redo and undoes it on undo.
        let forward = fits.clone();
        let inverse = fits;
        editor.push_undo_entry(
            g,
            &JsString::from("Fit groups"),
            move |e, g| {
                for fit in &forward {
                    g.redo_group_fit(fit).map_err(|err| err.to_string())?;
                }
                let _ = e;
                Ok(())
            },
            move |e, g| {
                for fit in &inverse {
                    g.undo_group_fit(fit).map_err(|err| err.to_string())?;
                }
                let _ = e;
                Ok(())
            },
        );
        Ok(())
    }

    fn reorder_in_auto_layout(
        editor: &mut Editor,
        g: &mut Graph,
        node_id: &JsString,
        parent_id: &JsString,
        insert_index: f64,
    ) -> R<()> {
        let Some(parent) = g.node(parent_id).cloned() else {
            return Ok(());
        };
        if layout_mode(&parent) == "NONE" {
            return Ok(());
        }
        let Some(node) = g.node(node_id).cloned() else {
            return Ok(());
        };
        let orig_parent = parent_of(&node).unwrap_or_else(|| editor.state.current_page_id.clone());
        let orig_x = n(&node.x);
        let orig_y = n(&node.y);
        let orig_index = index_in_parent(g, &orig_parent, node_id).unwrap_or(-1.0);
        let forward_node = node_id.clone();
        let forward_parent = parent_id.clone();
        let inverse_node = node_id.clone();
        let inverse_parent = orig_parent.clone();
        let forward_parent2 = parent_id.clone();
        let inverse_orig_parent = orig_parent.clone();
        let inverse_parent2 = parent_id.clone();
        let do_reorder = |e: &mut Editor,
                          g: &mut Graph,
                          id: &JsString,
                          parent: &JsString,
                          index: f64|
         -> R<()> {
            if let Some(node) = g.node(id).cloned() {
                let node_parent =
                    parent_of(&node).unwrap_or_else(|| e.state.current_page_id.clone());
                if node_parent != *parent
                    && let Some(current) = g.node(id).cloned()
                    && let Some(parent_node) = g.node(parent).cloned()
                {
                    let abs_pos = g.absolute_position_of(&current);
                    let parent_abs = g.absolute_position_of(&parent_node);
                    g.update_node(
                        id,
                        patch_xy(abs_pos.0 - parent_abs.0, abs_pos.1 - parent_abs.1),
                    )
                    .map_err(|err| err.to_string())?;
                }
            }
            g.insert_child_at(id, parent, index)
                .map_err(|err| err.to_string())?;
            e.run_layout_for_parents(g, std::slice::from_ref(parent))?;
            Ok(())
        };
        editor.run_batch(g, &JsString::from("Reorder"), |e, g| {
            do_reorder(e, g, node_id, parent_id, insert_index)?;
            e.push_undo_entry(
                g,
                &JsString::from("Reorder"),
                move |e, g| do_reorder(e, g, &forward_node, &forward_parent, insert_index),
                move |e, g| {
                    g.insert_child_at(
                        &inverse_node,
                        &inverse_orig_parent,
                        if orig_index >= 0.0 { orig_index } else { 0.0 },
                    )
                    .map_err(|err| err.to_string())?;
                    g.update_node(&inverse_node, patch_xy(orig_x, orig_y))
                        .map_err(|err| err.to_string())?;
                    e.run_layout_for_parents(
                        g,
                        &[inverse_orig_parent.clone(), inverse_parent2.clone()],
                    )?;
                    let _ = &inverse_parent;
                    Ok(())
                },
            );
            let _ = &forward_parent2;
            Ok(())
        })?;
        Ok(())
    }
}
