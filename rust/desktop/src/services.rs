//! Desktop document services wiring for the native app (milestone 4, slice U5):
//!
//! - Per-document `AutosaveMachine`, `RecoveryMachine`, `OutsideWatch`, `DiskChangeGuard`,
//!   `FileFingerprint` and `SaveFailure` from `desktop-services`.
//! - Persistent `FileRecoveryStore` under `PAIRDRAW_DESKTOP_RECOVERY_DIR` (tests/isolation) or the
//!   platform app data folder (`desktop_services::app_data_dir`).
//! - OS keychain credentials through `desktop_services::credentials::CredentialStore` backed by
//!   `KeyringCredentialBackend` in GUI mode and an injectable `MemoryCredentialBackend` in headless
//!   mode and tests.
//! - MCP client installer store through `pairdraw_mcp_install::FsClientConfigStore` in GUI mode
//!   and an injectable store in headless mode and tests.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use desktop_services::autosave::{AutosaveMachine, SaveOutcome, SaveRequest};
use desktop_services::classify_write_error;
use desktop_services::credentials::{
    BackendError, CredentialBackend, CredentialStore, MemoryCredentialBackend,
};
use desktop_services::drafts::{DraftMachine, DraftStore, FileDraftStore};
use desktop_services::identity::DocumentSourceIdentity;
use desktop_services::recovery::{
    FileRecoveryStore, RecoveryEffect, RecoveryMachine, RecoverySnapshot, RecoverySnapshotInput,
    RecoverySnapshotMeta, RecoveryStore, listed_at_startup,
};
use desktop_services::save::{
    SaveFailure, StructuredWriteError, direct_save_format_for_source, save_failure_from_structured,
};
use desktop_services::watch::{
    AutosaveDiskCheck, DiskChangeAction, DiskChangeAnswer, DiskChangeChoice, DiskChangeGuard,
    FileFingerprint, OutsideWatch, OwnWrite, TAURI_WATCH_DELAY_MS, WatchOutcome,
    check_disk_fingerprint, read_file_fingerprint,
};
use desktop_services::{BUNDLE_IDENTIFIER, system_roots};
use js_json::Json;
use notify::event::{CreateKind, ModifyKind};
use notify::{EventKind, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use pairdraw_mcp_install::{
    FsClientConfigStore, MCPClientConfigStore, McpClientId, Program, mcp_clients,
};

static NEXT_RECOVERY_SEQ: AtomicU64 = AtomicU64::new(1);

/// Current Unix epoch time in milliseconds (`Date.now()`).
pub fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

/// Unique valid filename id for a document's recovery copy.
pub fn new_recovery_id() -> String {
    let seq = NEXT_RECOVERY_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("rec-{}-{}-{seq}", std::process::id(), now_epoch_ms().max(0))
}

/// Human-readable file size matching `formatStorageBytes`.
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.0} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.1} GB", b / GB)
    }
}

/// The `DocumentSourceIdentity` for an opened/saved local path.
pub fn source_identity_for_path(path: &str) -> DocumentSourceIdentity {
    let name = app_documents::files::document_name_from_fig_path(path);
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let handle_name = format!("{name}{ext}");
    DocumentSourceIdentity {
        handle_name: Some(handle_name),
        path: Some(path.to_owned()),
    }
}

/// Whether `path` can be saved back in place without asking for a new path.
pub fn can_save_in_place(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".fig") || lower.ends_with(".jam") {
        return direct_save_format_for_source(path, "fig").is_some();
    }
    if lower.ends_with(".pen") {
        return direct_save_format_for_source(path, "pen").is_some();
    }
    false
}

/// Resolves the recovery directory and roots: `PAIRDRAW_DESKTOP_RECOVERY_DIR` when set (for
/// child-process tests and isolated runs), else `$APPDATA/engineer.badry.pairdraw/recovery/`.
pub fn open_recovery_store() -> Option<FileRecoveryStore> {
    if let Some(dir) = std::env::var_os("PAIRDRAW_DESKTOP_RECOVERY_DIR") {
        let dir = PathBuf::from(dir);
        let roots = desktop_services::system_roots().ok()?;
        return Some(FileRecoveryStore::with_dir(roots, dir));
    }
    FileRecoveryStore::system().ok()
}

/// Persistent recovery store wrapper that silently handles missing/unavailable roots in tests.
///
/// The files are the store, so a clone is another handle on it.
#[derive(Clone, Default)]
pub struct RecoveryStoreHandle {
    store: Option<FileRecoveryStore>,
    /// Synthetic snapshots for `--shot recovery` without touching disk.
    override_list: Option<Vec<RecoverySnapshotMeta>>,
}

impl RecoveryStoreHandle {
    pub fn system() -> Self {
        Self {
            store: open_recovery_store(),
            override_list: None,
        }
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        let store = desktop_services::system_roots()
            .ok()
            .map(|roots| FileRecoveryStore::with_dir(roots, dir));
        Self {
            store,
            override_list: None,
        }
    }

    pub fn memory_only() -> Self {
        Self {
            store: None,
            override_list: None,
        }
    }

    pub fn with_preview_snapshots(snapshots: Vec<RecoverySnapshotMeta>) -> Self {
        Self {
            store: None,
            override_list: Some(snapshots),
        }
    }

    pub fn list_startup(&mut self, now_ms: f64) -> Vec<RecoverySnapshotMeta> {
        if let Some(list) = &self.override_list {
            return list
                .iter()
                .filter(|snapshot| listed_at_startup(snapshot, now_ms))
                .cloned()
                .collect();
        }
        let Some(store) = self.store.as_mut() else {
            return Vec::new();
        };
        store
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|snapshot| listed_at_startup(snapshot, now_ms))
            .collect()
    }

    pub fn list_all(&mut self) -> Vec<RecoverySnapshotMeta> {
        if let Some(list) = &self.override_list {
            return list.clone();
        }
        let Some(store) = self.store.as_mut() else {
            return Vec::new();
        };
        store.list().unwrap_or_default()
    }

    pub fn write(&mut self, input: RecoverySnapshotInput) -> std::io::Result<RecoverySnapshotMeta> {
        let Some(store) = self.store.as_mut() else {
            return Ok(desktop_services::recovery::recovery_snapshot_meta(
                &input,
                now_epoch_ms(),
            ));
        };
        store.write(input)
    }

    pub fn read(&mut self, id: &str) -> std::io::Result<Option<RecoverySnapshot>> {
        let Some(store) = self.store.as_mut() else {
            return Ok(None);
        };
        store.read(id)
    }

    /// The backup to offer for a file that just opened.
    pub fn take_file_backup(
        &mut self,
        identity: &DocumentSourceIdentity,
    ) -> Option<RecoverySnapshotMeta> {
        let store = self.store.as_mut()?;
        desktop_services::recovery::take_file_backup(identity, None, store)
            .ok()
            .flatten()
    }

    /// Deletes the backups of a file that was saved: they hold older changes than it does.
    pub fn remove_file_backups(&mut self, identity: &DocumentSourceIdentity) {
        if let Some(store) = self.store.as_mut() {
            let _ = desktop_services::recovery::remove_file_backups(identity, None, store);
        }
    }

    pub fn remove(&mut self, id: &str) -> std::io::Result<()> {
        if let Some(list) = self.override_list.as_mut() {
            list.retain(|item| item.id != id);
            return Ok(());
        }
        let Some(store) = self.store.as_mut() else {
            return Ok(());
        };
        store.remove(id)
    }

    pub fn dir(&self) -> Option<&Path> {
        self.store.as_ref().map(FileRecoveryStore::dir)
    }
}

/// Where new designs are kept until they are saved, shared by the app's windows.
pub type SharedDraftStore = std::rc::Rc<std::cell::RefCell<Box<dyn DraftStore>>>;

/// The drafts of this computer. An isolated run (`PAIRDRAW_DESKTOP_RECOVERY_DIR`) keeps none, so
/// it never lists or writes the person's own.
fn system_draft_store() -> Option<SharedDraftStore> {
    if std::env::var_os("PAIRDRAW_DESKTOP_RECOVERY_DIR").is_some() {
        return None;
    }
    let store: Box<dyn DraftStore> = Box::new(FileDraftStore::system().ok()?);
    Some(std::rc::Rc::new(std::cell::RefCell::new(store)))
}

/// Unique file name id for a new draft.
pub fn new_draft_id() -> String {
    let seq = NEXT_RECOVERY_SEQ.fetch_add(1, Ordering::Relaxed);
    format!(
        "draft-{}-{}-{seq}",
        std::process::id(),
        now_epoch_ms().max(0)
    )
}

/// Converts a `notify::EventKind` into the JSON shape `desktop_services::watch::watch_event_action`
/// expects (matching `tauri-plugin-fs` / `src/app/document/io/watch/targets.ts`).
fn notify_event_json(kind: &EventKind) -> Option<serde_json::Value> {
    match kind {
        EventKind::Modify(ModifyKind::Metadata(_)) => {
            Some(serde_json::json!({ "modify": { "kind": "metadata" } }))
        }
        EventKind::Modify(_) => Some(serde_json::json!({ "modify": { "kind": "data" } })),
        EventKind::Remove(_) => Some(serde_json::json!({ "remove": {} })),
        EventKind::Create(CreateKind::File | CreateKind::Any) => {
            Some(serde_json::json!({ "modify": { "kind": "data" } }))
        }
        _ => None,
    }
}

/// OS file watcher backed by `notify` 8.2.0 + `notify-debouncer-full` 0.6.0 with the TS app's
/// `TAURI_WATCH_DELAY_MS` (500 ms) debounce (`src/app/document/io/watch/targets.ts`).
pub struct FileWatcher {
    _debouncer: Debouncer<RecommendedWatcher, RecommendedCache>,
    rx: std::sync::mpsc::Receiver<serde_json::Value>,
    path: PathBuf,
}

impl FileWatcher {
    /// Starts watching `path`'s parent directory non-recursively so atomic replacements,
    /// renames/moves within the folder, and removals are all observed.
    pub fn start(path: &Path) -> Result<Self, String> {
        let canonical_parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let parent = std::fs::canonicalize(canonical_parent)
            .unwrap_or_else(|_| canonical_parent.to_path_buf());
        let canonical_target = parent.join(
            path.file_name()
                .ok_or_else(|| "file watcher: path has no file name".to_owned())?,
        );
        let target_name = path.file_name().map(std::ffi::OsStr::to_os_string);
        let (tx, rx) = std::sync::mpsc::channel();
        let mut debouncer = new_debouncer(
            std::time::Duration::from_millis(TAURI_WATCH_DELAY_MS),
            None,
            move |result: DebounceEventResult| {
                let Ok(events) = result else { return };
                for debounced in events {
                    let touches_target = target_name.as_ref().is_some_and(|name| {
                        debounced
                            .event
                            .paths
                            .iter()
                            .any(|p| p.file_name() == Some(name.as_os_str()))
                    });
                    // macOS FSEvents may coalesce a rename's `From` path away and emit only the
                    // destination as `Create(File)` or `Modify(Name(_))`; when a folder
                    // create/rename/remove event arrives and the watched file is no longer at its
                    // path, inspect it so `moved_path` resolves the move (or `Gone`).
                    let target_missing_on_rename = matches!(
                        debounced.event.kind,
                        EventKind::Create(CreateKind::File | CreateKind::Any)
                            | EventKind::Modify(ModifyKind::Name(_))
                            | EventKind::Remove(_)
                    ) && !canonical_target.exists();
                    if !touches_target && !target_missing_on_rename {
                        continue;
                    }
                    if let Some(json) = notify_event_json(&debounced.event.kind) {
                        let _ = tx.send(json);
                    }
                }
            },
        )
        .map_err(|error| format!("file watcher init: {error}"))?;
        debouncer
            .watch(&parent, RecursiveMode::NonRecursive)
            .map_err(|error| format!("file watcher watch {}: {error}", parent.display()))?;
        Ok(Self {
            _debouncer: debouncer,
            rx,
            path: path.to_path_buf(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Drains all debounced OS events without blocking.
    pub fn drain(&self) -> Vec<serde_json::Value> {
        let mut out = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            out.push(event);
        }
        out
    }
}

/// The pause before a recovery copy that could not be written is tried again.
const RECOVERY_RETRY_MS: u64 = 30_000;

/// Per-document lifecycle state for autosave, recovery, outside-change watching, and save errors.
pub struct DocumentServices {
    pub autosave: AutosaveMachine,
    pub recovery: RecoveryMachine,
    /// Keeps a new design as a draft; off until the window says there is a store for them.
    pub drafts: DraftMachine,
    draft_version: u64,
    pub watch: Option<OutsideWatch>,
    pub file_watcher: Option<FileWatcher>,
    pub disk_change: DiskChangeGuard,
    pub last_fingerprint: Option<FileFingerprint>,
    /// Another program wrote the file while it was read, before anything watched it.
    changed_while_read: bool,
    pub save_failure: Option<SaveFailure>,
    /// The document's file went away while it was open. Until it is saved again it asks before it
    /// closes, so it does not become a draft of its own accord.
    file_lost: bool,
    last_revision: u64,
    recovery_retry_at: Option<u64>,
    recovery_failure_told: bool,
    /// When `true`, autosave is armed even before the clock advances (used by `wait: autosave`).
    pub clock_ms: u64,
    /// When the clocks below were last brought up to date.
    synced_at: Instant,
    /// The span since the document's own last write, from the epoch time it was opened at. It runs
    /// with the service clock: setting the computer's clock changes neither.
    pub watch_clock_ms: i64,
}

/// What autosave finds instead of the file last read or written.
pub(crate) fn autosave_disk_check(last: Option<&FileFingerprint>, path: &str) -> AutosaveDiskCheck {
    check_disk_fingerprint(last, read_file_fingerprint(Path::new(path)).as_ref())
}

/// What a save finds instead of the file last read or written. A file whose folder is gone too, as
/// on a drive that was taken out, is left to the save to fail on, which says so.
pub(crate) fn disk_differs(
    last: Option<&FileFingerprint>,
    path: &str,
) -> Option<AutosaveDiskCheck> {
    let found = autosave_disk_check(last, path);
    let differs = match found {
        AutosaveDiskCheck::Proceed => false,
        AutosaveDiskCheck::DiskChange => true,
        AutosaveDiskCheck::FailClosed => Path::new(path)
            .parent()
            .is_some_and(std::path::Path::is_dir),
    };
    differs.then_some(found)
}

fn idle_drafts(version: u64) -> DraftMachine {
    let mut drafts = DraftMachine::new(version);
    drafts.set_enabled(false);
    drafts
}

impl DocumentServices {
    pub fn new_blank(revision: u64, recovery_enabled: bool, autosave_enabled: bool) -> Self {
        let mut autosave = AutosaveMachine::new(revision as f64);
        autosave.set_autosave_enabled(autosave_enabled);
        autosave.set_has_writable_source(false);
        let mut recovery = RecoveryMachine::new(new_recovery_id(), revision as i64);
        let _ = recovery.set_enabled(recovery_enabled);
        recovery.set_has_writable_source(false);
        recovery.set_file_source(None);
        recovery.set_has_changes(false);
        Self {
            autosave,
            recovery,
            drafts: idle_drafts(revision),
            draft_version: revision,
            watch: None,
            file_watcher: None,
            disk_change: DiskChangeGuard::new(),
            last_fingerprint: None,
            changed_while_read: false,
            save_failure: None,
            file_lost: false,
            last_revision: revision,
            recovery_retry_at: None,
            recovery_failure_told: false,
            synced_at: Instant::now(),
            clock_ms: 0,
            watch_clock_ms: now_epoch_ms(),
        }
    }

    pub fn new_for_path(
        path: &str,
        revision: u64,
        recovery_enabled: bool,
        autosave_enabled: bool,
    ) -> Self {
        let now_ms = now_epoch_ms();
        let writable = can_save_in_place(path);
        let mut autosave = AutosaveMachine::new(revision as f64);
        autosave.set_autosave_enabled(autosave_enabled);
        autosave.set_has_writable_source(writable);
        let mut recovery = RecoveryMachine::new(new_recovery_id(), revision as i64);
        let _ = recovery.set_enabled(recovery_enabled);
        recovery.set_has_writable_source(writable);
        recovery.set_file_source(Some(source_identity_for_path(path)));
        recovery.set_has_changes(false);
        let mut disk_change = DiskChangeGuard::new();
        // A document made from a file of another format is one of its own: what becomes of that file changes nothing.
        let followed = (!crate::imported::is_imported(path)).then(|| PathBuf::from(path));
        disk_change.follow(followed.as_ref().map(|_| path.to_owned()));
        let watch = followed.clone().map(|path| OutsideWatch::new(path, now_ms));
        let fingerprint = followed
            .as_deref()
            .and_then(desktop_services::watch::read_file_fingerprint);
        let file_watcher = followed.and_then(|path| FileWatcher::start(&path).ok());
        Self {
            autosave,
            recovery,
            drafts: idle_drafts(revision),
            draft_version: revision,
            watch,
            file_watcher,
            disk_change,
            last_fingerprint: fingerprint,
            changed_while_read: false,
            save_failure: None,
            file_lost: false,
            last_revision: revision,
            recovery_retry_at: None,
            recovery_failure_told: false,
            synced_at: Instant::now(),
            clock_ms: 0,
            watch_clock_ms: now_ms,
        }
    }

    /// Like [`Self::new_for_path`] for a document read from the file, which was `before` when the
    /// reading began.
    pub fn new_for_read(
        path: &str,
        before: Option<FileFingerprint>,
        revision: u64,
        recovery_enabled: bool,
        autosave_enabled: bool,
    ) -> Self {
        let mut services = Self::new_for_path(path, revision, recovery_enabled, autosave_enabled);
        if before.is_some() && services.last_fingerprint != before {
            services.last_fingerprint = before;
            services.changed_while_read = true;
        }
        services
    }

    /// Feeds any history revision advance into `AutosaveMachine` and `RecoveryMachine`.
    pub fn sync_revision(&mut self, revision: u64, has_unsaved: bool) {
        if revision == self.last_revision {
            return;
        }
        self.last_revision = revision;
        self.autosave
            .content_changed(revision as f64, self.clock_ms);
        self.recovery.set_has_changes(has_unsaved);
        self.recovery
            .content_changed(revision as i64, self.clock_ms);
    }

    /// Feeds a new version of the document into its `DraftMachine`.
    pub fn sync_draft(&mut self, version: u64) {
        if version != self.draft_version {
            self.draft_version = version;
            self.drafts.content_changed(version, self.clock_ms);
        }
    }

    /// Updates the document's services before a write starts.
    pub fn note_write_started(&mut self) {
        if let Some(watch) = self.watch.as_mut() {
            watch.note_write_started(self.watch_clock_ms);
        }
    }

    /// Updates the document's services after a successful write to `path`.
    pub fn note_saved(&mut self, path: &str, revision: u64) -> RecoveryEffect {
        self.note_written(path, revision, OwnWrite::at(Path::new(path)))
    }

    /// [`Self::note_saved`] of a write that ran elsewhere and left `write` there.
    pub(crate) fn note_written(
        &mut self,
        path: &str,
        revision: u64,
        write: OwnWrite,
    ) -> RecoveryEffect {
        let writable = can_save_in_place(path);
        let same_target = self
            .watch
            .as_ref()
            .is_some_and(|w| w.path() == Path::new(path));
        self.last_revision = revision;
        self.save_failure = None;
        self.file_lost = false;
        self.last_fingerprint = write.fingerprint;
        self.autosave.set_has_writable_source(writable);
        self.autosave.set_saved_version(revision as f64);
        self.autosave.begin_at(revision as f64);
        self.autosave.clear_save_failure();
        if let Some(watch) = self.watch.as_mut()
            && same_target
        {
            watch.record_own_write_as(self.watch_clock_ms, write);
            if self.file_watcher.is_none() {
                self.file_watcher = FileWatcher::start(Path::new(path)).ok();
            }
        } else {
            let watch_path = PathBuf::from(path);
            let mut watch = OutsideWatch::new(watch_path.clone(), self.watch_clock_ms);
            watch.record_own_write_as(self.watch_clock_ms, write);
            self.watch = Some(watch);
            self.file_watcher = FileWatcher::start(&watch_path).ok();
        }
        self.disk_change.follow(Some(path.to_owned()));
        self.recovery.set_has_writable_source(writable);
        self.recovery
            .set_file_source(Some(source_identity_for_path(path)));
        self.recovery.set_has_changes(false);
        self.recovery.mark_protected(revision as i64)
    }

    /// Updates the document's services after a failed write.
    pub fn note_save_failed(&mut self, error: &desktop_services::WriteDocumentError) {
        let failure = save_failure_from_structured(StructuredWriteError {
            code: error.code,
            message: error.message.clone(),
        });
        self.save_failure = Some(failure.clone());
        self.autosave.set_save_failure(Some(failure));
    }

    /// The draft of a new design could not be written: it shows as a failed save does.
    pub fn note_draft_failed(&mut self, error: &std::io::Error) {
        self.note_save_failed(&classify_write_error(Path::new(""), error));
    }

    /// The draft holds the changes again.
    pub fn note_draft_kept(&mut self) {
        self.save_failure = None;
        self.autosave.clear_save_failure();
    }

    /// The document could not be turned into a file: it stops autosave and shows as a failed write
    /// does.
    pub fn note_encode_failed(&mut self, error: &str) {
        let failure = SaveFailure {
            code: None,
            error: error.to_owned(),
        };
        self.save_failure = Some(failure.clone());
        self.autosave.set_save_failure(Some(failure));
    }

    /// `followMovedFile`: what is kept of the file goes by its new name from here on.
    fn follow_moved(&mut self, path: &str) {
        let next = PathBuf::from(path);
        let writable = can_save_in_place(path);
        self.watch = Some(OutsideWatch::new(next.clone(), self.watch_clock_ms));
        // A rename leaves what was last read as it was: a change that came with it still counts.
        if self.last_fingerprint.is_none() {
            self.last_fingerprint = read_file_fingerprint(&next);
        }
        self.file_watcher = FileWatcher::start(&next).ok();
        self.disk_change.follow(Some(path.to_owned()));
        self.autosave.set_has_writable_source(writable);
        self.recovery.set_has_writable_source(writable);
        self.recovery
            .set_file_source(Some(source_identity_for_path(path)));
    }

    /// `leaveMissingFile`: the document has no file any more.
    fn leave_missing(&mut self) {
        self.file_lost = true;
        self.watch = None;
        self.last_fingerprint = None;
        self.file_watcher = None;
        self.disk_change.follow(None);
        self.autosave.set_has_writable_source(false);
        self.recovery.set_has_writable_source(false);
        self.recovery.set_file_source(None);
    }

    /// Whether the file is not the one last read or written, such as just before a save writes
    /// over it.
    pub fn disk_differs(&self, path: &str) -> bool {
        disk_differs(self.last_fingerprint.as_ref(), path).is_some()
    }

    /// Whether the document's file was there and is not any more.
    pub fn file_missing(&self) -> bool {
        self.last_fingerprint.is_some()
            && self.watch.as_ref().is_some_and(|watch| {
                std::fs::metadata(watch.path())
                    .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
            })
    }

    pub fn file_lost(&self) -> bool {
        self.file_lost
    }

    /// Looks at the disk now instead of when the system reports a change.
    pub fn look_at_disk(&mut self) -> WatchOutcome {
        let outcome = self
            .watch
            .as_mut()
            .map_or(WatchOutcome::None, OutsideWatch::look);
        self.follow_outcome(&outcome);
        outcome
    }

    fn follow_outcome(&mut self, outcome: &WatchOutcome) {
        match outcome {
            WatchOutcome::None | WatchOutcome::DiskChange => {}
            WatchOutcome::Moved(new_path) => self.follow_moved(new_path),
            WatchOutcome::Gone => self.leave_missing(),
        }
    }

    /// Reports the result of an autosave write back to `AutosaveMachine`. Returns the save asked
    /// for meanwhile, which has to run now.
    pub fn autosave_finished(&mut self, outcome: SaveOutcome) -> Option<SaveRequest> {
        self.autosave.save_finished(outcome)
    }

    /// Drains debounced OS file events from `notify` and routes them through `OutsideWatch`.
    /// Never polls `stat()` when no OS event arrived.
    pub fn drain_watch_events(&mut self) -> Vec<WatchOutcome> {
        if std::mem::take(&mut self.changed_while_read) {
            return vec![WatchOutcome::DiskChange];
        }
        let Some(events) = self.file_watcher.as_ref().map(FileWatcher::drain) else {
            return Vec::new();
        };
        if events.is_empty() {
            return Vec::new();
        }
        let mut outcomes = Vec::new();
        for event in events {
            let outcome = match self.watch.as_mut() {
                Some(watch) => watch.handle_event(&event, self.watch_clock_ms),
                None => WatchOutcome::None,
            };
            self.follow_outcome(&outcome);
            if outcome != WatchOutcome::None {
                outcomes.push(outcome);
            }
        }
        // A file deleted right after a save is reported among the events of that save.
        if self.file_missing() {
            let outcome = self.look_at_disk();
            if outcome != WatchOutcome::None {
                outcomes.push(outcome);
            }
        }
        outcomes
    }

    /// Inspects `path` for an outside change (from a forced check in flows/tests or autosave
    /// fingerprint mismatch).
    pub fn inspect_outside_change(
        &mut self,
        path: &str,
        has_unsaved: bool,
        document_name: &str,
        force_modify: bool,
    ) -> DiskChangeAction {
        let current = read_file_fingerprint(Path::new(path));
        let changed = force_modify
            || match (self.last_fingerprint, current) {
                (Some(last), Some(now)) => now.mtime_ms != last.mtime_ms || now.size != last.size,
                (Some(_), None) => true,
                _ => false,
            };
        if !changed {
            return DiskChangeAction::None;
        }
        let event = if current.is_some() {
            serde_json::json!({ "modify": { "kind": "data" } })
        } else {
            serde_json::json!({ "remove": {} })
        };
        let watch_outcome = match self.watch.as_mut() {
            Some(watch) => watch.handle_event(&event, self.watch_clock_ms),
            None => WatchOutcome::DiskChange,
        };
        match watch_outcome {
            WatchOutcome::DiskChange => self.disk_change.on_disk_change(has_unsaved, document_name),
            WatchOutcome::Moved(new_path) => {
                self.watch = Some(OutsideWatch::new(
                    PathBuf::from(&new_path),
                    self.watch_clock_ms,
                ));
                DiskChangeAction::None
            }
            WatchOutcome::Gone | WatchOutcome::None => DiskChangeAction::None,
        }
    }

    /// Answers an open disk-change question. On `KeepMine`, adopts the current disk fingerprint
    /// so autosave and polling do not re-prompt for this same change (T9), without arming the
    /// own-write ignore window (TS `guard.ts`: `onKeepMine` does not update `lastWriteTime`).
    pub fn answer_disk_change(&mut self, path: &str, choice: DiskChangeChoice) -> DiskChangeAnswer {
        let answer = self.disk_change.answer(choice);
        if answer == DiskChangeAnswer::KeepMine {
            self.last_fingerprint = read_file_fingerprint(Path::new(path));
        }
        answer
    }

    /// Advances both monotonic and wall-watch clocks by `delta_ms`.
    pub fn advance_clock(&mut self, delta_ms: u64) {
        self.clock_ms = self.clock_ms.saturating_add(delta_ms);
        self.watch_clock_ms = self.watch_clock_ms.saturating_add(delta_ms as i64);
    }

    /// Brings the clocks up to `now` in live GUI sessions.
    pub fn sync_clock(&mut self, now: Instant) {
        let passed = now.saturating_duration_since(self.synced_at).as_millis() as u64;
        // What is left of a millisecond counts the next time.
        self.synced_at += Duration::from_millis(passed);
        self.advance_clock(passed);
    }

    /// The copy of the changes was not written: it is tried again after a pause. Returns whether
    /// it is the first failure since a copy was written, the one to tell.
    pub fn note_recovery_failed(&mut self) -> bool {
        self.recovery_retry_at = Some(self.clock_ms.saturating_add(RECOVERY_RETRY_MS));
        !std::mem::replace(&mut self.recovery_failure_told, true)
    }

    pub fn note_recovery_written(&mut self) {
        self.recovery_retry_at = None;
        self.recovery_failure_told = false;
    }

    /// What the recovery copy owes now.
    pub fn tick_recovery(&mut self) -> RecoveryEffect {
        if self
            .recovery_retry_at
            .is_some_and(|due| self.clock_ms >= due)
        {
            self.recovery_retry_at = None;
            return self.recovery.persist_now();
        }
        self.recovery.tick(self.clock_ms)
    }
}

/// Object-safe wrapper around `Box<dyn CredentialBackend + Send>`.
pub struct DynCredentialBackend(pub Box<dyn CredentialBackend + Send>);

impl CredentialBackend for DynCredentialBackend {
    fn exists(&self, account: &str) -> Result<bool, BackendError> {
        self.0.exists(account)
    }

    fn read(&self, account: &str) -> Result<Option<String>, BackendError> {
        self.0.read(account)
    }

    fn write(&self, account: &str, value: &str) -> Result<(), BackendError> {
        self.0.write(account, value)
    }

    fn remove(&self, account: &str) -> Result<(), BackendError> {
        self.0.remove(account)
    }
}

pub type SharedCredentialStore = Arc<Mutex<CredentialStore<DynCredentialBackend>>>;

/// Opens the OS keychain credential store (`engineer.badry.pairdraw.credentials`).
pub fn system_credential_store() -> SharedCredentialStore {
    let backend = desktop_services::keychain::KeyringCredentialBackend::new();
    Arc::new(Mutex::new(CredentialStore::new(DynCredentialBackend(
        Box::new(backend),
    ))))
}

/// In-memory credential store for headless tests and screenshots.
pub fn memory_credential_store() -> SharedCredentialStore {
    Arc::new(Mutex::new(CredentialStore::new(DynCredentialBackend(
        Box::new(MemoryCredentialBackend::new()),
    ))))
}

/// In-memory credential store that always fails with `error` (tests & shots).
pub fn failing_credential_store(error: BackendError) -> SharedCredentialStore {
    Arc::new(Mutex::new(CredentialStore::new(DynCredentialBackend(
        Box::new(MemoryCredentialBackend::with_failure(error)),
    ))))
}

pub type SharedMcpClientStore = Arc<Mutex<Box<dyn MCPClientConfigStore + Send>>>;

/// The MCP stdio program of this build: the one its package puts beside the app, and the copy
/// clients start, in the app's local data folder.
pub fn system_mcp_program() -> Option<Program> {
    let source = std::env::current_exe().ok().and_then(|exe| {
        let app = exe.file_stem()?.to_string_lossy().to_lowercase();
        // The app that stands beside the released one (`pairdraw-native`, "Pairdraw Native") has
        // a program of its own name: both packages put theirs into one folder on Linux.
        let name = if app.contains("native") {
            "pairdraw-native-mcp"
        } else {
            "pairdraw-mcp"
        };
        Some(
            exe.parent()?
                .join(format!("{name}{}", std::env::consts::EXE_SUFFIX)),
        )
    });
    let roots = system_roots().ok()?;
    Some(Program::new(
        source,
        roots.local_data.join(BUNDLE_IDENTIFIER).join("bin"),
    ))
}

/// Opens the system MCP client config store (reads/writes real agent config files).
pub fn system_mcp_client_store()
-> Result<SharedMcpClientStore, pairdraw_mcp_install::MCPClientFileError> {
    let store = FsClientConfigStore::system()?;
    let store = match system_mcp_program() {
        Some(program) => store.with_program(program),
        None => store,
    };
    Ok(Arc::new(Mutex::new(Box::new(store))))
}

/// Renews the copy of the MCP program that clients start, after an update or a move of the app.
pub fn keep_mcp_program() {
    std::thread::spawn(|| {
        if let Some(program) = system_mcp_program()
            && let Err(error) = program.publish()
            // A build from source has none.
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("[MCP] the program for clients was not updated: {error}");
        }
    });
}

/// The stores the windows of the app have in common: a pause of the keychain in one window, and the
/// retry that ends it, hold for all.
#[derive(Clone)]
pub struct AppStores {
    pub recovery: RecoveryStoreHandle,
    /// `None` where new designs are not kept as drafts.
    pub drafts: Option<SharedDraftStore>,
    pub credentials: SharedCredentialStore,
    /// `None` when the agents' config files cannot be found on this computer.
    pub mcp_clients: Option<SharedMcpClientStore>,
    pub diagnostics: crate::diagnostics_events::SharedDiagnostics,
}

impl AppStores {
    pub fn system() -> Self {
        AppStores {
            recovery: RecoveryStoreHandle::system(),
            drafts: system_draft_store(),
            credentials: system_credential_store(),
            mcp_clients: system_mcp_client_store().ok(),
            diagnostics: Default::default(),
        }
    }
}

/// In-memory MCP client config store for headless tests and screenshots.
pub struct MemoryMcpClientStore {
    configs: BTreeMap<McpClientId, (bool, String, Option<String>)>,
    fail_write: BTreeMap<McpClientId, String>,
}

impl MemoryMcpClientStore {
    pub fn empty() -> Self {
        Self {
            configs: BTreeMap::new(),
            fail_write: BTreeMap::new(),
        }
    }

    /// A realistic fixture showing added, absent, not-installed, custom, manual and failed states.
    pub fn preview() -> Self {
        let mut store = Self::empty();
        for client in mcp_clients() {
            let entry = match client.id {
                McpClientId::ClaudeCode => (
                    true,
                    "~/.claude.json".to_owned(),
                    Some(r#"{"mcpServers":{"pairdraw":{"command":"pairdraw-mcp"}}}"#.to_owned()),
                ),
                McpClientId::ClaudeDesktop => (
                    true,
                    "~/Library/Application Support/Claude/claude_desktop_config.json".to_owned(),
                    Some(r#"{"mcpServers":{}}"#.to_owned()),
                ),
                McpClientId::Codex => (
                    true,
                    "~/.codex/config.toml".to_owned(),
                    Some("[mcp_servers.pairdraw]\ncommand = \"pairdraw-mcp\"\n".to_owned()),
                ),
                McpClientId::Cursor => (
                    true,
                    "~/.cursor/mcp.json".to_owned(),
                    Some(r#"{"mcpServers":{"pairdraw":{"command":"custom-mcp"}}}"#.to_owned()),
                ),
                McpClientId::VsCode => (
                    true,
                    "~/Library/Application Support/Code/User/mcp.json".to_owned(),
                    Some("{ bad json".to_owned()),
                ),
                _ => (false, format!("~/.{}/mcp.json", client.id.as_str()), None),
            };
            store.configs.insert(client.id, entry);
        }
        store
            .fail_write
            .insert(McpClientId::ClaudeDesktop, "write-failed".to_owned());
        store
    }

    pub fn set_client(
        &mut self,
        id: McpClientId,
        installed: bool,
        display_path: String,
        content: Option<String>,
    ) {
        self.configs.insert(id, (installed, display_path, content));
    }

    pub fn set_write_error(&mut self, id: McpClientId, reason: Option<String>) {
        match reason {
            Some(reason) => {
                self.fail_write.insert(id, reason);
            }
            None => {
                self.fail_write.remove(&id);
            }
        }
    }
}

fn u16s(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

impl MCPClientConfigStore for MemoryMcpClientStore {
    fn read(&mut self, client: McpClientId) -> Result<Json, String> {
        let Some((installed, display_path, content)) = self.configs.get(&client) else {
            return Ok(Json::Obj(vec![
                (
                    u16s("displayPath"),
                    Json::Str(u16s(&format!("~/.{}/mcp.json", client.as_str()))),
                ),
                (u16s("installed"), Json::Bool(false)),
                (u16s("content"), Json::Null),
            ]));
        };
        Ok(Json::Obj(vec![
            (u16s("displayPath"), Json::Str(u16s(display_path))),
            (u16s("installed"), Json::Bool(*installed)),
            (
                u16s("content"),
                content
                    .as_deref()
                    .map_or(Json::Null, |s| Json::Str(u16s(s))),
            ),
        ]))
    }

    fn write(
        &mut self,
        client: McpClientId,
        _enabled: bool,
        content: &str,
        expected: Option<&str>,
    ) -> Result<Json, String> {
        if let Some(error) = self.fail_write.get(&client) {
            return Err(error.clone());
        }
        let Some((installed, display_path, existing)) = self.configs.get_mut(&client) else {
            return Err("not-installed".to_owned());
        };
        if !*installed {
            return Err("not-installed".to_owned());
        }
        if existing.as_deref() != expected {
            return Err("changed".to_owned());
        }
        let backup = if existing.is_some() {
            Some(format!("{display_path}.pairdraw.bak"))
        } else {
            None
        };
        *existing = Some(content.to_owned());
        Ok(Json::Obj(vec![(
            u16s("backup"),
            backup.as_deref().map_or(Json::Null, |s| Json::Str(u16s(s))),
        )]))
    }
}

pub fn memory_mcp_client_store(store: MemoryMcpClientStore) -> SharedMcpClientStore {
    Arc::new(Mutex::new(Box::new(store)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_like_storage_ui() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn can_save_in_place_checks_fig_jam_and_pen() {
        assert!(can_save_in_place("/tmp/a.fig"));
        assert!(can_save_in_place("/tmp/a.jam"));
        assert!(can_save_in_place("/tmp/a.pen"));
        assert!(!can_save_in_place("/tmp/a.drawio"));
    }
}
