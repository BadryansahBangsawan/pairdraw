//! `src/app/editor/fonts/cache.ts`: the downloaded font cache, its manifest, and its summary,
//! over an injectable key/value cache seam.

use sha2::{Digest, Sha256};

/// One cached font file (`FontCacheEntry`).
#[derive(Clone, Debug, PartialEq)]
pub struct FontCacheEntry {
    pub family: String,
    pub style: String,
    pub file: String,
    pub byte_length: f64,
    pub sha256: String,
    pub updated_at: f64,
}

/// The cache's manifest (`FontCacheManifest`), `entries` keyed by cache key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FontCacheManifest {
    pub version: f64,
    pub entries: Vec<(String, FontCacheEntry)>,
}

impl FontCacheManifest {
    pub fn empty() -> Self {
        Self {
            version: 1.0,
            entries: Vec::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&FontCacheEntry> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, entry)| entry)
    }

    /// `manifest.entries[key] = entry`: replaced in place, or appended (a record keeps order).
    pub fn set(&mut self, key: String, entry: FontCacheEntry) {
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some((_, current)) => *current = entry,
            None => self.entries.push((key, entry)),
        }
    }

    /// The entries as `Object.values(manifest.entries)`: insertion order.
    pub fn values(&self) -> impl Iterator<Item = &FontCacheEntry> {
        self.entries.iter().map(|(_, entry)| entry)
    }
}

/// What the cache settings show (`DownloadedFontCacheSummary`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DownloadedFontCacheSummary {
    pub count: f64,
    pub byte_length: f64,
    pub updated_at: Option<f64>,
}

/// The app cache functions the font cache uses (`@/app/cache`), as a seam the native app fills.
pub trait CacheStorage {
    fn read_bytes(&mut self, path: &str) -> Result<Option<Vec<u8>>, String>;
    fn read_json(&mut self, path: &str) -> Result<Option<serde_json::Value>, String>;
    fn remove_prefix(&mut self, prefix: &str) -> Result<(), String>;
    fn write_bytes(&mut self, path: &str, data: &[u8]) -> Result<(), String>;
    fn write_json(&mut self, path: &str, value: &serde_json::Value) -> Result<(), String>;
}

/// The clock and hashing the cache uses (`Date.now`, `crypto.subtle.digest`).
pub trait CacheHost {
    fn now_ms(&self) -> f64;
}

pub const CACHE_DIR: &str = "font-cache/v1";
pub const MANIFEST_PATH: &str = "font-cache/v1/manifest";
pub const FILE_DIR: &str = "font-cache/v1/files";

/// `hexDigest(data)`: the SHA-256 of the bytes, lowercase hex.
pub fn hex_digest(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `hashText(value)`: the SHA-256 of its UTF-8 bytes.
pub fn hash_text(value: &str) -> String {
    hex_digest(value.as_bytes())
}

/// `cacheKey(family, style, characters)`: the hash of the family, style and the sorted, distinct
/// characters, joined with NULs.
pub fn cache_key(family: &str, style: &str, characters: &str) -> String {
    let mut seen: Vec<char> = Vec::new();
    for character in characters.chars() {
        if !seen.contains(&character) {
            seen.push(character);
        }
    }
    // `Array.from(new Set(characters)).sort()`: code points, compared by UTF-16 units.
    seen.sort_by(|a, b| {
        let au: Vec<u16> = a.to_string().encode_utf16().collect();
        let bu: Vec<u16> = b.to_string().encode_utf16().collect();
        au.cmp(&bu)
    });
    let joined: String = seen.into_iter().collect();
    hash_text(&format!("{family}\0{style}\0{joined}"))
}

/// Reads the manifest, validated as `cachedFontManifestSchema` does: `{version: 1,
/// entries: Record<string, {family, style, file, byteLength, sha256, updatedAt}>}`.
pub fn read_manifest(storage: &mut dyn CacheStorage) -> Result<FontCacheManifest, String> {
    let Some(value) = storage.read_json(MANIFEST_PATH)? else {
        return Ok(FontCacheManifest::empty());
    };
    parse_manifest(&value)
}

fn parse_manifest(value: &serde_json::Value) -> Result<FontCacheManifest, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "Invalid manifest: not an object".to_owned())?;
    if object.get("version").and_then(serde_json::Value::as_f64) != Some(1.0) {
        return Err("Invalid manifest: version".to_owned());
    }
    let entries = object
        .get("entries")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| "Invalid manifest: entries".to_owned())?;
    let mut manifest = FontCacheManifest {
        version: 1.0,
        entries: Vec::new(),
    };
    for (key, entry) in entries {
        let entry = entry
            .as_object()
            .ok_or_else(|| "Invalid manifest: entry".to_owned())?;
        let text = |name: &str| {
            entry
                .get(name)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("Invalid manifest: {name}"))
        };
        let number = |name: &str| {
            entry
                .get(name)
                .and_then(serde_json::Value::as_f64)
                .ok_or_else(|| format!("Invalid manifest: {name}"))
        };
        manifest.entries.push((
            key.clone(),
            FontCacheEntry {
                family: text("family")?,
                style: text("style")?,
                file: text("file")?,
                byte_length: number("byteLength")?,
                sha256: text("sha256")?,
                updated_at: number("updatedAt")?,
            },
        ));
    }
    Ok(manifest)
}

/// `writeManifest(manifest)`.
pub fn write_manifest(
    storage: &mut dyn CacheStorage,
    manifest: &FontCacheManifest,
) -> Result<(), String> {
    let entries = manifest
        .entries
        .iter()
        .map(|(key, entry)| {
            (
                key.clone(),
                serde_json::json!({
                    "family": entry.family,
                    "style": entry.style,
                    "file": entry.file,
                    "byteLength": entry.byte_length,
                    "sha256": entry.sha256,
                    "updatedAt": entry.updated_at,
                }),
            )
        })
        .collect::<serde_json::Map<String, serde_json::Value>>();
    let value = serde_json::json!({ "version": 1, "entries": entries });
    storage.write_json(MANIFEST_PATH, &value)
}

/// `downloadedFontCacheSummary()`: the count, the summed byte length and the newest update.
pub fn downloaded_font_cache_summary(
    storage: &mut dyn CacheStorage,
) -> Result<DownloadedFontCacheSummary, String> {
    let manifest = read_manifest(storage)?;
    let entries: Vec<&FontCacheEntry> = manifest.values().collect();
    let byte_length = entries.iter().map(|entry| entry.byte_length).sum();
    let updated_at = entries
        .iter()
        .map(|entry| entry.updated_at)
        .reduce(f64::max);
    Ok(DownloadedFontCacheSummary {
        count: entries.len() as f64,
        byte_length,
        updated_at,
    })
}

/// `clearDownloadedFontCache()`.
pub fn clear_downloaded_font_cache(storage: &mut dyn CacheStorage) -> Result<(), String> {
    storage.remove_prefix(CACHE_DIR)
}

/// One cached face (`DownloadedFontCache.read`/`write` in `@pairdraw/core/text`).
pub trait FontCacheIo {
    fn read(
        &mut self,
        family: &str,
        style: &str,
        characters: &str,
    ) -> Result<Option<Vec<u8>>, String>;
    fn write(
        &mut self,
        family: &str,
        style: &str,
        data: &[u8],
        characters: &str,
    ) -> Result<(), String>;
}

/// `createTauriDownloadedFontCache()`: reads and writes go through one queue in the original; a
/// plain struct runs them in call order.
pub struct DownloadedFontCache<'a> {
    storage: &'a mut dyn CacheStorage,
    host: &'a dyn CacheHost,
}

impl<'a> DownloadedFontCache<'a> {
    pub fn new(storage: &'a mut dyn CacheStorage, host: &'a dyn CacheHost) -> Self {
        Self { storage, host }
    }
}

impl FontCacheIo for DownloadedFontCache<'_> {
    /// A cached file whose length or SHA-256 differs from the manifest is a miss.
    fn read(
        &mut self,
        family: &str,
        style: &str,
        characters: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        let manifest = read_manifest(self.storage)?;
        let key = cache_key(family, style, characters);
        let Some(entry) = manifest.get(&key) else {
            return Ok(None);
        };
        let path = format!("{FILE_DIR}/{}", entry.file);
        let Some(buffer) = self.storage.read_bytes(&path)? else {
            return Ok(None);
        };
        if buffer.len() as f64 != entry.byte_length {
            return Ok(None);
        }
        if hex_digest(&buffer) != entry.sha256 {
            return Ok(None);
        }
        Ok(Some(buffer))
    }

    fn write(
        &mut self,
        family: &str,
        style: &str,
        data: &[u8],
        characters: &str,
    ) -> Result<(), String> {
        let key = cache_key(family, style, characters);
        let sha256 = hex_digest(data);
        let file = format!("{key}.ttf");
        self.storage
            .write_bytes(&format!("{FILE_DIR}/{file}"), data)?;
        let mut manifest = read_manifest(self.storage)?;
        manifest.set(
            key,
            FontCacheEntry {
                family: family.to_owned(),
                style: style.to_owned(),
                file,
                byte_length: data.len() as f64,
                sha256,
                updated_at: self.host.now_ms(),
            },
        );
        write_manifest(self.storage, &manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_key_sorts_distinct_characters() {
        let a = cache_key("Inter", "Regular", "baab");
        let b = cache_key("Inter", "Regular", "ab");
        assert_eq!(a, b);
        assert_ne!(a, cache_key("Inter", "Bold", "ab"));
        assert_eq!(hash_text(""), hex_digest(b""));
        assert_eq!(hash_text("abc").len(), 64);
    }

    struct Memory(Vec<(String, serde_json::Value)>);

    impl CacheStorage for Memory {
        fn read_bytes(&mut self, _path: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(None)
        }
        fn read_json(&mut self, path: &str) -> Result<Option<serde_json::Value>, String> {
            Ok(self
                .0
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, v)| v.clone()))
        }
        fn remove_prefix(&mut self, prefix: &str) -> Result<(), String> {
            self.0.retain(|(path, _)| !path.starts_with(prefix));
            Ok(())
        }
        fn write_bytes(&mut self, _path: &str, _data: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn write_json(&mut self, path: &str, value: &serde_json::Value) -> Result<(), String> {
            self.0.retain(|(p, _)| p != path);
            self.0.push((path.to_owned(), value.clone()));
            Ok(())
        }
    }

    #[test]
    fn manifest_round_trips_and_summarises() {
        let mut storage = Memory(Vec::new());
        let mut manifest = FontCacheManifest::empty();
        manifest.set(
            "k".to_owned(),
            FontCacheEntry {
                family: "Inter".to_owned(),
                style: "Regular".to_owned(),
                file: "k.ttf".to_owned(),
                byte_length: 10.0,
                sha256: "abc".to_owned(),
                updated_at: 5.0,
            },
        );
        write_manifest(&mut storage, &manifest).unwrap();
        let summary = downloaded_font_cache_summary(&mut storage).unwrap();
        assert_eq!(
            summary,
            DownloadedFontCacheSummary {
                count: 1.0,
                byte_length: 10.0,
                updated_at: Some(5.0)
            }
        );
        assert_eq!(read_manifest(&mut storage).unwrap(), manifest);
        clear_downloaded_font_cache(&mut storage).unwrap();
        assert!(storage.0.is_empty());
    }
}
