//! The canvas input of a document (`useCanvasInput.ts`): the app's side of
//! [`canvas_input::gesture::Gesture`]. It turns window events into gesture calls and does what the
//! gesture has no access to: the laid-out text under the pointer, the drawn layer titles, links,
//! cursors and the small editors that open on the canvas.

pub mod cursor;
pub mod drops;
pub mod edits;
pub mod keys;
pub mod labels;
pub mod overlays;
pub mod path;
mod pencil;
pub mod popovers;
pub mod text;
pub mod wheel;

use std::ops::{Deref, DerefMut};
use std::time::Instant;

use canvas_input::gesture::{Gesture, GestureDrag, TextEditState};
use core_editor::Editor;
use core_editor::canvas_input::{CanvasInput, Pointer};
use core_editor::view::AutoLayoutHover;
use scene_graph::scene::Graph;
use scene_graph::types::{HyperlinkTarget, JsString};

use crate::{App, PointerKind};

type Done<T> = Result<T, String>;

/// How far a press may move and still be half of a double-click, in screen pixels.
const DOUBLE_CLICK_REACH: f64 = 5.0;

/// The canvas input of one editor. It reads as the [`CanvasInput`] inside it, which holds the
/// text being typed and the drags the drawing tools own.
#[derive(Debug)]
pub struct Input {
    pub gesture: Gesture,
    labels: labels::Titles,
    /// The clock `performance.now()` counts from.
    started: Instant,
    /// The time a test gives instead of the clock's (`now`), so that a busy computer does not part its clicks.
    pub at: Option<f64>,
    /// Where the second press of a double-click went down, until its release.
    second_press: Option<(f64, f64)>,
    /// The link a click would follow, while ⌘ is held over it.
    pub link: Option<HyperlinkTarget>,
    /// The title being renamed on the canvas.
    pub renaming: Option<labels::TitleEdit>,
    /// Where the pointer last was on the canvas (`cursorCanvasX`), which pasted images go to.
    pointer: Option<(f64, f64)>,
    /// The tool Space put aside for the hand (`bindSpaceHandTool`).
    pub tool_before_space: Option<&'static str>,
    shift_held: bool,
    restyled_pencil: pencil::Restyled,
    /// The empty connector label shown in the size of its hint, and its own size.
    fitted_label: Option<(JsString, f64, f64)>,
}

impl Default for Input {
    fn default() -> Self {
        Input {
            gesture: Gesture::new(),
            labels: labels::Titles::default(),
            started: Instant::now(),
            at: None,
            second_press: None,
            link: None,
            renaming: None,
            pointer: None,
            tool_before_space: None,
            shift_held: false,
            restyled_pencil: pencil::Restyled::default(),
            fitted_label: None,
        }
    }
}

impl Deref for Input {
    type Target = CanvasInput;

    fn deref(&self) -> &CanvasInput {
        &self.gesture.canvas
    }
}

impl DerefMut for Input {
    fn deref_mut(&mut self) -> &mut CanvasInput {
        &mut self.gesture.canvas
    }
}

/// What the overlays show for a hovering pointer: only a change redraws the canvas.
#[derive(PartialEq)]
struct HoverShown {
    node: Option<JsString>,
    layout: Option<AutoLayoutHover>,
    measuring: &'static str,
    handle: Option<(String, Option<&'static str>, (f64, f64))>,
    guide: Option<canvas_input::guide_drags::GuideSelection>,
    path: Option<PathHover>,
    connector: Option<(JsString, String)>,
}

/// The handle and region of the open path under the pointer, and the lines its next point snaps to.
type PathHover = (Option<(usize, String)>, Option<usize>, Vec<(String, f64)>);

impl Input {
    /// Where the pointer last was on the canvas.
    pub fn canvas_pointer(&self) -> Option<(f64, f64)> {
        self.pointer
    }

    /// Whether a drag is in progress, of either kind.
    pub fn dragging(&self) -> bool {
        self.gesture.drag_kind().is_some()
    }

    pub fn moving(&self) -> bool {
        matches!(self.gesture.drag, Some(GestureDrag::Move(_)))
    }

    /// Drops the drag in progress with everything it previewed (`cancelPointerInteraction`).
    pub fn cancel(&mut self, editor: &mut Editor, graph: &mut Graph) -> Done<()> {
        self.second_press = None;
        self.link = None;
        self.shift_held = false;
        self.gesture.cancel_interaction(editor, graph)
    }

    /// The pointer left the canvas (`mouseleave`).
    pub fn leave(&mut self, editor: &mut Editor) {
        self.link = None;
        self.gesture.canvas.hovered = None;
        self.gesture.leave(editor);
        if !self.dragging() {
            editor.set_auto_layout_hover(None);
        }
    }

    /// `performance.now()`.
    pub fn now(&self) -> f64 {
        self.at
            .unwrap_or_else(|| self.started.elapsed().as_secs_f64() * 1000.0)
    }

    /// Runs the gesture's timers up to now.
    fn tick(&mut self, editor: &mut Editor, graph: &mut Graph) -> Done<()> {
        self.gesture.advance_time(editor, graph, self.now())
    }

    /// The gesture's text state from the text being typed, which the text field changes too.
    fn text_in(&mut self) {
        self.gesture.text_edit = self.gesture.canvas.text.as_ref().map(|text| TextEditState {
            node_id: text.node_id.clone(),
            text: text.text.clone(),
            cursor: text.cursor,
            anchor: (text.anchor != text.cursor).then_some(text.anchor),
        });
    }

    /// The caret and selection the gesture set, for the text being typed.
    fn text_out(&mut self) {
        if let (Some(edit), Some(text)) =
            (&self.gesture.text_edit, self.gesture.canvas.text.as_mut())
            && edit.node_id == text.node_id
        {
            text.cursor = edit.cursor;
            text.anchor = edit.anchor.unwrap_or(edit.cursor);
        }
    }

    fn hover_shown(&self, editor: &Editor) -> HoverShown {
        let view = &editor.view;
        HoverShown {
            node: view.hovered_node_id.clone(),
            layout: view.auto_layout_hover.clone(),
            measuring: view.measurement_mode,
            handle: self.gesture.shape_handle_hover.as_ref().map(|hover| {
                (
                    hover.node_id.clone(),
                    hover.handle.map(canvas_input::handles::HandleKind::name),
                    hover.pointer,
                )
            }),
            guide: self.gesture.guide_hovered.clone(),
            connector: self.gesture.connector_target(),
            path: self.gesture.node_edit.as_ref().map(|path| {
                (
                    path.hovered_handle.clone(),
                    path.hovered_region,
                    self.gesture
                        .guide_guides
                        .iter()
                        .map(|guide| (guide.axis.to_owned(), guide.position))
                        .collect(),
                )
            }),
        }
    }

    /// What a selection change ends (`selection:changed`): some drags, and the value popover.
    fn selection_changed(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        drag: Option<&'static str>,
    ) -> Done<()> {
        self.gesture
            .cancel_on_selection_change(editor, graph, drag, false)?;
        self.gesture.value_edit_on_selection_change(editor, graph)
    }
}

impl App {
    /// The gesture's part of [`App::pointer`]: whether the canvas needs a redraw.
    pub(crate) fn drive_pointer(&mut self, kind: PointerKind, pointer: Pointer) -> Done<bool> {
        let host = self.render.font_host();
        let viewport = self.viewport;
        self.sync_guide();
        let App {
            document,
            editor,
            input,
            show_rulers,
            selected_guide,
            mcp_edits,
            ..
        } = self;
        let graph = document.graph_mut();
        input.close_lost_path(graph);
        input.gesture.show_rulers = *show_rulers;
        input.gesture.canvas_size = (viewport.width, viewport.height);
        let at = Some((pointer.cx, pointer.cy));
        let moved = std::mem::replace(&mut input.pointer, at) != at;
        input.tick(editor, graph)?;
        input.text_in();
        let titles = labels::At {
            viewport: &viewport,
            host: host.as_deref(),
            edits: *mcp_edits as i64,
            x: pointer.cx,
            y: pointer.cy,
        };
        let drag = input.gesture.drag_kind();
        let selected = editor.state.selected_ids.clone();
        let typing = text::Typing::of(input);
        let redraw = match kind {
            // A press starts a new gesture: a nudge run still waiting for its 300 ms timer is
            // committed first, as the timer would have by the time a hand reaches the mouse.
            PointerKind::Down => {
                editor.flush_nudge(graph)?;
                if editor.view.active_tool == "PENCIL" {
                    // An undo or an agent may have changed the page since it was last read.
                    editor.sync_page_color(graph)?;
                    input.restyled_pencil.begin(editor, graph);
                }
                input.press(editor, graph, pointer, &titles)?;
                text::place_after_press(input, graph, host.as_deref(), &pointer, typing.as_ref());
                true
            }
            PointerKind::Move if input.dragging() => {
                // Only takes the pointer's place: a drag shows no hover.
                input.gesture.hover(editor, graph, &pointer)?;
                input.gesture.move_to(editor, graph, pointer)?;
                text::extend_to(input, graph, host.as_deref(), &pointer);
                true
            }
            // The window repeats the pointer's place after a release; a connector's ring waits for a
            // real move.
            PointerKind::Move if !moved && editor.view.active_tool == "CONNECTOR" => false,
            PointerKind::Move => {
                let before = input.hover_shown(editor);
                let pen = input.gesture.canvas.pen_hover(editor, &pointer);
                input.hover(editor, graph, &pointer, &titles)?;
                pen || before != input.hover_shown(editor)
            }
            // After the release the pointer hovers what is under it, as the next mousemove
            // would show it.
            PointerKind::Up => {
                let before = input.hover_shown(editor);
                let double = input.second_press.take().is_some_and(|(x, y)| {
                    (pointer.sx - x).abs() < DOUBLE_CLICK_REACH
                        && (pointer.sy - y).abs() < DOUBLE_CLICK_REACH
                });
                let dragged = input.dragging();
                input.gesture.release(editor, graph)?;
                if double {
                    input.double_click(editor, graph, &pointer, &titles)?;
                    text::place_after_double_click(
                        input,
                        graph,
                        host.as_deref(),
                        &pointer,
                        typing.as_ref(),
                    );
                }
                if editor.view.active_tool != "CONNECTOR" {
                    input.hover(editor, graph, &pointer, &titles)?;
                }
                dragged || double || before != input.hover_shown(editor)
            }
            PointerKind::Cancel => {
                input.cancel(editor, graph)?;
                true
            }
        };
        if kind != PointerKind::Down && editor.state.selected_ids != selected {
            input.selection_changed(editor, graph, drag)?;
        }
        if kind == PointerKind::Up && editor.view.active_tool == "PENCIL" {
            input.restyled_pencil.made();
        }
        input.text_out();
        *selected_guide = overlays::guide_selection(input.gesture.guide_selected.as_ref());
        Ok(redraw)
    }
}

impl Input {
    /// `onMouseDown`: Space takes the press for the hand, a title before the layers under it.
    fn press(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        pointer: Pointer,
        titles: &labels::At,
    ) -> Done<()> {
        self.second_press = None;
        self.link = None;
        if pointer.button == 0
            && matches!(editor.view.active_tool, "SELECT" | "SCALE")
            && !editor.view.host.read_only
            && self.gesture.node_edit.is_none()
            && let Some(title) = self.pressed_title(editor, graph, &pointer, titles)?
        {
            self.press_title(editor, graph, pointer, &title)?;
        } else {
            self.gesture.press(editor, graph, pointer)?;
        }
        let guide = matches!(self.gesture.drag, Some(GestureDrag::Guide(_)));
        if pointer.button == 0 && !guide && self.gesture.click_count == 2 {
            self.second_press = Some((pointer.sx, pointer.sy));
        }
        Ok(())
    }

    /// `onMouseMove` with no drag held.
    fn hover(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        pointer: &Pointer,
        titles: &labels::At,
    ) -> Done<()> {
        self.gesture.hover(editor, graph, pointer)?;
        if !matches!(editor.view.active_tool, "SELECT" | "SCALE") {
            editor.set_overlay_id("setHoveredNode", None);
            self.gesture.cursor = None;
            return Ok(());
        }
        if self.gesture.node_edit.is_none() {
            self.hover_title(editor, graph, pointer, titles);
        }
        Ok(())
    }

    /// `onDblClick`: the order of `text-edit/input.ts`, the titles and image crop included.
    fn double_click(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        pointer: &Pointer,
        titles: &labels::At,
    ) -> Done<()> {
        // A double-click finishes an image being cropped, as Enter does (`finishImageEdit`).
        if editor.image_edit_state().is_some() {
            editor.end_image_edit();
            return Ok(());
        }
        let edits = editor.profile().edits;
        let free = editor.view.active_tool == "SELECT"
            && editor.e6.editing_text_id.is_none()
            && self.gesture.node_edit.is_none()
            && self.gesture.value_edit.is_none();
        if free && edits && self.rename_title_at(editor, graph, titles)? {
            return Ok(());
        }
        let only = |editor: &Editor| match editor.state.selected_ids.as_slice() {
            [id] => Some(id.clone()),
            _ => None,
        };
        let selected = only(editor);
        // A double-click in a selected container goes into it; there no image opens.
        let enters = selected.as_ref().is_some_and(|id| {
            graph.is_container(id)
                && graph
                    .node(id)
                    .is_some_and(|node| node.locked.value() != Some(&true))
        });
        self.text_in();
        self.gesture.double_click(editor, graph, pointer)?;
        if !free || !edits || enters || editor.e6.editing_text_id.is_some() {
            return Ok(());
        }
        if self.gesture.value_edit.is_some() {
            return Ok(());
        }
        // `openImageEdit(hit, selectedId)`: an image inside another layer is selected first.
        let Some(hit) = only(editor) else {
            return Ok(());
        };
        let Some(node) = graph.node(&hit) else {
            return Ok(());
        };
        let kind = node.type_.value().map_or("", |kind| kind.as_str());
        if matches!(kind, "TEXT" | "VECTOR") || !editor.can_edit_image(graph, &hit, None) {
            return Ok(());
        }
        let nested =
            node.parent_id.value().cloned().flatten() != Some(editor.state.current_page_id.clone());
        let was_selected = selected.as_ref() == Some(&hit)
            || self.gesture.selected_before_click_sequence.contains(&hit);
        if !nested || was_selected {
            editor.start_image_edit(graph, Some(&hit), None)?;
        }
        Ok(())
    }
}
