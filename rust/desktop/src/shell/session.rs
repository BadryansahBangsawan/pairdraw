//! The files that were open, and the page each showed, come back with the next start (`src/app/tabs/session.ts`,
//! `src/app/tabs/open/session.ts`). Only the main window keeps them, and only files: a design without one is a draft
//! on Home.

use std::path::Path;
use std::rc::Rc;

use app_documents::session::{SESSION_STORAGE_KEY, SavedSession, SessionTab, read_stored_session};

use super::home::fill;
use super::states::{LOADING_FRAMES, after_a_picture};
use super::{Shell, ToastTone, text_or, windows};

#[derive(Default)]
pub(super) struct Session {
    /// Whether what is open is written down: not before every file of the last session had its turn, nor once the
    /// window let go of it.
    kept: bool,
    restoring: Option<Restoring>,
}

/// The files of the last session on their way back, one after another so that the window goes on drawing.
struct Restoring {
    saved: SavedSession,
    next: usize,
    /// The tab of a large file that waits to be read.
    loading: Option<String>,
    /// The tab this brought to the front last.
    front: Option<String>,
    /// What could not be opened now and is tried again with the next start.
    preserved: Vec<SessionTab>,
    failed: Vec<String>,
}

/// A file deleted from a folder that is there is gone; one on a drive that is not there may come back.
fn may_come_back(path: &Path) -> bool {
    !path.parent().is_some_and(Path::exists) || path.exists()
}

impl Shell {
    /// Opens what the last session had open, once the window has drawn, and keeps what is open from here on.
    pub fn restore_session(&mut self) {
        if self.window_label() != windows::MAIN_WINDOW_LABEL {
            return;
        }
        self.session.kept = false;
        self.start_on_newest_draft();
        let saved = self.workspace.borrow().stored(SESSION_STORAGE_KEY);
        match saved.as_deref().and_then(read_stored_session) {
            Some(saved) if !saved.tabs.is_empty() => {
                self.session.restoring = Some(Restoring {
                    saved,
                    next: 0,
                    loading: None,
                    front: None,
                    preserved: Vec::new(),
                    failed: Vec::new(),
                });
                self.restore_soon();
            }
            _ => {
                self.session.kept = true;
                self.remember_session();
            }
        }
    }

    /// Writes down what is open. The stored list stays as it is while its files are still being opened.
    pub(super) fn remember_session(&mut self) {
        if !self.session.kept {
            return;
        }
        let mut workspace = self.workspace.borrow_mut();
        let session = workspace.registry.persist_session_now().to_json();
        let session = session.to_string();
        if workspace.stored(SESSION_STORAGE_KEY).as_ref() != Some(&session) {
            workspace.store(SESSION_STORAGE_KEY, &session);
        }
    }

    /// The window goes and its documents with it: they are what the next start opens.
    pub(super) fn leave_session(&mut self) {
        self.workspace.borrow_mut().sync_tabs();
        self.remember_session();
        self.session.kept = false;
        self.session.restoring = None;
    }

    fn restore_soon(&self) {
        let shell = self.self_ref.clone();
        after_a_picture(Rc::clone(&self.drawn), LOADING_FRAMES, move || {
            if let Some(shell) = shell.upgrade() {
                shell.borrow_mut().restore_next();
            }
        });
    }

    fn restore_next(&mut self) {
        let Some(mut restoring) = self.session.restoring.take() else {
            return;
        };
        let Some(entry) = restoring.saved.tabs.get(restoring.next).cloned() else {
            return self.finish_restore(restoring);
        };
        let waited = restoring.loading.is_some();
        if let Some(tab) = &restoring.loading
            && !self.workspace.borrow_mut().is_read(tab)
        {
            self.session.restoring = Some(restoring);
            return self.restore_soon();
        }
        let opened = match restoring.loading.take() {
            Some(tab) => {
                let read = self
                    .workspace
                    .borrow_mut()
                    .finish_loading(&tab, &entry.path);
                // The tab may have been closed meanwhile.
                read.map(|read| read.map(|()| tab))
            }
            None => {
                let begun = self.begin_restore(&mut restoring, &entry.path);
                if restoring.loading.is_some() {
                    self.session.restoring = Some(restoring);
                    return self.restore_soon();
                }
                begun
            }
        };
        match opened {
            Some(Ok(tab)) => {
                self.show_restored_page(&tab, entry.page_id.as_deref());
                self.after_restored(&mut restoring, Some(&tab));
                self.offer_recovered(&tab, &entry.path);
            }
            Some(Err(error)) => {
                eprintln!("[Session] Could not reopen {}: {error}", entry.path);
                if entry.notified != Some(true) {
                    restoring
                        .failed
                        .push(app_documents::recent::file_name(&entry.path).to_owned());
                }
                if may_come_back(Path::new(&entry.path)) {
                    restoring.preserved.push(SessionTab {
                        notified: Some(true),
                        ..entry
                    });
                }
                // The tab of a large one is gone again, and may have been in front.
                if waited {
                    self.after_restored(&mut restoring, None);
                }
            }
            None => {}
        }
        restoring.next += 1;
        self.session.restoring = Some(restoring);
        self.restore_soon();
    }

    /// Opens the file, or its tab when it is large. `None` when another window shows it.
    fn begin_restore(
        &mut self,
        restoring: &mut Restoring,
        path: &str,
    ) -> Option<Result<String, String>> {
        let shown = windows::document_tab(&self.workspace.borrow(), path);
        if let Some(tab) = shown {
            return Some(Ok(tab));
        }
        if windows::other_document_window(self.window_label(), path).is_some() {
            return None;
        }
        let before = self.workspace.borrow().registry.active_tab_id().to_owned();
        let follows = self.follows_restore(restoring);
        if follows {
            self.leave_document();
        }
        let slowly = self.opens_slowly(path);
        let opened = if slowly {
            self.workspace.borrow_mut().begin_loading(path)
        } else {
            self.workspace.borrow_mut().reopen_path(path)
        };
        if let Ok(tab) = &opened {
            if follows {
                restoring.front = Some(tab.clone());
            } else {
                self.workspace.borrow_mut().switch_tab(&before);
            }
            if slowly {
                restoring.loading = Some(tab.clone());
                self.after_restored(restoring, Some(tab));
            }
        }
        Some(opened)
    }

    /// Whether the files still come to the front: not over a file the start named, its explanation, nor over what the
    /// person turned to.
    fn follows_restore(&self, restoring: &Restoring) -> bool {
        if self.troubles.explaining() {
            return false;
        }
        let workspace = self.workspace.borrow();
        let front = workspace.registry.active_tab_id();
        restoring.front.as_deref() == Some(front)
            || !workspace.registry.shows_document() && !self.home_searches()
    }

    fn show_restored_page(&self, tab: &str, page: Option<&str>) {
        let Some(app) = self.workspace.borrow().app_of(tab) else {
            return;
        };
        let mut app = app.borrow_mut();
        let Some(page) = page.map(super::u4::js_str).filter(|page| {
            *page != app.page_id
                && app
                    .page_refs()
                    .iter()
                    .any(|known| known.id == page.spelled())
        }) else {
            return;
        };
        if let Err(error) = app.switch_page(&page) {
            eprintln!("[Session] Could not show the page of the last session: {error}");
        }
    }

    /// The window follows only when what it shows has changed.
    fn after_restored(&mut self, restoring: &mut Restoring, tab: Option<&str>) {
        let front = self.workspace.borrow().registry.active_tab_id().to_owned();
        if tab.is_none_or(|tab| tab == front) {
            self.after_tab_change();
        } else {
            self.refresh_workspace();
        }
        if tab.is_none() && restoring.front.is_some() {
            restoring.front = Some(front);
        }
    }

    fn finish_restore(&mut self, restoring: Restoring) {
        let follows = self.follows_restore(&restoring);
        let Restoring {
            saved,
            preserved,
            failed,
            ..
        } = restoring;
        if let Some(active) = saved.tabs.get(saved.active_index).filter(|_| follows) {
            let tab = windows::document_tab(&self.workspace.borrow(), &active.path);
            if let Some(tab) = tab {
                self.select_tab(&tab);
            }
        }
        self.workspace
            .borrow_mut()
            .registry
            .with_session_restore(|| preserved);
        self.session.kept = true;
        self.remember_session();
        if !failed.is_empty() {
            let text = text_or(
                "notifications",
                "sessionRestoreFailed",
                "Couldn’t reopen {names} from your last session.",
            );
            self.toast(
                &fill(&text, "names", &failed.join(", ")),
                ToastTone::Warning,
            );
        }
        // The question about kept work has the keys again.
        if self.recovery_dialog_open()
            && let Some(window) = self.window()
        {
            window.invoke_focus_recovery();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::may_come_back;

    #[test]
    fn a_deleted_file_is_forgotten_and_one_on_a_missing_drive_is_not() {
        let folder = std::env::temp_dir();
        assert!(!may_come_back(&folder.join("pairdraw-no-such-file.fig")));
        assert!(may_come_back(
            &folder.join("no-such-drive").join("Menu.fig")
        ));
    }
}
