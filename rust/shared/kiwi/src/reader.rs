//! The reads of `ByteBuffer` (`schema-runtime/bb.ts`).

/// `bb.ts`'s `truncated()`.
pub(crate) fn truncated() -> String {
    "Unexpected end of Kiwi message".into()
}

/// A `ByteBuffer` over bytes it reads, from `at`.
pub(crate) struct Reader<'a> {
    pub(crate) data: &'a [u8],
    pub(crate) at: usize,
}

/// `TextDecoder().decode(bytes)`: UTF-8 with replacement characters, a leading BOM dropped.
pub(crate) fn utf8(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Reader { data, at: 0 }
    }

    /// `bb.length - bb.offset`.
    pub(crate) fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }

    pub(crate) fn byte(&mut self) -> Result<u8, String> {
        let b = *self.data.get(self.at).ok_or_else(truncated)?;
        self.at += 1;
        Ok(b)
    }

    /// Past the end a byte reads as `undefined`, which ends the varint; the end is checked once.
    pub(crate) fn var_uint(&mut self) -> Result<u32, String> {
        let mut i = self.at;
        let mut value: u32 = 0;
        for shift in [0, 7, 14, 21, 28] {
            let b = u32::from(self.data.get(i).copied().unwrap_or(0));
            i += 1;
            value |= (b & 127).wrapping_shl(shift);
            if b <= 127 {
                break;
            }
        }
        if i > self.data.len() {
            return Err(truncated());
        }
        self.at = i;
        Ok(value)
    }

    pub(crate) fn var_int(&mut self) -> Result<i32, String> {
        let value = self.var_uint()?;
        let half = (value >> 1).cast_signed();
        Ok(if value & 1 == 1 { !half } else { half })
    }

    pub(crate) fn var_float(&mut self) -> Result<f32, String> {
        let index = self.at;
        if self.data.get(index) == Some(&0) {
            self.at = index + 1;
            return Ok(0.0);
        }
        let Some(&[a, b, c, d]) = self.data.get(index..index + 4) else {
            return Err(truncated());
        };
        self.at = index + 4;
        Ok(f32::from_bits(
            u32::from_le_bytes([a, b, c, d]).rotate_left(23),
        ))
    }

    pub(crate) fn var_uint64(&mut self) -> Result<u64, String> {
        let mut value: u64 = 0;
        let mut shift = 0;
        let mut byte = self.byte()?;
        while byte & 128 != 0 && shift < 56 {
            value |= u64::from(byte & 127) << shift;
            shift += 7;
            byte = self.byte()?;
        }
        Ok(value | (u64::from(byte) << shift))
    }

    pub(crate) fn var_int64(&mut self) -> Result<i128, String> {
        let value = i128::from(self.var_uint64()?);
        let half = value >> 1;
        Ok(if value & 1 == 1 { !half } else { half })
    }

    pub(crate) fn byte_array(&mut self) -> Result<&'a [u8], String> {
        let length = self.var_uint()? as usize;
        let start = self.at;
        if length > self.data.len() - start {
            return Err(truncated());
        }
        self.at = start + length;
        Ok(&self.data[start..start + length])
    }

    fn string_end(&self) -> Result<usize, String> {
        self.data
            .get(self.at..)
            .and_then(|rest| rest.iter().position(|b| *b == 0))
            .map(|end| self.at + end)
            .ok_or_else(|| "Unterminated string in Kiwi message".into())
    }

    pub(crate) fn string(&mut self) -> Result<String, String> {
        let end = self.string_end()?;
        let text = utf8(&self.data[self.at..end]);
        self.at = end + 1;
        Ok(text)
    }

    pub(crate) fn skip_string(&mut self) -> Result<(), String> {
        self.at = self.string_end()? + 1;
        Ok(())
    }
}
