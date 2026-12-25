//! Toasts (`src/app/shell/ui.ts`, `AppToaster.vue`): short notices that stack over the dock,
//! some with a button and some with a bar for work that is still running.

use std::rc::Rc;
use std::time::Duration;

use super::{Shell, ToastTone, copy_to_clipboard, text_or};
use crate::ToastData;

/// `TOAST_STACK_LIMIT`.
const TOAST_LIMIT: usize = 5;
const TOAST_DURATION: Duration = Duration::from_secs(3);
/// Errors and toasts with a button stay long enough to read and reach.
const ERROR_TOAST_DURATION: Duration = Duration::from_secs(10);

/// `ToastAction`: the button of a toast.
#[derive(Clone)]
pub struct ToastAction {
    pub label: String,
    pub run: Rc<dyn Fn(&mut Shell)>,
}

/// `ProgressAmount` with the measurement text under the bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToastProgress {
    /// How much is done, from 0 to 1; `None` for work that cannot be measured.
    pub done: Option<f32>,
    pub label: String,
}

pub(super) struct Toast {
    pub(super) id: i32,
    pub(super) message: String,
    pub(super) tone: ToastTone,
    count: i32,
    copied: bool,
    action: Option<ToastAction>,
    progress: Option<ToastProgress>,
    /// It offers the way back from the edit that left the document at this count of changes.
    undoes: Option<u64>,
    icon: slint::Image,
    timer: slint::Timer,
}

impl Toast {
    /// `toastDuration(entry)`: work in progress keeps its toast.
    fn duration(&self) -> Option<Duration> {
        if self.progress.is_some() {
            None
        } else if self.tone == ToastTone::Error || self.action.is_some() {
            Some(ERROR_TOAST_DURATION)
        } else {
            Some(TOAST_DURATION)
        }
    }
}

impl Shell {
    /// `toast.info/warning/error(message)`: same message and tone add to the count.
    pub fn toast(&mut self, message: &str, tone: ToastTone) {
        self.push_toast(message, tone, None);
    }

    /// `toast.info/error(message, action)`.
    pub fn toast_with_action(&mut self, message: &str, tone: ToastTone, action: ToastAction) {
        self.push_toast(message, tone, Some(action));
    }

    /// Says what the last edit took away and offers it back, for as long as nothing else was changed.
    pub fn toast_undo(&mut self, message: &str) {
        let Some(changes) = self.document_changes() else {
            return;
        };
        let action = ToastAction {
            label: text_or("commands", "undo", "Undo"),
            run: Rc::new(|shell: &mut Shell| {
                shell.dispatch("edit.undo");
            }),
        };
        let id = self.add_toast(message, ToastTone::Default, Some(action), None);
        if let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) {
            toast.undoes = Some(changes);
            toast.icon = super::settings::icon("trash-2");
        }
        self.time_toast(id);
        self.sync_toasts();
    }

    fn document_changes(&self) -> Option<u64> {
        Some(self.app()?.try_borrow().ok()?.editor.undo.changes())
    }

    /// Another edit came after it: its Undo would take back something else.
    pub(super) fn drop_stale_undo(&mut self) {
        if self.toasts.iter().all(|toast| toast.undoes.is_none()) {
            return;
        }
        let now = self.document_changes();
        let before = self.toasts.len();
        self.toasts
            .retain(|toast| toast.undoes.is_none() || toast.undoes == now);
        if self.toasts.len() != before {
            self.sync_toasts();
        }
    }

    fn push_toast(&mut self, message: &str, tone: ToastTone, action: Option<ToastAction>) {
        let existing = self.toasts.iter_mut().find(|toast| {
            toast.message == message && toast.tone == tone && toast.progress.is_none()
        });
        let id = match existing {
            Some(toast) => {
                toast.count += 1;
                toast.action = action;
                toast.id
            }
            None => self.add_toast(message, tone, action, None),
        };
        self.time_toast(id);
        self.sync_toasts();
    }

    fn add_toast(
        &mut self,
        message: &str,
        tone: ToastTone,
        action: Option<ToastAction>,
        progress: Option<ToastProgress>,
    ) -> i32 {
        self.next_toast += 1;
        self.toasts.push(Toast {
            id: self.next_toast,
            message: message.to_owned(),
            tone,
            count: 1,
            copied: false,
            action,
            progress,
            undoes: None,
            icon: slint::Image::default(),
            timer: slint::Timer::default(),
        });
        while self.toasts.len() > TOAST_LIMIT {
            self.toasts.remove(0);
        }
        self.next_toast
    }

    /// Starts the toast's time over; one that shows progress has none.
    fn time_toast(&self, id: i32) {
        let Some(toast) = self.toasts.iter().find(|toast| toast.id == id) else {
            return;
        };
        let Some(duration) = toast.duration() else {
            toast.timer.stop();
            return;
        };
        let shell = self.self_ref.clone();
        toast
            .timer
            .start(slint::TimerMode::SingleShot, duration, move || {
                if let Some(shell) = shell.upgrade() {
                    shell.borrow_mut().dismiss_toast(id);
                }
            });
    }

    /// `startProgress(message)`: a toast that stays until its work ends. The id goes to
    /// [`Shell::update_progress_toast`] and [`Shell::dismiss_toast`].
    pub fn start_progress_toast(&mut self, message: &str, progress: ToastProgress) -> i32 {
        let id = self.add_toast(message, ToastTone::Default, None, Some(progress));
        self.sync_toasts();
        id
    }

    /// `handle.update(patch)`: `None` clears the bar, and the toast then goes after its time.
    pub fn update_progress_toast(
        &mut self,
        id: i32,
        message: Option<&str>,
        progress: Option<ToastProgress>,
    ) {
        let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) else {
            return;
        };
        if let Some(message) = message {
            message.clone_into(&mut toast.message);
        }
        let ends = toast.progress.is_some() && progress.is_none();
        toast.progress = progress;
        if ends {
            self.time_toast(id);
        }
        self.sync_toasts();
    }

    pub fn dismiss_toast(&mut self, id: i32) {
        self.toasts.retain(|toast| toast.id != id);
        self.sync_toasts();
    }

    /// The button of a toast: the toast goes, then the action runs.
    pub fn run_toast_action(&mut self, id: i32) {
        let action = self
            .toasts
            .iter()
            .find(|toast| toast.id == id)
            .and_then(|toast| toast.action.clone());
        self.dismiss_toast(id);
        if let Some(action) = action {
            (action.run)(self);
        }
    }

    pub fn copy_toast(&mut self, id: i32) {
        let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) else {
            return;
        };
        if copy_to_clipboard(&toast.message) {
            toast.copied = true;
        }
        self.sync_toasts();
    }

    fn sync_toasts(&self) {
        let Some(window) = self.window() else { return };
        let data: Vec<ToastData> = self
            .toasts
            .iter()
            .map(|toast| {
                let progress = toast.progress.as_ref();
                ToastData {
                    id: toast.id,
                    message: toast.message.as_str().into(),
                    tone: match toast.tone {
                        ToastTone::Default => 0,
                        ToastTone::Warning => 1,
                        ToastTone::Error => 2,
                        ToastTone::Done => 3,
                    },
                    count: toast.count,
                    copied: toast.copied,
                    icon: toast.icon.clone(),
                    action: toast
                        .action
                        .as_ref()
                        .map(|action| action.label.as_str().into())
                        .unwrap_or_default(),
                    working: progress.is_some(),
                    progress: progress.map_or(-1.0, |progress| {
                        progress.done.map_or(-1.0, |done| done.clamp(0.0, 1.0))
                    }),
                    progress_label: progress
                        .map(|progress| progress.label.as_str().into())
                        .unwrap_or_default(),
                }
            })
            .collect();
        super::panels::sync_rows(window.get_toasts(), data, |toasts| {
            window.set_toasts(toasts);
        });
    }
}
