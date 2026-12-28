//! A sorted table (`.ldb`).

use super::super::cursor::Cursor;
use super::super::error;
use super::{Change, checksum, decompress};
use crate::ReadError;

const FOOTER: usize = 48;
const MAGIC: u64 = 0xdb47_7524_8b80_fb57;
/// Behind every block: how it is compressed, and its checksum.
const TRAILER: usize = 5;

pub fn read(table: &[u8], add: &mut impl FnMut(Change<'_>)) -> Result<(), ReadError> {
    let Some((body, footer)) = table.split_last_chunk::<FOOTER>() else {
        return error("it is cut off");
    };
    if !footer.ends_with(&MAGIC.to_le_bytes()) {
        return error("it is no table");
    }
    let mut footer = Cursor::new(footer);
    Handle::read(&mut footer)?;
    let index = block(body, &Handle::read(&mut footer)?)?;

    let mut end = 0;
    entries(&index, |_, handle| {
        let handle = Handle::read(&mut Cursor::new(handle))?;
        // The blocks lie in order. Without this a damaged index could name one block endlessly.
        if handle.offset < end {
            return error("its blocks overlap");
        }
        end = handle.offset.saturating_add(handle.length);
        entries(&block(body, &handle)?, |key, value| {
            let Some((key, tail)) = key.split_last_chunk::<8>() else {
                return error("a key is too short");
            };
            let tail = u64::from_le_bytes(*tail);
            let value = match tail & 0xff {
                0 => None,
                1 => Some(value),
                kind => return error(format!("it holds an unknown change {kind}")),
            };
            add(Change {
                key,
                sequence: tail >> 8,
                value,
            });
            Ok(())
        })
    })
}

struct Handle {
    offset: usize,
    length: usize,
}

impl Handle {
    fn read(fields: &mut Cursor<'_>) -> Result<Self, ReadError> {
        Ok(Self {
            offset: fields.length()?,
            length: fields.length()?,
        })
    }
}

fn block(body: &[u8], handle: &Handle) -> Result<Vec<u8>, ReadError> {
    let mut rest = Cursor::new(body);
    rest.take(handle.offset)?;
    let data = rest.take(handle.length)?;
    let kind = rest.rest().get(..1).unwrap_or_default();
    let mut trailer = Cursor::new(rest.take(TRAILER)?);
    let compression = trailer.byte()?;
    if !checksum::matches(u32::from_le_bytes(trailer.array()?), [data, kind]) {
        return error("a block is damaged");
    }
    match compression {
        0 => Ok(data.to_vec()),
        1 => decompress(data),
        _ => error(format!("the compression {compression} is not supported")),
    }
}

/// Calls `each` with every key and value of a block. A key leaves out what it shares with the one
/// before it.
fn entries(
    block: &[u8],
    mut each: impl FnMut(&[u8], &[u8]) -> Result<(), ReadError>,
) -> Result<(), ReadError> {
    let Some((rest, restarts)) = block.split_last_chunk::<4>() else {
        return error("a block is too short");
    };
    let restarts = (u32::from_le_bytes(*restarts) as usize).saturating_mul(4);
    let Some(length) = rest.len().checked_sub(restarts) else {
        return error("a block is too short");
    };
    let mut entries = Cursor::new(Cursor::new(rest).take(length)?);
    let mut key = Vec::new();
    while !entries.is_empty() {
        let shared = entries.length()?;
        let added = entries.length()?;
        let value = entries.length()?;
        if shared > key.len() {
            return error("a key shares more than there is");
        }
        key.truncate(shared);
        key.extend_from_slice(entries.take(added)?);
        each(&key, entries.take(value)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::entries;

    /// A checksum guards a real block, so only a hostile one gets here damaged.
    #[test]
    fn a_damaged_block_is_an_error_or_other_entries() {
        let mut block = Vec::new();
        for (shared, added) in [(0, "first"), (3, "or"), (2, "l")] {
            block.extend([shared, added.len() as u8, 2]);
            block.extend(added.bytes());
            block.extend(*b"..");
        }
        block.extend([0, 0, 0, 0, 1, 0, 0, 0]);
        let mut keys = Vec::new();
        entries(&block, |key, _| {
            keys.push(String::from_utf8(key.to_vec()).unwrap());
            Ok(())
        })
        .unwrap();
        assert_eq!(keys, ["first", "firor", "fil"]);
        for at in 0..block.len() {
            for bit in 0..8 {
                let mut block = block.clone();
                block[at] ^= 1 << bit;
                let _ = entries(&block, |_, _| Ok(()));
            }
            let _ = entries(&block[..at], |_, _| Ok(()));
        }
    }
}
