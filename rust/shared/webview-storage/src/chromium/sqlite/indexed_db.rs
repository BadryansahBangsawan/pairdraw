//! An origin's IndexedDB: a database file for every database a page made.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, Row};
use sha2::{Digest, Sha256};

use super::super::{blink, error, idb};
use super::{Room, Versions, bytes, key, meta};
use crate::sqlite::Database;
use crate::{Bytes, ReadError, Record, Value};

/// Version 2 moved the database's name from a table of its own into `meta`.
const VERSION: i64 = 2;

/// What `object_type` says of a row of `blobs`.
const BLOB: i64 = 0;
const FILE: i64 = 1;
const HANDLE: i64 = 2;

/// The records of `store` in the database that the page named `name`. `folder` is the origin's.
pub fn records(folder: &Path, name: &str, store: &str) -> Result<Option<Vec<Record>>, ReadError> {
    let path = folder.join(file_name(name));
    if !path
        .try_exists()
        .map_err(|cause| crate::sqlite::failed(&path, &cause))?
    {
        return Ok(None);
    }
    let database = Database::open(&path)?;
    let Some(versions) = Versions::of(&database)? else {
        return Ok(None);
    };
    if !(1..=VERSION).contains(&versions.written) || versions.compatible > VERSION {
        return versions.unknown();
    }
    if named(&database, versions.written)? != utf16(name) {
        return error("the database has another name than its file says");
    }
    let Some(store) = store_id(&database, store)? else {
        return Ok(None);
    };

    let mut blobs = Blobs::of(&database, &path)?;
    let mut records = Vec::new();
    // The index on the keys is one more thing that can be damaged.
    let damage = database.scan(
        "key, compression_type, value FROM records NOT INDEXED WHERE object_store_id = ?1",
        [store],
        |row| {
            let key = row.get_ref(1)?.as_bytes_or_null().ok().flatten();
            records.push((key.unwrap_or_default().to_vec(), record(row, &mut blobs)));
            Ok(())
        },
    )?;
    // As the page sees them. The keys are written so that their bytes sort alike.
    records.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut records: Vec<_> = records.into_iter().map(|(_, record)| record).collect();
    if let Some(error) = damage {
        records.push(lost(format!("some records are lost: {error}")));
    }
    Ok(Some(records))
}

/// The file of the database `name`, in Base32 (RFC 4648), which a file system without capitals keeps
/// apart. The empty name has a file of its own.
fn file_name(name: &str) -> String {
    const DIGITS: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    if name.is_empty() {
        return "0".to_owned();
    }
    let hash = Sha256::digest(utf16(name));
    hash.chunks(5)
        .flat_map(|five| {
            let bits = five
                .iter()
                .chain([&0; 5])
                .take(5)
                .fold(0, |bits, byte| bits << 8 | usize::from(*byte));
            // As many digits as it takes for the bytes there are.
            (0..(five.len() * 8).div_ceil(5)).map(move |digit| bits >> (35 - 5 * digit) & 31)
        })
        .filter_map(|digit| DIGITS.get(digit))
        .map(|digit| char::from(*digit))
        .collect()
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// The name the page gave the database.
fn named(database: &Database, version: i64) -> Result<Vec<u8>, ReadError> {
    if version >= 2 {
        return meta(database, "idb_name")?
            .map_or_else(|| error("the database does not say its name"), Ok);
    }
    let name = "SELECT name FROM indexed_db_metadata";
    database.connection.query_row(name, [], |row| {
        Ok(bytes(row.get_ref(0)?).map(<[u8]>::to_vec))
    })?
}

fn store_id(database: &Database, name: &str) -> Result<Option<i64>, ReadError> {
    let id = database.connection.query_row(
        "SELECT id FROM object_stores NOT INDEXED WHERE name = ?1",
        [utf16(name)],
        |row| row.get(0),
    );
    Ok(id.optional()?)
}

fn lost(message: String) -> Record {
    Record {
        key: Value::Undefined,
        value: Err(ReadError(message)),
    }
}

/// A row of its number, key, compression and value.
fn record(row: &Row, blobs: &mut Blobs) -> Record {
    let value = (|| {
        let value = blobs.room.unpack(row.get(2)?, bytes(row.get_ref(3)?)?)?;
        blink::read(&value, &blobs.of_record(row.get(0)?)?)
    })();
    let key = (|| key::read(bytes(row.get_ref(1)?)?))();
    match key {
        Ok(key) => Record { key, value },
        Err(error) => lost(error.0),
    }
}

/// The blobs and files that the records of a database refer to.
struct Blobs<'a> {
    database: &'a Database,
    /// Those that came from LevelDB stayed files. Theirs are here, by their number.
    files: PathBuf,
    /// A record's blobs, by the record's row. A value refers to them by their place.
    of_records: HashMap<i64, Vec<i64>>,
    room: Room,
}

impl<'a> Blobs<'a> {
    fn of(database: &'a Database, path: &Path) -> Result<Self, ReadError> {
        let mut of_records: HashMap<i64, Vec<i64>> = HashMap::new();
        // One without a record is held by a page that shows it.
        let references = "blob_row_id, record_row_id FROM blob_references NOT INDEXED
            WHERE record_row_id IS NOT NULL";
        let damage = database.scan(references, [], |row| {
            of_records.entry(row.get(2)?).or_default().push(row.get(1)?);
            Ok(())
        })?;
        if damage.is_some() {
            // With one lost the others would take its place. Without any, records that need them say
            // that they are missing.
            of_records.clear();
        }
        for blobs in of_records.values_mut() {
            blobs.sort_unstable();
        }
        let mut files = path.as_os_str().to_owned();
        files.push("_");
        Ok(Self {
            database,
            files: files.into(),
            of_records,
            room: Room::of(database)?,
        })
    }

    fn of_record(&mut self, record: i64) -> Result<Vec<Bytes>, ReadError> {
        let numbers = self.of_records.remove(&record).unwrap_or_default();
        let mut blobs = Vec::with_capacity(numbers.len());
        for number in numbers {
            blobs.extend(self.read(number)?);
        }
        Ok(blobs)
    }

    /// `None` for a handle of a file or folder, which values count apart.
    fn read(&mut self, number: i64) -> Result<Option<Bytes>, ReadError> {
        let failed = |cause: &str| ReadError(format!("the blob {number} {cause}"));
        let mut statement = self.database.connection.prepare(
            "SELECT object_type, size_bytes, bytes FROM blobs NOT INDEXED WHERE row_id = ?1",
        )?;
        let mut rows = statement.query([number])?;
        let row = rows.next()?.ok_or_else(|| failed("is missing"))?;
        match row.get(0)? {
            BLOB | FILE => {}
            HANDLE => return Ok(None),
            kind => return error(format!("the blob {number} is of the unknown kind {kind}")),
        }
        let length =
            u64::try_from(row.get::<_, i64>(1)?).map_err(|_| failed("has a negative size"))?;
        let Some(first) = row
            .get_ref(2)?
            .as_bytes_or_null()
            .map_err(|_| failed("is damaged"))?
        else {
            let number = u64::try_from(number).map_err(|_| failed("has no file"))?;
            let path = self.files.join(format!("{number:x}"));
            return idb::blob_file(path, number, length).map(Some);
        };
        self.room.take(length)?;
        let mut content = first.to_vec();
        self.overflow(number, length, &mut content)?;
        if content.len() as u64 != length {
            return error(format!(
                "the blob {number} has {} bytes instead of {length}",
                content.len()
            ));
        }
        Ok(Some(Bytes::Inline(content)))
    }

    /// What of a blob is beyond the 5 MB Chromium puts into one row.
    fn overflow(&self, number: i64, length: u64, content: &mut Vec<u8>) -> Result<(), ReadError> {
        let mut statement = self.database.connection.prepare(
            "SELECT chunk_index, bytes FROM overflow_blob_chunks WHERE blob_row_id = ?1
                ORDER BY chunk_index",
        )?;
        let mut rows = statement.query([number])?;
        let mut expected = 1;
        while (content.len() as u64) < length {
            let Some(row) = rows.next()? else { break };
            if row.get::<_, i64>(0)? != expected {
                return error(format!("a part of the blob {number} is missing"));
            }
            expected += 1;
            content.extend_from_slice(bytes(row.get_ref(1)?)?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::file_name;

    #[test]
    fn a_database_has_the_file_chromium_gives_it() {
        assert_eq!(
            file_name("pairdraw-cloud-local"),
            "CVNDPPOBH3ME7IDZN2YFET6Z5HHGCQWDANCFSBMJDJPPG4UMGIWQ"
        );
        assert_eq!(file_name(""), "0");
    }
}
