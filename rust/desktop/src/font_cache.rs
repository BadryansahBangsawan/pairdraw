//! The downloaded fonts kept on disk (`editor/fonts/cache.ts`), in the folder and files the web app
//! writes, so that what it downloaded is found, counted and cleared here too. Everything here reads
//! or writes files: it is for a thread beside the window's (ADR-067).

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use app_editor_extras::fonts::cache::{
    self, CacheStorage, FILE_DIR, FontCacheEntry, FontCacheManifest, cache_key, hex_digest,
};

/// The fallback packs (`ensureFallbackPack`, its Arabic and CJK families), each with a character
/// only a file of its script draws.
pub(crate) const PACK: [(&str, char); 6] = [
    ("Noto Naskh Arabic", 'ا'),
    ("Noto Sans Arabic", 'ا'),
    ("Noto Sans SC", '的'),
    ("Noto Sans TC", '的'),
    ("Noto Sans JP", 'の'),
    ("Noto Sans KR", '한'),
];

/// One writer of the manifest at a time.
static FILES: Mutex<()> = Mutex::new(());

/// What the settings show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Summary {
    /// Faces: a family split into files is one font to the person.
    pub fonts: usize,
    pub bytes: f64,
    pub updated_at: Option<f64>,
}

/// The app's cache folder: `$APPLOCALDATA/cache/v1`, as the web app's desktop build names it.
pub fn app_folder() -> Option<PathBuf> {
    let roots = desktop_services::system_roots().ok()?;
    Some(
        roots
            .local_data
            .join(desktop_services::BUNDLE_IDENTIFIER)
            .join("cache/v1"),
    )
}

struct Folder<'a>(&'a Path);

impl Folder<'_> {
    /// A name of the manifest never leads out of the folder.
    fn path(&self, key: &str) -> Result<PathBuf, String> {
        let inside = Path::new(key)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        if inside {
            Ok(self.0.join(key))
        } else {
            Err(format!("Not a cache name: {key}"))
        }
    }
}

fn said(error: std::io::Error) -> String {
    error.to_string()
}

fn missing<T>(result: std::io::Result<T>) -> Result<Option<T>, String> {
    match result {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(said(error)),
    }
}

impl CacheStorage for Folder<'_> {
    fn read_bytes(&mut self, path: &str) -> Result<Option<Vec<u8>>, String> {
        missing(std::fs::read(self.path(path)?))
    }

    /// As `readCacheJSON`: a file that is not JSON is as good as none.
    fn read_json(&mut self, path: &str) -> Result<Option<serde_json::Value>, String> {
        let bytes = self.read_bytes(path)?;
        Ok(bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
    }

    fn remove_prefix(&mut self, prefix: &str) -> Result<(), String> {
        missing(std::fs::remove_dir_all(self.path(prefix)?)).map(|_| ())
    }

    /// Through a file beside it, so that a reader never finds half of one.
    fn write_bytes(&mut self, path: &str, data: &[u8]) -> Result<(), String> {
        let target = self.path(path)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(said)?;
        }
        let mut part = target.clone().into_os_string();
        part.push(".part");
        std::fs::write(&part, data)
            .and_then(|()| std::fs::rename(&part, &target))
            .map_err(said)
    }

    fn write_json(&mut self, path: &str, value: &serde_json::Value) -> Result<(), String> {
        self.write_bytes(path, value.to_string().as_bytes())
    }
}

/// Whether one of `buffers` has a glyph for one of `characters`.
pub(crate) fn draws(font: &[u8], characters: &str) -> bool {
    let units: Vec<u16> = characters.encode_utf16().collect();
    core_font_host::shape_segment_data(font, &[], &units, &Default::default())
        .is_some_and(|glyphs| glyphs.iter().any(|glyph| glyph.id != 0))
}

/// The file of one entry, when it is still the one that was written.
fn file(folder: &mut Folder<'_>, manifest: &FontCacheManifest, key: &str) -> Option<Vec<u8>> {
    let entry = manifest.get(key)?;
    let bytes = folder
        .read_bytes(&format!("{FILE_DIR}/{}", entry.file))
        .ok()??;
    (bytes.len() as f64 == entry.byte_length && hex_digest(&bytes) == entry.sha256).then_some(bytes)
}

/// The files of one download: the face's own, then the other parts of a split family.
fn files(folder: &mut Folder<'_>, manifest: &FontCacheManifest, key: &str) -> Option<Vec<Vec<u8>>> {
    let mut found = vec![file(folder, manifest, key)?];
    for part in 1.. {
        let next = format!("{key}-{part}");
        if manifest.get(&next).is_none() {
            break;
        }
        found.push(file(folder, manifest, &next)?);
    }
    Some(found)
}

/// What was downloaded before for this face and these characters; of a fallback pack, the parts
/// of the whole family that draw them.
pub(crate) fn read(
    root: &Path,
    family: &str,
    style: &str,
    characters: &str,
) -> Option<Vec<Vec<u8>>> {
    let _held = FILES.lock().unwrap_or_else(PoisonError::into_inner);
    let mut folder = Folder(root);
    let manifest = cache::read_manifest(&mut folder).ok()?;
    if let Some(found) = files(
        &mut folder,
        &manifest,
        &cache_key(family, style, characters),
    ) {
        return Some(found);
    }
    if !PACK.iter().any(|(held, _)| *held == family) {
        return None;
    }
    let mut whole = files(&mut folder, &manifest, &cache_key(family, style, ""))?;
    whole.retain(|font| draws(font, characters));
    (!whole.is_empty()).then_some(whole)
}

/// Keeps what one download brought.
pub(crate) fn keep(
    root: &Path,
    family: &str,
    style: &str,
    characters: &str,
    buffers: &[Vec<u8>],
) -> Result<(), String> {
    let _held = FILES.lock().unwrap_or_else(PoisonError::into_inner);
    let mut folder = Folder(root);
    // A manifest of another shape is started over, or nothing would ever be kept again.
    let mut manifest =
        cache::read_manifest(&mut folder).unwrap_or_else(|_| FontCacheManifest::empty());
    let key = cache_key(family, style, characters);
    let parts = format!("{key}-");
    manifest
        .entries
        .retain(|(held, _)| !held.starts_with(&parts));
    let updated_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |since| since.as_millis() as f64);
    for (part, data) in buffers.iter().enumerate() {
        let key = if part == 0 {
            key.clone()
        } else {
            format!("{parts}{part}")
        };
        let file = format!("{key}.ttf");
        folder.write_bytes(&format!("{FILE_DIR}/{file}"), data)?;
        manifest.set(
            key,
            FontCacheEntry {
                family: family.to_owned(),
                style: style.to_owned(),
                file,
                byte_length: data.len() as f64,
                sha256: hex_digest(data),
                updated_at,
            },
        );
    }
    cache::write_manifest(&mut folder, &manifest)
}

pub(crate) fn summary(root: &Path) -> Result<Summary, String> {
    let _held = FILES.lock().unwrap_or_else(PoisonError::into_inner);
    let mut folder = Folder(root);
    let all = cache::downloaded_font_cache_summary(&mut folder)?;
    let manifest = cache::read_manifest(&mut folder)?;
    let faces: HashSet<(&str, &str)> = manifest
        .values()
        .map(|entry| (entry.family.as_str(), entry.style.as_str()))
        .collect();
    Ok(Summary {
        fonts: faces.len(),
        bytes: all.byte_length,
        updated_at: all.updated_at,
    })
}

/// Removes the downloaded fonts, and nothing else of the folder.
pub(crate) fn clear(root: &Path) -> Result<(), String> {
    let _held = FILES.lock().unwrap_or_else(PoisonError::into_inner);
    cache::clear_downloaded_font_cache(&mut Folder(root))
}
