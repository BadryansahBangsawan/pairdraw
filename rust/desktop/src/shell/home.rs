//! Tabs, Home and the file commands of the shell: `TabBar.vue`, `HomeWorkspace.vue` with the
//! recent files, `openFileDialog`, Save / Save As and the unsaved-changes prompt
//! (`UnsavedChangesDialog.vue`, `requestDocumentClose`).

use std::cell::RefCell;
use std::rc::Rc;

use desktop_services::close::{CloseChoice, CloseResult, confirm_document_close};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::dialogs::Ask;
use super::services::DiskBeforeSave;
use super::{Shell, ToastTone, home_lists, text, text_or};
use crate::workspace::CloseRequest;
use crate::{HomeUi, MainWindow, RecentEntry, TabData};

/// `RECENT_FILES_SORTS` with their `files.sortBy*` labels.
const SORTS: [(&str, &str, &str); 3] = [
    ("last-used", "sortByLastUsed", "Last used"),
    ("name", "sortByName", "Name"),
    ("created", "sortByCreated", "Created"),
];

/// `dates.format(date, 'dateTime')`: `Dec 20, 2026, 6:00 PM` in the local time zone.
pub fn format_date_time(iso: &str) -> String {
    let ms = app_documents::recent::date_time_ms(iso);
    if !ms.is_finite() || ms == 0.0 {
        return String::new();
    }
    let Some(utc) = chrono::DateTime::from_timestamp_millis(ms as i64) else {
        return String::new();
    };
    super::dates::date_time(utc.with_timezone(&chrono::Local), &super::locale())
}

/// The moment `iso` names, on this computer's clock.
pub(super) fn local_time(iso: &str) -> Option<chrono::DateTime<chrono::Local>> {
    let ms = app_documents::recent::date_time_ms(iso);
    (ms.is_finite() && ms != 0.0)
        .then(|| chrono::DateTime::from_timestamp_millis(ms as i64))
        .flatten()
        .map(|utc| utc.with_timezone(&chrono::Local))
}

/// `params()` messages fill their `{name}` slots.
pub(super) fn fill(template: &str, name: &str, value: &str) -> String {
    template.replace(&format!("{{{name}}}"), value)
}

impl Shell {
    /// Writes the tabs, Home and the menus after anything in the workspace changed.
    pub fn refresh_workspace(&mut self) {
        self.workspace.borrow_mut().sync_tabs();
        self.remember_session();
        self.refresh_tabs();
        self.refresh_home();
        self.refresh_menu();
        self.refresh_canvas_ui();
        self.refresh_panes();
        self.refresh_window_title();
        self.refresh_save_failure_banner();
        if self.u6.properties_tab == "code" {
            self.refresh_code_panel();
        }
        if self.u6.export_preview_open {
            self.refresh_export_preview();
        }
        self.follow_play();
        self.refresh_agents();
    }

    /// Another document is about to come to the front (`WorkspaceView.vue` is keyed by tab, so
    /// its controls unmount and commit): what is still being typed, picked or nudged is kept in
    /// this one, a drag is dropped, and the dialogs about it close.
    pub(crate) fn leave_document(&mut self) {
        self.num_flush();
        self.heading_rename_end();
        self.keep_typed();
        self.end_title_edit(true);
        self.drop_replace_fonts();
        self.drop_token_import();
        self.close_library_dialogs();
        if self.panels_state().picker.is_some() {
            self.picker_close();
        }
        let left = self.app().map(|app| app.borrow_mut().leave_document());
        if let Some(Err(error)) = left {
            self.toast(&error, ToastTone::Error);
        }
    }

    /// `leave_document` when this tab is not the one in front already.
    pub(crate) fn leave_document_for(&mut self, tab_id: &str) {
        if self.workspace.borrow().registry.active_tab_id() != tab_id {
            self.leave_document();
        }
    }

    /// A tab came to the front: the canvas shows its editor, or Home shows.
    pub(super) fn after_tab_change(&mut self) {
        // Another tab coming to the front leaves the name as it was.
        self.renaming_tab = None;
        self.close_damaged();
        self.end_home_search();
        self.follow_frame();
        self.workspace.borrow_mut().carry_pane_origins();
        self.refresh_workspace();
        (self.redraw)();
        if let Some(window) = self.window() {
            window.invoke_focus_canvas();
        }
        self.focus_home_search();
    }

    /// The search is over once a document shows, as in `HomeWorkspace.vue`, which is gone then: Home comes back whole.
    fn end_home_search(&mut self) {
        let Some(window) = self.window() else { return };
        if !self.home_searches() || !self.workspace.borrow().registry.shows_document() {
            return;
        }
        self.home_query.clear();
        window.set_home_query(SharedString::default());
        window.global::<HomeUi>().set_searching(false);
        self.home_search_closed();
    }

    /// Whether the search of Home is open or has words.
    pub(super) fn home_searches(&self) -> bool {
        !self.home_query.is_empty()
            || self
                .window()
                .is_some_and(|window| window.global::<HomeUi>().get_searching())
    }

    pub(super) fn refresh_tabs(&self) {
        let Some(window) = self.window() else { return };
        let workspace = self.workspace.borrow();
        let new_file = text_or("files", "newFile", "New file");
        let close = text_or("files", "closeTab", "Close {name}");
        let home = text_or("files", "home", "Home");
        let active = workspace.registry.active_tab_id().to_owned();
        let tabs: Vec<TabData> = workspace
            .registry
            .tabs()
            .iter()
            .map(|tab| {
                let name = if tab.is_new_file() {
                    new_file.clone()
                } else if tab.is_home() {
                    home.clone()
                } else {
                    tab.name.clone()
                };
                TabData {
                    id: tab.id.as_str().into(),
                    name: name.as_str().into(),
                    home: tab.is_home(),
                    new_file: tab.is_new_file(),
                    active: tab.id == active,
                    dirty: tab.is_document() && tab.dirty,
                    preparing: workspace.is_loading(&tab.id),
                    editing: tab.id == active
                        && self.renaming_tab.as_deref() == Some(tab.id.as_str()),
                    close_label: fill(&close, "name", &name).into(),
                }
            })
            .collect();
        self.apply_motion(&window);
        super::panels::sync_rows(window.get_tabs(), tabs, |tabs| window.set_tabs(tabs));
        window.set_show_home(!workspace.registry.shows_document());
        drop(workspace);
        self.refresh_states();
    }

    fn rename_tab_started(&mut self, tab_id: &str) {
        self.renaming_tab = Some(tab_id.to_owned());
        self.refresh_tabs();
    }

    /// `renameDocument(name)`: a trimmed, changed name. A file keeps its own name on disk; a kept
    /// draft is written again under the new one.
    fn rename_tab(&mut self, tab_id: &str, name: &str) {
        if self.renaming_tab.as_deref() != Some(tab_id) {
            return;
        }
        self.renaming_tab = None;
        let name = name.trim();
        let app = self.workspace.borrow().app_of(tab_id);
        if let Some(app) = app {
            let mut app = app.borrow_mut();
            if !name.is_empty() && app.document_name() != name {
                app.name = Some(name.to_owned());
                if app.path.is_none() && app.services.drafts.keeps_changes() {
                    app.mark_changed();
                }
            }
        }
        self.refresh_workspace();
        self.focus_canvas();
    }

    fn rename_tab_cancelled(&mut self) {
        self.renaming_tab = None;
        self.refresh_tabs();
        self.focus_canvas();
    }

    /// Home's recent files, sorted and filtered (`filteredRecentFiles`, `sortRecentDocuments`).
    pub(super) fn refresh_home(&mut self) {
        let Some(window) = self.window() else { return };
        let workspace = self.workspace.borrow();
        let locale = workspace.preferences.locale.clone();
        let documents = workspace.recent_documents();
        let sort = workspace.recent_sort();
        let grid = workspace.home_view() == "grid";
        let in_sight = !workspace.registry.shows_document();
        drop(workspace);
        let query = app_documents::recent::locale_lowercase(self.home_query.trim(), &locale);
        // While the search looks inside the files, all of them stay listed.
        let query = if self.home_places.scope == super::home_place::FILES {
            query
        } else {
            String::new()
        };
        let no_match = |none: bool| {
            if none && !query.is_empty() {
                fill(
                    &text_or("files", "noMatchingFiles", "No files match “{query}”."),
                    "query",
                    self.home_query.trim(),
                )
            } else {
                String::new()
            }
        };
        let no_match = [no_match(false), no_match(true)];
        if self.home_place() != 0 {
            let (mut entries, any) = self.home_section_entries(&query, grid);
            self.home_ids = entries.iter().map(|entry| entry.id.to_string()).collect();
            self.refresh_home_section();
            for entry in &mut entries {
                entry.selected = self.home_entry_selected(&entry.id);
            }
            // Without any entry the search says so too, as the TypeScript sections do.
            window.set_home_no_match(no_match[usize::from(entries.is_empty())].as_str().into());
            // Behind a document nobody sees the files: an edit does not lay them out again.
            if in_sight && self.home_place() == home_lists::DRAFTS {
                let listed = self.listed_drafts(&entries);
                self.place_home_files(listed, true, grid);
            } else if in_sight {
                self.refresh_home_systems(&query, &entries);
            }
            window.set_home_entries(home_lists::entries_model(entries));
            window.set_home_has_files(any);
            window.set_home_grid(grid);
            window.set_home_open_error(self.home_open_error.as_str().into());
            return;
        }
        let matching = app_documents::matching_recent_files(&documents, &query, &locale);
        let sorted = app_documents::sort_recent_documents(&matching, &sort, &locale);
        let actions = text_or("files", "documentActions", "Actions for {name}");
        if grid {
            let files: Vec<(String, String)> = sorted
                .iter()
                .filter_map(|document| {
                    Some((
                        document.path()?.to_owned(),
                        document.updated_at().to_owned(),
                    ))
                })
                .collect();
            self.load_recent_thumbnails(&files);
        }
        let preview = |document: &app_documents::RecentDocument| {
            self.recent_thumbnail(document.path()?, document.updated_at())
        };
        let mut entries: Vec<RecentEntry> = sorted
            .iter()
            .map(|document| RecentEntry {
                has_preview: preview(document).is_some(),
                preview: preview(document).unwrap_or_default(),
                id: document.id().into(),
                name: document.name().into(),
                date: format_date_time(if sort == "created" {
                    document.created_at()
                } else {
                    document.updated_at()
                })
                .into(),
                path: document.path().unwrap_or_default().into(),
                actions_label: fill(&actions, "name", document.name()).into(),
                label: document.name().into(),
                ..RecentEntry::default()
            })
            .collect();
        self.home_ids = sorted
            .iter()
            .map(|document| document.id().to_owned())
            .collect();
        self.refresh_home_section();
        for entry in &mut entries {
            entry.selected = self.home_entry_selected(&entry.id);
        }
        let sort_at = SORTS.iter().position(|(id, _, _)| *id == sort).unwrap_or(0);
        let sort_labels: Vec<SharedString> = SORTS
            .iter()
            .map(|(_, key, fallback)| text_or("files", key, fallback).into())
            .collect();
        let sort_label = sort_labels[sort_at].to_string();
        let none = !documents.is_empty() && sorted.is_empty();
        let no_match = no_match[usize::from(none)].as_str();
        window.set_home_entries(home_lists::entries_model(entries));
        window.set_home_has_files(!documents.is_empty());
        window.set_home_grid(grid);
        window.set_home_sort_label(sort_label.as_str().into());
        window.set_home_sort_button_label(
            fill(
                &text_or("files", "sortFiles", "Sort by {order}"),
                "order",
                &sort_label,
            )
            .into(),
        );
        window.set_home_sort_options(ModelRc::new(VecModel::from(sort_labels)));
        window.set_home_sort_selected(sort_at as i32);
        window.set_home_no_match(no_match.into());
        if !in_sight {
            window.set_home_open_error(self.home_open_error.as_str().into());
            return;
        }
        let by_time = sort != "name";
        let pinned = self.pinned_files();
        let everything = app_documents::sort_recent_documents(&documents, &sort, &locale);
        let listed = everything
            .iter()
            .map(|document| {
                let used = if sort == "created" {
                    document.created_at()
                } else {
                    document.updated_at()
                };
                super::home_place::Listed {
                    id: document.id().to_owned(),
                    name: document.name().to_owned(),
                    label: document.name().to_owned(),
                    date: format_date_time(used),
                    actions_label: fill(&actions, "name", document.name()),
                    used: by_time.then(|| local_time(used)).flatten(),
                    key: document
                        .path()
                        .map(|path| (path.to_owned(), document.updated_at().to_owned())),
                    preview: document
                        .path()
                        .and_then(|path| self.recent_thumbnail(path, document.updated_at())),
                    matches: self.home_ids.iter().any(|id| id == document.id()),
                    pinned: pinned.iter().any(|id| id == document.id()),
                }
            })
            .collect();
        self.place_home_files(listed, false, grid);
        if documents.is_empty() {
            self.refresh_home_samples(&window.global::<crate::HomeUi>());
        }
        window.set_home_open_error(self.home_open_error.as_str().into());
    }

    pub fn home_query_edited(&mut self, query: &str) {
        self.home_query = query.to_owned();
        self.home_places.found = 0;
        self.home_places.searching = !query.is_empty();
        self.refresh_home();
    }

    pub fn home_sort_chosen(&mut self, index: usize) {
        if let Some((sort, _, _)) = SORTS.get(index) {
            self.workspace.borrow_mut().set_recent_sort(sort);
            self.refresh_home();
        }
    }

    pub fn home_view_chosen(&mut self, grid: bool) {
        self.workspace
            .borrow_mut()
            .set_home_view(if grid { "grid" } else { "list" });
        self.home_places.tiles = Some(!grid);
        self.refresh_home();
    }

    /// The recent entries Home lists, in order (for tests).
    pub fn home_entry_ids(&self) -> Vec<String> {
        self.home_ids.clone()
    }

    // -- tabs ---------------------------------------------------------------------------------

    pub fn select_tab(&mut self, tab_id: &str) {
        self.leave_document_for(tab_id);
        if self.workspace.borrow_mut().switch_tab(tab_id) {
            self.after_tab_change();
        }
    }

    pub fn new_tab(&mut self) {
        self.dispatch("new-tab");
    }

    /// `createDocumentTab('design')`.
    pub(super) fn new_design(&mut self) {
        self.leave_document();
        let created = self.workspace.borrow_mut().new_design();
        match created {
            Ok(_) => self.after_tab_change(),
            Err(error) => self.toast(&error, ToastTone::Error),
        }
    }

    /// `openFileDialog`: the native picker, then the file in a tab.
    pub(super) fn open_file_dialog(&mut self) {
        self.ask_path(Ask::Document, |shell, path| shell.open_path(&path));
    }

    /// Opens `path` in a tab (`openFileInNewTab`); a failure leaves the tab in front and shows
    /// the error as a toast.
    pub fn open_path(&mut self, path: &str) {
        self.close_damaged();
        if let Err(error) = self.try_open_path(path, None)
            && !self.explain_unopened(path)
        {
            self.toast(&error, ToastTone::Error);
        }
    }

    /// What a launch shows: the file it names, opened as Home opens one (its recovered changes are
    /// offered, and a file that does not open is explained in the window), and the changes of
    /// documents that have no file (`RecoveryDialog.vue` looks at every start).
    pub fn open_at_start(&mut self, file: Option<&str>) {
        self.check_startup_recovery();
        if let Some(path) = file {
            self.open_path(path);
        }
    }

    /// `recent` is the entry on Home the file was opened from.
    pub(super) fn try_open_path(&mut self, path: &str, recent: Option<&str>) -> Result<(), String> {
        // `openFileInNewTab`: a file a tab of this window shows is not read again.
        let shown = super::windows::document_tab(&self.workspace.borrow(), path);
        if let Some(tab) = shown {
            self.select_tab(&tab);
            return Ok(());
        }
        // `focusDocumentWindow`: a file another window shows is brought forward there.
        if let Some((window, tab)) =
            super::windows::other_document_window(self.window_label(), path)
        {
            if let Ok(mut shell) = window.shell.try_borrow_mut() {
                shell.select_tab(&tab);
            }
            super::windows::bring_forward(&window);
            return Ok(());
        }
        self.leave_document();
        crate::diagnostics_events::begin_preparation("document-open");
        if self.opens_slowly(path) {
            return self.open_behind_loading(path, recent);
        }
        let opened = self.workspace.borrow_mut().open_path(path);
        match opened {
            Ok(tab) => {
                crate::diagnostics_events::document_open_completed(self);
                self.after_tab_change();
                self.offer_recovered(&tab, path);
                Ok(())
            }
            Err(error) => {
                crate::diagnostics_events::document_open_failed(self, &error);
                self.refresh_workspace();
                Err(error)
            }
        }
    }

    /// A recent file was clicked (`openRecentDocument` in `openEach`): a file that cannot be
    /// opened leaves the list, and Home says why above it (`openError`, `role="alert"`).
    pub fn open_recent(&mut self, id: &str) {
        self.home_open_error.clear();
        if let Err(error) = self.open_recent_entry(id) {
            self.home_open_error = error;
            self.refresh_home();
        }
    }

    pub(super) fn open_recent_entry(&mut self, id: &str) -> Result<(), String> {
        let Some((_, path)) = self.recent_path(id) else {
            return Ok(());
        };
        self.try_open_path(&path, Some(id)).inspect_err(|_| {
            self.workspace.borrow_mut().forget_recent(&[id.to_owned()]);
        })
    }

    /// The name and file of a recent entry.
    pub(super) fn recent_path(&self, id: &str) -> Option<(String, String)> {
        let documents = self.workspace.borrow().recent_documents();
        let document = documents.iter().find(|document| document.id() == id)?;
        Some((document.name().to_owned(), document.path()?.to_owned()))
    }

    /// The entry menu's action `index` (`Remove from Recents`).
    pub fn recent_action(&mut self, id: &str, index: usize) {
        if index == 0 {
            self.workspace.borrow_mut().forget_recent(&[id.to_owned()]);
            self.refresh_home();
        }
    }

    /// `closeTab(id)`: asks first when the document has unsaved changes.
    pub fn close_tab(&mut self, tab_id: &str) {
        self.leave_document();
        // A drag in progress is not saved half done.
        self.canvas_blur();
        let app = self.workspace.borrow().app_of(tab_id);
        if let Some(app) = app {
            self.settle(&app);
            self.notice_missing_file(tab_id, &app);
            self.flush_autosave(tab_id, &app);
            self.persist_draft(&app);
        }
        let request = self.workspace.borrow_mut().request_close(tab_id);
        match request {
            CloseRequest::Done => self.after_tab_change(),
            CloseRequest::Ask { tab_id, name } => {
                // The prompt is about the tab, so it comes to the front first (as `closeTab`
                // keeps it there when the save fails).
                self.workspace.borrow_mut().switch_tab(&tab_id);
                self.after_tab_change();
                self.pending_close = Some(tab_id);
                self.show_unsaved_single(&name);
            }
        }
    }

    /// Whether the unsaved-changes prompt is showing (for tests).
    pub fn unsaved_prompt_open(&self) -> bool {
        self.pending_close.is_some()
    }

    /// The prompt's answer: 0 Save, 1 Don't Save, 2 Cancel (`confirmDocumentClose`).
    pub fn unsaved_answer(&mut self, choice: i32) {
        if self.handle_quit_unsaved_answer(choice) {
            return;
        }
        let Some(tab_id) = self.pending_close.take() else {
            return;
        };
        if let Some(window) = self.window() {
            window.set_unsaved_open(false);
            window.invoke_focus_canvas();
        }
        let choice = match choice {
            0 => CloseChoice::Save,
            1 => CloseChoice::Discard,
            _ => CloseChoice::Cancel,
        };
        self.settle_close(tab_id, choice, |shell, tab_id, result| {
            let app = shell.workspace.borrow().app_of(&tab_id);
            if result == CloseResult::Discard
                && let Some(app) = &app
            {
                let copy = app.borrow().services.recovery.id().to_owned();
                let _ = shell.workspace.borrow_mut().recovery_store.remove(&copy);
                shell.discard_draft(app);
            }
            if result != CloseResult::Cancel {
                shell.workspace.borrow_mut().remove_tab(&tab_id);
            }
            shell.after_tab_change();
        });
    }

    /// Does what the person chose for a document that closes, and says whether it may close: a save that asks where
    /// the document goes says so once that is answered.
    pub(super) fn settle_close(
        &mut self,
        tab_id: String,
        choice: CloseChoice,
        then: impl FnOnce(&mut Shell, String, CloseResult) + 'static,
    ) {
        let unsaved = |shell: &Shell, tab_id: &str| {
            let app = shell.workspace.borrow().app_of(tab_id);
            app.is_some_and(|app| app.borrow().has_unsaved_changes())
        };
        if choice != CloseChoice::Save || !unsaved(self, &tab_id) {
            let result = confirm_document_close(|| unsaved(self, &tab_id), || choice, || false);
            return then(self, tab_id, result);
        }
        self.save_tab_then(&tab_id.clone(), false, move |shell, saved| {
            let result = if saved && !unsaved(shell, &tab_id) {
                CloseResult::Saved
            } else {
                CloseResult::Cancel
            };
            then(shell, tab_id, result);
        });
    }

    /// `afterSave`: the draft, the document's own copy and any older backup of the file hold
    /// nothing the file lacks now.
    pub(crate) fn after_save(&mut self, app: &Rc<RefCell<crate::App>>, path: &str) {
        self.release_draft(app);
        let own = app.borrow().services.recovery.id().to_owned();
        let mut workspace = self.workspace.borrow_mut();
        let _ = workspace.recovery_store.remove(&own);
        workspace
            .recovery_store
            .remove_file_backups(&crate::services::source_identity_for_path(path));
        workspace.remember_recent(path);
    }

    /// An agent opens `path`: the tab that shows the file comes forward, in this window or in
    /// another, and only a file nobody has open is read. Returns the tab, or the target in the
    /// other window.
    pub(crate) fn open_for_agent(
        &mut self,
        path: &str,
        session: Option<&str>,
    ) -> Result<Result<String, serde_json::Value>, String> {
        let shown = super::windows::document_tab(&self.workspace.borrow(), path);
        if let Some(tab) = shown {
            self.leave_document_for(&tab);
            self.workspace.borrow_mut().switch_tab(&tab);
            return Ok(Ok(tab));
        }
        if let Some((window, tab)) =
            super::windows::other_document_window(self.window_label(), path)
        {
            let target = {
                let mut shell = window
                    .shell
                    .try_borrow_mut()
                    .map_err(|error| error.to_string())?;
                shell.select_tab(&tab);
                let mut bridge = std::mem::take(&mut shell.services_ui.mcp.bridge);
                let target = bridge.shown_here(&shell, &tab, session);
                shell.services_ui.mcp.bridge = bridge;
                target
            };
            super::windows::bring_forward(&window);
            return Ok(Err(target));
        }
        self.leave_document();
        let tab = self.workspace.borrow_mut().open_path(path)?;
        self.offer_recovered(&tab, path);
        Ok(Ok(tab))
    }

    /// Save (`MOD+S`) or Save As: a `.fig` file in place, otherwise the save dialog; the file
    /// goes first in the recent list.
    pub(super) fn save_tab(&mut self, tab_id: &str, choose: bool) {
        self.save_tab_then(tab_id, choose, |_, _| {});
    }

    /// [`Shell::save_tab`], then `then` with whether the document was written.
    pub(super) fn save_tab_then(
        &mut self,
        tab_id: &str,
        choose: bool,
        then: impl FnOnce(&mut Shell, bool) + 'static,
    ) {
        let Some(app) = self.workspace.borrow().app_of(tab_id) else {
            return then(self, false);
        };
        let current = app.borrow().path.clone();
        let in_place = current
            .as_deref()
            .filter(|path| !choose && crate::services::can_save_in_place(path));
        if let Some(path) = in_place {
            return match self.write_tab(tab_id, path, true) {
                Written::Done(saved) => then(self, saved),
                Written::Elsewhere => self.save_tab_then(tab_id, false, then),
            };
        }
        let name = self
            .workspace
            .borrow()
            .registry
            .get_tab(tab_id)
            .map_or_else(|| "Untitled".to_owned(), |tab| tab.name.clone());
        // `saveFileName(name, kind, format)`: a save keeps the format the document has.
        let file_name = if current
            .as_deref()
            .is_some_and(|path| path.to_ascii_lowercase().ends_with(".pen"))
        {
            format!("{name}.pen")
        } else {
            let kind = app.borrow().editor.view.document_kind;
            app_documents::files::document_file_name(&name, kind)
        };
        // The document's own folder, spelled as the system's dialogs take it.
        let folder = current
            .as_deref()
            .and_then(|path| std::path::absolute(path).ok())
            .and_then(|path| path.parent().map(std::path::Path::to_path_buf));
        let tab_id = tab_id.to_owned();
        self.ask_dialog(
            Ask::SaveDocument(file_name, folder),
            move |shell, answer| {
                let saved = answer.first().is_some_and(|path| {
                    matches!(shell.write_tab(&tab_id, path, false), Written::Done(true))
                });
                then(shell, saved);
            },
        );
    }

    /// Writes the document of a tab to `path`, which is its own file when it is saved `in_place`.
    fn write_tab(&mut self, tab_id: &str, path: &str, in_place: bool) -> Written {
        let Some(app) = self.workspace.borrow().app_of(tab_id) else {
            return Written::Done(false);
        };
        // `persistRecoveryForSave`: the app can end in a save, so a copy of the changes lands first.
        app.borrow_mut().sync_services();
        let keep = app.borrow_mut().services.recovery.persist_now();
        self.apply_recovery_effect(&app, keep);
        let built = app.borrow_mut().build_file(path);
        if built.is_ok() && in_place {
            match self.disk_before_save(tab_id, &app, path) {
                DiskBeforeSave::Same => {}
                DiskBeforeSave::Changed => {
                    let unsaved = app.borrow().has_unsaved_changes();
                    if unsaved {
                        self.services_ui.saves_waiting.insert(tab_id.to_owned());
                    }
                    return Written::Done(!unsaved);
                }
                DiskBeforeSave::Elsewhere => return Written::Elsewhere,
            }
        }
        let saved = built.and_then(|file| app.borrow_mut().write_file(path, file));
        Written::Done(match saved {
            Ok(()) => {
                self.services_ui.saves_waiting.remove(tab_id);
                self.after_save(&app, path);
                self.refresh_workspace();
                let warnings = std::mem::take(&mut app.borrow_mut().write_warnings);
                if let Some(told) = super::write_warnings::told(&warnings) {
                    self.toast(&told, ToastTone::Warning);
                }
                true
            }
            Err(error) => {
                // `reportSaveFailure`: the write error's own message, plus the persistent banner.
                crate::diagnostics_events::document_failed(self, &error);
                self.refresh_save_failure_banner();
                self.toast(&error, ToastTone::Error);
                false
            }
        })
    }
}

/// How writing a document ended.
enum Written {
    /// Whether it is in its file.
    Done(bool),
    /// Its file is not there any more: the person says where it goes.
    Elsewhere,
}

/// Sets Home's, the tab bar's and the prompt's fixed labels from the string catalog.
pub(super) fn apply_home_labels(window: &crate::MainWindow) {
    let tabs = window.global::<crate::TabsUi>();
    tabs.set_preparing_label(text_or("files", "preparingDocument", "Preparing document").into());
    tabs.set_name_label(text_or("menu", "documentName", "Document name").into());
    window.set_new_file_label(text_or("files", "newFile", "New file").into());
    window.set_home_label(text_or("files", "home", "Home").into());
    window.set_unsaved_label(text_or("files", "unsavedChanges", "Unsaved changes").into());
    window.set_tabs_label(SharedString::default());
    window.set_home_places_label(text_or("cloud", "homeLocations", "Locations").into());
    window.set_home_recent_label(
        text("cloud", "homeRecent")
            .unwrap_or_else(|| "Recent".to_owned())
            .into(),
    );
    window.set_home_drafts_label(text_or("recovery", "drafts", "Drafts").into());
    window
        .set_home_design_systems_label(text_or("files", "designSystems", "Design systems").into());
    window.set_home_title(text_or("files", "recentFiles", "Recent files").into());
    window.set_home_description(
        text_or(
            "files",
            "recentFilesDescription",
            "Continue working on a design or start a new one.",
        )
        .into(),
    );
    window.set_home_search_placeholder(
        text_or(
            "files",
            "searchRecentAndStorageFiles",
            "Search recent and storage files…",
        )
        .into(),
    );
    window.set_home_search_label(text_or("files", "searchFiles", "Search files…").into());
    window.set_home_grid_label(text_or("panels", "gridView", "Grid view").into());
    window.set_home_list_label(text_or("panels", "listView", "List view").into());
    window.set_home_open_label(text_or("menu", "open", "Open…").into());
    window.set_home_design_label(text_or("files", "createDesign", "Design").into());
    window.set_home_empty_title(text_or("files", "noRecentFiles", "No recent files yet").into());
    window.set_home_empty_description(
        text_or(
            "files",
            "noRecentFilesDescription",
            "Files you open in the desktop app will appear here.",
        )
        .into(),
    );
    home_lists::apply_labels(window);
    super::states::apply_labels(window);
}

pub(super) fn install(window: &MainWindow, shell: &std::rc::Rc<std::cell::RefCell<Shell>>) {
    let weak = std::rc::Rc::downgrade(shell);
    let with = move |run: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            run(&mut shell);
        }
    };
    let ui = window.global::<crate::TabsUi>();
    {
        let with = with.clone();
        ui.on_rename_started(move |id| with(&|s| s.rename_tab_started(&id)));
    }
    {
        let with = with.clone();
        ui.on_renamed(move |id, name| with(&|s| s.rename_tab(&id, &name)));
    }
    ui.on_rename_cancelled(move || with(&|s| s.rename_tab_cancelled()));
}
