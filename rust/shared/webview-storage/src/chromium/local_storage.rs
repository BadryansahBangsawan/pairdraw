use std::path::Path;

use super::cursor::Cursor;
use super::leveldb::LevelDb;
use super::{SQLITE, error, v8};
use crate::ReadError;

/// `Local Storage/leveldb` holds every origin, with the key `_<origin>\0<key>`.
pub fn local_storage(root: &Path, origin: &str) -> Result<Vec<(String, String)>, ReadError> {
    // Where it exists, Chromium uses it and leaves LevelDB as it was.
    if root.join("LocalStorage").exists() {
        return error(format!("localStorage cannot be read: {SQLITE}"));
    }
    let Some(database) = LevelDb::open(&root.join("Local Storage").join("leveldb"))? else {
        return Ok(Vec::new());
    };
    let prefix = format!("_{origin}\0").into_bytes();
    database
        .entries(|key| key.starts_with(&prefix))?
        .iter()
        .map(|(key, value)| {
            Ok((
                text(key.get(prefix.len()..).unwrap_or_default())?,
                text(value)?,
            ))
        })
        .collect()
}

/// A string after the byte that says how it is written.
fn text(bytes: &[u8]) -> Result<String, ReadError> {
    let mut input = Cursor::new(bytes);
    match input.byte()? {
        0 => v8::utf16(input.rest(), u16::from_le_bytes),
        1 => Ok(v8::latin1(input.rest())),
        kind => error(format!(
            "a string of localStorage is of an unknown kind {kind}"
        )),
    }
}
