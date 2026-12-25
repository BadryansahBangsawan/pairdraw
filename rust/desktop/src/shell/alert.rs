//! One question over the window: `ui/alert.slint` draws it, and the answer goes to what asked.

use slint::ComponentHandle as _;

use super::Shell;
use crate::{AlertUi, MainWindow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum QuestionKind {
    DeleteDrafts,
    RecoveredChanges,
    ClearLog,
    ResetShortcuts,
    /// A file of Home goes to the Trash.
    TrashFile,
}

pub(super) struct Question {
    pub kind: QuestionKind,
    pub heading: String,
    pub description: String,
    /// The answer at the left edge; none when empty.
    pub aside: String,
    pub cancel: String,
    pub confirm: String,
    /// The answer deletes something.
    pub danger: bool,
    /// Laid out as the unsaved changes question.
    pub close_like: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Confirm,
    Middle,
    Aside,
    Dismiss,
}

impl Shell {
    pub(super) fn ask(&mut self, question: Question) {
        self.question = Some(question.kind);
        let Some(window) = self.window() else { return };
        let ui = window.global::<AlertUi>();
        ui.set_heading(question.heading.into());
        ui.set_description(question.description.into());
        ui.set_aside_label(question.aside.into());
        ui.set_cancel_label(question.cancel.into());
        ui.set_confirm_label(question.confirm.into());
        ui.set_danger(question.danger);
        ui.set_icon(super::settings::icon(match question.kind {
            QuestionKind::DeleteDrafts | QuestionKind::TrashFile | QuestionKind::ClearLog => {
                "trash-2"
            }
            QuestionKind::RecoveredChanges => "life-buoy",
            QuestionKind::ResetShortcuts => "keyboard",
        }));
        ui.set_close_like(question.close_like);
        ui.set_open(true);
        ui.set_focus_request(ui.get_focus_request().wrapping_add(1));
    }

    /// Escape, when the question itself does not have the keys.
    pub(super) fn dismiss_question(&mut self) {
        self.answer_question(Answer::Dismiss);
    }

    fn answer_question(&mut self, answer: Answer) {
        let Some(kind) = self.question.take() else {
            return;
        };
        if let Some(window) = self.window() {
            window.global::<AlertUi>().set_open(false);
        }
        self.focus_canvas();
        match kind {
            QuestionKind::DeleteDrafts => self.delete_asked_drafts(answer == Answer::Confirm),
            QuestionKind::RecoveredChanges => self.answer_recovered(answer),
            QuestionKind::ClearLog if answer == Answer::Confirm => self.clear_log(),
            QuestionKind::ClearLog => {}
            QuestionKind::TrashFile => self.answer_trash(answer == Answer::Confirm),
            QuestionKind::ResetShortcuts => self.answer_reset_shortcuts(answer == Answer::Confirm),
        }
    }
}

pub(super) fn install(window: &MainWindow, shell: &std::rc::Rc<std::cell::RefCell<Shell>>) {
    let weak = std::rc::Rc::downgrade(shell);
    window.global::<AlertUi>().on_answer(move |answer| {
        let answer = match answer {
            0 => Answer::Confirm,
            1 => Answer::Middle,
            2 => Answer::Aside,
            _ => Answer::Dismiss,
        };
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            shell.answer_question(answer);
        }
    });
}
