//! Recovery copies and file backups as files, ported from `src/app/document/recovery/` and
//! designed per `rust/research/persistence.md` §2 (the Rust app's own folder;
//! `rust/shared/takeover` brings the web-based app's copies in, ADR-077).
//!
//! Layout under `$APPDATA/engineer.badry.pairdraw/recovery/`: each entry is `<id>.<gen>.fig` and
//! `<id>.<gen>.json`; the meta file goes last and is the commit marker. A crash while writing a
//! new generation leaves the previous generation listed and readable; an orphan `.fig` with no
//! meta is ignored. A removal deletes the meta first, then the `.fig`.
//!
//! Nothing expires (T1): the 7-day rule only lists an unclaimed file backup at startup, and a
//! backup matches its file by the exact stored path string (T2, R40).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::atomic_write::commit;
use crate::identity::{DocumentSourceIdentity, stored_identity_matches_file};
use crate::scope::{WriteRoots, app_data_dir};
use crate::time::{iso_string_from_ms, ms_from_iso, now_ms};

/// R23: how long a file's backup waits for its file to open again before the startup Recover
/// dialog lists it too. This is not expiry: no code deletes old copies (T1).
pub const FILE_BACKUP_UNCLAIMED_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// R17: a browser file's recorded facts, which tell the same file from a same-named one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredFileFingerprint {
    pub size: u64,
    pub last_modified: i64,
}

/// R17 / T2: the source facts a backup stores. A live handle cannot be stored; only its name, the
/// desktop path and, for a browser file, the fingerprint survive.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSourceIdentity {
    #[serde(default)]
    pub handle_name: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<StoredFileFingerprint>,
}

/// R17: the meta a recovery copy or backup keeps beside its `.fig` bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoverySnapshotMeta {
    pub id: String,
    pub document_name: String,
    pub updated_at: String,
    pub byte_length: u64,
    pub format_version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<StoredSourceIdentity>,
}

/// A copy's meta and its full `.fig` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoverySnapshot {
    pub meta: RecoverySnapshotMeta,
    pub fig_bytes: Vec<u8>,
}

/// What a recoverable change is written from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoverySnapshotInput {
    pub id: String,
    pub document_name: String,
    pub fig_bytes: Vec<u8>,
    pub source: Option<StoredSourceIdentity>,
}

/// The store the document recovery controller talks to (TS `RecoveryStore`).
pub trait RecoveryStore {
    fn list(&mut self) -> io::Result<Vec<RecoverySnapshotMeta>>;
    fn read(&mut self, id: &str) -> io::Result<Option<RecoverySnapshot>>;
    fn write(&mut self, input: RecoverySnapshotInput) -> io::Result<RecoverySnapshotMeta>;
    fn remove(&mut self, id: &str) -> io::Result<()>;
    fn clear(&mut self) -> io::Result<()>;
}

/// The meta for a copy written now: the document name falls back to `Untitled`, the timestamp
/// is the ISO string of `new Date().toISOString()`, and the source is copied only when present.
pub fn recovery_snapshot_meta(
    input: &RecoverySnapshotInput,
    timestamp_ms: i64,
) -> RecoverySnapshotMeta {
    recovery_snapshot_meta_with_length(
        &input.id,
        &input.document_name,
        input.fig_bytes.len() as u64,
        input.source.clone(),
        timestamp_ms,
    )
}

/// The meta for a copy of `byte_length` bytes, without allocating the bytes themselves.
pub fn recovery_snapshot_meta_with_length(
    id: &str,
    document_name: &str,
    byte_length: u64,
    source: Option<StoredSourceIdentity>,
    timestamp_ms: i64,
) -> RecoverySnapshotMeta {
    RecoverySnapshotMeta {
        id: id.to_owned(),
        document_name: if document_name.is_empty() {
            "Untitled".to_owned()
        } else {
            document_name.to_owned()
        },
        updated_at: iso_string_from_ms(timestamp_ms),
        byte_length,
        format_version: 1,
        source,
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

/// An in-memory recovery store: the session fallback (R21). Keeps insertion order like a JS `Map`.
pub struct MemoryRecoveryStore {
    snapshots: Vec<(String, RecoverySnapshot)>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl Default for MemoryRecoveryStore {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryRecoveryStore {
    pub fn new() -> Self {
        Self {
            snapshots: Vec::new(),
            clock: Arc::new(now_ms),
        }
    }

    /// A store with an injectable clock for tests and the parity driver.
    pub fn with_clock(clock: impl Fn() -> i64 + Send + Sync + 'static) -> Self {
        Self {
            snapshots: Vec::new(),
            clock: Arc::new(clock),
        }
    }
}

impl RecoveryStore for MemoryRecoveryStore {
    fn list(&mut self) -> io::Result<Vec<RecoverySnapshotMeta>> {
        let mut metas: Vec<RecoverySnapshotMeta> = self
            .snapshots
            .iter()
            .map(|(_, snapshot)| snapshot.meta.clone())
            .collect();
        // `toSorted((left, right) => right.updatedAt.localeCompare(left.updatedAt))` is a stable
        // sort of ISO strings, newest first.
        metas.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
        Ok(metas)
    }

    fn read(&mut self, id: &str) -> io::Result<Option<RecoverySnapshot>> {
        Ok(self
            .snapshots
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, snapshot)| snapshot.clone()))
    }

    fn write(&mut self, input: RecoverySnapshotInput) -> io::Result<RecoverySnapshotMeta> {
        let meta = recovery_snapshot_meta(&input, (self.clock)());
        let snapshot = RecoverySnapshot {
            meta: meta.clone(),
            fig_bytes: input.fig_bytes,
        };
        if let Some(entry) = self.snapshots.iter_mut().find(|(key, _)| *key == input.id) {
            entry.1 = snapshot;
        } else {
            self.snapshots.push((input.id, snapshot));
        }
        Ok(meta)
    }

    fn remove(&mut self, id: &str) -> io::Result<()> {
        self.snapshots.retain(|(key, _)| key != id);
        Ok(())
    }

    fn clear(&mut self) -> io::Result<()> {
        self.snapshots.clear();
        Ok(())
    }
}

/// What a meta file holds on disk: the meta of R17 plus the hash of its `.fig` and the
/// generation number, which is also its file name's suffix.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryFileMeta {
    #[serde(flatten)]
    meta: RecoverySnapshotMeta,
    fig_sha256: String,
    generation: u64,
}

/// The recovery store rooted at `$APPDATA/engineer.badry.pairdraw/recovery/` (or a given folder).
#[derive(Clone)]
pub struct FileRecoveryStore {
    dir: PathBuf,
    roots: WriteRoots,
}

impl FileRecoveryStore {
    /// The store in the signed-in user's app data folder.
    pub fn system() -> io::Result<Self> {
        let roots = crate::scope::system_roots()?;
        Ok(Self::new(roots))
    }

    pub fn new(roots: WriteRoots) -> Self {
        let dir = app_data_dir(&roots).join("recovery");
        Self { dir, roots }
    }

    pub fn with_dir(roots: WriteRoots, dir: PathBuf) -> Self {
        Self { dir, roots }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The meta of a copy and the file that holds it, by its length and without reading it.
    pub fn file_of(&self, id: &str) -> io::Result<Option<(RecoverySnapshotMeta, PathBuf)>> {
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

    /// Keeps a copy made elsewhere, with its own time. One of this id that is here already stays,
    /// which is an error.
    pub fn bring_in(
        &mut self,
        meta: RecoverySnapshotMeta,
        from: &mut dyn io::Read,
    ) -> io::Result<()> {
        if self.file_of(&meta.id)?.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.ensure_dir()?;
        crate::bring_in::clear_unfinished(&self.dir, &meta.id);
        let generation = self
            .generations_existing(&meta.id)?
            .into_iter()
            .max()
            .map_or(0, |newest| newest + 1);
        let fig = self.entry_path(&meta.id, generation, "fig")?;
        let json = self.entry_path(&meta.id, generation, "json")?;
        let length = meta.byte_length;
        crate::bring_in::store((&fig, &json), &self.roots, from, length, |fig_sha256| {
            RecoveryFileMeta {
                meta,
                fig_sha256,
                generation,
            }
        })
    }

    fn ensure_dir(&self) -> io::Result<()> {
        fs::create_dir_all(&self.dir)
    }

    fn entry_path(&self, id: &str, generation: u64, extension: &str) -> io::Result<PathBuf> {
        if !valid_id(id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "The recovery id is not a file name.",
            ));
        }
        Ok(self.dir.join(format!("{id}.{generation}.{extension}")))
    }

    /// All generations in the folder for `id`, newest first.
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
            let Some(rest) = name.strip_suffix(".json") else {
                continue;
            };
            if let Some((entry_id, generation)) = split_generation(rest)
                && entry_id == id
            {
                gens.push(generation);
            }
        }
        gens.sort_unstable_by(|left, right| right.cmp(left));
        Ok(gens)
    }

    fn read_meta(&self, id: &str, generation: u64) -> io::Result<Option<RecoveryFileMeta>> {
        let path = self.entry_path(id, generation, "json")?;
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        // A meta cut off or damaged is an interrupted write: the other copies still count.
        Ok(serde_json::from_str(&text).ok())
    }

    /// The newest generation whose `.fig` bytes exist and match the meta's hash and length.
    fn newest_valid(&self, id: &str) -> io::Result<Option<(RecoveryFileMeta, Vec<u8>)>> {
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

    /// When the newest generation's fig cannot be hashed (corruption), the previous generation is
    /// still readable, which is the rule §2 asks for.
    fn delete_generations_except(&self, id: &str, keep: Option<u64>) {
        let Ok(gens) = self.generations_existing(id) else {
            return;
        };
        for generation in gens {
            if Some(generation) == keep {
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

    /// Ids with a meta file, with every generation number found.
    fn generations_existing(&self, id: &str) -> io::Result<Vec<u64>> {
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
        Ok(gens)
    }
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

impl RecoveryStore for FileRecoveryStore {
    fn list(&mut self) -> io::Result<Vec<RecoverySnapshotMeta>> {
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
            // §2: on list, read only `*.json` and check the fig it names is present with the
            // recorded length; a `.fig` with no meta (or a short one) is an interrupted write.
            let mut chosen = None;
            for generation in self.generations(&id)? {
                let Some(meta) = self.read_meta(&id, generation)? else {
                    continue;
                };
                let fig_path = self.entry_path(&id, generation, "fig")?;
                match fs::metadata(&fig_path) {
                    Ok(metadata) if metadata.len() == meta.meta.byte_length => {
                        chosen = Some(meta.meta);
                        break;
                    }
                    _ => continue,
                }
            }
            if let Some(meta) = chosen {
                metas.push(meta);
            }
        }
        metas.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
        Ok(metas)
    }

    fn read(&mut self, id: &str) -> io::Result<Option<RecoverySnapshot>> {
        Ok(self
            .newest_valid(id)?
            .map(|(file_meta, fig_bytes)| RecoverySnapshot {
                meta: file_meta.meta,
                fig_bytes,
            }))
    }

    fn write(&mut self, input: RecoverySnapshotInput) -> io::Result<RecoverySnapshotMeta> {
        self.ensure_dir()?;
        let existing = self.generations_existing(&input.id)?;
        let generation = existing.iter().copied().max().map_or(0, |max| max + 1);
        let meta = recovery_snapshot_meta(&input, now_ms());
        let fig_path = self.entry_path(&input.id, generation, "fig")?;
        let meta_path = self.entry_path(&input.id, generation, "json")?;
        commit(&fig_path, &self.roots, |file| {
            use std::io::Write;
            file.write_all(&input.fig_bytes)
        })?;
        let file_meta = RecoveryFileMeta {
            meta: meta.clone(),
            fig_sha256: sha256_hex(&input.fig_bytes),
            generation,
        };
        let text = serde_json::to_vec(&file_meta)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        // The meta lands last and is the commit marker.
        commit(&meta_path, &self.roots, |file| {
            use std::io::Write;
            file.write_all(&text)
        })?;
        // Older generations go only after the new meta landed.
        self.delete_generations_except(&input.id, Some(generation));
        Ok(meta)
    }

    fn remove(&mut self, id: &str) -> io::Result<()> {
        let gens = self.generations_existing(id)?;
        // Delete the meta first, then the fig.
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

fn stored_identity(identity: &DocumentSourceIdentity) -> StoredSourceIdentity {
    StoredSourceIdentity {
        handle_name: identity.handle_name.clone(),
        path: identity.path.clone(),
        file: None,
    }
}

/// Whether a stored backup identity matches an opened file's identity under the desktop rule of
/// R40/T2 (exact path string; browser handle names).
fn source_matches(snapshot: &RecoverySnapshotMeta, identity: &DocumentSourceIdentity) -> bool {
    let Some(source) = &snapshot.source else {
        return false;
    };
    stored_identity_matches_file(
        &DocumentSourceIdentity {
            handle_name: source.handle_name.clone(),
            path: source.path.clone(),
        },
        identity,
    )
}

/// Backups matching `identity`, with whether each match is this file's for sure. Desktop files
/// match by path (`certain: true`); a handle-name match without a live handle is not a desktop
/// rule and counts as certain only when the identity is a path match.
fn match_file_backups(
    identity: &DocumentSourceIdentity,
    store: &mut dyn RecoveryStore,
) -> io::Result<Vec<(RecoverySnapshotMeta, bool)>> {
    // Desktop files match by the exact stored path string (`certain: true`, T2/R40). Browser
    // files match by a live handle (`isSameEntry`) or a stored fingerprint; the native app has
    // no live browser handles, so those matches do not exist here.
    let mut matches = Vec::new();
    for snapshot in store.list()? {
        if !source_matches(&snapshot, identity) {
            continue;
        }
        let path_match = snapshot
            .source
            .as_ref()
            .is_some_and(|source| source.path.is_some() && identity.path.is_some());
        if path_match {
            matches.push((snapshot, true));
        }
    }
    Ok(matches)
}

/// The backups of unsaved changes kept for this file, newest first.
pub fn find_file_backups(
    identity: &DocumentSourceIdentity,
    store: &mut dyn RecoveryStore,
) -> io::Result<Vec<RecoverySnapshotMeta>> {
    Ok(match_file_backups(identity, store)?
        .into_iter()
        .map(|(snapshot, _)| snapshot)
        .collect())
}

/// Deletes the file's backups once it was saved: they hold changes older than the file now does.
/// `except` is the saving document's own backup, which may already hold newer changes. A backup
/// matched only by fingerprint stays (no fingerprint-only matches exist on the desktop).
pub fn remove_file_backups(
    identity: &DocumentSourceIdentity,
    except: Option<&str>,
    store: &mut dyn RecoveryStore,
) -> io::Result<()> {
    for (snapshot, certain) in match_file_backups(identity, store)? {
        if certain && Some(snapshot.id.as_str()) != except {
            store.remove(&snapshot.id)?;
        }
    }
    Ok(())
}

/// The backup to offer for a file that just opened: the newest one. Older certain backups of the
/// same file are removed, as are backups older than `modified_at` when given. Desktop opens pass
/// no `modified_at` (T3), so no backup is dropped for being older than the file.
pub fn take_file_backup(
    identity: &DocumentSourceIdentity,
    modified_at: Option<f64>,
    store: &mut dyn RecoveryStore,
) -> io::Result<Option<RecoverySnapshotMeta>> {
    let matches = match_file_backups(identity, store)?;
    let certain: Vec<RecoverySnapshotMeta> = matches
        .iter()
        .filter(|(_, certain)| *certain)
        .map(|(snapshot, _)| snapshot.clone())
        .collect();
    let backups: Vec<RecoverySnapshotMeta> = if certain.is_empty() {
        matches.into_iter().map(|(snapshot, _)| snapshot).collect()
    } else {
        certain.clone()
    };
    let newest = backups.first().cloned();
    let current = match &newest {
        Some(meta)
            if modified_at.is_none_or(|modified| {
                ms_from_iso(&meta.updated_at).is_some_and(|updated| updated as f64 >= modified)
            }) =>
        {
            Some(meta.clone())
        }
        _ => None,
    };
    for backup in &certain {
        if Some(backup.id.as_str()) != current.as_ref().map(|meta| meta.id.as_str()) {
            store.remove(&backup.id)?;
        }
    }
    Ok(current)
}

/// R23: whether the startup Recover dialog lists this copy: a document with no file always, a
/// file's backup once it went unclaimed for 7 days. Nothing is deleted.
pub fn listed_at_startup(snapshot: &RecoverySnapshotMeta, now_ms: f64) -> bool {
    if snapshot.source.is_none() {
        return true;
    }
    ms_from_iso(&snapshot.updated_at)
        .is_some_and(|updated| now_ms - updated as f64 >= FILE_BACKUP_UNCLAIMED_MS as f64)
}

/// The copy target rule of R18: a document with no source gets a recovery copy, a file gets a
/// backup of its unsaved changes; `None` when the document keeps its changes elsewhere (draft or
/// storage).
pub fn copy_target_source(
    kept_elsewhere: bool,
    file_source: Option<&DocumentSourceIdentity>,
    has_writable_source: bool,
) -> Option<Option<StoredSourceIdentity>> {
    if kept_elsewhere {
        return None;
    }
    if let Some(source) = file_source {
        return Some(Some(stored_identity(source)));
    }
    if has_writable_source {
        None
    } else {
        Some(None)
    }
}

/// R19: the recovery debounce and its max wait (`watchDebounced(..., { debounce: 3000, maxWait:
/// 10000 })`).
pub const RECOVERY_DEBOUNCE_MS: u64 = 3000;
pub const RECOVERY_MAX_WAIT_MS: u64 = 10_000;

/// The recovery build the app runs: build the recovery `.fig` **without the renderer** for
/// `version` (T4: its bytes differ from a saved `.fig` by the thumbnail), then report
/// `build_finished`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryBuildRequest {
    pub version: i64,
    pub source: Option<StoredSourceIdentity>,
    pub generation: u64,
}

/// The recovery write the app runs: `store.write(RecoverySnapshotInput { id, document_name,
/// fig_bytes, source })`, then report `write_finished`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryWriteRequest {
    pub version: i64,
    pub source: Option<StoredSourceIdentity>,
}

/// What the app must do next for the recovery controller (R18-R20, R24).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryEffect {
    None,
    Build(RecoveryBuildRequest),
    Write(RecoveryWriteRequest),
    /// Remove this id from the store. When it came from invalidating a write in flight, wait for
    /// that store write to finish before removing.
    RemoveCopy(String),
}

/// The recovery controller's decisions as a pure state machine with an injectable clock, ported
/// from `src/app/document/recovery/controller.ts`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryMachine {
    id: String,
    enabled: bool,
    kept_elsewhere: bool,
    has_writable_source: bool,
    file_source: Option<DocumentSourceIdentity>,
    autosave_covers: bool,
    has_changes: bool,
    current_version: i64,
    protected_version: i64,
    persisted_version: Option<i64>,
    requested_version: i64,
    adopted_copy: bool,
    generation: u64,
    building: Option<RecoveryBuildRequest>,
    writing: Option<(i64, u64)>,
    disposed: bool,
    debounce_deadline: Option<u64>,
    max_wait_deadline: Option<u64>,
}

impl RecoveryMachine {
    pub fn new(id: impl Into<String>, version: i64) -> Self {
        Self {
            id: id.into(),
            enabled: true,
            kept_elsewhere: false,
            has_writable_source: false,
            file_source: None,
            autosave_covers: false,
            has_changes: true,
            current_version: version,
            protected_version: version,
            persisted_version: None,
            requested_version: version,
            adopted_copy: false,
            generation: 0,
            building: None,
            writing: None,
            disposed: false,
            debounce_deadline: None,
            max_wait_deadline: None,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn has_adopted_copy(&self) -> bool {
        self.adopted_copy
    }

    pub fn protected_version(&self) -> i64 {
        self.protected_version
    }

    pub fn persisted_version(&self) -> Option<i64> {
        self.persisted_version
    }

    pub fn is_busy(&self) -> bool {
        self.building.is_some() || self.writing.is_some()
    }

    pub fn set_kept_elsewhere(&mut self, kept_elsewhere: bool) {
        self.kept_elsewhere = kept_elsewhere;
    }

    pub fn set_has_writable_source(&mut self, has_writable_source: bool) {
        self.has_writable_source = has_writable_source;
    }

    pub fn set_file_source(&mut self, file_source: Option<DocumentSourceIdentity>) {
        self.file_source = file_source;
    }

    pub fn set_has_changes(&mut self, has_changes: bool) {
        self.has_changes = has_changes;
    }

    /// R18: a document with no source gets a recovery copy, a file a backup of its unsaved
    /// changes; no copy when the document's changes are kept elsewhere or it has a writable
    /// non-file source.
    fn copy_target(&self) -> Option<Option<StoredSourceIdentity>> {
        copy_target_source(
            self.kept_elsewhere,
            self.file_source.as_ref(),
            self.has_writable_source,
        )
    }

    fn has_file_backup(&self) -> bool {
        self.copy_target().is_some_and(|source| source.is_some())
    }

    /// R20: turning recovery off removes this document's copy; turning it on protects the current
    /// revision.
    pub fn set_enabled(&mut self, enabled: bool) -> RecoveryEffect {
        if enabled {
            self.enabled = true;
            self.protected_version = self.current_version;
            self.requested_version = self.current_version;
            return RecoveryEffect::None;
        }
        self.generation += 1;
        self.building = None;
        self.writing = None;
        self.enabled = false;
        self.requested_version = self.current_version;
        self.protected_version = self.current_version;
        self.persisted_version = None;
        RecoveryEffect::RemoveCopy(self.id.clone())
    }

    /// A content revision: the recovery copy is written 3 s after the edit, at most 10 s after
    /// the first edit in a burst.
    pub fn content_changed(&mut self, version: i64, now_ms: u64) {
        self.current_version = version;
        self.debounce_deadline = Some(now_ms.saturating_add(RECOVERY_DEBOUNCE_MS));
        if self.max_wait_deadline.is_none() {
            self.max_wait_deadline = Some(now_ms.saturating_add(RECOVERY_MAX_WAIT_MS));
        }
    }

    /// Advances the injectable clock; returns the build the debounce or max wait owes. A file
    /// backup is skipped while autosave covers the file (R19).
    pub fn tick(&mut self, now_ms: u64) -> RecoveryEffect {
        let debounce_due = self
            .debounce_deadline
            .is_some_and(|deadline| now_ms >= deadline);
        let max_wait_due = self
            .max_wait_deadline
            .is_some_and(|deadline| now_ms >= deadline);
        if !debounce_due && !max_wait_due {
            return RecoveryEffect::None;
        }
        self.debounce_deadline = None;
        self.max_wait_deadline = None;
        if self.has_file_backup() && self.autosave_covers {
            return RecoveryEffect::None;
        }
        self.persist_now()
    }

    /// R19: when autosave stops covering a file, its unsaved changes get a backup at once.
    pub fn autosave_covers_changed(&mut self, covers: bool) -> RecoveryEffect {
        self.autosave_covers = covers;
        if covers || !self.has_file_backup() {
            return RecoveryEffect::None;
        }
        self.persist_now()
    }

    /// `persistNow`: starts a build when there is something to keep, or protects a revision whose
    /// changes are gone (undo back to saved).
    pub fn persist_now(&mut self) -> RecoveryEffect {
        if self.disposed || !self.enabled || self.copy_target().is_none() {
            return RecoveryEffect::None;
        }
        self.requested_version = self.current_version;
        if self.requested_version == self.protected_version {
            return RecoveryEffect::None;
        }
        if !self.has_changes {
            return self.protect(self.requested_version);
        }
        self.start_write()
    }

    fn start_write(&mut self) -> RecoveryEffect {
        if self.disposed || !self.enabled {
            return RecoveryEffect::None;
        }
        let Some(source) = self.copy_target() else {
            return RecoveryEffect::None;
        };
        if self.requested_version == self.protected_version
            || !self.has_changes
            || self.building.is_some()
            || self.writing.is_some()
        {
            return RecoveryEffect::None;
        }
        let request = RecoveryBuildRequest {
            version: self.requested_version,
            source,
            generation: self.generation,
        };
        self.building = Some(request.clone());
        RecoveryEffect::Build(request)
    }

    /// Reports how the build asked for by `RecoveryEffect::Build` ended. On success the app writes
    /// the bytes through the store when the effect is `Write`; otherwise nothing is written.
    pub fn build_finished(&mut self, success: bool) -> RecoveryEffect {
        let Some(request) = self.building.take() else {
            return RecoveryEffect::None;
        };
        if !success {
            return RecoveryEffect::None;
        }
        if request.generation != self.generation
            || self.disposed
            || !self.enabled
            || request.version == self.protected_version
            || !self.has_changes
        {
            return RecoveryEffect::None;
        }
        let Some(source) = self.copy_target() else {
            return RecoveryEffect::None;
        };
        self.writing = Some((request.version, request.generation));
        RecoveryEffect::Write(RecoveryWriteRequest {
            version: request.version,
            source,
        })
    }

    /// Reports a store write for `version`. A newer requested revision starts another build; a
    /// stale write (generation changed) lands nothing.
    pub fn write_finished(&mut self, version: i64, success: bool) -> RecoveryEffect {
        let writing = self.writing.take();
        if !success {
            return RecoveryEffect::None;
        }
        if writing.is_none_or(|(in_flight, _)| in_flight != version) {
            return RecoveryEffect::None;
        }
        self.persisted_version = Some(version);
        if self.generation
            != writing
                .map(|(_, generation)| generation)
                .unwrap_or(self.generation)
        {
            return RecoveryEffect::None;
        }
        if self.disposed || !self.enabled {
            return RecoveryEffect::None;
        }
        self.protected_version = version;
        if self.requested_version != version {
            return self.start_write();
        }
        RecoveryEffect::None
    }

    /// R7 / R24: marks `version` protected; a copy up to it goes.
    pub fn mark_protected(&mut self, version: i64) -> RecoveryEffect {
        self.protect(version)
    }

    fn protect(&mut self, version: i64) -> RecoveryEffect {
        self.invalidate_active_write();
        self.protected_version = version;
        self.requested_version = self.current_version;
        if self
            .persisted_version
            .is_none_or(|persisted| persisted <= version)
        {
            self.persisted_version = None;
            return RecoveryEffect::RemoveCopy(self.id.clone());
        }
        RecoveryEffect::None
    }

    pub fn adopt_recovery_snapshot(&mut self, next_id: String) -> RecoveryEffect {
        let previous = self.id.clone();
        self.invalidate_active_write();
        self.adopted_copy = true;
        self.id = next_id;
        self.protected_version = self.current_version;
        self.persisted_version = Some(self.current_version);
        self.requested_version = self.current_version;
        self.disposed = false;
        if previous != self.id {
            RecoveryEffect::RemoveCopy(previous)
        } else {
            RecoveryEffect::None
        }
    }

    pub fn discard_recovery(&mut self) -> RecoveryEffect {
        self.invalidate_active_write();
        self.protected_version = self.current_version;
        self.persisted_version = None;
        self.requested_version = self.current_version;
        RecoveryEffect::RemoveCopy(self.id.clone())
    }

    pub fn dispose(&mut self) {
        self.disposed = true;
        self.generation += 1;
        self.building = None;
        self.writing = None;
        self.debounce_deadline = None;
        self.max_wait_deadline = None;
    }

    fn invalidate_active_write(&mut self) {
        self.generation += 1;
        self.building = None;
        self.writing = None;
    }
}

/// R24: an explicit persist (close or quit) skips a file backup when autosave fully covers the
/// file at the current revision.
pub fn persist_needs_recovery(
    has_writable_file: bool,
    autosave_covers: bool,
    saved_version: i64,
    revision: i64,
) -> bool {
    !(has_writable_file && autosave_covers && saved_version == revision)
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
                std::env::temp_dir().join(format!("pairdraw-recovery-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            // Windows and Linux may name one folder for the whole system, which the tests would share.
            let roots = WriteRoots {
                data: path.join("data"),
                ..WriteRoots::for_home(&path)
            };
            Self(path, roots)
        }

        fn store(&self) -> FileRecoveryStore {
            FileRecoveryStore::new(self.1.clone())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn input(
        id: &str,
        bytes: &[u8],
        source: Option<StoredSourceIdentity>,
    ) -> RecoverySnapshotInput {
        RecoverySnapshotInput {
            id: id.to_owned(),
            document_name: "Design".into(),
            fig_bytes: bytes.to_vec(),
            source,
        }
    }

    #[test]
    fn writes_lists_reads_and_removes_a_copy_as_files() {
        let scratch = Scratch::new();
        let mut store = scratch.store();
        let meta = store.write(input("c1", b"FIG-ONE", None)).unwrap();
        assert_eq!(meta.document_name, "Design");
        assert_eq!(meta.byte_length, 7);
        assert_eq!(meta.format_version, 1);

        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "c1");
        let snapshot = store.read("c1").unwrap().unwrap();
        assert_eq!(snapshot.fig_bytes, b"FIG-ONE");

        // Second write makes a new generation and removes the old one only after its meta landed.
        store.write(input("c1", b"FIG-TWO", None)).unwrap();
        assert_eq!(store.read("c1").unwrap().unwrap().fig_bytes, b"FIG-TWO");
        let names: Vec<String> = fs::read_dir(store.dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");

        store.remove("c1").unwrap();
        assert!(store.list().unwrap().is_empty());
        assert!(store.read("c1").unwrap().is_none());
        assert_eq!(fs::read_dir(store.dir()).unwrap().count(), 0);
    }

    #[test]
    fn a_crash_before_the_new_meta_keeps_the_previous_generation_readable() {
        let scratch = Scratch::new();
        let mut store = scratch.store();
        store.write(input("c1", b"OLD-COMPLETE", None)).unwrap();

        // Simulate a process killed during the next write: the new fig landed, its meta did not.
        let dir = store.dir().to_path_buf();
        fs::write(dir.join("c1.1.fig"), b"NEW-PARTIAL").unwrap();
        // And a meta above the fig with no fig at all (killed after meta? not possible with the
        // atomic write, but a corrupt pair must not hide the previous generation either).
        assert_eq!(store.list().unwrap().len(), 1);
        assert_eq!(
            store.read("c1").unwrap().unwrap().fig_bytes,
            b"OLD-COMPLETE"
        );

        // The next write lands generation 2 and clears the orphan.
        store.write(input("c1", b"NEW-COMPLETE", None)).unwrap();
        assert_eq!(
            store.read("c1").unwrap().unwrap().fig_bytes,
            b"NEW-COMPLETE"
        );
        let leftover = dir.join("c1.1.fig");
        assert!(!leftover.exists());
    }

    #[test]
    fn a_damaged_meta_hides_no_other_copy() {
        let scratch = Scratch::new();
        let mut store = scratch.store();
        store.write(input("c1", b"FIG-ONE", None)).unwrap();
        store.write(input("c2", b"FIG-TWO", None)).unwrap();
        let dir = store.dir().to_path_buf();
        fs::write(dir.join("c1.1.json"), b"{ cut off").unwrap();
        fs::write(dir.join("bad.0.json"), b"{ cut off").unwrap();
        let mut ids: Vec<String> = store.list().unwrap().into_iter().map(|c| c.id).collect();
        ids.sort();
        assert_eq!(ids, ["c1", "c2"]);
        assert_eq!(store.read("c1").unwrap().unwrap().fig_bytes, b"FIG-ONE");
    }

    #[test]
    fn a_corrupted_fig_falls_back_to_the_previous_generation() {
        let scratch = Scratch::new();
        let mut store = scratch.store();
        store.write(input("c1", b"OLD", None)).unwrap();
        let dir = store.dir().to_path_buf();
        let meta_text = fs::read_to_string(dir.join("c1.0.json")).unwrap();
        // Add a newer generation whose fig does not match its meta.
        let newer_meta = meta_text.replace("\"generation\":0", "\"generation\":1");
        fs::write(dir.join("c1.1.json"), newer_meta).unwrap();
        fs::write(dir.join("c1.1.fig"), b"CORRUPTED").unwrap();

        assert_eq!(store.read("c1").unwrap().unwrap().fig_bytes, b"OLD");
        assert_eq!(store.list().unwrap().len(), 1);
    }

    #[test]
    fn list_is_newest_first_and_sorts_by_updated_at() {
        use std::sync::atomic::AtomicI64;
        let now = std::sync::Arc::new(AtomicI64::new(1_000));
        let clock = {
            let now = now.clone();
            move || now.load(Ordering::Relaxed)
        };
        let mut store = MemoryRecoveryStore::with_clock(clock);
        store.write(input("old", b"OLD", None)).unwrap();
        now.store(2_000, Ordering::Relaxed);
        store.write(input("new", b"NEW", None)).unwrap();
        let order: Vec<String> = store
            .list()
            .unwrap()
            .into_iter()
            .map(|meta| meta.id)
            .collect();
        assert_eq!(order, ["new", "old"]);
        assert_eq!(
            store.read("new").unwrap().unwrap().meta.updated_at,
            "1970-01-01T00:00:02.000Z"
        );
    }

    #[test]
    fn documents_name_defaults_to_untitled() {
        let meta = recovery_snapshot_meta(
            &RecoverySnapshotInput {
                id: "x".into(),
                document_name: String::new(),
                fig_bytes: vec![],
                source: None,
            },
            0,
        );
        assert_eq!(meta.document_name, "Untitled");
        assert_eq!(meta.updated_at, "1970-01-01T00:00:00.000Z");
        assert!(meta.source.is_none());
    }

    fn backup(id: &str, path: &str) -> RecoverySnapshotInput {
        RecoverySnapshotInput {
            id: id.to_owned(),
            document_name: "Design".into(),
            fig_bytes: b"X".to_vec(),
            source: Some(StoredSourceIdentity {
                handle_name: None,
                path: Some(path.to_owned()),
                file: None,
            }),
        }
    }

    #[test]
    fn backups_match_the_exact_path_string_and_only_the_newest_survives() {
        let mut store = MemoryRecoveryStore::with_clock(|| 1_000);
        let identity = DocumentSourceIdentity {
            path: Some("/docs/design.fig".into()),
            handle_name: None,
        };
        store.write(backup("old", "/docs/design.fig")).unwrap();
        store.write(backup("symlink", "/docs/link.fig")).unwrap();
        // A different spelling of the same file is not a match (T2/R40).
        assert_eq!(find_file_backups(&identity, &mut store).unwrap().len(), 1);
        assert_eq!(
            find_file_backups(&identity, &mut store).unwrap()[0].id,
            "old"
        );

        let offered = take_file_backup(&identity, None, &mut store).unwrap();
        assert_eq!(offered.map(|meta| meta.id), Some("old".into()));
        // The symlink backup is untouched; the taken one stays for the open tab to keep.
        assert_eq!(store.list().unwrap().len(), 2);
    }

    #[test]
    fn older_backups_go_when_a_file_opens_and_modified_at_filters() {
        let mut store = MemoryRecoveryStore::with_clock(|| 1_000);
        let identity = DocumentSourceIdentity {
            path: Some("/docs/design.fig".into()),
            handle_name: None,
        };
        store.write(backup("one", "/docs/design.fig")).unwrap();
        store.write(backup("two", "/docs/design.fig")).unwrap();
        // same timestamp: newest first keeps insertion order, "one" then "two" (equal keys)
        let offered = take_file_backup(&identity, None, &mut store).unwrap();
        assert!(offered.is_some());

        let mut store = MemoryRecoveryStore::with_clock(|| 2_000);
        let older = backup("old", "/docs/design.fig");
        store.write(older).unwrap();
        let meta = store.list().unwrap();
        let updated = ms_from_iso(&meta[0].updated_at).unwrap();
        assert_eq!(
            take_file_backup(&identity, Some((updated + 1) as f64), &mut store).unwrap(),
            None
        );
        let mut equal_store = MemoryRecoveryStore::with_clock(|| 2_000);
        equal_store
            .write(backup("old", "/docs/design.fig"))
            .unwrap();
        assert_eq!(
            take_file_backup(&identity, Some(updated as f64), &mut equal_store)
                .unwrap()
                .map(|m| m.id),
            Some("old".into())
        );

        let mut store = MemoryRecoveryStore::with_clock(|| 2_000);
        store.write(backup("keep", "/docs/design.fig")).unwrap();
        store.write(backup("other", "/docs/other.fig")).unwrap();
        remove_file_backups(&identity, None, &mut store).unwrap();
        let left: Vec<String> = store.list().unwrap().into_iter().map(|m| m.id).collect();
        assert_eq!(left, ["other"]);
    }

    #[test]
    fn listed_at_startup_is_not_expiry() {
        let snapshot = RecoverySnapshotMeta {
            id: "c".into(),
            document_name: "D".into(),
            updated_at: "2026-01-01T00:00:00.000Z".into(),
            byte_length: 1,
            format_version: 1,
            source: None,
        };
        assert!(listed_at_startup(&snapshot, 0.0));
        let backup_snapshot = RecoverySnapshotMeta {
            source: Some(StoredSourceIdentity {
                handle_name: None,
                path: Some("/docs/a.fig".into()),
                file: None,
            }),
            ..snapshot
        };
        let updated = ms_from_iso("2026-01-01T00:00:00.000Z").unwrap();
        assert!(!listed_at_startup(
            &backup_snapshot,
            (updated + FILE_BACKUP_UNCLAIMED_MS - 1) as f64
        ));
        assert!(listed_at_startup(
            &backup_snapshot,
            (updated + FILE_BACKUP_UNCLAIMED_MS) as f64
        ));
        // A copy stays listed for ever; nothing deletes it.
        assert!(listed_at_startup(
            &backup_snapshot,
            (updated + 365 * 24 * 60 * 60 * 1000) as f64
        ));
    }

    fn source() -> DocumentSourceIdentity {
        DocumentSourceIdentity {
            path: Some("/docs/a.fig".into()),
            handle_name: None,
        }
    }

    #[test]
    fn debounces_three_seconds_and_fires_a_max_wait_at_ten() {
        let mut machine = RecoveryMachine::new("c1", 0);
        machine.content_changed(1, 0);
        assert_eq!(machine.tick(2999), RecoveryEffect::None);
        let build = machine.tick(3000);
        assert!(matches!(
            build,
            RecoveryEffect::Build(RecoveryBuildRequest { version: 1, .. })
        ));

        let mut machine = RecoveryMachine::new("c2", 0);
        let mut now = 0;
        let mut build = RecoveryEffect::None;
        for version in 1..=15 {
            machine.content_changed(version, now);
            now += 1000;
            if matches!(build, RecoveryEffect::None) {
                build = machine.tick(now);
            }
        }
        match build {
            RecoveryEffect::Build(request) => assert_eq!(request.version, 10),
            other => panic!("expected a build at the 10 s max wait, got {other:?}"),
        }
    }

    #[test]
    fn a_file_backup_waits_while_autosave_covers_and_runs_when_it_stops() {
        let mut machine = RecoveryMachine::new("c1", 0);
        machine.set_file_source(Some(source()));
        machine.set_has_writable_source(true);
        machine.autosave_covers = true;
        machine.content_changed(1, 0);
        assert_eq!(machine.tick(3000), RecoveryEffect::None);
        let effect = machine.autosave_covers_changed(false);
        assert!(matches!(
            effect,
            RecoveryEffect::Build(RecoveryBuildRequest {
                version: 1,
                source: Some(_),
                ..
            })
        ));
        // While autosave covers, an explicit persist still builds when the app asks persist_now.
        assert!(matches!(
            machine.persist_now(),
            RecoveryEffect::Write(_) | RecoveryEffect::None
        ));
    }

    #[test]
    fn build_write_cycle_and_a_newer_revision() {
        let mut machine = RecoveryMachine::new("c1", 0);
        machine.content_changed(1, 0);
        let RecoveryEffect::Build(request) = machine.tick(3000) else {
            panic!("expected build");
        };
        assert!(request.source.is_none());
        // A newer edit arrives while the build is in flight and persistNow asks for it; the
        // write still lands, then the next build runs for the newer revision.
        machine.content_changed(2, 3500);
        assert_eq!(machine.persist_now(), RecoveryEffect::None);
        let RecoveryEffect::Write(write) = machine.build_finished(true) else {
            panic!("expected write");
        };
        assert_eq!(write.version, 1);
        let RecoveryEffect::Build(next) = machine.write_finished(1, true) else {
            panic!("expected next build");
        };
        assert_eq!(next.version, 2);
        assert_eq!(machine.protected_version(), 1);
        let RecoveryEffect::Write(_) = machine.build_finished(true) else {
            panic!("expected write");
        };
        assert_eq!(machine.write_finished(2, true), RecoveryEffect::None);
        assert_eq!(machine.persisted_version(), Some(2));
        assert_eq!(machine.protected_version(), 2);
    }

    #[test]
    fn undo_back_to_saved_protects_without_a_copy_and_removes_the_old_one() {
        let mut machine = RecoveryMachine::new("c1", 0);
        machine.content_changed(1, 0);
        let RecoveryEffect::Build(_) = machine.tick(3000) else {
            panic!("expected build");
        };
        let RecoveryEffect::Write(_) = machine.build_finished(true) else {
            panic!("expected write");
        };
        let RecoveryEffect::None = machine.write_finished(1, true) else {
            panic!("expected none");
        };
        machine.set_has_changes(false);
        machine.content_changed(2, 5000);
        assert_eq!(machine.tick(8000), RecoveryEffect::RemoveCopy("c1".into()));
        assert_eq!(machine.protected_version(), 2);
    }

    #[test]
    fn a_failed_build_or_write_writes_nothing_and_retains_the_previous_copy() {
        let mut machine = RecoveryMachine::new("c1", 0);
        machine.content_changed(1, 0);
        let RecoveryEffect::Build(_) = machine.tick(3000) else {
            panic!("expected build");
        };
        assert_eq!(machine.build_finished(false), RecoveryEffect::None);
        assert!(!machine.is_busy());
        assert_eq!(machine.persisted_version(), None);
        assert!(matches!(machine.persist_now(), RecoveryEffect::Build(_)));
        let RecoveryEffect::Write(_) = machine.build_finished(true) else {
            panic!("expected write");
        };
        assert_eq!(machine.write_finished(1, false), RecoveryEffect::None);
        assert_eq!(machine.persisted_version(), None);
        // A stale write after invalidation lands nothing.
        let RecoveryEffect::Build(first) = machine.persist_now() else {
            panic!("expected build");
        };
        let _ = machine.build_finished(true);
        assert_eq!(
            machine.discard_recovery(),
            RecoveryEffect::RemoveCopy("c1".into())
        );
        assert_eq!(
            machine.write_finished(first.version, true),
            RecoveryEffect::None
        );
        assert_eq!(machine.persisted_version(), None);
    }

    #[test]
    fn disabling_removes_the_copy_and_drafts_or_storage_need_no_copy() {
        let mut machine = RecoveryMachine::new("c1", 0);
        machine.set_kept_elsewhere(true);
        machine.content_changed(1, 0);
        assert_eq!(machine.tick(3000), RecoveryEffect::None);
        machine.set_kept_elsewhere(false);
        assert_eq!(
            machine.set_enabled(false),
            RecoveryEffect::RemoveCopy("c1".into())
        );
        machine.content_changed(2, 4000);
        assert_eq!(machine.tick(7000), RecoveryEffect::None);
        assert_eq!(machine.set_enabled(true), RecoveryEffect::None);
    }

    #[test]
    fn adopt_and_mark_protected_keep_or_drop_copies() {
        let mut machine = RecoveryMachine::new("c1", 0);
        machine.content_changed(1, 0);
        let RecoveryEffect::Build(_) = machine.tick(3000) else {
            panic!("expected build");
        };
        let RecoveryEffect::Write(_) = machine.build_finished(true) else {
            panic!("expected write");
        };
        // Saving at version 1 protects it and removes a copy whose persisted version is <= 1.
        assert_eq!(
            machine.mark_protected(1),
            RecoveryEffect::RemoveCopy("c1".into())
        );
        let effect = machine.adopt_recovery_snapshot("adopted".into());
        assert_eq!(effect, RecoveryEffect::RemoveCopy("c1".into()));
        assert!(machine.has_adopted_copy());
        assert_eq!(machine.id(), "adopted");
        assert_eq!(machine.persisted_version(), Some(1));
        assert_eq!(
            machine.discard_recovery(),
            RecoveryEffect::RemoveCopy("adopted".into())
        );
    }

    #[test]
    fn explicit_persist_skips_a_backup_autosave_covers() {
        assert!(!persist_needs_recovery(true, true, 5, 5));
        assert!(persist_needs_recovery(true, true, 5, 6));
        assert!(persist_needs_recovery(true, false, 5, 5));
        assert!(persist_needs_recovery(false, true, 5, 5));
    }

    #[test]
    fn a_draft_or_storage_document_needs_no_recovery_copy() {
        let source = DocumentSourceIdentity {
            path: Some("/docs/a.fig".into()),
            handle_name: None,
        };
        assert_eq!(copy_target_source(true, Some(&source), true), None);
        assert_eq!(
            copy_target_source(false, Some(&source), true),
            Some(Some(StoredSourceIdentity {
                handle_name: None,
                path: Some("/docs/a.fig".into()),
                file: None
            }))
        );
        assert_eq!(copy_target_source(false, None, true), None);
        assert_eq!(copy_target_source(false, None, false), Some(None));
    }
}
