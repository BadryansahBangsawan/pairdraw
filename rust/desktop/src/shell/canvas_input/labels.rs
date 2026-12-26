//! The titles drawn above frames, sections and components as handles of their layer
//! (`canvas/labels/hit-test.ts`, `canvas/labels/edit.ts`): a click selects, a drag moves, a
//! double-click renames in place.

use canvas_input::gesture::GestureDrag;
use core_editor::Editor;
use core_editor::canvas_input::Pointer;
use core_font_host::FontHost;
use pairdraw_renderer::RotationPreview;
use pairdraw_renderer::labels::cache::LabelCache;
use pairdraw_renderer::labels::layout::{
    LabelKind, LabelTextMetrics, label_layout, label_viewport,
};
use pairdraw_renderer::labels::paragraph::build_label_paragraph;
use pairdraw_renderer::labels::transform::{frame_label_placement, label_transform};
use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot};

use super::{Done, Input};
use crate::App;
use crate::viewport::Viewport;

/// A zoom at which no handle of a layer reaches far into it: a press there takes the layer.
const HANDLES_OUT_OF_THE_WAY: f64 = 1e6;

/// The point a title is looked up at, and what its size depends on.
pub(super) struct At<'a> {
    pub viewport: &'a Viewport,
    pub host: Option<&'a FontHost>,
    /// Edits made outside the editor (MCP), which change what is on the page too.
    pub edits: i64,
    pub x: f64,
    pub y: f64,
}

/// The layers of the page that show a title.
#[derive(Debug)]
pub(super) struct Titles(LabelCache);

impl Default for Titles {
    fn default() -> Self {
        Titles(LabelCache::new())
    }
}

/// The title being renamed (`CanvasLabelEdit`).
#[derive(Clone, Debug)]
pub struct TitleEdit {
    pub node_id: JsString,
    pub kind: LabelKind,
    /// What is typed so far, starting from the layer's name.
    pub value: String,
}

/// The order a press looks for a title in (`hitTestLabel`).
const PRESS_ORDER: [LabelKind; 3] = [LabelKind::Component, LabelKind::Section, LabelKind::Frame];
/// The order a double-click looks for one in (`startLabelRename`).
const RENAME_ORDER: [LabelKind; 3] = [LabelKind::Section, LabelKind::Component, LabelKind::Frame];

fn is_on(field: &scene_graph::types::Field<bool>, absent: bool) -> bool {
    field.value().copied().unwrap_or(absent)
}

impl Titles {
    /// `catalogHitTest(kind)`: the topmost title of a kind under a point.
    fn hit(
        &mut self,
        editor: &Editor,
        graph: &Graph,
        at: &At,
        preview: Option<&(JsString, f64)>,
        kind: LabelKind,
        locked: bool,
    ) -> Option<JsString> {
        let host = at.host?;
        self.0.update(
            graph,
            Some(&editor.state.current_page_id),
            editor.view.scene_version as i64,
            editor.undo.changes() as i64 + at.edits,
        );
        let zoom = at.viewport.zoom;
        let preview = preview.map(|(node_id, angle)| RotationPreview {
            node_id,
            angle: *angle,
        });
        let shown = label_viewport(
            pairdraw_renderer::Viewport {
                x: -at.viewport.pan_x / zoom,
                y: -at.viewport.pan_y / zoom,
                w: at.viewport.width / zoom,
                h: at.viewport.height / zoom,
            },
            zoom,
        );
        let titled = match kind {
            LabelKind::Section => self.0.sections(graph, shown, preview),
            LabelKind::Component => self.0.components(graph, shown, preview),
            LabelKind::Frame => self.0.frames(graph, shown, preview),
        };
        titled
            .iter()
            .rev()
            .filter(|title| {
                is_on(&title.node.visible, true) && (locked || !is_on(&title.node.locked, false))
            })
            .find(|title| {
                on_title(
                    graph,
                    title.node,
                    kind,
                    title.nested,
                    preview,
                    zoom,
                    host,
                    (at.x, at.y),
                )
            })
            .and_then(|title| title.node.id.value().cloned())
    }

    /// `hitTestLabel(cx, cy, fns)`.
    fn topmost(
        &mut self,
        editor: &Editor,
        graph: &Graph,
        at: &At,
        preview: Option<&(JsString, f64)>,
        locked: bool,
    ) -> Option<JsString> {
        PRESS_ORDER
            .into_iter()
            .find_map(|kind| self.hit(editor, graph, at, preview, kind, locked))
    }
}

/// `hitLabel(...)`: whether a point is on the title of a layer, as large as its text is drawn.
#[expect(
    clippy::too_many_arguments,
    reason = "the arguments of `hitLabel` in labels/hit-test.ts"
)]
fn on_title(
    graph: &Graph,
    node: &SceneNode,
    kind: LabelKind,
    inside: bool,
    preview: Option<RotationPreview<'_>>,
    zoom: f64,
    host: &FontHost,
    point: (f64, f64),
) -> bool {
    let (x, y, rotation, width) = if kind == LabelKind::Frame {
        let place = frame_label_placement(graph, node, preview, (0.0, 0.0));
        (place.x, place.y, place.rotation, place.width)
    } else {
        let place = label_transform(graph, node, preview, (0.0, 0.0));
        let width = node.width.value().copied().unwrap_or(0.0);
        (place.x, place.y, place.rotation, width)
    };
    let width = width * zoom;
    let Some(layout) = label_layout(kind, width, inside, None) else {
        return false;
    };
    // `labelLocalPoint(placement, zoom, point)`: from the title's corner, in screen pixels.
    let angle = -rotation.to_radians();
    let (dx, dy) = ((point.0 - x) * zoom, (point.1 - y) * zoom);
    let local = (
        dx * angle.cos() - dy * angle.sin(),
        dx * angle.sin() + dy * angle.cos(),
    );
    let top = f64::from(layout.bounds.top);
    if local.0 < 0.0
        || local.0 > width
        || local.1 < top
        || (kind == LabelKind::Section && local.1 > f64::from(layout.bounds.bottom))
    {
        return false;
    }
    let Ok(text) = build_label_paragraph(
        host.faces(),
        node.name.value().map_or(&[][..], |name| name.0.as_slice()),
        layout.font_size,
        layout.max_text_width,
        skia_safe::Color4f::new(0.0, 0.0, 0.0, 1.0),
        layout.font_weight,
    ) else {
        return false;
    };
    let metrics = LabelTextMetrics {
        width: text.width,
        height: text.height,
    };
    label_layout(kind, width, inside, Some(metrics)).is_some_and(|layout| {
        let bounds = layout.bounds;
        (f64::from(bounds.left)..=f64::from(bounds.right)).contains(&local.0)
            && (f64::from(bounds.top)..=f64::from(bounds.bottom)).contains(&local.1)
    })
}

impl Input {
    /// The title under a point, of a locked layer too when `locked` (a right-click takes those).
    pub(super) fn title_at(
        &mut self,
        editor: &Editor,
        graph: &Graph,
        at: &At,
        locked: bool,
    ) -> Option<JsString> {
        let preview = self.gesture.canvas.rotation_preview.clone();
        self.labels
            .topmost(editor, graph, at, preview.as_ref(), locked)
    }

    /// `updateHoveredNode` and the rotation cursor's exception: a title is hovered as its layer,
    /// unless ⌘ reaches for what is under it.
    pub(super) fn hover_title(
        &mut self,
        editor: &mut Editor,
        graph: &Graph,
        pointer: &Pointer,
        at: &At,
    ) {
        if self.gesture.guide_hovered.is_some() || editor.view.measurement_mode == "deep" {
            return;
        }
        let Some(title) = self.title_at(editor, graph, at, false) else {
            return;
        };
        if self
            .gesture
            .cursor
            .as_deref()
            .is_some_and(super::cursor::rotates)
        {
            self.gesture.cursor = None;
        }
        if !pointer.meta && !pointer.ctrl {
            let hovered = (!editor.state.selected_ids.contains(&title)).then_some(title);
            editor.set_overlay_id("setHoveredNode", hovered);
        }
    }

    /// The title a press takes: guides, rulers and the selection's handles come before it, its
    /// rotation corners after it (`tryStartHandleDrag`).
    pub(super) fn pressed_title(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        pointer: &Pointer,
        at: &At,
    ) -> Done<Option<JsString>> {
        let Some(title) = self.title_at(editor, graph, at, false) else {
            return Ok(None);
        };
        let ruler = self.gesture.show_rulers
            && canvas_input::guides::ruler_axis(pointer.sx, pointer.sy).is_some();
        self.gesture.hover(editor, graph, pointer)?;
        let handle = self
            .gesture
            .cursor
            .as_deref()
            .is_some_and(|cursor| !super::cursor::rotates(cursor))
            || self
                .gesture
                .shape_handle_hover
                .as_ref()
                .is_some_and(|hover| hover.handle.is_some())
            || (editor.view.active_tool == "SCALE"
                && canvas_input::scale_drag::on_selection_handle(
                    &self.gesture,
                    editor,
                    graph,
                    pointer,
                ));
        Ok((!ruler && !handle).then_some(title))
    }

    /// `pressLayers(titleHit, ...)`: the title's layer is selected, and moves with the pointer.
    /// The gesture finds what it presses from a point, so it is given one on the layer; the drag
    /// then starts from where the pointer really is.
    pub(super) fn press_title(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        pointer: Pointer,
        title: &JsString,
    ) -> Done<()> {
        let typing = editor.e6.editing_text_id.is_some();
        if typing {
            self.gesture.canvas.commit_text(editor, graph)?;
            self.gesture.text_edit = None;
        }
        let before = editor.state.selected_ids.clone();
        let was_selected = before.contains(title);
        if !was_selected {
            editor.select(graph, std::slice::from_ref(title), pointer.shift)?;
        }
        let selection = editor.state.selected_ids.clone();
        let zoom = editor.view.place.zoom;
        for (cx, cy) in points_on(graph, title) {
            editor.view.place.zoom = HANDLES_OUT_OF_THE_WAY;
            let pressed = self.gesture.press(
                editor,
                graph,
                Pointer {
                    cx,
                    cy,
                    shift: false,
                    meta: false,
                    ctrl: false,
                    ..pointer
                },
            );
            editor.view.place.zoom = zoom;
            pressed?;
            let moves = matches!(self.gesture.drag, Some(GestureDrag::Move(_)))
                && (pointer.alt || editor.state.selected_ids == selection);
            if moves {
                break;
            }
            // Another layer covers this point.
            self.gesture.cancel(editor, graph)?;
            editor.set_selected_ids(selection.clone());
        }
        if self.gesture.click_count == 1 {
            self.gesture.selected_before_click_sequence = before;
        }
        self.gesture.last_pointer = Some(pointer);
        if let Some(GestureDrag::Move(drag)) = self.gesture.drag.as_mut() {
            (drag.start_x, drag.start_y) = (pointer.cx, pointer.cy);
            (drag.current_x, drag.current_y) = (pointer.cx, pointer.cy);
            drag.select_on_click = None;
            drag.click_deselects_id = (pointer.shift && was_selected).then(|| title.clone());
        } else if pointer.shift && was_selected {
            editor.select(graph, std::slice::from_ref(title), true)?;
        }
        Ok(())
    }

    /// `startLabelRename(cx, cy)`: the title under a double-click opens for typing, its layer
    /// selected; a component of a read-only library keeps its name.
    pub(super) fn rename_title_at(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        at: &At,
    ) -> Done<bool> {
        let preview = self.gesture.canvas.rotation_preview.clone();
        for kind in RENAME_ORDER {
            let Some(title) = self
                .labels
                .hit(editor, graph, at, preview.as_ref(), kind, false)
            else {
                continue;
            };
            editor.select(graph, std::slice::from_ref(&title), false)?;
            if core_editor::assert_node_editable(graph, &title).is_ok() {
                let value = graph
                    .node(&title)
                    .and_then(|node| node.name.value())
                    .map(JsString::spelled)
                    .unwrap_or_default();
                editor.set_overlay_id("setRenamingLabel", Some(title.clone()));
                self.renaming = Some(TitleEdit {
                    node_id: title,
                    kind,
                    value,
                });
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// `commit()` of the title editor: the trimmed name, as one `Rename layer` step.
    pub fn commit_title(&mut self, editor: &mut Editor, graph: &mut Graph) -> Done<()> {
        let Some(edit) = self.renaming.take() else {
            return Ok(());
        };
        editor.set_overlay_id("setRenamingLabel", None);
        let typed = edit.value.trim();
        let current = graph
            .node(&edit.node_id)
            .and_then(|node| node.name.value())
            .map(JsString::spelled);
        match current {
            Some(name) if !typed.is_empty() && typed != name => editor.update_node_with_undo(
                graph,
                &edit.node_id,
                &NodePatch(vec![NodeField::Name(Slot::Value(JsString::from(typed)))]),
                JsString::from("Rename layer"),
            ),
            _ => Ok(()),
        }
    }

    pub fn cancel_title(&mut self, editor: &mut Editor) {
        if self.renaming.take().is_some() {
            editor.set_overlay_id("setRenamingLabel", None);
        }
    }
}

impl App {
    /// The layer whose title is under a canvas point, a locked one too.
    pub fn title_under(&mut self, x: f64, y: f64) -> Option<JsString> {
        let host = self.render.font_host();
        let viewport = self.viewport;
        let at = At {
            viewport: &viewport,
            host: host.as_deref(),
            edits: self.mcp_edits as i64,
            x,
            y,
        };
        self.input
            .title_at(&self.editor, self.document.graph(), &at, true)
    }
}

/// Points spread over a layer, its middle first.
fn points_on(graph: &Graph, id: &JsString) -> Vec<(f64, f64)> {
    let Some(node) = graph.node(id) else {
        return Vec::new();
    };
    let world = graph.world_matrix_of(node);
    if invert(&world).is_none() {
        return Vec::new();
    }
    let side = |field: &scene_graph::types::Field<f64>| field.value().copied().unwrap_or(0.0);
    let (width, height) = (side(&node.width), side(&node.height));
    let steps = [0.5, 0.25, 0.75, 0.05, 0.95];
    steps
        .iter()
        .flat_map(|down| steps.iter().map(move |along| (*along, *down)))
        .map(|(along, down)| map_point(&world, along * width, down * height))
        .collect()
}
