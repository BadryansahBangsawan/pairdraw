//! Transactions that were not finished when the app died. Chromium writes a large one to the disk
//! before it commits, with a log of what was there before, and undoes it at the next start. This does
//! the same to what was read.
//!
//! Format: `components/services/storage/indexed_db/scopes` of Chromium.

use super::super::cursor::Cursor;
use super::super::error;
use super::super::leveldb::Entries;
use super::coding::Prefix;
use crate::ReadError;

const SCOPES: u8 = 50;
const SCOPE: u8 = 1;
const LOG: u8 = 2;
const UNDO: u8 = 0;

/// What lay under each key before the unfinished transactions, the oldest state last.
pub struct Undone(Vec<(Vec<u8>, Option<Vec<u8>>)>);

pub fn undone(metadata: &Entries) -> Result<Undone, ReadError> {
    let mut unfinished = Vec::new();
    let mut before = Vec::new();
    // `metadata` is sorted, so every scope comes before the logs, and a log's entries come in the
    // order to undo them.
    for (key, value) in metadata {
        let (prefix, rest) = Prefix::read(key)?;
        let mut rest = Cursor::new(rest);
        if prefix.database != 0 || rest.peek() != Some(SCOPES) {
            continue;
        }
        rest.byte()?;
        match rest.byte()? {
            // A finished one has given up its locks, the first field.
            SCOPE if Cursor::new(value).peek() == Some(field(1)) => {
                unfinished.push(rest.varint()?);
            }
            LOG => {
                let scope = rest.varint()?;
                if unfinished.contains(&scope) && rest.byte()? == UNDO {
                    before.push(undo(value)?);
                }
            }
            _ => {}
        }
    }
    Ok(Undone(before))
}

impl Undone {
    pub fn apply(&self, mut entries: Entries, wanted: impl Fn(&Prefix) -> bool) -> Entries {
        for (key, value) in &self.0 {
            if !Prefix::read(key).is_ok_and(|(prefix, _)| wanted(&prefix)) {
                continue;
            }
            match value {
                Some(value) => entries.insert(key.clone(), value.clone()),
                None => entries.remove(key),
            };
        }
        entries
    }
}

/// The byte before a field of bytes in a protocol buffer.
const fn field(number: u8) -> u8 {
    number << 3 | 2
}

/// `LevelDBScopesUndoTask`: put a value back, or remove what was added.
fn undo(task: &[u8]) -> Result<(Vec<u8>, Option<Vec<u8>>), ReadError> {
    let mut task = Cursor::new(task);
    let operation = task.byte()?;
    let mut operand = Cursor::new(task.prefixed()?);
    let mut key = Vec::new();
    let mut value = Vec::new();
    while !operand.is_empty() {
        let name = operand.byte()?;
        let content = operand.prefixed()?.to_vec();
        match name {
            _ if name == field(1) => key = content,
            _ if name == field(2) => value = content,
            _ => return error("an unfinished transaction holds an unknown field"),
        }
    }
    match operation {
        _ if operation == field(1) => Ok((key, Some(value))),
        _ if operation == field(2) => Ok((key, None)),
        // Chromium has a third operation, for ranges, which it never writes.
        _ => error("an unfinished transaction holds an unknown operation"),
    }
}
