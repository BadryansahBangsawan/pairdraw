//! Drafts as files, ported from `src/app/document/drafts/` (persistence.md R25-R27, §2/§6, T5).
//!
//! Layout under `$APPDATA/engineer.badry.pairdraw/drafts/`: `<id>.<gen>.fig` and
//! `<id>.<gen>.json`, written through the same atomic commit as recovery copies; the meta lands
//! last. A draft lives only on this device.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::atomic_write::commit;
use crate::scope::{WriteRoots, app_data_dir};
use crate::time::{iso_string_from_ms, now_ms};

/// R25: the draft debounce after an edit and its max wait, the same as the TS watcher.
pub const DRAFT_DEBOUNCE_MS: u64 = 2000;
pub const DRAFT_MAX_WAIT_MS: u64 = 10_000;

/// A draft's meta as Home lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftMeta {
    pub id: String,
    pub name: String,
    pub updated_at: String,
    pub byte_length: u64,
}

/// A draft's bytes and meta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftSnapshot {
    pub meta: DraftMeta,
    pub fig_bytes: Vec<u8>,
}

/// What a draft is written from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftWriteInput {
    pub id: String,
    pub name: String,
    pub fig_bytes: Vec<u8>,
}

/// The draft store the controller talks to (`writeDraft` / `deleteDraft` / `draftExists`).
pub trait DraftStore {
    fn list(&mut self) -> io::Result<Vec<DraftMeta>>;
    fn read(&mut self, id: &str) -> io::Result<Option<DraftSnapshot>>;
    fn write(&mut self, input: DraftWriteInput) -> io::Result<DraftMeta>;
    fn exists(&mut self, id: &str) -> io::Result<bool>;
    fn remove(&mut self, id: &str) -> io::Result<()>;
    fn clear(&mut self) -> io::Result<()>;
    /// Another handle on the same drafts for a thread beside the window, when they are files.
    fn beside(&self) -> Option<Box<dyn DraftStore + Send>> {
        None
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut text = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// In-memory draft store: the fallback and the headless tests' store.
pub struct MemoryDraftStore {
    entries: Vec<(String, DraftSnapshot)>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl Default for MemoryDraftStore {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryDraftStore {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            clock: Arc::new(now_ms),
        }
    }

    pub fn with_clock(clock: impl Fn() -> i64 + Send + Sync + 'static) -> Self {
        Self {
            entries: Vec::new(),
            clock: Arc::new(clock),
        }
    }
}

fn draft_meta(input: &DraftWriteInput, timestamp_ms: i64) -> DraftMeta {
    DraftMeta {
        id: input.id.clone(),
        name: if input.name.is_empty() {
            "Untitled".to_owned()
        } else {
            input.name.clone()
        },
        updated_at: iso_string_from_ms(timestamp_ms),
        byte_length: input.fig_bytes.len() as u64,
    }
}

impl DraftStore for MemoryDraftStore {
    fn list(&mut self) -> io::Result<Vec<DraftMeta>> {
        let mut metas: Vec<DraftMeta> = self
            .entries
            .iter()
            .map(|(_, snapshot)| snapshot.meta.clone())
            .collect();
        metas.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
        Ok(metas)
    }

    fn read(&mut self, id: &str) -> io::Result<Option<DraftSnapshot>> {
        Ok(self
            .entries
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, snapshot)| snapshot.clone()))
    }

    fn write(&mut self, input: DraftWriteInput) -> io::Result<DraftMeta> {
        let meta = draft_meta(&input, (self.clock)());
        let snapshot = DraftSnapshot {
            meta: meta.clone(),
            fig_bytes: input.fig_bytes,
        };
        if let Some(entry) = self.entries.iter_mut().find(|(key, _)| *key == input.id) {
            entry.1 = snapshot;
        } else {
            self.entries.push((input.id, snapshot));
        }
        Ok(meta)
    }

    fn exists(&mut self, id: &str) -> io::Result<bool> {
        Ok(self.entries.iter().any(|(key, _)| key == id))
    }

    fn remove(&mut self, id: &str) -> io::Result<()> {
        self.entries.retain(|(key, _)| key != id);
        Ok(())
    }

    fn clear(&mut self) -> io::Result<()> {
        self.entries.clear();
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DraftFileMeta {
    #[serde(flatten)]
    meta: DraftMeta,
    fig_sha256: String,
    generation: u64,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('.')
        && !id.contains('/')
        && !id.contains('\\')
        && !id.contains('\0')
}

fn split_generation(text: &str) -> Option<(&str, u64)> {
    let (id, generation) = text.rsplit_once('.')?;
    if id.is_empty() || generation.is_empty() || !generation.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((id, generation.parse().ok()?))
}

/// The draft store rooted at `$APPDATA/engineer.badry.pairdraw/drafts/` (or a given folder).
#[derive(Clone)]
pub struct FileDraftStore {
    dir: PathBuf,
    roots: WriteRoots,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl FileDraftStore {
    pub fn system() -> io::Result<Self> {
        let roots = crate::scope::system_roots()?;
        Ok(Self::new(roots))
    }

    pub fn new(roots: WriteRoots) -> Self {
        let dir = app_data_dir(&roots).join("drafts");
        Self {
            dir,
            roots,
            clock: Arc::new(now_ms),
        }
    }

    pub fn with_clock(roots: WriteRoots, clock: impl Fn() -> i64 + Send + Sync + 'static) -> Self {
        let dir = app_data_dir(&roots).join("drafts");
        Self {
            dir,
            roots,
            clock: Arc::new(clock),
        }
    }

    /// The store in a folder of its own, such as another app's.
    pub fn with_dir(roots: WriteRoots, dir: PathBuf) -> Self {
        Self {
            dir,
            roots,
            clock: Arc::new(now_ms),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The meta of a draft and the file that holds it, by its length and without reading it.
    pub fn file_of(&self, id: &str) -> io::Result<Option<(DraftMeta, PathBuf)>> {
        for generation in self.generations(id)? {
            let Some(meta) = self.read_meta(id, generation)? else {
                continue;
            };
            let path = self.entry_path(id, generation, "fig")?;
            if fs::metadata(&path).is_ok_and(|found| found.len() == meta.meta.byte_length) {
                return Ok(Some((meta.meta, path)));
            }
        }
        Ok(None)
    }

    /// Keeps a draft made elsewhere, with its own time. One of this id that is here already stays,
    /// which is an error.
    pub fn bring_in(&mut self, meta: DraftMeta, from: &mut dyn io::Read) -> io::Result<()> {
        if self.file_of(&meta.id)?.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::create_dir_all(&self.dir)?;
        crate::bring_in::clear_unfinished(&self.dir, &meta.id);
        let generation = self
            .generations(&meta.id)?
            .first()
            .map_or(0, |newest| newest + 1);
        let fig = self.entry_path(&meta.id, generation, "fig")?;
        let json = self.entry_path(&meta.id, generation, "json")?;
        let length = meta.byte_length;
        crate::bring_in::store((&fig, &json), &self.roots, from, length, |fig_sha256| {
            DraftFileMeta {
                meta,
                fig_sha256,
                generation,
            }
        })
    }

    fn entry_path(&self, id: &str, generation: u64, extension: &str) -> io::Result<PathBuf> {
        if !valid_id(id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "The draft id is not a file name.",
            ));
        }
        Ok(self.dir.join(format!("{id}.{generation}.{extension}")))
    }

    fn generations(&self, id: &str) -> io::Result<Vec<u64>> {
        let mut gens = Vec::new();
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(gens),
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let base = name
                .strip_suffix(".json")
                .or_else(|| name.strip_suffix(".fig"));
            let Some(base) = base else {
                continue;
            };
            if let Some((entry_id, generation)) = split_generation(base)
                && entry_id == id
            {
                gens.push(generation);
            }
        }
        gens.sort_unstable_by(|left, right| right.cmp(left));
        Ok(gens)
    }

    fn read_meta(&self, id: &str, generation: u64) -> io::Result<Option<DraftFileMeta>> {
        let path = self.entry_path(id, generation, "json")?;
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        // A meta cut off or damaged is an interrupted write: the other drafts still count.
        Ok(serde_json::from_str(&text).ok())
    }

    fn newest_valid(&self, id: &str) -> io::Result<Option<(DraftFileMeta, Vec<u8>)>> {
        for generation in self.generations(id)? {
            let Some(meta) = self.read_meta(id, generation)? else {
                continue;
            };
            let fig_path = self.entry_path(id, generation, "fig")?;
            let bytes = match fs::read(&fig_path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            if bytes.len() as u64 == meta.meta.byte_length && sha256_hex(&bytes) == meta.fig_sha256
            {
                return Ok(Some((meta, bytes)));
            }
        }
        Ok(None)
    }

    fn remove_generations_except(&self, id: &str, keep: u64) {
        let Ok(gens) = self.generations(id) else {
            return;
        };
        for generation in gens {
            if generation == keep {
                continue;
            }
            if let Ok(path) = self.entry_path(id, generation, "json") {
                let _ = fs::remove_file(path);
            }
            if let Ok(path) = self.entry_path(id, generation, "fig") {
                let _ = fs::remove_file(path);
            }
        }
    }
}

impl DraftStore for FileDraftStore {
    fn beside(&self) -> Option<Box<dyn DraftStore + Send>> {
        Some(Box::new(self.clone()))
    }

    fn list(&mut self) -> io::Result<Vec<DraftMeta>> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut ids: Vec<String> = Vec::new();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(base) = name.strip_suffix(".json") else {
                continue;
            };
            let Some((id, _generation)) = split_generation(base) else {
                continue;
            };
            if !ids.iter().any(|known| known == id) {
                ids.push(id.to_owned());
            }
        }
        let mut metas = Vec::new();
        for id in ids {
            for generation in self.generations(&id)? {
                let Some(meta) = self.read_meta(&id, generation)? else {
                    continue;
                };
                let fig_path = self.entry_path(&id, generation, "fig")?;
                if fs::metadata(&fig_path)
                    .is_ok_and(|metadata| metadata.len() == meta.meta.byte_length)
                {
                    metas.push(meta.meta);
                    break;
                }
            }
        }
        metas.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
        Ok(metas)
    }

    fn read(&mut self, id: &str) -> io::Result<Option<DraftSnapshot>> {
        Ok(self
            .newest_valid(id)?
            .map(|(meta, fig_bytes)| DraftSnapshot {
                meta: meta.meta,
                fig_bytes,
            }))
    }

    fn write(&mut self, input: DraftWriteInput) -> io::Result<DraftMeta> {
        fs::create_dir_all(&self.dir)?;
        let generation = self
            .generations(&input.id)?
            .into_iter()
            .max()
            .map_or(0, |max| max + 1);
        let meta = draft_meta(&input, (self.clock)());
        let fig_path = self.entry_path(&input.id, generation, "fig")?;
        let meta_path = self.entry_path(&input.id, generation, "json")?;
        commit(&fig_path, &self.roots, |file| {
            use std::io::Write;
            file.write_all(&input.fig_bytes)
        })?;
        let file_meta = DraftFileMeta {
            meta: meta.clone(),
            fig_sha256: sha256_hex(&input.fig_bytes),
            generation,
        };
        let text = serde_json::to_vec(&file_meta)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        commit(&meta_path, &self.roots, |file| {
            use std::io::Write;
            file.write_all(&text)
        })?;
        self.remove_generations_except(&input.id, generation);
        Ok(meta)
    }

    fn exists(&mut self, id: &str) -> io::Result<bool> {
        Ok(self.newest_valid(id)?.is_some())
    }

    fn remove(&mut self, id: &str) -> io::Result<()> {
        let gens = self.generations(id)?;
        for generation in &gens {
            if let Ok(path) = self.entry_path(id, *generation, "json") {
                match fs::remove_file(path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                }
            }
        }
        for generation in &gens {
            if let Ok(path) = self.entry_path(id, *generation, "fig") {
                match fs::remove_file(path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(())
    }

    fn clear(&mut self) -> io::Result<()> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                names.push(entry.file_name());
            }
        }
        for name in names {
            match fs::remove_file(self.dir.join(name)) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

/// The write the draft machine asks the app to run. `draft_id` is `None` when the document has
/// no draft yet and the app must create an id; `Some` when the draft exists and the app must
/// check it was not deleted elsewhere before writing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftRequest {
    pub draft_id: Option<String>,
    pub version: u64,
    pub generation: u64,
}

/// How the draft write ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DraftOutcome {
    /// The draft was written under `id` for `version`.
    Written { id: String, version: u64 },
    /// The draft was deleted elsewhere; the document's changes go back to recovery's care.
    DeletedElsewhere,
    /// The write failed; the document stops claiming its changes are kept by the draft.
    Failed,
    /// A write from before an adopt or removal; the app must not keep `id` if it is not the
    /// document's draft now.
    Stale { id: String },
}

/// The result of reporting a draft write: what the app still has to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftFinish {
    /// A draft id the app must delete (a write that landed after the draft was replaced).
    pub remove_created: Option<String>,
    /// The revision the draft now holds; the app counts the document saved up to it (T5).
    pub mark_saved: Option<u64>,
    /// The next write to start, if more changes are queued.
    pub next: Option<DraftRequest>,
}

/// The draft controller's decisions as a pure state machine with an injectable clock, ported
/// from `src/app/document/drafts/controller.ts` (R25-R27, T5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftMachine {
    enabled: bool,
    is_sourceless: bool,
    suspended: bool,
    disposed: bool,
    deleted: bool,
    failed: bool,
    adopted: bool,
    draft_id: Option<String>,
    current_version: u64,
    persisted_version: u64,
    queued_version: u64,
    generation: u64,
    writing: Option<(u64, u64)>,
    debounce_deadline: Option<u64>,
    max_wait_deadline: Option<u64>,
}

impl DraftMachine {
    pub fn new(version: u64) -> Self {
        Self {
            enabled: true,
            is_sourceless: false,
            suspended: false,
            disposed: false,
            deleted: false,
            failed: false,
            adopted: false,
            draft_id: None,
            current_version: version,
            persisted_version: version,
            queued_version: version,
            generation: 0,
            writing: None,
            debounce_deadline: None,
            max_wait_deadline: None,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_is_sourceless(&mut self, is_sourceless: bool) {
        self.is_sourceless = is_sourceless;
    }

    /// Only a sourceless document keeps a draft.
    pub fn active(&self) -> bool {
        !self.disposed && !self.deleted && !self.suspended && self.enabled && self.is_sourceless
    }

    /// Whether the draft keeps the document's changes now, so nothing else needs to.
    pub fn keeps_changes(&self) -> bool {
        self.active() && !self.failed
    }

    pub fn draft_id(&self) -> Option<&str> {
        self.draft_id.as_deref()
    }

    pub fn is_adopted(&self) -> bool {
        self.adopted
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn persisted_version(&self) -> u64 {
        self.persisted_version
    }

    pub fn queued_version(&self) -> u64 {
        self.queued_version
    }

    pub fn debounce_deadline(&self) -> Option<u64> {
        self.debounce_deadline
    }

    /// A content revision: the draft is written 2 s after the edit, at most 10 s after the first
    /// edit in a burst (`watchDebounced` with `maxWait`).
    pub fn content_changed(&mut self, version: u64, now_ms: u64) {
        self.current_version = version;
        self.debounce_deadline = Some(now_ms.saturating_add(DRAFT_DEBOUNCE_MS));
        if self.max_wait_deadline.is_none() {
            self.max_wait_deadline = Some(now_ms.saturating_add(DRAFT_MAX_WAIT_MS));
        }
    }

    /// Advances the injectable clock; returns the write the debounce or max wait owes.
    pub fn tick(&mut self, now_ms: u64) -> Option<DraftRequest> {
        let debounce_due = self
            .debounce_deadline
            .is_some_and(|deadline| now_ms >= deadline);
        let max_wait_due = self
            .max_wait_deadline
            .is_some_and(|deadline| now_ms >= deadline);
        if !debounce_due && !max_wait_due {
            return None;
        }
        self.debounce_deadline = None;
        self.max_wait_deadline = None;
        self.persist_now()
    }

    /// Writes the queued changes now, as a close or quit does. Returns the write to start, or
    /// `None` when nothing is queued or a write is already in flight (call again when it ends).
    pub fn persist_now(&mut self) -> Option<DraftRequest> {
        if !self.active() {
            return None;
        }
        self.queued_version = self.queued_version.max(self.current_version);
        if self.queued_version <= self.persisted_version || self.writing.is_some() {
            return None;
        }
        let generation = self.generation;
        self.writing = Some((self.queued_version, generation));
        Some(DraftRequest {
            draft_id: self.draft_id.clone(),
            version: self.queued_version,
            generation,
        })
    }

    pub fn is_writing(&self) -> bool {
        self.writing.is_some()
    }

    /// Reports how the write started by [`Self::persist_now`] ended.
    pub fn finish_write(&mut self, outcome: DraftOutcome) -> DraftFinish {
        let Some((writing_version, writing_generation)) = self.writing.take() else {
            return DraftFinish {
                remove_created: None,
                mark_saved: None,
                next: None,
            };
        };
        match outcome {
            DraftOutcome::DeletedElsewhere => {
                // Deleted elsewhere while open: writing again would bring it back. The changes go
                // back to recovery's care.
                self.deleted = true;
                self.draft_id = None;
                DraftFinish {
                    remove_created: None,
                    mark_saved: None,
                    next: None,
                }
            }
            DraftOutcome::Failed => {
                self.failed = true;
                DraftFinish {
                    remove_created: None,
                    mark_saved: None,
                    next: None,
                }
            }
            DraftOutcome::Stale { id } => {
                let remove_created = if Some(id.as_str()) != self.draft_id.as_deref() {
                    Some(id)
                } else {
                    None
                };
                DraftFinish {
                    remove_created,
                    mark_saved: None,
                    next: None,
                }
            }
            DraftOutcome::Written { id, version } => {
                if writing_generation != self.generation {
                    // The document took another draft or dropped this one meanwhile; a row this
                    // write started is no draft of it.
                    let remove_created = if Some(id.as_str()) != self.draft_id.as_deref() {
                        Some(id)
                    } else {
                        None
                    };
                    return DraftFinish {
                        remove_created,
                        mark_saved: None,
                        next: None,
                    };
                }
                self.failed = false;
                self.draft_id = Some(id);
                self.persisted_version = version.max(writing_version);
                // `writeQueued` goes on with what was asked for meanwhile; a later edit waits for
                // its own debounce.
                let next = (self.queued_version > self.persisted_version)
                    .then(|| self.persist_now())
                    .flatten();
                DraftFinish {
                    remove_created: None,
                    // T5: writing a draft marks the document saved up to that revision.
                    mark_saved: Some(self.persisted_version),
                    next,
                }
            }
        }
    }

    /// Ties the document to the draft it was opened from, as it is now.
    pub fn adopt(&mut self, id: String) {
        self.generation += 1;
        self.draft_id = Some(id);
        self.adopted = true;
        self.deleted = false;
        self.failed = false;
        self.persisted_version = self.current_version;
        self.queued_version = self.current_version;
    }

    /// Drops the draft once the document saves elsewhere; returns its id to delete.
    pub fn release(&mut self) -> Option<String> {
        if self.is_sourceless || (self.draft_id.is_none() && self.writing.is_none()) {
            return None;
        }
        self.remove()
    }

    /// Drops what this document added, as closing without keeping it does: a draft it started
    /// goes (returns its id), while a draft it was opened from keeps what it last held.
    pub fn discard(&mut self) -> Option<String> {
        if !self.adopted {
            return self.remove();
        }
        // A write in flight lands nothing; the draft keeps what it last held.
        self.generation += 1;
        self.writing = None;
        None
    }

    fn remove(&mut self) -> Option<String> {
        self.generation += 1;
        self.writing = None;
        let id = self.draft_id.take();
        self.adopted = false;
        self.persisted_version = self.current_version;
        self.queued_version = self.persisted_version;
        id
    }

    pub fn suspend(&mut self, suspended: bool) {
        self.suspended = suspended;
    }

    pub fn dispose(&mut self) {
        self.disposed = true;
        self.generation += 1;
        self.debounce_deadline = None;
        self.max_wait_deadline = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Scratch(PathBuf, WriteRoots);

    impl Scratch {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("pairdraw-drafts-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            // Windows and Linux may name one folder for the whole system, which the tests would share.
            let roots = WriteRoots {
                data: path.join("data"),
                ..WriteRoots::for_home(&path)
            };
            Self(path, roots)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_damaged_meta_hides_no_other_draft() {
        let scratch = Scratch::new();
        let mut store = FileDraftStore::with_clock(scratch.1.clone(), || 0);
        store
            .write(DraftWriteInput {
                id: "d1".into(),
                name: "Design".into(),
                fig_bytes: b"FIG".to_vec(),
            })
            .unwrap();
        fs::write(store.dir().join("bad.0.json"), b"{ cut off").unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
        assert!(store.read("bad").unwrap().is_none());
    }

    #[test]
    fn file_drafts_write_list_read_and_remove() {
        let scratch = Scratch::new();
        let mut store = FileDraftStore::with_clock(scratch.1.clone(), || 0);
        let meta = store
            .write(DraftWriteInput {
                id: "d1".into(),
                name: String::new(),
                fig_bytes: b"FIG".to_vec(),
            })
            .unwrap();
        assert_eq!(meta.name, "Untitled");
        assert_eq!(meta.byte_length, 3);
        assert!(store.exists("d1").unwrap());
        assert_eq!(store.read("d1").unwrap().unwrap().fig_bytes, b"FIG");
        assert_eq!(store.list().unwrap().len(), 1);

        store
            .write(DraftWriteInput {
                id: "d1".into(),
                name: "Design".into(),
                fig_bytes: b"FIG2".to_vec(),
            })
            .unwrap();
        assert_eq!(store.read("d1").unwrap().unwrap().fig_bytes, b"FIG2");
        assert_eq!(fs::read_dir(store.dir()).unwrap().count(), 2);

        store.remove("d1").unwrap();
        assert!(!store.exists("d1").unwrap());
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn a_draft_write_marks_the_document_saved() {
        let mut machine = DraftMachine::new(0);
        machine.set_is_sourceless(true);
        assert!(machine.active());
        machine.content_changed(1, 0);
        assert_eq!(machine.tick(1999), None);
        let request = machine.tick(2000).unwrap();
        assert_eq!(request.version, 1);
        assert_eq!(request.draft_id, None);
        assert!(machine.keeps_changes());
        let finish = machine.finish_write(DraftOutcome::Written {
            id: "new-id".into(),
            version: 1,
        });
        assert_eq!(finish.mark_saved, Some(1));
        assert_eq!(finish.next, None);
        assert_eq!(machine.draft_id(), Some("new-id"));
        assert!(!machine.is_writing());
    }

    #[test]
    fn continuous_edits_write_at_the_ten_second_max_wait() {
        let mut machine = DraftMachine::new(0);
        machine.set_is_sourceless(true);
        let mut now = 0;
        let mut request = None;
        for version in 1..=15 {
            machine.content_changed(version, now);
            now += 1000;
            if request.is_none() {
                request = machine.tick(now);
            }
        }
        // At now = 10000 the max wait fired, with the newest revision queued so far.
        let request = request.expect("max wait write");
        assert_eq!(request.version, 10);
        assert_eq!(request.generation, 0);
    }

    #[test]
    fn a_draft_being_written_queues_a_newer_revision() {
        let mut machine = DraftMachine::new(0);
        machine.set_is_sourceless(true);
        machine.content_changed(1, 0);
        let request = machine.persist_now().unwrap();
        assert_eq!(request.version, 1);
        // New edit while writing: queued, and the in-flight write is reported first.
        machine.content_changed(2, 500);
        assert_eq!(machine.persist_now(), None);
        let finish = machine.finish_write(DraftOutcome::Written {
            id: "d".into(),
            version: 1,
        });
        assert_eq!(finish.mark_saved, Some(1));
        let next = finish.next.expect("queued write");
        assert_eq!(next.version, 2);
        assert_eq!(next.draft_id.as_deref(), Some("d"));
    }

    #[test]
    fn a_draft_deleted_elsewhere_is_not_recreated() {
        let mut machine = DraftMachine::new(0);
        machine.set_is_sourceless(true);
        machine.adopt("opened".into());
        machine.content_changed(1, 0);
        let request = machine.persist_now().unwrap();
        assert_eq!(request.draft_id.as_deref(), Some("opened"));
        let finish = machine.finish_write(DraftOutcome::DeletedElsewhere);
        assert_eq!(finish.mark_saved, None);
        assert_eq!(machine.draft_id(), None);
        assert!(!machine.active());
        assert_eq!(machine.persist_now(), None);
    }

    #[test]
    fn discard_of_an_adopted_draft_keeps_it_and_a_new_draft_goes() {
        // A draft the document started: discard removes it.
        let mut fresh = DraftMachine::new(0);
        fresh.set_is_sourceless(true);
        fresh.content_changed(1, 0);
        let _request = fresh.persist_now().unwrap();
        fresh.finish_write(DraftOutcome::Written {
            id: "fresh".into(),
            version: 1,
        });
        assert_eq!(fresh.discard().as_deref(), Some("fresh"));

        // A draft opened from Home: discard keeps what it last held.
        let mut adopted = DraftMachine::new(0);
        adopted.set_is_sourceless(true);
        adopted.adopt("kept".into());
        adopted.content_changed(1, 0);
        assert_eq!(adopted.discard(), None);
        assert_eq!(adopted.draft_id(), Some("kept"));
        assert!(!adopted.is_writing());
    }

    #[test]
    fn release_drops_the_draft_and_suspended_documents_do_not_write() {
        let mut machine = DraftMachine::new(0);
        machine.set_is_sourceless(true);
        machine.content_changed(1, 0);
        machine.persist_now().unwrap();
        machine.finish_write(DraftOutcome::Written {
            id: "d".into(),
            version: 1,
        });
        assert_eq!(
            machine.release(),
            None,
            "a sourceless document keeps its draft"
        );
        machine.set_is_sourceless(false);
        assert_eq!(machine.release().as_deref(), Some("d"));
        assert_eq!(machine.draft_id(), None);

        let mut suspended = DraftMachine::new(0);
        suspended.set_is_sourceless(true);
        suspended.suspend(true);
        suspended.content_changed(1, 0);
        assert_eq!(suspended.persist_now(), None);
        assert!(!suspended.keeps_changes());
        suspended.suspend(false);
        assert!(suspended.keeps_changes());
    }

    #[test]
    fn a_failed_write_stops_drafts_from_claiming_the_changes() {
        let mut machine = DraftMachine::new(0);
        machine.set_is_sourceless(true);
        machine.content_changed(1, 0);
        machine.persist_now().unwrap();
        machine.finish_write(DraftOutcome::Failed);
        assert!(!machine.keeps_changes());
    }

    #[test]
    fn a_write_that_lands_after_adopt_is_removed() {
        let mut machine = DraftMachine::new(0);
        machine.set_is_sourceless(true);
        machine.content_changed(1, 0);
        let request = machine.persist_now().unwrap();
        machine.adopt("other".into());
        let finish = machine.finish_write(DraftOutcome::Written {
            id: "old".into(),
            version: request.version,
        });
        assert_eq!(finish.remove_created.as_deref(), Some("old"));
        assert_eq!(finish.mark_saved, None);
        assert_eq!(machine.draft_id(), Some("other"));
    }
}
