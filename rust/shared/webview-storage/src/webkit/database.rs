//! The tables of the two databases (`SQLiteStorageArea.cpp`, `SQLiteIDBBackingStore.cpp`).

use std::collections::HashMap;
use std::path::Path;

use rusqlite::config::DbConfig;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Params, Row, Statement};

use super::bytes::utf16;
use super::clone::{self, Blobs};
use super::key;
use super::snapshot::Snapshot;
use crate::{ReadError, Record, Value};

impl From<rusqlite::Error> for ReadError {
    fn from(error: rusqlite::Error) -> Self {
        ReadError(format!("the database could not be read: {error}"))
    }
}

/// An open copy of a database.
struct Database {
    // Closed before the copy it reads is deleted.
    connection: Connection,
    _snapshot: Snapshot,
}

impl Database {
    fn open(path: &Path) -> Result<Self, ReadError> {
        let snapshot = Snapshot::take(path)?;
        // Not read-only: SQLite then could not recover the log.
        let connection = Connection::open_with_flags(
            snapshot.path(),
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        // WebKit makes neither, and those of a damaged or prepared file must not run.
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false)?;
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)?;
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
        // The copy is thrown away, so its log need not be written back to it.
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
        Ok(Self {
            connection,
            _snapshot: snapshot,
        })
    }

    /// Whether there is a table `name`. WebKit creates the file first, and an app can stop between.
    fn has(&self, name: &str) -> Result<bool, ReadError> {
        let found = self
            .connection
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [name],
                |_| Ok(()),
            )
            .optional()?;
        Ok(found.is_some())
    }

    /// Gives `each` the rows of `from`, whose first column is their number, as far as they can be
    /// read. Where the file is damaged the rows are read once more from the end, so that only those
    /// at the damaged place are lost, and the error is returned.
    fn scan<P: Params + Copy>(
        &self,
        from: &str,
        parameters: P,
        mut each: impl FnMut(&Row) -> Result<(), ReadError>,
    ) -> Result<Option<ReadError>, ReadError> {
        let mut forward = self
            .connection
            .prepare(&format!("SELECT rowid, {from} ORDER BY rowid"))?;
        let mut last = i64::MIN;
        let Some(damage) = rows(&mut forward, parameters, |number, row| {
            // Numbers that do not grow are a damaged tree, which could go round for ever.
            if number <= last {
                return Err(damaged());
            }
            last = number;
            each(row).map(|()| true)
        }) else {
            return Ok(None);
        };
        let mut backward = self
            .connection
            .prepare(&format!("SELECT rowid, {from} ORDER BY rowid DESC"))?;
        let mut first = i64::MAX;
        rows(&mut backward, parameters, |number, row| {
            if number <= last || number >= first {
                return Ok(false);
            }
            first = number;
            each(row).map(|()| true)
        });
        Ok(Some(damage))
    }
}

fn damaged() -> ReadError {
    ReadError("the database is damaged".to_owned())
}

/// Every row until `each` says no more, and what went wrong.
fn rows(
    statement: &mut Statement,
    parameters: impl Params,
    mut each: impl FnMut(i64, &Row) -> Result<bool, ReadError>,
) -> Option<ReadError> {
    let run = || -> Result<(), ReadError> {
        let mut rows = statement.query(parameters)?;
        while let Some(row) = rows.next()? {
            if !each(row.get(0)?, row)? {
                break;
            }
        }
        Ok(())
    };
    run().err()
}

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
