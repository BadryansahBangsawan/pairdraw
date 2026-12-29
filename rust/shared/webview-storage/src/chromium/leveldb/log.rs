//! The write-ahead log, whose record format the manifest uses too.

use super::super::cursor::Cursor;
use super::super::error;
use super::{Change, checksum};
use crate::ReadError;

const BLOCK: usize = 32 * 1024;
const HEADER: usize = 7;

const DELETION: u8 = 0;
const VALUE: u8 = 1;

/// The records of a log. A last one that ends with the file was being written when the app died, and
/// counts as never written, as LevelDB has it. Damage anywhere else is an error.
pub fn records(log: &[u8]) -> Result<Vec<Vec<u8>>, ReadError> {
    const FULL: u8 = 1;
    const FIRST: u8 = 2;
    const MIDDLE: u8 = 3;
    const LAST: u8 = 4;

    let mut records = Vec::new();
    let mut open: Option<Vec<u8>> = None;
    for block in log.chunks(BLOCK) {
        let mut block_left = Cursor::new(block);
        while block_left.rest().len() >= HEADER {
            let stored = u32::from_le_bytes(block_left.array()?);
            let length = usize::from(u16::from_le_bytes(block_left.array()?));
            let kind = block_left.rest().get(..1).unwrap_or_default();
            let part_kind = block_left.byte()?;
            if part_kind == 0 && length == 0 {
                // Space reserved and never written.
                break;
            }
            let Ok(part) = block_left.take(length) else {
                if block.len() == BLOCK {
                    return error("a log record is longer than its block");
                }
                return Ok(records);
            };
            if !checksum::matches(stored, [kind, part]) {
                return error("a log record is damaged");
            }
            match (part_kind, open.take()) {
                (FULL, None) => records.push(part.to_vec()),
                (FIRST, None) => open = Some(part.to_vec()),
                (MIDDLE | LAST, Some(mut record)) => {
                    record.extend_from_slice(part);
                    if part_kind == LAST {
                        records.push(record);
                    } else {
                        open = Some(record);
                    }
                }
                _ => return error("a log record is out of order"),
            }
        }
    }
    Ok(records)
}

/// The changes in a log, whose records are batches of them.
pub fn changes(log: &[u8], add: &mut impl FnMut(Change<'_>)) -> Result<(), ReadError> {
    for record in records(log)? {
        let mut batch = Cursor::new(&record);
        let first = u64::from_le_bytes(batch.array()?);
        let count = u32::from_le_bytes(batch.array()?);
        for index in 0..u64::from(count) {
            let kind = batch.byte()?;
            let key = batch.prefixed()?;
            let value = match kind {
                DELETION => None,
                VALUE => Some(batch.prefixed()?),
                _ => return error(format!("a log holds an unknown change {kind}")),
            };
            add(Change {
                key,
                sequence: first.saturating_add(index),
                value,
            });
        }
        if !batch.is_empty() {
            return error("a log batch holds more than it says");
        }
    }
    Ok(())
}
