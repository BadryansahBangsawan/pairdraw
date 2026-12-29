//! The SQLite databases an experiment lets Chromium use instead of LevelDB, first seen in 159.
//!
//! Format: `components/services/storage/dom_storage/sqlite/`, `content/browser/indexed_db/instance/
//! sqlite/database_connection.cc` and `sql/meta_table.cc` of Chromium.

mod indexed_db;
mod key;
mod local_storage;

use std::io::Read;

use rusqlite::OptionalExtension;
use rusqlite::types::ValueRef;

pub use indexed_db::records;
pub use local_storage::local_storage;

use super::error;
use super::leveldb::decompress as snappy;
use crate::ReadError;
use crate::sqlite::Database;

/// The versions of a database's tables (`sql::MetaTable`).
struct Versions {
    /// What Chromium wrote it with.
    written: i64,
    /// The oldest that can still read it.
    compatible: i64,
}

impl Versions {
    /// `None` when Chromium stopped before it made the tables. It then begins anew itself.
    fn of(database: &Database) -> Result<Option<Self>, ReadError> {
        if !database.has("meta")? {
            return Ok(None);
        }
        let number = |name| -> Result<i64, ReadError> {
            meta(database, name)?
                .and_then(|text| str::from_utf8(&text).ok()?.parse().ok())
                .map_or_else(|| error(format!("the database has no {name}")), Ok)
        };
        Ok(Some(Self {
            written: number("version")?,
            compatible: number("last_compatible_version")?,
        }))
    }

    fn unknown<T>(&self) -> Result<T, ReadError> {
        error(format!(
            "WebView2 keeps it in version {} of its SQLite format, which is not supported",
            self.written
        ))
    }
}

/// An entry of the table `meta`, whose values SQLite keeps as text.
fn meta(database: &Database, name: &str) -> Result<Option<Vec<u8>>, ReadError> {
    let value = database.connection.query_row(
        "SELECT value FROM meta NOT INDEXED WHERE key = ?1",
        [name],
        |row| Ok(bytes(row.get_ref(0)?).map(<[u8]>::to_vec)),
    );
    value.optional()?.transpose()
}

fn bytes(value: ValueRef<'_>) -> Result<&[u8], ReadError> {
    match value {
        ValueRef::Blob(bytes) | ValueRef::Text(bytes) => Ok(bytes),
        _ => error("the database lacks a value"),
    }
}

/// How many bytes a reader may still make of the database. Compressed data can claim, and even
/// give, thousands of times its size.
struct Room(u64);

impl Room {
    /// More than a page can keep in the tables, and what the database holds as it is.
    fn of(database: &Database) -> Result<Self, ReadError> {
        const UNPACKED: u64 = 1 << 30;
        let size = |pragma: &str| -> Result<u64, ReadError> {
            Ok(database
                .connection
                .query_row(pragma, [], |row| row.get::<_, u32>(0))?
                .into())
        };
        let size = size("PRAGMA page_count")? * size("PRAGMA page_size")?;
        Ok(Self(size.saturating_add(UNPACKED)))
    }

    fn take(&mut self, length: u64) -> Result<(), ReadError> {
        match self.0.checked_sub(length) {
            Some(rest) => {
                self.0 = rest;
                Ok(())
            }
            None => error("the database holds more than can be read"),
        }
    }

    /// The value a row holds, `kind` being its `compression_type`.
    fn unpack(&mut self, kind: i64, value: &[u8]) -> Result<Vec<u8>, ReadError> {
        let unpacked = match kind {
            0 => value.to_vec(),
            1 => {
                let length = zstd::zstd_safe::get_frame_content_size(value);
                let Ok(Some(length)) = length else {
                    return error("compressed data does not say its size");
                };
                self.take(length)?;
                return zstd(value, length);
            }
            2 => snappy(value)?,
            _ => return error(format!("the compression {kind} is not supported")),
        };
        self.take(unpacked.len() as u64)?;
        Ok(unpacked)
    }
}

/// Memory grows with what is really there, not with the `length` the data claims.
fn zstd(value: &[u8], length: u64) -> Result<Vec<u8>, ReadError> {
    let mut unpacked = Vec::new();
    zstd::Decoder::with_buffer(value)
        .and_then(|decoder| {
            decoder
                .single_frame()
                .take(length.saturating_add(1))
                .read_to_end(&mut unpacked)
        })
        .map_err(|cause| ReadError::new(format!("compressed data is damaged: {cause}")))?;
    if unpacked.len() as u64 == length {
        Ok(unpacked)
    } else {
        error("compressed data has another size than it says")
    }
}

#[cfg(test)]
mod tests {
    use super::Room;

    #[test]
    fn a_value_is_unpacked_by_its_kind() {
        let text = b"compressible ".repeat(100);
        let zstd = zstd::bulk::compress(&text, -4).unwrap();
        let snappy = snap::raw::Encoder::new().compress_vec(&text).unwrap();
        for (kind, value) in [(0, &text), (1, &zstd), (2, &snappy)] {
            assert_eq!(Room(1300).unpack(kind, value).as_ref(), Ok(&text));
            // What is left is for all values together.
            let mut room = Room(1301);
            room.unpack(kind, value).unwrap();
            assert!(room.unpack(kind, value).is_err());
        }
        assert!(Room(u64::MAX).unpack(3, &text).is_err());
    }

    #[test]
    fn damaged_compressed_data_never_gives_more_than_it_claims() {
        let text = b"compressible ".repeat(100);
        let packed = zstd::bulk::compress(&text, -4).unwrap();
        for at in 0..packed.len() {
            assert!(Room(u64::MAX).unpack(1, &packed[..at]).is_err());
            for bit in 0..8 {
                let mut packed = packed.clone();
                packed[at] ^= 1 << bit;
                if let Ok(value) = Room(1 << 20).unpack(1, &packed) {
                    assert!(value.len() <= 1 << 20);
                }
            }
        }
    }
}
