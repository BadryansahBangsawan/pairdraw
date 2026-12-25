//! The editor state the screen passes draw from, as a plain struct the app canvas fills: the
//! viewport, the themes, the selection, and `RenderOverlays`' editing entries
//! (`renderer/types.ts`, `renderer/pipeline.ts` `renderFromEditorState`).

use std::collections::BTreeSet;

use scene_graph::types::{Color, JsString, VectorRegion};

use crate::{RulerTheme, SelectionTheme};

/// A rectangle as the editor state and the captures write it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A point the editor state holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

/// `GradientEdit` (`editor/types.ts:65`).
#[derive(Clone, Debug, PartialEq)]
pub struct GradientEdit {
    pub node_id: JsString,
    /// `'fills'` or `'strokes'`.
    pub paint: String,
    pub index: usize,
    pub stop: usize,
}

/// `ImageEdit` (`editor/types.ts:74`).
#[derive(Clone, Debug, PartialEq)]
pub struct ImageEdit {
    pub node_id: JsString,
    pub index: usize,
}

/// `MeasurementMode` (`renderer/types.ts:22`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeasurementMode {
    #[default]
    Off,
    Shallow,
    Deep,
}

/// `TextEditor.getCaretRect()` (`text/editor.ts`): a caret's x and its top and bottom, not a box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CaretRect {
    pub x: f64,
    pub y0: f64,
    pub y1: f64,
}

/// A caret along a text path: its two endpoints, in the node's flat text space
/// (`text/path/caret.ts` `PathTextCaret`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PathTextCaret {
    pub from: Vec2,
    pub to: Vec2,
}

/// `TextEditor`'s serialized state (`overlay-capture.ts` `serializeTextEditor`).
#[derive(Clone, Debug, PartialEq)]
pub struct TextEditorSnapshot {
    pub node_id: JsString,
    pub text: JsString,
    pub cursor: usize,
    pub selection_anchor: usize,
    pub text_direction: String,
    pub caret_visible: bool,
    pub caret_index: Option<usize>,
    pub has_selection: bool,
    pub caret_rect: Option<CaretRect>,
    pub selection_rects: Vec<RectF>,
    /// `getPathTextQuads()`: the boxes of every glyph along a text path.
    pub path_text_quads: Vec<Vec<Vec2>>,
    /// `getPathSelectionQuads()`: the selected glyphs along a text path.
    pub path_selection_quads: Vec<Vec<Vec2>>,
    /// `getPathCaret()`: the caret along a text path.
    pub path_caret: Option<PathTextCaret>,
}

/// `SnapGuide` (`scene-graph/src/snap.ts:7`).
#[derive(Clone, Debug, PartialEq)]
pub struct SnapGuide {
    pub axis: String,
    pub position: f64,
    pub from: f64,
    pub to: f64,
    pub marks: Vec<f64>,
    pub spacing: bool,
}

/// A guide's selection (`guides/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct GuideSelection {
    pub owner_id: JsString,
    pub guide_id: JsString,
}

/// A guide the pointer is over or is being dragged (`guides/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct GuidePreview {
    pub owner_id: JsString,
    pub axis: String,
    pub position: f64,
}

/// `GuideRedline` (`guides/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct GuideRedline {
    pub target_id: JsString,
    pub axis: String,
    pub from: f64,
    pub to: f64,
    pub cross: f64,
    pub value: f64,
}

/// `GuideOverlayState` (`guides/types.ts:20`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuideOverlayState {
    pub preview: Option<GuidePreview>,
    pub hovered: Option<GuideSelection>,
    pub selected: Option<GuideSelection>,
    pub redline: Option<GuideRedline>,
}

/// `layoutInsertIndicator` (`renderer/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutInsertIndicator {
    pub x: f64,
    pub y: f64,
    pub length: f64,
    /// `'HORIZONTAL'` or `'VERTICAL'`.
    pub direction: String,
}

/// A pen point and its tangents (`editor/types.ts` `/ canvas/pen-overlay.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct PenSegment {
    pub start: usize,
    pub end: usize,
    pub tangent_start: Vec2,
    pub tangent_end: Vec2,
}

/// `penState` as `renderFromEditorState` passes it.
#[derive(Clone, Debug, PartialEq)]
pub struct PenState {
    pub vertices: Vec<Vec2>,
    pub segments: Vec<PenSegment>,
    pub drag_tangent: Option<Vec2>,
    pub opposite_drag_tangent: Option<Vec2>,
    pub closing_start_tangent: Option<Vec2>,
    pub closing_to_first: bool,
    pub pending_close: bool,
    pub cursor_x: Option<f64>,
    pub cursor_y: Option<f64>,
}

/// `PencilState` (`editor/types.ts:147`).
#[derive(Clone, Debug, PartialEq)]
pub struct PencilState {
    pub points: Vec<Vec2>,
    pub straight_from: Option<usize>,
    pub preview_color: Color,
    pub preview_weight: f64,
}

/// `nodeEditState` (`renderer/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct NodeEditState {
    pub node_id: JsString,
    pub vertices: Vec<Vec2>,
    /// Each vertex's own corner radius in local units, when it has one (`region-hatch.ts:39`).
    pub vertex_corner_radii: Vec<Option<f64>>,
    pub segments: Vec<PenSegment>,
    /// The edited network's regions, which the hatch covers (`node-edit-overlay.ts:33`).
    pub regions: Vec<VectorRegion>,
    pub selected_vertex_indices: BTreeSet<usize>,
    pub selected_segment_indices: BTreeSet<usize>,
    pub selected_handles: BTreeSet<usize>,
    pub hovered_handle_info: Option<(usize, String)>,
    pub hovered_region: Option<usize>,
    pub selected_regions: BTreeSet<usize>,
    pub cut_tool: bool,
    pub points_transformable: bool,
    pub transform_box: Vec<Vec2>,
}

/// `PresenceCursor` (`renderer/types.ts:31`).
#[derive(Clone, Debug, PartialEq)]
pub struct PresenceCursor {
    pub id: Option<JsString>,
    pub kind: String,
    pub name: JsString,
    pub color: Color,
    pub x: f64,
    pub y: f64,
    pub selection: Vec<JsString>,
    pub status: Option<JsString>,
    pub outline: Vec<RectF>,
    pub focus: Option<RectF>,
    pub pulse: Option<bool>,
    pub sheen: Option<(RectF, f64)>,
    pub logo: Option<Vec<u8>>,
}

/// `DesignIssueHighlight` (`canvas/issues/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct DesignIssueHighlight {
    pub node_id: JsString,
    pub severity: String,
    pub min_size: Option<(f64, f64)>,
}

/// `autoLayoutHover` (`renderer/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct AutoLayoutHover {
    pub node_id: JsString,
    pub kind: String,
    pub axis: Option<String>,
    pub index: Option<usize>,
    pub side: Option<String>,
}

/// `layoutSpacing` (`renderer/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutSpacing {
    pub node_id: JsString,
}

/// `ShapeHandleHover` (`editor/types.ts:81`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeHandleHover {
    pub node_id: JsString,
    pub single: bool,
    pub handle: Option<String>,
    pub label: String,
    pub pointer: Vec2,
}

/// `ConnectorTarget` (`editor/connectors/attach.ts:45`).
#[derive(Clone, Debug, PartialEq)]
pub struct ConnectorTarget {
    pub node_id: JsString,
    pub magnet: String,
}

/// `RenderOverlays` (`renderer/types.ts:66`), as the screen passes read it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenOverlays {
    pub playing: bool,
    pub hovered_node_id: Option<JsString>,
    pub show_pixel_grid: Option<bool>,
    pub show_layout_grids: Option<bool>,
    pub show_annotations: bool,
    pub gradient_edit: Option<GradientEdit>,
    pub image_edit: Option<ImageEdit>,
    pub transforming: bool,
    pub measurement_mode: MeasurementMode,
    pub editing_text_id: Option<JsString>,
    pub renaming_label_id: Option<JsString>,
    pub text_editor: Option<TextEditorSnapshot>,
    pub marquee: Option<RectF>,
    pub snap_guides: Vec<SnapGuide>,
    pub guides: Option<GuideOverlayState>,
    /// `rotationPreview`: the node id and the angle it is drawn at.
    pub rotation_preview: Option<(JsString, f64)>,
    pub drop_target_id: Option<JsString>,
    pub layout_insert_indicator: Option<LayoutInsertIndicator>,
    pub pen_state: Option<PenState>,
    pub pencil_state: Option<PencilState>,
    pub node_edit_state: Option<NodeEditState>,
    pub presence_cursors: Vec<PresenceCursor>,
    pub design_issue_highlight: Option<DesignIssueHighlight>,
    pub code_focus_node_id: Option<JsString>,
    pub auto_layout_hover: Option<AutoLayoutHover>,
    pub layout_spacing: Option<LayoutSpacing>,
    pub shape_handle_hover: Option<ShapeHandleHover>,
    pub connector_target: Option<ConnectorTarget>,
    /// Where the pointer is while it drags a corner of the selection, in canvas coordinates; only the own look shows it.
    pub held_corner: Option<Vec2>,
}

impl ScreenOverlays {
    /// The rendered `RotationPreview` a draw passes down.
    pub fn rotation_preview(&self) -> Option<crate::RotationPreview<'_>> {
        self.rotation_preview
            .as_ref()
            .map(|(node_id, angle)| crate::RotationPreview {
                node_id,
                angle: *angle,
            })
    }
}

/// `renderFromEditorState`'s input: the editor state a screen pass draws from.
#[derive(Clone, Debug)]
pub struct ScreenState {
    pub page_id: JsString,
    /// The surface size, in device pixels.
    pub width: usize,
    pub height: usize,
    /// The canvas size, in CSS pixels.
    pub viewport_width: f64,
    pub viewport_height: f64,
    pub dpr: f64,
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
    pub show_rulers: bool,
    /// `r.editHandles = edits` (`pipeline.ts:115`): the editor profile's handles.
    pub edit_handles: bool,
    pub page_color: Color,
    pub ruler_theme: Option<RulerTheme>,
    pub selection_theme: SelectionTheme,
    pub playing: bool,
    pub selected_ids: BTreeSet<JsString>,
    pub scene_version: i64,
    pub overlays: ScreenOverlays,
}
