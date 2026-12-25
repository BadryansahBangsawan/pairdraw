//! `<name>.overlay.json` (`rust/parity/render/overlay-capture.ts`): the editor state the overlay
//! layer draws from, plus the scene script. It is read back into `ScreenState`.

use std::collections::{BTreeMap, BTreeSet};

use pairdraw_renderer::overlays::state::{
    AutoLayoutHover, CaretRect, ConnectorTarget, DesignIssueHighlight, GradientEdit,
    GuideOverlayState, GuidePreview, GuideRedline, GuideSelection, ImageEdit,
    LayoutInsertIndicator, LayoutSpacing, MeasurementMode, NodeEditState, PathTextCaret,
    PenSegment, PenState, PencilState, PresenceCursor, RectF, ScreenOverlays, ScreenState,
    ShapeHandleHover, SnapGuide, TextEditorSnapshot, Vec2,
};
use pairdraw_renderer::{RulerTheme, SelectionTheme};
use scene_graph::types::{Color, JsString, VectorRegion};
use serde::Deserialize;

fn color(value: &ColorJson) -> Color {
    Color {
        r: value.r,
        g: value.g,
        b: value.b,
        a: value.a,
    }
}

fn id(value: &str) -> JsString {
    JsString::from(value)
}

fn rect(value: &RectJson) -> RectF {
    RectF {
        x: value.x,
        y: value.y,
        width: value.width,
        height: value.height,
    }
}

fn vec2(value: &VectorJson) -> Vec2 {
    Vec2 {
        x: value.x,
        y: value.y,
    }
}

#[derive(Deserialize, Clone, Copy)]
pub struct ColorJson {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

#[derive(Deserialize)]
pub struct RulerThemeJson {
    background: ColorJson,
    tick: ColorJson,
    text: ColorJson,
}

#[derive(Deserialize)]
pub struct SelectionThemeJson {
    color: ColorJson,
    foreground: ColorJson,
}

#[derive(Deserialize)]
pub struct RectJson {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VectorJson {
    x: f64,
    y: f64,
    /// A vertex's own corner radius, when the capture recorded one (`region-hatch.ts`).
    #[serde(default)]
    corner_radius: Option<f64>,
}

#[derive(Deserialize)]
pub struct PathCaretJson {
    from: VectorJson,
    to: VectorJson,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashJson {
    pub node_id: String,
    pub start_time: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionJson {
    loops: Vec<Vec<f64>>,
    winding_rule: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradientEditJson {
    node_id: String,
    paint: String,
    index: usize,
    stop: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageEditJson {
    node_id: String,
    index: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaretRectJson {
    x: f64,
    y0: f64,
    y1: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextEditorJson {
    node_id: String,
    text: String,
    cursor: usize,
    selection_anchor: Option<usize>,
    text_direction: String,
    caret_visible: bool,
    caret_index: Option<usize>,
    has_selection: bool,
    caret_rect: Option<CaretRectJson>,
    selection_rects: Vec<RectJson>,
    #[serde(default)]
    path_text_quads: Vec<Vec<VectorJson>>,
    #[serde(default)]
    path_selection_quads: Vec<Vec<VectorJson>>,
    #[serde(default)]
    path_caret: Option<PathCaretJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapGuideJson {
    axis: String,
    position: f64,
    from: f64,
    to: f64,
    #[serde(default)]
    marks: Vec<f64>,
    #[serde(default)]
    spacing: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideSelectionJson {
    owner_id: String,
    guide_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidePreviewJson {
    owner_id: String,
    axis: String,
    position: f64,
}

#[derive(Deserialize)]
pub struct GuideRedlineJson {
    #[serde(rename = "targetId")]
    target_id: String,
    segment: GuideSegmentJson,
}

#[derive(Deserialize)]
pub struct GuideSegmentJson {
    axis: String,
    from: f64,
    to: f64,
    cross: f64,
    value: f64,
}

#[derive(Deserialize)]
pub struct GuidesJson {
    preview: Option<GuidePreviewJson>,
    hovered: Option<GuideSelectionJson>,
    selected: Option<GuideSelectionJson>,
    redline: Option<GuideRedlineJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutInsertJson {
    x: f64,
    y: f64,
    length: f64,
    direction: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PenSegmentJson {
    start: usize,
    end: usize,
    tangent_start: VectorJson,
    tangent_end: VectorJson,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PenJson {
    vertices: Vec<VectorJson>,
    segments: Vec<PenSegmentJson>,
    drag_tangent: Option<VectorJson>,
    opposite_drag_tangent: Option<VectorJson>,
    closing_start_tangent: Option<VectorJson>,
    closing_to_first: bool,
    #[serde(default)]
    pending_close: bool,
    cursor_x: Option<f64>,
    cursor_y: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PencilPreviewJson {
    color: ColorJson,
    weight: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PencilJson {
    points: Vec<VectorJson>,
    straight_from: Option<usize>,
    preview: PencilPreviewJson,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandleInfoJson {
    segment_index: usize,
    tangent_field: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeEditJson {
    node_id: String,
    vertices: Vec<VectorJson>,
    #[serde(default)]
    regions: Vec<RegionJson>,
    segments: Vec<PenSegmentJson>,
    #[serde(default)]
    selected_vertex_indices: Vec<usize>,
    selected_segment_indices: Option<Vec<usize>>,
    selected_handles: Option<Vec<usize>>,
    hovered_handle_info: Option<HandleInfoJson>,
    hovered_region: Option<usize>,
    selected_regions: Option<Vec<usize>>,
    #[serde(default)]
    cut_tool: bool,
    points_transformable: bool,
    transform_box: Option<Vec<VectorJson>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorJson {
    id: Option<String>,
    kind: String,
    name: String,
    color: ColorJson,
    x: f64,
    y: f64,
    #[serde(default)]
    selection: Vec<String>,
    status: Option<String>,
    #[serde(default)]
    outline: Vec<RectJson>,
    focus: Option<RectJson>,
    pulse: Option<bool>,
    sheen: Option<(RectJson, f64)>,
    logo: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueJson {
    node_id: String,
    severity: String,
    min_size: Option<(f64, f64)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoLayoutJson {
    node_id: String,
    kind: String,
    axis: Option<String>,
    index: Option<usize>,
    side: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSpacingJson {
    node_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapeHandleJson {
    node_id: String,
    single: bool,
    handle: Option<String>,
    label: String,
    pointer: VectorJson,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorTargetJson {
    node_id: String,
    magnet: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RotationPreviewJson {
    node_id: String,
    angle: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlaysJson {
    hovered_node_id: Option<String>,
    show_pixel_grid: Option<bool>,
    show_layout_grids: Option<bool>,
    show_annotations: Option<bool>,
    gradient_edit: Option<GradientEditJson>,
    image_edit: Option<ImageEditJson>,
    transforming: Option<bool>,
    measurement_mode: Option<String>,
    editing_text_id: Option<String>,
    renaming_label_id: Option<String>,
    text_editor: Option<TextEditorJson>,
    marquee: Option<RectJson>,
    snap_guides: Option<Vec<SnapGuideJson>>,
    guides: Option<GuidesJson>,
    rotation_preview: Option<RotationPreviewJson>,
    drop_target_id: Option<String>,
    layout_insert_indicator: Option<LayoutInsertJson>,
    pen_state: Option<PenJson>,
    pencil_state: Option<PencilJson>,
    node_edit_state: Option<NodeEditJson>,
    presence_cursors: Option<Vec<CursorJson>>,
    design_issue_highlight: Option<IssueJson>,
    code_focus_node_id: Option<String>,
    auto_layout_hover: Option<AutoLayoutJson>,
    layout_spacing: Option<LayoutSpacingJson>,
    shape_handle_hover: Option<ShapeHandleJson>,
    connector_target: Option<ConnectorTargetJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayFile {
    pub page_id: String,
    #[serde(default)]
    pub connector_label_placeholder: Option<String>,
    #[serde(default)]
    pub now_ms: Option<f64>,
    #[serde(default)]
    pub flashes: Vec<FlashJson>,
    pub width: usize,
    pub height: usize,
    viewport_width: f64,
    viewport_height: f64,
    dpr: f64,
    pan_x: f64,
    pan_y: f64,
    zoom: f64,
    show_rulers: bool,
    page_color: ColorJson,
    ruler_theme: Option<RulerThemeJson>,
    selection_theme: Option<SelectionThemeJson>,
    document_color_space: Option<String>,
    edit_chrome: bool,
    edit_handles: bool,
    playing: bool,
    scene_version: i64,
    selected_ids: Vec<String>,
    overlays: OverlaysJson,
    pub images: BTreeMap<String, String>,
    pub script: String,
}

fn segments(values: &[PenSegmentJson]) -> Vec<PenSegment> {
    values
        .iter()
        .map(|segment| PenSegment {
            start: segment.start,
            end: segment.end,
            tangent_start: vec2(&segment.tangent_start),
            tangent_end: vec2(&segment.tangent_end),
        })
        .collect()
}

fn set_of(values: &[usize]) -> BTreeSet<usize> {
    values.iter().copied().collect()
}

impl OverlayFile {
    /// The document colour space the capture recorded, which the script's graph also carries.
    pub fn document_color_space(&self) -> JsString {
        JsString::from(self.document_color_space.as_deref().unwrap_or("srgb"))
    }

    /// `renderFromEditorState`'s state, as the overlay layer reads it.
    pub fn screen_state(&self) -> ScreenState {
        let overlays = &self.overlays;
        let selection_theme =
            self.selection_theme
                .as_ref()
                .map_or_else(SelectionTheme::default, |theme| SelectionTheme {
                    color: color(&theme.color),
                    foreground: color(&theme.foreground),
                    look: None,
                });
        ScreenState {
            page_id: id(&self.page_id),
            width: self.width,
            height: self.height,
            viewport_width: self.viewport_width,
            viewport_height: self.viewport_height,
            dpr: self.dpr,
            pan_x: self.pan_x,
            pan_y: self.pan_y,
            zoom: self.zoom,
            show_rulers: self.show_rulers,
            edit_handles: self.edit_handles,
            page_color: color(&self.page_color),
            ruler_theme: self.ruler_theme.as_ref().map(|theme| RulerTheme {
                background: color(&theme.background),
                tick: color(&theme.tick),
                text: color(&theme.text),
            }),
            selection_theme,
            playing: !self.edit_chrome,
            selected_ids: if self.edit_chrome {
                self.selected_ids
                    .iter()
                    .map(|id| JsString::from(id.as_str()))
                    .collect()
            } else {
                BTreeSet::new()
            },
            scene_version: self.scene_version,
            overlays: ScreenOverlays {
                playing: self.playing,
                hovered_node_id: if self.edit_chrome {
                    overlays.hovered_node_id.as_deref().map(id)
                } else {
                    None
                },
                show_pixel_grid: overlays.show_pixel_grid,
                show_layout_grids: overlays.show_layout_grids,
                show_annotations: overlays.show_annotations.unwrap_or(false),
                gradient_edit: overlays.gradient_edit.as_ref().map(|edit| GradientEdit {
                    node_id: id(&edit.node_id),
                    paint: edit.paint.clone(),
                    index: edit.index,
                    stop: edit.stop,
                }),
                image_edit: overlays.image_edit.as_ref().map(|edit| ImageEdit {
                    node_id: id(&edit.node_id),
                    index: edit.index,
                }),
                transforming: overlays.transforming.unwrap_or(false),
                measurement_mode: match overlays.measurement_mode.as_deref() {
                    Some("shallow") => MeasurementMode::Shallow,
                    Some("deep") => MeasurementMode::Deep,
                    _ => MeasurementMode::Off,
                },
                editing_text_id: overlays.editing_text_id.as_deref().map(id),
                renaming_label_id: overlays.renaming_label_id.as_deref().map(id),
                text_editor: overlays
                    .text_editor
                    .as_ref()
                    .map(|editor| TextEditorSnapshot {
                        node_id: id(&editor.node_id),
                        text: JsString::from(editor.text.as_str()),
                        cursor: editor.cursor,
                        selection_anchor: editor.selection_anchor.unwrap_or(0),
                        text_direction: editor.text_direction.clone(),
                        caret_visible: editor.caret_visible,
                        caret_index: editor.caret_index,
                        has_selection: editor.has_selection,
                        caret_rect: editor.caret_rect.as_ref().map(|caret| CaretRect {
                            x: caret.x,
                            y0: caret.y0,
                            y1: caret.y1,
                        }),
                        selection_rects: editor.selection_rects.iter().map(rect).collect(),
                        path_text_quads: editor
                            .path_text_quads
                            .iter()
                            .map(|quad| quad.iter().map(vec2).collect())
                            .collect(),
                        path_selection_quads: editor
                            .path_selection_quads
                            .iter()
                            .map(|quad| quad.iter().map(vec2).collect())
                            .collect(),
                        path_caret: editor.path_caret.as_ref().map(|caret| PathTextCaret {
                            from: vec2(&caret.from),
                            to: vec2(&caret.to),
                        }),
                    }),
                marquee: overlays.marquee.as_ref().map(rect),
                snap_guides: overlays
                    .snap_guides
                    .as_ref()
                    .map_or_else(Vec::new, |guides| {
                        guides
                            .iter()
                            .map(|guide| SnapGuide {
                                axis: guide.axis.clone(),
                                position: guide.position,
                                from: guide.from,
                                to: guide.to,
                                marks: guide.marks.clone(),
                                spacing: guide.spacing,
                            })
                            .collect()
                    }),
                guides: overlays.guides.as_ref().map(|guides| GuideOverlayState {
                    preview: guides.preview.as_ref().map(|preview| GuidePreview {
                        owner_id: id(&preview.owner_id),
                        axis: preview.axis.clone(),
                        position: preview.position,
                    }),
                    hovered: guides.hovered.as_ref().map(|item| GuideSelection {
                        owner_id: id(&item.owner_id),
                        guide_id: id(&item.guide_id),
                    }),
                    selected: guides.selected.as_ref().map(|item| GuideSelection {
                        owner_id: id(&item.owner_id),
                        guide_id: id(&item.guide_id),
                    }),
                    redline: guides.redline.as_ref().map(|redline| GuideRedline {
                        target_id: id(&redline.target_id),
                        axis: redline.segment.axis.clone(),
                        from: redline.segment.from,
                        to: redline.segment.to,
                        cross: redline.segment.cross,
                        value: redline.segment.value,
                    }),
                }),
                rotation_preview: overlays
                    .rotation_preview
                    .as_ref()
                    .map(|preview| (id(&preview.node_id), preview.angle)),
                drop_target_id: overlays.drop_target_id.as_deref().map(id),
                layout_insert_indicator: overlays.layout_insert_indicator.as_ref().map(
                    |indicator| LayoutInsertIndicator {
                        x: indicator.x,
                        y: indicator.y,
                        length: indicator.length,
                        direction: indicator.direction.clone(),
                    },
                ),
                pen_state: overlays.pen_state.as_ref().map(|pen| PenState {
                    vertices: pen.vertices.iter().map(vec2).collect(),
                    segments: segments(&pen.segments),
                    drag_tangent: pen.drag_tangent.as_ref().map(vec2),
                    opposite_drag_tangent: pen.opposite_drag_tangent.as_ref().map(vec2),
                    closing_start_tangent: pen.closing_start_tangent.as_ref().map(vec2),
                    closing_to_first: pen.closing_to_first,
                    pending_close: pen.pending_close,
                    cursor_x: pen.cursor_x,
                    cursor_y: pen.cursor_y,
                }),
                pencil_state: overlays.pencil_state.as_ref().map(|pencil| PencilState {
                    points: pencil.points.iter().map(vec2).collect(),
                    straight_from: pencil.straight_from,
                    preview_color: color(&pencil.preview.color),
                    preview_weight: pencil.preview.weight,
                }),
                node_edit_state: overlays.node_edit_state.as_ref().map(|edit| NodeEditState {
                    node_id: id(&edit.node_id),
                    vertices: edit.vertices.iter().map(vec2).collect(),
                    vertex_corner_radii: edit
                        .vertices
                        .iter()
                        .map(|vertex| vertex.corner_radius)
                        .collect(),
                    regions: edit
                        .regions
                        .iter()
                        .map(|region| VectorRegion {
                            loops: region.loops.clone(),
                            winding_rule: if region.winding_rule == "EVENODD" {
                                scene_graph::types::WindingRule::Evenodd
                            } else {
                                scene_graph::types::WindingRule::Nonzero
                            },
                            key_order: scene_graph::types::KeyOrder::default(),
                        })
                        .collect(),
                    segments: segments(&edit.segments),
                    selected_vertex_indices: set_of(&edit.selected_vertex_indices),
                    selected_segment_indices: edit
                        .selected_segment_indices
                        .as_ref()
                        .map_or_else(BTreeSet::new, |values| set_of(values)),
                    selected_handles: edit
                        .selected_handles
                        .as_ref()
                        .map_or_else(BTreeSet::new, |values| set_of(values)),
                    hovered_handle_info: edit
                        .hovered_handle_info
                        .as_ref()
                        .map(|info| (info.segment_index, info.tangent_field.clone())),
                    hovered_region: edit.hovered_region,
                    selected_regions: edit
                        .selected_regions
                        .as_ref()
                        .map_or_else(BTreeSet::new, |values| set_of(values)),
                    cut_tool: edit.cut_tool,
                    points_transformable: edit.points_transformable,
                    transform_box: edit
                        .transform_box
                        .as_ref()
                        .map_or_else(Vec::new, |values| values.iter().map(vec2).collect()),
                }),
                presence_cursors: overlays.presence_cursors.as_ref().map_or_else(
                    Vec::new,
                    |cursors| {
                        cursors
                            .iter()
                            .map(|cursor| PresenceCursor {
                                id: cursor.id.as_deref().map(id),
                                kind: cursor.kind.clone(),
                                name: id(&cursor.name),
                                color: color(&cursor.color),
                                x: cursor.x,
                                y: cursor.y,
                                selection: cursor
                                    .selection
                                    .iter()
                                    .map(|item| JsString::from(item.as_str()))
                                    .collect(),
                                status: cursor.status.as_deref().map(id),
                                outline: cursor.outline.iter().map(rect).collect(),
                                focus: cursor.focus.as_ref().map(rect),
                                pulse: cursor.pulse,
                                sheen: cursor.sheen.as_ref().map(|(area, at)| (rect(area), *at)),
                                logo: cursor
                                    .logo
                                    .as_deref()
                                    .and_then(|encoded| crate::decode_base64(encoded).ok()),
                            })
                            .collect()
                    },
                ),
                design_issue_highlight: overlays.design_issue_highlight.as_ref().map(|issue| {
                    DesignIssueHighlight {
                        node_id: id(&issue.node_id),
                        severity: issue.severity.clone(),
                        min_size: issue.min_size,
                    }
                }),
                code_focus_node_id: overlays.code_focus_node_id.as_deref().map(id),
                auto_layout_hover: overlays.auto_layout_hover.as_ref().map(|hover| {
                    AutoLayoutHover {
                        node_id: id(&hover.node_id),
                        kind: hover.kind.clone(),
                        axis: hover.axis.clone(),
                        index: hover.index,
                        side: hover.side.clone(),
                    }
                }),
                layout_spacing: overlays
                    .layout_spacing
                    .as_ref()
                    .map(|spacing| LayoutSpacing {
                        node_id: id(&spacing.node_id),
                    }),
                shape_handle_hover: overlays.shape_handle_hover.as_ref().map(|hover| {
                    ShapeHandleHover {
                        node_id: id(&hover.node_id),
                        single: hover.single,
                        handle: hover.handle.clone(),
                        label: hover.label.clone(),
                        pointer: vec2(&hover.pointer),
                    }
                }),
                connector_target: overlays.connector_target.as_ref().map(|target| {
                    ConnectorTarget {
                        node_id: id(&target.node_id),
                        magnet: target.magnet.clone(),
                    }
                }),
                held_corner: None,
            },
        }
    }
}
