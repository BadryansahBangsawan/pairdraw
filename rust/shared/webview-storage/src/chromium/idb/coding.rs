//! The fields of IndexedDB's keys and values.

use super::super::cursor::Cursor;
use super::super::{error, v8};
use super::METADATA;
use crate::{Bytes, ReadError, Value};

const DATABASE_NAME: u8 = 201;
const OBJECT_STORE: u8 = 50;
const OBJECT_STORE_NAME: u8 = 0;

/// Arrays inside arrays in a key, which Chromium itself limits higher.
pub const DEEPEST_KEY: usize = 100;

/// The numbers every key starts with. 0 stands for metadata.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Prefix {
    pub database: u64,
    pub store: u64,
    pub index: u64,
}

impl Prefix {
    /// The prefix, and the key behind it.
    pub fn read(key: &[u8]) -> Result<(Self, &[u8]), ReadError> {
        let mut input = Cursor::new(key);
        let lengths = usize::from(input.byte()?);
        let mut number = |length: usize| input.take(length + 1).map(little_endian);
        let prefix = Self {
            database: number(lengths >> 5)?,
            store: number(lengths >> 2 & 7)?,
            index: number(lengths & 3)?,
        };
        Ok((prefix, input.rest()))
    }

    pub fn write(self, rest: &[u8]) -> Vec<u8> {
        let mut key = vec![0];
        let mut lengths = 0;
        for (number, shift) in [(self.database, 5), (self.store, 2), (self.index, 0)] {
            let digits = number.to_le_bytes();
            let last = digits.iter().rposition(|digit| *digit != 0).unwrap_or(0);
            key.extend(digits.iter().take(last + 1));
            lengths |= (last as u8) << shift;
        }
        if let Some(first) = key.first_mut() {
            *first = lengths;
        }
        key.extend_from_slice(rest);
        key
    }
}

/// The name in a key that says which number a database has. `None` for other keys.
pub fn database_name(key: &[u8]) -> Result<Option<String>, ReadError> {
    let (prefix, rest) = Prefix::read(key)?;
    let mut rest = Cursor::new(rest);
    if prefix.database != 0 || prefix.store != METADATA || rest.peek() != Some(DATABASE_NAME) {
        return Ok(None);
    }
    rest.byte()?;
    // The origin, of which the folder holds one.
    string(&mut rest)?;
    string(&mut rest).map(Some)
}

/// The object store whose name lies under `key`. `None` for other keys.
pub fn store_name_key(key: &[u8], database: u64) -> Result<Option<u64>, ReadError> {
    let (prefix, rest) = Prefix::read(key)?;
    let mut rest = Cursor::new(rest);
    if prefix.database != database || prefix.store != METADATA || rest.peek() != Some(OBJECT_STORE)
    {
        return Ok(None);
    }
    rest.byte()?;
    let store = rest.varint()?;
    Ok((rest.byte()? == OBJECT_STORE_NAME).then_some(store))
}

/// A number whose leading zero bytes are left out.
pub fn int(value: &[u8]) -> Result<u64, ReadError> {
    if value.is_empty() || value.len() > size_of::<u64>() {
        return error("a number has a wrong length");
    }
    Ok(little_endian(value))
}

fn little_endian(digits: &[u8]) -> u64 {
    let digits = digits.iter().rev();
    digits.fold(0, |number, digit| number << 8 | u64::from(*digit))
}

/// A string that fills all of `bytes`.
pub fn text(bytes: &[u8]) -> Result<String, ReadError> {
    v8::utf16(bytes, u16::from_be_bytes)
}

/// A string after its length in characters.
fn string(input: &mut Cursor<'_>) -> Result<String, ReadError> {
    let length = input.length()?;
    text(input.take(length.saturating_mul(2))?)
}

/// The key a page gave a record.
pub fn key(bytes: &[u8]) -> Result<Value, ReadError> {
    nested_key(&mut Cursor::new(bytes), 0)
}

fn nested_key(input: &mut Cursor<'_>, depth: usize) -> Result<Value, ReadError> {
    if depth > DEEPEST_KEY {
        return error("a key is nested too deeply");
    }
    Ok(match input.byte()? {
        1 => Value::String(string(input)?),
        2 => Value::Date(f64::from_le_bytes(input.array()?)),
        3 => Value::Number(f64::from_le_bytes(input.array()?)),
        4 => {
            let length = input.length()?;
            let mut items = Vec::new();
            for _ in 0..length {
                items.push(nested_key(input, depth + 1)?);
            }
            Value::Array(items)
        }
        6 => Value::Bytes(Bytes::Inline(input.prefixed()?.to_vec())),
        kind => return error(format!("a key of the unknown kind {kind}")),
    })
}

/// A record's value without the version that ties it to its index entries.
pub fn without_version(record: &[u8]) -> Result<&[u8], ReadError> {
    let mut input = Cursor::new(record);
    input.varint()?;
    Ok(input.rest())
}

/// A blob or file of a record.
pub struct External {
    pub number: u64,
    pub length: u64,
}

pub fn externals(entry: &[u8]) -> Result<Vec<External>, ReadError> {
    const BLOB: u8 = 0;
    const FILE: u8 = 1;
    let mut input = Cursor::new(entry);
    let mut externals = Vec::new();
    while !input.is_empty() {
        let kind = input.byte()?;
        if !matches!(kind, BLOB | FILE) {
            return error("a handle of a file or folder cannot be read");
        }
        let number = input.varint()?;
        // The media type.
        string(&mut input)?;
        let length = input.varint()?;
        if kind == FILE {
            // The name and when it was modified.
            string(&mut input)?;
            input.varint()?;
        }
        externals.push(External { number, length });
    }
    Ok(externals)
}
