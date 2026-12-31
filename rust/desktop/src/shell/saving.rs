//! Saves beside the window: a document is read here, its files are made and written on a thread of
//! their own (`crate::saving`), and what came of them is taken in here again. One document writes
//! one thing at a time, so its writes neither overlap nor land out of order; what is asked for
//! meanwhile follows with the document as it is then.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use app_documents::files::document_name_from_fig_path;
use desktop_services::autosave::SaveOutcome;
use desktop_services::recovery::{
    RecoveryEffect, RecoverySnapshotInput, RecoveryWriteRequest, StoredSourceIdentity,
};
use desktop_services::save::{SaveFailure, StructuredWriteError, save_failure_from_structured};
use desktop_services::watch::AutosaveDiskCheck;

use super::services::DiskBeforeSave;
use super::{Shell, ToastTone};

use crate::saving::{Contents, FileEnd, FileJob, Over, beside};
use crate::services::RecoveryStoreHandle;
use crate::{App, Mark};

/// A write whose thread ended without a word.
pub(super) const STOPPED: &str = "The file could not be made.";

type Document = Rc<RefCell<App>>;
/// What the window does once it is free again.
type Then = Box<dyn FnOnce(&mut Shell)>;

/// The saves of a window's documents.
#[derive(Default)]
pub struct Saves {
    running: Vec<(Document, Box<dyn Running>)>,
    /// What waits for the write its document has running.
    waiting: VecDeque<(Document, Then)>,
}

impl Saves {
    pub(super) fn is_empty(&self) -> bool {
        self.running.is_empty()
    }

    fn busy(&self, app: &Document) -> bool {
        self.running.iter().any(|(of, _)| Rc::ptr_eq(of, app))
    }
}

trait Running {
    /// Whether the write is over, once it is if `wait`.
    fn over(&mut self, wait: bool) -> bool;
    fn take_in(self: Box<Self>, shell: &mut Shell);
}

struct Write<T, F> {
    end: Receiver<T>,
    /// What came of it; `None` in it for a thread that died.
    came: Option<Option<T>>,
    then: F,
}

impl<T, F: FnOnce(&mut Shell, Option<T>)> Running for Write<T, F> {
    fn over(&mut self, wait: bool) -> bool {
        if self.came.is_none() {
            self.came = if wait {
                Some(self.end.recv().ok())
            } else {
                match self.end.try_recv() {
                    Ok(end) => Some(Some(end)),
                    Err(TryRecvError::Disconnected) => Some(None),
                    Err(TryRecvError::Empty) => None,
                }
            };
        }
        self.came.is_some()
    }

    fn take_in(self: Box<Self>, shell: &mut Shell) {
        (self.then)(shell, self.came.flatten());
    }
}

/// How writing a document ended.
pub(super) enum Written {
    /// Whether it is in its file.
    Done(bool),
    /// Its file is not there any more: the person says where it goes.
    Elsewhere,
}

/// A recovery copy to make and write.
struct CopyJob {
    id: String,
    name: String,
    contents: Contents,
    source: Option<StoredSourceIdentity>,
    store: RecoveryStoreHandle,
}

impl CopyJob {
    /// Whether the copy is there.
    fn run(mut self) -> bool {
        let Ok(fig_bytes) = self.contents.finish() else {
            return false;
        };
        self.store
            .write(RecoverySnapshotInput {
                id: self.id,
                document_name: self.name,
                fig_bytes,
                source: self.source,
            })
            .is_ok()
    }
}

impl Shell {
    /// Runs `work`, which writes a file of `app`, beside the window, and `then` with what came of
    /// it once the window is free.
    pub(super) fn save_beside<T: Send + 'static>(
        &mut self,
        app: &Document,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Shell, Option<T>) + 'static,
    ) {
        let (send, end) = channel();
        beside(move || {
            let _ = send.send(work());
            let _ = slint::invoke_from_event_loop(super::windows::take_in_saves);
        });
        let write = Write {
            end,
            came: None,
            then,
        };
        self.services_ui
            .saves
            .running
            .push((Rc::clone(app), Box::new(write)));
    }

    /// Whether a file of the document is being written.
    pub fn is_saving(&self, app: &Document) -> bool {
        self.services_ui.saves.busy(app)
    }

    /// Runs `work` once nothing of the document is being written.
    pub(crate) fn when_saved(&mut self, app: &Document, work: impl FnOnce(&mut Shell) + 'static) {
        if self.is_saving(app) {
            let waiting = &mut self.services_ui.saves.waiting;
            waiting.push_back((Rc::clone(app), Box::new(work)));
        } else {
            work(self);
        }
    }

    /// Takes in every write that is over.
    pub(crate) fn take_in_saves(&mut self) {
        while let Some(at) = {
            let running = &mut self.services_ui.saves.running;
            running.iter_mut().position(|(_, write)| write.over(false))
        } {
            self.take_in_save(at);
        }
    }

    fn take_in_save(&mut self, at: usize) {
        let (app, write) = self.services_ui.saves.running.remove(at);
        write.take_in(self);
        while !self.is_saving(&app) {
            let waiting = &mut self.services_ui.saves.waiting;
            let Some(next) = waiting.iter().position(|(of, _)| Rc::ptr_eq(of, &app)) else {
                break;
            };
            if let Some((_, work)) = waiting.remove(next) {
                work(self);
            }
        }
    }

    /// Waits until nothing of the document is being written or waits to be: before it closes, and
    /// before anything reads or writes its file on this thread.
    pub(crate) fn finish_saves_of(&mut self, app: &Document) {
        while let Some(at) = {
            let running = &mut self.services_ui.saves.running;
            running.iter().position(|(of, _)| Rc::ptr_eq(of, app))
        } {
            let _ = self.services_ui.saves.running[at].1.over(true);
            self.take_in_save(at);
        }
    }

    /// [`Shell::finish_saves_of`] of every document of the window.
    pub fn finish_saves(&mut self) {
        while let Some((app, _)) = self.services_ui.saves.running.first() {
            let app = Rc::clone(app);
            self.finish_saves_of(&app);
        }
    }

    /// The latest changes of a document that may close: in its file when autosave keeps it, in its
    /// draft when it has no file.
    pub(super) fn keep_before_close(&mut self, tab_id: &str, app: &Document) {
        self.finish_saves_of(app);
        self.flush_autosave(tab_id, app);
        self.finish_saves_of(app);
        self.persist_draft(app);
        self.finish_saves_of(app);
    }

    /// Writes the document of a tab to `path`, which is its own file when it is saved `in_place`.
    pub(super) fn write_tab(
        &mut self,
        tab_id: &str,
        path: &str,
        in_place: bool,
        then: impl FnOnce(&mut Shell, Written) + 'static,
    ) {
        let Some(app) = self.workspace.borrow().app_of(tab_id) else {
            return then(self, Written::Done(false));
        };
        let (tab_id, path) = (tab_id.to_owned(), path.to_owned());
        if self.is_saving(&app) {
            return self.when_saved(&app, move |shell| {
                shell.write_tab(&tab_id, &path, in_place, then);
            });
        }
        // `persistRecoveryForSave`: the app can end in a save, so a copy of the changes lands first.
        app.borrow_mut().sync_services();
        let keep = app.borrow_mut().services.recovery.persist_now();
        let copy = self.begin_copy(&app, keep);
        let (copied, copy) = copy.unzip();
        // Another program changed the file, and the person has not said which version stays.
        let asked = in_place && app.borrow().services.disk_change.is_pending();
        let begun = {
            let app = &mut *app.borrow_mut();
            app.write_warnings.clear();
            app.begin_file(&path).map(|begun| {
                app.services.note_write_started();
                let last = app.services.last_fingerprint;
                let job = FileJob {
                    path: path.clone(),
                    contents: begun.contents,
                    over: if in_place {
                        Over::Same(last)
                    } else {
                        Over::Any
                    },
                };
                (job, begun.mark, begun.warnings)
            })
        };
        let (job, begun) = match begun {
            Ok((job, mark, warnings)) => (Ok(job), Some((mark, warnings))),
            Err(error) => (Err(error), None),
        };
        let of = Rc::clone(&app);
        self.save_beside(
            &app,
            move || {
                let copied = copy.map(CopyJob::run);
                let file = match job {
                    Ok(_) if asked => FileEnd::Refused(AutosaveDiskCheck::DiskChange),
                    Ok(job) => job.run(),
                    Err(error) => FileEnd::Unmade(error),
                };
                (copied, file)
            },
            move |shell, end| {
                let app = of;
                let (copy, file) =
                    end.unwrap_or_else(|| (Some(false), FileEnd::Unmade(STOPPED.to_owned())));
                let left = match (copied, copy) {
                    (Some(request), Some(ok)) => shell.copy_written(&app, &request, ok),
                    _ => RecoveryEffect::None,
                };
                let written = match (file, begun) {
                    (FileEnd::Written(write), Some((mark, warnings))) => {
                        // Its file keeps the changes now, so the copy owes nothing more.
                        let _ = app.borrow_mut().file_saved(&path, warnings, mark, write);
                        shell.services_ui.saves_waiting.remove(&tab_id);
                        shell.after_save(&app, &path);
                        shell.refresh_workspace();
                        let warnings = std::mem::take(&mut app.borrow_mut().write_warnings);
                        if let Some(told) = super::write_warnings::told(&warnings) {
                            shell.toast(&told, ToastTone::Warning);
                        }
                        return then(shell, Written::Done(true));
                    }
                    (FileEnd::Refused(_), _) => match shell.refused(&tab_id, &app, &path) {
                        Some(written) => written,
                        None => {
                            shell.apply_recovery_effect(&app, left);
                            return shell.write_tab(&tab_id, &path, in_place, then);
                        }
                    },
                    (FileEnd::Failed(error), _) => {
                        app.borrow_mut().services.note_save_failed(&error);
                        shell.save_failed(&error.message);
                        Written::Done(false)
                    }
                    (FileEnd::Unmade(error), _) => {
                        app.borrow_mut().services.note_encode_failed(&error);
                        shell.save_failed(&error);
                        Written::Done(false)
                    }
                    (FileEnd::Written(_), None) => Written::Done(false),
                };
                shell.apply_recovery_effect(&app, left);
                then(shell, written);
            },
        );
    }

    /// Writes the document of a tab to `path` for an agent, which hears from `then` how it ended.
    /// The document is not being written now; its `own` file is written over only as it was last read
    /// or written.
    pub(crate) fn write_for_agent(
        &mut self,
        tab_id: &str,
        app: &Document,
        path: &str,
        own: bool,
        then: impl FnOnce(Result<(), String>) + 'static,
    ) {
        let begun = {
            let app = &mut *app.borrow_mut();
            app.write_warnings.clear();
            app.begin_file(path)
                .inspect(|_| app.services.note_write_started())
        };
        let begun = match begun {
            Ok(begun) => begun,
            Err(error) => {
                app.borrow_mut().services.note_encode_failed(&error);
                return then(Err(error));
            }
        };
        let (mark, warnings) = (begun.mark, begun.warnings);
        let last = app.borrow().services.last_fingerprint;
        let job = FileJob {
            path: path.to_owned(),
            contents: begun.contents,
            over: if own { Over::Same(last) } else { Over::Any },
        };
        let (of, tab_id, path) = (Rc::clone(app), tab_id.to_owned(), path.to_owned());
        self.save_beside(
            app,
            move || job.run(),
            move |shell, end| {
                let end = end.unwrap_or_else(|| FileEnd::Unmade(STOPPED.to_owned()));
                then(match end {
                    FileEnd::Written(write) => {
                        let _ = of.borrow_mut().file_saved(&path, warnings, mark, write);
                        shell.after_save(&of, &path);
                        let mut workspace = shell.workspace.borrow_mut();
                        workspace.sync_tabs();
                        if let Some(tab) = workspace.registry.get_tab_mut(&tab_id) {
                            tab.name = document_name_from_fig_path(&path);
                            tab.path = Some(path);
                            tab.blank = false;
                            // Another agent, or the person, can have changed it meanwhile.
                            tab.dirty = of.borrow().has_unsaved_changes();
                        }
                        drop(workspace);
                        shell.refresh_after_mcp_change();
                        Ok(())
                    }
                    FileEnd::Refused(_) => Err(crate::mcp::ANOTHER_FILE.to_owned()),
                    FileEnd::Unmade(error) => {
                        of.borrow_mut().services.note_encode_failed(&error);
                        Err(error)
                    }
                    FileEnd::Failed(error) => {
                        of.borrow_mut().services.note_save_failed(&error);
                        Err(error.message)
                    }
                });
            },
        );
    }

    /// The file is not the one last read or written: the person says which version stays, or where
    /// the document goes. `None` when it is the same again by now, so the save can go on.
    fn refused(&mut self, tab_id: &str, app: &Document, path: &str) -> Option<Written> {
        Some(match self.disk_before_save(tab_id, app, path) {
            DiskBeforeSave::Same => return None,
            DiskBeforeSave::Changed => {
                let unsaved = app.borrow().has_unsaved_changes();
                if unsaved {
                    self.services_ui.saves_waiting.insert(tab_id.to_owned());
                }
                Written::Done(!unsaved)
            }
            DiskBeforeSave::Elsewhere => Written::Elsewhere,
        })
    }

    /// `reportSaveFailure`: the write error's own message, plus the persistent banner.
    fn save_failed(&mut self, error: &str) {
        crate::diagnostics_events::document_failed(self, error);
        self.refresh_save_failure_banner();
        self.toast(error, ToastTone::Error);
    }

    /// Quietly runs an autosave write for `tab_id` if the disk fingerprint allows it (R14/R15).
    pub(super) fn run_autosave_for(&mut self, tab_id: &str) {
        let Some(app) = self.workspace.borrow().app_of(tab_id) else {
            return;
        };
        let tab_id = tab_id.to_owned();
        let path = app.borrow().path.clone();
        let Some(path) = path else {
            return self.autosaved(&tab_id, &app, SaveOutcome::Skipped);
        };
        let begun = {
            let app = &mut *app.borrow_mut();
            app.begin_file(&path)
                .inspect(|_| app.services.note_write_started())
        };
        let begun = match begun {
            Ok(begun) => begun,
            Err(error) => {
                let mark = app.borrow().mark();
                return self.autosave_ended(&tab_id, &app, mark, &path, FileEnd::Unmade(error));
            }
        };
        let mark = begun.mark;
        let job = FileJob {
            path: path.clone(),
            contents: begun.contents,
            over: Over::SameQuietly(app.borrow().services.last_fingerprint),
        };
        let of = Rc::clone(&app);
        self.save_beside(
            &app,
            move || job.run(),
            move |shell, end| {
                let end = end.unwrap_or_else(|| FileEnd::Unmade(STOPPED.to_owned()));
                shell.autosave_ended(&tab_id, &of, mark, &path, end);
            },
        );
    }

    fn autosave_ended(
        &mut self,
        tab_id: &str,
        app: &Document,
        mark: Mark,
        path: &str,
        end: FileEnd,
    ) {
        let outcome = match end {
            FileEnd::Written(write) => {
                let effect = app.borrow_mut().file_saved(path, Vec::new(), mark, write);
                self.apply_recovery_effect(app, effect);
                SaveOutcome::Saved {
                    latest_version: mark.revision as f64,
                }
            }
            FileEnd::Refused(AutosaveDiskCheck::DiskChange) => {
                self.autosaved(tab_id, app, SaveOutcome::Skipped);
                let outcome = app.borrow_mut().services.look_at_disk();
                if self.follow_disk(tab_id, app, outcome) {
                    self.refresh_workspace();
                }
                return;
            }
            FileEnd::Refused(_) => SaveOutcome::Skipped,
            FileEnd::Unmade(error) => {
                app.borrow_mut().services.note_encode_failed(&error);
                SaveOutcome::Failed(SaveFailure { code: None, error })
            }
            FileEnd::Failed(error) => {
                app.borrow_mut().services.note_save_failed(&error);
                SaveOutcome::Failed(save_failure_from_structured(StructuredWriteError {
                    code: error.code,
                    message: error.message,
                }))
            }
        };
        self.autosaved(tab_id, app, outcome);
        self.refresh_workspace();
    }

    /// Autosave hears how its save ended, and saves again what was asked for meanwhile.
    fn autosaved(&mut self, tab_id: &str, app: &Document, outcome: SaveOutcome) {
        let next = app.borrow_mut().services.autosave_finished(outcome);
        if next.is_some() {
            self.run_autosave_for(tab_id);
        }
    }

    /// The document as it is now for the recovery copy `effect` asks for, if it does.
    fn begin_copy(
        &mut self,
        app: &Document,
        effect: RecoveryEffect,
    ) -> Option<(RecoveryWriteRequest, CopyJob)> {
        let request = match effect {
            RecoveryEffect::None => return None,
            RecoveryEffect::RemoveCopy(copy_id) => {
                // A copy that is being written lands first.
                self.when_saved(app, move |shell| {
                    let _ = shell.workspace.borrow_mut().recovery_store.remove(&copy_id);
                });
                return None;
            }
            effect => effect,
        };
        let begun = app.borrow_mut().begin_copy();
        let request = match request {
            RecoveryEffect::Write(request) => {
                if begun.is_err() {
                    let recovery = &mut app.borrow_mut().services.recovery;
                    let _ = recovery.write_finished(request.version, false);
                }
                Some(request)
            }
            _ => {
                let recovery = &mut app.borrow_mut().services.recovery;
                match recovery.build_finished(begun.is_ok()) {
                    RecoveryEffect::Write(request) => Some(request),
                    _ => None,
                }
            }
        };
        let Ok(contents) = begun else {
            self.recovery_copy_failed(app);
            return None;
        };
        let request = request?;
        let store = self.workspace.borrow().recovery_store.clone();
        let app = app.borrow();
        let job = CopyJob {
            id: app.services.recovery.id().to_owned(),
            name: app.document_name(),
            contents,
            source: request.source.clone(),
            store,
        };
        Some((request, job))
    }

    pub(super) fn apply_recovery_effect(&mut self, app: &Document, effect: RecoveryEffect) {
        let Some((request, job)) = self.begin_copy(app, effect) else {
            return;
        };
        let of = Rc::clone(app);
        self.save_beside(
            app,
            move || job.run(),
            move |shell, ok| {
                let next = shell.copy_written(&of, &request, ok.unwrap_or(false));
                shell.apply_recovery_effect(&of, next);
            },
        );
    }

    /// The recovery copy is written, or not: one that is not is tried again. Returns what the copy
    /// owes now.
    fn copy_written(
        &mut self,
        app: &Document,
        request: &RecoveryWriteRequest,
        ok: bool,
    ) -> RecoveryEffect {
        let next = {
            let services = &mut app.borrow_mut().services;
            if ok {
                services.note_recovery_written();
            }
            if ok && !services.recovery.is_busy() {
                // Copies were turned off while this one was written.
                RecoveryEffect::RemoveCopy(services.recovery.id().to_owned())
            } else {
                services.recovery.write_finished(request.version, ok)
            }
        };
        if !ok {
            self.recovery_copy_failed(app);
        }
        next
    }
}
