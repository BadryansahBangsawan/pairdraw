//! A LevelDB database, read without opening it: no lock is taken and nothing is recovered, compacted
//! or written, as LevelDB's own `open` does. The newest entry of a key wins by its sequence number,
//! so a reader of everything needs neither the levels nor the database's comparator.
//!
//! Format: `doc/table_format.md`, `doc/log_format.md` and `db/version_edit.cc` of google/leveldb.

mod checksum;
mod log;
mod snappy;
mod table;
mod version;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;

pub use snappy::decompress;

use super::error;
use crate::ReadError;
use version::Version;

/// How often a database that a running app changes is opened anew.
const ATTEMPTS: usize = 5;

/// One state of the database: its files held open. A table never changes, and of a log only what it
/// held at that moment is read.
pub struct LevelDb {
    tables: Vec<Source>,
    /// Oldest first.
    logs: Vec<Source>,
}

struct Source {
    name: String,
    file: File,
    length: u64,
}

pub type Entries = BTreeMap<Vec<u8>, Vec<u8>>;

impl LevelDb {
    /// `None` when `folder` holds no database.
    pub fn open(folder: &Path) -> Result<Option<Self>, ReadError> {
        let Some(mut version) = Version::read(folder)? else {
            return Ok(None);
        };
        for _ in 0..ATTEMPTS {
            let opened = Self::files(folder, &version);
            // A running app may have merged files away meanwhile, with data that is then missing
            // here. It writes a new version when it does.
            let Some(now) = Version::read(folder)? else {
                return Err(ReadError::busy("the storage was removed while it was read"));
            };
            if now == version {
                return opened.map(Some);
            }
            version = now;
        }
        Err(ReadError::busy("the storage changes while it is read"))
    }

    fn files(folder: &Path, version: &Version) -> Result<Self, ReadError> {
        let mut tables = Vec::with_capacity(version.tables.len());
        for (number, length) in &version.tables {
            let source = [format!("{number:06}.ldb"), format!("{number:06}.sst")]
                .iter()
                .find_map(|name| Source::open(folder, name).transpose())
                .unwrap_or_else(|| error(format!("the table {number:06}.ldb is missing")))?;
            if source.length < *length {
                return error(format!("{} is cut off", source.name));
            }
            tables.push(Source {
                length: *length,
                ..source
            });
        }
        let mut logs = Vec::with_capacity(version.logs.len());
        for name in &version.logs {
            match Source::open(folder, name)? {
                Some(source) => logs.push(source),
                None => return error(format!("the log {name} is missing")),
            }
        }
        Ok(Self { tables, logs })
    }

    /// The entries whose key `wanted` accepts.
    pub fn entries(&self, wanted: impl Fn(&[u8]) -> bool) -> Result<Entries, ReadError> {
        let mut newest: BTreeMap<Vec<u8>, (u64, Option<Vec<u8>>)> = BTreeMap::new();
        let mut add = |change: Change<'_>| {
            if !wanted(change.key) {
                return;
            }
            let value = || change.value.map(<[u8]>::to_vec);
            match newest.get_mut(change.key) {
                Some((sequence, _)) if *sequence > change.sequence => {}
                Some(entry) => *entry = (change.sequence, value()),
                None => {
                    newest.insert(change.key.to_vec(), (change.sequence, value()));
                }
            }
        };
        for source in &self.tables {
            table::read(&source.read()?, &mut add).map_err(|error| source.explain(&error))?;
        }
        for source in &self.logs {
            log::changes(&source.read()?, &mut add).map_err(|error| source.explain(&error))?;
        }
        Ok(newest
            .into_iter()
            .filter_map(|(key, (_, value))| Some((key, value?)))
            .collect())
    }
}

/// A change to one key. `value` is `None` for a deletion.
struct Change<'a> {
    key: &'a [u8],
    sequence: u64,
    value: Option<&'a [u8]>,
}

impl Source {
    fn open(folder: &Path, name: &str) -> Result<Option<Self>, ReadError> {
        let name = name.to_owned();
        // On Windows the standard library shares the file with whoever reads, writes or deletes it.
        let opened = File::open(folder.join(&name))
            .and_then(|file| file.metadata().map(|metadata| (file, metadata.len())));
        match opened {
            Ok((file, length)) => Ok(Some(Self { name, file, length })),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(cause) => Err(ReadError::io(
                format!("{name} cannot be read: {cause}"),
                &cause,
            )),
        }
    }

    fn read(&self) -> Result<Vec<u8>, ReadError> {
        let mut bytes = Vec::new();
        let read = |bytes: &mut Vec<u8>| -> io::Result<usize> {
            let mut file = &self.file;
            file.seek(SeekFrom::Start(0))?;
            file.take(self.length).read_to_end(bytes)
        };
        read(&mut bytes).map_err(|error| ReadError {
            why: self.explain(&error).why,
            ..ReadError::io("", &error)
        })?;
        if bytes.len() as u64 == self.length {
            Ok(bytes)
        } else {
            Err(self.explain(&"it is cut off"))
        }
    }

    fn explain(&self, cause: &dyn std::fmt::Display) -> ReadError {
        ReadError::new(format!("{} cannot be read: {cause}", self.name))
    }
}
