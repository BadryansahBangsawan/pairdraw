use std::path::Path;

use super::cursor::Cursor;
use super::leveldb::LevelDb;
use super::{error, sqlite, v8};
use crate::ReadError;
use crate::sqlite::failed;

/// `Local Storage/leveldb`, or `LocalStorage` in SQLite. LevelDB holds every origin, with the key `_<origin>\0<key>`.
pub fn local_storage(root: &Path, origin: &str) -> Result<Vec<(String, String)>, ReadError> {
    // Where this file is, Chromium uses it. What it moves there from LevelDB it first writes to
    // `LocalStorage.<extension>`, gives it this name when it is complete, and then removes LevelDB.
    let path = root.join("LocalStorage");
    if path.try_exists().map_err(|cause| failed(&path, &cause))? {
        return sqlite::local_storage(&path, origin);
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
pub fn text(bytes: &[u8]) -> Result<String, ReadError> {
    let mut input = Cursor::new(bytes);
    match input.byte()? {
        0 => v8::utf16(input.rest(), u16::from_le_bytes),
        1 => Ok(v8::latin1(input.rest())),
        kind => error(format!(
            "a string of localStorage is of an unknown kind {kind}"
        )),
    }
}
