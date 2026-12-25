//! The paint pickers (`fill-picker/`, `color-picker-panel/`, `ColorPicker.vue`): which paint or
//! colour the open picker edits, the press that groups its changes into undo steps, the gradient
//! stop and mesh point being edited, and the colour panel's formats.

mod color;
mod edit;
mod fill;
mod image;
mod loupe;
mod styles;
mod swatch;

use crate::shell::language::{fill as fill_slots, native, tr};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use scene_graph::scene::color::OkHcl;
use scene_graph::types::{Color, Fill, JsString};
use slint::ComponentHandle as _;
use ui_theme::accent::{AccentPreference, accent_base_color};

use super::Shell;
use super::contrast;
use super::icons::icon_color;
use super::panels::{number_text, sync_rows, typed};
use super::variables::color::{TARGET as VARIABLE, set_variable_color, variable_color};
use crate::{
    App, Paint, PaintChannelRow, PaintPointRow, PaintRuleRow, PaintSliderRow, PaintStopRow, Panels,
};
use color::Hsx;
pub(super) use edit::write_effect;
pub(super) use fill::{Category, paint_of_stroke};
pub(super) use swatch::swatch;

/// The thumb of a slider: it stays inside the track.
const THUMB: f64 = 14.0;
const OKHCL_CHROMA_MAX: f64 = 0.4;
/// How the accent's picker is named across the panels.
pub(super) const ACCENT: &str = "accent";

/// What an open picker edits. Its spelling (`fill:0`, `page`, …) names it across the panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Page,
    Grid(usize),
    Paint {
        fills: bool,
        index: usize,
    },
    Shadow(usize),
    Noise(usize),
    NoiseSecond(usize),
    Selection(usize),
    /// The colour of the selected icon.
    Icon,
    /// A variable's value; `PaintState::name` says which, in which mode.
    Variable,
    /// A colour being picked for the design memory, which takes it as the picker closes.
    Memory,
    /// The app's accent colour in Settings, which needs no document.
    Accent,
}

impl Target {
    pub(super) fn parse(text: &str) -> Option<Self> {
        if text == "page" {
            return Some(Target::Page);
        }
        if text == "icon" {
            return Some(Target::Icon);
        }
        if text == super::memory::PICKER_TARGET {
            return Some(Target::Memory);
        }
        if text == ACCENT {
            return Some(Target::Accent);
        }
        if text.starts_with(VARIABLE) {
            return Some(Target::Variable);
        }
        let (kind, index) = text.split_once(':')?;
        let index = index.parse().ok()?;
        Some(match kind {
            "grid" => Target::Grid(index),
            "fill" => Target::Paint { fills: true, index },
            "stroke" => Target::Paint {
                fills: false,
                index,
            },
            "shadow" => Target::Shadow(index),
            "noise" => Target::Noise(index),
            "noise2" => Target::NoiseSecond(index),
            "selcolor" => Target::Selection(index),
            _ => return None,
        })
    }

    /// Whether the whole time the picker is open is one step (`useSelectionColors`).
    fn is_session(self) -> bool {
        matches!(self, Target::Selection(_))
    }

    /// Whether a colour is an edit of the document as it is picked, with no preview to commit.
    fn is_saved(self) -> bool {
        matches!(
            self,
            Target::Page | Target::Icon | Target::Variable | Target::Memory | Target::Accent
        )
    }
}

type Edit = Box<dyn Fn(&mut Fill)>;

/// A select's name, its options (value and label) and the chosen one.
type Menu = (&'static str, Vec<(String, String)>, String);

/// The press being held in the picker (`usePickerGesture`).
#[derive(Default)]
struct Press {
    changed: bool,
    /// Escape put it back: it changes nothing more until its release.
    cancelled: bool,
    /// The colour a target without an undo step of its own goes back to.
    before: Option<Color>,
    /// Steps of their own that arrived while it was held.
    waiting: Vec<Edit>,
}

/// The gradient stop being edited, for the handles the canvas draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GradientEdit {
    pub node: JsString,
    /// A fill's gradient, or a stroke's.
    pub fills: bool,
    pub index: usize,
    pub stop: usize,
}

/// Where the colour area's thumb is, in percent (`ColorAreaRoot`'s `xValue` and `yValue`): where
/// the pointer or the arrows put it, until another colour comes from elsewhere.
#[derive(Default)]
struct Area {
    x: f64,
    y: f64,
    /// The colour the thumb was placed for.
    of: Option<Color>,
    /// The area itself is changing the colour.
    picking: bool,
}

#[derive(Default)]
pub(super) struct PaintState {
    target: Option<Target>,
    /// The target as the panels spell it.
    name: String,
    press: Option<Press>,
    /// A selection colour's session has changed something.
    session: bool,
    stop: usize,
    point: usize,
    /// The colour area's hue, which a colour without one keeps.
    hue: f64,
    area: Area,
    /// The format chosen per solid paint (`useOkHCL().fieldFormats`), and the one of any other
    /// colour, which starts at RGB as its picker opens.
    formats: HashMap<String, String>,
    format: String,
    sampling: bool,
    loupe: loupe::Loupe,
    /// The colour picked for the design memory so far.
    loose: Option<Color>,
    /// Counts openings, so an image that arrives for an earlier one is dropped.
    opening: u64,
    image: image::ImageState,
    styles: styles::StylesState,
    doc_colors: Vec<Color>,
    /// The colours the design memory allows, by name.
    rules: Vec<(String, Color)>,
    /// The variable that has the colour being edited.
    matching: Option<JsString>,
    /// The accent the picker opened with, which Escape puts back.
    accent: Option<AccentPreference>,
}

/// The format's name (`OKHCL_FIELD_OPTIONS`).
fn format_label(format: &str) -> &'static str {
    match format {
        "hsl" => tr("panels", "colorFormatHsl", "HSL"),
        "hsb" => tr("panels", "colorFormatHsb", "HSB"),
        "okhcl" => "OkHCL",
        "hex" => native("hexFormat"),
        _ => tr("panels", "colorFormatRgb", "RGB"),
    }
}

/// The value a pointer at `x` of a slider `width` wide gives between `min` and `max`: the thumb's
/// middle follows it, on the slider's steps.
fn slider_value(x: f64, width: f64, (min, max, step): (f64, f64, f64)) -> f64 {
    let at = color::clamp_unit((x - THUMB / 2.0) / (width - THUMB).max(1.0));
    snapped(min + at * (max - min), (min, max, step))
}

/// A slider value on its steps, without the digits the steps do not have (`roundValue`).
fn snapped(value: f64, (min, max, step): (f64, f64, f64)) -> f64 {
    let on_step = ((value - min) / step).round() * step + min;
    let digits = step
        .to_string()
        .split_once('.')
        .map_or(0, |(_, decimals)| decimals.len());
    let scale = 10f64.powi(i32::try_from(digits).unwrap_or(0));
    ((on_step * scale).round() / scale).clamp(min, max)
}

fn percent(value: f64) -> String {
    number_text((value * 100.0).round())
}

fn opaque(color: &Color) -> Color {
    Color {
        a: 1.0,
        ..color.clone()
    }
}

/// The colours the design memory allows, each with its name there or else its code.
fn allowed_colors(graph: &scene_graph::scene::Graph, profile: &str) -> Vec<(String, Color)> {
    /// Three rows of the picker.
    const MOST: usize = 21;
    let Ok(report) = core_editor::e7::describe_design_memory(graph, MOST) else {
        return Vec::new();
    };
    let report = app_collab_extras::from_js(&report);
    let allowed = report["colors"]["allowed"].as_array().cloned();
    allowed
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| {
            let code = entry["value"].as_str()?;
            let name = entry["name"].as_str().unwrap_or(code);
            Some((name.to_owned(), color::parse_hex(code, profile, 1.0)?))
        })
        .collect()
}

/// What the open picker shows, read from the document.
struct Shown {
    category: Category,
    fill: Option<Fill>,
    color: Color,
}

/// The colour an `<input type="color">` without a value starts at.
fn black() -> Color {
    Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    }
}

/// The colour of a target that holds one.
fn plain_color(
    app: &App,
    state: &PaintState,
    frozen: &[super::dp::SelColor],
    target: Target,
) -> Option<Color> {
    match target {
        Target::Icon => icon_color(app),
        Target::Variable => variable_color(app, &state.name),
        Target::Memory => Some(state.loose.clone().unwrap_or_else(black)),
        _ => edit::plain_color(app, frozen, target),
    }
}

fn read(
    app: &App,
    state: &PaintState,
    frozen: &[super::dp::SelColor],
    target: Target,
) -> Option<Shown> {
    let Target::Paint { fills, index } = target else {
        return Some(Shown {
            category: Category::Solid,
            fill: None,
            color: plain_color(app, state, frozen, target)?,
        });
    };
    let fill = edit::shown_paint(app, fills, index)?;
    let category = Category::of(fill.type_);
    let color = match category {
        Category::Gradient => fill::stop_color(&fill, state.stop),
        Category::Mesh => fill::mesh_points(&fill)
            .get(state.point)
            .map_or_else(|| fill.color.clone(), |point| point.color.clone()),
        _ => fill.color.clone(),
    };
    Some(Shown {
        category,
        fill: Some(fill),
        color,
    })
}

/// The key a solid paint's format is kept under (`fieldKey`).
fn format_key(app: &App, fills: bool, index: usize) -> Option<String> {
    let id = app.editor.state.selected_ids.first()?;
    let kind = if fills { "fill" } else { "stroke" };
    Some(format!("{kind}:{}:{index}", id.spelled()))
}

fn format_of(app: &App, state: &PaintState, target: Target, category: Category) -> String {
    if let (Target::Paint { fills, index }, Category::Solid) = (target, category) {
        if let Some(chosen) = format_key(app, fills, index).and_then(|key| state.formats.get(&key))
        {
            return chosen.clone();
        }
        let stored = edit::stored_okhcl(app, fills, index).is_some();
        return if stored { "okhcl" } else { "hex" }.to_owned();
    }
    plain_format(state)
}

/// The format of a colour that is no paint.
fn plain_format(state: &PaintState) -> String {
    if state.format.is_empty() {
        "rgb".to_owned()
    } else {
        state.format.clone()
    }
}

fn accent_color(accent: &AccentPreference) -> Option<Color> {
    let color = accent_base_color(accent).ok()?;
    Some(Color {
        r: color.r,
        g: color.g,
        b: color.b,
        a: 1.0,
    })
}

impl Shell {
    // -- opening and closing ----------------------------------------------------------------------

    /// Opens the picker of `target` beside the swatch at `y`.
    pub(super) fn open_color(&mut self, target: &str, y: f32) {
        let Some(window) = self.window() else { return };
        self.end_paint_edit();
        let Some(parsed) = Target::parse(target) else {
            return;
        };
        {
            let mut state = self.paint.borrow_mut();
            let opening = state.opening + 1;
            let formats = std::mem::take(&mut state.formats);
            let styles = std::mem::take(&mut state.styles);
            *state = PaintState {
                target: Some(parsed),
                name: target.to_owned(),
                opening,
                formats,
                styles,
                accent: (parsed == Target::Accent).then(|| self.accent.clone()),
                ..PaintState::default()
            };
        }
        {
            let mut panels = self.panels_state();
            panels.picker = Some(target.to_owned());
            panels.selection_frozen = parsed.is_session();
        }
        self.refresh_doc_colors();
        if !self.show_paint() {
            self.drop_picker();
            return;
        }
        let panels = window.global::<Panels>();
        panels.set_picker_y(y);
        panels.set_picker_open(true);
    }

    /// The picker closes: a press still held is put back, and what is left commits.
    pub(super) fn picker_close(&mut self) {
        self.end_paint_edit();
        self.close_photo_picker();
        self.drop_picker();
        let picked = self.paint.borrow_mut().loose.take();
        // As the input's `change`: a colour that is still the first one is not a pick.
        if let Some(color) = picked.filter(|color| *color != black()) {
            self.add_picked_memory_color(&color);
        }
        if self.settings_is_open() {
            self.refresh_settings();
        } else {
            self.after_panel_edit();
        }
        self.focus_canvas();
    }

    fn drop_picker(&self) {
        {
            let mut state = self.paint.borrow_mut();
            state.target = None;
            state.sampling = false;
            state.area.of = None;
            state.opening += 1;
        }
        {
            let mut panels = self.panels_state();
            panels.picker = None;
            panels.selection_frozen = false;
        }
        if let Some(window) = self.window() {
            window.global::<Panels>().set_picker_open(false);
            window.global::<Paint>().set_sampling(false);
        }
        self.refresh_loupe();
        self.share_gradient_edit();
    }

    /// `gesture.abort()` and the commit after it.
    fn end_paint_edit(&mut self) {
        let press = self.paint.borrow_mut().press.take();
        if let Some(press) = press {
            if press.changed && !press.cancelled {
                self.put_back(press.before);
            }
            self.run_waiting(press.waiting);
        }
        if std::mem::take(&mut self.paint.borrow_mut().session) {
            self.commit_paint();
        }
        self.flush_icon_color();
    }

    fn target(&self) -> Option<Target> {
        self.paint.borrow().target
    }

    /// The gradient whose stop is being edited, while one layer's picker shows one.
    pub fn gradient_edit(&self) -> Option<GradientEdit> {
        let Target::Paint { fills, index } = self.target()? else {
            return None;
        };
        let app = self.app()?;
        let app = app.try_borrow().ok()?;
        let [node] = app.editor.state.selected_ids.as_slice() else {
            return None;
        };
        let fill = edit::shown_paint(&app, fills, index)?;
        (Category::of(fill.type_) == Category::Gradient).then(|| GradientEdit {
            node: node.clone(),
            fills,
            index,
            stop: self.paint.borrow().stop,
        })
    }

    // -- the press ----------------------------------------------------------------------------------

    pub(super) fn paint_press(&mut self) {
        let mut state = self.paint.borrow_mut();
        if state.target.is_some() && state.press.is_none() {
            state.press = Some(Press::default());
        }
    }

    pub(super) fn paint_release(&mut self) {
        let Some(press) = self.paint.borrow_mut().press.take() else {
            return;
        };
        let session = self.target().is_some_and(Target::is_session);
        if press.changed && !press.cancelled && !session {
            self.commit_paint();
        }
        self.run_waiting(press.waiting);
        self.refresh_doc_colors();
        self.show_paint();
    }

    fn run_waiting(&mut self, waiting: Vec<Edit>) {
        for step in waiting {
            self.paint_step(step);
        }
    }

    /// Escape: what the held press changed goes back; with none, sampling stops, then the picker
    /// closes. Whether a picker took it.
    pub(super) fn paint_escape(&mut self) -> bool {
        if self.target().is_none() {
            return false;
        }
        let held = {
            let mut state = self.paint.borrow_mut();
            match state.press.as_mut() {
                Some(press) if press.changed && !press.cancelled => {
                    press.cancelled = true;
                    Some(press.before.take())
                }
                // The key repeats while its press is still held.
                Some(press) if press.cancelled => return true,
                _ => None,
            }
        };
        if let Some(before) = held {
            self.put_back(before);
        } else if self.picker_eyedropper_active() {
            self.picker_cancel_eyedropper();
        } else {
            let opened_with = self.paint.borrow_mut().accent.take();
            if let Some(accent) = opened_with {
                self.store_accent(&accent);
            }
            self.picker_close();
        }
        true
    }

    /// Undoes the changes of the held press.
    fn put_back(&mut self, before: Option<Color>) {
        match (self.target(), before) {
            (Some(Target::Accent), Some(color)) => self.write_accent(&color),
            (Some(target), Some(color)) => self.write_plain(target, &color),
            _ => {
                self.with_app(|app| {
                    let App {
                        document, editor, ..
                    } = app;
                    let _ = editor.cancel_preview(document.graph_mut());
                });
            }
        }
        self.show_change(false);
    }

    fn commit_paint(&mut self) {
        self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            let _ = editor.commit_preview(document.graph_mut());
        });
        self.after_panel_edit();
    }

    /// Commits what a selection colour's picker changed so far, before a shortcut such as undo.
    fn paint_flush(&mut self) {
        let changed = {
            let mut state = self.paint.borrow_mut();
            state.press.is_none() && std::mem::take(&mut state.session)
        };
        if changed {
            self.commit_paint();
        }
    }

    /// Puts `color` on a target that holds one.
    fn write_plain(&self, target: Target, color: &Color) {
        if target == Target::Icon {
            self.pick_icon_color(color);
            return;
        }
        if target == Target::Memory {
            self.paint.borrow_mut().loose = Some(color.clone());
            return;
        }
        if target == Target::Accent {
            return;
        }
        let name = self.paint.borrow().name.clone();
        self.with_app(|app| {
            let _ = if target == Target::Variable {
                set_variable_color(app, &name, color)
            } else {
                let mut panels = self.panels_state();
                edit::write_plain(app, &mut panels.selection_colors, target, color)
            };
        });
    }

    /// One change of the picker: part of the held press, or a step of its own.
    fn change(&mut self, write: &dyn Fn(&Self)) {
        let Some(target) = self.target() else { return };
        let (pressed, first) = {
            let mut state = self.paint.borrow_mut();
            match state.press.as_mut() {
                Some(press) if press.cancelled => return,
                Some(press) => (true, !std::mem::replace(&mut press.changed, true)),
                None => (false, true),
            }
        };
        let session = target.is_session();
        let begins = if session {
            !std::mem::replace(&mut self.paint.borrow_mut().session, true)
        } else {
            first && !target.is_saved()
        };
        if pressed && first && (session || target.is_saved()) {
            let before = self.with_app(|app| {
                let state = self.paint.borrow();
                plain_color(app, &state, &self.panels_state().selection_colors, target)
            });
            if let Some(press) = self.paint.borrow_mut().press.as_mut() {
                press.before = before.flatten();
            }
        }
        if begins {
            self.with_app(|app| {
                let App {
                    document, editor, ..
                } = app;
                let _ = editor
                    .begin_node_preview(document.graph_mut(), JsString::from(edit::label(target)));
            });
        }
        write(self);
        let commits = !pressed && !session;
        if commits {
            self.commit_paint();
            self.refresh_doc_colors();
        }
        // These merge into one step, so the undo count that tells the panels to refresh stands still.
        let merged = matches!(target, Target::Icon | Target::Variable);
        self.show_change(commits && !merged);
    }

    /// Shows a change: the picker, the row under it and the canvas.
    fn show_change(&mut self, committed: bool) {
        if !committed {
            if let Some(app) = self.app() {
                app.borrow_mut().dirty = true;
            }
            self.refresh_design();
            match self.target() {
                Some(Target::Icon) => self.refresh_icons(),
                Some(Target::Variable) => self.refresh_u4(),
                _ => {}
            }
            (self.redraw)();
        }
        self.show_paint();
    }

    /// `onCustomColor`: every change is the accent at once.
    fn change_accent(&mut self, color: &Color) {
        let before = accent_color(&self.accent);
        if let Some(press) = self.paint.borrow_mut().press.as_mut() {
            if press.cancelled {
                return;
            }
            if !std::mem::replace(&mut press.changed, true) {
                press.before = before;
            }
        }
        self.write_accent(color);
        self.show_change(false);
    }

    fn write_accent(&mut self, color: &Color) {
        let byte = |channel: f64| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.store_accent(&AccentPreference::Custom(format!(
            "#{:02X}{:02X}{:02X}",
            byte(color.r),
            byte(color.g),
            byte(color.b)
        )));
    }

    fn change_paint(&mut self, edit: &dyn Fn(&mut Fill)) {
        let Some(Target::Paint { fills, index }) = self.target() else {
            return;
        };
        self.change(&|shell| {
            shell.with_app(|app| {
                let _ = edit::write_paint(app, fills, index, &mut |fill| edit(fill));
            });
        });
    }

    /// `gesture.step`: a change of its own, after the press being held.
    fn paint_step(&mut self, step: Edit) {
        if let Some(press) = self.paint.borrow_mut().press.as_mut() {
            press.waiting.push(step);
            return;
        }
        self.change_paint(&*step);
    }

    /// The colour panel's colour on what the picker edits: the paint, its selected stop or point.
    fn change_color(&mut self, color: &Color) {
        let Some(target) = self.target() else { return };
        if target == Target::Accent {
            self.change_accent(color);
            return;
        }
        let Target::Paint { .. } = target else {
            self.change(&|shell| shell.write_plain(target, color));
            return;
        };
        let (stop, point) = {
            let state = self.paint.borrow();
            (state.stop, state.point)
        };
        self.change_paint(&|fill| match Category::of(fill.type_) {
            Category::Gradient => {
                let index = stop.min(fill::stops(fill).len().saturating_sub(1));
                fill::edit_stop(fill, index, |stop| stop.color = color.clone());
            }
            Category::Mesh => fill::set_point(fill, point, color.clone()),
            _ => fill::set_solid(fill, color.clone()),
        });
    }

    fn change_okhcl(&mut self, next: &dyn Fn(OkHcl) -> OkHcl) {
        let Some(Target::Paint { fills, index }) = self.target() else {
            return;
        };
        self.change(&|shell| {
            shell.with_app(|app| {
                let Some(id) = app.editor.state.selected_ids.first().cloned() else {
                    return;
                };
                let App {
                    document, editor, ..
                } = app;
                let _ = edit::write_okhcl(editor, document.graph_mut(), &id, fills, index, next);
            });
        });
    }

    // -- the paint's kind, stops and points -------------------------------------------------------

    pub(super) fn paint_set_tab(&mut self, tab: i32) {
        let Some(category) = Category::from_tab(tab) else {
            return;
        };
        let same = self
            .shown()
            .is_none_or(|shown| shown.category == category || shown.fill.is_none());
        if same {
            return;
        }
        {
            let mut state = self.paint.borrow_mut();
            state.stop = 0;
            state.point = 0;
        }
        self.change_paint(&|fill| {
            fill::convert(fill, category);
        });
    }

    fn shown(&self) -> Option<Shown> {
        let target = self.target()?;
        if target == Target::Accent {
            return Some(Shown {
                category: Category::Solid,
                fill: None,
                color: accent_color(&self.accent)?,
            });
        }
        self.with_app(|app| {
            let panels = self.panels_state();
            read(app, &self.paint.borrow(), &panels.selection_colors, target)
        })?
    }

    /// Selects a stop, from the picker or from its handle on the canvas.
    pub fn choose_gradient_stop(&mut self, index: usize) {
        let stops = self
            .shown()
            .and_then(|shown| shown.fill)
            .map_or(0, |fill| fill::stops(&fill).len());
        if index < stops {
            self.paint.borrow_mut().stop = index;
            self.show_paint();
        }
    }

    fn stop_drag(&mut self, index: usize, x: f64, width: f64) {
        let position = color::clamp_unit(x / width.max(1.0));
        self.change_paint(&|fill| fill::edit_stop(fill, index, |stop| stop.position = position));
    }

    fn stop_nudge(&mut self, index: usize, by: i32) {
        self.choose_gradient_stop(index);
        let Some(fill) = self.shown().and_then(|shown| shown.fill) else {
            return;
        };
        let Some(stop) = fill::stops(&fill).get(index) else {
            return;
        };
        let position = color::clamp_unit(stop.position + f64::from(by) / 100.0);
        if position != stop.position {
            self.change_paint(&|fill| {
                fill::edit_stop(fill, index, |stop| stop.position = position);
            });
        }
    }

    fn stop_add(&mut self) {
        let Some(mut fill) = self.shown().and_then(|shown| shown.fill) else {
            return;
        };
        let active = self.paint.borrow().stop;
        let added = fill::add_stop(&mut fill, active);
        self.paint.borrow_mut().stop = added;
        self.change_paint(&|fill| {
            fill::add_stop(fill, active);
        });
    }

    fn stop_remove(&mut self, index: usize) {
        let Some(mut fill) = self.shown().and_then(|shown| shown.fill) else {
            return;
        };
        let active = self.paint.borrow().stop;
        let Some(next) = fill::remove_stop(&mut fill, index, active) else {
            return;
        };
        self.paint.borrow_mut().stop = next;
        self.change_paint(&|fill| {
            fill::remove_stop(fill, index, active);
        });
    }

    fn point_choose(&mut self, index: usize) {
        self.paint.borrow_mut().point = index;
        self.show_paint();
    }

    // -- the colour panel ---------------------------------------------------------------------------

    fn color(&self) -> Option<Color> {
        self.shown().map(|shown| shown.color)
    }

    fn format(&self) -> String {
        let Some(target) = self.target() else {
            return "rgb".to_owned();
        };
        if target == Target::Accent {
            return plain_format(&self.paint.borrow());
        }
        let category = self.shown().map_or(Category::Solid, |shown| shown.category);
        self.with_app(|app| format_of(app, &self.paint.borrow(), target, category))
            .unwrap_or_else(|| "rgb".to_owned())
    }

    fn area_pick(&mut self, s: f64, b: f64) {
        let Some(color) = self.color() else { return };
        let (s, b) = (color::clamp_percent(s), color::clamp_percent(b));
        let h = {
            let mut state = self.paint.borrow_mut();
            state.area.x = s;
            state.area.y = b;
            state.area.picking = true;
            state.hue
        };
        self.change_color(&color::from_hsb(Hsx {
            h,
            s,
            x: b,
            alpha: color.a,
        }));
        self.paint.borrow_mut().area.picking = false;
    }

    fn area_nudge(&mut self, dx: i32, dy: i32) {
        let (x, y) = {
            let state = self.paint.borrow();
            (state.area.x, state.area.y)
        };
        self.area_pick(x + f64::from(dx), y + f64::from(dy));
    }

    /// A slider of the panel at `x`, or a number typed beside it.
    fn slide(&mut self, id: &str, x: f64, width: f64) {
        let range = match id {
            "hue" | "okhcl-h" => (0.0, 360.0, 1.0),
            "okhcl-c" => (0.0, OKHCL_CHROMA_MAX, 0.001),
            "okhcl-l" | "okhcl-a" => (0.0, 1.0, 0.001),
            _ => (0.0, 100.0, 0.1),
        };
        self.set_slider(id, slider_value(x, width, range));
    }

    fn slide_nudge(&mut self, id: &str, steps: i32) {
        let Some(color) = self.color() else { return };
        let by = f64::from(steps);
        let (now, range) = match id {
            "hue" => (color::to_hsl(&color).h, (0.0, 360.0, 1.0)),
            "alpha" => (color.a * 100.0, (0.0, 100.0, 0.1)),
            "hsl-s" => (color::to_hsl(&color).s, (0.0, 100.0, 0.1)),
            "hsl-l" => (color::to_hsl(&color).x, (0.0, 100.0, 0.1)),
            "hsb-s" => (color::to_hsb(&color).s, (0.0, 100.0, 0.1)),
            "hsb-b" => (color::to_hsb(&color).x, (0.0, 100.0, 0.1)),
            _ => {
                let Some(okhcl) = self.okhcl() else { return };
                match id {
                    "okhcl-h" => (okhcl.h, (0.0, 360.0, 1.0)),
                    "okhcl-c" => (okhcl.c, (0.0, OKHCL_CHROMA_MAX, 0.001)),
                    "okhcl-l" => (okhcl.l, (0.0, 1.0, 0.001)),
                    _ => (okhcl.a.unwrap_or(1.0), (0.0, 1.0, 0.001)),
                }
            }
        };
        let (min, max, step) = range;
        let next = snapped((now + by * step).clamp(min, max), range);
        if next != now {
            self.set_slider(id, next);
        }
    }

    fn okhcl(&self) -> Option<OkHcl> {
        let Some(Target::Paint { fills, index }) = self.target() else {
            return None;
        };
        self.with_app(|app| edit::stored_okhcl(app, fills, index))?
    }

    fn set_slider(&mut self, id: &str, value: f64) {
        let Some(color) = self.color() else { return };
        let next = match id {
            "hue" => color::with_hue(&color, value),
            "alpha" => Color {
                a: color::clamp_unit(value / 100.0),
                ..color
            },
            "hsl-s" | "hsl-l" => {
                let mut hsl = color::to_hsl(&color);
                if id == "hsl-s" {
                    hsl.s = value;
                } else {
                    hsl.x = value;
                }
                color::from_hsl(hsl)
            }
            "hsb-s" | "hsb-b" => {
                let mut hsb = color::to_hsb(&color);
                if id == "hsb-s" {
                    hsb.s = value;
                } else {
                    hsb.x = value;
                }
                color::from_hsb(hsb)
            }
            _ => {
                self.set_okhcl(id, value);
                return;
            }
        };
        self.change_color(&next);
    }

    /// `updateOkHCLChannel(channel, value)`.
    fn set_okhcl(&mut self, id: &str, value: f64) {
        let id = id.to_owned();
        self.change_okhcl(&move |mut okhcl| {
            match id.as_str() {
                "okhcl-h" => okhcl.h = color::normalize_hue(value),
                "okhcl-c" => okhcl.c = value.max(0.0),
                "okhcl-l" => okhcl.l = color::clamp_unit(value),
                _ => okhcl.a = Some(color::clamp_unit(value)),
            }
            okhcl
        });
    }

    /// The number typed beside a slider.
    fn slider_field(&mut self, id: &str, text: &str) {
        let max = match id {
            "hue" | "okhcl-h" => 360.0,
            "okhcl-c" => 40.0,
            _ => 100.0,
        };
        let Some(value) = typed(text, "").map(|value| value.clamp(0.0, max)) else {
            self.show_paint();
            return;
        };
        let Some(color) = self.color() else { return };
        let next = match id {
            "hsl-s" => color::with_channel(&color, "hsl", 1, value),
            "hsl-l" => color::with_channel(&color, "hsl", 2, value),
            "hsb-s" => color::with_channel(&color, "hsb", 1, value),
            "hsb-b" => color::with_channel(&color, "hsb", 2, value),
            "okhcl-h" | "hue" | "alpha" => {
                self.set_slider(id, value);
                return;
            }
            _ => {
                self.set_slider(id, value / 100.0);
                return;
            }
        };
        self.change_color(&next);
    }

    /// One of the three number inputs of the format.
    fn channel_field(&mut self, index: i32, text: &str) {
        let value = text.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        let (Some(value), Some(color)) = (value, self.color()) else {
            self.show_paint();
            return;
        };
        let format = self.format();
        self.change_color(&color::with_channel(&color, &format, index, value));
    }

    fn pick_doc(&mut self, index: i32) {
        let color = usize::try_from(index)
            .ok()
            .and_then(|index| self.paint.borrow().doc_colors.get(index).cloned());
        if let Some(color) = color {
            self.change_color(&color);
        }
    }

    fn pick_rule(&mut self, index: i32) {
        let color = usize::try_from(index)
            .ok()
            .and_then(|index| self.paint.borrow().rules.get(index).cloned());
        if let Some((_, color)) = color {
            self.change_color(&color);
        }
    }

    /// The paint follows the variable that has its colour already.
    fn use_matching_variable(&mut self) {
        let Some(id) = self.paint.borrow().matching.clone() else {
            return;
        };
        let name = self.paint.borrow().name.clone();
        self.picker_close();
        self.bind_selection(&name, Some(&id.spelled()));
    }

    /// The colour typed as a code keeps its alpha; a code nothing can parse changes nothing.
    fn hex_field(&mut self, text: &str) {
        let Some(color) = self.color() else { return };
        let text = text.trim().trim_start_matches('#');
        let long_enough =
            matches!(text.len(), 3 | 4 | 6 | 8) && text.chars().all(|c| c.is_ascii_hexdigit());
        let typed = long_enough
            .then(|| color::parse_hex(text, &self.profile(), color.a))
            .flatten();
        match typed {
            Some(color) => self.change_color(&color),
            None => {
                self.show_paint();
            }
        }
    }

    /// A select of the picker: its name, its options and the chosen one.
    pub(super) fn paint_menu(&self, menu: &str) -> Option<Menu> {
        let (label, (options, chosen)) = match menu {
            "color-model" => (native("colorModel"), self.color_formats()),
            "gradient-type" => (native("gradientType"), self.gradient_types()),
            "image-mode" => (
                tr("panels", "imageScaleMode", "Image scale mode"),
                self.image_modes(),
            ),
            _ => return None,
        };
        Some((label, options, chosen))
    }

    fn color_formats(&self) -> (Vec<(String, String)>, String) {
        let solid = matches!(self.target(), Some(Target::Paint { .. }))
            && self
                .shown()
                .is_some_and(|shown| shown.category == Category::Solid);
        let mut formats = vec!["hex", "rgb", "hsl", "hsb"];
        if solid {
            formats.push("okhcl");
        }
        let options = formats
            .into_iter()
            .map(|format| (format.to_owned(), format_label(format).to_owned()))
            .collect();
        (options, self.format())
    }

    /// `setFieldFormat(format)`: a solid paint's format is its own, and choosing OkHCL stores its
    /// colour as one.
    pub(super) fn set_color_format(&mut self, format: &str) {
        let Some(target) = self.target() else { return };
        let solid = self
            .shown()
            .is_some_and(|shown| shown.category == Category::Solid);
        if let (Target::Paint { fills, index }, true) = (target, solid) {
            let key = self.with_app(|app| format_key(app, fills, index)).flatten();
            if let Some(key) = key {
                self.paint
                    .borrow_mut()
                    .formats
                    .insert(key, format.to_owned());
            }
            if format == "okhcl" {
                let label = if fills {
                    "Update fill color model"
                } else {
                    "Update stroke color model"
                };
                self.with_app(|app| {
                    let Some(id) = app.editor.state.selected_ids.first().cloned() else {
                        return;
                    };
                    let App {
                        document, editor, ..
                    } = app;
                    let g = document.graph_mut();
                    let _ = editor
                        .begin_node_preview(g, JsString::from(label))
                        .and_then(|()| {
                            edit::write_okhcl(editor, g, &id, fills, index, &|okhcl| okhcl)
                        });
                });
                self.commit_paint();
            }
        } else {
            self.paint.borrow_mut().format = format.to_owned();
        }
        self.show_paint();
    }

    // -- the eyedropper -------------------------------------------------------------------------------

    pub(super) fn toggle_eyedropper(&mut self) {
        let sampling = {
            let mut state = self.paint.borrow_mut();
            state.sampling = !state.sampling;
            state.sampling
        };
        if let Some(window) = self.window() {
            window.global::<Paint>().set_sampling(sampling);
        }
        self.refresh_loupe();
        if sampling {
            self.toast(native("pickFromCanvas"), super::ToastTone::Default);
        }
    }

    pub(super) fn picker_eyedropper_active(&self) -> bool {
        self.paint.borrow().sampling
    }

    pub(super) fn picker_cancel_eyedropper(&mut self) {
        self.paint.borrow_mut().sampling = false;
        if let Some(window) = self.window() {
            window.global::<Paint>().set_sampling(false);
        }
        self.refresh_loupe();
    }

    /// The canvas pixel at logical `(x, y)`; the colour keeps its alpha (`EyedropperButton.vue`).
    pub(super) fn sample_eyedropper_at(&mut self, x: f64, y: f64) {
        self.picker_cancel_eyedropper();
        let (Some(sampled), Some(color)) = (self.canvas_pixel(x, y), self.color()) else {
            return;
        };
        self.change_color(&Color {
            a: color.a,
            ..sampled
        });
    }

    // -- number fields and selects ------------------------------------------------------------------

    /// A field of the picker (`paint-…`). Whether it was one.
    pub(super) fn paint_field(&mut self, id: &str, text: &str) -> bool {
        let Some(rest) = id.strip_prefix("paint-") else {
            return false;
        };
        let (field, arg) = rest.split_once(':').unwrap_or((rest, ""));
        let index = arg.parse::<usize>().unwrap_or(0);
        match field {
            "slider" => {
                self.slider_field(arg, text);
                return true;
            }
            "hex-code" => {
                self.hex_field(text);
                return true;
            }
            "stop-hex" => {
                self.stop_hex(index, text);
                return true;
            }
            "style-name" | "style-description" | "style-number" => {
                self.style_definition_field(field, text);
                return true;
            }
            _ => {}
        }
        let Some(value) = typed(text, "") else {
            self.show_paint();
            return true;
        };
        match field {
            "stop-position" => {
                let position = fill::position_of(value);
                self.choose_gradient_stop(index);
                self.change_paint(&|fill| {
                    fill::edit_stop(fill, index, |stop| stop.position = position);
                });
            }
            "stop-opacity" => {
                let alpha = color::clamp_percent(value) / 100.0;
                self.choose_gradient_stop(index);
                self.change_paint(&|fill| {
                    fill::edit_stop(fill, index, |stop| stop.color.a = alpha);
                });
            }
            "mesh-columns" | "mesh-rows" => {
                let Some(fill) = self.shown().and_then(|shown| shown.fill) else {
                    return true;
                };
                let (columns, rows) = fill::mesh_size(&fill);
                let (columns, rows) = if field == "mesh-columns" {
                    (value, rows)
                } else {
                    (columns, value)
                };
                self.change_paint(&|fill| {
                    fill::resize_mesh(fill, columns, rows);
                });
            }
            "tile-scale" => self.set_tile_scale(value),
            _ => {}
        }
        true
    }

    fn stop_hex(&mut self, index: usize, text: &str) {
        self.choose_gradient_stop(index);
        let Some(fill) = self.shown().and_then(|shown| shown.fill) else {
            return;
        };
        let Some(stop) = fill::stops(&fill).get(index) else {
            return;
        };
        let profile = self.profile();
        let Some(color) = color::parse_hex(text.trim(), &profile, stop.color.a) else {
            self.show_paint();
            return;
        };
        self.change_paint(&|fill| {
            fill::edit_stop(fill, index, |stop| stop.color = color.clone());
        });
    }

    fn profile(&self) -> String {
        // A preference keeps its own colour, in sRGB, whatever the document's profile is.
        if self.target() == Some(Target::Accent) {
            return "srgb".to_owned();
        }
        self.with_app(|app| app.document.graph().document_color_space.spelled())
            .unwrap_or_else(|| "srgb".to_owned())
    }

    /// The `Gradient type` options and the chosen one.
    fn gradient_types(&self) -> (Vec<(String, String)>, String) {
        let options = fill::gradients()
            .iter()
            .map(|(kind, name)| (kind.as_str().to_owned(), (*name).to_owned()))
            .collect();
        let chosen = self
            .shown()
            .and_then(|shown| shown.fill)
            .map(|fill| fill.type_.as_str().to_owned())
            .unwrap_or_default();
        (options, chosen)
    }

    pub(super) fn set_gradient_type(&mut self, value: &str) {
        let gradients = fill::gradients();
        let Some((kind, _)) = gradients.iter().find(|(kind, _)| kind.as_str() == value) else {
            return;
        };
        self.change_paint(&|fill| {
            fill::set_subtype(fill, *kind);
        });
    }

    // -- showing ----------------------------------------------------------------------------------------

    fn refresh_doc_colors(&self) {
        let colors = self
            .with_app(|app| {
                core_editor::e5::colors::document_colors(
                    app.document.graph(),
                    &app.editor.state.current_page_id,
                )
                .into_iter()
                .map(|(color, _)| color)
                .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let profile = self.profile();
        let rules = self
            .with_app(|app| allowed_colors(app.document.graph(), &profile))
            .unwrap_or_default();
        let mut state = self.paint.borrow_mut();
        state.doc_colors = colors;
        state.rules = rules;
    }

    /// The colours of the rules, the variable that has the colour already, and how it reads.
    fn show_help(&self, ui: &Paint<'_>, target: Target, color: &Color, profile: &str) {
        let shown = color::shown(color, profile);
        let same = |other: &Color| color::shown(other, profile) == shown;
        let rules = {
            let state = self.paint.borrow();
            let of = |(name, css): &(String, Color)| PaintRuleRow {
                name: name.as_str().into(),
                css: color::shown(css, profile),
                chosen: same(css),
            };
            state.rules.iter().map(of).collect()
        };
        sync_rows(ui.get_rule_colors(), rules, |m| ui.set_rule_colors(m));
        let solid = matches!(target, Target::Paint { .. })
            && self
                .shown()
                .is_some_and(|shown| shown.category == Category::Solid);
        let (matching, pair) = match target {
            Target::Paint { fills, index } if solid => self
                .with_app(|app| {
                    let graph = app.document.graph();
                    let node = graph.node(app.editor.state.selected_ids.first()?)?;
                    let place = if fills { "fills" } else { "strokes" };
                    let path = format!("{place}/{index}/color");
                    let follows = super::variables::follows_path(node, &path);
                    let matching = (!follows)
                        .then(|| super::variables::variable_with_color(graph, &same))
                        .flatten();
                    let pair = fills
                        .then(|| contrast::pair_of(graph, node, color))
                        .flatten();
                    Some((matching, pair))
                })
                .flatten()
                .unwrap_or_default(),
            _ => (None, None),
        };
        let (id, name) = matching.unzip();
        ui.set_match_name(name.unwrap_or_default().into());
        self.paint.borrow_mut().matching = id;
        let Some(pair) = pair else {
            ui.set_contrast(Default::default());
            return;
        };
        let ratio = contrast::ratio_text(pair.ratio());
        ui.set_contrast(fill_slots(native("contrastRatio"), &[("ratio", &ratio)]).into());
        ui.set_contrast_good(pair.reads());
        let verdict = if pair.reads() {
            "easyToRead"
        } else {
            "hardToRead"
        };
        ui.set_contrast_verdict(native(verdict).into());
        ui.set_contrast_ink(color::shown(&pair.ink, profile));
        ui.set_contrast_back(color::shown(&pair.back, profile));
    }

    /// After the document changed under an open picker, such as an undo.
    pub(super) fn refresh_paint(&self) {
        self.refresh_states();
        if self.target().is_none() || self.paint.borrow().press.is_some() {
            return;
        }
        if !self.show_paint() {
            self.drop_picker();
        }
    }

    /// Fills the picker from the document; whether what it edits is still there.
    fn show_paint(&self) -> bool {
        let (Some(window), Some(target)) = (self.window(), self.target()) else {
            return false;
        };
        let Some(shown) = self.shown() else {
            return false;
        };
        self.share_gradient_edit();
        let profile = self.profile();
        let format = self.format();
        let ui = window.global::<Paint>();
        let is_paint = matches!(target, Target::Paint { .. });
        ui.set_tabs(is_paint);
        ui.set_tab(shown.category.tab());
        if let Some(fill) = &shown.fill {
            match shown.category {
                Category::Gradient => self.show_gradient(&ui, fill, &profile),
                Category::Mesh => self.show_mesh(&ui, fill, &profile),
                Category::Image => {
                    self.show_image(&ui, fill);
                    return true;
                }
                Category::Solid => {}
            }
        }
        let swatches: Vec<slint::Color> = self
            .paint
            .borrow()
            .doc_colors
            .iter()
            .map(|c| color::shown(c, &profile))
            .collect();
        sync_rows(ui.get_doc_colors(), swatches, |m| ui.set_doc_colors(m));
        ui.set_eyedropper(shown.category != Category::Mesh && target != Target::Accent);
        self.show_color(&ui, &shown.color, &format, &profile);
        ui.set_shown_color(color::shown(&opaque(&shown.color), &profile));
        ui.set_hex(
            color::hex(&shown.color, &profile)
                .trim_start_matches('#')
                .to_uppercase()
                .into(),
        );
        self.show_help(&ui, target, &shown.color, &profile);
        true
    }

    fn show_gradient(&self, ui: &Paint<'_>, fill: &Fill, profile: &str) {
        let stops = fill::stops(fill);
        let active = {
            let mut state = self.paint.borrow_mut();
            state.stop = state.stop.min(stops.len().saturating_sub(1));
            state.stop
        };
        let name = fill::gradients()
            .iter()
            .find(|(kind, _)| *kind == fill.type_)
            .map_or(tr("panels", "linearGradient", "Linear"), |(_, name)| name);
        ui.set_gradient_label(name.into());
        ui.set_stop(active as i32);
        ui.set_bar(swatch::strip(
            &stops
                .iter()
                .map(|stop| (color::shown(&stop.color, profile), stop.position))
                .collect::<Vec<_>>(),
            448,
        ));
        let rows: Vec<PaintStopRow> = stops
            .iter()
            .enumerate()
            .map(|(index, stop)| PaintStopRow {
                index: index as i32,
                at: stop.position as f32,
                css: color::shown(&stop.color, profile),
                position: percent(stop.position).into(),
                hex: color::hex(&stop.color, profile).into(),
                opacity: percent(stop.color.a).into(),
            })
            .collect();
        sync_rows(ui.get_stops(), rows, |m| ui.set_stops(m));
    }

    fn show_mesh(&self, ui: &Paint<'_>, fill: &Fill, profile: &str) {
        let points = fill::mesh_points(fill);
        let active = {
            let mut state = self.paint.borrow_mut();
            if state.point >= points.len() {
                state.point = 0;
            }
            state.point
        };
        let (columns, rows) = fill::mesh_size(fill);
        ui.set_mesh_columns(number_text(columns).into());
        ui.set_mesh_rows(number_text(rows).into());
        ui.set_mesh_across(columns as i32 + 1);
        ui.set_point(active as i32);
        let rows: Vec<PaintPointRow> = points
            .iter()
            .enumerate()
            .map(|(index, point)| PaintPointRow {
                index: index as i32,
                css: color::shown(
                    &Color {
                        a: point.color.a * fill.opacity,
                        ..point.color.clone()
                    },
                    profile,
                ),
            })
            .collect();
        sync_rows(ui.get_points(), rows, |m| ui.set_points(m));
    }

    fn show_color(&self, ui: &Paint<'_>, color: &Color, format: &str, profile: &str) {
        let hsb = color::to_hsb(color);
        let hsl = color::to_hsl(color);
        let (hue, x, y) = {
            let mut state = self.paint.borrow_mut();
            if hsb.s > 0.0 && hsb.x > 0.0 {
                state.hue = hsb.h;
            }
            if state.area.of.as_ref() != Some(color) {
                if !state.area.picking {
                    // The thumb of a colour in RGB is at its saturation in HSL, not HSB
                    // (reka-ui's `getChannelValue`).
                    state.area.x = hsl.s.round();
                    state.area.y = hsb.x.round();
                }
                state.area.of = Some(color.clone());
            }
            (state.hue, state.area.x, state.area.y)
        };
        let plain = |c: &Color| color::shown(c, "srgb");
        let full = |h: f64| {
            color::from_hsb(Hsx {
                h,
                s: 100.0,
                x: 100.0,
                alpha: 1.0,
            })
        };
        ui.set_area_hue(plain(&full(hue)));
        ui.set_area_x((x / 100.0) as f32);
        ui.set_area_y((y / 100.0) as f32);
        ui.set_format(format.into());
        ui.set_format_label(format_label(format).into());

        let clear = slint::Color::from_argb_u8(0, 0, 0, 0);
        let row = |id: &str, label: &str, at: f64, text: String, track: i32| PaintSliderRow {
            id: id.into(),
            label: label.into(),
            at: color::clamp_unit(at) as f32,
            text: text.into(),
            percent: id != "hue" && id != "okhcl-h",
            track,
            c0: clear,
            c1: clear,
            c2: clear,
            thumb: color::shown(color, profile),
        };
        let alpha_end = color::shown(&opaque(color), profile);
        let standard = if format == "okhcl" {
            Vec::new()
        } else {
            vec![
                PaintSliderRow {
                    thumb: color::shown(
                        &Color {
                            a: color.a,
                            ..full(hsb.h)
                        },
                        profile,
                    ),
                    ..row(
                        "hue",
                        tr("panels", "hue", "Hue"),
                        hsl.h / 360.0,
                        number_text(hsl.h.round()),
                        0,
                    )
                },
                PaintSliderRow {
                    c2: alpha_end,
                    ..row(
                        "alpha",
                        tr("panels", "alpha", "Alpha"),
                        color.a,
                        percent(color.a),
                        1,
                    )
                },
            ]
        };
        sync_rows(ui.get_sliders(), standard, |m| ui.set_sliders(m));

        let channel = |label: &str, value: f64| PaintChannelRow {
            label: label.into(),
            value: number_text(value.round()).into(),
        };
        let track = |colors: [Color; 3]| colors.map(|c| plain(&opaque(&c)));
        let (channels, sliders, hint) = match format {
            "hsl" => {
                let at = |s: f64, x: f64| {
                    color::from_hsl(Hsx {
                        h: hsl.h,
                        s,
                        x,
                        alpha: 1.0,
                    })
                };
                let (low, high) = (at(0.0, hsl.x), at(100.0, hsl.x));
                let [s0, s1, s2] = track([low.clone(), color::mix(&low, &high, 0.5), high]);
                let [l0, l1, l2] = track([at(hsl.s, 0.0), at(hsl.s, 50.0), at(hsl.s, 100.0)]);
                (
                    vec![
                        channel(tr("panels", "hue", "Hue"), hsl.h),
                        channel(tr("panels", "saturation", "Saturation"), hsl.s),
                        channel(tr("panels", "lightness", "Lightness"), hsl.x),
                    ],
                    vec![
                        PaintSliderRow {
                            c0: s0,
                            c1: s1,
                            c2: s2,
                            ..row(
                                "hsl-s",
                                tr("panels", "saturation", "Saturation"),
                                hsl.s / 100.0,
                                number_text(hsl.s.round()),
                                2,
                            )
                        },
                        PaintSliderRow {
                            c0: l0,
                            c1: l1,
                            c2: l2,
                            ..row(
                                "hsl-l",
                                tr("panels", "lightness", "Lightness"),
                                hsl.x / 100.0,
                                number_text(hsl.x.round()),
                                2,
                            )
                        },
                    ],
                    tr(
                        "panels",
                        "colorHintHsl",
                        "H hue · S saturation · L lightness",
                    ),
                )
            }
            "hsb" => {
                // The saturation track is the HSL one at half lightness, as reka draws it.
                let (low, high) = (
                    color::from_hsl(Hsx {
                        h: hsb.h,
                        s: 0.0,
                        x: 50.0,
                        alpha: 1.0,
                    }),
                    color::from_hsl(Hsx {
                        h: hsb.h,
                        s: 100.0,
                        x: 50.0,
                        alpha: 1.0,
                    }),
                );
                let [s0, s1, s2] = track([low.clone(), color::mix(&low, &high, 0.5), high]);
                let bright = color::from_hsb(Hsx {
                    x: 100.0,
                    alpha: 1.0,
                    ..hsb
                });
                let [b0, b1, b2] = track([
                    color::BLACK,
                    color::mix(&color::BLACK, &bright, 0.5),
                    bright,
                ]);
                (
                    vec![
                        channel(tr("panels", "hue", "Hue"), hsb.h),
                        channel(tr("panels", "saturation", "Saturation"), hsb.s),
                        channel(tr("panels", "brightness", "Brightness"), hsb.x),
                    ],
                    vec![
                        PaintSliderRow {
                            c0: s0,
                            c1: s1,
                            c2: s2,
                            ..row(
                                "hsb-s",
                                tr("panels", "saturation", "Saturation"),
                                hsb.s / 100.0,
                                number_text(hsb.s.round()),
                                2,
                            )
                        },
                        PaintSliderRow {
                            c0: b0,
                            c1: b1,
                            c2: b2,
                            ..row(
                                "hsb-b",
                                tr("panels", "brightness", "Brightness"),
                                hsb.x / 100.0,
                                number_text(hsb.x.round()),
                                2,
                            )
                        },
                    ],
                    tr(
                        "panels",
                        "colorHintHsb",
                        "H hue · S saturation · B brightness",
                    ),
                )
            }
            "okhcl" => (Vec::new(), self.okhcl_rows(&row, alpha_end, profile), {
                tr(
                    "panels",
                    "colorHintOkhcl",
                    "H hue · C chroma · L lightness · A alpha",
                )
            }),
            "hex" => (Vec::new(), Vec::new(), ""),
            _ => (
                vec![
                    channel(tr("panels", "red", "Red"), color.r * 255.0),
                    channel(tr("panels", "green", "Green"), color.g * 255.0),
                    channel(tr("panels", "blue", "Blue"), color.b * 255.0),
                ],
                Vec::new(),
                "",
            ),
        };
        sync_rows(ui.get_channels(), channels, |m| ui.set_channels(m));
        sync_rows(ui.get_format_sliders(), sliders, |m| {
            ui.set_format_sliders(m);
        });
        ui.set_hint(hint.into());
        let (space, clipped) = if format == "okhcl" {
            let (space, clipped) = color::preview_info(self.okhcl(), profile);
            let notice = if clipped {
                fill_slots(
                    tr(
                        "panels",
                        "colorPreviewClipped",
                        "Clipped to {space} preview gamut",
                    ),
                    &[("space", &space.to_string())],
                )
            } else {
                String::new()
            };
            (space, notice)
        } else {
            (String::new(), String::new())
        };
        ui.set_space(space.into());
        ui.set_clipped(clipped.into());
    }

    /// The four sliders of `OkhclFields.vue`.
    fn okhcl_rows(
        &self,
        row: &dyn Fn(&str, &str, f64, String, i32) -> PaintSliderRow,
        alpha_end: slint::Color,
        profile: &str,
    ) -> Vec<PaintSliderRow> {
        let Some(okhcl) = self.okhcl() else {
            return Vec::new();
        };
        let plain = |c: &Color| color::shown(&opaque(c), "srgb");
        let ([c0, c1, c2], [l0, l1, l2]) = color::okhcl_tracks(okhcl);
        let own = color::from_okhcl(okhcl, None).unwrap_or(color::BLACK);
        let alpha = okhcl.a.unwrap_or(1.0);
        vec![
            PaintSliderRow {
                thumb: color::shown(&color::okhcl_hue_thumb(okhcl), profile),
                ..row(
                    "okhcl-h",
                    tr("panels", "hue", "Hue"),
                    okhcl.h / 360.0,
                    number_text(okhcl.h.round()),
                    0,
                )
            },
            PaintSliderRow {
                c0: plain(&c0),
                c1: plain(&c1),
                c2: plain(&c2),
                thumb: color::shown(&own, profile),
                ..row(
                    "okhcl-c",
                    tr("panels", "chroma", "Chroma"),
                    okhcl.c / OKHCL_CHROMA_MAX,
                    percent(okhcl.c),
                    2,
                )
            },
            PaintSliderRow {
                c0: plain(&l0),
                c1: plain(&l1),
                c2: plain(&l2),
                thumb: color::shown(&own, profile),
                ..row(
                    "okhcl-l",
                    tr("panels", "lightness", "Lightness"),
                    okhcl.l,
                    percent(okhcl.l),
                    2,
                )
            },
            PaintSliderRow {
                c2: alpha_end,
                ..row(
                    "okhcl-a",
                    tr("panels", "alpha", "Alpha"),
                    alpha,
                    percent(alpha),
                    1,
                )
            },
        ]
    }
}

pub(super) fn install(window: &crate::MainWindow, shell: &Rc<RefCell<Shell>>) {
    let ui = window.global::<Paint>();
    let weak = Rc::downgrade(shell);
    // As in the panels: a callback that fires while the shell is busy is dropped.
    let with = move |f: &mut dyn FnMut(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    macro_rules! on {
        ($on:ident, |$s:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            ui.$on(move |$($arg),*| with(&mut |$s| { $body; }));
        }};
    }
    let at = |index: i32| usize::try_from(index).unwrap_or(0);
    on!(on_press, |s| s.paint_press());
    on!(on_release, |s| s.paint_release());
    on!(on_escape, |s| s.paint_escape());
    on!(on_flush, |s| s.paint_flush());
    on!(on_set_tab, |s, tab| s.paint_set_tab(tab));
    on!(on_stop_choose, |s, i| s.choose_gradient_stop(at(i)));
    on!(on_stop_drag, |s, i, x, w| s.stop_drag(
        at(i),
        f64::from(x),
        f64::from(w)
    ));
    on!(on_stop_nudge, |s, i, by| s.stop_nudge(at(i), by));
    on!(on_stop_add, |s| s.stop_add());
    on!(on_stop_remove, |s, i| s.stop_remove(at(i)));
    on!(on_point_choose, |s, i| s.point_choose(at(i)));
    on!(on_pick_doc, |s, i| s.pick_doc(i));
    on!(on_pick_rule, |s, i| s.pick_rule(i));
    on!(on_use_match, |s| s.use_matching_variable());
    on!(on_area, |s, x, y, w, h| {
        let unit = |v: f32, size: f32| f64::from(v) / f64::from(size).max(1.0) * 100.0;
        s.area_pick(unit(x, w), 100.0 - unit(y, h));
    });
    on!(on_area_nudge, |s, dx, dy| s.area_nudge(dx, dy));
    on!(on_slide, |s, id, x, w| s.slide(
        &id,
        f64::from(x),
        f64::from(w)
    ));
    on!(on_slide_nudge, |s, id, by| s.slide_nudge(&id, by));
    on!(on_channel, |s, i, text| s.channel_field(i, &text));
    on!(on_sample, |s| s.toggle_eyedropper());
    on!(on_image_choose, |s| s.choose_image());
    on!(on_image_photo, |s, x, y| s.open_photo_picker(x, y));
    on!(on_image_load, |s, url| s.load_image_url(&url));
    on!(on_image_url_edited, |s| s.image_url_edited());
    on!(on_image_turn, |s| s.turn_image());
    on!(on_image_crop, |s| s.crop_image());
    on!(on_adjust, |s, key, x, w| s.adjust_image(
        &key,
        f64::from(x),
        f64::from(w)
    ));
    on!(on_adjust_nudge, |s, key, by| s.nudge_adjustment(&key, by));
    on!(on_open_styles, |s, kind, x, y| s.open_styles(&kind, x, y));
    on!(on_styles_query, |s, text| s.styles_query(&text));
    on!(on_style_choose, |s, id| s.style_choose(&id));
    on!(on_styles_close, |s| s.close_styles());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_land_on_their_steps() {
        assert_eq!(slider_value(7.0, 114.0, (0.0, 360.0, 1.0)), 0.0);
        assert_eq!(slider_value(57.0, 114.0, (0.0, 360.0, 1.0)), 180.0);
        assert_eq!(slider_value(200.0, 114.0, (0.0, 0.4, 0.001)), 0.4);
        assert_eq!(slider_value(40.33, 114.0, (0.0, 100.0, 0.1)), 33.3);
    }

    #[test]
    fn a_target_is_spelled_as_the_panels_name_it() {
        assert_eq!(Target::parse("page"), Some(Target::Page));
        assert_eq!(
            Target::parse("stroke:2"),
            Some(Target::Paint {
                fills: false,
                index: 2
            })
        );
        assert_eq!(Target::parse("noise2:0"), Some(Target::NoiseSecond(0)));
        assert_eq!(Target::parse("icon"), Some(Target::Icon));
        assert_eq!(
            Target::parse("variable:1:0|2:0|key"),
            Some(Target::Variable)
        );
        assert_eq!(Target::parse("other:0"), None);
    }
}
