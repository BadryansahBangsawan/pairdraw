//! Drafts (`src/app/document/drafts/`, `src/app/tabs/open/draft.ts`): a new design is kept on this
//! computer while it has no file, so it closes without a question and Home can open it again. The
//! decisions are `desktop_services::drafts::DraftMachine`'s; this file runs them.

use std::cell::RefCell;
use std::rc::Rc;

use desktop_services::drafts::{DraftOutcome, DraftRequest, DraftStore, DraftWriteInput};

use super::{Shell, text_or};
use crate::saving::Contents;
use crate::services::new_draft_id;
use crate::{App, Mark};

/// A draft to make and write.
struct DraftJob {
    id: String,
    name: String,
    contents: Result<Contents, String>,
    /// Whether the document has this draft already.
    known: bool,
}

enum DraftEnd {
    Written(String),
    DeletedElsewhere,
    Unmade(String),
    Failed(std::io::Error),
}

impl DraftJob {
    fn run(self, store: &mut dyn DraftStore) -> DraftEnd {
        if self.known && matches!(store.exists(&self.id), Ok(false)) {
            return DraftEnd::DeletedElsewhere;
        }
        let fig_bytes = match self.contents.and_then(Contents::finish) {
            Ok(bytes) => bytes,
            Err(error) => return DraftEnd::Unmade(error),
        };
        match store.write(DraftWriteInput {
            id: self.id,
            name: self.name,
            fig_bytes,
        }) {
            Ok(meta) => DraftEnd::Written(meta.id),
            Err(error) => DraftEnd::Failed(error),
        }
    }
}

impl Shell {
    /// `draftsOn`: there is a place for drafts and preserving unsaved work is on.
    pub(super) fn drafts_on(&self) -> bool {
        let workspace = self.workspace.borrow();
        workspace.drafts.is_some() && workspace.recovery_enabled()
    }

    /// Tells the document's machines whether a draft keeps it now.
    fn arm_draft(&self, app: &mut App) {
        let on = self.drafts_on() && !app.waits_for_file;
        let sourceless = app.path.is_none();
        let services = &mut app.services;
        services.drafts.set_enabled(on);
        services.drafts.set_is_sourceless(sourceless);
        services.drafts.suspend(services.file_lost());
        services
            .recovery
            .set_kept_elsewhere(services.drafts.keeps_changes());
    }

    /// The write the draft's debounce owes. Returns whether a draft was written.
    pub(super) fn tick_draft(&mut self, app: &Rc<RefCell<App>>) -> bool {
        let request = {
            let mut app = app.borrow_mut();
            self.arm_draft(&mut app);
            let clock = app.services.clock_ms;
            app.services.drafts.tick(clock)
        };
        let owed = request.is_some();
        if let Some(request) = request {
            self.write_draft(app, request);
        }
        owed
    }

    /// `persistDraftBeforeClose`: a new design's latest changes go to its draft, so it closes
    /// without asking. One that cannot be written stays unsaved.
    pub(super) fn persist_draft(&mut self, app: &Rc<RefCell<App>>) {
        if self.is_saving(app) {
            let of = Rc::clone(app);
            return self.when_saved(app, move |shell| shell.persist_draft(&of));
        }
        let request = {
            let mut app = app.borrow_mut();
            app.sync_services();
            self.arm_draft(&mut app);
            app.services.drafts.persist_now()
        };
        if let Some(request) = request {
            self.write_draft(app, request);
        }
    }

    /// `closeTab` with `keepCopies`: an agent closes the document without its changes and nobody
    /// is there to answer for them, so its draft or recovery copy is written now and stays.
    /// It is there once nothing of the document is being written.
    pub(crate) fn keep_copies(&mut self, app: &Rc<RefCell<App>>) {
        self.persist_draft(app);
        let of = Rc::clone(app);
        self.when_saved(app, move |shell| {
            let effect = of.borrow_mut().services.recovery.persist_now();
            shell.apply_recovery_effect(&of, effect);
        });
    }

    /// Makes and writes the draft beside the window, from the document as it is now.
    fn write_draft(&mut self, app: &Rc<RefCell<App>>, request: DraftRequest) {
        let Some(store) = self.workspace.borrow().drafts.clone() else {
            return;
        };
        let (contents, name, mark) = {
            let mut app = app.borrow_mut();
            app.sync_services();
            let mark = app.mark();
            (app.begin_copy(), app.document_name(), mark)
        };
        let id = request.draft_id.clone().unwrap_or_else(new_draft_id);
        let write = DraftJob {
            id,
            name,
            contents,
            known: request.draft_id.is_some(),
        };
        let beside = store.borrow().beside();
        let version = request.version.max(mark.revision);
        let draft_of = Rc::clone(app);
        match beside {
            Some(mut files) => self.save_beside(
                app,
                move || write.run(files.as_mut()),
                move |shell, end| shell.draft_written(&draft_of, version, mark, end),
            ),
            None => {
                let end = write.run(store.borrow_mut().as_mut());
                self.draft_written(app, version, mark, Some(end));
            }
        }
    }

    fn draft_written(
        &mut self,
        app: &Rc<RefCell<App>>,
        version: u64,
        mark: Mark,
        end: Option<DraftEnd>,
    ) {
        let (finish, effect) = {
            let mut app = app.borrow_mut();
            let services = &mut app.services;
            let outcome = match end {
                Some(DraftEnd::Written(id)) => {
                    services.note_draft_kept();
                    DraftOutcome::Written { id, version }
                }
                Some(DraftEnd::DeletedElsewhere) => DraftOutcome::DeletedElsewhere,
                Some(DraftEnd::Failed(error)) => {
                    services.note_draft_failed(&error);
                    DraftOutcome::Failed
                }
                Some(DraftEnd::Unmade(error)) => {
                    services.note_encode_failed(&error);
                    DraftOutcome::Failed
                }
                None => {
                    services.note_encode_failed(super::saving::STOPPED);
                    DraftOutcome::Failed
                }
            };
            let finish = services.drafts.finish_write(outcome);
            let effect = finish.mark_saved.map(|_| {
                app.saved = mark;
                let unsaved = app.has_unsaved_changes();
                app.services.recovery.set_has_changes(unsaved);
                app.services.recovery.mark_protected(mark.revision as i64)
            });
            self.arm_draft(&mut app);
            (finish, effect)
        };
        if let Some(effect) = effect {
            self.apply_recovery_effect(app, effect);
        }
        self.remove_draft(finish.remove_created);
        if let Some(next) = finish.next {
            self.write_draft(app, next);
        }
        self.refresh_workspace();
    }

    /// The document was saved to a file of its own: its draft is done.
    pub(super) fn release_draft(&mut self, app: &Rc<RefCell<App>>) {
        let id = {
            let mut app = app.borrow_mut();
            self.arm_draft(&mut app);
            app.services.drafts.release()
        };
        self.remove_draft(id);
    }

    /// The document closes without its changes: a draft it started goes, one it was opened from
    /// keeps what it last held.
    pub(super) fn discard_draft(&mut self, app: &Rc<RefCell<App>>) {
        let id = app.borrow_mut().services.drafts.discard();
        self.remove_draft(id);
    }

    fn remove_draft(&self, id: Option<String>) {
        let store = self.workspace.borrow().drafts.clone();
        if let (Some(id), Some(store)) = (id, store) {
            let _ = store.borrow_mut().remove(&id);
        }
    }

    /// `findDraftTab(id)`.
    pub(super) fn draft_tab(&self, id: &str) -> Option<String> {
        self.workspace
            .borrow()
            .document_tabs()
            .into_iter()
            .find(|(_, _, app)| app.borrow().services.drafts.draft_id() == Some(id))
            .map(|(tab, _, _)| tab)
    }

    /// The bytes and name of a draft.
    pub(super) fn read_draft(&self, id: &str) -> Result<(String, Vec<u8>), String> {
        let store = self.workspace.borrow().drafts.clone();
        let snapshot = match store {
            Some(store) => store
                .borrow_mut()
                .read(id)
                .map_err(|error| error.to_string())?,
            None => None,
        };
        snapshot
            .map(|snapshot| (snapshot.meta.name, snapshot.fig_bytes))
            .ok_or_else(|| {
                text_or(
                    "recovery",
                    "draftUnavailable",
                    "This draft is no longer available.",
                )
            })
    }

    /// `openDraftInTab(id)`: the tab that shows it comes forward, or a new one takes it.
    pub(super) fn open_draft(&mut self, id: &str) -> Result<(), String> {
        if let Some(tab) = self.draft_tab(id) {
            self.select_tab(&tab);
            return Ok(());
        }
        let (name, bytes) = self.read_draft(id)?;
        self.leave_document();
        let tab = self.workspace.borrow_mut().open_bytes(&name, &bytes)?;
        let app = self.workspace.borrow().app_of(&tab);
        if let Some(app) = app {
            let mut app = app.borrow_mut();
            app.services.drafts.adopt(id.to_owned());
            self.arm_draft(&mut app);
        }
        self.after_tab_change();
        Ok(())
    }

    /// `deleteDraftEverywhere(id)`: a tab showing the draft closes with it.
    pub(super) fn delete_draft(&mut self, id: &str) -> Result<(), String> {
        if let Some(tab) = self.draft_tab(id) {
            let app = self.workspace.borrow().app_of(&tab);
            if let Some(app) = &app {
                self.finish_saves_of(app);
            }
            self.workspace.borrow_mut().remove_tab(&tab);
        }
        let store = self.workspace.borrow().drafts.clone();
        if let Some(store) = store {
            store
                .borrow_mut()
                .remove(id)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}
