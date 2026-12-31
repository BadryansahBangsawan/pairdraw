//! The window's open documents (`src/app/tabs`): the `app_documents` registry of tabs (Home, New
//! file and document tabs) with one editor session per document tab, the recent files list and
//! the stored preferences. Switching tabs swaps the editor the canvas draws.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::Receiver;

use app_documents::preferences::{LOCALE_STORAGE_KEY, STORAGE_KEY, THEME_STORAGE_KEY};
use app_documents::recent::{
    DEFAULT_RECENT_FILES_SORT, RECENT_DOCUMENTS_STORAGE_KEY, RECENT_FILES_SORT_STORAGE_KEY,
};
use app_documents::{DocumentRegistry, PreferencesState, RecentDocument, TabKind};
use serde_json::Value;

use crate::App;
use crate::imported::{self, Imported};
use crate::storage::LocalStorage;

/// `pairdraw:home-files-view`: the Home file list as cards or rows.
pub const HOME_FILES_VIEW_STORAGE_KEY: &str = "pairdraw:home-files-view";

/// What a close request needs before the tab can go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloseRequest {
    /// The tab is gone (or never existed, or is Home, which never closes).
    Done,
    /// The document has unsaved changes: ask Save / Don't Save / Cancel (`requestDocumentClose`).
    Ask { tab_id: String, name: String },
}

/// A tab that waits for its file.
struct Loading {
    tab: String,
    path: String,
    reading: Reading,
}

enum Reading {
    /// The window reads it, once it has drawn the tab.
    Here,
    /// Another thread reads it now.
    Beside(Receiver<imported::Read>),
    Over(imported::Read),
}

pub struct Workspace {
    pub registry: DocumentRegistry,
    apps: HashMap<String, Rc<RefCell<App>>>,
    pub storage: LocalStorage,
    pub preferences: PreferencesState,
    /// The logical canvas size every editor draws into.
    pub canvas_size: (f64, f64),
    /// Where each split view's canvas last sat (`canvasOrigins`), shared by the window's tabs.
    pane_origins: crate::panes::PaneOrigins,
    /// The resolved interface theme new documents start with (`createDocumentGraph(kind, theme)`).
    pub theme: Option<core_editor::e3::InterfaceTheme>,
    /// Persistent recovery snapshots store (files under app data dir or override).
    pub recovery_store: crate::services::RecoveryStoreHandle,
    /// The tabs whose file is still being read, and the file.
    loading: Vec<Loading>,
    /// The kept drafts, when this window has a place for them.
    pub drafts: Option<crate::services::SharedDraftStore>,
    /// Keychain / memory credential store.
    pub credential_store: crate::services::SharedCredentialStore,
    pub diagnostics: crate::diagnostics_events::SharedDiagnostics,
    /// MCP client config installer store.
    pub mcp_client_store: crate::services::SharedMcpClientStore,
}

/// The current time as the ISO string the recent list stores (`new Date().toISOString()`).
pub fn now_iso() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as f64)
        .unwrap_or_default();
    app_documents::recent::iso_from_ms(ms)
}

/// The stored app preferences, theme and locale, each at its default when unset or unknown.
pub fn read_preferences(storage: &LocalStorage) -> PreferencesState {
    PreferencesState {
        preferences: storage
            .get(STORAGE_KEY)
            .map(|raw| app_documents::read_stored_app_preferences(&raw))
            .unwrap_or_else(app_documents::default_app_preferences),
        theme: storage
            .get(THEME_STORAGE_KEY)
            .filter(|theme| app_documents::preferences::APP_THEMES.contains(&theme.as_str()))
            .unwrap_or_else(|| app_documents::preferences::DEFAULT_THEME.to_owned()),
        locale: storage
            .get(LOCALE_STORAGE_KEY)
            .filter(|locale| {
                app_documents::preferences::AVAILABLE_LOCALES.contains(&locale.as_str())
            })
            .unwrap_or_else(unchosen_locale),
    }
}

/// `browserLocale`: the interface's language while none is chosen follows the system. The Mac app stays English.
pub fn unchosen_locale() -> String {
    #[cfg(target_os = "macos")]
    return app_documents::preferences::DEFAULT_LOCALE.to_owned();
    #[cfg(not(target_os = "macos"))]
    system_locale(sys_locale::get_locales())
}

#[cfg(not(target_os = "macos"))]
fn system_locale(languages: impl Iterator<Item = String>) -> String {
    let languages: Vec<String> = languages.collect();
    ui_theme::locale::resolve_browser_locale(&languages).to_owned()
}

impl Workspace {
    /// A window with no tabs yet, reading its preferences from `storage`.
    pub fn new(storage: LocalStorage, canvas_size: (f64, f64)) -> Self {
        let preferences = read_preferences(&storage);
        Self {
            registry: DocumentRegistry::new(),
            apps: HashMap::new(),
            storage,
            preferences,
            canvas_size,
            pane_origins: crate::panes::PaneOrigins::new(),
            theme: None,
            recovery_store: crate::services::RecoveryStoreHandle::memory_only(),
            loading: Vec::new(),
            drafts: None,
            credential_store: crate::services::memory_credential_store(),
            diagnostics: Default::default(),
            mcp_client_store: crate::services::memory_mcp_client_store(
                crate::services::MemoryMcpClientStore::empty(),
            ),
        }
    }

    /// The stores this window shares with the app's other windows.
    pub fn stores(&self) -> crate::services::AppStores {
        crate::services::AppStores {
            recovery: self.recovery_store.clone(),
            drafts: self.drafts.clone(),
            credentials: std::sync::Arc::clone(&self.credential_store),
            mcp_clients: Some(std::sync::Arc::clone(&self.mcp_client_store)),
            diagnostics: Rc::clone(&self.diagnostics),
        }
    }

    pub fn use_stores(&mut self, stores: crate::services::AppStores) {
        self.recovery_store = stores.recovery;
        self.drafts = stores.drafts;
        self.credential_store = stores.credentials;
        self.diagnostics = stores.diagnostics;
        if let Some(mcp_clients) = stores.mcp_clients {
            self.mcp_client_store = mcp_clients;
        }
    }

    // -- editors ------------------------------------------------------------------------------

    /// The editor of the tab in front, when it holds a document.
    pub fn active_app(&self) -> Option<Rc<RefCell<App>>> {
        self.apps.get(self.registry.active_tab_id()).cloned()
    }

    pub fn app_of(&self, tab_id: &str) -> Option<Rc<RefCell<App>>> {
        self.apps.get(tab_id).cloned()
    }

    /// Attaches an `App` to a registry document tab created provisionally for an MCP edit.
    pub fn attach_app(&mut self, tab_id: &str, app: Rc<RefCell<App>>) {
        self.apps.insert(tab_id.to_owned(), app);
    }

    /// All open document tabs in tab-bar order: `(tab_id, name, app)`.
    pub fn document_tabs(&self) -> Vec<(String, String, Rc<RefCell<App>>)> {
        self.registry
            .tabs()
            .iter()
            .filter_map(|tab| {
                let app = self.apps.get(&tab.id)?;
                Some((tab.id.clone(), tab.name.clone(), Rc::clone(app)))
            })
            .collect()
    }

    /// `preferences.recovery.enabled` (default `true`).
    pub fn recovery_enabled(&self) -> bool {
        self.preference(&["recovery", "enabled"])
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    /// Seeds a new document's view toggles from the stored preferences, as TS's
    /// `createInitialAppEditorState` does (`src/app/editor/session/types.ts:18-19`).
    fn seed_view_preferences(&self, app: &mut App) {
        app.show_pixel_grid = self
            .preference(&["view", "pixelGrid"])
            .and_then(Value::as_bool)
            .unwrap_or(true);
        app.show_layout_grids = self
            .preference(&["view", "layoutGrids"])
            .and_then(Value::as_bool)
            .unwrap_or(true);
        app.sync_view();
    }

    /// `preferences.files.autosave` (default `true`).
    pub fn autosave_enabled(&self) -> bool {
        self.preference(&["files", "autosave"])
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    /// Opens a restored recovery snapshot in a new tab as an unsaved document.
    pub fn restore_recovery(
        &mut self,
        snapshot_id: &str,
        name: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let (width, height) = self.canvas_size;
        let recovery_enabled = self.recovery_enabled();
        let autosave_enabled = self.autosave_enabled();
        let mut app = App::open_recovery_bytes(
            snapshot_id,
            bytes,
            width,
            height,
            self.theme,
            recovery_enabled,
            autosave_enabled,
        )?;
        app.name = Some(name.to_owned());
        self.seed_view_preferences(&mut app);
        let id = self.registry.create_tab(true);
        if let Some(tab) = self.registry.get_tab_mut(&id) {
            tab.name = name.to_owned();
        }
        self.apps.insert(id.clone(), Rc::new(RefCell::new(app)));
        self.sync_tabs();
        self.show_active();
        Ok(id)
    }

    /// The document of `tab_id` becomes the backup kept of its file, not saved yet.
    pub fn replace_with_backup(
        &mut self,
        tab_id: &str,
        path: &str,
        backup_id: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        let (width, height) = self.canvas_size;
        let mut app = App::open_bytes(bytes, width, height, self.theme)?;
        self.seed_view_preferences(&mut app);
        app.path = Some(path.to_owned());
        app.services = crate::services::DocumentServices::new_for_path(
            path,
            app.revision(),
            self.recovery_enabled(),
            self.autosave_enabled(),
        );
        let _ = app
            .services
            .recovery
            .adopt_recovery_snapshot(backup_id.to_owned());
        app.mark_changed();
        self.apps
            .insert(tab_id.to_owned(), Rc::new(RefCell::new(app)));
        self.sync_tabs();
        Ok(())
    }

    /// Propagates the `recovery.enabled` preference to every open editor's `RecoveryMachine`.
    pub fn sync_recovery_preference(&mut self) {
        let enabled = self.recovery_enabled();
        let ids: Vec<String> = self.apps.keys().cloned().collect();
        for id in ids {
            if let Some(app) = self.apps.get(&id) {
                let effect = app.borrow_mut().services.recovery.set_enabled(enabled);
                if let desktop_services::recovery::RecoveryEffect::RemoveCopy(copy_id) = effect {
                    let _ = self.recovery_store.remove(&copy_id);
                }
            }
        }
    }

    /// Propagates the `files.autosave` preference to every open editor's `AutosaveMachine`.
    pub fn sync_autosave_preference(&mut self) {
        let enabled = self.autosave_enabled();
        for app in self.apps.values() {
            app.borrow_mut()
                .services
                .autosave
                .set_autosave_enabled(enabled);
        }
    }

    /// Brings the front editor to the canvas size and asks for a redraw.
    fn show_active(&self) {
        if let Some(app) = self.active_app() {
            let mut app = app.borrow_mut();
            let (width, height) = self.canvas_size;
            if app.canvas_area() != (width, height) {
                app.set_size(width, height);
            }
            app.dirty = true;
        }
    }

    /// Only the document in front keeps the scene its canvas shows.
    fn free_scenes(&self) {
        let front = self.registry.active_tab_id();
        for (_, app) in self.apps.iter().filter(|(id, _)| id.as_str() != front) {
            if let Ok(mut app) = app.try_borrow_mut() {
                app.render.forget_scenes();
            }
        }
    }

    /// A new canvas size from the window: the front editor follows now, the others on switch.
    pub fn set_canvas_size(&mut self, width: f64, height: f64) {
        self.canvas_size = (width, height);
        self.show_active();
        self.carry_pane_origins();
    }

    /// `carryCanvasOrigin`: the panes in front pan by how far their canvases moved since a pane
    /// of the same id last drew in this window.
    pub fn carry_pane_origins(&mut self) {
        if let Some(app) = self.active_app()
            && let Ok(mut app) = app.try_borrow_mut()
        {
            app.carry_pane_origins(&mut self.pane_origins);
        }
    }

    /// Copies each editor's name, dirty state and pages into its tab.
    pub fn sync_tabs(&mut self) {
        for (id, app) in &self.apps {
            app.borrow_mut().sync_services();
            let app = app.borrow();
            let pages = app.page_refs();
            let current = app.page_id.spelled();
            let dirty = app.has_unsaved_changes();
            let blank = app.is_blank();
            let loading = self.loading_path(id);
            let path = loading.map(str::to_owned).or_else(|| app.path.clone());
            let name = (path.is_some() || app.name.is_some()).then(|| app.document_name());
            let progress = loading.map(|_| 0.0);
            // The empty page behind the loading screen is not one of the file.
            if loading.is_some() {
                self.registry.set_tab_pages(id, Vec::new(), "");
            } else {
                self.registry.set_tab_pages(id, pages, &current);
            }
            if let Some(tab) = self.registry.get_tab_mut(id) {
                tab.preparation_progress = progress;
                tab.dirty = dirty;
                tab.blank = blank;
                if let Some(name) = name {
                    tab.name = name;
                }
                tab.path = path;
            }
        }
        self.free_scenes();
    }

    // -- tabs ---------------------------------------------------------------------------------

    /// `createHomeTab`: Home in front.
    pub fn show_home(&mut self) {
        self.registry.create_home_tab();
    }

    /// `openNewFileTab` (`+`, ⌘T): a New file tab (Home's layout) that still holds a blank
    /// editor document, as TS's `createEditorStore()` does for the picker behind it.
    pub fn open_new_file_tab(&mut self) -> Result<String, String> {
        let (width, height) = self.canvas_size;
        let mut app = App::blank(width, height, self.theme)?;
        self.seed_view_preferences(&mut app);
        let _ = app.services.recovery.set_enabled(self.recovery_enabled());
        app.services
            .autosave
            .set_autosave_enabled(self.autosave_enabled());
        let id = self.registry.open_new_file_tab();
        self.apps.insert(id.clone(), Rc::new(RefCell::new(app)));
        self.sync_tabs();
        self.show_active();
        Ok(id)
    }

    /// `createDocumentTab('design')`: a new empty design, in the New file tab's place when one
    /// is in front.
    pub fn new_design(&mut self) -> Result<String, String> {
        let (width, height) = self.canvas_size;
        let mut app = App::blank(width, height, self.theme)?;
        self.seed_view_preferences(&mut app);
        let _ = app.services.recovery.set_enabled(self.recovery_enabled());
        app.services
            .autosave
            .set_autosave_enabled(self.autosave_enabled());
        let id = self.registry.create_document_tab("design");
        self.apps.insert(id.clone(), Rc::new(RefCell::new(app)));
        self.sync_tabs();
        Ok(id)
    }

    /// `openFileInNewTab(path)`: the untouched empty design in front takes the file, otherwise
    /// a new tab does; the file goes first in the recent list.
    pub fn open_path(&mut self, path: &str) -> Result<String, String> {
        let id = self.reopen_path(path)?;
        self.remember_recent(path);
        Ok(id)
    }

    /// Opens a file of the last session. Nobody asked for it now, so the recent list stays as it is.
    pub fn reopen_path(&mut self, path: &str) -> Result<String, String> {
        let app = self.read_path(path)?;
        Ok(self.show_file(app))
    }

    /// Opens a file that another thread read.
    pub(crate) fn open_imported(&mut self, path: &str, file: &Imported) -> Result<String, String> {
        let (width, height) = self.canvas_size;
        let app = App::open_imported(path, file, width, height, self.theme)?;
        let app = self.with_preferences(app);
        let id = self.show_file(app);
        self.remember_recent(path);
        Ok(id)
    }

    /// The untouched empty design in front takes the file, otherwise a new tab does.
    fn show_file(&mut self, app: App) -> String {
        let id = match self.blank_in_front() {
            Some(id) => id,
            None => self.registry.create_tab(true),
        };
        self.apps.insert(id.clone(), Rc::new(RefCell::new(app)));
        self.sync_tabs();
        self.show_active();
        id
    }

    fn read_path(&self, path: &str) -> Result<App, String> {
        let (width, height) = self.canvas_size;
        let app = App::open(path, width, height, self.theme)?;
        Ok(self.with_preferences(app))
    }

    fn with_preferences(&self, mut app: App) -> App {
        self.seed_view_preferences(&mut app);
        let _ = app.services.recovery.set_enabled(self.recovery_enabled());
        app.services
            .autosave
            .set_autosave_enabled(self.autosave_enabled());
        app
    }

    /// The untouched empty design in front, which an opened file takes over.
    fn blank_in_front(&self) -> Option<String> {
        self.registry
            .active_tab()
            .filter(|tab| tab.is_document() && !self.is_loading(&tab.id))
            .map(|tab| tab.id.clone())
            .filter(|id| self.apps.get(id).is_some_and(|app| app.borrow().is_blank()))
    }

    /// Whether the tab waits for its file to be read (`tab.isPreparing`).
    pub fn is_loading(&self, tab_id: &str) -> bool {
        self.loading_path(tab_id).is_some()
    }

    fn loading_path(&self, tab_id: &str) -> Option<&str> {
        let mut loading = self.loading.iter();
        Some(&loading.find(|file| file.tab == tab_id)?.path)
    }

    /// The tab that waits for the file `is_it` knows.
    pub fn loading_tab(&self, is_it: impl Fn(&str) -> bool) -> Option<String> {
        let mut loading = self.loading.iter();
        let file = loading.find(|file| is_it(&file.path) && self.apps.contains_key(&file.tab))?;
        Some(file.tab.clone())
    }

    /// A tab under the file's name that shows nothing until [`Workspace::finish_loading`].
    pub fn begin_loading(&mut self, path: &str) -> Result<String, String> {
        let id = match self.blank_in_front() {
            Some(id) => id,
            None => self.new_design()?,
        };
        if let Some(app) = self.apps.get(&id) {
            let mut app = app.borrow_mut();
            app.name = Some(app_documents::files::document_name_from_fig_path(path));
            app.waits_for_file = true;
        }
        let reading = if imported::is_imported(path) {
            Reading::Beside(imported::start(path))
        } else {
            Reading::Here
        };
        self.loading.push(Loading {
            tab: id.clone(),
            path: path.to_owned(),
            reading,
        });
        self.sync_tabs();
        Ok(id)
    }

    /// Whether [`Workspace::finish_loading`] waits for no other thread.
    pub fn is_read(&mut self, tab_id: &str) -> bool {
        let gone = self.registry.get_tab(tab_id).is_none();
        let Some(file) = self.loading.iter_mut().find(|file| file.tab == tab_id) else {
            return true;
        };
        if let Reading::Beside(reading) = &file.reading
            && let Some(read) = imported::over(reading)
        {
            file.reading = Reading::Over(read);
        }
        gone || !matches!(file.reading, Reading::Beside(_))
    }

    /// Reads the file into its waiting tab; `None` when the tab was closed meanwhile. A file that
    /// cannot be read takes its tab with it.
    pub fn finish_loading(&mut self, tab_id: &str, path: &str) -> Option<Result<(), String>> {
        let waiting = self.loading.iter().position(|file| file.tab == tab_id);
        let reading = waiting.map(|at| self.loading.remove(at).reading);
        self.registry.get_tab(tab_id)?;
        let read = match reading {
            Some(Reading::Over(read)) => read.and_then(|file| {
                let (width, height) = self.canvas_size;
                App::open_imported(path, &file, width, height, self.theme)
                    .map(|app| self.with_preferences(app))
            }),
            _ => self.read_path(path),
        };
        Some(match read {
            Ok(app) => {
                self.apps
                    .insert(tab_id.to_owned(), Rc::new(RefCell::new(app)));
                self.sync_tabs();
                self.show_active();
                Ok(())
            }
            Err(error) => {
                self.remove_tab(tab_id);
                Err(error)
            }
        })
    }

    /// Opens a document the app carries, from its `.fig` bytes, in a new tab: it has a name but no
    /// file, and nothing to save.
    pub fn open_bytes(&mut self, name: &str, bytes: &[u8]) -> Result<String, String> {
        let (width, height) = self.canvas_size;
        let mut app = App::open_bytes(bytes, width, height, self.theme)?;
        app.name = Some(name.to_owned());
        self.seed_view_preferences(&mut app);
        let _ = app.services.recovery.set_enabled(self.recovery_enabled());
        app.services
            .autosave
            .set_autosave_enabled(self.autosave_enabled());
        let id = self.registry.create_tab(true);
        if let Some(tab) = self.registry.get_tab_mut(&id) {
            tab.name = name.to_owned();
        }
        self.apps.insert(id.clone(), Rc::new(RefCell::new(app)));
        self.sync_tabs();
        self.show_active();
        Ok(id)
    }

    /// Opens an example the app carries as `.pen` text: a document with a name and no file.
    pub fn open_pen_text(&mut self, name: &str, text: &str) -> Result<String, String> {
        let (width, height) = self.canvas_size;
        let mut app = App::open_pen_text(name, text, width, height, self.theme)?;
        self.seed_view_preferences(&mut app);
        let id = self.registry.create_tab(true);
        if let Some(tab) = self.registry.get_tab_mut(&id) {
            tab.name = name.to_owned();
        }
        self.apps.insert(id.clone(), Rc::new(RefCell::new(app)));
        self.sync_tabs();
        self.show_active();
        Ok(id)
    }

    pub fn switch_tab(&mut self, tab_id: &str) -> bool {
        let switched = self.registry.switch_tab(tab_id);
        if switched {
            self.show_active();
        }
        switched
    }

    /// ⌃Tab / ⌃⇧Tab: wraps around; Home counts.
    pub fn switch_adjacent(&mut self, step: i32) {
        self.registry.switch_adjacent_tab(step);
        self.show_active();
    }

    /// `closeTab(id)` up to the prompt: Home never closes, a New file tab and a clean document
    /// close at once, a document with unsaved changes asks first.
    pub fn request_close(&mut self, tab_id: &str) -> CloseRequest {
        let Some(tab) = self.registry.get_tab(tab_id) else {
            return CloseRequest::Done;
        };
        if tab.kind == TabKind::Home {
            return CloseRequest::Done;
        }
        let unsaved = self
            .apps
            .get(tab_id)
            .is_some_and(|app| app.borrow().has_unsaved_changes());
        if unsaved {
            return CloseRequest::Ask {
                tab_id: tab_id.to_owned(),
                name: tab.name.clone(),
            };
        }
        self.remove_tab(tab_id);
        CloseRequest::Done
    }

    /// `removeTab`: the tab and its editor go; a neighbour (or a new Home) comes to the front.
    pub fn remove_tab(&mut self, tab_id: &str) {
        let key = self.registry.window_document_id(tab_id);
        if self.registry.close_tab(tab_id) {
            crate::shell::agents::document_closed(&key);
            self.apps.remove(tab_id);
            self.show_active();
        }
    }

    // -- recent files -------------------------------------------------------------------------

    /// `preferences.files.recentLimit`.
    pub fn recent_limit(&self) -> usize {
        let limit = app_documents::resolve_recent_files_limit(
            self.preferences
                .preferences
                .get("files")
                .and_then(|files| files.get("recentLimit")),
        );
        usize::try_from(limit).unwrap_or(10)
    }

    /// The stored recent documents, cut to the limit (`useRecentFiles().documents`).
    pub fn recent_documents(&self) -> Vec<RecentDocument> {
        let stored = self
            .storage
            .get(RECENT_DOCUMENTS_STORAGE_KEY)
            .map(|raw| app_documents::read_stored_recent_documents(&raw))
            .unwrap_or_default();
        stored.into_iter().take(self.recent_limit()).collect()
    }

    fn store_recent(&mut self, documents: &[RecentDocument]) {
        let value = Value::Array(documents.iter().map(RecentDocument::to_json).collect());
        self.storage
            .set(RECENT_DOCUMENTS_STORAGE_KEY, &value.to_string());
    }

    /// `rememberRecentFile(path)`.
    pub fn remember_recent(&mut self, path: &str) {
        let next = app_documents::remember_recent_file(
            &self.recent_documents(),
            self.recent_limit(),
            path,
            &now_iso(),
        );
        self.store_recent(&next);
    }

    /// Clear Menu of the native Open Recent submenu.
    pub fn clear_recent(&mut self) {
        self.store_recent(&[]);
    }

    /// `forgetRecentDocuments(ids)` (the entry menu's Remove from recent).
    pub fn forget_recent(&mut self, ids: &[String]) {
        let next = app_documents::forget_recent_documents(
            &self.recent_documents(),
            self.recent_limit(),
            ids,
        );
        self.store_recent(&next);
    }

    /// `forgetRecentFile(path)`.
    pub fn forget_recent_file(&mut self, path: &str) {
        let ids: Vec<String> = self
            .recent_documents()
            .iter()
            .filter(|document| document.path() == Some(path))
            .map(|document| document.id().to_owned())
            .collect();
        self.forget_recent(&ids);
    }

    /// `pairdraw:home-files-sort`.
    pub fn recent_sort(&self) -> String {
        self.storage
            .get(RECENT_FILES_SORT_STORAGE_KEY)
            .map(Value::from)
            .filter(app_documents::recent::is_recent_files_sort)
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_else(|| DEFAULT_RECENT_FILES_SORT.to_owned())
    }

    /// Stored as the plain string, as `useLocalStorage` writes a string ref.
    pub fn set_recent_sort(&mut self, sort: &str) {
        self.storage.set(RECENT_FILES_SORT_STORAGE_KEY, sort);
    }

    /// A value of its own in the app's storage (`useLocalStorage(key)`).
    pub fn stored(&self, key: &str) -> Option<String> {
        self.storage.get(key)
    }

    pub fn store(&mut self, key: &str, value: &str) {
        self.storage.set(key, value);
    }

    /// `pairdraw:home-files-view`: `grid` or `list`.
    pub fn home_view(&self) -> String {
        self.storage
            .get(HOME_FILES_VIEW_STORAGE_KEY)
            .filter(|view| view == "grid" || view == "list")
            .unwrap_or_else(|| "grid".to_owned())
    }

    pub fn set_home_view(&mut self, view: &str) {
        self.storage.set(HOME_FILES_VIEW_STORAGE_KEY, view);
    }

    // -- preferences --------------------------------------------------------------------------

    /// Writes the app preferences (`pairdraw:preferences:v1`), theme and locale.
    pub fn store_preferences(&mut self) {
        let raw = self.preferences.preferences.to_string();
        self.storage.set(STORAGE_KEY, &raw);
        let theme = self.preferences.theme.clone();
        self.storage.set(THEME_STORAGE_KEY, &theme);
        let locale = self.preferences.locale.clone();
        self.storage.set(LOCALE_STORAGE_KEY, &locale);
    }

    /// Sets the preference at `path` (`["editing", "snapping", "geometry"]`) and stores the
    /// result after the schema's own parse, so a bad value never sticks.
    pub fn set_preference(&mut self, path: &[&str], value: Value) {
        let mut root = self.preferences.preferences.clone();
        let mut at = &mut root;
        for (index, key) in path.iter().enumerate() {
            let Some(object) = at.as_object_mut() else {
                return;
            };
            if index + 1 == path.len() {
                object.insert((*key).to_owned(), value);
                break;
            }
            at = object
                .entry((*key).to_owned())
                .or_insert_with(|| Value::Object(serde_json::Map::new()));
        }
        self.preferences.preferences = app_documents::parse_app_preferences(&root);
        self.store_preferences();
    }

    /// The preference at `path`.
    pub fn preference(&self, path: &[&str]) -> Option<&Value> {
        let mut at = &self.preferences.preferences;
        for key in path {
            at = at.get(*key)?;
        }
        Some(at)
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod system_locale_tests {
    use super::system_locale;

    #[test]
    fn an_unchosen_language_is_the_systems() {
        let of = |languages: &[&str]| system_locale(languages.iter().map(ToString::to_string));
        assert_eq!(of(&["id-ID"]), "id");
        assert_eq!(of(&["xx", "fr-CA"]), "fr");
        assert_eq!(of(&["C"]), "en");
        assert_eq!(of(&[]), "en");
    }
}
