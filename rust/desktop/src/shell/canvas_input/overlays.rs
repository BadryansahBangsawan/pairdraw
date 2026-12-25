//! What the renderer draws of the input (`RenderOverlays`): the hover, the guides, the measuring,
//! the drop target and its insertion line, from the gesture and the editor's view.

use canvas_input::guide_drags::GuideSelection as DraggedGuide;
use core_editor::e5::gradient_edit::PaintList;
use pairdraw_renderer::overlays::state::{
    AutoLayoutHover, ConnectorTarget, GradientEdit, GuideOverlayState, GuidePreview, GuideRedline,
    GuideSelection, ImageEdit, LayoutInsertIndicator, LayoutSpacing, MeasurementMode, PencilState,
    ScreenOverlays, ShapeHandleHover, SnapGuide, Vec2,
};
use scene_graph::types::{Color, JsString};

use crate::App;

pub(super) fn guide_selection(guide: Option<&DraggedGuide>) -> Option<GuideSelection> {
    guide.map(|guide| GuideSelection {
        owner_id: guide.owner_id.clone(),
        guide_id: guide.guide_id.clone(),
    })
}

impl App {
    /// Fills the overlays the canvas input decides.
    pub(crate) fn input_overlays(&self, overlays: &mut ScreenOverlays) {
        let gesture = &self.input.gesture;
        let view = &self.editor.view;
        overlays.transforming = view.transforming;
        overlays.node_edit_state = self.drawn_path();
        overlays.gradient_edit = self.editor.gradient_edit_state().map(|edit| GradientEdit {
            node_id: edit.node.clone(),
            paint: match edit.paint {
                PaintList::Fills => "fills".to_owned(),
                PaintList::Strokes => "strokes".to_owned(),
            },
            index: edit.index as usize,
            stop: edit.stop as usize,
        });
        overlays.image_edit = self
            .editor
            .image_edit_state()
            .map(|(node_id, index)| ImageEdit { node_id, index });
        overlays.held_corner = gesture.held_corner().map(|(x, y)| Vec2 { x, y });
        overlays.connector_target = gesture
            .connector_target()
            .map(|(node_id, magnet)| ConnectorTarget { node_id, magnet });
        overlays.pencil_state = canvas_input::pencil::live_stroke(&self.editor).map(|stroke| {
            let part = |key: &str, missing: f64| {
                stroke
                    .color
                    .get(key)
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(missing)
            };
            PencilState {
                points: stroke.points.iter().map(|&(x, y)| Vec2 { x, y }).collect(),
                straight_from: None,
                preview_color: Color {
                    r: part("r", 0.0),
                    g: part("g", 0.0),
                    b: part("b", 0.0),
                    a: part("a", 1.0),
                },
                preview_weight: stroke.weight,
            }
        });
        overlays.measurement_mode = match view.measurement_mode {
            "shallow" => MeasurementMode::Shallow,
            "deep" => MeasurementMode::Deep,
            _ => MeasurementMode::Off,
        };
        overlays.hovered_node_id = view.hovered_node_id.clone();
        // Code mode measures to the layer under the pointer, or to the parent.
        if self.inspecting
            && overlays.measurement_mode == MeasurementMode::Off
            && self.input.gesture.drag.is_none()
        {
            overlays.measurement_mode = MeasurementMode::Shallow;
            let selected = &self.editor.state.selected_ids;
            overlays.hovered_node_id = overlays
                .hovered_node_id
                .take()
                .filter(|id| !selected.contains(id));
        }
        overlays.renaming_label_id = view.renaming_label_id.clone();
        overlays.drop_target_id = view.drop_target_id.clone();
        overlays.layout_insert_indicator =
            view.layout_insert_indicator
                .as_ref()
                .map(|line| LayoutInsertIndicator {
                    x: line.x,
                    y: line.y,
                    length: line.length,
                    direction: line.direction.to_owned(),
                });
        overlays.auto_layout_hover = view
            .auto_layout_hover
            .as_ref()
            .map(|hover| AutoLayoutHover {
                node_id: hover.node_id.clone(),
                kind: hover.kind.to_owned(),
                axis: hover.axis.map(str::to_owned),
                index: hover.index.map(|index| index as usize),
                side: hover.side.map(str::to_owned),
            });
        overlays.layout_spacing = view
            .layout_spacing_node_id
            .as_ref()
            .map(|id| LayoutSpacing {
                node_id: id.clone(),
            });
        overlays.shape_handle_hover =
            gesture
                .shape_handle_hover
                .as_ref()
                .map(|hover| ShapeHandleHover {
                    node_id: JsString::from(hover.node_id.as_str()),
                    single: hover.single,
                    handle: hover.handle.map(|handle| handle.name().to_owned()),
                    label: hover.label.to_owned(),
                    pointer: Vec2 {
                        x: hover.pointer.0,
                        y: hover.pointer.1,
                    },
                });
        // The drags the drawing tools own keep their guides apart from the gesture's.
        overlays.snap_guides = gesture
            .guide_guides
            .iter()
            .map(|guide| SnapGuide {
                axis: guide.axis.to_owned(),
                position: guide.position,
                from: guide.from,
                to: guide.to,
                marks: guide.marks.clone().unwrap_or_default(),
                spacing: guide.spacing,
            })
            .chain(gesture.canvas.snap_guides.iter().map(|guide| SnapGuide {
                axis: guide.axis.to_string(),
                position: guide.position,
                from: guide.from,
                to: guide.to,
                marks: Vec::new(),
                spacing: false,
            }))
            .collect();
        let guides = GuideOverlayState {
            preview: gesture.guide_preview.as_ref().map(|preview| GuidePreview {
                owner_id: preview.owner_id.clone(),
                axis: preview.axis.to_owned(),
                position: preview.position,
            }),
            hovered: guide_selection(gesture.guide_hovered.as_ref()),
            selected: self.selected_guide.clone(),
            redline: gesture.guide_redline.as_ref().map(|line| GuideRedline {
                target_id: JsString::from(line.target_id.as_str()),
                axis: line.segment.axis.to_owned(),
                from: line.segment.from,
                to: line.segment.to,
                cross: line.segment.cross,
                value: line.segment.value,
            }),
        };
        overlays.guides = (guides != GuideOverlayState::default()).then_some(guides);
    }
}
