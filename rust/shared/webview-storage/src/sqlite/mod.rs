//! SQLite databases that another app wrote, and may have open.

mod snapshot;

use std::path::Path;

use rusqlite::config::DbConfig;
use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, Params, Row, Statement};

use crate::{Cause, ReadError};
use snapshot::Snapshot;
pub use snapshot::last_change;

impl From<rusqlite::Error> for ReadError {
    fn from(error: rusqlite::Error) -> Self {
        let why = format!("the database could not be read: {error}");
        let cause = match error.sqlite_error_code() {
            // SQLite writes to the copy when it recovers a log.
            Some(ErrorCode::DiskFull) => Cause::Space,
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Cause::Busy,
            _ => Cause::Data,
        };
        ReadError { why, cause }
    }
}

/// An open copy of a database.
pub struct Database {
    // Closed before the copy it reads is deleted.
    pub connection: Connection,
    _snapshot: Snapshot,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, ReadError> {
        let snapshot = Snapshot::take(path)?;
        // Not read-only: SQLite then could not recover the log.
        let connection = Connection::open_with_flags(
            snapshot.path(),
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        // Views and triggers are not needed to read, and those of a prepared file must not run.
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

    /// Whether there is a table `name`. The file is created first, and an app can stop between.
    pub fn has(&self, name: &str) -> Result<bool, ReadError> {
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
    pub fn scan<P: Params + Copy>(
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
    ReadError::new("the database is damaged")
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

/// What the system said about a file.
pub fn failed(path: &Path, error: &std::io::Error) -> ReadError {
    ReadError::io(format!("could not read {}: {error}", path.display()), error)
}
