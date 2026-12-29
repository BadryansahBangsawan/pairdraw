//! Which files make up the database: the manifest that `CURRENT` names, and the logs in the folder.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use super::super::cursor::Cursor;
use super::super::error;
use super::log;
use crate::ReadError;

#[derive(PartialEq, Eq)]
pub struct Version {
    /// The length of every table by its number.
    pub tables: BTreeMap<u64, u64>,
    /// The names of the logs that are not in a table yet, oldest first.
    pub logs: Vec<String>,
}

impl Version {
    /// `None` when `folder` holds no database.
    pub fn read(folder: &Path) -> Result<Option<Self>, ReadError> {
        let explain = |cause: io::Error| {
            ReadError::io(
                format!("the storage's folder cannot be read: {cause}"),
                &cause,
            )
        };
        let names = match fs::read_dir(folder) {
            Ok(files) => files
                .map(|file| Ok(file?.file_name().to_string_lossy().into_owned()))
                .collect::<io::Result<Vec<_>>>()
                .map_err(explain)?,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(explain(error)),
        };
        let text = |name: &str| {
            fs::read(folder.join(name))
                .map_err(|cause| ReadError::io(format!("{name} cannot be read: {cause}"), &cause))
        };
        if !names.iter().any(|name| name == "CURRENT") {
            return if names.iter().any(|name| name.starts_with("MANIFEST-")) {
                error("the storage has no CURRENT file")
            } else {
                Ok(None)
            };
        }
        let current = text("CURRENT")?;
        let manifest = str::from_utf8(&current)
            .ok()
            .and_then(|name| name.strip_suffix('\n'))
            .filter(|name| names.iter().any(|other| other == name))
            .filter(|name| name.starts_with("MANIFEST-"));
        let Some(manifest) = manifest else {
            return error("the storage's CURRENT file names no manifest");
        };
        let edits = Edits::read(&text(manifest)?)
            .map_err(|cause| ReadError::new(format!("{manifest} cannot be read: {cause}")))?;

        let mut logs: Vec<(u64, String)> = names
            .into_iter()
            .filter_map(|name| {
                let number = name.strip_suffix(".log")?.parse().ok()?;
                Some((number, name))
            })
            .filter(|(number, _)| *number >= edits.log || *number == edits.previous_log)
            .collect();
        logs.sort();
        Ok(Some(Self {
            tables: edits.tables,
            logs: logs.into_iter().map(|(_, name)| name).collect(),
        }))
    }
}

/// What the records of a manifest add up to.
#[derive(Default)]
struct Edits {
    tables: BTreeMap<u64, u64>,
    log: u64,
    previous_log: u64,
}

impl Edits {
    fn read(manifest: &[u8]) -> Result<Self, ReadError> {
        let mut edits = Self::default();
        let mut log = None;
        for record in log::records(manifest)? {
            let mut fields = Cursor::new(&record);
            while !fields.is_empty() {
                match fields.varint()? {
                    // The comparator's name.
                    1 => drop(fields.prefixed()?),
                    2 => log = Some(fields.varint()?),
                    // The next file and the last sequence number.
                    3 | 4 => drop(fields.varint()?),
                    // Where the next compaction of a level starts.
                    5 => {
                        fields.varint()?;
                        fields.prefixed()?;
                    }
                    6 => {
                        fields.varint()?;
                        edits.tables.remove(&fields.varint()?);
                    }
                    7 => {
                        fields.varint()?;
                        let number = fields.varint()?;
                        edits.tables.insert(number, fields.varint()?);
                        // The smallest and the largest key.
                        fields.prefixed()?;
                        fields.prefixed()?;
                    }
                    9 => edits.previous_log = fields.varint()?,
                    tag => return error(format!("it holds an unknown field {tag}")),
                }
            }
        }
        match log {
            Some(log) => Ok(Self { log, ..edits }),
            None => error("it is cut off"),
        }
    }
}
