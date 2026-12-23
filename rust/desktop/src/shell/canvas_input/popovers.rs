//! The two editors that open on the canvas: a layer's title (`CanvasLabelEditor.vue`) and an auto
//! layout value (`EditorCanvas.vue`'s value popover).

use canvas_input::auto_layout::auto_layout_value_anchor;
use pairdraw_renderer::labels::draw::canvas_label_foreground;
use pairdraw_renderer::labels::layout::LabelKind;
use scene_graph::types::JsString;
use slint::ComponentHandle;

use super::super::{Shell, ToastTone};
use crate::{App, CanvasUi};

/// `DEFAULT_LABEL_BACKGROUND`.
const DEFAULT_LABEL_BACKGROUND: f64 = 0.37;
/// `COMPONENT_LABEL_ICON_SIZE + COMPONENT_LABEL_ICON_GAP`.
const COMPONENT_ICON_ROOM: f64 = 14.0;
/// `SECTION_TITLE_GAP`, `SECTION_TITLE_HEIGHT`.
const SECTION_TITLE_GAP: f64 = 6.0;
const SECTION_TITLE_HEIGHT: f64 = 24.0;
/// `NAME_FIELD_HEIGHT`, and how far above the layer the field ends so its text covers the name
/// the canvas drew: `lineTop - (18 + 11 * 1.21) / 2`.
const NAME_FIELD_HALF: f64 = (18.0 + 11.0 * 1.21) / 2.0;
const FRAME_LINE_TOP: f64 = 19.0;
const COMPONENT_LINE_TOP: f64 = 17.0;

struct TitleField {
    name: String,
    compact: bool,
    x: f64,
    /// Where the field ends, above the layer.
    bottom: f64,
    background: slint::Color,
    dark_text: bool,
}

/// A value as the field shows it.
fn value_text(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    format!("{rounded}")
}

impl App {
    fn title_field(&self) -> Option<TitleField> {
        let edit = self.input.renaming.as_ref()?;
        let graph = self.document.graph();
        let node = graph.node(&edit.node_id)?;
        let (x, y) = graph.absolute_position_of(node);
        let (x, y) = self.viewport.canvas_to_screen(x, y);
        // The canvas starts an upright title on a whole screen pixel.
        let (x, y) = (x.round(), y.round());
        let white = slint::Color::from_rgb_u8(255, 255, 255);
        if edit.kind != LabelKind::Section {
            let component = edit.kind == LabelKind::Component;
            let line_top = if component {
                COMPONENT_LINE_TOP
            } else {
                FRAME_LINE_TOP
            };
            return Some(TitleField {
                name: edit.value.clone(),
                compact: true,
                x: x - 2.0 + if component { COMPONENT_ICON_ROOM } else { 0.0 },
                bottom: y - (line_top - NAME_FIELD_HALF),
                background: white,
                dark_text: true,
            });
        }
        let nested = {
            let mut parent = node.parent_id.value().cloned().flatten();
            loop {
                let Some(above) = parent.as_ref().and_then(|id| graph.node(id)) else {
                    break false;
                };
                if above.type_.value().map(|kind| kind.as_str()) == Some("SECTION") {
                    break true;
                }
                parent = above.parent_id.value().cloned().flatten();
            }
        };
        let (x, y) = if nested {
            (
                x + SECTION_TITLE_GAP,
                y + SECTION_TITLE_GAP + SECTION_TITLE_HEIGHT + SECTION_TITLE_GAP,
            )
        } else {
            (x, y)
        };
        let fill = node
            .fills
            .value()
            .and_then(|fills| fills.first())
            .filter(|fill| fill.visible);
        let background = fill.map_or(
            scene_graph::types::Color {
                r: DEFAULT_LABEL_BACKGROUND,
                g: DEFAULT_LABEL_BACKGROUND,
                b: DEFAULT_LABEL_BACKGROUND,
                a: 1.0,
            },
            |fill| fill.color.clone(),
        );
        let page = pairdraw_renderer::export::page_color(graph, &self.page_id);
        let foreground = canvas_label_foreground(&background, Some(&page));
        let channel = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        Some(TitleField {
            name: edit.value.clone(),
            compact: false,
            x,
            bottom: y - SECTION_TITLE_GAP,
            background: slint::Color::from_argb_u8(
                channel(background.a),
                channel(background.r),
                channel(background.g),
                channel(background.b),
            ),
            dark_text: foreground.r == 0.0,
        })
    }

    /// The auto layout value being typed: its field's place on the canvas, text and icon.
    fn value_field(&mut self) -> Option<(f64, f64, String, i32)> {
        let edit = self.input.gesture.value_edit.as_ref()?;
        // Another selection, also from a panel or a key, takes the field and its preview away.
        if self.editor.state.selected_ids != [edit.node_id.clone()] {
            let App {
                document,
                editor,
                input,
                ..
            } = self;
            self.dirty = true;
            let _ = input
                .gesture
                .value_edit_on_selection_change(editor, document.graph_mut());
            return None;
        }
        let (id, field, gap, value) = (edit.node_id.clone(), edit.field, edit.gap, edit.value);
        let (x, y) = auto_layout_value_anchor(self.document.graph_mut(), &id.spelled(), field, gap)
            .ok()??;
        let vertical = self
            .document
            .graph()
            .node(&id)
            .and_then(|node| node.layout_mode.value())
            .is_some_and(|mode| mode.as_str() == "VERTICAL");
        let icon = match field {
            "paddingTop" => 0,
            "paddingRight" => 1,
            "paddingBottom" => 2,
            "paddingLeft" => 3,
            "itemSpacing" if !vertical => 5,
            _ => 4,
        };
        let (x, y) = self.viewport.canvas_to_screen(x, y);
        Some((x, y, value_text(value), icon))
    }
}

impl Shell {
    /// Opens, moves or closes the editors on the canvas as the input has them now.
    pub(in crate::shell) fn refresh_canvas_editors(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<CanvasUi>();
        let Some(app) = self.app() else {
            ui.set_title_open(false);
            ui.set_value_open(false);
            return;
        };
        let mut app = app.borrow_mut();
        let canvas = app.active_canvas();
        let left = f64::from(window.get_canvas_x()) + canvas.x;
        let top = f64::from(window.get_canvas_y()) + canvas.y;
        match app.title_field() {
            Some(field) => {
                ui.set_title_x((left + field.x) as f32);
                ui.set_title_bottom((top + field.bottom) as f32);
                ui.set_title_compact(field.compact);
                ui.set_title_background(field.background);
                ui.set_title_dark_text(field.dark_text);
                if !ui.get_title_open() {
                    ui.set_title_text(field.name.into());
                    ui.set_title_open(true);
                }
            }
            None => ui.set_title_open(false),
        }
        match app.value_field() {
            Some((x, y, text, icon)) => {
                ui.set_value_x((left + x) as f32);
                ui.set_value_y((top + y) as f32);
                ui.set_value_icon(icon);
                if !ui.get_value_open() {
                    ui.set_value_text(text.into());
                    ui.set_value_open(true);
                }
            }
            None => ui.set_value_open(false),
        }
    }

    fn title_typed(&mut self, typed: &str) {
        if let Some(app) = self.app()
            && let Some(edit) = app.borrow_mut().input.renaming.as_mut()
        {
            edit.value = typed.to_owned();
        }
    }

    /// Ends the title editor, keeping what was typed or not.
    pub(in crate::shell) fn end_title_edit(&mut self, keep: bool) {
        let Some(app) = self.app() else { return };
        if app.borrow().input.renaming.is_none() {
            return;
        }
        let result = {
            let mut app = app.borrow_mut();
            let App {
                document,
                editor,
                input,
                ..
            } = &mut *app;
            if keep {
                input.commit_title(editor, document.graph_mut())
            } else {
                input.cancel_title(editor);
                Ok(())
            }
        };
        self.canvas_editor_ended(result);
    }

    /// The value field: typed, stepped with an arrow key, committed or left with Escape.
    fn value_typed(&mut self, typed: &str) {
        let Ok(value) = typed.trim().parse::<f64>() else {
            return;
        };
        let Some(app) = self.app() else { return };
        let result = app.borrow_mut().edit_value(ValueStep::Preview(value));
        if let Err(error) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.refresh_canvas_editors();
        (self.redraw)();
    }

    fn value_stepped(&mut self, typed: &str, delta: f64) -> String {
        let value = (typed.trim().parse::<f64>().unwrap_or(0.0) + delta).max(0.0);
        let text = value_text(value);
        self.value_typed(&text);
        text
    }

    fn end_value_edit(&mut self, typed: Option<&str>) {
        let Some(app) = self.app() else { return };
        if app.borrow().input.gesture.value_edit.is_none() {
            return;
        }
        let step = match typed {
            Some(typed) => {
                let shown = app
                    .borrow()
                    .input
                    .gesture
                    .value_edit
                    .as_ref()
                    .map_or(0.0, |edit| edit.value);
                ValueStep::Commit(typed.trim().parse().unwrap_or(shown))
            }
            None => ValueStep::Cancel,
        };
        let result = app.borrow_mut().edit_value(step);
        self.canvas_editor_ended(result);
    }

    fn canvas_editor_ended(&mut self, result: Result<(), String>) {
        if let Err(error) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.refresh_canvas_editors();
        self.after_panel_edit();
    }
}

enum ValueStep {
    Preview(f64),
    Commit(f64),
    Cancel,
}

impl App {
    fn edit_value(&mut self, step: ValueStep) -> Result<(), String> {
        let _measurer = self.render.font_host().map(|host| host.install());
        self.dirty = true;
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let graph = document.graph_mut();
        match step {
            ValueStep::Preview(value) => {
                input
                    .gesture
                    .value_edit_update(editor, graph, value.max(0.0))
            }
            ValueStep::Commit(value) => {
                input
                    .gesture
                    .value_edit_commit(editor, graph, value.max(0.0))
            }
            ValueStep::Cancel => input.gesture.value_edit_cancel(editor, graph),
        }
    }

    /// The layer whose title is being renamed.
    pub fn renaming_title(&self) -> Option<&JsString> {
        self.input.renaming.as_ref().map(|edit| &edit.node_id)
    }
}

/// Wires the editors' callbacks.
pub(in crate::shell) fn install(
    window: &crate::MainWindow,
    shell: &std::rc::Rc<std::cell::RefCell<Shell>>,
) {
    let ui = window.global::<CanvasUi>();
    let with = {
        let weak = std::rc::Rc::downgrade(shell);
        // A field that closes reports the end of its edit while the shell is busy closing it.
        move |run: &dyn Fn(&mut Shell)| {
            if let Some(shell) = weak.upgrade()
                && let Ok(mut shell) = shell.try_borrow_mut()
            {
                run(&mut shell);
            }
        }
    };
    let refocus = {
        let window = window.as_weak();
        move || {
            if let Some(window) = window.upgrade() {
                window.invoke_focus_canvas();
            }
        }
    };
    {
        let with = with.clone();
        ui.on_title_typed(move |text| with(&|shell| shell.title_typed(&text)));
    }
    {
        let (with, refocus) = (with.clone(), refocus.clone());
        ui.on_title_done(move |keep, by_key| {
            with(&|shell| shell.end_title_edit(keep));
            if by_key {
                refocus();
            }
        });
    }
    {
        let with = with.clone();
        ui.on_value_typed(move |text| with(&|shell| shell.value_typed(&text)));
    }
    {
        let weak = std::rc::Rc::downgrade(shell);
        ui.on_value_stepped(move |text, up, large| {
            let step = if large { 10.0 } else { 1.0 };
            let delta = if up { step } else { -step };
            weak.upgrade()
                .and_then(|shell| {
                    let mut shell = shell.try_borrow_mut().ok()?;
                    Some(shell.value_stepped(&text, delta))
                })
                .map_or(text, Into::into)
        });
    }
    ui.on_value_done(move |text, keep, by_key| {
        with(&|shell| shell.end_value_edit(keep.then_some(text.as_str())));
        if by_key {
            refocus();
        }
    });
}
