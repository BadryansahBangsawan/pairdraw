//! Little-endian reads that end in an error where the input does.

use std::ops::Range;

use crate::ReadError;

pub struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

pub fn cut_short() -> ReadError {
    ReadError("the value ends too early".to_owned())
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    pub fn is_empty(&self) -> bool {
        self.position >= self.data.len()
    }

    pub fn peek(&self) -> Option<u8> {
        self.data.get(self.position).copied()
    }

    /// Where the next `length` bytes are, which it skips. Lengths come from the input, so nothing is
    /// allocated before they are known to be there.
    pub fn range(&mut self, length: u64) -> Result<Range<usize>, ReadError> {
        let end = usize::try_from(length)
            .ok()
            .and_then(|length| self.position.checked_add(length))
            .filter(|end| *end <= self.data.len())
            .ok_or_else(cut_short)?;
        let range = self.position..end;
        self.position = end;
        Ok(range)
    }

    pub fn take(&mut self, length: u64) -> Result<&'a [u8], ReadError> {
        let range = self.range(length)?;
        self.data.get(range).ok_or_else(cut_short)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ReadError> {
        let bytes = self.take(N as u64)?;
        bytes.try_into().map_err(|_| cut_short())
    }

    pub fn u8(&mut self) -> Result<u8, ReadError> {
        self.array::<1>().map(|[byte]| byte)
    }

    pub fn u16(&mut self) -> Result<u16, ReadError> {
        self.array().map(u16::from_le_bytes)
    }

    pub fn u32(&mut self) -> Result<u32, ReadError> {
        self.array().map(u32::from_le_bytes)
    }

    pub fn u64(&mut self) -> Result<u64, ReadError> {
        self.array().map(u64::from_le_bytes)
    }

    pub fn f64(&mut self) -> Result<f64, ReadError> {
        self.array().map(f64::from_le_bytes)
    }

    /// `length` characters of a string WebKit keeps as Latin-1 or as UTF-16.
    pub fn text(&mut self, length: u32, latin1: bool) -> Result<String, ReadError> {
        if latin1 {
            let bytes = self.take(u64::from(length))?;
            Ok(bytes.iter().map(|byte| char::from(*byte)).collect())
        } else {
            self.take(u64::from(length) * 2).map(utf16)
        }
    }
}

/// UTF-16 as WebKit keeps it. Half of a surrogate pair, which JavaScript allows, becomes U+FFFD.
pub fn utf16(bytes: &[u8]) -> String {
    let (units, _) = bytes.as_chunks::<2>();
    char::decode_utf16(units.iter().map(|unit| u16::from_le_bytes(*unit)))
        .map(|character| character.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}
