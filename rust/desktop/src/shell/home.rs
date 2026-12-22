//! Tabs, Home and the file commands of the shell: `TabBar.vue`, `HomeWorkspace.vue` with the
//! recent files, `openFileDialog`, Save / Save As and the unsaved-changes prompt
//! (`UnsavedChangesDialog.vue`, `requestDocumentClose`).

use slint::{ModelRc, SharedString, VecModel};

use super::{Shell, ToastTone, text, text_or};
use crate::workspace::CloseRequest;
use crate::{RecentEntry, TabData};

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
    utc.with_timezone(&chrono::Local)
        .format("%b %-d, %Y, %-I:%M %p")
        .to_string()
}

/// `params()` messages fill their `{name}` slots.
fn fill(template: &str, name: &str, value: &str) -> String {
    template.replace(&format!("{{{name}}}"), value)
}

impl Shell {
    /// Writes the tabs, Home and the menus after anything in the workspace changed.
    pub fn refresh_workspace(&mut self) {
        self.workspace.borrow_mut().sync_tabs();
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
    }

    /// A tab came to the front: the canvas shows its editor, or Home shows.
    pub(super) fn after_tab_change(&mut self) {
        self.workspace.borrow_mut().carry_pane_origins();
        self.refresh_workspace();
        (self.redraw)();
        if let Some(window) = self.window() {
            window.invoke_focus_canvas();
        }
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
                    close_label: fill(&close, "name", &name).into(),
                }
            })
            .collect();
        window.set_tabs(ModelRc::new(VecModel::from(tabs)));
        window.set_show_home(!workspace.registry.shows_document());
    }

    /// Home's recent files, sorted and filtered (`filteredRecentFiles`, `sortRecentDocuments`).
    pub(super) fn refresh_home(&mut self) {
        let Some(window) = self.window() else { return };
        let workspace = self.workspace.borrow();
        let locale = workspace.preferences.locale.clone();
        let documents = workspace.recent_documents();
        let sort = workspace.recent_sort();
        let grid = workspace.home_view() == "grid";
        drop(workspace);
        let query = app_documents::recent::locale_lowercase(self.home_query.trim(), &locale);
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
        let entries: Vec<RecentEntry> = sorted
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
            })
            .collect();
        self.home_ids = sorted
            .iter()
            .map(|document| document.id().to_owned())
            .collect();
        let sort_at = SORTS.iter().position(|(id, _, _)| *id == sort).unwrap_or(0);
        let sort_labels: Vec<SharedString> = SORTS
            .iter()
            .map(|(_, key, fallback)| text_or("files", key, fallback).into())
            .collect();
        let sort_label = sort_labels[sort_at].to_string();
        let no_match = if !documents.is_empty() && sorted.is_empty() && !query.is_empty() {
            fill(
                &text_or("files", "noMatchingFiles", "No files match “{query}”."),
                "query",
                self.home_query.trim(),
            )
        } else {
            String::new()
        };
        window.set_home_entries(ModelRc::new(VecModel::from(entries)));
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
        window.set_home_open_error(self.home_open_error.as_str().into());
    }

    pub fn home_query_edited(&mut self, query: &str) {
        self.home_query = query.to_owned();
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
        self.refresh_home();
    }

    /// The recent entries Home lists, in order (for tests).
    pub fn home_entry_ids(&self) -> Vec<String> {
        self.home_ids.clone()
    }

    // -- tabs ---------------------------------------------------------------------------------

    pub fn select_tab(&mut self, tab_id: &str) {
        if self.workspace.borrow_mut().switch_tab(tab_id) {
            self.after_tab_change();
        }
    }

    pub fn new_tab(&mut self) {
        self.dispatch("new-tab");
    }

    /// `createDocumentTab('design')`.
    pub(super) fn new_design(&mut self) {
        let created = self.workspace.borrow_mut().new_design();
        match created {
            Ok(_) => self.after_tab_change(),
            Err(error) => self.toast(&error, ToastTone::Error),
        }
    }

    /// `openFileDialog`: the native picker, then the file in a tab.
    pub(super) fn open_file_dialog(&mut self) {
        if let Some(path) = self.file_picker.pick_open() {
            self.open_path(&path);
        }
    }

    /// Opens `path` in a tab (`openFileInNewTab`); a failure leaves the tab in front and shows
    /// the error as a toast.
    pub fn open_path(&mut self, path: &str) {
        if let Err(error) = self.try_open_path(path) {
            self.toast(&error, ToastTone::Error);
        }
    }

    fn try_open_path(&mut self, path: &str) -> Result<(), String> {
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
        crate::diagnostics_events::begin_preparation("document-open");
        let opened = self.workspace.borrow_mut().open_path(path);
        match opened {
            Ok(_) => {
                crate::diagnostics_events::document_open_completed(self);
                self.after_tab_change();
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
        let path = self
            .workspace
            .borrow()
            .recent_documents()
            .into_iter()
            .find(|document| document.id() == id)
            .and_then(|document| document.path().map(str::to_owned));
        let Some(path) = path else { return };
        if let Err(error) = self.try_open_path(&path) {
            self.workspace.borrow_mut().forget_recent(&[id.to_owned()]);
            self.home_open_error = error;
            self.refresh_home();
        }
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
        let request = self.workspace.borrow_mut().request_close(tab_id);
        match request {
            CloseRequest::Done => self.after_tab_change(),
            CloseRequest::Ask { tab_id, name } => {
                // The prompt is about the tab, so it comes to the front first (as `closeTab`
                // keeps it there when the save fails).
                self.workspace.borrow_mut().switch_tab(&tab_id);
                self.after_tab_change();
                self.pending_close = Some(tab_id);
                if let Some(window) = self.window() {
                    window.set_unsaved_heading(
                        fill(
                            &text_or("files", "saveBeforeClosing", "Save changes to “{name}”?"),
                            "name",
                            &name,
                        )
                        .into(),
                    );
                    window.set_unsaved_open(true);
                    window.invoke_focus_unsaved();
                }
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
            0 => desktop_services::close::CloseChoice::Save,
            1 => desktop_services::close::CloseChoice::Discard,
            _ => desktop_services::close::CloseChoice::Cancel,
        };
        let app = self.workspace.borrow().app_of(&tab_id);
        let result = desktop_services::close::confirm_document_close(
            || {
                app.as_ref()
                    .is_some_and(|app| app.borrow().has_unsaved_changes())
            },
            || choice,
            || self.save_tab(&tab_id, false),
        );
        if result != desktop_services::close::CloseResult::Cancel {
            self.workspace.borrow_mut().remove_tab(&tab_id);
        }
        self.after_tab_change();
    }

    /// Save (`MOD+S`) or Save As: a `.fig` file in place, otherwise the save dialog; the file
    /// goes first in the recent list. Returns whether the document was written.
    pub(super) fn save_tab(&mut self, tab_id: &str, choose: bool) -> bool {
        let Some(app) = self.workspace.borrow().app_of(tab_id) else {
            return false;
        };
        let current = app.borrow().path.clone();
        let in_place = current
            .as_deref()
            .filter(|path| !choose && crate::services::can_save_in_place(path));
        let path = match in_place {
            Some(path) => path.to_owned(),
            None => {
                let name = self
                    .workspace
                    .borrow()
                    .registry
                    .get_tab(tab_id)
                    .map_or_else(|| "Untitled".to_owned(), |tab| tab.name.clone());
                let Some(path) = self
                    .file_picker
                    .pick_save(&app_documents::files::document_file_name(&name, "design"))
                else {
                    return false;
                };
                path
            }
        };
        let saved = app.borrow_mut().save_to(&path);
        match saved {
            Ok(()) => {
                self.workspace.borrow_mut().remember_recent(&path);
                self.refresh_workspace();
                true
            }
            Err(error) => {
                // `reportSaveFailure`: the write error's own message, plus the persistent banner.
                crate::diagnostics_events::document_failed(self, &error);
                self.refresh_save_failure_banner();
                self.toast(&error, ToastTone::Error);
                false
            }
        }
    }
}

/// Sets Home's, the tab bar's and the prompt's fixed labels from the string catalog.
pub(super) fn apply_home_labels(window: &crate::MainWindow) {
    window.set_new_file_label(text_or("files", "newFile", "New file").into());
    window.set_home_label(text_or("files", "home", "Home").into());
    window.set_unsaved_label(text_or("files", "unsavedChanges", "Unsaved changes").into());
    window.set_tabs_label(SharedString::default());
    window
        .set_home_import_figma_label(text_or("ai", "importFromFigma", "Import from Figma").into());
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
    window.set_home_entry_actions(ModelRc::new(VecModel::from(vec![SharedString::from(
        text_or("files", "removeFromRecents", "Remove from Recents"),
    )])));
    window.set_unsaved_description(
        text_or(
            "files",
            "saveBeforeClosingDescription",
            "Your changes will be discarded if you close without saving.",
        )
        .into(),
    );
    window.set_unsaved_discard_label(text_or("files", "discard", "Don’t Save").into());
    window.set_unsaved_cancel_label(text_or("common", "cancel", "Cancel").into());
    window.set_unsaved_save_label(text_or("common", "save", "Save").into());
}
