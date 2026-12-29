//! A value as an IndexedDB record holds it: Blink's envelope around V8's data, which may be
//! compressed and may lie in a blob of its own (`idb_value_wrapping.cc`,
//! `v8_script_value_deserializer.cc`).

use super::cursor::Cursor;
use super::leveldb::decompress;
use super::{error, v8};
use crate::{Bytes, ReadError, Value};

const VERSION: u8 = 0xff;
/// The newest envelope Blink has.
const LATEST: u64 = 21;
/// Before this version there was one version for Blink and V8.
const SEPARATE_ENVELOPE: u64 = 16;
/// From this version on the envelope says where a trailer lies.
const TRAILER: u64 = 21;

/// Reads the value of a record whose blobs are `blobs`.
pub fn read(data: &[u8], blobs: &[Bytes]) -> Result<Value, ReadError> {
    let content;
    let (data, blobs) = match data {
        // Too large for the database, so it is the last of the blobs.
        [VERSION, 17, 1, ..] => {
            let Some((wrapped, blobs)) = blobs.split_last() else {
                return error("the blob that holds the value is not recorded");
            };
            content = load(wrapped)?;
            (content.as_slice(), blobs)
        }
        _ => (data, blobs),
    };
    let decompressed;
    let data = match data {
        [VERSION, 17, 2, compressed @ ..] => {
            decompressed = decompress(compressed)?;
            decompressed.as_slice()
        }
        _ => data,
    };
    v8::read(envelope(data)?, &|input| host_object(input, blobs))
}

fn load(blob: &Bytes) -> Result<Vec<u8>, ReadError> {
    match blob {
        Bytes::Inline(bytes) => Ok(bytes.clone()),
        Bytes::File { path, length } => {
            let content = std::fs::read(path).map_err(|cause| {
                ReadError::io(format!("a blob cannot be read: {cause}"), &cause)
            })?;
            if content.len() as u64 == *length {
                Ok(content)
            } else {
                error("a blob has another size than recorded")
            }
        }
    }
}

/// V8's data without the envelope.
fn envelope(data: &[u8]) -> Result<&[u8], ReadError> {
    let mut input = Cursor::new(data);
    if input.peek() != Some(VERSION) {
        return error("a value has no version");
    }
    input.byte()?;
    let version = input.varint()?;
    if version < SEPARATE_ENVELOPE {
        return Ok(data);
    }
    if version > LATEST {
        return error(format!(
            "the value format {version} of Blink is not supported"
        ));
    }
    if version >= TRAILER {
        // A tag, and the trailer's offset and size. It says which interfaces a page must have.
        input.take(1 + size_of::<u64>() + size_of::<u32>())?;
    }
    Ok(input.rest())
}

fn host_object(input: &mut Cursor<'_>, blobs: &[Bytes]) -> Result<Value, ReadError> {
    match input.byte()? {
        // A blob or a file.
        b'i' | b'e' => {
            let index = input.length()?;
            match blobs.get(index) {
                Some(blob) => Ok(Value::Bytes(blob.clone())),
                None => error("a blob of the value is not recorded"),
            }
        }
        b'n' | b'N' => error("a handle of a file or folder cannot be read"),
        kind => error(format!(
            "a browser object of the kind {:?} is not supported",
            char::from(kind)
        )),
    }
}
