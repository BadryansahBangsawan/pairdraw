//! The canvas pointer input of the Vue app (`packages/vue/src/canvas/useCanvasInput.ts` and the
//! `shared/input` and `canvas/transform` units it calls), for the native app (slice U2).
//!
//! A press goes to the active tool ([`CanvasInput::press`], `pressCanvasTool`), the pointer then
//! moves the drag the press started ([`CanvasInput::move_to`], `moveDrag`), and the release
//! commits it ([`CanvasInput::release`], `onMouseUp`). The ported drags:
//!
//! - `draw` (`shared/input/draw.ts`): Frame, Section, Slice, Rectangle, Ellipse, Line, Polygon,
//!   Star and Text, with Shift (square, 45° line) and the click sizes of `settleDrawnSize`.
//! - `move` (`shared/input/move/drag.ts`, `move/snap.ts`): the 3 px start threshold, the Shift
//!   axis lock, snapping to the parent's visible children (`computeSnap`), one `Move` step.
//! - `resize` (`shared/input/resize.ts`, `resize/rect.ts`, `resize/start.ts`): the handles of
//!   `transformZoneAt`, Shift keeps the ratio, Alt resizes about the centre, one `Resize` step.
//! - `rotate` (`canvas/transform/rotation.ts`): the top stalk and the corner zones, Shift snaps
//!   to 15°, one `Rotate` step.
//! - `marquee` (`canvas/transform/marquee.ts`): the scope's children it touches (enclosed for
//!   frames on the page), ⌘/Ctrl for the deepest layers, a click on a section selects it.
//! - `pan` (`canvas/transform/pan.ts`, `shared/input/pan/drag.ts`): the Hand tool, the middle
//!   button and Space.
//!
//! Text typed into a new or edited text layer goes through [`TextSession`] (the caret and range of
//! `text/editor.ts`) and is recorded on commit as `recordTextEdit` does (`editor/text.ts`).
//!
//! Not ported (the press falls through to the plain behaviour): gradient, image crop, shape,
//! auto-layout, connector, line-end and sticky handles; frame and section title labels; Alt-drag
//! duplicate; drops into auto layout and reparenting on move; resize of constrained children.

use scene_graph::matrix::{Mat3, invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{Bounds, js_max};
use scene_graph::scene::extra::paragraph_styles_after_text_change;
use scene_graph::scene::snap::{DEFAULT_SNAP_THRESHOLD, SnapGuide, compute_snap};
use scene_graph::scene::values::{bool_truthy, num};
use scene_graph::types::{
    Field, JsString, NodeField, NodePatch, SceneNode, Slot, StyleRun, TextAutoResize,
    TextParagraphStyle,
};

use crate::e5::pen::PenDragOptions;
use crate::{Act, Editor, R};
use ferrigura_jsmath::node::hypot;
use scene_graph::scene::undo::Program;

/// `POINTER_DRAG_START_THRESHOLD_PX` (`shared/input/drag-threshold.ts:1`).
pub const DRAG_START_THRESHOLD_PX: f64 = 3.0;
/// `LAYER_HIT_PAD` (`core/src/constants.ts:302`).
pub const LAYER_HIT_PAD: f64 = 3.5;
/// `HANDLE_HIT_RADIUS` (`constants.ts:300`).
pub const HANDLE_HIT_RADIUS: f64 = 6.0;
/// `ROTATION_HANDLE_DISTANCE` (`constants.ts:303`).
pub const ROTATION_HANDLE_DISTANCE: f64 = 24.0;
/// `PEN_CLOSE_THRESHOLD` (`core/constants.ts`): screen pixels from the first vertex that close.
const PEN_CLOSE_THRESHOLD: f64 = 8.0;
/// `ROTATION_SNAP_DEGREES` (`constants.ts:299`).
pub const ROTATION_SNAP_DEGREES: f64 = 15.0;
/// `DEFAULT_TEXT_WIDTH`, `DEFAULT_TEXT_HEIGHT` (`constants.ts:304`).
pub const DEFAULT_TEXT_WIDTH: f64 = 200.0;
pub const DEFAULT_TEXT_HEIGHT: f64 = 24.0;
/// `AUTO_LAYOUT_REORDER_CLICK_SLOP` (`move/drag.ts:20`).
const CLICK_SLOP: f64 = 3.0;
/// `LINE_ANGLE_STEP` (`draw.ts:68`).
const LINE_ANGLE_STEP: f64 = 45.0;
/// `STICKY_SIZE` (`scene-graph/generated/sticky.ts:13`).
pub const STICKY_SIZE: f64 = 240.0;
/// `CLICK_SIZE` (`shared/input/sticky/draw.ts:12`): a drag shorter than this either way is a click.
const STICKY_CLICK_SIZE: f64 = 2.0;
/// `ZOOM_TOOL_STEP` (`canvas/zoom/input.ts:11`): how far one zoom-tool click zooms in or out.
pub const ZOOM_TOOL_STEP: f64 = 2.0;

/// One pointer event on the canvas: canvas (`cx`, `cy`) and screen (`sx`, `sy`) coordinates, the
/// DOM button (0 left, 1 middle, 2 right) and the modifiers held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    pub cx: f64,
    pub cy: f64,
    pub sx: f64,
    pub sy: f64,
    pub button: u8,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    pub ctrl: bool,
}

impl Pointer {
    fn deep(&self) -> bool {
        self.meta || self.ctrl
    }
}

/// A resize handle (`HandlePosition`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}

impl Handle {
    /// Every handle, in `HandlePosition` order.
    pub const ALL: [Handle; 8] = [
        Handle::Nw,
        Handle::N,
        Handle::Ne,
        Handle::E,
        Handle::Se,
        Handle::S,
        Handle::Sw,
        Handle::W,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Handle::Nw => "nw",
            Handle::N => "n",
            Handle::Ne => "ne",
            Handle::E => "e",
            Handle::Se => "se",
            Handle::S => "s",
            Handle::Sw => "sw",
            Handle::W => "w",
        }
    }
    fn west(self) -> bool {
        matches!(self, Handle::Nw | Handle::Sw | Handle::W)
    }
    fn east(self) -> bool {
        matches!(self, Handle::Ne | Handle::Se | Handle::E)
    }
    fn top(self) -> bool {
        matches!(self, Handle::Nw | Handle::N | Handle::Ne)
    }
    fn bottom(self) -> bool {
        matches!(self, Handle::Sw | Handle::S | Handle::Se)
    }
    fn edge(self) -> bool {
        matches!(self, Handle::N | Handle::S | Handle::E | Handle::W)
    }
}

/// A rectangle (`Rect`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// `DragDraw`.
#[derive(Clone, Debug)]
pub struct DrawDrag {
    pub node_id: JsString,
    pub start_x: f64,
    pub start_y: f64,
    pub to_local: Mat3,
    pub line: bool,
    pub snap: bool,
}

/// `DragMove`.
#[derive(Clone, Debug)]
pub struct MoveDrag {
    pub start_x: f64,
    pub start_y: f64,
    pub current_x: f64,
    pub current_y: f64,
    pub applied_dx: f64,
    pub applied_dy: f64,
    pub start_screen_x: f64,
    pub start_screen_y: f64,
    pub drag_started: bool,
    /// Every moved layer and where it was: `(id, x, y, parent)`.
    pub originals: Vec<(JsString, f64, f64, JsString)>,
    pub select_on_click: Option<JsString>,
    pub click_deselects_id: Option<JsString>,
}

/// `DragResize`.
#[derive(Clone, Debug)]
pub struct ResizeDrag {
    pub handle: Handle,
    pub node_id: JsString,
    pub start_x: f64,
    pub start_y: f64,
    pub orig: Rect,
    pub applied: Rect,
}

/// `DragRotate`.
#[derive(Clone, Debug)]
pub struct RotateDrag {
    pub node_id: JsString,
    pub center_x: f64,
    pub center_y: f64,
    pub start_angle: f64,
    pub orig_rotation: f64,
    pub rotation_direction: f64,
}

/// `DragMarquee`.
#[derive(Clone, Debug)]
pub struct MarqueeDrag {
    pub start_x: f64,
    pub start_y: f64,
    pub container_id: Option<JsString>,
    pub select_on_click: Option<JsString>,
}

/// `DragPan`.
#[derive(Clone, Debug)]
pub struct PanDrag {
    pub start_screen_x: f64,
    pub start_screen_y: f64,
    pub start_pan_x: f64,
    pub start_pan_y: f64,
}

/// `DragStickyDraw` (`shared/input/sticky/draw.ts:23`): the note grows from the press corner.
#[derive(Clone, Debug)]
pub struct StickyDrawDrag {
    pub sticky_id: JsString,
    pub start_x: f64,
    pub start_y: f64,
    pub to_local: Mat3,
    /// `subtree(editor, sticky)`: the note and every layer in it, as they were made.
    pub originals: Vec<(JsString, SceneNode)>,
    pub size: f64,
    pub shown_scale: f64,
    pub shown_position: (f64, f64),
}

/// `DragZoom` (`canvas/zoom/input.ts:29`): a zoom-tool press, dragged out to an area.
#[derive(Clone, Debug)]
pub struct ZoomDrag {
    pub start_cx: f64,
    pub start_cy: f64,
    pub start_sx: f64,
    pub start_sy: f64,
    pub alt: bool,
    pub area: Option<Rect>,
}

/// `pen-drag` (`pen/drag.ts:10`): the tangent a press on the pen pulls out.
#[derive(Clone, Debug)]
pub struct PenDrag {
    pub start_x: f64,
    pub start_y: f64,
    /// `modifierMode`: `default`, `continuous` (⌘/Ctrl) or `independent` (Alt).
    pub modifier_mode: &'static str,
    pub frozen_opposite: Option<(f64, f64)>,
    pub space_down: bool,
    pub space_start_x: f64,
    pub space_start_y: f64,
    pub knot_start_x: f64,
    pub knot_start_y: f64,
}

/// The drag a press started (`DragState`).
#[derive(Clone, Debug)]
pub enum Drag {
    Pen(PenDrag),
    Pencil,
    Draw(DrawDrag),
    Move(MoveDrag),
    Resize(ResizeDrag),
    Rotate(RotateDrag),
    Marquee(MarqueeDrag),
    Pan(PanDrag),
    StickyDraw(StickyDrawDrag),
    Zoom(ZoomDrag),
}

impl Drag {
    pub fn kind(&self) -> &'static str {
        match self {
            Drag::Draw(_) => "draw",
            Drag::Move(_) => "move",
            Drag::Resize(_) => "resize",
            Drag::Rotate(_) => "rotate",
            Drag::Marquee(_) => "marquee",
            Drag::Pan(_) => "pan",
            Drag::Pen(_) => "pen-drag",
            Drag::Pencil => "pencil-drag",
            Drag::StickyDraw(_) => "sticky-draw",
            Drag::Zoom(_) => "zoom",
        }
    }
}

/// The text being typed (`TextEditor`'s state): the text, the caret and the range anchor, in
/// UTF-16 units as the TS editor counts them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextSession {
    pub node_id: JsString,
    pub text: Vec<u16>,
    pub cursor: usize,
    pub anchor: usize,
    /// The text, width and height the edit started from (`createTextEditSession`).
    pub before_text: Vec<u16>,
    pub before_width: f64,
    pub before_height: f64,
    /// Text being composed by an input method, shown at the caret and not yet typed.
    pub preedit: String,
}

/// The style runs after the text being typed goes from `before` to `after`, as the canvas's
/// typing handlers move them (editing.ts): typing or pasting over the selection `range` (or at
/// the caret) is `runsAfterTyping`; deleting the selection is `adjustRunsForDelete` over it;
/// Backspace or Delete of one character at the caret drops one unit before or after it, as
/// `deleteText` does even for a character of several units. Any other change is read as one
/// replacement where the two texts differ.
pub fn runs_after_text_change(
    runs: &[StyleRun],
    before: &[u16],
    range: (usize, usize),
    cursor: usize,
    after: &[u16],
) -> Vec<StyleRun> {
    use crate::e6::{adjust_runs_for_delete, runs_after_typing};
    let (old, new) = (before.len(), after.len());
    let (start, end) = (range.0.min(old), range.1.min(old));
    let kept = |from: usize, to: usize, typed: usize| {
        after.len() == from + typed + (old - to)
            && after[..from] == before[..from]
            && after[from + typed..] == before[to..]
    };
    let typing = |from: usize, to: usize, typed: usize| {
        if typed == 0 {
            adjust_runs_for_delete(runs, from as f64, (to - from) as f64)
        } else {
            runs_after_typing(runs, old as f64, from as f64, to as f64, typed as f64)
        }
    };
    // Typing or pasting over the selection, or at the caret; or deleting the selection.
    if let Some(typed) = (new + (end - start)).checked_sub(old)
        && (end > start || typed > 0)
        && kept(start, end, typed)
    {
        return typing(start, end, typed);
    }
    if end == start && new < old {
        let removed = old - new;
        let text = String::from_utf16_lossy(before);
        let cursor = cursor.min(old);
        // Backspace: one character before the caret.
        if cursor >= removed && kept(cursor - removed, cursor, 0) {
            let one =
                core_text::graphemes::previous_grapheme_boundary(&text, cursor) == cursor - removed;
            return if one {
                adjust_runs_for_delete(runs, (cursor - 1) as f64, 1.0)
            } else {
                adjust_runs_for_delete(runs, (cursor - removed) as f64, removed as f64)
            };
        }
        // Delete: one character after it.
        if cursor + removed <= old && kept(cursor, cursor + removed, 0) {
            let one =
                core_text::graphemes::next_grapheme_boundary(&text, cursor) == cursor + removed;
            return adjust_runs_for_delete(
                runs,
                cursor as f64,
                if one { 1.0 } else { removed as f64 },
            );
        }
    }
    let prefix = before.iter().zip(after).take_while(|(a, b)| a == b).count();
    let room = old.min(new) - prefix;
    let suffix = before[prefix..]
        .iter()
        .rev()
        .zip(after[prefix..].iter().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    typing(prefix, old - suffix, new - suffix - prefix)
}

impl TextSession {
    pub fn has_selection(&self) -> bool {
        self.cursor != self.anchor
    }
    pub fn range(&self) -> (usize, usize) {
        (self.cursor.min(self.anchor), self.cursor.max(self.anchor))
    }
    /// The text as a Rust string (lossy on lone surrogates).
    pub fn string(&self) -> String {
        String::from_utf16_lossy(&self.text)
    }
    /// Replaces the range (or inserts at the caret) with `typed`.
    pub fn insert(&mut self, typed: &str) {
        let (from, to) = self.range();
        let units: Vec<u16> = typed.encode_utf16().collect();
        self.text.splice(from..to, units.iter().copied());
        self.cursor = from + units.len();
        self.anchor = self.cursor;
    }
    /// Backspace: the range, or the character before the caret (a surrogate pair whole).
    pub fn delete_backward(&mut self) {
        if self.has_selection() {
            self.insert("");
            return;
        }
        if self.cursor == 0 {
            return;
        }
        let mut from = self.cursor - 1;
        if from > 0 && is_low_surrogate(self.text[from]) && is_high_surrogate(self.text[from - 1]) {
            from -= 1;
        }
        self.text.drain(from..self.cursor);
        self.cursor = from;
        self.anchor = from;
    }
    /// Delete: the range, or the character after the caret.
    pub fn delete_forward(&mut self) {
        if self.has_selection() {
            self.insert("");
            return;
        }
        if self.cursor >= self.text.len() {
            return;
        }
        let mut to = self.cursor + 1;
        if to < self.text.len() && is_high_surrogate(self.text[self.cursor]) {
            to += 1;
        }
        self.text.drain(self.cursor..to);
    }
    /// Moves the caret one character left or right; Shift extends the range.
    pub fn step(&mut self, forward: bool, extend: bool) {
        let next = if !extend && self.has_selection() {
            if forward {
                self.range().1
            } else {
                self.range().0
            }
        } else if forward {
            let mut next = (self.cursor + 1).min(self.text.len());
            if next < self.text.len() && is_low_surrogate(self.text[next]) {
                next += 1;
            }
            next
        } else {
            let mut next = self.cursor.saturating_sub(1);
            if next > 0 && is_low_surrogate(self.text[next]) {
                next -= 1;
            }
            next
        };
        self.cursor = next;
        if !extend {
            self.anchor = next;
        }
    }
    /// Home/End (and ⌘←/⌘→ on one line); Shift extends.
    pub fn to_end(&mut self, end: bool, extend: bool) {
        self.cursor = if end { self.text.len() } else { 0 };
        if !extend {
            self.anchor = self.cursor;
        }
    }
    /// `moveToLineStart` / `moveToLineEnd` (Home, End): the caret goes to the edge of its line
    /// (lines end at `\n`; soft wraps are not lines here).
    pub fn to_line_edge(&mut self, end: bool, extend: bool) {
        let newline = u16::from(b'\n');
        self.cursor = if end {
            self.text[self.cursor..]
                .iter()
                .position(|unit| *unit == newline)
                .map_or(self.text.len(), |at| self.cursor + at)
        } else {
            self.text[..self.cursor]
                .iter()
                .rposition(|unit| *unit == newline)
                .map_or(0, |at| at + 1)
        };
        if !extend {
            self.anchor = self.cursor;
        }
    }
    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.cursor = self.text.len();
    }
}

fn is_high_surrogate(unit: u16) -> bool {
    (0xD800..0xDC00).contains(&unit)
}

fn is_low_surrogate(unit: u16) -> bool {
    (0xDC00..0xE000).contains(&unit)
}

/// Snapping settings (Settings › Editor; `state.snappingPreferences`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapping {
    /// `snappingPreferences.geometry`: pen points line up with the path's vertices.
    pub geometry: bool,
    pub objects: bool,
    pub pixel_grid: bool,
    pub half_pixel: bool,
}

impl Default for Snapping {
    fn default() -> Self {
        Snapping {
            geometry: true,
            objects: true,
            pixel_grid: true,
            half_pixel: false,
        }
    }
}

/// The canvas input of one editor: the drag in progress and the feedback it shows.
#[derive(Clone, Debug, Default)]
pub struct CanvasInput {
    pub drag: Option<Drag>,
    /// `state.snapGuides`: the alignment lines a move snapped to.
    pub snap_guides: Vec<SnapGuide>,
    /// `state.rotationPreview`: the angle a rotation drag shows before it commits.
    pub rotation_preview: Option<(JsString, f64)>,
    pub snapping: Snapping,
    /// Space held: a press pans (`useSpaceHeld`).
    pub space_held: bool,
    /// The text layer being typed into.
    pub text: Option<TextSession>,
    /// `state.hoveredNodeId`: the layer under a pointer that is not dragging.
    pub hovered: Option<JsString>,
}

fn n(field: &Field<f64>) -> f64 {
    num(field)
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |k| k.as_str())
}

fn node_id(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn parent_of(node: &SceneNode) -> Option<JsString> {
    node.parent_id.value().and_then(Option::clone)
}

fn patch(fields: Vec<NodeField>) -> NodePatch {
    NodePatch(fields)
}

fn rect_patch(r: Rect) -> NodePatch {
    patch(vec![
        NodeField::X(Slot::Value(r.x)),
        NodeField::Y(Slot::Value(r.y)),
        NodeField::Width(Slot::Value(r.width)),
        NodeField::Height(Slot::Value(r.height)),
    ])
}

fn node_rect(node: &SceneNode) -> Rect {
    Rect {
        x: n(&node.x),
        y: n(&node.y),
        width: n(&node.width),
        height: n(&node.height),
    }
}

/// `projectedNode(node, preview)`.
fn projected(node: &SceneNode, preview: Option<&(JsString, f64)>) -> SceneNode {
    let mut node = node.clone();
    if let Some((id, angle)) = preview
        && node.id.value() == Some(id)
    {
        node.rotation = Field::Value(*angle);
    }
    node
}

/// `TOOL_TO_NODE` (`shared/input/types.ts`).
pub fn tool_node_type(tool: &str) -> Option<&'static str> {
    Some(match tool {
        "FRAME" => "FRAME",
        "SECTION" => "SECTION",
        "SLICE" => "SLICE",
        "RECTANGLE" => "RECTANGLE",
        "ELLIPSE" => "ELLIPSE",
        "LINE" => "LINE",
        "POLYGON" => "POLYGON",
        "STAR" => "STAR",
        "TEXT" => "TEXT",
        _ => return None,
    })
}

/// `isLineLike(node)` (`geometry/line-ends.ts:21`).
fn is_line_like(node: &SceneNode) -> bool {
    (n(&node.width) == 0.0) != (n(&node.height) == 0.0)
}

/// `hasTransformHandles(width, height)` (`transform-zones.ts:113`).
pub fn has_transform_handles(width: f64, height: f64) -> bool {
    width >= 10.0 || height >= 10.0
}

/// A resize or rotate zone (`TransformZone`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Resize(Handle),
    Rotate(&'static str),
}

/// `transformZoneAt(point, rect, zoom)` (`transform-zones.ts:121`), as `core-geometry-rs`
/// ports it.
pub fn transform_zone_at(point: (f64, f64), rect: Rect, zoom: f64) -> Option<Zone> {
    let width = rect.width * zoom;
    let height = rect.height * zoom;
    if !has_transform_handles(width, height) {
        return None;
    }
    let x = (point.0 - rect.x) * zoom;
    let y = (point.1 - rect.y) * zoom;
    let small = width < 24.0 || height < 24.0;
    // Edges: 0 W, 1 E, 2 N, 3 S.
    let outside = |edge: u8| match edge {
        0 => -x,
        1 => x - width,
        2 => -y,
        _ => y - height,
    };
    let inner_reach = |edge: u8| {
        if small {
            return 0.0;
        }
        let side = if edge < 2 { width } else { height };
        f64::min(8.0, side * 0.1)
    };
    let in_band = |edge: u8| {
        let vertical = edge < 2;
        let along = if vertical { y } else { x };
        let across = outside(edge);
        let limit = inner_reach(edge);
        let starts_beyond = if edge == 1 || edge == 3 {
            across >= 0.0
        } else {
            across > 0.0
        };
        across <= 7.5
            && (if limit == 0.0 {
                starts_beyond
            } else {
                -across < limit
            })
            && along >= 0.0
            && along <= (if vertical { height } else { width })
    };
    const CORNERS: [(Handle, &str, u8, u8); 4] = [
        (Handle::Nw, "nw", 0, 2),
        (Handle::Ne, "ne", 1, 2),
        (Handle::Se, "se", 1, 3),
        (Handle::Sw, "sw", 0, 3),
    ];
    let resizes_corner = |cx: u8, cy: u8| {
        let (dx, dy) = (outside(cx), outside(cy));
        let distance = dx.hypot(dy);
        if small {
            return dx > 0.0 && dy > 0.0 && distance <= 7.5;
        }
        distance <= 7.5 || (in_band(cx) && dy.abs() <= 7.5) || (in_band(cy) && dx.abs() <= 7.5)
    };
    if let Some((handle, ..)) = CORNERS
        .iter()
        .find(|(_, _, cx, cy)| resizes_corner(*cx, *cy))
    {
        return Some(Zone::Resize(*handle));
    }
    for (edge, handle) in [
        (0, Handle::W),
        (1, Handle::E),
        (2, Handle::N),
        (3, Handle::S),
    ] {
        if in_band(edge) {
            return Some(Zone::Resize(handle));
        }
    }
    if (0..4).all(|edge| outside(edge) <= 0.0) {
        return None;
    }
    let distance = |cx: u8, cy: u8| outside(cx).hypot(outside(cy));
    let mut nearest = CORNERS[0];
    let mut least = f64::INFINITY;
    for corner in CORNERS {
        let d = distance(corner.2, corner.3);
        if d.is_nan() {
            nearest = corner;
            break;
        }
        if d < least {
            least = d;
            nearest = corner;
        }
    }
    (distance(nearest.2, nearest.3) <= 16.0).then_some(Zone::Rotate(nearest.1))
}

/// `pressesTinyLayer(point, rect, zoom)` (`transform-zones.ts:148`).
pub fn presses_tiny_layer(point: (f64, f64), rect: Rect, zoom: f64) -> bool {
    let width = rect.width * zoom;
    let height = rect.height * zoom;
    if has_transform_handles(width, height) {
        return false;
    }
    let x = (point.0 - rect.x) * zoom;
    let y = (point.1 - rect.y) * zoom;
    let across = |offset: f64, side: f64| (offset - side / 2.0).abs() <= f64::max(8.0, side / 2.0);
    let within = |offset: f64, side: f64| offset >= 0.0 && offset <= side;
    (across(x, width) && within(y, height)) || (within(x, width) && across(y, height))
}

/// `calculateResizeRect(handle, origRect, dx, dy, aspect)` (`resize/rect.ts:62`).
pub fn calculate_resize_rect(
    handle: Handle,
    orig: Rect,
    dx: f64,
    dy: f64,
    aspect: Option<f64>,
) -> Rect {
    let Rect {
        mut x,
        mut y,
        mut width,
        mut height,
    } = orig;
    if handle.east() {
        width = orig.width + dx;
    }
    if handle.west() {
        x = orig.x + dx;
        width = orig.width - dx;
    }
    if handle.bottom() {
        height = orig.height + dy;
    }
    if handle.top() {
        y = orig.y + dy;
        height = orig.height - dy;
    }
    if let Some(aspect) = aspect {
        let r = constrain_to_aspect_ratio(handle, orig, width, height, aspect);
        (x, y, width, height) = (r.x, r.y, r.width, r.height);
    }
    if width < 0.0 {
        x += width;
        width = -width;
    }
    if height < 0.0 {
        y += height;
        height = -height;
    }
    Rect {
        x,
        y,
        width: js_max(1.0, width),
        height: js_max(1.0, height),
    }
}

/// `Math.sign(value || 1)`.
fn sign_or_one(value: f64) -> f64 {
    if value == 0.0 || value.is_nan() {
        1.0
    } else {
        value.signum()
    }
}

fn at_least(value: f64, min: f64) -> f64 {
    sign_or_one(value) * js_max(value.abs(), min)
}

/// `constrainToAspectRatio` (`resize/rect.ts:17`).
fn constrain_to_aspect_ratio(
    handle: Handle,
    orig: Rect,
    mut width: f64,
    mut height: f64,
    aspect: f64,
) -> Rect {
    let min_width = js_max(1.0, aspect);
    let min_height = js_max(1.0, 1.0 / aspect);
    let width_drives = if handle.edge() {
        matches!(handle, Handle::E | Handle::W)
    } else {
        width.abs() > height.abs() * aspect
    };
    if width_drives {
        width = at_least(width, min_width);
        height = (width.abs() / aspect)
            * if handle.edge() {
                1.0
            } else {
                sign_or_one(height)
            };
    } else {
        height = at_least(height, min_height);
        width = height.abs()
            * aspect
            * if handle.edge() {
                1.0
            } else {
                sign_or_one(width)
            };
    }
    let mut x = if handle.west() {
        orig.x + orig.width - width
    } else {
        orig.x
    };
    let mut y = if handle.top() {
        orig.y + orig.height - height
    } else {
        orig.y
    };
    if matches!(handle, Handle::N | Handle::S) {
        x = orig.x + (orig.width - width) / 2.0;
    }
    if matches!(handle, Handle::E | Handle::W) {
        y = orig.y + (orig.height - height) / 2.0;
    }
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// `normalizeRotation(angle)` (`rotation.ts:13`).
fn normalize_rotation(angle: f64) -> f64 {
    (((angle + 180.0) % 360.0) + 360.0) % 360.0 - 180.0
}

/// `isPastPointerDragThreshold` (`drag-threshold.ts:3`).
pub fn is_past_drag_threshold(sx0: f64, sy0: f64, sx1: f64, sy1: f64) -> bool {
    let dx = sx1 - sx0;
    let dy = sy1 - sy0;
    dx * dx + dy * dy >= DRAG_START_THRESHOLD_PX * DRAG_START_THRESHOLD_PX
}

fn intersects(a: &Rect, b: &Bounds) -> bool {
    a.x + a.width > b.x && a.x < b.x + b.width && a.y + a.height > b.y && a.y < b.y + b.height
}

fn encloses(outer: &Rect, inner: &Bounds) -> bool {
    inner.x >= outer.x
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y >= outer.y
        && inner.y + inner.height <= outer.y + outer.height
}

/// The program that writes `changes` into `id`.
fn update(id: &JsString, changes: NodePatch) -> Program<Act> {
    Program::Run(Act::Update(id.clone(), changes))
}

/// `Object.assign(changes, { ... })`: replaces a field the patch already holds, or adds it.
fn set_field(fields: &mut Vec<NodeField>, field: NodeField) {
    let same =
        |a: &NodeField, b: &NodeField| std::mem::discriminant(a) == std::mem::discriminant(b);
    if let Some(existing) = fields.iter_mut().find(|f| same(f, &field)) {
        *existing = field;
    } else {
        fields.push(field);
    }
}

impl CanvasInput {
    /// The editor's zoom (`editor.renderer.zoom`).
    fn zoom(editor: &Editor) -> f64 {
        editor.view.place.zoom
    }

    /// The world matrix of `node` with the rotation preview applied.
    fn world(&self, g: &Graph, node: &SceneNode) -> Mat3 {
        g.world_matrix_of(&projected(node, self.rotation_preview.as_ref()))
    }

    /// `geometry.toLocal(node, point)`.
    fn to_local(&self, g: &Graph, node: &SceneNode, x: f64, y: f64) -> Option<(f64, f64)> {
        invert(&self.world(g, node)).map(|m| map_point(&m, x, y))
    }

    /// Whether a press would land: the drag in progress, if any.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// `pressCanvasTool`: the middle button pans with any tool, Space pans, others go to the
    /// active tool. Returns whether a drag started.
    pub fn press(&mut self, editor: &mut Editor, g: &mut Graph, p: Pointer) -> R<bool> {
        self.press_impl(editor, g, p, true)
    }

    /// `handleSelectDown` after an open gradient or image edit has suppressed selection handles.
    pub fn press_without_handles(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        p: Pointer,
    ) -> R<bool> {
        self.press_impl(editor, g, p, false)
    }

    fn press_impl(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        p: Pointer,
        handles: bool,
    ) -> R<bool> {
        editor.set_measurement_mode("off");
        // `onMouseDown`: a press takes the view over from a glide, where it is.
        editor.stop_viewport_tween(false);
        if p.button == 1 || (p.button == 0 && self.space_held) {
            self.start_pan(editor, p);
            return Ok(true);
        }
        let tool = editor.view.active_tool;
        // `pressCanvasTool` sends every non-middle button to the active tool: STICKY has no
        // button check and starts on any button, ZOOM ignores a non-left press (`registry.ts`).
        if p.button != 0 && tool != "STICKY" {
            return Ok(false);
        }
        match tool {
            "HAND" => self.start_pan(editor, p),
            "SELECT" | "SCALE" => self.select_down_with_handles(editor, g, p, handles)?,
            "PEN" => {
                self.commit_text(editor, g)?;
                self.start_pen(editor, p);
            }
            "PENCIL" => {
                self.commit_text(editor, g)?;
                editor.pencil_begin(p.cx, p.cy);
                self.drag = Some(Drag::Pencil);
            }
            "TEXT" => {
                self.commit_text(editor, g)?;
                self.start_draw(editor, g, "TEXT", "Create text", p)?;
            }
            "STICKY" => self.start_sticky_draw(editor, g, p)?,
            "ZOOM" => self.start_zoom(p),
            _ => {
                if let Some(kind) = tool_node_type(tool) {
                    self.commit_text(editor, g)?;
                    self.start_draw(editor, g, kind, "Create shape", p)?;
                }
            }
        }
        Ok(self.drag.is_some())
    }

    fn start_pan(&mut self, editor: &Editor, p: Pointer) {
        self.drag = Some(Drag::Pan(PanDrag {
            start_screen_x: p.sx,
            start_screen_y: p.sy,
            start_pan_x: editor.view.place.pan_x,
            start_pan_y: editor.view.place.pan_y,
        }));
    }

    // --- sticky note and zoom tools (shared/input/sticky/draw.ts, canvas/zoom/input.ts) ------

    /// `startStickyDraw(cx, cy, editor, setDrag)` (`sticky/draw.ts:23`).
    fn start_sticky_draw(&mut self, editor: &mut Editor, g: &mut Graph, p: Pointer) -> R<()> {
        editor
            .undo
            .begin_batch(JsString::from("Create sticky"), None);
        let parent = match Self::find_draw_parent(editor, g, &p, "STICKY") {
            Ok(parent) => parent,
            Err(error) => {
                self.rollback(editor, g)?;
                return Err(error);
            }
        };
        let to_local = match g.node(&parent) {
            Some(node) if kind(node) != "CANVAS" => {
                invert(&g.world_matrix_of(node)).unwrap_or(IDENTITY)
            }
            _ => IDENTITY,
        };
        let (lx, ly) = map_point(&to_local, p.cx, p.cy);
        let start = (self.round(lx), self.round(ly));
        let sticky = match editor.create_sticky_note(
            g,
            &parent,
            start.0 + STICKY_SIZE / 2.0,
            start.1 + STICKY_SIZE / 2.0,
        ) {
            Ok(id) => id,
            Err(error) => {
                self.rollback(editor, g)?;
                return Err(error);
            }
        };
        let originals = Self::subtree(g, &sticky);
        let mut drag = StickyDrawDrag {
            sticky_id: sticky,
            start_x: start.0,
            start_y: start.1,
            to_local,
            originals,
            size: 0.0,
            shown_scale: 1.0,
            shown_position: start,
        };
        Self::sticky_show(editor, g, &mut drag, 0.0, start)?;
        self.drag = Some(Drag::StickyDraw(drag));
        Ok(())
    }

    /// `subtree(editor, root)` (`sticky/scale.ts:20`): the layer and its children, copied.
    fn subtree(g: &Graph, root: &JsString) -> Vec<(JsString, SceneNode)> {
        fn visit(g: &Graph, id: &JsString, nodes: &mut Vec<(JsString, SceneNode)>) {
            if let Some(node) = g.node(id) {
                nodes.push((id.clone(), node.clone()));
                for child in g.get_children(id) {
                    visit(g, &child, nodes);
                }
            }
        }
        let mut nodes = Vec::new();
        visit(g, root, &mut nodes);
        nodes
    }

    /// `show(side, toward)` (`sticky/draw.ts:42`): the note previewed at `side` from the press.
    fn sticky_show(
        editor: &mut Editor,
        g: &mut Graph,
        drag: &mut StickyDrawDrag,
        side: f64,
        toward: (f64, f64),
    ) -> R<()> {
        let scale = js_max(side, 1.0) / STICKY_SIZE;
        let extent = STICKY_SIZE * scale;
        let position = (
            if toward.0 < drag.start_x {
                drag.start_x - extent
            } else {
                drag.start_x
            },
            if toward.1 < drag.start_y {
                drag.start_y - extent
            } else {
                drag.start_y
            },
        );
        for (id, original) in &drag.originals {
            let root = id == &drag.sticky_id;
            let NodePatch(mut fields) =
                scene_graph::scene::scaling::scale_node_changes(original, scale, !root)?;
            if root {
                set_field(&mut fields, NodeField::X(Slot::Value(position.0)));
                set_field(&mut fields, NodeField::Y(Slot::Value(position.1)));
            }
            g.update_node_preview(id, NodePatch(fields))?;
        }
        drag.shown_scale = scale;
        drag.shown_position = position;
        editor.request_repaint();
        Ok(())
    }

    /// `restore()` (`sticky/draw.ts:63`): puts the note's layers back as they were made.
    fn sticky_restore(g: &mut Graph, drag: &StickyDrawDrag) -> R<()> {
        for (id, original) in &drag.originals {
            let root = id == &drag.sticky_id;
            let NodePatch(mut fields) =
                scene_graph::scene::scaling::scale_node_changes(original, 1.0, !root)?;
            if root {
                set_field(&mut fields, NodeField::X(Slot::Value(n(&original.x))));
                set_field(&mut fields, NodeField::Y(Slot::Value(n(&original.y))));
            }
            g.update_node_preview(id, NodePatch(fields))?;
        }
        Ok(())
    }

    /// `drag.move(cx, cy)` (`sticky/draw.ts:81`).
    fn sticky_move(
        editor: &mut Editor,
        g: &mut Graph,
        drag: &mut StickyDrawDrag,
        cx: f64,
        cy: f64,
        round: &dyn Fn(f64) -> f64,
    ) -> R<()> {
        let (px, py) = map_point(&drag.to_local, cx, cy);
        let toward = (round(px), round(py));
        drag.size = js_max(
            (toward.0 - drag.start_x).abs(),
            (toward.1 - drag.start_y).abs(),
        );
        let side = drag.size;
        Self::sticky_show(editor, g, drag, side, toward)
    }

    /// `drag.commit()` (`sticky/draw.ts:89`): scales a dragged note, then types into its body.
    fn sticky_commit(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        drag: &StickyDrawDrag,
    ) -> R<()> {
        Self::sticky_restore(g, drag)?;
        if drag.size >= STICKY_CLICK_SIZE {
            editor.scale_sticky_note(
                g,
                &drag.sticky_id,
                drag.shown_scale,
                drag.shown_position.0,
                drag.shown_position.1,
            )?;
        }
        editor.undo.commit_batch();
        editor.set_active_tool("SELECT");
        if let Some((body, _)) = g.sticky_sublayers(&drag.sticky_id) {
            self.start_text_editing(editor, g, &body);
        }
        Ok(())
    }

    /// `drag.cancel()` (`sticky/draw.ts:104`).
    fn sticky_cancel(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        drag: &StickyDrawDrag,
    ) -> R<()> {
        Self::sticky_restore(g, drag)?;
        self.rollback(editor, g)?;
        editor.request_render();
        Ok(())
    }

    /// `startZoomDrag(cx, cy, sx, sy, altKey, editor)` (`canvas/zoom/input.ts:29`).
    fn start_zoom(&mut self, p: Pointer) {
        self.drag = Some(Drag::Zoom(ZoomDrag {
            start_cx: p.cx,
            start_cy: p.cy,
            start_sx: p.sx,
            start_sy: p.sy,
            alt: p.alt,
            area: None,
        }));
    }

    /// `drag.update(x, y, screenX, screenY, altHeld)` (`canvas/zoom/input.ts:40`).
    fn zoom_update(
        editor: &mut Editor,
        drag: &mut ZoomDrag,
        cx: f64,
        cy: f64,
        sx: f64,
        sy: f64,
        alt: bool,
    ) {
        drag.alt = alt;
        if drag.area.is_none() && !is_past_drag_threshold(drag.start_sx, drag.start_sy, sx, sy) {
            return;
        }
        let area = Rect {
            x: drag.start_cx.min(cx),
            y: drag.start_cy.min(cy),
            width: (cx - drag.start_cx).abs(),
            height: (cy - drag.start_cy).abs(),
        };
        drag.area = Some(area);
        editor.set_marquee(Some([area.x, area.y, area.width, area.height]));
    }

    /// `drag.commit()` (`canvas/zoom/input.ts:49`): zooms to the framed area, or a click steps.
    fn zoom_commit(editor: &mut Editor, drag: &ZoomDrag) {
        editor.set_marquee(None);
        if let Some(area) = drag.area {
            let (x, y) = (area.x, area.y);
            let (right, bottom) = (area.x + area.width, area.y + area.height);
            editor.animate_viewport(|editor| editor.zoom_to_area(x, y, right, bottom));
            return;
        }
        let zoom = if drag.alt {
            Self::zoom(editor) / ZOOM_TOOL_STEP
        } else {
            Self::zoom(editor) * ZOOM_TOOL_STEP
        };
        let (sx, sy) = (drag.start_sx, drag.start_sy);
        editor.animate_viewport(|editor| editor.set_zoom_around_point(zoom, sx, sy));
    }

    // --- draw (shared/input/draw.ts) --------------------------------------------------------

    /// `findDrawParent(cx, cy, type, editor)` (`drop-target.ts:66`).
    fn find_draw_parent(editor: &Editor, g: &mut Graph, p: &Pointer, kind_: &str) -> R<JsString> {
        let page = editor.state.current_page_id.clone();
        let mut target =
            g.hit_test_drop_target(p.cx, p.cy, &Default::default(), Some(&page), None)?;
        while let Some(id) = target.clone() {
            let Some(node) = g.node(&id) else { break };
            let t = kind(node);
            if t == "CANVAS" {
                break;
            }
            let takes = !matches!(t, "GROUP" | "BOOLEAN_OPERATION" | "COMPONENT_SET")
                && (kind_ != "SECTION" || t == "SECTION");
            if takes {
                break;
            }
            target = parent_of(node);
        }
        Ok(target
            .filter(|id| g.node(id).is_some_and(|node| kind(node) != "CANVAS"))
            .unwrap_or(page))
    }

    /// `startDraw(type, label, cx, cy, editor, setDrag)` (`draw.ts:24`).
    fn start_draw(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        kind_: &str,
        label: &str,
        p: Pointer,
    ) -> R<()> {
        editor.undo.begin_batch(JsString::from(label), None);
        let parent = Self::find_draw_parent(editor, g, &p, kind_)?;
        let to_local = match g.node(&parent) {
            Some(node) if kind(node) != "CANVAS" => {
                invert(&g.world_matrix_of(node)).unwrap_or(IDENTITY)
            }
            _ => IDENTITY,
        };
        let snap = self.snapping.pixel_grid;
        let (lx, ly) = map_point(&to_local, p.cx, p.cy);
        let start = (self.round(lx), self.round(ly));
        let created =
            editor.create_shape(g, kind_, start.0, start.1, 0.0, 0.0, Some(&parent), None);
        let id = match created {
            Ok(id) => id,
            Err(error) => {
                self.rollback(editor, g)?;
                return Err(error);
            }
        };
        if kind_ == "TEXT" {
            g.update_node(
                &id,
                patch(vec![NodeField::Text(Slot::Value(JsString::from("")))]),
            )?;
        }
        editor.select(g, std::slice::from_ref(&id), false)?;
        editor.begin_node_preview(g, JsString::from("Draw dimensions"))?;
        if let Err(error) = editor.preview_update(
            g,
            &id,
            patch(vec![
                NodeField::X(Slot::Value(start.0)),
                NodeField::Y(Slot::Value(start.1)),
            ]),
        ) {
            editor.cancel_preview(g)?;
            self.rollback(editor, g)?;
            return Err(error);
        }
        self.drag = Some(Drag::Draw(DrawDrag {
            node_id: id,
            start_x: start.0,
            start_y: start.1,
            to_local,
            line: kind_ == "LINE",
            snap,
        }));
        Ok(())
    }

    /// `gridRounding(editor)` with the design profile's whole-pixel grid.
    fn round(&self, value: f64) -> f64 {
        if !self.snapping.pixel_grid {
            return value;
        }
        let step = if self.snapping.half_pixel { 0.5 } else { 1.0 };
        js_round(value / step) * step
    }

    fn rollback(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        for program in editor.undo.rollback_batch() {
            editor.exec(g, &program)?;
        }
        Ok(())
    }

    /// `handleDrawMove(d, cx, cy, shiftKey)` (`draw.ts:76`).
    fn draw_move(
        editor: &mut Editor,
        g: &mut Graph,
        d: &DrawDrag,
        cx: f64,
        cy: f64,
        shift: bool,
        round: &dyn Fn(f64) -> f64,
    ) -> R<()> {
        let (px, py) = map_point(&d.to_local, cx, cy);
        let snap = |v: f64| if d.snap { round(v) } else { v };
        let mut w = snap(px) - d.start_x;
        let mut h = snap(py) - d.start_y;
        if d.line {
            let mut angle = h.atan2(w) * 180.0 / std::f64::consts::PI;
            if shift {
                angle = js_round(angle / LINE_ANGLE_STEP) * LINE_ANGLE_STEP;
            }
            return editor.preview_update(
                g,
                &d.node_id,
                patch(vec![
                    NodeField::X(Slot::Value(d.start_x)),
                    NodeField::Y(Slot::Value(d.start_y)),
                    NodeField::Width(Slot::Value(w.hypot(h))),
                    NodeField::Height(Slot::Value(0.0)),
                    NodeField::Rotation(Slot::Value(angle)),
                ]),
            );
        }
        if shift {
            let size = f64::max(w.abs(), h.abs());
            w = sign(w) * size;
            h = sign(h) * size;
        }
        editor.preview_update(
            g,
            &d.node_id,
            rect_patch(Rect {
                x: if w < 0.0 { d.start_x + w } else { d.start_x },
                y: if h < 0.0 { d.start_y + h } else { d.start_y },
                width: w.abs(),
                height: h.abs(),
            }),
        )
    }

    /// `commit()` of `createDraw` (`draw.ts:146`).
    fn draw_commit(&mut self, editor: &mut Editor, g: &mut Graph, d: &DrawDrag) -> R<()> {
        let node = g.node(&d.node_id).cloned();
        let result = (|| -> R<bool> {
            let clicked = match &node {
                Some(node) => Self::settle_drawn_size(editor, g, node)?,
                None => false,
            };
            editor.commit_preview(g)?;
            if let Some(node) = g.node(&d.node_id).cloned() {
                if let Some(parent) = parent_of(&node).and_then(|p| g.node(&p).cloned())
                    && parent
                        .layout_mode
                        .value()
                        .is_some_and(|m| m.as_str() != "NONE")
                {
                    editor.run_layout_for_node(g, &node_id(&parent))?;
                }
                let t = kind(&node);
                if t == "SECTION" || (t == "FRAME" && !clicked) {
                    editor.adopt_covered_layers(g, &d.node_id)?;
                }
            }
            Ok(clicked)
        })();
        match result {
            Ok(_) => editor.undo.commit_batch(),
            Err(error) => {
                editor.cancel_preview(g)?;
                self.rollback(editor, g)?;
                return Err(error);
            }
        }
        editor.set_active_tool("SELECT");
        if node.is_some_and(|node| kind(&node) == "TEXT") {
            self.start_text_editing(editor, g, &d.node_id);
        }
        Ok(())
    }

    /// `settleDrawnSize(preview, node)` (`draw.ts:100`).
    fn settle_drawn_size(editor: &mut Editor, g: &mut Graph, node: &SceneNode) -> R<bool> {
        let (w, h) = (n(&node.width), n(&node.height));
        let clicked = w < 2.0 && h < 2.0;
        let id = node_id(node);
        match kind(node) {
            "TEXT" => editor.preview_update(
                g,
                &id,
                patch(vec![
                    NodeField::Width(Slot::Value(if clicked { DEFAULT_TEXT_WIDTH } else { w })),
                    NodeField::Height(Slot::Value(if clicked { DEFAULT_TEXT_HEIGHT } else { h })),
                    NodeField::Textautoresize(Slot::Value(if clicked {
                        TextAutoResize::WidthAndHeight
                    } else {
                        TextAutoResize::None
                    })),
                ]),
            )?,
            "LINE" if w < 2.0 => {
                editor.preview_update(
                    g,
                    &id,
                    patch(vec![
                        NodeField::Width(Slot::Value(100.0)),
                        NodeField::Height(Slot::Value(0.0)),
                        NodeField::Rotation(Slot::Value(0.0)),
                    ]),
                )?;
                return Ok(true);
            }
            _ if clicked => editor.preview_update(
                g,
                &id,
                patch(vec![
                    NodeField::Width(Slot::Value(100.0)),
                    NodeField::Height(Slot::Value(100.0)),
                ]),
            )?,
            _ => {}
        }
        Ok(clicked)
    }

    // --- select (shared/input/select.ts) ----------------------------------------------------

    /// `handleSelectDown` (`select.ts:180`).
    fn select_down_with_handles(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        p: Pointer,
        handles: bool,
    ) -> R<()> {
        if self.text.is_some() {
            self.commit_text(editor, g)?;
        }
        if handles && editor.profile().edits && self.try_start_handle_drag(editor, g, &p)? {
            return Ok(());
        }
        let deep = p.deep();
        let hit = match self.tiny_selection_at(editor, g, &p) {
            Some(id) => Some(id),
            None => self.resolve_hit(editor, g, &p, deep)?,
        };
        let Some(hit) = hit else {
            if deep || editor.state.entered_container_id.is_none() {
                editor.clear_selection();
                let scope = editor
                    .state
                    .entered_container_id
                    .clone()
                    .unwrap_or_else(|| editor.state.current_page_id.clone());
                let container = g.hit_test_open_container(p.cx, p.cy, &scope)?;
                self.drag = Some(Drag::Marquee(MarqueeDrag {
                    start_x: p.cx,
                    start_y: p.cy,
                    container_id: container,
                    select_on_click: None,
                }));
            }
            return Ok(());
        };
        if deep && self.starts_deep_marquee(editor, g, &hit, &p)? {
            editor.clear_selection();
            self.drag = Some(Drag::Marquee(MarqueeDrag {
                start_x: p.cx,
                start_y: p.cy,
                container_id: Some(hit.clone()),
                select_on_click: Some(hit),
            }));
            return Ok(());
        }
        self.press_layers(editor, g, &hit, &p)
    }

    /// `startsDeepMarquee` (`select.ts:48`), without labels.
    fn starts_deep_marquee(
        &self,
        editor: &Editor,
        g: &mut Graph,
        hit: &JsString,
        p: &Pointer,
    ) -> R<bool> {
        let Some(node) = g.node(hit) else {
            return Ok(false);
        };
        if p.shift || bool_truthy(&node.locked) || editor.state.selected_ids.contains(hit) {
            return Ok(false);
        }
        if self
            .selected_layer_holding_press(editor, g, hit, p)?
            .is_some()
        {
            return Ok(false);
        }
        let scope = editor
            .state
            .entered_container_id
            .clone()
            .unwrap_or_else(|| editor.state.current_page_id.clone());
        Ok(g.hit_test_open_container(p.cx, p.cy, &scope)?.as_ref() == Some(hit))
    }

    /// `tryStartHandleDrag` (`select.ts:85`): resize handles, then rotation.
    fn try_start_handle_drag(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        p: &Pointer,
    ) -> R<bool> {
        let zoom = Self::zoom(editor);
        for id in editor.state.selected_ids.clone() {
            let Some(node) = g.node(&id).cloned() else {
                continue;
            };
            if bool_truthy(&node.locked) || matches!(kind(&node), "STICKY" | "CONNECTOR") {
                continue;
            }
            let Some(local) = self.to_local(g, &node, p.cx, p.cy) else {
                continue;
            };
            let rect = Rect {
                x: 0.0,
                y: 0.0,
                width: n(&node.width),
                height: n(&node.height),
            };
            if let Some(Zone::Resize(handle)) = transform_zone_at(local, rect, zoom)
                && !is_line_like(&node)
            {
                let orig = node_rect(&node);
                self.drag = Some(Drag::Resize(ResizeDrag {
                    handle,
                    node_id: id,
                    start_x: p.cx,
                    start_y: p.cy,
                    orig,
                    applied: orig,
                }));
                return Ok(true);
            }
        }
        self.try_start_rotation(editor, g, p)
    }

    /// `tryStartRotation` (`rotation.ts:17`).
    fn try_start_rotation(&mut self, editor: &mut Editor, g: &mut Graph, p: &Pointer) -> R<bool> {
        let [id] = editor.state.selected_ids.as_slice() else {
            return Ok(false);
        };
        let id = id.clone();
        let Some(node) = g.node(&id).cloned() else {
            return Ok(false);
        };
        if bool_truthy(&node.locked) || matches!(kind(&node), "STICKY" | "CONNECTOR") {
            return Ok(false);
        }
        let zoom = Self::zoom(editor);
        let world = self.world(g, &node);
        let projected_node = projected(&node, self.rotation_preview.as_ref());
        let origin = scene_graph::scene::coordinate::node_rotation_origin(&projected_node);
        let center = map_point(&world, origin.x, origin.y);
        let (w, h) = (n(&node.width), n(&node.height));
        let top = if is_line_like(&node) || !has_transform_handles(w * zoom, h * zoom) {
            false
        } else {
            let direction = reflection_y(g, &node);
            let x = w / 2.0;
            let y = if direction < 0.0 { h } else { 0.0 };
            let handle = map_point(&world, x, y - direction * ROTATION_HANDLE_DISTANCE / zoom);
            let radius = HANDLE_HIT_RADIUS / zoom;
            let (dx, dy) = (p.cx - handle.0, p.cy - handle.1);
            dx * dx + dy * dy <= radius * radius
        };
        let corner = !top
            && self.to_local(g, &node, p.cx, p.cy).is_some_and(|local| {
                matches!(
                    transform_zone_at(
                        local,
                        Rect {
                            x: 0.0,
                            y: 0.0,
                            width: w,
                            height: h
                        },
                        zoom
                    ),
                    Some(Zone::Rotate(_))
                )
            });
        if !top && !corner {
            return Ok(false);
        }
        let start_angle = (p.cy - center.1).atan2(p.cx - center.0) * (180.0 / std::f64::consts::PI);
        let orig_rotation = n(&projected_node.rotation);
        let direction = if world[0] * world[4] - world[1] * world[3] < 0.0 {
            -1.0
        } else {
            1.0
        };
        self.drag = Some(Drag::Rotate(RotateDrag {
            node_id: id.clone(),
            center_x: center.0,
            center_y: center.1,
            start_angle,
            orig_rotation,
            rotation_direction: direction,
        }));
        self.rotation_preview = Some((id, orig_rotation));
        editor.request_repaint();
        Ok(true)
    }

    /// `tinySelectionAt` (`select/hit.ts:21`).
    fn tiny_selection_at(&self, editor: &Editor, g: &Graph, p: &Pointer) -> Option<JsString> {
        let zoom = Self::zoom(editor);
        editor.state.selected_ids.iter().find_map(|id| {
            let node = g.node(id)?;
            let local = self.to_local(g, node, p.cx, p.cy)?;
            let rect = Rect {
                x: 0.0,
                y: 0.0,
                width: n(&node.width),
                height: n(&node.height),
            };
            presses_tiny_layer(local, rect, zoom).then(|| id.clone())
        })
    }

    /// `hitTestInEditorScope(cx, cy, deep, editor)` (`geometry.ts:50`).
    /// `updateHover` (`select/hover.ts`): the layer the Move tool would pick under a pointer
    /// that is not dragging (⌘ reaches into groups). Returns whether it changed.
    pub fn hover(&mut self, editor: &mut Editor, g: &mut Graph, p: &Pointer) -> R<bool> {
        let picks = matches!(editor.view.active_tool, "SELECT" | "SCALE")
            && !self.space_held
            && self.drag.is_none();
        let next = if picks {
            Self::hit_in_scope(editor, g, p, p.deep())?
        } else {
            None
        };
        let changed = next != self.hovered;
        self.hovered = next;
        Ok(changed)
    }

    fn hit_in_scope(
        editor: &mut Editor,
        g: &mut Graph,
        p: &Pointer,
        deep: bool,
    ) -> R<Option<JsString>> {
        let pad = LAYER_HIT_PAD / Self::zoom(editor);
        if let Some(scope) = &editor.state.entered_container_id
            && g.node(scope).is_none()
        {
            editor.state.entered_container_id = None;
        }
        let scope = editor
            .state
            .entered_container_id
            .clone()
            .unwrap_or_else(|| editor.state.current_page_id.clone());
        if deep {
            Ok(g.hit_test_deep(p.cx, p.cy, Some(&scope), pad)?)
        } else {
            let selected = editor.state.selected_ids.clone();
            Ok(g.hit_test_selectable(p.cx, p.cy, &scope, &selected, pad, false)?)
        }
    }

    /// `resolveHit` (`select/hit.ts:33`), without labels.
    fn resolve_hit(
        &self,
        editor: &mut Editor,
        g: &mut Graph,
        p: &Pointer,
        deep: bool,
    ) -> R<Option<JsString>> {
        if let Some(hit) = Self::hit_in_scope(editor, g, p, deep)? {
            return Ok(Some(hit));
        }
        let Some(scope) = editor.state.entered_container_id.clone() else {
            return Ok(None);
        };
        if let Some(container) = g.node(&scope).cloned()
            && let Some((lx, ly)) = self.to_local(g, &container, p.cx, p.cy)
            && lx >= 0.0
            && lx <= n(&container.width)
            && ly >= 0.0
            && ly <= n(&container.height)
        {
            editor.clear_selection();
            return Ok(None);
        }
        editor.exit_container(g);
        if let Some(hit) = Self::hit_in_scope(editor, g, p, deep)? {
            return Ok(Some(hit));
        }
        if editor.state.entered_container_id.is_some() {
            editor.exit_container(g);
        }
        Ok(None)
    }

    /// `selectedLayerHoldingPress` (`select/move.ts:27`).
    fn selected_layer_holding_press(
        &self,
        editor: &Editor,
        g: &mut Graph,
        hit: &JsString,
        p: &Pointer,
    ) -> R<Option<JsString>> {
        for id in editor.state.selected_ids.clone() {
            if &id == hit {
                continue;
            }
            if g.is_descendant(hit, &id) {
                return Ok(Some(id));
            }
            if g.is_descendant(&id, hit) && g.is_point_in_node(&id, p.cx, p.cy)? {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    /// `clickSelectsInside` (`select/move.ts:37`).
    fn click_selects_inside(editor: &Editor, g: &Graph, hit: &JsString) -> bool {
        let mut current = g.node(hit).and_then(parent_of);
        while let Some(id) = current {
            let Some(node) = g.node(&id) else { break };
            if editor.state.selected_ids.contains(&id) {
                return !matches!(kind(node), "GROUP" | "BOOLEAN_OPERATION");
            }
            current = parent_of(node);
        }
        false
    }

    fn locked_in_tree(g: &Graph, id: &JsString) -> bool {
        let mut current = Some(id.clone());
        while let Some(id) = current {
            let Some(node) = g.node(&id) else { break };
            if bool_truthy(&node.locked) {
                return true;
            }
            current = parent_of(node);
        }
        false
    }

    /// `pressLayers` (`select.ts:134`), without Alt duplicate.
    fn press_layers(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        hit: &JsString,
        p: &Pointer,
    ) -> R<()> {
        let keeps_selection = !p.shift
            && self
                .selected_layer_holding_press(editor, g, hit, p)?
                .is_some();
        let shift_pressed_selected = if p.shift {
            if editor.state.selected_ids.contains(hit) {
                Some(hit.clone())
            } else if !keeps_selection {
                None
            } else {
                self.selected_layer_holding_press(editor, g, hit, p)?
            }
        } else {
            None
        };
        if shift_pressed_selected.is_none() {
            if p.shift {
                editor.select(g, std::slice::from_ref(hit), true)?;
            } else if !editor.state.selected_ids.contains(hit) && !keeps_selection {
                editor.select(g, std::slice::from_ref(hit), false)?;
            }
        }
        if !editor.profile().edits {
            if let Some(id) = &shift_pressed_selected {
                editor.select(g, std::slice::from_ref(id), true)?;
            }
            if keeps_selection
                && !editor.state.selected_ids.contains(hit)
                && Self::click_selects_inside(editor, g, hit)
            {
                editor.select(g, std::slice::from_ref(hit), false)?;
            }
            return Ok(());
        }
        if editor
            .state
            .selected_ids
            .iter()
            .all(|id| Self::locked_in_tree(g, id))
        {
            if let Some(id) = &shift_pressed_selected {
                editor.select(g, std::slice::from_ref(id), true)?;
            }
            return Ok(());
        }
        let page = editor.state.current_page_id.clone();
        let mut originals = Vec::new();
        for id in &editor.state.selected_ids {
            if Self::locked_in_tree(g, id) {
                continue;
            }
            if let Some(node) = g.node(id) {
                originals.push((
                    id.clone(),
                    n(&node.x),
                    n(&node.y),
                    parent_of(node).unwrap_or_else(|| page.clone()),
                ));
            }
        }
        let select_on_click = (keeps_selection
            && !editor.state.selected_ids.contains(hit)
            && Self::click_selects_inside(editor, g, hit))
        .then(|| hit.clone());
        self.drag = Some(Drag::Move(MoveDrag {
            start_x: p.cx,
            start_y: p.cy,
            current_x: p.cx,
            current_y: p.cy,
            applied_dx: 0.0,
            applied_dy: 0.0,
            start_screen_x: p.sx,
            start_screen_y: p.sy,
            drag_started: false,
            originals,
            select_on_click,
            click_deselects_id: shift_pressed_selected,
        }));
        Ok(())
    }

    // --- moving the pointer (canvas/pointer/drag-move.ts) -----------------------------------

    /// `moveDrag(d, e, coords, context)`.
    pub fn move_to(&mut self, editor: &mut Editor, g: &mut Graph, p: Pointer) -> R<()> {
        let Some(mut drag) = self.drag.take() else {
            return Ok(());
        };
        let result = match &mut drag {
            Drag::Pan(d) => {
                editor.view.place.pan_x = d.start_pan_x + (p.sx - d.start_screen_x);
                editor.view.place.pan_y = d.start_pan_y + (p.sy - d.start_screen_y);
                editor.request_repaint();
                Ok(())
            }
            Drag::Draw(d) => {
                let this = &*self;
                Self::draw_move(editor, g, d, p.cx, p.cy, p.shift, &|v| this.round(v))
            }
            Drag::Move(d) => self.move_move(editor, g, d, &p),
            Drag::Resize(d) => self.resize_move(editor, g, d, &p),
            Drag::Rotate(d) => {
                let current =
                    (p.cy - d.center_y).atan2(p.cx - d.center_x) * (180.0 / std::f64::consts::PI);
                let delta = normalize_rotation(current - d.start_angle);
                let mut rotation = d.orig_rotation + delta * d.rotation_direction;
                if p.shift {
                    rotation = js_round(rotation / ROTATION_SNAP_DEGREES) * ROTATION_SNAP_DEGREES;
                }
                self.rotation_preview = Some((d.node_id.clone(), normalize_rotation(rotation)));
                editor.request_repaint();
                Ok(())
            }
            Drag::Marquee(d) => self.marquee_move(editor, g, d, p.cx, p.cy, p.deep()),
            Drag::Pen(d) => {
                Self::pen_drag_move(editor, d, &p, self.space_held);
                Ok(())
            }
            Drag::Pencil => {
                editor.pencil_add_point(p.cx, p.cy, p.shift);
                Ok(())
            }
            Drag::StickyDraw(d) => {
                let this = &*self;
                Self::sticky_move(editor, g, d, p.cx, p.cy, &|v| this.round(v))
            }
            Drag::Zoom(d) => {
                Self::zoom_update(editor, d, p.cx, p.cy, p.sx, p.sy, p.alt);
                Ok(())
            }
        };
        if self.drag.is_none() {
            self.drag = Some(drag);
        }
        result
    }

    /// `handleMoveMove` (`move/drag.ts:205`) for layers outside auto layout.
    fn move_move(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        d: &mut MoveDrag,
        p: &Pointer,
    ) -> R<()> {
        d.current_x = p.cx;
        d.current_y = p.cy;
        if !d.drag_started {
            if !is_past_drag_threshold(d.start_screen_x, d.start_screen_y, p.sx, p.sy) {
                return Ok(());
            }
            d.drag_started = true;
        }
        let (mut dx, mut dy) = lock_to_axis(p.cx - d.start_x, p.cy - d.start_y, p.shift);
        let snapped = self.move_snap(editor, g, d, dx, dy, p.ctrl);
        (dx, dy) = lock_to_axis(snapped.0, snapped.1, p.shift);
        d.applied_dx = dx;
        d.applied_dy = dy;
        for (id, x, y, _) in &d.originals {
            g.update_node_position_preview(id, x + dx, y + dy)?;
        }
        editor.request_repaint();
        Ok(())
    }

    /// `applyMoveSnap` (`move/snap.ts:50`) with object snapping (`computeSnap`) on the parent's
    /// visible children, in page space.
    fn move_snap(
        &mut self,
        editor: &Editor,
        g: &Graph,
        d: &MoveDrag,
        dx: f64,
        dy: f64,
        disable: bool,
    ) -> (f64, f64) {
        let parent = d
            .originals
            .first()
            .and_then(|(id, ..)| g.node(id))
            .and_then(parent_of)
            .unwrap_or_else(|| editor.state.current_page_id.clone());
        let to_parent = invert(&g.parent_world_matrix_of(Some(&parent))).unwrap_or(IDENTITY);
        let local = |x: f64, y: f64| {
            let (ox, oy) = map_point(&to_parent, 0.0, 0.0);
            let (px, py) = map_point(&to_parent, x, y);
            (px - ox, py - oy)
        };
        let mut moving: Vec<SceneNode> = Vec::new();
        for (id, x, y, _) in &d.originals {
            let Some(node) = g.node(id) else { continue };
            let mut at = node.clone();
            at.x = Field::Value(*x);
            at.y = Field::Value(*y);
            let b = g.axis_aligned_world_bounds(&at);
            let mut moved = node.clone();
            moved.x = Field::Value(b.x + dx);
            moved.y = Field::Value(b.y + dy);
            moved.width = Field::Value(b.width);
            moved.height = Field::Value(b.height);
            moved.rotation = Field::Value(0.0);
            moved.flip_x = Field::Value(false);
            moved.flip_y = Field::Value(false);
            moving.push(moved);
        }
        let refs: Vec<&SceneNode> = moving.iter().collect();
        let bounds = scene_graph::scene::snap::compute_selection_bounds(&refs);
        let Some(bounds) = bounds.filter(|_| !disable && self.snapping.objects) else {
            self.snap_guides.clear();
            return local(dx, dy);
        };
        let targets: Vec<SceneNode> = g
            .get_children(&parent)
            .iter()
            .filter_map(|id| g.node(id))
            .filter(|node| !matches!(node.visible, Field::Value(false)))
            .map(|node| {
                let b = g.axis_aligned_world_bounds(node);
                let mut flat = node.clone();
                flat.x = Field::Value(b.x);
                flat.y = Field::Value(b.y);
                flat.width = Field::Value(b.width);
                flat.height = Field::Value(b.height);
                flat.rotation = Field::Value(0.0);
                flat.flip_x = Field::Value(false);
                flat.flip_y = Field::Value(false);
                flat
            })
            .collect();
        let target_refs: Vec<&SceneNode> = targets.iter().collect();
        let ids: indexmap::IndexSet<JsString> = editor.state.selected_ids.iter().cloned().collect();
        let snap = compute_snap(
            &ids,
            &bounds,
            &target_refs,
            DEFAULT_SNAP_THRESHOLD / Self::zoom(editor),
        );
        self.snap_guides = snap.guides;
        let (lx, ly) = local(dx, dy);
        let (cx, cy) = local(snap.dx, snap.dy);
        (lx + cx, ly + cy)
    }

    /// `applyResize` (`resize.ts:233`) for a layer without constrained children.
    fn resize_move(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        d: &mut ResizeDrag,
        p: &Pointer,
    ) -> R<()> {
        if g.node(&d.node_id).is_none() {
            return Ok(());
        }
        let orig = d.orig;
        let aspect =
            (p.shift && orig.width > 0.0 && orig.height > 0.0).then(|| orig.width / orig.height);
        let dragged =
            calculate_resize_rect(d.handle, orig, p.cx - d.start_x, p.cy - d.start_y, aspect);
        let rect = if p.alt {
            Rect {
                x: orig.x + (orig.width - dragged.width) / 2.0,
                y: orig.y + (orig.height - dragged.height) / 2.0,
                width: dragged.width,
                height: dragged.height,
            }
        } else {
            dragged
        };
        d.applied = rect;
        let node = g.node(&d.node_id).cloned();
        let mut changes = rect_patch(rect);
        if let Some(node) = node
            && orig.width > 0.0
            && orig.height > 0.0
        {
            let geometry = scene_graph::scene::resize::scaled_geometry_changes(
                &node,
                orig.width,
                orig.height,
                rect.width,
                rect.height,
            )?;
            changes.0.extend(geometry);
        }
        g.update_node_preview(&d.node_id, changes)?;
        editor.request_repaint();
        Ok(())
    }

    /// `handleMarqueeMove` (`marquee.ts:48`).
    fn marquee_move(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        d: &MarqueeDrag,
        cx: f64,
        cy: f64,
        deep: bool,
    ) -> R<()> {
        let marquee = Rect {
            x: d.start_x.min(cx),
            y: d.start_y.min(cy),
            width: (cx - d.start_x).abs(),
            height: (cy - d.start_y).abs(),
        };
        let scope = d
            .container_id
            .clone()
            .or_else(|| editor.state.entered_container_id.clone());
        let parent = scope
            .clone()
            .unwrap_or_else(|| editor.state.current_page_id.clone());
        let hits: Vec<JsString> = if deep {
            let bounds = Bounds {
                x: marquee.x,
                y: marquee.y,
                width: marquee.width,
                height: marquee.height,
            };
            g.hit_test_deep_in_rect(&bounds, &parent)
        } else {
            let on_page = scope.is_none();
            let mut hits = Vec::new();
            for id in g.get_children(&parent) {
                let Some(node) = g.node(&id).cloned() else {
                    continue;
                };
                if matches!(node.visible, Field::Value(false)) || bool_truthy(&node.locked) {
                    continue;
                }
                let bounds = g.axis_aligned_world_bounds(&node);
                let enclose = on_page && g.is_open_container(&id);
                if if enclose {
                    encloses(&marquee, &bounds)
                } else {
                    intersects(&marquee, &bounds)
                } {
                    hits.push(id);
                }
            }
            hits
        };
        let selected = &editor.state.selected_ids;
        let same = selected.len() == hits.len() && hits.iter().all(|id| selected.contains(id));
        if !same {
            editor.select(g, &hits, false)?;
        }
        editor.set_marquee(Some([marquee.x, marquee.y, marquee.width, marquee.height]));
        Ok(())
    }

    // --- release (useCanvasInput.ts onMouseUp) ----------------------------------------------

    /// `onMouseUp()`: commits the drag in progress.
    pub fn release(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let Some(drag) = self.drag.take() else {
            return Ok(());
        };
        match drag {
            Drag::Pan(_) => {}
            Drag::Draw(d) => self.draw_commit(editor, g, &d)?,
            Drag::Move(d) => self.move_up(editor, g, &d)?,
            Drag::Resize(d) => self.resize_commit(editor, g, &d)?,
            Drag::Rotate(d) => {
                if let Some((id, angle)) = self.rotation_preview.clone()
                    && id == d.node_id
                    && angle != d.orig_rotation
                {
                    editor.update_node(
                        g,
                        &d.node_id,
                        &patch(vec![NodeField::Rotation(Slot::Value(angle))]),
                    )?;
                    editor.commit_rotation(g, &d.node_id, d.orig_rotation)?;
                }
                self.rotation_preview = None;
                editor.request_repaint();
            }
            Drag::Marquee(d) => self.finish_marquee(editor, g, &d)?,
            // `onMouseUp` for `pen-drag`: a press on the first vertex closes the path.
            Drag::Pen(_) => {
                if editor.pen_shape().is_some_and(|(_, _, closing)| closing) {
                    editor.pen_commit(g, true)?;
                    editor.set_active_tool("SELECT");
                }
            }
            Drag::Pencil => self.finish_pencil(editor, g)?,
            Drag::StickyDraw(d) => self.sticky_commit(editor, g, &d)?,
            Drag::Zoom(d) => Self::zoom_commit(editor, &d),
        }
        Ok(())
    }

    /// `handleMoveUp` (`move/drag.ts:347`) for layers outside auto layout.
    fn move_up(&mut self, editor: &mut Editor, g: &mut Graph, d: &MoveDrag) -> R<()> {
        self.snap_guides.clear();
        let deselect_clicked = |editor: &mut Editor, g: &Graph| -> R<()> {
            if let Some(id) = &d.click_deselects_id
                && editor.state.selected_ids.contains(id)
            {
                editor.select(g, std::slice::from_ref(id), true)?;
            }
            Ok(())
        };
        if !d.drag_started {
            if let Some(id) = &d.select_on_click {
                editor.select(g, std::slice::from_ref(id), false)?;
            }
            return deselect_clicked(editor, g);
        }
        let moved = d.originals.iter().any(|(id, x, y, _)| {
            g.node(id)
                .is_some_and(|node| n(&node.x) != *x || n(&node.y) != *y)
        });
        let distance = (d.current_x - d.start_x).hypot(d.current_y - d.start_y);
        if !moved && distance < CLICK_SLOP {
            return deselect_clicked(editor, g);
        }
        if !moved {
            return Ok(());
        }
        // `restoreOriginalPositions`, then `applyFinalPositions` and `commitMove`.
        for (id, x, y, _) in &d.originals {
            g.update_node_position_preview(id, *x, *y)?;
        }
        editor.undo.begin_batch(JsString::from("Move"), None);
        let result = (|| -> R<()> {
            for (id, x, y, _) in &d.originals {
                editor.update_node(
                    g,
                    id,
                    &patch(vec![
                        NodeField::X(Slot::Value(x + d.applied_dx)),
                        NodeField::Y(Slot::Value(y + d.applied_dy)),
                    ]),
                )?;
            }
            editor.commit_move(
                g,
                d.originals
                    .iter()
                    .map(|(id, x, y, _)| (id.clone(), *x, *y))
                    .collect(),
            )
        })();
        match result {
            Ok(()) => editor.undo.commit_batch(),
            Err(error) => {
                self.rollback(editor, g)?;
                return Err(error);
            }
        }
        editor.request_render();
        Ok(())
    }

    /// `commitResizePreview` (`resize.ts:385`) for a layer without children to constrain.
    fn resize_commit(&mut self, editor: &mut Editor, g: &mut Graph, d: &ResizeDrag) -> R<()> {
        self.snap_guides.clear();
        let Some(node) = g.node(&d.node_id).cloned() else {
            return Ok(());
        };
        let final_rect = node_rect(&node);
        g.update_node_preview(&d.node_id, rect_patch(d.orig))?;
        editor.update_node(g, &d.node_id, &rect_patch(final_rect))?;
        if final_rect == d.orig {
            return Ok(());
        }
        editor.commit_resize(g, &d.node_id, d.orig)?;
        editor.request_repaint();
        Ok(())
    }

    /// `finishMarquee` (`marquee.ts:76`).
    fn finish_marquee(&mut self, editor: &mut Editor, g: &Graph, d: &MarqueeDrag) -> R<()> {
        let zoom = Self::zoom(editor);
        let dragged = editor
            .view
            .marquee
            .is_some_and(|m| is_past_drag_threshold(0.0, 0.0, m[2] * zoom, m[3] * zoom));
        let container = d.container_id.as_ref().and_then(|id| g.node(id));
        if !dragged
            && let Some(id) = &d.select_on_click
            && g.node(id).is_some()
        {
            editor.select(g, std::slice::from_ref(id), false)?;
        } else if !dragged && container.is_some_and(|c| kind(c) == "SECTION") {
            let id = d.container_id.clone().unwrap_or_default();
            editor.select(g, &[id], false)?;
        }
        editor.set_marquee(None);
        Ok(())
    }

    /// `cancelPointerInteraction()`: drops the drag in progress, leaving the document as it was.
    pub fn cancel(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let drag = self.drag.take();
        self.snap_guides.clear();
        match drag {
            Some(Drag::Draw(_)) => {
                editor.cancel_preview(g)?;
                self.rollback(editor, g)?;
            }
            Some(Drag::Move(d)) => {
                for (id, x, y, _) in &d.originals {
                    g.update_node_position_preview(id, *x, *y)?;
                }
                editor.request_render();
            }
            Some(Drag::Resize(d)) => {
                g.update_node_preview(&d.node_id, rect_patch(d.orig))?;
                editor.request_render();
            }
            Some(Drag::Rotate(_)) => {
                self.rotation_preview = None;
            }
            Some(Drag::Marquee(_)) => editor.set_marquee(None),
            Some(Drag::Pencil) => editor.pencil_cancel(),
            Some(Drag::StickyDraw(d)) => self.sticky_cancel(editor, g, &d)?,
            Some(Drag::Zoom(_)) => editor.set_marquee(None),
            Some(Drag::Pan(_) | Drag::Pen(_)) | None => {}
        }
        Ok(())
    }

    /// Escape: an escapable drag (`ESCAPABLE_DRAGS`) is dropped; returns whether one was.
    pub fn escape(&mut self, editor: &mut Editor, g: &mut Graph) -> R<bool> {
        if matches!(
            self.drag,
            Some(Drag::Draw(_) | Drag::Rotate(_) | Drag::Zoom(_))
        ) {
            self.cancel(editor, g)?;
            return Ok(true);
        }
        Ok(false)
    }

    // --- pen and pencil (canvas/pen/input.ts, canvas/pencil/input.ts) ------------------------

    /// `resolveVertexSnap(point, vertices, editor)` (`shared/input/snap.ts:307`).
    fn vertex_snap(&self, editor: &Editor, point: (f64, f64)) -> ((f64, f64), Vec<SnapGuide>) {
        if !self.snapping.geometry {
            return (point, Vec::new());
        }
        let vertices = editor.pen_snap_vertices();
        let threshold = DEFAULT_SNAP_THRESHOLD / Self::zoom(editor).max(f64::EPSILON);
        let nearest = |axis: usize| {
            let mut best: Option<f64> = None;
            for v in &vertices {
                let (value, target) = if axis == 0 {
                    (v.0, point.0)
                } else {
                    (v.1, point.1)
                };
                let distance = (value - target).abs();
                if distance >= threshold {
                    continue;
                }
                if best.is_none_or(|b| distance < (b - target).abs()) {
                    best = Some(value);
                }
            }
            best
        };
        let (x, y) = (nearest(0), nearest(1));
        let snapped = (x.unwrap_or(point.0), y.unwrap_or(point.1));
        if vertices.contains(&snapped) {
            let guide = SnapGuide {
                axis: 'x',
                position: snapped.0,
                from: snapped.1,
                to: snapped.1,
            };
            return (snapped, vec![guide]);
        }
        let through = |axis: char, position: f64, along: f64| {
            let marks: Vec<f64> = std::iter::once(along)
                .chain(vertices.iter().filter_map(|v| {
                    if axis == 'x' {
                        (v.0 == position).then_some(v.1)
                    } else {
                        (v.1 == position).then_some(v.0)
                    }
                }))
                .collect();
            SnapGuide {
                axis,
                position,
                from: marks.iter().copied().fold(f64::INFINITY, f64::min),
                to: marks.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            }
        };
        let mut guides = Vec::new();
        if let Some(x) = x {
            guides.push(through('x', x, snapped.1));
        }
        if let Some(y) = y {
            guides.push(through('y', y, snapped.0));
        }
        (snapped, guides)
    }

    /// `penAnchor(point, guides, editor)`: on the pixel grid, except on an axis a vertex already
    /// holds.
    fn pen_anchor(&self, point: (f64, f64), guides: &[SnapGuide]) -> (f64, f64) {
        let held = |axis: char| guides.iter().any(|guide| guide.axis == axis);
        (
            if held('x') {
                point.0
            } else {
                self.round(point.0)
            },
            if held('y') {
                point.1
            } else {
                self.round(point.1)
            },
        )
    }

    /// `startPenInput` (`pen/input.ts:47`) without node editing.
    fn start_pen(&mut self, editor: &mut Editor, p: Pointer) {
        editor.pen_set_cursor(None);
        let (point, guides) = self.vertex_snap(editor, (p.cx, p.cy));
        let anchor = self.pen_anchor(point, &guides);
        self.snap_guides.clear();
        if let Some((count, first, _)) = editor.pen_shape()
            && count > 2
            && hypot(p.cx - first.0, p.cy - first.1) < PEN_CLOSE_THRESHOLD / Self::zoom(editor)
        {
            editor.pen_set_pending_close(true);
            editor.pen_set_closing_to_first(true);
            self.drag = Some(Drag::Pen(Self::pen_drag(first.0, first.1)));
            return;
        }
        editor.pen_set_pending_close(false);
        editor.pen_add_vertex(anchor.0, anchor.1);
        self.drag = Some(Drag::Pen(Self::pen_drag(anchor.0, anchor.1)));
    }

    /// `createPenDrag(startX, startY)`.
    fn pen_drag(x: f64, y: f64) -> PenDrag {
        PenDrag {
            start_x: x,
            start_y: y,
            modifier_mode: "default",
            frozen_opposite: None,
            space_down: false,
            space_start_x: 0.0,
            space_start_y: 0.0,
            knot_start_x: x,
            knot_start_y: y,
        }
    }

    /// `handlePenDragMove(d, cx, cy, isSpace, event, editor)` (`pen/drag.ts:124`).
    fn pen_drag_move(editor: &mut Editor, d: &mut PenDrag, p: &Pointer, space: bool) {
        let Some(anchor) = editor.pen_anchor() else {
            return;
        };
        if space {
            if !d.space_down {
                d.space_down = true;
                d.space_start_x = p.cx;
                d.space_start_y = p.cy;
                d.knot_start_x = anchor.0;
                d.knot_start_y = anchor.1;
            }
            editor.pen_set_knot_position(
                d.knot_start_x + p.cx - d.space_start_x,
                d.knot_start_y + p.cy - d.space_start_y,
            );
            return;
        }
        if d.space_down {
            d.space_down = false;
            d.start_x += anchor.0 - d.knot_start_x;
            d.start_y += anchor.1 - d.knot_start_y;
        }
        let (tx, ty) = (p.cx - d.start_x, p.cy - d.start_y);
        if hypot(tx, ty) <= 2.0 {
            return;
        }
        let mode = if p.meta || p.ctrl {
            "continuous"
        } else if p.alt {
            "independent"
        } else {
            "default"
        };
        let closing_opposite = editor.pen_closing_opposite();
        if mode != d.modifier_mode {
            if mode == "default" {
                d.frozen_opposite = None;
            } else if d.frozen_opposite.is_none() {
                d.frozen_opposite = editor.pen_frozen_opposite(closing_opposite);
            }
            d.modifier_mode = mode;
        }
        let options = match mode {
            "continuous" => PenDragOptions {
                keep_opposite: Some(true),
                constrain_to_opposite: true,
                opposite_tangent: Some(d.frozen_opposite),
            },
            "independent" => PenDragOptions {
                keep_opposite: Some(true),
                constrain_to_opposite: false,
                opposite_tangent: Some(d.frozen_opposite),
            },
            _ if editor.pen_shape().is_some_and(|(_, _, closing)| closing) => PenDragOptions {
                keep_opposite: Some(true),
                constrain_to_opposite: false,
                opposite_tangent: Some(closing_opposite),
            },
            _ => PenDragOptions::default(),
        };
        editor.pen_set_drag_tangent(tx, ty, options);
    }

    /// `updatePenHover(cx, cy, editor)` (`pen/input.ts:84`): the guides, the next point and
    /// the closing state under a pointer that is not dragging.
    pub fn pen_hover(&mut self, editor: &mut Editor, p: &Pointer) -> bool {
        if editor.view.active_tool != "PEN" || !editor.pen_active() {
            return false;
        }
        let (point, guides) = self.vertex_snap(editor, (p.cx, p.cy));
        editor.pen_set_cursor(Some(self.pen_anchor(point, &guides)));
        self.snap_guides = guides;
        if let Some((count, first, _)) = editor.pen_shape()
            && count > 2
        {
            editor.pen_set_closing_to_first(
                hypot(p.cx - first.0, p.cy - first.1) < PEN_CLOSE_THRESHOLD / Self::zoom(editor),
            );
        }
        editor.request_repaint();
        true
    }

    /// Enter (`confirmOrEditSelection`) or Escape with the pen: the path drawn so far is kept
    /// when it has two points (`penCommit(false)`), else dropped. Returns whether the pen was
    /// drawing.
    pub fn finish_pen(&mut self, editor: &mut Editor, g: &mut Graph, escape: bool) -> R<bool> {
        let Some((count, _, _)) = editor.pen_shape() else {
            return Ok(false);
        };
        if escape && count < 2 {
            editor.pen_cancel();
        } else {
            editor.pen_commit(g, false)?;
        }
        self.snap_guides.clear();
        Ok(true)
    }

    /// `finishPencilDrag(editor)` (`pencil/input.ts:22`).
    fn finish_pencil(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let points = editor.pencil_points();
        let Some(&start) = points.first() else {
            editor.pencil_cancel();
            return Ok(());
        };
        // `findEnclosingDrawParent`: the frame under the start that holds every point.
        let page = editor.state.current_page_id.clone();
        let mut target = Some(Self::find_draw_parent(
            editor,
            g,
            &Pointer {
                cx: start.0,
                cy: start.1,
                ..Pointer::default()
            },
            "VECTOR",
        )?);
        let mut parent = page.clone();
        while let Some(id) = target.clone() {
            if id == page {
                break;
            }
            let mut holds = true;
            for (x, y) in &points {
                if !g.is_point_in_node(&id, *x, *y)? {
                    holds = false;
                    break;
                }
            }
            if holds {
                parent = id;
                break;
            }
            target = g.node(&id).and_then(parent_of);
        }
        editor.pencil_commit(g, Some(&parent))?;
        Ok(())
    }

    // --- text ---------------------------------------------------------------------------------

    /// `startTextEditing(nodeId)` with the canvas text editor (`editor/text.ts:185`).
    pub fn start_text_editing(&mut self, editor: &mut Editor, g: &Graph, id: &JsString) {
        editor.start_text_editing(g, id);
        if editor.e6.editing_text_id.as_ref() != Some(id) {
            return;
        }
        let Some(node) = g.node(id) else { return };
        let text: Vec<u16> = node.text.value().map(|t| t.0.clone()).unwrap_or_default();
        self.text = Some(TextSession {
            node_id: id.clone(),
            cursor: text.len(),
            anchor: text.len(),
            before_text: text.clone(),
            text,
            before_width: n(&node.width),
            before_height: n(&node.height),
            preedit: String::new(),
        });
    }

    /// Writes the typed text into the layer as the editor shows it while typing
    /// (`updateTextEditNode`).
    pub fn sync_text(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        self.sync_text_with(editor, g, None, None)
    }

    /// `syncText(nodeId, text, runs?, paragraphs?)` (editing.ts): writes the typed text into the
    /// layer with the style runs and paragraph styles that go with it. Without paragraphs, a
    /// layer that has some keeps them in step with the text (`paragraphStylesAfterTextChange`).
    pub fn sync_text_with(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        runs: Option<Vec<StyleRun>>,
        paragraphs: Option<Vec<TextParagraphStyle>>,
    ) -> R<()> {
        let Some(session) = &self.text else {
            return Ok(());
        };
        let id = session.node_id.clone();
        let mut fields = vec![NodeField::Text(Slot::Value(JsString(session.text.clone())))];
        if let Some(runs) = runs {
            fields.push(NodeField::Styleruns(Slot::Value(runs)));
        }
        let paragraphs = paragraphs.or_else(|| {
            let node = g.node(&id)?;
            let current = node.text_paragraphs.value().filter(|p| !p.is_empty())?;
            let before = node.text.value().map_or(&[][..], |t| t.0.as_slice());
            Some(paragraph_styles_after_text_change(
                current,
                before,
                &session.text,
            ))
        });
        if let Some(paragraphs) = paragraphs {
            fields.push(NodeField::Textparagraphs(Slot::Value(paragraphs)));
        }
        editor.update_text_edit_node(g, &id, &patch(fields))
    }

    /// The text field's report of what is typed: the new text with its caret and anchor. The
    /// layer's style runs follow the change as the canvas's typing handlers move them
    /// ([`runs_after_text_change`]), then the text is written ([`Self::sync_text_with`]).
    /// Returns whether anything changed.
    pub fn text_typed(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        text: Vec<u16>,
        cursor: usize,
        anchor: usize,
    ) -> R<bool> {
        let Some(session) = self.text.as_mut() else {
            return Ok(false);
        };
        if session.text == text && session.cursor == cursor && session.anchor == anchor {
            return Ok(false);
        }
        let runs = (session.text != text)
            .then(|| {
                let node = g.node(&session.node_id)?;
                let runs = node.style_runs.value()?;
                Some(runs_after_text_change(
                    runs,
                    &session.text,
                    session.range(),
                    session.cursor,
                    &text,
                ))
            })
            .flatten();
        session.text = text;
        session.cursor = cursor;
        session.anchor = anchor;
        self.sync_text_with(editor, g, runs, None)?;
        Ok(true)
    }

    /// `commitTextEdit()` (`editor/text.ts:242`): records what the edit changed as one
    /// `Edit text` step (`recordTextEdit`), with the rename typing gives a text layer.
    pub fn commit_text(&mut self, editor: &mut Editor, g: &mut Graph) -> R<()> {
        let Some(session) = self.text.take() else {
            return Ok(());
        };
        editor.commit_text_edit();
        record_text_edit(editor, g, &session)
    }

    /// The text editor's ⌘B, ⌘I or ⌘U (`createTextFormattingActions`, formatting.ts) on the
    /// selected range of the text being edited, or on the whole layer without a range. As
    /// `runTextEditStep` (text.ts:322) does, what was typed becomes an `Edit text` step first, the
    /// change is a step of its own, and the edit goes on from the text it leaves.
    /// `offers_face(family, weight, italic)` is `fontManager.offersFace`.
    pub fn format_text(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        format: crate::e6::TextFormat,
        offers_face: &dyn Fn(&JsString, f64, bool) -> bool,
    ) -> R<bool> {
        let Some(session) = self.text.clone() else {
            return Ok(false);
        };
        let range = session
            .has_selection()
            .then(|| session.range())
            .map(|(from, to)| (from as f64, to as f64));
        record_text_edit(editor, g, &session)?;
        editor.toggle_text_format(g, &session.node_id, format, range, offers_face)?;
        let Some(node) = g.node(&session.node_id) else {
            // The change took the layer away: the edit ends with it.
            self.text = None;
            editor.e6.editing_text_id = None;
            return Ok(true);
        };
        if let Some(text) = self.text.as_mut() {
            text.before_text = node.text.value().map(|t| t.0.clone()).unwrap_or_default();
            text.before_width = n(&node.width);
            text.before_height = n(&node.height);
        }
        Ok(true)
    }
}

impl CanvasInput {
    /// A style the Design panel sets while text is edited with characters selected goes to those
    /// characters (`createTextSelectionStyle().updateNodeWithUndo`, `selection-style.ts:77`): what
    /// was typed becomes its own step first, then the styled range is one `label` step. `false`
    /// when no text is edited or nothing is selected, so the caller styles the layer instead.
    pub fn style_selected_text(
        &mut self,
        editor: &mut Editor,
        g: &mut Graph,
        patch: &scene_graph::types::CharacterStyleOverride,
        label: JsString,
    ) -> R<bool> {
        let Some(session) = self.text.clone() else {
            return Ok(false);
        };
        if !session.has_selection() {
            return Ok(false);
        }
        let (from, to) = session.range();
        record_text_edit(editor, g, &session)?;
        let Some(node) = g.node(&session.node_id).cloned() else {
            return Ok(false);
        };
        let runs = crate::e6::style_runs_with_patch(&node, from as f64, to as f64, patch);
        editor.update_node_with_undo(
            g,
            &session.node_id,
            &NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]),
            label,
        )?;
        if let (Some(text), Some(node)) = (self.text.as_mut(), g.node(&session.node_id)) {
            text.before_text = node.text.value().map(|t| t.0.clone()).unwrap_or_default();
            text.before_width = n(&node.width);
            text.before_height = n(&node.height);
        }
        Ok(true)
    }
}

/// `recordTextEdit(textState)` (`editor/text.ts:224`): what the edit changed since `session`
/// started, as one `Edit text` step, with the rename typing gives a text layer.
fn record_text_edit(editor: &mut Editor, g: &mut Graph, session: &TextSession) -> R<()> {
    let id = session.node_id.clone();
    let Some(node) = g.node(&id).cloned() else {
        return Ok(());
    };
    let after_text = JsString(session.text.clone());
    let before_text = JsString(session.before_text.clone());
    let mut size: Vec<NodeField> = Vec::new();
    if session.before_text != session.text {
        let mut probe = node.clone();
        probe.text = Field::Value(after_text.clone());
        let auto = node.text_auto_resize.value().copied();
        if matches!(
            auto,
            Some(TextAutoResize::WidthAndHeight | TextAutoResize::Height)
        ) {
            let wrap = matches!(auto, Some(TextAutoResize::Height)).then(|| n(&node.width));
            let (w, h) = crate::e6::measured_text_size(&probe, wrap);
            if matches!(auto, Some(TextAutoResize::WidthAndHeight)) {
                let width = w.ceil();
                // Typing already resized the layer (`updateTextEditNode`); the step records
                // the size the edit started from.
                if width > 0.0 && width != session.before_width {
                    size.push(NodeField::Width(Slot::Value(width)));
                }
            }
            let height = h.ceil();
            if height > 0.0 && height != session.before_height {
                size.push(NodeField::Height(Slot::Value(height)));
            }
        }
    }
    let changed = before_text != after_text || !size.is_empty();
    if !changed {
        editor.request_render();
        return Ok(());
    }
    let mut forward = vec![NodeField::Text(Slot::Value(after_text.clone()))];
    forward.extend(size.iter().cloned());
    editor.update_text_edit_node(g, &id, &patch(forward.clone()))?;
    let final_node = g.node(&id).cloned().unwrap_or(node);
    let mut after = vec![
        NodeField::Text(Slot::Value(after_text.clone())),
        NodeField::Width(Slot::Value(n(&final_node.width))),
        NodeField::Height(Slot::Value(n(&final_node.height))),
    ];
    if size.is_empty() {
        after.truncate(1);
    }
    let mut before = vec![NodeField::Text(Slot::Value(before_text.clone()))];
    if !size.is_empty() {
        before.push(NodeField::Width(Slot::Value(session.before_width)));
        before.push(NodeField::Height(Slot::Value(session.before_height)));
    }
    let label = JsString::from("Edit text");
    editor.undo.begin_batch(label.clone(), None);
    editor.push(
        g,
        &label,
        update(&id, patch(after)),
        update(&id, patch(before)),
    );
    if before_text != after_text {
        let name_before = g.node(&id).and_then(|node| node.name.value().cloned());
        crate::e10::text_edit::rename_text_layer(g, &id, &after_text.spelled());
        let name_after = g.node(&id).and_then(|node| node.name.value().cloned());
        if let (Some(before), Some(after)) = (name_before, name_after)
            && before != after
        {
            editor.push(
                g,
                &JsString::from("Rename"),
                update(&id, patch(vec![NodeField::Name(Slot::Value(after))])),
                update(&id, patch(vec![NodeField::Name(Slot::Value(before))])),
            );
        }
    }
    editor.undo.commit_batch();
    editor.request_render();
    Ok(())
}

/// `lockToAxis(dx, dy, lock)` (`move/drag.ts:113`).
fn lock_to_axis(dx: f64, dy: f64, lock: bool) -> (f64, f64) {
    if !lock {
        return (dx, dy);
    }
    if dx.abs() >= dy.abs() {
        (dx, 0.0)
    } else {
        (0.0, dy)
    }
}

/// `Math.sign`.
fn sign(value: f64) -> f64 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        value
    }
}

/// `Math.round`: halves toward +∞.
fn js_round(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

const IDENTITY: Mat3 = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// `geometry.reflections(node).y`.
fn reflection_y(g: &Graph, node: &SceneNode) -> f64 {
    let mut direction = 1.0;
    let mut current = Some(node.clone());
    let mut steps = 0;
    while let Some(layer) = current {
        if bool_truthy(&layer.flip_y) {
            direction = -direction;
        }
        current = parent_of(&layer).and_then(|id| g.node(&id).cloned());
        steps += 1;
        if steps > 10_000 {
            break;
        }
    }
    direction
}

impl Editor {
    /// `commitResize(nodeId, original)` (`editor/undo.ts:148`) for a plain box.
    pub fn commit_resize(&mut self, g: &mut Graph, id: &JsString, original: Rect) -> R<()> {
        crate::assert_node_editable(g, id)?;
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let final_rect = node_rect(node);
        self.push(
            g,
            &JsString::from("Resize"),
            update(id, rect_patch(final_rect)),
            update(id, rect_patch(original)),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Editor, Graph, CanvasInput) {
        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen =
            std::rc::Rc::new(std::cell::RefCell::new(move |_: &Graph| {
                next += 1;
                format!("0:{next}")
            }));
        let g = Graph::new(ids).expect("graph");
        let editor = Editor::new(&g).expect("editor");
        (editor, g, CanvasInput::default())
    }

    fn at(x: f64, y: f64) -> Pointer {
        Pointer {
            cx: x,
            cy: y,
            sx: x,
            sy: y,
            ..Pointer::default()
        }
    }

    fn drag(input: &mut CanvasInput, e: &mut Editor, g: &mut Graph, from: Pointer, to: Pointer) {
        input.press(e, g, from).expect("press");
        for step in 1..=10 {
            let t = f64::from(step) / 10.0;
            let p = Pointer {
                cx: from.cx + (to.cx - from.cx) * t,
                cy: from.cy + (to.cy - from.cy) * t,
                sx: from.sx + (to.sx - from.sx) * t,
                sy: from.sy + (to.sy - from.sy) * t,
                ..to
            };
            input.move_to(e, g, p).expect("move");
        }
        input.release(e, g).expect("release");
    }

    fn selected(e: &Editor, g: &Graph) -> SceneNode {
        g.node(&e.state.selected_ids[0]).cloned().expect("selected")
    }

    #[test]
    fn draws_moves_nudges_resizes_and_rotates_a_rectangle() {
        let (mut e, mut g, mut input) = setup();
        e.set_active_tool("RECTANGLE");
        drag(
            &mut input,
            &mut e,
            &mut g,
            at(350.0, 100.0),
            at(430.0, 160.0),
        );
        let rect = selected(&e, &g);
        assert_eq!(
            (n(&rect.x), n(&rect.y), n(&rect.width), n(&rect.height)),
            (350.0, 100.0, 80.0, 60.0)
        );
        assert_eq!(e.view.active_tool, "SELECT");
        drag(
            &mut input,
            &mut e,
            &mut g,
            at(390.0, 130.0),
            at(440.0, 230.0),
        );
        let rect = selected(&e, &g);
        assert_eq!((n(&rect.x), n(&rect.y)), (400.0, 200.0));
        e.nudge_selected(&mut g, 1.0, 0.0).expect("nudge");
        e.nudge_selected(&mut g, 0.0, 10.0).expect("nudge");
        e.flush_nudge(&mut g).expect("flush");
        drag(
            &mut input,
            &mut e,
            &mut g,
            at(481.0, 270.0),
            at(521.0, 300.0),
        );
        let rect = selected(&e, &g);
        assert_eq!((n(&rect.width), n(&rect.height)), (120.0, 90.0));
        drag(
            &mut input,
            &mut e,
            &mut g,
            at(461.0, 186.0),
            at(521.0, 246.0),
        );
        let rect = selected(&e, &g);
        assert!(
            (n(&rect.rotation) - 81.4692).abs() < 1e-3,
            "{}",
            n(&rect.rotation)
        );
        assert_eq!((n(&rect.x), n(&rect.y)), (401.0, 210.0));
    }

    #[test]
    fn types_a_text_layer_in_one_step_and_its_creation_in_another() {
        let (mut e, mut g, mut input) = setup();
        e.set_active_tool("TEXT");
        input
            .press(&mut e, &mut g, at(600.0, 200.0))
            .expect("press");
        input.release(&mut e, &mut g).expect("release");
        let text = selected(&e, &g);
        let created = (n(&text.width), n(&text.height));
        let session = input.text.as_mut().expect("typing");
        session.insert("Hello");
        input.sync_text(&mut e, &mut g).expect("sync");
        input.commit_text(&mut e, &mut g).expect("commit");
        let text = selected(&e, &g);
        assert_eq!(
            text.text.value().map(JsString::spelled).as_deref(),
            Some("Hello")
        );
        assert_eq!(
            text.name.value().map(JsString::spelled).as_deref(),
            Some("Hello")
        );
        e.undo_or_redo(&mut g, false).expect("undo");
        let text = g.node(&node_id(&text)).cloned().expect("still there");
        assert_eq!((n(&text.width), n(&text.height)), created);
        // Without fonts the empty line is estimated (`fontSize * 1.4`), as TS estimates it.
        assert_eq!(created, (200.0, 20.0));
    }

    /// Typing, pasting and deleting inside and at the edges of a bold range: after each change the
    /// layer's text and runs are those TS's typing handlers give (`runsAfterTyping` and
    /// `adjustRunsForDelete`, editing.ts), run over the same steps in
    /// `rust/target/lanes/u2b-scratch/typing/ts-seq.ts`.
    #[test]
    fn style_runs_follow_typing_in_a_bold_range() {
        use crate::e6::TextFormat;
        use scene_graph::types::{NodeField, NodePatch, Slot, encode_node_patch};
        let (mut e, mut g, mut input) = setup();
        e.set_active_tool("TEXT");
        input
            .press(&mut e, &mut g, at(600.0, 200.0))
            .expect("press");
        input.release(&mut e, &mut g).expect("release");
        let id = node_id(&selected(&e, &g));
        let units = |t: &str| t.encode_utf16().collect::<Vec<u16>>();
        input
            .text_typed(&mut e, &mut g, units("Hello world"), 7, 3)
            .expect("type");
        let all = |_: &JsString, _: f64, _: bool| true;
        input
            .format_text(&mut e, &mut g, TextFormat::Bold, &all)
            .expect("bold");
        let state = |g: &Graph| {
            let node = g.node(&id).expect("layer");
            let text = String::from_utf16_lossy(&node.text.value().expect("text").0);
            let runs = encode_node_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(
                node.style_runs.value().cloned().unwrap_or_default(),
            ))]));
            format!("{text} {runs}")
        };
        let bold = |start: u32, length: u32| {
            format!(
                r#"{{"styleRuns":[{{"length":{length},"start":{start},"style":{{"fontWeight":700}}}}]}}"#
            )
        };
        assert_eq!(state(&g), format!("Hello world {}", bold(3, 4)));
        // (selection anchor, caret) before the change, the text after it, and the caret after it.
        let steps: [(usize, usize, &str, usize, u32, u32); 7] = [
            (5, 5, "HelloX world", 6, 3, 5),   // inside the range
            (8, 8, "HelloX wYorld", 9, 3, 6),  // at its end: bold
            (3, 3, "HelZloX wYorld", 4, 4, 6), // at its start: plain
            (5, 7, "HelZlpq wYorld", 7, 4, 6), // pasted over a selection in it
            (7, 7, "HelZlp wYorld", 6, 4, 5),  // Backspace
            (2, 5, "Hep wYorld", 2, 2, 4),     // a selection deleted
            (0, 0, "日本Hep wYorld", 2, 4, 4), // typed at the start
        ];
        for (anchor, caret, text, after, start, length) in steps {
            let before = state(&g);
            input
                .text_typed(
                    &mut e,
                    &mut g,
                    units(&before[..before.find(" {").expect("runs")]),
                    caret,
                    anchor,
                )
                .expect("select");
            assert!(
                input
                    .text_typed(&mut e, &mut g, units(text), after, after)
                    .expect("type")
            );
            assert_eq!(
                state(&g),
                format!("{text} {}", bold(start, length)),
                "{text}"
            );
        }
    }

    /// ⌘B on a selected range while typing: what was typed is one step, the bold range another,
    /// and the runs are those TS's `toggleBoldInRange` writes (recorded in `core-editor-e6-rs`).
    #[test]
    fn bolds_a_selected_range_while_typing() {
        use crate::e6::TextFormat;
        use scene_graph::types::{NodeField, NodePatch, Slot, encode_node_patch};
        let (mut e, mut g, mut input) = setup();
        e.set_active_tool("TEXT");
        input
            .press(&mut e, &mut g, at(600.0, 200.0))
            .expect("press");
        input.release(&mut e, &mut g).expect("release");
        let id = node_id(&selected(&e, &g));
        let session = input.text.as_mut().expect("typing");
        session.insert("Hello world");
        session.anchor = 0;
        session.cursor = 5;
        input.sync_text(&mut e, &mut g).expect("sync");
        let all = |_: &JsString, _: f64, _: bool| true;
        assert!(
            input
                .format_text(&mut e, &mut g, TextFormat::Bold, &all)
                .expect("bold")
        );
        let runs = |g: &Graph| {
            let node = g.node(&id).expect("layer");
            encode_node_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(
                node.style_runs.value().cloned().unwrap_or_default(),
            ))]))
        };
        assert_eq!(
            runs(&g),
            r#"{"styleRuns":[{"length":5,"start":0,"style":{"fontWeight":700}}]}"#
        );
        // Still typing, from the same range.
        let session = input.text.as_ref().expect("still typing");
        assert_eq!((session.anchor, session.cursor), (0, 5));
        // ⌘B again on the bold range takes the weight back off.
        input
            .format_text(&mut e, &mut g, TextFormat::Bold, &all)
            .expect("unbold");
        assert_eq!(runs(&g), r#"{"styleRuns":[]}"#);
        e.undo_or_redo(&mut g, false).expect("undo");
        assert_eq!(
            runs(&g),
            r#"{"styleRuns":[{"length":5,"start":0,"style":{"fontWeight":700}}]}"#
        );
        e.undo_or_redo(&mut g, false).expect("undo");
        assert_eq!(runs(&g), r#"{"styleRuns":[]}"#);
        let text = g
            .node(&id)
            .expect("layer")
            .text
            .value()
            .map(JsString::spelled);
        assert_eq!(text.as_deref(), Some("Hello world"));
        // A family without the bold face is left as it is.
        input.text.as_mut().expect("typing").cursor = 5;
        let none = |_: &JsString, weight: f64, _: bool| weight < 700.0;
        assert!(
            input
                .format_text(&mut e, &mut g, TextFormat::Bold, &none)
                .expect("no face")
        );
        assert_eq!(runs(&g), r#"{"styleRuns":[]}"#);
    }
}
