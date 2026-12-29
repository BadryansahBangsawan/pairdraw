//! A private copy of an SQLite database that another app may have open.
//!
//! SQLite cannot open a database with a write-ahead log without making or changing files beside it,
//! and would even empty the log when it closes. So it only ever sees a copy. The `-shm` file is an
//! index of the log that SQLite makes anew.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use super::failed;
use crate::ReadError;

const ATTEMPTS: usize = 5;
const PAUSE: Duration = Duration::from_millis(50);
/// The log's header names its generation. An app begins a new one when it has written
/// the log back.
const LOG_HEADER: u64 = 32;

/// Deleted when it is dropped.
pub struct Snapshot {
    folder: TempDir,
}

impl Snapshot {
    /// Copies the database at `path`. Should its app write it back to the file meanwhile, the copy
    /// could mix two states, and is made again.
    pub fn take(path: &Path) -> Result<Self, ReadError> {
        Self::take_while(path, || {})
    }

    /// `copied` runs after each copy, for a test to change the database meanwhile.
    fn take_while(path: &Path, mut copied: impl FnMut()) -> Result<Self, ReadError> {
        for _ in 0..ATTEMPTS {
            let before = State::of(path)?;
            let snapshot = Self::copy(path)?;
            copied();
            if State::of(path)? == before {
                return Ok(snapshot);
            }
            thread::sleep(PAUSE);
        }
        Err(ReadError::busy(format!(
            "{} is being written to",
            path.display()
        )))
    }

    pub fn path(&self) -> PathBuf {
        self.folder.path().join("database")
    }

    fn copy(path: &Path) -> Result<Self, ReadError> {
        // Only its owner can open this folder.
        let folder = tempfile::Builder::new()
            .prefix("pairdraw-")
            .tempdir()
            .map_err(|error| ReadError::io(format!("no temporary folder: {error}"), &error))?;
        let snapshot = Self { folder };
        copy_file(path, &snapshot.path())?;
        // The log last: it only grows until its header changes, so what the copied file lacks is in it.
        for suffix in ["-journal", "-wal"] {
            let from = beside(path, suffix);
            match fs::symlink_metadata(&from) {
                Ok(_) => copy_file(&from, &beside(&snapshot.path(), suffix))?,
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(failed(&from, &error)),
            }
        }
        Ok(snapshot)
    }
}

/// When the database at `path` last changed, in the file itself or in its log.
pub fn last_change(path: &Path) -> SystemTime {
    [path.to_owned(), beside(path, "-wal")]
        .iter()
        .filter_map(|path| fs::metadata(path).ok()?.modified().ok())
        .max()
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

/// What changes when a database's log is written back to it, or begun anew.
#[derive(PartialEq)]
struct State {
    length: u64,
    modified: Option<SystemTime>,
    log: Vec<u8>,
}

impl State {
    fn of(path: &Path) -> Result<Self, ReadError> {
        let metadata = fs::metadata(path).map_err(|error| failed(path, &error))?;
        let log = beside(path, "-wal");
        let mut header = Vec::new();
        match File::open(&log) {
            Ok(file) => {
                file.take(LOG_HEADER)
                    .read_to_end(&mut header)
                    .map_err(|error| failed(&log, &error))?;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(failed(&log, &error)),
        }
        Ok(Self {
            length: metadata.len(),
            modified: metadata.modified().ok(),
            log: header,
        })
    }
}

/// The bytes only, into a file of our own: a copy of a file that is read-only must not be.
fn copy_file(from: &Path, to: &Path) -> Result<(), ReadError> {
    let mut source = File::open(from).map_err(|error| failed(from, &error))?;
    File::create_new(to)
        .and_then(|mut target| io::copy(&mut source, &mut target))
        .map(|_| ())
        .map_err(|error| {
            ReadError::io(
                format!("could not copy {}: {error}", from.display()),
                &error,
            )
        })
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cause;

    #[test]
    fn a_database_that_keeps_changing_is_busy_and_not_damaged() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("changing");
        let mut length = 1;
        fs::write(&path, vec![0; length]).unwrap();
        let taken = Snapshot::take_while(&path, || {
            length += 1;
            fs::write(&path, vec![0; length]).unwrap();
        });
        assert_eq!(taken.err().map(|error| error.cause), Some(Cause::Busy));
        assert!(Snapshot::take(&path).is_ok());
    }
}
