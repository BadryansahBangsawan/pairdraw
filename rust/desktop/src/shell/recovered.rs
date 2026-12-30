//! The changes a file never got (`src/app/document/recovery/recovered.ts`,
//! `RecoveredChangesDialogHost.vue`): when the file opens again its backup is offered, one file at
//! a time.

use std::collections::VecDeque;

use desktop_services::recovery::RecoverySnapshotMeta;

use super::alert::{Answer, Question, QuestionKind};
use super::home::{fill, format_date_time};
use super::{Shell, ToastTone, text_or};
use crate::services::source_identity_for_path;

/// A file whose backup is asked about.
pub(super) struct RecoveredChanges {
    tab_id: String,
    path: String,
    backup: RecoverySnapshotMeta,
}

#[derive(Default)]
pub(super) struct Recovered {
    queue: VecDeque<RecoveredChanges>,
}

fn text(key: &str, fallback: &str) -> String {
    text_or("recovery", key, fallback)
}

impl Shell {
    /// `offerRecoveredChanges(opened)`: a file just opened in `tab_id`.
    pub(super) fn offer_recovered(&mut self, tab_id: &str, path: &str) {
        if !self.workspace.borrow().recovery_enabled() {
            return;
        }
        let taken = self
            .workspace
            .borrow_mut()
            .recovery_store
            .take_file_backup(&source_identity_for_path(path));
        let Some(backup) = taken else { return };
        let known = |entry: &RecoveredChanges| entry.backup.id == backup.id;
        if self.recovered.queue.iter().any(known) {
            return;
        }
        self.recovered.queue.push_back(RecoveredChanges {
            tab_id: tab_id.to_owned(),
            path: path.to_owned(),
            backup,
        });
        if self.recovered.queue.len() == 1 {
            self.ask_recovered();
        }
    }

    /// The question as a file with a backup raises it, for the reference shots.
    pub fn show_recovered_question(&mut self) {
        self.recovered.queue.push_back(RecoveredChanges {
            tab_id: String::new(),
            path: "/Users/demo/Designs/Landing page.fig".to_owned(),
            backup: RecoverySnapshotMeta {
                id: "shot".to_owned(),
                document_name: "Landing page".to_owned(),
                updated_at: "2026-12-20T09:15:00.000Z".to_owned(),
                byte_length: 1,
                format_version: 1,
                source: None,
            },
        });
        self.ask_recovered();
    }

    /// Asks about the first file that waits.
    fn ask_recovered(&mut self) {
        let Some(entry) = self.recovered.queue.front() else {
            return;
        };
        let name = app_documents::files::document_name_from_fig_path(&entry.path);
        let description = text(
            "recoveredChangesDescription",
            "“{name}” has changes from {time} that were never saved to the file. Save them to the file, save them as a new file, or discard them.",
        );
        let question = Question {
            kind: QuestionKind::RecoveredChanges,
            heading: text("recoveredChangesTitle", "Recovered changes"),
            description: fill(
                &fill(&description, "name", &name),
                "time",
                &format_date_time(&entry.backup.updated_at),
            ),
            aside: text("discardRecovered", "Don’t Save"),
            cancel: text("saveRecoveredAs", "Save As…"),
            confirm: text("saveRecovered", "Save"),
            danger: false,
            close_like: true,
        };
        self.ask(question);
    }

    pub(super) fn answer_recovered(&mut self, answer: Answer) {
        let Some(entry) = self.recovered.queue.pop_front() else {
            return;
        };
        let done = match answer {
            Answer::Confirm => self
                .restore_recovered(&entry)
                .map(|tab| tab.map(|tab| (tab, false))),
            Answer::Middle => self
                .restore_recovered_as(&entry)
                .map(|tab| Some((tab, true))),
            Answer::Aside => self
                .workspace
                .borrow_mut()
                .recovery_store
                .remove(&entry.backup.id)
                .map(|_| None)
                .map_err(|error| error.to_string()),
            // Later: the backup stays and is offered the next time the file opens.
            Answer::Dismiss => Ok(None),
        };
        match done {
            // The next question waits until this one is saved, or its dialog cancelled.
            Ok(Some((tab, choose))) => {
                return self.save_tab_then(&tab, choose, |shell, _| shell.ask_recovered());
            }
            Ok(None) => {}
            Err(error) => {
                let message = text(
                    "recoveredChangesFailed",
                    "Couldn’t save the recovered changes: {error}",
                );
                self.toast(&fill(&message, "error", &error), ToastTone::Error);
            }
        }
        self.ask_recovered();
    }

    fn read_backup(&self, entry: &RecoveredChanges) -> Result<Vec<u8>, String> {
        let read = self
            .workspace
            .borrow_mut()
            .recovery_store
            .read(&entry.backup.id)
            .map_err(|error| error.to_string())?;
        read.map(|snapshot| snapshot.fig_bytes).ok_or_else(|| {
            text(
                "backupUnavailable",
                "The backup of these changes is no longer available.",
            )
        })
    }

    /// Puts the changes into the file's tab, which is to be saved to the file. The tab keeps them as
    /// its backup until the save succeeds; a tab closed meanwhile leaves the backup for next time.
    fn restore_recovered(&mut self, entry: &RecoveredChanges) -> Result<Option<String>, String> {
        if self.workspace.borrow().app_of(&entry.tab_id).is_none() {
            return Ok(None);
        }
        let bytes = self.read_backup(entry)?;
        self.workspace.borrow_mut().replace_with_backup(
            &entry.tab_id,
            &entry.path,
            &entry.backup.id,
            &bytes,
        )?;
        self.leave_document_for(&entry.tab_id);
        self.workspace.borrow_mut().switch_tab(&entry.tab_id);
        self.after_tab_change();
        Ok(Some(entry.tab_id.clone()))
    }

    /// Opens the changes as a document of their own, whose place on disk is to be asked for; the
    /// file stays as it is.
    fn restore_recovered_as(&mut self, entry: &RecoveredChanges) -> Result<String, String> {
        let bytes = self.read_backup(entry)?;
        let tab = self.workspace.borrow_mut().restore_recovery(
            &entry.backup.id,
            &entry.backup.document_name,
            &bytes,
        )?;
        self.after_tab_change();
        Ok(tab)
    }
}
