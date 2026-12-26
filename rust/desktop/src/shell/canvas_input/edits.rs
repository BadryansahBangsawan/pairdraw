//! What the canvas edits inside a layer: the gradient whose picker is open (`useGradientEditing`),
//! the image being cropped, and the connector end being placed.

use canvas_input::edit_handles::{Vec2, edited_gradient_layout, hit_test_gradient_handles};
use core_editor::Editor;
use core_editor::e5::gradient_edit::{GradientEdit, PaintList};
use scene_graph::scene::Graph;

use super::{Done, Input};
use crate::App;
use crate::shell::{Shell, ToastTone};

/// What a press beside an open picker does, as `picker-press` tells the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerPress {
    Closes = 0,
    /// It takes a gradient handle: the picker stays open (`pressesHandle`).
    Handle = 1,
    /// It goes to the image being cropped, and closes the picker.
    Image = 2,
}

fn same(a: Option<&GradientEdit>, b: Option<&GradientEdit>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.node == b.node && a.paint == b.paint && a.index == b.index && a.stop == b.stop
        }
        (None, None) => true,
        _ => false,
    }
}

impl Shell {
    /// The gradient the open picker shows gets its handles on the canvas, with the picker's stop
    /// selected; without one they go (`setOpen`, `setStop`).
    pub(in crate::shell) fn share_gradient_edit(&self) {
        let edit = self.gradient_edit().map(|edit| GradientEdit {
            node: edit.node,
            paint: if edit.fills {
                PaintList::Fills
            } else {
                PaintList::Strokes
            },
            index: edit.index as f64,
            stop: edit.stop as f64,
        });
        let Some(app) = self.app() else { return };
        {
            let Ok(mut app) = app.try_borrow_mut() else {
                return;
            };
            if same(app.editor.gradient_edit_state(), edit.as_ref()) {
                return;
            }
            app.editor.set_gradient_edit_state(edit);
            app.dirty = true;
        }
        (self.redraw)();
    }

    /// The picker follows what the canvas did to its gradient: the selected stop and the stops.
    pub(in crate::shell) fn follow_gradient_edit(&mut self) {
        if self.gradient_edit().is_none() {
            return;
        }
        let stop = self
            .app()
            .and_then(|app| app.borrow().editor.gradient_edit_state().map(|e| e.stop));
        if let Some(stop) = stop {
            self.choose_gradient_stop(stop as usize);
        }
    }

    /// Where a press beside the open picker goes, at a point of the canvas area.
    pub fn picker_press(&self, x: f64, y: f64) -> PickerPress {
        let Some(app) = self.app() else {
            return PickerPress::Closes;
        };
        let app = app.borrow();
        let (x, y) = if app.visible_pane_count() == 1 {
            (x, y)
        } else {
            if app.pane_at(x, y).is_none_or(|pane| !pane.active) {
                return PickerPress::Closes;
            }
            let canvas = self.active_canvas();
            (x - canvas.x, y - canvas.y)
        };
        let view = &app.viewport;
        if x < 0.0 || y < 0.0 || x > view.width || y > view.height {
            return PickerPress::Closes;
        }
        if app.editor.image_edit_state().is_some() {
            return PickerPress::Image;
        }
        let layout = edited_gradient_layout(
            app.document.graph(),
            app.editor.gradient_edit_state(),
            (view.pan_x, view.pan_y, view.zoom),
            None,
        );
        match layout.and_then(|layout| hit_test_gradient_handles(&layout, Vec2 { x, y })) {
            Some(_) => PickerPress::Handle,
            None => PickerPress::Closes,
        }
    }

    /// Escape leaves the image being cropped, and nothing else.
    pub(in crate::shell) fn escape_image_edit(&mut self) -> bool {
        let Some(app) = self.app() else { return false };
        let left = app.borrow_mut().leave_image_edit();
        match left {
            Ok(false) => return false,
            Ok(true) => {}
            Err(error) => self.toast(&error, ToastTone::Error),
        }
        self.refresh_canvas_ui();
        self.refresh_menu();
        (self.redraw)();
        true
    }
}

impl Input {
    /// Another tool leaves a connector a click started unfinished, and no layer marked.
    pub(in crate::shell) fn leave_connector(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
    ) -> Done<()> {
        self.gesture.connector_target = None;
        editor.connector_cancel(graph)
    }
}

impl App {
    /// `endImageEdit()`, then the hover under the pointer again. Whether an image was open.
    fn leave_image_edit(&mut self) -> Done<bool> {
        if self.editor.image_edit_state().is_none() {
            return Ok(false);
        }
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        editor.end_image_edit();
        self.dirty = true;
        input
            .gesture
            .refresh_after_image_edit(editor, document.graph_mut())?;
        Ok(true)
    }

    /// Once an edit is over, the instances and connectors it touches follow it, as TS's microtask
    /// has them do before anything is drawn, saved or undone.
    pub(crate) fn catch_up(&mut self) {
        if !self.editor.has_edits() {
            return;
        }
        let _measurer = self.render.font_host().map(|host| host.install());
        match self.editor.follow_edits(self.document.graph_mut()) {
            Ok(changed) => self.dirty |= changed,
            Err(error) => eprintln!("Could not bring the document in line with an edit: {error}"),
        }
    }

    /// What an edit or an undo changed for the canvas input (`node:updated`): the cropped layer may
    /// have no image to crop any more, and the last pencil stroke may look different.
    pub(crate) fn follow_edit(&mut self) {
        self.catch_up();
        let graph = self.document.graph();
        self.editor.sync_image_edit(graph);
        self.input.restyled_pencil.tell(&mut self.editor, graph);
    }

    /// `key` went down or up while a connector end is placed: the end attaches by the held keys
    /// at once (`refreshConnectorDrag`). Whether one was being placed.
    pub(super) fn connector_key(&mut self, key: &str) -> Done<bool> {
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        if !matches!(
            input.gesture.drag_kind(),
            Some("connector-draw" | "connector-end")
        ) {
            return Ok(false);
        }
        let (shift, meta, control) = (
            input.shift_held,
            input.gesture.meta_held,
            input.gesture.control_held,
        );
        let graph = document.graph_mut();
        input
            .gesture
            .refresh_connector_drag(editor, graph, key, shift, meta, control)?;
        self.dirty = true;
        Ok(true)
    }
}
