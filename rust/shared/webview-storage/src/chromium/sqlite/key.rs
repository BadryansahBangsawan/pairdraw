//! Keys as `EncodeSortableIDBKey` writes them, so that their bytes sort as the keys do
//! (`indexed_db_leveldb_coding.cc`).

use super::super::cursor::Cursor;
use super::super::{error, v8};
use crate::{Bytes, ReadError, Value};

/// Ends an array and a string.
const END: u8 = 0;
/// As for keys in LevelDB.
const DEEPEST: usize = super::super::idb::DEEPEST_KEY;

/// The key a page gave a record.
pub fn read(bytes: &[u8]) -> Result<Value, ReadError> {
    let mut input = Cursor::new(bytes);
    let kind = input.byte()?;
    let key = value(&mut input, kind, 0)?;
    if input.is_empty() {
        Ok(key)
    } else {
        error("a key has bytes behind its end")
    }
}

fn value(input: &mut Cursor<'_>, kind: u8, depth: usize) -> Result<Value, ReadError> {
    if depth > DEEPEST {
        return error("a key is nested too deeply");
    }
    Ok(match kind {
        0x10 => Value::Number(number(input)?),
        0x20 => Value::Date(number(input)?),
        0x30 => Value::String(text(input)?),
        0x40 => Value::Bytes(Bytes::Inline(binary(input)?)),
        0x50 => {
            let mut items = Vec::new();
            loop {
                match input.byte()? {
                    END => break Value::Array(items),
                    kind => items.push(value(input, kind, depth + 1)?),
                }
            }
        }
        kind => return error(format!("a key of the unknown kind {kind:#x}")),
    })
}

/// Big-endian, with the sign turned over and a negative number's other bits too.
fn number(input: &mut Cursor<'_>) -> Result<f64, ReadError> {
    const SIGN: u64 = 1 << 63;
    let bits = u64::from_be_bytes(input.array()?);
    let bits = if bits & SIGN == 0 { !bits } else { bits ^ SIGN };
    Ok(f64::from_bits(bits))
}

/// A character of 7 bits is one more than its value, so that none is 0, which ends the string. Others
/// begin with the bits 10, and 14 of their own, or with a byte 255 before all 16.
fn text(input: &mut Cursor<'_>) -> Result<String, ReadError> {
    let mut units = Vec::new();
    loop {
        let unit = match input.byte()? {
            END => return v8::utf16(&units, u16::from_le_bytes),
            byte @ 0x01..=0x7f => u16::from(byte - 1),
            high @ 0x80..=0xbf => u16::from_be_bytes([high & 0x3f, input.byte()?]),
            0xff => u16::from_be_bytes(input.array()?),
            _ => return error("a key's text is damaged"),
        };
        units.extend(unit.to_le_bytes());
    }
}

/// Pieces of 8 bytes, each after a 9. After the last, how many of its bytes count.
fn binary(input: &mut Cursor<'_>) -> Result<Vec<u8>, ReadError> {
    let mut bytes = Vec::new();
    loop {
        match input.byte()? {
            9 => bytes.extend(input.array::<8>()?),
            0 if bytes.is_empty() => return Ok(bytes),
            count @ 1..=8 if !bytes.is_empty() => {
                bytes.truncate(bytes.len() - 8 + usize::from(count));
                return Ok(bytes);
            }
            _ => return error("a key's bytes are damaged"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::read;
    use crate::{Bytes, Value};

    #[test]
    fn numbers_and_the_edges_of_each_length_of_character() {
        let number = |bits: u64| {
            let mut key = vec![0x10];
            key.extend(bits.to_be_bytes());
            read(&key)
        };
        assert_eq!(number(1 << 63), Ok(Value::Number(0.0)));
        assert_eq!(number(!(-1.5f64).to_bits()), Ok(Value::Number(-1.5)));
        // U+7E and U+7F, U+3FFF and U+4000.
        assert_eq!(
            read(b"\x30\x7f\x80\x7f\xbf\xff\xff\x40\x00\x00"),
            Ok(Value::String("\u{7e}\u{7f}\u{3fff}\u{4000}".to_owned()))
        );
    }

    #[test]
    fn bytes_of_every_length_around_a_piece() {
        let binary = |key: &[u8]| match read(key) {
            Ok(Value::Bytes(Bytes::Inline(bytes))) => bytes,
            other => panic!("{other:?}"),
        };
        assert_eq!(binary(b"\x40\x00"), b"");
        assert_eq!(binary(b"\x40\x09a\0\0\0\0\0\0\0\x01"), b"a");
        assert_eq!(binary(b"\x40\x09abcdefgh\x08"), b"abcdefgh");
        assert_eq!(
            binary(b"\x40\x09abcdefgh\x09i\0\0\0\0\0\0\0\x02"),
            b"abcdefghi\0"
        );
    }

    #[test]
    fn damage_is_an_error() {
        for key in [
            &b""[..],
            b"\x00",
            b"\x60",
            b"\x10\x00",
            b"\x30a",
            b"\x30\xc0\x00",
            b"\x30\x00\x00",
            b"\x40\x03",
            b"\x40\x09abc",
            b"\x50",
            b"\x50\x30\x00",
        ] {
            assert!(read(key).is_err(), "{key:?}");
        }
        assert!(read(&[0x50; 100_000]).is_err());
    }
}
