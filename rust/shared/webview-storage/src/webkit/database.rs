//! The tables of the two databases (`SQLiteStorageArea.cpp`, `SQLiteIDBBackingStore.cpp`).

use std::collections::HashMap;
use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{OptionalExtension, Row};

use super::bytes::utf16;
use super::clone::{self, Blobs};
use super::key;
use crate::sqlite::Database;
use crate::{ReadError, Record, Value};

/// The items of the `localStorage` database at `path`. Of a damaged one, those that can be read.
pub fn items(path: &Path) -> Result<Vec<(String, String)>, ReadError> {
    let database = Database::open(path)?;
    if !database.has("ItemTable")? {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let damage = database.scan("key, value FROM ItemTable NOT INDEXED", [], |row| {
        if let (Some(key), Some(value)) = (text(row.get_ref(1)?), text(row.get_ref(2)?)) {
            items.push((key, value));
        }
        Ok(())
    })?;
    match damage {
        Some(error) if items.is_empty() => Err(error),
        _ => Ok(items),
    }
}

/// The records of the object store `store` in the IndexedDB database at `path`.
pub fn records(path: &Path, store: &str) -> Result<Option<Vec<Record>>, ReadError> {
    let database = Database::open(path)?;
    if !database.has("ObjectStoreInfo")? || !database.has("Records")? {
        return Ok(None);
    }
    let id: Option<i64> = database
        .connection
        .query_row(
            "SELECT id FROM ObjectStoreInfo NOT INDEXED WHERE name = ?1",
            [store],
            |row| row.get(0),
        )
        .optional()?;
    let Some(id) = id else {
        return Ok(None);
    };
    let blobs = Blobs {
        folder: path.parent().unwrap_or(Path::new("")).to_owned(),
        names: blob_names(&database)?,
    };
    let mut records = Vec::new();
    // The index on the keys needs WebKit's own order, and is one more thing that can be damaged.
    let damage = database.scan(
        "key, value FROM Records NOT INDEXED WHERE objectStoreID = ?1",
        [id],
        |row| {
            records.push(record(row, &blobs)?);
            Ok(())
        },
    )?;
    if let Some(error) = damage {
        records.push(Record {
            key: Value::Undefined,
            value: Err(ReadError(format!("some records are lost: {error}"))),
        });
    }
    Ok(Some(records))
}

fn record(row: &Row, blobs: &Blobs) -> Result<Record, ReadError> {
    let key = bytes(row.get_ref(1)?).and_then(key::read);
    let value = bytes(row.get_ref(2)?).and_then(|value| clone::read(value, blobs));
    Ok(match key {
        Ok(key) => Record { key, value },
        Err(error) => Record {
            key: Value::Undefined,
            value: Err(error),
        },
    })
}

fn bytes(value: ValueRef<'_>) -> Result<&[u8], ReadError> {
    match value {
        ValueRef::Blob(bytes) | ValueRef::Text(bytes) => Ok(bytes),
        _ => Err(ReadError("the record is empty".to_owned())),
    }
}

/// The names of the files that hold blobs, by the address values give for them.
fn blob_names(database: &Database) -> Result<HashMap<String, String>, ReadError> {
    let mut names = HashMap::new();
    if database.has("BlobFiles")? {
        // What damage loses here is reported by the records that need it.
        database.scan("blobURL, fileName FROM BlobFiles NOT INDEXED", [], |row| {
            if let (Some(url), Some(name)) = (text(row.get_ref(1)?), text(row.get_ref(2)?)) {
                names.insert(url, name);
            }
            Ok(())
        })?;
    }
    Ok(names)
}

/// Text, which WebKit binds as text or as UTF-16 in a blob.
fn text(value: ValueRef) -> Option<String> {
    match value {
        ValueRef::Text(text) => Some(String::from_utf8_lossy(text).into_owned()),
        ValueRef::Blob(bytes) => Some(utf16(bytes)),
        _ => None,
    }
}
