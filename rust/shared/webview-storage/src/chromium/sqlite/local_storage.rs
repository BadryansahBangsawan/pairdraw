use std::path::Path;

use rusqlite::OptionalExtension;

use super::super::{error, local_storage::text};
use super::{Room, Versions, bytes};
use crate::ReadError;
use crate::sqlite::Database;

const VERSION: i64 = 1;

/// The items of `origin` in the database at `path`, which holds those of every origin.
pub fn local_storage(path: &Path, origin: &str) -> Result<Vec<(String, String)>, ReadError> {
    let database = Database::open(path)?;
    let Some(versions) = Versions::of(&database)? else {
        return Ok(Vec::new());
    };
    if versions.compatible > VERSION {
        return versions.unknown();
    }
    // `StorageKey::Serialize` writes an origin as its URL.
    let map: Option<i64> = database
        .connection
        .query_row(
            "SELECT row_id FROM maps NOT INDEXED WHERE storage_key = ?1",
            [format!("{origin}/").as_bytes()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(map) = map else {
        return Ok(Vec::new());
    };
    let mut room = Room::of(&database)?;
    let mut statement = database.connection.prepare(
        "SELECT key, value_compression_type, value FROM map_entries WHERE map_id = ?1 ORDER BY key",
    )?;
    let mut rows = statement.query([map])?;
    let mut items: Vec<(String, String)> = Vec::new();
    let mut last: Option<Vec<u8>> = None;
    while let Some(row) = rows.next()? {
        let key = bytes(row.get_ref(0)?)?;
        // Keys that do not grow are a damaged tree, which could go round for ever.
        if last.as_deref().is_some_and(|last| last >= key) {
            return error("the database is damaged");
        }
        last = Some(key.to_vec());
        let value = room.unpack(row.get(1)?, bytes(row.get_ref(2)?)?)?;
        items.push((text(key)?, text(&value)?));
    }
    Ok(items)
}
