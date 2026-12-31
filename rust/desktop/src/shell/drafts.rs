//! Drafts (`src/app/document/drafts/`, `src/app/tabs/open/draft.ts`): a new design is kept on this
//! computer while it has no file, so it closes without a question and Home can open it again. The
//! decisions are `desktop_services::drafts::DraftMachine`'s; this file runs them.

use std::cell::RefCell;
use std::rc::Rc;

use desktop_services::drafts::{DraftOutcome, DraftRequest, DraftWriteInput};

use super::{Shell, text_or};
use crate::App;
use crate::services::new_draft_id;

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
    pub(crate) fn keep_copies(&mut self, app: &Rc<RefCell<App>>) {
        self.persist_draft(app);
        let effect = app.borrow_mut().services.recovery.persist_now();
        self.apply_recovery_effect(app, effect);
    }

    fn write_draft(&mut self, app: &Rc<RefCell<App>>, request: DraftRequest) {
        let Some(store) = self.workspace.borrow().drafts.clone() else {
            return;
        };
        let mut owed = Some(request);
        while let Some(request) = owed.take() {
            let gone = request
                .draft_id
                .as_deref()
                .is_some_and(|id| matches!(store.borrow_mut().exists(id), Ok(false)));
            let outcome = if gone {
                DraftOutcome::DeletedElsewhere
            } else {
                let (bytes, name) = {
                    let mut app = app.borrow_mut();
                    (app.export_recovery_fig_bytes(), app.document_name())
                };
                let id = request.draft_id.clone().unwrap_or_else(new_draft_id);
                let written = bytes.map(|fig_bytes| {
                    store.borrow_mut().write(DraftWriteInput {
                        id,
                        name,
                        fig_bytes,
                    })
                });
                let services = &mut app.borrow_mut().services;
                match written {
                    Ok(Ok(meta)) => {
                        services.note_draft_kept();
                        DraftOutcome::Written {
                            id: meta.id,
                            version: request.version,
                        }
                    }
                    Ok(Err(error)) => {
                        services.note_draft_failed(&error);
                        DraftOutcome::Failed
                    }
                    Err(error) => {
                        services.note_encode_failed(&error);
                        DraftOutcome::Failed
                    }
                }
            };
            let (finish, effect) = {
                let mut app = app.borrow_mut();
                let finish = app.services.drafts.finish_write(outcome);
                let effect = finish.mark_saved.map(|_| {
                    app.mark_saved();
                    let revision = app.revision();
                    app.services.recovery.set_has_changes(false);
                    app.services.recovery.mark_protected(revision as i64)
                });
                self.arm_draft(&mut app);
                (finish, effect)
            };
            if let Some(effect) = effect {
                self.apply_recovery_effect(app, effect);
            }
            if let Some(id) = finish.remove_created {
                let _ = store.borrow_mut().remove(&id);
            }
            owed = finish.next;
        }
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
