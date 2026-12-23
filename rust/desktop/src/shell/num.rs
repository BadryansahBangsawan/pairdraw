//! The number fields' interactions (`NumberFieldRoot.vue`'s `edit`, `scrub` and `step`): a live
//! preview while the value changes, and one undo step for the whole interaction.
//!
//! A preview is the field's own commit. Before the next one, and on a cancel, the last commit is
//! undone and the undo history is put back as it was before the interaction, so only the final
//! value leaves a step behind.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use slint::{ComponentHandle as _, Model as _, SharedString};

use scene_graph::scene::undo::UndoHistory;

use super::Shell;
use crate::number_field::{Change, Interaction, Limits, Outcome, limits, text_of};
use crate::{App, MainWindow, Num, Panels, Tips};

/// The id of the newest undo step, if there is one.
type StepId = Option<u64>;

/// The field in use: one at a time, as focus and the pointer are.
pub(super) struct Active {
    id: String,
    field: Interaction,
    /// The last draft typed, for a commit that comes before the field reports its own.
    draft: String,
    /// The unit the field shows its value in, kept when none is typed.
    own_unit: Option<&'static str>,
    app: Weak<RefCell<App>>,
    history: Option<UndoHistory<core_editor::Act>>,
    /// The newest undo step before the interaction, and after its last preview.
    base: StepId,
    applied: Option<StepId>,
    /// The text last applied, so a repeated value does no work.
    shown: Option<String>,
}

fn top_step(app: &App) -> StepId {
    app.editor.undo.peek_undo(0.0).map(|entry| entry.id)
}

/// Whether the field is in an open paint picker, whose gesture makes the undo steps: a drag is one,
/// and any other change is its own (`usePickerGesture`).
fn in_picker(id: &str) -> bool {
    id.starts_with("paint-")
}

/// The text a field's commit reads as this exact value: a leading minus would subtract.
fn literal(id: &str, value: f64, unit: Option<&str>) -> String {
    let plain = in_picker(id) || id.starts_with("proto-");
    let number = if value < 0.0 && !plain {
        format!("({})", text_of(value))
    } else {
        text_of(value)
    };
    match unit {
        Some("%") => format!("{number}%"),
        _ => number,
    }
}

impl Shell {
    fn num_limits(&self, id: &str) -> Limits {
        let multi = self.app().is_some_and(|app| {
            app.try_borrow()
                .is_ok_and(|app| app.editor.state.selected_ids.len() > 1)
        });
        let mut found = limits(id, multi);
        if let Some(tag) = id.strip_prefix("font-axis:")
            && let Some(window) = self.window()
            && let Some(axis) = window
                .global::<Panels>()
                .get_font_axes()
                .iter()
                .find(|axis| axis.tag == tag)
        {
            found.min = f64::from(axis.min);
            found.max = f64::from(axis.max);
        }
        found
    }

    /// The value a field shows: `None` when the layers differ.
    fn num_start(&self, id: &str, value: &str) -> Option<f64> {
        if id == "line-height" && value == "Auto" {
            // `automaticPixels` (`LineHeightField.vue`): what an automatic line height becomes.
            let size: f64 = self
                .window()?
                .global::<Panels>()
                .get_font_size()
                .parse()
                .ok()?;
            return Some((size * 1.2 + 0.5).floor());
        }
        value.trim_end_matches(['%', '°']).parse().ok()
    }

    fn num_open(&mut self, id: &str, value: &str, suffix: &str) {
        self.num_flush();
        let limits = self.num_limits(id);
        let own_unit =
            (limits.units.contains(&"%") && (value.ends_with('%') || suffix == "%")).then_some("%");
        self.num = Some(Active {
            id: id.to_owned(),
            field: Interaction::begin(self.num_start(id, value), limits),
            draft: String::new(),
            own_unit,
            app: self
                .app()
                .map(|app| Rc::downgrade(&app))
                .unwrap_or_default(),
            history: None,
            base: None,
            applied: None,
            shown: None,
        });
    }

    /// Undoes the last preview and puts the undo history back, unless something else edited the
    /// document since.
    fn num_rollback(&mut self) -> bool {
        let Some(active) = self.num.as_mut() else {
            return false;
        };
        let Some(applied) = active.applied.take() else {
            return false;
        };
        let (base, history) = (active.base, active.history.clone());
        let Some(app) = active.app.upgrade() else {
            return false;
        };
        let Ok(mut app) = app.try_borrow_mut() else {
            return false;
        };
        let app = &mut *app;
        if top_step(app) != applied || applied == base {
            return false;
        }
        let _measurer = app.render.font_host().map(|host| host.install());
        while top_step(app) != base && app.editor.undo.can_undo() {
            let App {
                document, editor, ..
            } = app;
            if editor.undo_or_redo(document.graph_mut(), false).is_err() {
                break;
            }
        }
        app.editor.undo.adopt_history(history.as_ref());
        true
    }

    fn num_apply(&mut self, change: &Change) {
        let Some(active) = self.num.as_mut() else {
            return;
        };
        let text = literal(&active.id, change.value, change.unit.or(active.own_unit));
        if active.shown.as_deref() == Some(text.as_str()) {
            return;
        }
        let first = active.shown.is_none();
        active.shown = Some(text.clone());
        let id = active.id.clone();
        if in_picker(&id) {
            // `modelValue !== normalized`: the value already there is not sent.
            if first && !active.field.mixed && change.value == active.field.start {
                active.shown = None;
                return;
            }
            self.design_field(&id, &text);
            return;
        }
        if active.history.is_none()
            && let Some(app) = active.app.upgrade()
            && let Ok(mut app) = app.try_borrow_mut()
        {
            let history = app.editor.undo.take_history();
            app.editor.undo.adopt_history(Some(&history));
            active.base = top_step(&app);
            active.history = Some(history);
        }
        self.num_rollback();
        self.design_field(&id, &text);
        if let Some(active) = self.num.as_mut()
            && let Some(app) = active.app.upgrade()
            && let Ok(app) = app.try_borrow()
        {
            active.applied = Some(top_step(&app));
        }
    }

    /// Back to the value the interaction started with (`restoreInteractionValue`).
    fn num_restore(&mut self) {
        if self.num_rollback() {
            self.after_panel_edit();
        } else if let Some(active) = &self.num
            && active.shown.is_some()
            && in_picker(&active.id)
        {
            let (id, text) = (
                active.id.clone(),
                literal(&active.id, active.field.start, None),
            );
            if active.shown.as_deref() != Some(text.as_str()) {
                self.design_field(&id, &text);
            }
        }
        self.num = None;
    }

    fn num_begin(&mut self, id: &str, value: &str, suffix: &str) -> String {
        self.num_open(id, value, suffix);
        let Some(active) = self.num.as_mut() else {
            return String::new();
        };
        active.draft = active.field.edit();
        active.draft.clone()
    }

    fn num_is(&self, id: &str) -> bool {
        self.num.as_ref().is_some_and(|active| active.id == id)
    }

    fn num_typed(&mut self, id: &str, draft: &str) {
        if !self.num_is(id) {
            return;
        }
        if let Some(active) = self.num.as_mut() {
            draft.clone_into(&mut active.draft);
            if let Some(value) = active.field.typed(draft) {
                self.num_apply(&Change { value, unit: None });
            }
        }
    }

    fn num_step(&mut self, id: &str, draft: &str, up: bool, shift: bool, alt: bool) -> String {
        if !self.num_is(id) {
            return draft.to_owned();
        }
        let Some(active) = self.num.as_mut() else {
            return draft.to_owned();
        };
        let (next, change) = active.field.step(draft, up, shift, alt);
        active.draft.clone_from(&next);
        self.num_apply(&change);
        next
    }

    fn num_commit(&mut self, id: &str, draft: &str) {
        if !self.num_is(id) {
            return;
        }
        let Some(active) = self.num.as_mut() else {
            return;
        };
        match active.field.commit(draft) {
            Outcome::Commit(change) => {
                self.num_apply(&change);
                self.num = None;
            }
            Outcome::Restore => self.num_restore(),
        }
    }

    /// Commits the edit in progress, or ends the drag, where it stands.
    pub(super) fn num_flush(&mut self) {
        self.comp_flush();
        let Some(active) = &self.num else { return };
        let (id, draft) = (active.id.clone(), active.draft.clone());
        if self
            .window()
            .is_some_and(|window| window.global::<Num>().get_scrubbing())
        {
            self.num_scrub_end();
        } else {
            self.num_commit(&id, &draft);
        }
    }

    fn num_show_scrub(&self, scrubbing: bool) {
        let Some(window) = self.window() else { return };
        let num = window.global::<Num>();
        num.set_scrubbing(scrubbing);
        num.set_scrub_text(match &self.num {
            Some(active) if scrubbing => {
                let unit = if active.id == "line-height" {
                    active.own_unit.unwrap_or_default()
                } else {
                    ""
                };
                format!("{}{unit}", text_of(active.field.working())).into()
            }
            _ => SharedString::new(),
        });
    }

    fn num_scrub_start(&mut self, id: &str, value: &str, suffix: &str) {
        self.num_open(id, value, suffix);
        if in_picker(id) {
            self.paint_press();
        }
        self.num_show_scrub(true);
    }

    fn num_scrub(&mut self, dx: f64) {
        let scrubbing = self
            .window()
            .is_some_and(|window| window.global::<Num>().get_scrubbing());
        let Some(active) = self.num.as_mut().filter(|_| scrubbing) else {
            return;
        };
        let value = active.field.scrub(dx);
        self.num_apply(&Change { value, unit: None });
        self.num_show_scrub(true);
    }

    fn num_scrub_end(&mut self) {
        self.num_show_scrub(false);
        let unchanged = self.num.as_ref().is_some_and(|active| {
            !active.field.mixed && active.field.working() == active.field.start
        });
        if unchanged {
            self.num_restore();
        }
        self.num = None;
        self.paint_release();
    }

    fn num_scrub_cancel(&mut self) {
        self.num_show_scrub(false);
        self.num_restore();
        self.paint_release();
    }

    fn num_press(&mut self) {
        let editing = self
            .window()
            .is_some_and(|window| window.global::<Num>().get_editing());
        if self.num.is_some() || editing {
            self.num_flush();
            self.focus_canvas();
        }
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let num = window.global::<Num>();
    let weak = Rc::downgrade(shell);
    // As in `panels.rs`: a call while the shell is busy is dropped.
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let text_from = {
        let weak = Rc::downgrade(shell);
        move |fallback: &str, f: &dyn Fn(&mut Shell) -> String| -> SharedString {
            weak.upgrade()
                .and_then(|shell| shell.try_borrow_mut().ok().map(|mut shell| f(&mut shell)))
                .unwrap_or_else(|| fallback.to_owned())
                .into()
        }
    };
    {
        let text_from = text_from.clone();
        num.on_begin(move |id, value, suffix| {
            text_from(&value, &|s| s.num_begin(&id, &value, &suffix))
        });
    }
    num.on_step(move |id, draft, up, shift, alt| {
        text_from(&draft, &|s| s.num_step(&id, &draft, up, shift, alt))
    });
    {
        let with = with.clone();
        num.on_press(move || with(&Shell::num_press));
    }
    {
        let with = with.clone();
        num.on_typed(move |id, draft| with(&|s| s.num_typed(&id, &draft)));
    }
    {
        let with = with.clone();
        num.on_commit(move |id, draft| with(&|s| s.num_commit(&id, &draft)));
    }
    {
        let with = with.clone();
        num.on_cancel(move |id| {
            with(&|s| {
                if s.num_is(&id) {
                    s.num_restore();
                }
            });
        });
    }
    {
        let with = with.clone();
        num.on_set_value(move |id, text| with(&|s| s.design_field(&id, &text)));
    }
    {
        let with = with.clone();
        num.on_scrub_start(move |id, value, suffix| {
            with(&|s| s.num_scrub_start(&id, &value, &suffix));
        });
    }
    {
        let with = with.clone();
        num.on_scrub(move |dx| with(&|s| s.num_scrub(f64::from(dx))));
    }
    {
        let with = with.clone();
        num.on_scrub_end(move || with(&Shell::num_scrub_end));
    }
    {
        let with = with.clone();
        num.on_scrub_cancel(move || with(&Shell::num_scrub_cancel));
    }
    {
        let with = with.clone();
        num.on_flush(move || with(&Shell::num_flush));
    }
    num.on_focus_canvas(move || with(&|s| s.focus_canvas()));
}

/// The window's own events a tooltip closes on, which reach it wherever the focus is: Escape, a
/// scroll, and the window losing the focus.
pub fn tooltip_window_event(
    window: &MainWindow,
    event: &slint::winit_030::winit::event::WindowEvent,
) {
    use slint::winit_030::winit::event::{ElementState, WindowEvent};
    use slint::winit_030::winit::keyboard::{Key, NamedKey};
    let closes = match event {
        WindowEvent::MouseWheel { .. } | WindowEvent::Focused(false) => true,
        WindowEvent::KeyboardInput { event, .. } => {
            event.state == ElementState::Pressed
                && event.logical_key == Key::Named(NamedKey::Escape)
        }
        _ => false,
    };
    if closes {
        window.global::<Tips>().invoke_hide_all();
    }
}
