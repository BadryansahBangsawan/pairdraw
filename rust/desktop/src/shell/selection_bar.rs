//! The bar at the selection (`ui/selection-bar.slint`): where the selection is on the canvas, what the bar offers for it,
//! and when it steps aside.

use std::cell::RefCell;
use std::rc::Rc;

use pairdraw_renderer::labels::layout::{LABEL_FONT_SIZE, LABEL_OFFSET_Y, LABEL_REACH};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};
use slint::ComponentHandle as _;

use super::Shell;
use super::panels::kind;
use crate::{App, MainWindow, Panels, SelectionBarUi};

/// A box in window pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The box around all of `boxes`.
fn around(boxes: impl IntoIterator<Item = Place>) -> Option<Place> {
    boxes.into_iter().reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Place {
            x,
            y,
            width: (a.x + a.width).max(b.x + b.width) - x,
            height: (a.y + a.height).max(b.y + b.height) - y,
        }
    })
}

/// How far the bar keeps off the top of a layer for the name the canvas draws over it, in screen pixels.
fn name_room(graph: &Graph, node: &SceneNode) -> f64 {
    let parent = node.parent_id.value().cloned().flatten();
    let parent = parent.and_then(|id| graph.node(&id)).map(kind);
    // The bar's own gap covers the rest.
    match (kind(node), parent) {
        ("FRAME", Some("CANVAS" | "SECTION")) | ("COMPONENT" | "COMPONENT_SET", Some("CANVAS")) => {
            LABEL_OFFSET_Y + LABEL_FONT_SIZE - 6.0
        }
        ("SECTION", Some("CANVAS")) => LABEL_REACH - 6.0,
        _ => 0.0,
    }
}

/// The selection on the canvas of `app` with the names over it, in the canvas's own pixels.
fn selection_place(app: &App) -> Option<Place> {
    let graph = app.document.graph();
    let view = &app.viewport;
    around(app.editor.state.selected_ids.iter().filter_map(|id| {
        let node = graph.node(id)?;
        let bounds = graph.axis_aligned_world_bounds(node);
        let (x, y) = view.canvas_to_screen(bounds.x, bounds.y);
        let name = name_room(graph, node);
        Some(Place {
            x,
            y: y - name,
            width: bounds.width * view.zoom,
            height: bounds.height * view.zoom + name,
        })
    }))
}

/// Where a note about the selection goes on the page: at `cursor` when that is on it, else at its
/// top right corner. `None` without a selection.
pub(super) fn note_place(app: &App, cursor: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let place = selection_place(app)?;
    let on_it = |at: &(f64, f64)| {
        let (x, y) = app.viewport.canvas_to_screen(at.0, at.1);
        (place.x..=place.x + place.width).contains(&x)
            && (place.y..=place.y + place.height).contains(&y)
    };
    let corner = app
        .viewport
        .screen_to_canvas(place.x + place.width, place.y);
    Some(cursor.filter(on_it).unwrap_or(corner))
}

/// The layer itself when it is a text, else the first text in it.
fn first_text(graph: &Graph, node: &SceneNode) -> Option<JsString> {
    if kind(node) == "TEXT" {
        return node.id.value().cloned();
    }
    node.child_ids
        .value()?
        .iter()
        .filter_map(|id| graph.node(id))
        .find_map(|child| first_text(graph, child))
}

impl Shell {
    /// Whether the bar may show: something is selected in Design, and nothing is dragged, typed or played.
    fn selection_bar_place(&self, app: &App) -> Option<Place> {
        let quiet = app.input.gesture.drag.is_none()
            && app.input.text.is_none()
            && app.input.renaming.is_none()
            && app.editor.view.active_tool == "SELECT"
            && self.u6.properties_tab != "code"
            && !self.playing();
        if !quiet {
            return None;
        }
        let window = self.window()?;
        if window.get_show_home()
            || window.global::<crate::Num>().get_scrubbing()
            || window.global::<crate::Frame>().get_mode() != "design"
        {
            return None;
        }
        let place = selection_place(app)?;
        let canvas = app.active_canvas();
        // One that lies outside its view has no bar.
        let seen = place.x < canvas.width
            && place.y < canvas.height
            && place.x + place.width > 0.0
            && place.y + place.height > 0.0;
        seen.then(|| Place {
            x: place.x + canvas.x + f64::from(window.get_canvas_x()),
            y: place.y + canvas.y + f64::from(window.get_canvas_y()),
            ..place
        })
    }

    /// Keeps the bar at the selection while the view or the selection moves.
    pub fn follow_selection_bar(&self) {
        let Some(window) = self.window() else { return };
        let Some(app) = self.app() else { return };
        let Ok(app) = app.try_borrow() else { return };
        let bar = window.global::<SelectionBarUi>();
        let place = self.selection_bar_place(&app);
        bar.set_shown(place.is_some());
        if let Some(place) = place {
            bar.set_x(place.x as f32);
            bar.set_y(place.y as f32);
            bar.set_width(place.width as f32);
            bar.set_height(place.height as f32);
        }
    }

    /// What the bar offers, after a change of the document or the selection.
    pub(super) fn refresh_selection_bar(&self) {
        self.follow_selection_bar();
        let Some(window) = self.window() else { return };
        let Some(app) = self.app() else { return };
        let Ok(app) = app.try_borrow() else { return };
        let bar = window.global::<SelectionBarUi>();
        let panels = window.global::<Panels>();
        let graph = app.document.graph();
        let ids = &app.editor.state.selected_ids;
        bar.set_several(ids.len() > 1);
        bar.set_can_tidy(panels.get_can_tidy());
        let single = match ids.as_slice() {
            [id] => graph.node(id),
            _ => None,
        };
        bar.set_text(single.is_some_and(|node| first_text(graph, node).is_some()));
        bar.set_spacing(panels.get_is_flex_layout() || panels.get_is_grid_layout());
        let fill = slint::Model::row_data(&panels.get_fills(), 0);
        bar.set_has_fill(fill.is_some());
        if let Some(fill) = fill {
            bar.set_fill(fill.swatch);
            bar.set_fill_preview(fill.preview);
        }
    }

    fn act_on_selection(&mut self, action: &str) {
        let Some(window) = self.window() else { return };
        match action {
            "tidy" => {
                self.dispatch("selection.tidyUp");
            }
            "prototype" => window
                .global::<crate::Frame>()
                .invoke_choose_mode("prototype".into()),
            // The gap's number, at the picture of the layout, takes the caret.
            "spacing" => {
                let panels = window.global::<Panels>();
                panels.set_design_scroll(0.0);
                panels.set_spacing_request(panels.get_spacing_request().wrapping_add(1));
            }
            "type" => {
                let text = self.app().and_then(|app| {
                    let app = app.borrow();
                    let graph = app.document.graph();
                    first_text(graph, graph.node(app.editor.state.selected_ids.first()?)?)
                });
                let Some(text) = text else { return };
                self.with_app(|app| app.editor.set_selected_ids(vec![text]));
                self.selection_key(&ui_commands::KeyEvent {
                    code: "Enter".to_owned(),
                    key: "Enter".to_owned(),
                    ..ui_commands::KeyEvent::default()
                });
            }
            "note" => {
                if let Some(at) = self.with_app(|app| note_place(app, None)).flatten() {
                    self.start_note(at);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    // As in `panels.rs`: a call while the shell is busy is dropped.
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let bar = window.global::<SelectionBarUi>();
    {
        let with = with.clone();
        bar.on_act(move |action| with(&|shell| shell.act_on_selection(&action)));
    }
    bar.on_fill_pressed(move |_, y| with(&|shell| shell.open_color("fill:0", y)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_around_layers_holds_them_all() {
        let place = |x, y, width, height| Place {
            x,
            y,
            width,
            height,
        };
        assert_eq!(around([]), None);
        assert_eq!(
            around([place(10.0, 20.0, 30.0, 40.0)]),
            Some(place(10.0, 20.0, 30.0, 40.0))
        );
        assert_eq!(
            around([
                place(10.0, 20.0, 30.0, 40.0),
                place(-5.0, 50.0, 10.0, 100.0)
            ]),
            Some(place(-5.0, 20.0, 45.0, 130.0))
        );
    }
}
