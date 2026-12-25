//! Play in the window: opening and leaving it, its pointer and wheel, the frame clock, and the
//! chrome that gives way to the stage (`EditorCanvas.vue`, `WorkspacePill.vue`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use scene_graph::types::JsString;
use slint::{ComponentHandle as _, Model as _};

use super::super::{Shell, ToastTone, text_or};
use super::play::PlayInput;
use crate::{App, MainWindow, PointerKind, Proto, Stage};

impl Shell {
    /// Whether the document in front plays its prototype.
    pub fn playing(&self) -> bool {
        self.app()
            .is_some_and(|app| app.try_borrow().is_ok_and(|app| app.playing()))
    }

    fn play_now(&self) -> f64 {
        self.prototype
            .clock
            .get()
            .unwrap_or_else(|| self.prototype.started.elapsed().as_secs_f64() * 1000.0)
    }

    /// `animationsEnabled` (`src/app/shell/motion/index.ts`).
    pub(in crate::shell) fn animates(&self) -> bool {
        let workspace = self.workspace.borrow();
        let wanted = workspace
            .preference(&["appearance", "animations"])
            .and_then(serde_json::Value::as_str);
        let (off, full) = (wanted == Some("off"), wanted == Some("full"));
        let ultralight = workspace
            .preference(&["rendering", "ultralight"])
            .and_then(serde_json::Value::as_bool)
            == Some(true);
        !off && !ultralight && (full || !self.prototype.less_motion())
    }

    /// `data-motion` (`App.vue`): the window's own animations follow the preference.
    pub(in crate::shell) fn apply_motion(&self, window: &crate::MainWindow) {
        let on = self.animates();
        window.global::<crate::TabsUi>().set_animated(on);
        window
            .global::<crate::Theme>()
            .set_motion(if on { 1.0 } else { 0.0 });
    }

    /// Runs one call of play; a failure shows as a message and play stays where it was.
    fn with_play<T>(&mut self, run: impl FnOnce(&mut App, f64) -> Result<T, String>) -> Option<T> {
        let app = self.app()?;
        let now = self.play_now();
        let result = run(&mut app.borrow_mut(), now);
        let done = match result {
            Ok(done) => Some(done),
            Err(message) => {
                self.toast(&message, ToastTone::Error);
                None
            }
        };
        self.follow_play();
        done
    }

    /// `togglePlay`: the preview button, its shortcut and the section's Play.
    pub fn toggle_play(&mut self) {
        if self.playing() {
            self.leave_play();
            return;
        }
        if self.app().is_none() {
            return;
        }
        let animates = self.animates();
        self.with_play(|app, now| app.open_play(now, animates));
        self.refresh_workspace();
        if let Some(window) = self.window() {
            window.invoke_focus_canvas();
        }
    }

    /// `leaveCanvasView`: back to the editor, with its selection and place as they were. Returns
    /// whether a prototype was playing.
    pub fn leave_play(&mut self) -> bool {
        if !self.playing() {
            return false;
        }
        if let Some(app) = self.app() {
            app.borrow_mut().close_play();
        }
        if self
            .window()
            .is_some_and(|window| window.global::<Stage>().get_full_screen())
        {
            self.toggle_stage_full_screen();
        }
        self.follow_play();
        self.refresh_workspace();
        self.refresh_u4();
        true
    }

    pub fn reset_play(&mut self) {
        self.with_play(App::reset_play);
    }

    /// The window follows play: the chrome, the refusal, the canvas and the next moment play wakes.
    pub(in crate::shell) fn follow_play(&mut self) {
        let Some(window) = self.window() else { return };
        let proto = window.global::<Proto>();
        let front = self.app();
        let playing = self.playing();
        let same = front.as_ref().is_some_and(|front| {
            (self.prototype.shown.borrow().upgrade()).is_some_and(|shown| Rc::ptr_eq(&shown, front))
        });
        // A pane may play behind the active one, which keeps the document's stages as they are.
        let plays = playing
            || (front.as_ref()).is_some_and(|front| {
                (front.try_borrow()).is_ok_and(|front| front.plays().next().is_some())
            });
        if playing && let Some(front) = &front {
            // A tab that comes back to the front starts its prototype over, as its stage is new.
            if !same {
                *self.prototype.shown.borrow_mut() = Rc::downgrade(front);
                if proto.get_previewing() || !front.borrow().play_is_fresh() {
                    let now = self.play_now();
                    let animates = self.animates();
                    let restarted = front.borrow_mut().restart_play(now, animates);
                    if let Err(message) = restarted {
                        self.toast(&message, ToastTone::Error);
                    }
                }
            }
        } else if !(same && plays) {
            *self.prototype.shown.borrow_mut() = std::rc::Weak::new();
        }
        // Beside another view the panels stay.
        let alone = playing
            && (front.as_ref()).is_some_and(|front| front.borrow().visible_pane_count() == 1);
        if proto.get_previewing() != playing || proto.get_alone() != alone {
            proto.set_previewing(playing);
            proto.set_alone(alone);
            window.set_canvas_cursor(0);
            let size = (
                f64::from(window.get_canvas_width()),
                f64::from(window.get_canvas_height()),
            );
            if size.0 > 0.0 && size.1 > 0.0 {
                self.workspace.borrow_mut().set_canvas_size(size.0, size.1);
            }
        }
        let mut wake = None;
        if let Some(front) = &front
            && let Ok(app) = front.try_borrow()
        {
            let refusal = app
                .play()
                .and_then(|play| play.refusal.as_ref())
                .map(|reason| {
                    text_or(
                        "panels",
                        "prototypeVariableRefused",
                        "Could not run the variable action: {reason}",
                    )
                    .replace("{reason}", reason)
                })
                .unwrap_or_default();
            if proto.get_refusal().as_str() != refusal {
                proto.set_refusal(refusal.into());
            }
            wake = app.play_wake(self.play_now());
            if app.dirty {
                drop(app);
                (self.redraw)();
            }
        }
        self.follow_field(&window);
        self.follow_stage(&window);
        self.wake_play(wake);
    }

    /// The screens of the page in the preview's dock, as they lie from left to right, and the one on the stage.
    fn follow_stage(&self, window: &MainWindow) {
        let stage = window.global::<Stage>();
        let (ids, names, at) = self.stage_frames();
        let shown: Vec<slint::SharedString> = names.iter().map(Into::into).collect();
        let model = stage.get_frames();
        if model.row_count() != shown.len() || !model.iter().eq(shown.iter().cloned()) {
            stage.set_frames(slint::ModelRc::new(slint::VecModel::from(shown)));
        }
        let at = at.and_then(|at| ids.iter().position(|id| *id == at));
        stage.set_at(at.map_or(-1, |at| at as i32));
    }

    fn stage_frames(&self) -> (Vec<JsString>, Vec<String>, Option<JsString>) {
        let nothing = (Vec::new(), Vec::new(), None);
        let Some(app) = self.app() else {
            return nothing;
        };
        let Ok(app) = app.try_borrow() else {
            return nothing;
        };
        let Some(play) = app.play() else {
            return nothing;
        };
        let graph = app.document.graph();
        let mut frames = core_prototype::play::frames_on_page(graph, &app.page_id);
        let place = |id: &JsString| {
            let node = graph.node(id);
            let read = |field: Option<&scene_graph::types::Field<f64>>| {
                field
                    .and_then(|field| field.value().copied())
                    .unwrap_or(0.0)
            };
            (
                read(node.map(|node| &node.x)),
                read(node.map(|node| &node.y)),
            )
        };
        frames.sort_by(|a, b| {
            let (a, b) = (place(a), place(b));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
        let names = frames
            .iter()
            .map(|id| {
                graph
                    .node(id)
                    .and_then(|node| node.name.value())
                    .map(JsString::spelled)
                    .unwrap_or_default()
            })
            .collect();
        let at = play
            .session
            .as_ref()
            .map(|session| session.frame_id.clone());
        (frames, names, at)
    }

    /// A screen chosen in the preview's dock.
    pub fn show_stage_frame(&mut self, index: i32) {
        let (ids, _, _) = self.stage_frames();
        let Some(frame) = usize::try_from(index).ok().and_then(|at| ids.get(at)) else {
            return;
        };
        self.with_play(|app, now| app.show_play_frame(frame, now));
    }

    /// The window takes the whole screen for the preview, or gives it back.
    fn toggle_stage_full_screen(&self) {
        let Some(window) = self.window() else { return };
        let full = !window.window().is_fullscreen();
        window.window().set_fullscreen(full);
        window.global::<Stage>().set_full_screen(full);
    }

    /// Sets the one timer play waits on. None runs while play has nothing to do, or is closed.
    fn wake_play(&self, delay: Option<f64>) {
        let generation = self.prototype.wake.get() + 1;
        self.prototype.wake.set(generation);
        let Some(delay) = delay.filter(|_| self.prototype.clock.get().is_none()) else {
            return;
        };
        let weak = self.self_ref.clone();
        let delay = Duration::from_secs_f64(delay.min(86_400_000.0) / 1000.0);
        slint::Timer::single_shot(delay, move || {
            if let Some(shell) = weak.upgrade()
                && let Ok(mut shell) = shell.try_borrow_mut()
                && shell.prototype.wake.get() == generation
            {
                shell.tick_play();
            }
        });
    }

    fn tick_play(&mut self) {
        self.with_play(App::tick_play);
    }

    /// Runs play on a test's clock, in milliseconds, in place of its timers.
    pub fn play_at(&mut self, now: f64) {
        self.prototype.clock.set(Some(now));
        self.tick_play();
    }

    /// Takes a test's word for the system's reduced motion setting.
    pub fn set_less_motion(&self, less: bool) {
        self.prototype.less_motion.set(Some(less));
    }

    /// How long until play wakes on its own, in milliseconds.
    pub fn play_wakes_in(&self) -> Option<f64> {
        let app = self.app()?;
        let app = app.borrow();
        app.play()?.wake()
    }

    /// A pointer event on the stage; `false` when the canvas handles it itself, as in the editor.
    pub(in crate::shell) fn play_pointer(
        &mut self,
        kind: PointerKind,
        x: f64,
        y: f64,
        button: u8,
    ) -> bool {
        if !self.playing() {
            return false;
        }
        let input = match kind {
            PointerKind::Down => PlayInput::Down { x, y, button },
            PointerKind::Move => PlayInput::Move { x, y },
            PointerKind::Up => PlayInput::Up { x, y, button },
            PointerKind::Cancel => PlayInput::Cancel,
        };
        let taken = self
            .with_play(|app, now| app.play_input(input, now))
            .unwrap_or(false);
        match kind {
            PointerKind::Down => {
                let hand = self
                    .app()
                    .is_some_and(|app| app.borrow().editor.view.active_tool == "HAND");
                let pans = button == 1 || (button == 0 && hand && !taken);
                self.prototype.panning.set(pans);
                // The canvas opens its menu over the stage too, as in TS.
                !pans && button != 2
            }
            PointerKind::Move => {
                if let Some(window) = self.window() {
                    self.refresh_canvas_cursor(&window);
                }
                !self.prototype.panning.get()
            }
            PointerKind::Up | PointerKind::Cancel => !self.prototype.panning.replace(false),
        }
    }

    /// The window's own text field types for the live field that has the keys, and gives them back
    /// to the canvas after it.
    fn follow_field(&self, window: &MainWindow) {
        let typing = self.app().and_then(|app| {
            let app = app.try_borrow().ok()?;
            let (typing, asked) = app.play()?.islands().typing()?;
            let place = |at: usize| i32::try_from(at).unwrap_or(0);
            Some((
                typing.kind(),
                typing.text.clone(),
                (place(typing.cursor), place(typing.anchor)),
                asked,
            ))
        });
        let proto = window.global::<Proto>();
        let Some((kind, text, (cursor, anchor), asked)) = typing else {
            if self.prototype.field.take().is_some() {
                proto.set_field(0);
                window.set_text_editing(false);
                window.set_edit_text(slint::SharedString::new());
                window.invoke_focus_canvas();
            }
            return;
        };
        proto.set_field(match kind {
            super::fields::Kind::Line => 1,
            super::fields::Kind::Lines => 2,
            super::fields::Kind::Number => 3,
        });
        let asks = self.prototype.field.replace(Some(asked)) != Some(asked);
        let other = window.get_edit_text().as_str() != text;
        if other {
            window.set_edit_text(text.into());
        }
        window.set_text_editing(true);
        if asks {
            window.invoke_focus_text();
        }
        if asks || other {
            window.invoke_set_text_cursor(cursor, anchor);
        }
    }

    /// Whether a live field takes what the window's text field reports, which this passes on.
    pub(in crate::shell) fn play_typed(
        &mut self,
        text: &str,
        cursor: usize,
        anchor: usize,
    ) -> bool {
        if self.prototype.field.get().is_none() {
            return false;
        }
        self.with_play(|app, now| app.play_typed(text, cursor, anchor, now));
        true
    }

    /// Whether a live field has the window's text field.
    pub(in crate::shell) fn types_in_play(&self) -> bool {
        self.prototype.field.get().is_some()
    }

    /// A plain key for the live control that has the keys; `false` leaves it to the app.
    pub(in crate::shell) fn play_key(&mut self, code: &str, shift: bool) -> bool {
        self.playing()
            && self
                .with_play(|app, now| app.play_key(code, shift, now))
                .unwrap_or(false)
    }

    pub fn play_pointer_left(&mut self) {
        if self.playing() {
            self.with_play(|app, now| app.play_input(PlayInput::Leave, now));
        }
    }

    /// A wheel over the stage, in DOM deltas; `false` leaves it to the canvas.
    pub fn play_wheel(&mut self, x: f64, y: f64, delta: (f64, f64), shift: bool) -> bool {
        let canvas = self.active_canvas();
        let (x, y) = (x - canvas.x, y - canvas.y);
        self.playing()
            && x >= 0.0
            && y >= 0.0
            && x < canvas.width
            && y < canvas.height
            && self
                .with_play(|app, now| app.play_input(PlayInput::Wheel { x, y, delta, shift }, now))
                .unwrap_or(false)
    }
}

/// The words of the bar over a preview.
pub fn apply_labels(window: &MainWindow) {
    let proto = window.global::<Proto>();
    proto.set_previewing_label(text_or("editor", "previewing", "Previewing").into());
    proto.set_reset_label(text_or("editor", "resetPreview", "Reset").into());
}

pub fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let stage = window.global::<Stage>();
    {
        let with = with.clone();
        stage.on_show(move |index| with(&|shell| shell.show_stage_frame(index)));
    }
    {
        let with = with.clone();
        stage.on_toggle_full_screen(move || with(&|shell| shell.toggle_stage_full_screen()));
    }
    {
        let with = with.clone();
        // A note belongs to the canvas: the preview ends with the comment tool in hand.
        stage.on_note(move || {
            with(&|shell| {
                shell.leave_play();
                shell.choose_tool("COMMENT");
            });
        });
    }
    let proto = window.global::<Proto>();
    {
        let with = with.clone();
        proto.on_play(move || with(&|shell| shell.toggle_play()));
    }
    {
        let with = with.clone();
        proto.on_reset(move || with(&|shell| shell.reset_play()));
    }
    {
        let with = with.clone();
        proto.on_left(move || with(&|shell| shell.play_pointer_left()));
    }
    {
        let weak = Rc::downgrade(shell);
        proto.on_wheel(move |x, y, dx, dy, control, meta, shift| {
            let Some(shell) = weak.upgrade() else {
                return false;
            };
            // Ctrl or the command key with the wheel zooms the canvas.
            if control || meta {
                return false;
            }
            let delta = (-f64::from(dx), -f64::from(dy));
            shell
                .try_borrow_mut()
                .is_ok_and(|mut shell| shell.play_wheel(f64::from(x), f64::from(y), delta, shift))
        });
    }
    proto.on_leave(move || with(&|shell| _ = shell.leave_play()));
}
