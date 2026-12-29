//! An origin's IndexedDB: all its databases in one LevelDB, by numbers the metadata gives names.
//!
//! Format: `content/browser/indexed_db/docs/leveldb_coding_scheme.md` of Chromium.

mod coding;
mod scopes;

use std::fs;
use std::path::{Path, PathBuf};

use super::leveldb::{Entries, LevelDb};
use super::{blink, error, sqlite};
use crate::{Bytes, ReadError, Record, Value};
pub use coding::DEEPEST_KEY;
use coding::{External, Prefix};

/// In place of an object store: the database's metadata.
const METADATA: u64 = 0;

/// What the third part of a key's prefix says about an object store's entries.
const DATA: u64 = 1;
const BLOBS: u64 = 3;

pub fn records(
    root: &Path,
    origin: &str,
    database: &str,
    store: &str,
) -> Result<Option<Vec<Record>>, ReadError> {
    let name = identifier(origin)?;
    let folder = root.join("IndexedDB");
    let Some(leveldb) = LevelDb::open(&folder.join(format!("{name}.indexeddb.leveldb")))? else {
        // Chromium uses its SQLite databases only where there is no LevelDB: while it moves the data
        // there LevelDB counts, and is removed when the last database is complete.
        return sqlite::records(&folder.join(&name), database, store);
    };
    // Everything the reader needs from one state: the metadata, and what must be undone.
    let metadata = leveldb.entries(|key| {
        Prefix::read(key).is_ok_and(|(prefix, _)| prefix.store == METADATA && prefix.index == 0)
    })?;
    let undone = scopes::undone(&metadata)?;
    let metadata = undone.apply(metadata, |prefix| {
        prefix.store == METADATA && prefix.index == 0
    });
    let Some(database) = database_id(&metadata, database)? else {
        return Ok(None);
    };
    let Some(store) = store_id(&metadata, database, store)? else {
        return Ok(None);
    };
    let of_store = |prefix: &Prefix| {
        prefix.database == database && prefix.store == store && matches!(prefix.index, DATA | BLOBS)
    };
    let entries =
        leveldb.entries(|key| Prefix::read(key).is_ok_and(|(prefix, _)| of_store(&prefix)))?;
    let entries = undone.apply(entries, of_store);

    let blobs = folder
        .join(format!("{name}.indexeddb.blob"))
        .join(format!("{database:x}"));
    let mut records = Vec::new();
    for (key, value) in &entries {
        let (prefix, user_key) = Prefix::read(key)?;
        if prefix.index != DATA {
            continue;
        }
        let externals = Prefix {
            index: BLOBS,
            ..prefix
        }
        .write(user_key);
        records.push(Record {
            key: coding::key(user_key)?,
            value: value_of(value, entries.get(&externals), &blobs),
        });
    }
    Ok(Some(records))
}

/// The origin in file names: `http_tauri.localhost_0`, 0 for the scheme's own port.
fn identifier(origin: &str) -> Result<String, ReadError> {
    let parts = origin.split_once("://").and_then(|(scheme, host)| {
        let (host, port) = host.rsplit_once(':').unwrap_or((host, "0"));
        let plain = |text: &str| {
            !text.is_empty()
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b".-+".contains(&byte))
        };
        [scheme, host, port]
            .into_iter()
            .all(plain)
            .then(|| format!("{scheme}_{host}_{port}"))
    });
    parts.map_or_else(|| error(format!("{origin} is no origin")), Ok)
}

fn database_id(metadata: &Entries, name: &str) -> Result<Option<u64>, ReadError> {
    for (key, value) in metadata {
        if coding::database_name(key)?.is_some_and(|found| found == name) {
            return coding::int(value).map(Some);
        }
    }
    Ok(None)
}

fn store_id(metadata: &Entries, database: u64, name: &str) -> Result<Option<u64>, ReadError> {
    for (key, value) in metadata {
        if let Some(store) = coding::store_name_key(key, database)?
            && coding::text(value)? == name
        {
            return Ok(Some(store));
        }
    }
    Ok(None)
}

fn value_of(record: &[u8], externals: Option<&Vec<u8>>, folder: &Path) -> Result<Value, ReadError> {
    let externals = match externals {
        Some(entry) => coding::externals(entry)?,
        None => Vec::new(),
    };
    let blobs = externals
        .iter()
        .map(|external| blob(external, folder))
        .collect::<Result<Vec<_>, _>>()?;
    blink::read(coding::without_version(record)?, &blobs)
}

fn blob(external: &External, folder: &Path) -> Result<Bytes, ReadError> {
    // Chromium writes no file for an empty blob.
    if external.length == 0 {
        return Ok(Bytes::Inline(Vec::new()));
    }
    let number = external.number;
    let path = folder
        .join(format!("{:02x}", (number & 0xff00) >> 8))
        .join(format!("{number:x}"));
    blob_file(path, number, external.length)
}

/// The blob `number`, which must be `length` bytes long, in a file of its own.
pub fn blob_file(path: PathBuf, number: u64, length: u64) -> Result<Bytes, ReadError> {
    let found = fs::metadata(&path)
        .map_err(|cause| ReadError::new(format!("the blob {number} cannot be read: {cause}")))?
        .len();
    if found == length {
        Ok(Bytes::File { path, length })
    } else {
        error(format!(
            "the blob {number} has {found} bytes instead of {length}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::leveldb::LevelDb;
    use super::coding::{self, Prefix};
    use super::{scopes, value_of};

    /// LevelDB's checksums keep damage from these fields, so it is done to them here directly.
    #[test]
    fn damaged_records_are_errors_or_other_values() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/chromium/undone/IndexedDB");
        let database = folder.join("http_tauri.localhost_0.indexeddb.leveldb");
        let entries = LevelDb::open(&database).unwrap().unwrap();
        let entries = entries.entries(|_| true).unwrap();
        let blobs = folder.join("http_tauri.localhost_0.indexeddb.blob/3");
        let read = |key: &[u8], value: &[u8], externals: Option<&Vec<u8>>| {
            if let Ok((_, user_key)) = Prefix::read(key) {
                let _ = coding::key(user_key);
            }
            let _ = coding::database_name(key);
            let _ = coding::store_name_key(key, 3);
            let _ = coding::externals(value);
            let _ = scopes::undone(&[(key.to_vec(), value.to_vec())].into());
            let _ = value_of(value, externals, &blobs);
        };
        let externals: Vec<_> = entries
            .iter()
            .filter(|(key, _)| Prefix::read(key).unwrap().0.index == super::BLOBS)
            .collect();
        for (key, value) in &entries {
            let blobs = externals
                .iter()
                .find(|(other, _)| other.get(4..) == key.get(4..));
            let blobs = blobs.map(|(_, value)| *value);
            for at in 0..key.len() {
                let mut key = key.clone();
                key[at] ^= 1 << (at % 8);
                read(&key, value, blobs);
                read(&key[..at], value, blobs);
            }
            // The start holds the structure; behind it lie long runs of plain bytes.
            for at in 0..value.len().min(700) {
                let mut value = value.clone();
                value[at] ^= 1 << (at % 8);
                read(key, &value, blobs);
                read(key, &value[..at], blobs);
            }
        }
    }
}
