//! A record's key (`IDBSerialization.cpp`): a version byte, then a type byte and what it holds.

use super::bytes::Reader;
use crate::{Bytes, ReadError, Value};

/// Arrays within arrays. The app's deepest key is an array of strings.
const DEEPEST: usize = 32;

pub fn read(data: &[u8]) -> Result<Value, ReadError> {
    let mut reader = Reader::new(data);
    if reader.u8()? != 0 {
        return Err(ReadError("the key is in a form not known".to_owned()));
    }
    let key = part(&mut reader, 0)?;
    if reader.is_empty() {
        Ok(key)
    } else {
        Err(ReadError("the key has bytes left over".to_owned()))
    }
}

fn part(reader: &mut Reader, depth: usize) -> Result<Value, ReadError> {
    match reader.u8()? {
        0x20 => reader.f64().map(Value::Number),
        0x40 => reader.f64().map(Value::Date),
        0x60 => {
            let length = reader.u32()?;
            reader.text(length, false).map(Value::String)
        }
        0x80 => {
            let length = reader.u64()?;
            let bytes = reader.take(length)?;
            Ok(Value::Bytes(Bytes::Inline(bytes.to_vec())))
        }
        0xa0 if depth < DEEPEST => {
            let mut parts = Vec::new();
            for _ in 0..reader.u64()? {
                parts.push(part(reader, depth + 1)?);
            }
            Ok(Value::Array(parts))
        }
        kind => Err(ReadError(format!("the key has a part of kind {kind}"))),
    }
}
