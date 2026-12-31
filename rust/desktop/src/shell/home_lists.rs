//! What Home shows beside the recent files: the drafts and the design systems
//! (`DraftsSection.vue`, `DesignSystemsSection.vue`), the selection with its bar and keys
//! (`src/app/home/selection.ts`, `useDocumentListKeys.ts`), the entry menu
//! (`useDocumentEntryMenu.ts`) and Save As from Home (`save-copy.ts`).

use std::collections::HashMap;
use std::path::Path;

use app_design_extras::text::ui_count;
use app_libraries::revision::Summary;
use desktop_services::drafts::DraftMeta;
use slint::{ComponentHandle as _, ModelRc, VecModel};
use ui_commands::KeyEvent;

use super::context_menu::{MenuAction, MenuEntry};
use super::dates::relative_time;
use super::dialogs::Ask;
use super::home::{fill, format_date_time};
use super::language::native;
use super::{Shell, ToastTone, text_or};
use crate::{HomeUi, MainWindow, RecentEntry};

const RECENT: i32 = 0;
pub(super) const DRAFTS: i32 = 1;
const DESIGN_SYSTEMS: i32 = 2;

/// `useDocumentSelection`: the picked entries of the list Home shows.
#[derive(Clone, Debug, Default, PartialEq)]
struct Selection {
    ids: Vec<String>,
    anchor: Option<String>,
}

impl Selection {
    fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|selected| selected == id)
    }

    fn toggle(&mut self, id: &str) {
        if self.has(id) {
            self.ids.retain(|selected| selected != id);
        } else {
            self.ids.push(id.to_owned());
        }
        self.anchor = Some(id.to_owned());
    }

    /// Everything from the anchor to `id` replaces the selection; without an anchor in the list
    /// `id` alone is picked.
    fn range(&mut self, listed: &[String], id: &str) {
        let at = |id: &str| listed.iter().position(|listed| listed == id);
        let ends = self.anchor.as_deref().and_then(at).zip(at(id));
        let Some((from, to)) = ends else {
            self.ids.clear();
            self.toggle(id);
            return;
        };
        self.ids = listed[from.min(to)..=from.max(to)].to_vec();
    }

    fn select_all(&mut self, listed: &[String]) {
        self.ids = listed.to_vec();
        self.anchor = listed.first().cloned();
    }

    /// Entries that left the list leave the selection.
    fn prune(&mut self, listed: &[String]) {
        self.ids.retain(|id| listed.contains(id));
        if self.anchor.as_ref().is_some_and(|id| !listed.contains(id)) {
            self.anchor = None;
        }
    }

    /// The selection in the list's order.
    fn ordered(&self, listed: &[String]) -> Vec<String> {
        listed.iter().filter(|id| self.has(id)).cloned().collect()
    }
}

#[derive(Default)]
pub(super) struct HomeLists {
    place: i32,
    selection: Selection,
    /// The tab Home's search last took the caret for.
    focused_tab: String,
    systems: Vec<Summary>,
    error: String,
    /// The drafts the open confirmation asks about.
    deleting: Vec<DraftMeta>,
    previews: HashMap<(String, String), Option<slint::Image>>,
}

/// What an entry's menu does (`DocumentEntryAction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryAction {
    Open,
    OpenWindow,
    Duplicate,
    Pin,
    Unpin,
    Reveal,
    Trash,
    Select,
    Deselect,
    SaveAs,
    RemoveRecent,
    DeleteDraft,
}

fn files(key: &str, fallback: &str) -> String {
    text_or("files", key, fallback)
}

fn recovery(key: &str, fallback: &str) -> String {
    text_or("recovery", key, fallback)
}

impl Shell {
    fn locale(&self) -> String {
        self.workspace.borrow().preferences.locale.clone()
    }

    pub(super) fn home_place(&self) -> i32 {
        self.home_lists.place
    }

    /// Which entries are picked, in the list's order (for tests).
    pub fn home_selection(&self) -> Vec<String> {
        self.home_lists.selection.ordered(&self.home_ids)
    }

    pub(super) fn home_entry_selected(&self, id: &str) -> bool {
        self.home_lists.selection.has(id)
    }

    /// `useHomeSearchFocus`: the search takes the caret when Home or a New file tab comes to the
    /// front. Returns whether it did.
    pub(super) fn focus_home_search(&mut self) -> bool {
        let (active, document) = {
            let workspace = self.workspace.borrow();
            (
                workspace.registry.active_tab_id().to_owned(),
                workspace.registry.shows_document(),
            )
        };
        let changed = self.home_lists.focused_tab != active;
        self.home_lists.focused_tab = active;
        if let Some(window) = self.window() {
            window.global::<HomeUi>().set_in_front(!document);
        }
        if document || !changed {
            return false;
        }
        self.request_search_focus();
        true
    }

    fn request_search_focus(&self) {
        if let Some(window) = self.window() {
            let ui = window.global::<HomeUi>();
            ui.set_focus_request(ui.get_focus_request().wrapping_add(1));
        }
    }

    pub fn home_place_chosen(&mut self, place: i32) {
        if place == self.home_lists.place {
            return;
        }
        // The recent files have a search field of their own; the other places share one.
        if (place == RECENT) != (self.home_lists.place == RECENT)
            && let Some(window) = self.window()
        {
            window.global::<HomeUi>().set_focus_next(true);
        }
        self.home_lists.place = place;
        self.home_lists.selection = Selection::default();
        self.home_lists.error.clear();
        self.read_design_systems();
        self.refresh_home();
        self.request_search_focus();
    }

    /// Home starts on Drafts when the newest draft is newer than every recent file: a design that
    /// has no file is in no other list, and Recent without it can greet the person with an empty
    /// page. The TypeScript app stays on Recent.
    pub(super) fn start_on_newest_draft(&mut self) {
        let time = app_documents::recent::date_time_ms;
        let recent = self.workspace.borrow().recent_documents();
        let used = recent
            .iter()
            .map(|document| time(document.updated_at()))
            .fold(f64::NEG_INFINITY, f64::max);
        let drafts = self.list_drafts();
        if drafts.iter().any(|draft| time(&draft.updated_at) > used) {
            self.home_place_chosen(DRAFTS);
        }
    }

    /// The Refresh button of the drafts and the design systems.
    fn home_refresh(&mut self) {
        self.home_lists.previews.clear();
        self.read_design_systems();
        self.refresh_home();
    }

    fn read_design_systems(&mut self) {
        if self.home_lists.place != DESIGN_SYSTEMS {
            return;
        }
        let listed = self.u9.borrow_mut().service.list_libraries();
        match listed {
            Ok(systems) => {
                self.home_lists.systems = systems;
                self.home_lists.error.clear();
            }
            Err(error) => self.home_lists.error = error.to_wire(),
        }
    }

    /// The drafts or the design systems that match the search, and whether there are any at all.
    pub(super) fn home_section_entries(
        &mut self,
        query: &str,
        grid: bool,
    ) -> (Vec<RecentEntry>, bool) {
        let locale = self.locale();
        let holds = |name: &str| {
            query.is_empty()
                || app_documents::recent::locale_lowercase(name, &locale).contains(query)
        };
        if self.home_lists.place == DESIGN_SYSTEMS {
            let mut systems = self.home_lists.systems.clone();
            let time = |system: &Summary| {
                Some(app_documents::recent::date_time_ms(&system.published_at))
                    .filter(|time| time.is_finite())
                    .unwrap_or(0.0)
            };
            systems.sort_by(|a, b| {
                time(b)
                    .total_cmp(&time(a))
                    .then_with(|| app_documents::recent::compare_names(&a.name, &b.name, &locale))
            });
            let entries = systems
                .iter()
                .filter(|system| holds(&system.name))
                .map(|system| {
                    let components = ui_count(
                        "files",
                        "designSystemComponents",
                        &locale,
                        system.asset_count,
                    )
                    .unwrap_or_default();
                    let published = if time(system) == 0.0 {
                        String::new()
                    } else {
                        relative_time(&system.published_at, chrono::Utc::now(), &locale)
                    };
                    let date = if published.is_empty() {
                        components
                    } else {
                        format!("{components} · {published}")
                    };
                    RecentEntry {
                        id: system.library_id.as_str().into(),
                        name: system.name.as_str().into(),
                        date: date.into(),
                        library: true,
                        label: fill(
                            &files("newDesignWith", "New design with {name}"),
                            "name",
                            &system.name,
                        )
                        .into(),
                        ..RecentEntry::default()
                    }
                })
                .collect();
            return (entries, !systems.is_empty());
        }
        let drafts = self.list_drafts();
        let actions = files("documentActions", "Actions for {name}");
        let entries = drafts
            .iter()
            .filter(|draft| holds(&draft.name))
            .map(|draft| {
                let preview = if grid {
                    self.draft_preview(draft)
                } else {
                    None
                };
                RecentEntry {
                    id: draft.id.as_str().into(),
                    name: draft.name.as_str().into(),
                    label: draft.name.as_str().into(),
                    date: format_date_time(&draft.updated_at).into(),
                    actions_label: fill(&actions, "name", &draft.name).into(),
                    has_preview: preview.is_some(),
                    preview: preview.unwrap_or_default(),
                    ..RecentEntry::default()
                }
            })
            .collect();
        (entries, !drafts.is_empty())
    }

    pub(super) fn home_systems(&self) -> Vec<Summary> {
        self.home_lists.systems.clone()
    }

    /// Every draft, with whether the search found it.
    pub(super) fn listed_drafts(
        &mut self,
        found: &[RecentEntry],
    ) -> Vec<super::home_place::Listed> {
        let actions = files("documentActions", "Actions for {name}");
        self.list_drafts()
            .into_iter()
            .map(|draft| super::home_place::Listed {
                preview: self.draft_preview(&draft),
                matches: found.iter().any(|entry| entry.id == draft.id),
                label: draft.name.clone(),
                date: format_date_time(&draft.updated_at),
                actions_label: fill(&actions, "name", &draft.name),
                used: super::home::local_time(&draft.updated_at),
                key: None,
                pinned: false,
                id: draft.id,
                name: draft.name,
            })
            .collect()
    }

    fn list_drafts(&mut self) -> Vec<DraftMeta> {
        let Some(store) = self.workspace.borrow().drafts.clone() else {
            return Vec::new();
        };
        let listed = store.borrow_mut().list();
        match listed {
            Ok(drafts) => {
                self.home_lists.error.clear();
                drafts
            }
            Err(error) => {
                self.home_lists.error = error.to_string();
                Vec::new()
            }
        }
    }

    fn draft_preview(&mut self, draft: &DraftMeta) -> Option<slint::Image> {
        let key = (draft.id.clone(), draft.updated_at.clone());
        if let Some(preview) = self.home_lists.previews.get(&key) {
            return preview.clone().or_else(|| self.drawn_draft(&key));
        }
        let bytes = self.read_draft(&draft.id).ok().map(|(_, bytes)| bytes);
        let preview = bytes
            .as_deref()
            .and_then(super::thumbnails::bytes_thumbnail);
        if let (None, Some(bytes)) = (&preview, bytes) {
            self.draw_draft(&key, bytes);
        }
        self.home_lists.previews.insert(key, preview.clone());
        preview
    }

    /// Writes the section's texts and the selection bar, once the list is known.
    pub(super) fn refresh_home_section(&mut self) {
        let listed = self.home_ids.clone();
        self.home_lists.selection.prune(&listed);
        let Some(window) = self.window() else { return };
        let ui = window.global::<HomeUi>();
        let place = self.home_lists.place;
        ui.set_place(place);
        let drafts = place == DRAFTS;
        let (title, description) = if drafts {
            (
                recovery("drafts", "Drafts"),
                recovery("draftsDescription", ""),
            )
        } else {
            (
                files("designSystems", "Design systems"),
                files("designSystemsDescription", ""),
            )
        };
        ui.set_section_title(title.into());
        ui.set_section_description(description.into());
        let (title, description) = match (drafts, self.drafts_on()) {
            (true, true) => (
                recovery("noDrafts", "No drafts yet"),
                recovery("noDraftsDescription", ""),
            ),
            (true, false) => (
                recovery("draftsOff", "Drafts are off"),
                recovery("draftsOffDescription", ""),
            ),
            _ => (
                files("noDesignSystems", "No design systems yet"),
                files("noDesignSystemsDescription", ""),
            ),
        };
        ui.set_placeholder_title(title.into());
        ui.set_placeholder_description(description.into());
        ui.set_section_error(if place == RECENT || !listed.is_empty() {
            Default::default()
        } else {
            self.home_lists.error.as_str().into()
        });
        let count = self.home_lists.selection.ids.len();
        ui.set_selected_count(i32::try_from(count).unwrap_or(i32::MAX));
        ui.set_all_selected(count >= listed.len());
        ui.set_selected_label(
            ui_count("files", "selectedDocuments", &self.locale(), count as f64)
                .unwrap_or_default()
                .into(),
        );
        ui.set_remove_selected_label(
            if drafts {
                recovery("deleteDraft", "Delete draft")
            } else {
                files("removeFromRecents", "Remove from Recents")
            }
            .into(),
        );
    }

    /// `click(event)` of `DocumentEntry.vue`: Shift picks a range, the command key toggles, and a
    /// plain click opens.
    fn home_entry_clicked(&mut self, id: &str, command: bool, shift: bool) {
        if self.home_lists.place == DESIGN_SYSTEMS || !(command || shift) {
            self.open_home_entry(id);
            return;
        }
        if shift {
            let listed = self.home_ids.clone();
            self.home_lists.selection.range(&listed, id);
        } else {
            self.home_lists.selection.toggle(id);
        }
        self.focus_canvas();
        self.refresh_home();
    }

    /// Opens an entry of the list in front.
    pub(super) fn open_home_entry(&mut self, id: &str) {
        self.home_lists.selection = Selection::default();
        if self.home_lists.place == DESIGN_SYSTEMS {
            self.start_with_design_system(id);
        } else {
            self.open_home_entries(&[id.to_owned()]);
        }
    }

    /// `openEach`: one after another in the list's order; Home names every failure once all have
    /// been tried.
    fn open_home_entries(&mut self, ids: &[String]) {
        self.home_open_error.clear();
        let mut failures = Vec::new();
        for id in ids {
            let opened = if self.home_lists.place == DRAFTS {
                self.open_draft(id)
            } else {
                self.open_recent_entry(id)
            };
            if let Err(error) = opened {
                failures.push(error);
            }
        }
        self.home_open_error = failures.join("\n");
        self.refresh_home();
    }

    /// `startWithDesignSystem(library)`: a new design with the library turned on.
    fn start_with_design_system(&mut self, id: &str) {
        self.leave_document();
        let created = self.workspace.borrow_mut().new_design();
        if let Err(error) = created {
            self.toast(&error, ToastTone::Error);
            return;
        }
        self.after_tab_change();
        let Some(app) = self.app() else { return };
        let enabled = {
            let mut app = app.borrow_mut();
            let crate::App {
                document, editor, ..
            } = &mut *app;
            self.u9
                .borrow_mut()
                .service
                .enable(editor, document.graph_mut(), id, None)
        };
        if let Err(error) = enabled {
            let message = text_or(
                "notifications",
                "operationFailed",
                "Operation failed: {error}",
            );
            self.toast(&fill(&message, "error", &error.to_wire()), ToastTone::Error);
        }
        let _ = self.refresh_u9_libraries();
        self.refresh_workspace();
    }

    fn home_selection_action(&mut self, action: i32) {
        let picked = self.home_selection();
        match action {
            0 => {
                self.home_lists.selection = Selection::default();
                self.open_home_entries(&picked);
                return;
            }
            1 if self.home_lists.place == DRAFTS => {
                self.ask_delete_drafts(&picked);
                return;
            }
            1 => {
                self.home_lists.selection = Selection::default();
                self.workspace.borrow_mut().forget_recent(&picked);
            }
            2 => {
                let listed = self.home_ids.clone();
                self.home_lists.selection.select_all(&listed);
            }
            4 => {
                self.home_lists.selection = Selection::default();
                self.duplicate_home_files(&picked);
                return;
            }
            5 => {
                self.home_lists.selection = Selection::default();
                if let [only] = picked.as_slice() {
                    self.open_home_entries(std::slice::from_ref(only));
                    self.open_publish_dialog();
                }
                return;
            }
            _ => self.home_lists.selection = Selection::default(),
        }
        self.refresh_home();
    }

    /// The keys of a Home list: the command key with A picks every entry it shows, Escape clears
    /// the selection.
    pub(super) fn home_key(&mut self, event: &KeyEvent) -> bool {
        // ⌘F: the dock turns into the search.
        if !self.workspace.borrow().registry.shows_document()
            && event.code == "KeyF"
            && (event.meta_key || event.ctrl_key)
            && !event.shift_key
            && !event.alt_key
        {
            if let Some(window) = self.window() {
                window.global::<HomeUi>().set_searching(true);
            }
            self.request_search_focus();
            return true;
        }
        if self.workspace.borrow().registry.shows_document()
            || self.home_lists.place == DESIGN_SYSTEMS
            || event.alt_key
        {
            return false;
        }
        if event.code == "KeyA" && (event.meta_key || event.ctrl_key) && !event.shift_key {
            self.home_selection_action(2);
            return true;
        }
        if event.key == "Escape" && !self.home_lists.selection.ids.is_empty() {
            self.home_selection_action(3);
            return true;
        }
        false
    }

    // -- the entry menu -----------------------------------------------------------------------

    pub(super) fn home_menu_entries(&self, id: &str) -> Vec<MenuEntry> {
        let (toggle, label) = if self.home_entry_selected(id) {
            (EntryAction::Deselect, files("deselectDocument", "Deselect"))
        } else {
            (EntryAction::Select, files("selectDocument", "Select"))
        };
        let entry = |text: &str, action| MenuEntry::new(text.to_owned(), MenuAction::Entry(action));
        let file = self.home_lists.place == RECENT;
        let mut entries = vec![entry(
            &text_or("browser", "open", "Open"),
            EntryAction::Open,
        )];
        if file && super::windows::available() {
            entries.push(entry(native("openInNewWindow"), EntryAction::OpenWindow));
        }
        entries.push(MenuEntry::separator());
        entries.push(entry(
            &text_or("commands", "duplicate", "Duplicate"),
            EntryAction::Duplicate,
        ));
        if file {
            entries.push(if self.pinned_files().iter().any(|pinned| pinned == id) {
                entry(native("unpin"), EntryAction::Unpin)
            } else {
                entry(native("pin"), EntryAction::Pin)
            });
            entries.push(entry(
                native(if cfg!(target_os = "macos") {
                    "showInFinder"
                } else {
                    "showInFolder"
                }),
                EntryAction::Reveal,
            ));
        }
        entries.extend([
            MenuEntry::new(label, MenuAction::Entry(toggle)),
            MenuEntry::new(
                files("saveDocumentAs", "Save As…"),
                MenuAction::Entry(EntryAction::SaveAs),
            ),
            MenuEntry::separator(),
        ]);
        entries.push(if self.home_lists.place == DRAFTS {
            MenuEntry::new(
                recovery("deleteDraft", "Delete draft"),
                MenuAction::Entry(EntryAction::DeleteDraft),
            )
        } else {
            MenuEntry::new(
                files("removeFromRecents", "Remove from Recents"),
                MenuAction::Entry(EntryAction::RemoveRecent),
            )
        });
        if file && super::home_files::HAS_TRASH {
            entries.push(entry(native("moveToTrash"), EntryAction::Trash));
        }
        entries
    }

    pub(super) fn run_entry_action(&mut self, id: &str, action: EntryAction) {
        match action {
            EntryAction::Open => self.open_home_entry(id),
            EntryAction::OpenWindow => self.open_in_new_window(id),
            EntryAction::Duplicate => self.duplicate_home_files(&[id.to_owned()]),
            EntryAction::Pin | EntryAction::Unpin => self.toggle_pin(id),
            EntryAction::Reveal => self.reveal_home_file(id),
            EntryAction::Trash => self.ask_trash(id),
            EntryAction::Select | EntryAction::Deselect => {
                self.home_lists.selection.toggle(id);
                self.refresh_home();
            }
            EntryAction::SaveAs => self.save_home_copy(id),
            EntryAction::RemoveRecent => {
                self.workspace.borrow_mut().forget_recent(&[id.to_owned()]);
                self.refresh_home();
            }
            EntryAction::DeleteDraft => self.ask_delete_drafts(&[id.to_owned()]),
        }
    }

    /// `saveCopy(source)`: a copy under the name the person picks, which joins the recent files.
    fn save_home_copy(&mut self, id: &str) {
        let draft = self.home_lists.place == DRAFTS;
        if draft && let Some(tab) = self.draft_tab(id) {
            // An open draft saves from its tab, with any change not yet in the draft.
            self.select_tab(&tab);
            return self.save_tab_then(&tab.clone(), true, move |shell, saved| {
                if saved {
                    let name = shell
                        .workspace
                        .borrow()
                        .registry
                        .get_tab(&tab)
                        .map(|tab| tab.name.clone())
                        .unwrap_or_default();
                    shell.copy_saved(&name);
                }
            });
        }
        let source = if draft {
            self.list_drafts()
                .into_iter()
                .find(|draft| draft.id == id)
                .map(|draft| {
                    let offered = if app_documents::files::is_fig_archive_name(&draft.name) {
                        draft.name.clone()
                    } else {
                        app_documents::files::document_file_name(&draft.name, "design")
                    };
                    (draft.name, offered, None)
                })
        } else {
            self.recent_path(id).map(|(name, path)| {
                let offered = file_name(&path).unwrap_or_else(|| name.clone());
                (name, offered, Some(path))
            })
        };
        let Some((name, offered, path)) = source else {
            return;
        };
        let id = id.to_owned();
        self.ask_path(Ask::Save(offered), move |shell, target| {
            shell.write_home_copy(&id, &name, path.as_deref(), target);
        });
    }

    /// The file at `path`, or the draft `id` when there is none, as `target`.
    fn write_home_copy(&mut self, id: &str, name: &str, path: Option<&str>, target: String) {
        let bytes = match path {
            Some(path) => std::fs::read(path).map_err(|error| error.to_string()),
            None => self.read_draft(id).map(|(_, bytes)| bytes),
        };
        let written = bytes.and_then(|bytes| {
            desktop_services::write_document_bytes(Path::new(&target), &bytes)
                .map_err(|error| error.message)
        });
        match written {
            Ok(()) => {
                self.workspace.borrow_mut().remember_recent(&target);
                if path.is_none()
                    && let Err(error) = self.delete_draft(id)
                {
                    self.toast(&error, ToastTone::Error);
                }
                self.refresh_workspace();
                self.copy_saved(&file_name(&target).unwrap_or(target));
            }
            Err(error) => {
                let message = files(
                    "saveDocumentAsFailed",
                    "Couldn’t save a copy of “{name}”. {error}",
                );
                let message = fill(&fill(&message, "name", name), "error", &error);
                self.toast(&message, ToastTone::Error);
            }
        }
    }

    fn copy_saved(&mut self, name: &str) {
        let message = files("savedDocumentAs", "Saved a copy as “{name}”.");
        self.toast(&fill(&message, "name", name), ToastTone::Default);
    }

    // -- deleting drafts ----------------------------------------------------------------------

    fn ask_delete_drafts(&mut self, ids: &[String]) {
        let drafts: Vec<DraftMeta> = self
            .list_drafts()
            .into_iter()
            .filter(|draft| ids.contains(&draft.id))
            .collect();
        let heading = match drafts.as_slice() {
            [] => return,
            [only] => fill(
                &recovery("deleteDraftConfirmation", "Delete the draft “{name}”?"),
                "name",
                &only.name,
            ),
            many => ui_count(
                "recovery",
                "deleteDraftsConfirmation",
                &self.locale(),
                many.len() as f64,
            )
            .unwrap_or_default(),
        };
        self.home_lists.deleting = drafts;
        self.ask(super::alert::Question {
            kind: super::alert::QuestionKind::DeleteDrafts,
            heading,
            description: recovery("deleteDraftDescription", ""),
            aside: String::new(),
            cancel: text_or("common", "cancel", "Cancel"),
            confirm: recovery("deleteDraft", "Delete draft"),
            danger: true,
            close_like: false,
        });
    }

    /// The selection stays until the drafts are gone, so cancelling keeps it.
    pub(super) fn delete_asked_drafts(&mut self, confirmed: bool) {
        let drafts = std::mem::take(&mut self.home_lists.deleting);
        if !confirmed {
            return;
        }
        for draft in drafts {
            if self.delete_draft(&draft.id).is_err() {
                let message = recovery(
                    "deleteDraftFailed",
                    "Couldn’t delete the draft “{name}”. Try again.",
                );
                self.toast(&fill(&message, "name", &draft.name), ToastTone::Error);
            }
        }
        self.refresh_workspace();
    }
}

fn file_name(path: &str) -> Option<String> {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

/// The labels that do not change with the list.
pub(super) fn apply_labels(window: &MainWindow) {
    let ui = window.global::<HomeUi>();
    ui.set_refresh_label(text_or("common", "refresh", "Refresh").into());
    ui.set_selection_label(files("selectionActions", "Selected files").into());
    ui.set_open_selected_label(files("openSelectedDocuments", "Open").into());
    ui.set_select_all_label(files("selectAllDocuments", "Select all").into());
    ui.set_clear_label(files("clearDocumentSelection", "Clear selection").into());
    ui.set_selected_state_label(files("documentSelected", "Selected").into());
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
    let ui = window.global::<HomeUi>();
    {
        let with = with.clone();
        ui.on_play_back(move || with(&|s| s.play_back_news()));
    }
    {
        let with = with.clone();
        ui.on_place_chosen(move |place| with(&|s| s.home_place_chosen(place)));
    }
    {
        let with = with.clone();
        ui.on_refresh(move || with(&|s| s.home_refresh()));
    }
    {
        let with = with.clone();
        ui.on_entry_clicked(move |id, control, meta, shift, x, y| {
            // Slint calls the command key `control` on macOS and the control key `meta`, which
            // with a click asks for the menu there.
            if cfg!(target_os = "macos") && meta && !control {
                with(&|s| s.open_home_entry_menu(&id, f64::from(x), f64::from(y)));
            } else {
                with(&|s| s.home_entry_clicked(&id, control, shift));
            }
        });
    }
    {
        let with = with.clone();
        ui.on_entry_menu(move |id, from_button, x, y| {
            with(&|s| {
                if from_button {
                    s.open_home_entry_menu_below(&id, f64::from(x), f64::from(y));
                } else {
                    s.open_home_entry_menu(&id, f64::from(x), f64::from(y));
                }
            });
        });
    }
    macro_rules! on {
        ($set:ident, |$shell:ident $(, $arg:ident)*| $run:expr) => {{
            let with = with.clone();
            ui.$set(move |$($arg),*| with(&|$shell| $run));
        }};
    }
    on!(on_resized, |s, width, height| s.home_resized(width, height));
    on!(on_scope_chosen, |s, scope| s.home_scope_chosen(scope));
    on!(on_search_closed, |s| s.home_search_closed());
    on!(on_next_found, |s| s.home_next_found());
    on!(on_open_found, |s| s.home_open_found());
    on!(on_take_nearest, |s| s.home_take_nearest());
    on!(on_quick, |s, id, action| s.home_quick(&id, action));
    on!(on_new_frame, |s, size| s
        .new_design_with_frame(size.max(0) as usize));
    on!(on_open_sample, |s, id| s.open_sample(&id));
    on!(on_start, |s, way| s.home_start(way));
    on!(on_system_from_site, |s, address| s
        .system_from_site(&address));
    on!(on_system_from_folder, |s| s.system_from_folder());
    on!(on_system_from_file, |s| s.system_from_file());
    ui.on_selection_action(move |action| with(&|s| s.home_selection_action(action)));
}

/// Fills Home with entries (`ModelRc` of the window's list).
pub(super) fn entries_model(entries: Vec<RecentEntry>) -> ModelRc<RecentEntry> {
    ModelRc::new(VecModel::from(entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed() -> Vec<String> {
        ["a", "b", "c", "d"].map(str::to_owned).to_vec()
    }

    #[test]
    fn a_range_starts_at_the_last_toggled_entry() {
        let mut selection = Selection::default();
        selection.range(&listed(), "c");
        assert_eq!(selection.ids, ["c"]);
        selection.range(&listed(), "a");
        assert_eq!(selection.ids, ["a", "b", "c"]);
        selection.range(&listed(), "d");
        assert_eq!(selection.ids, ["c", "d"]);
        selection.toggle("a");
        assert_eq!(selection.ordered(&listed()), ["a", "c", "d"]);
        selection.toggle("c");
        assert_eq!(selection.ordered(&listed()), ["a", "d"]);
    }

    #[test]
    fn entries_that_leave_the_list_leave_the_selection() {
        let mut selection = Selection::default();
        selection.select_all(&listed());
        selection.prune(&["b".to_owned()]);
        assert_eq!(selection.ids, ["b"]);
        assert_eq!(selection.anchor, None);
    }
}
