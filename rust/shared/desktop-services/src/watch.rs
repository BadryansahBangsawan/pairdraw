//! Outside change detection for the open file, ported from `src/app/document/io/watch/`
//! (persistence.md R32-R34, R39, T6, T9, T11) and `desktop/src/files/identity.rs`.
//!
//! The event source (notify on the parent folder) is the app's; this module decides what each
//! event means: ignore metadata-only changes, ignore our own writes (the 1000 ms window, kept for
//! parity, plus the fingerprint our rename produced), inspect the disk, follow a rename by
//! identity, and ask Reload / Keep mine when the document has unsaved edits.

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::identity::{file_identity, moved_path};

/// Events within this span of our own last write are ignored (R32, T6).
pub const RECENT_WRITE_MS: i64 = 1000;
/// The desktop watcher's debounce delay (`delayMs: 500`, R32).
pub const TAURI_WATCH_DELAY_MS: u64 = 500;
/// Browser file handle polling; not used by the native app (R35).
pub const BROWSER_POLL_MS: u64 = 2000;

/// What an event from the desktop watcher calls for: a decision, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchAction {
    Inspect,
    Ignore,
}

/// `watchEventAction` (targets.ts): the raw event `type` value from notify.
pub fn watch_event_action(event: &Value) -> WatchAction {
    let Some(object) = event.as_object() else {
        return WatchAction::Ignore;
    };
    if let Some(modify) = object.get("modify") {
        let Some(modify_object) = modify.as_object() else {
            return WatchAction::Ignore;
        };
        let Some(kind) = modify_object.get("kind") else {
            return WatchAction::Ignore;
        };
        // macOS rewrites a file's metadata, such as its last-used date, when it is opened; only a
        // change to its contents or its name means the document on screen is out of date.
        if kind.as_str() == Some("metadata") {
            return WatchAction::Ignore;
        }
        return WatchAction::Inspect;
    }
    if object.contains_key("remove") {
        return WatchAction::Inspect;
    }
    WatchAction::Ignore
}

/// What the watcher reports once it inspected the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchOutcome {
    /// Nothing to do: ignored event, our own write, a recent event, or a read error.
    None,
    /// The file is present at the path: a disk change to offer reload for.
    DiskChange,
    /// The file was renamed within its folder and sits at this path now.
    Moved(String),
    /// The file is gone from where it was: deleted, or moved where it cannot be found.
    Gone,
}

/// A file's modification time (milliseconds, T11) and size, as `stat` reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileFingerprint {
    pub mtime_ms: i64,
    pub size: u64,
}

fn metadata_mtime_ms(metadata: &fs::Metadata) -> Option<i64> {
    crate::time::system_time_ms(metadata.modified().ok()?)
}

/// R14 / T11: the fingerprint of a file at a path, at the millisecond `stat` reports, or `None`
/// when the stat fails or carries no modification time.
pub fn read_file_fingerprint(path: &Path) -> Option<FileFingerprint> {
    let metadata = fs::metadata(path).ok()?;
    let mtime_ms = metadata_mtime_ms(&metadata)?;
    Some(FileFingerprint {
        mtime_ms,
        size: metadata.len(),
    })
}

/// What autosave does with the file's fingerprint before writing (R14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutosaveDiskCheck {
    /// No fingerprint was taken when the file opened, or the current one matches: write.
    Proceed,
    /// A file that had a fingerprint cannot be read now: skip without prompting (fail closed).
    FailClosed,
    /// The file's mtime or size changed: raise the disk-change flow instead of writing.
    DiskChange,
}

/// R14: compares the fingerprint taken at open or the last save with the one read now.
pub fn check_disk_fingerprint(
    last: Option<&FileFingerprint>,
    current: Option<&FileFingerprint>,
) -> AutosaveDiskCheck {
    let Some(last) = last else {
        return AutosaveDiskCheck::Proceed;
    };
    let Some(current) = current else {
        return AutosaveDiskCheck::FailClosed;
    };
    if current.mtime_ms != last.mtime_ms || current.size != last.size {
        AutosaveDiskCheck::DiskChange
    } else {
        AutosaveDiskCheck::Proceed
    }
}

/// What our own last write left on disk: the identity and fingerprint its rename produced (§2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnWriteMark {
    pub identity: String,
    pub fingerprint: Option<FileFingerprint>,
}

/// A file as this app's own write left it. Read where the write runs, as soon as its rename landed:
/// what another program writes after that is not ours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnWrite {
    identity: Option<String>,
    pub fingerprint: Option<FileFingerprint>,
}

impl OwnWrite {
    pub fn at(path: &Path) -> Self {
        Self {
            identity: file_identity(path).ok().flatten(),
            fingerprint: read_file_fingerprint(path),
        }
    }
}

/// The desktop watcher state for one open file (R32-R33).
#[derive(Clone, Debug)]
pub struct OutsideWatch {
    path: PathBuf,
    identity: Option<String>,
    /// The file's fingerprint when it was last looked at.
    fingerprint: Option<FileFingerprint>,
    last_write_time_ms: i64,
    own_write: Option<OwnWriteMark>,
    stopped: bool,
    inspecting: bool,
}

impl OutsideWatch {
    /// Starts watching `path`: records the file's identity once, as the TS watcher does. After a
    /// rename the old path is gone, so the identity is the only way to recognize the same file.
    pub fn new(path: PathBuf, current_ms: i64) -> Self {
        let identity = file_identity(&path).ok().flatten();
        Self::with_identity(path, identity, current_ms)
    }

    /// Like [`Self::new`] with a known identity (tests, and a watcher restarted after a save).
    pub fn with_identity(path: PathBuf, identity: Option<String>, current_ms: i64) -> Self {
        Self {
            fingerprint: read_file_fingerprint(&path),
            path,
            identity,
            last_write_time_ms: current_ms - RECENT_WRITE_MS,
            own_write: None,
            stopped: false,
            inspecting: false,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn identity(&self) -> Option<&str> {
        self.identity.as_deref()
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    pub fn stop(&mut self) {
        self.stopped = true;
    }

    /// R32: `setLastWriteTime(Date.now())` before a write and again after the rename.
    pub fn note_write_started(&mut self, current_ms: i64) {
        self.last_write_time_ms = current_ms;
    }

    /// R32 / §2: records the write after the rename landed: refreshes the ignore window and the
    /// fingerprint the rename produced, which ignores our own event even after the window ends.
    pub fn record_own_write(&mut self, current_ms: i64) {
        self.record_own_write_as(current_ms, OwnWrite::at(&self.path));
    }

    /// [`OutsideWatch::record_own_write`] of a write that ran elsewhere.
    pub fn record_own_write_as(&mut self, current_ms: i64, write: OwnWrite) {
        self.last_write_time_ms = current_ms;
        if let Some(identity) = write.identity {
            self.fingerprint = write.fingerprint;
            self.own_write = Some(OwnWriteMark {
                identity: identity.clone(),
                fingerprint: write.fingerprint,
            });
            self.identity = Some(identity);
        } else {
            self.own_write = None;
        }
    }

    /// Handles one watcher event at `now_ms` (the event source's debounce has already run).
    pub fn handle_event(&mut self, event: &Value, now_ms: i64) -> WatchOutcome {
        if self.stopped || watch_event_action(event) == WatchAction::Ignore {
            return WatchOutcome::None;
        }
        if now_ms.wrapping_sub(self.last_write_time_ms) < RECENT_WRITE_MS {
            return WatchOutcome::None;
        }
        if self.inspecting {
            return WatchOutcome::None;
        }
        self.inspecting = true;
        let outcome = self.inspect();
        self.inspecting = false;
        outcome
    }

    /// Looks at the disk now, whatever this document wrote last: the span that ignores its own
    /// events also covers what another program does right after.
    pub fn look(&mut self) -> WatchOutcome {
        if self.stopped {
            return WatchOutcome::None;
        }
        self.inspect()
    }

    fn inspect(&mut self) -> WatchOutcome {
        let present = match file_identity(&self.path) {
            Ok(present) => present,
            // The TS watcher warns and keeps watching; the event is dropped.
            Err(_) => return WatchOutcome::None,
        };
        if let Some(present) = present {
            let fingerprint = read_file_fingerprint(&self.path);
            self.fingerprint = fingerprint;
            if let Some(own) = &self.own_write
                && own.identity == present
                && own.fingerprint.is_some()
                && own.fingerprint == fingerprint
            {
                // The rename we made produced this event: follow the new file, do not raise a
                // disk-change question.
                self.identity = Some(present);
                return WatchOutcome::None;
            }
            // An atomic replace changes the file behind the same path; the new file is the one to
            // follow from here on.
            self.identity = Some(present);
            return WatchOutcome::DiskChange;
        }
        let moved = match &self.identity {
            Some(identity) => moved_path(&self.path, identity, self.fingerprint.as_ref())
                .ok()
                .flatten(),
            None => None,
        };
        self.stopped = true;
        match moved {
            Some(path) => WatchOutcome::Moved(path),
            None => WatchOutcome::Gone,
        }
    }
}

/// R34: what a disk change does to a document (guard.ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskChangeChoice {
    Reload,
    Ignore,
}

/// The decision the guard returns to the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiskChangeAction {
    /// Nothing to do.
    None,
    /// The document has no unsaved edits: reload it at once.
    Reload,
    /// Ask the person Reload / Keep mine for this document.
    Ask { document_name: String },
}

/// The answer to the open question (guard.ts `onDiskChange` after `await`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskChangeAnswer {
    /// No question is open, or it was withdrawn; the answer means nothing.
    None,
    Reload,
    /// Keep mine: the app adopts the new fingerprint, so the next save overwrites the outside
    /// change with no second question (T9).
    KeepMine,
}

/// R34: the disk-change guard of one document. A document without unsaved edits reloads at once;
/// one with unsaved edits asks first. While a question is open, autosave waits (`is_pending`).
#[derive(Clone, Debug, Default)]
pub struct DiskChangeGuard {
    pending: Option<u64>,
    next_id: u64,
    target: Option<String>,
}

impl DiskChangeGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns what a disk change calls for. Further changes while a question is open are
    /// answered by the same choice.
    pub fn on_disk_change(
        &mut self,
        has_unsaved_changes: bool,
        document_name: &str,
    ) -> DiskChangeAction {
        if self.pending.is_some() {
            return DiskChangeAction::None;
        }
        if !has_unsaved_changes {
            return DiskChangeAction::Reload;
        }
        self.next_id += 1;
        self.pending = Some(self.next_id);
        DiskChangeAction::Ask {
            document_name: document_name.to_owned(),
        }
    }

    /// Answers the open question. A withdrawn question was cleared before it was answered, and
    /// its answer means nothing.
    pub fn answer(&mut self, choice: DiskChangeChoice) -> DiskChangeAnswer {
        if self.pending.take().is_none() {
            return DiskChangeAnswer::None;
        }
        match choice {
            DiskChangeChoice::Reload => DiskChangeAnswer::Reload,
            DiskChangeChoice::Ignore => DiskChangeAnswer::KeepMine,
        }
    }

    /// Drops the open question unanswered, such as when the document closes or saves elsewhere.
    /// The withdrawn answer means nothing.
    pub fn withdraw(&mut self) {
        self.pending = None;
    }

    /// Records the file the document now watches. A question about another file, such as the one
    /// it followed before Save As elsewhere, is withdrawn.
    pub fn follow(&mut self, next: Option<String>) {
        if next != self.target {
            self.withdraw();
        }
        self.target = next;
    }

    /// Whether a question is open; autosave waits for it so it never overwrites the change.
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }
}

/// `src/app/document/io/watch/prompt.ts`: tabs ask one at a time; the oldest question shows.
#[derive(Clone, Debug, Default)]
pub struct DiskChangeQueue {
    queue: VecDeque<(u64, String)>,
    next_id: u64,
}

impl DiskChangeQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ask(&mut self, document_name: &str) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.queue.push_back((id, document_name.to_owned()));
        id
    }

    /// The question the dialog shows: the oldest document still waiting for an answer.
    pub fn current(&self) -> Option<(u64, &str)> {
        self.queue.front().map(|(id, name)| (*id, name.as_str()))
    }

    /// Answers the question the dialog shows.
    pub fn answer(&mut self, choice: DiskChangeChoice) -> Option<(u64, DiskChangeChoice)> {
        self.queue.pop_front().map(|(id, _)| (id, choice))
    }

    /// Withdraws a question; withdrawing answers it with `ignore`.
    pub fn withdraw(&mut self, id: u64) -> bool {
        let Some(index) = self.queue.iter().position(|(queued, _)| *queued == id) else {
            return false;
        };
        self.queue.remove(index);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::SaveFailure;
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("pairdraw-watch-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn event_action_ignores_metadata_and_unknown_shapes() {
        assert_eq!(watch_event_action(&json!(null)), WatchAction::Ignore);
        assert_eq!(watch_event_action(&json!("modify")), WatchAction::Ignore);
        assert_eq!(watch_event_action(&json!({})), WatchAction::Ignore);
        assert_eq!(
            watch_event_action(&json!({"access": {"kind": "any"}})),
            WatchAction::Ignore
        );
        assert_eq!(
            watch_event_action(&json!({"modify": {"kind": "metadata"}})),
            WatchAction::Ignore
        );
        assert_eq!(
            watch_event_action(&json!({"modify": {"kind": "data"}})),
            WatchAction::Inspect
        );
        assert_eq!(
            watch_event_action(&json!({"modify": {"kind": "name"}})),
            WatchAction::Inspect
        );
        assert_eq!(
            watch_event_action(&json!({"modify": {"kind": "any"}})),
            WatchAction::Inspect
        );
        assert_eq!(
            watch_event_action(&json!({"modify": {}})),
            WatchAction::Ignore
        );
        assert_eq!(
            watch_event_action(&json!({"modify": null})),
            WatchAction::Ignore
        );
        assert_eq!(
            watch_event_action(&json!({"modify": "data"})),
            WatchAction::Ignore
        );
        assert_eq!(
            watch_event_action(&json!({"remove": {"kind": "any"}})),
            WatchAction::Inspect
        );
        assert_eq!(watch_event_action(&json!([])), WatchAction::Ignore);
    }

    #[test]
    fn a_look_sees_what_follows_our_own_write() {
        let scratch = Scratch::new();
        let path = scratch.0.join("design.fig");
        fs::write(&path, b"MINE").unwrap();
        let mut watch = OutsideWatch::new(path.clone(), 0);
        watch.record_own_write(0);
        assert_eq!(watch.look(), WatchOutcome::None);
        fs::write(&path, b"THEIRS").unwrap();
        assert_eq!(
            watch.handle_event(&json!({"modify": {"kind": "data"}}), 10),
            WatchOutcome::None
        );
        assert_eq!(watch.look(), WatchOutcome::DiskChange);
        fs::remove_file(&path).unwrap();
        assert_eq!(watch.look(), WatchOutcome::Gone);
        assert_eq!(watch.look(), WatchOutcome::None);
    }

    #[test]
    fn a_disk_change_is_detected_and_our_own_write_is_ignored() {
        let scratch = Scratch::new();
        let path = scratch.0.join("design.fig");
        fs::write(&path, b"ONE").unwrap();
        let mut watch = OutsideWatch::new(path.clone(), 0);
        let identity = watch.identity().unwrap().to_owned();

        let event = json!({"modify": {"kind": "data"}});

        // A write inside the 1000 ms window is ignored (T6 parity).
        watch.note_write_started(0);
        let temp = scratch.0.join("replace.tmp");
        fs::write(&temp, b"TWO-CONTENT").unwrap();
        fs::rename(&temp, &path).unwrap();
        assert_eq!(watch.handle_event(&event, 500), WatchOutcome::None);

        // After the window, an outside write raises a disk change and adopts the new identity.
        assert_eq!(watch.handle_event(&event, 2000), WatchOutcome::DiskChange);
        assert_ne!(watch.identity().unwrap(), identity);
        assert_eq!(
            watch.identity().unwrap(),
            file_identity(&path).unwrap().unwrap().as_str()
        );

        // Metadata-only changes never inspect.
        assert_eq!(
            watch.handle_event(&json!({"modify": {"kind": "metadata"}}), 5000),
            WatchOutcome::None
        );

        // Our own write is ignored through the fingerprint even after the 1000 ms window.
        watch.note_write_started(10_000);
        fs::write(&path, b"OURS-THREE").unwrap();
        watch.record_own_write(10_050);
        assert_eq!(watch.handle_event(&event, 12_000), WatchOutcome::None);
        // A real outside write after that is still seen.
        fs::write(&path, b"OUTSIDE-FOUR").unwrap();
        assert_eq!(watch.handle_event(&event, 13_000), WatchOutcome::DiskChange);
    }

    #[test]
    fn a_renamed_file_is_followed_and_a_deleted_one_is_gone() {
        let scratch = Scratch::new();
        let path = scratch.0.join("design.fig");
        fs::write(&path, b"DOC").unwrap();
        let mut watch = OutsideWatch::new(path.clone(), 0);
        let event = json!({"remove": {"kind": "any"}});

        let renamed = scratch.0.join("renamed.fig");
        fs::rename(&path, &renamed).unwrap();
        assert_eq!(
            watch.handle_event(&event, 2000),
            WatchOutcome::Moved(renamed.to_string_lossy().into_owned())
        );
        assert!(watch.is_stopped());

        let deleted = scratch.0.join("deleted.fig");
        fs::write(&deleted, b"DOC").unwrap();
        let mut watch = OutsideWatch::new(deleted.clone(), 0);
        fs::remove_file(&deleted).unwrap();
        assert_eq!(watch.handle_event(&event, 2000), WatchOutcome::Gone);
        assert!(watch.is_stopped());
    }

    /// ext4 hands the number of a deleted file to the next new one, such as when git changes the
    /// branch; a save would then write over that file.
    #[test]
    fn another_file_that_took_the_number_is_not_followed() {
        let scratch = Scratch::new();
        for round in 0..20 {
            let path = scratch.0.join(format!("design-{round}.fig"));
            let other = scratch.0.join(format!("other-{round}.fig"));
            fs::write(&path, b"DOC").unwrap();
            let mut watch = OutsideWatch::new(path.clone(), 0);
            fs::remove_file(&path).unwrap();
            fs::write(&other, b"SOMETHING ELSE").unwrap();
            assert_eq!(watch.look(), WatchOutcome::Gone);
        }
    }

    #[test]
    fn disk_fingerprint_rules_for_autosave() {
        let fingerprint = FileFingerprint {
            mtime_ms: 1000,
            size: 10,
        };
        assert_eq!(
            check_disk_fingerprint(None, None),
            AutosaveDiskCheck::Proceed
        );
        assert_eq!(
            check_disk_fingerprint(Some(&fingerprint), None),
            AutosaveDiskCheck::FailClosed
        );
        assert_eq!(
            check_disk_fingerprint(Some(&fingerprint), Some(&fingerprint)),
            AutosaveDiskCheck::Proceed
        );
        let mtime_changed = FileFingerprint {
            mtime_ms: 1001,
            size: 10,
        };
        assert_eq!(
            check_disk_fingerprint(Some(&fingerprint), Some(&mtime_changed)),
            AutosaveDiskCheck::DiskChange
        );
        let size_changed = FileFingerprint {
            mtime_ms: 1000,
            size: 11,
        };
        assert_eq!(
            check_disk_fingerprint(Some(&fingerprint), Some(&size_changed)),
            AutosaveDiskCheck::DiskChange
        );
    }

    #[test]
    fn the_guard_reloads_clean_documents_and_asks_for_dirty_ones() {
        let mut guard = DiskChangeGuard::new();
        assert_eq!(
            guard.on_disk_change(false, "Design"),
            DiskChangeAction::Reload
        );

        assert_eq!(
            guard.on_disk_change(true, "Design"),
            DiskChangeAction::Ask {
                document_name: "Design".into()
            }
        );
        assert!(guard.is_pending());
        // Further changes while the question is open are answered by the same choice.
        assert_eq!(
            guard.on_disk_change(false, "Design"),
            DiskChangeAction::None
        );
        assert_eq!(
            guard.answer(DiskChangeChoice::Reload),
            DiskChangeAnswer::Reload
        );
        assert!(!guard.is_pending());
        assert_eq!(
            guard.answer(DiskChangeChoice::Reload),
            DiskChangeAnswer::None
        );

        assert!(matches!(
            guard.on_disk_change(true, "Design"),
            DiskChangeAction::Ask { .. }
        ));
        assert_eq!(
            guard.answer(DiskChangeChoice::Ignore),
            DiskChangeAnswer::KeepMine
        );

        // Withdrawing drops the question; a late answer means nothing.
        assert!(matches!(
            guard.on_disk_change(true, "Design"),
            DiskChangeAction::Ask { .. }
        ));
        guard.withdraw();
        assert_eq!(
            guard.answer(DiskChangeChoice::Ignore),
            DiskChangeAnswer::None
        );

        // Following another file withdraws a question about the old one.
        assert!(matches!(
            guard.on_disk_change(true, "Design"),
            DiskChangeAction::Ask { .. }
        ));
        guard.follow(Some("/a.fig".into()));
        assert!(!guard.is_pending());
        guard.follow(Some("/a.fig".into()));
        assert!(matches!(
            guard.on_disk_change(true, "Design"),
            DiskChangeAction::Ask { .. }
        ));
        guard.follow(Some("/b.fig".into()));
        assert!(!guard.is_pending());
    }

    #[test]
    fn questions_are_asked_one_at_a_time_oldest_first() {
        let mut queue = DiskChangeQueue::new();
        let first = queue.ask("One");
        let second = queue.ask("Two");
        assert_eq!(queue.current(), Some((first, "One")));
        assert_eq!(
            queue.answer(DiskChangeChoice::Reload),
            Some((first, DiskChangeChoice::Reload))
        );
        assert_eq!(queue.current(), Some((second, "Two")));
        assert!(queue.withdraw(second));
        assert_eq!(queue.current(), None);
        assert_eq!(queue.answer(DiskChangeChoice::Ignore), None);
    }

    #[test]
    fn save_failure_type_is_usable_here() {
        let failure = SaveFailure {
            code: None,
            error: "x".into(),
        };
        assert_eq!(failure.error, "x");
    }
}
