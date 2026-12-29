//! `packages/kiwi/src/fig/container.ts`: the raw `fig-kiwi` container and its data chunks,
//! unpacked within limits.
//!
//! Errors are `String`s as the napi crates spell them: a plain message is an `Error`, and
//! `RangeError: ...` or `TypeError: ...` names another class.

use std::io::Read;

use fflate::Inflate;
use js_json::number_to_string;

use crate::text::megabytes;

/// Input fed per step; deflate expands at most about 1032 times, so each step stays small.
const INFLATE_STEP_BYTES: usize = 4096;

/// What a data chunk may unpack to (`FigDataLimits`), read where the original reads them: a
/// caller whose limits can fail on a read (the napi wrappers pass any JavaScript value) fails at
/// the same step.
pub trait Limits {
    /// `(maxBytes, compressionRatioFromBytes, maxCompressionRatio)`.
    fn numbers(&self) -> Result<(f64, f64, f64), String>;
}

/// Plain numbers as limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DataLimits {
    pub max_bytes: f64,
    pub compression_ratio_from_bytes: f64,
    pub max_compression_ratio: f64,
}

/// `FIG_DATA_LIMITS`.
pub const FIG_DATA_LIMITS: DataLimits = DataLimits {
    max_bytes: 1024.0 * 1024.0 * 1024.0,
    compression_ratio_from_bytes: 64.0 * 1024.0 * 1024.0,
    max_compression_ratio: 200.0,
};

impl Limits for DataLimits {
    fn numbers(&self) -> Result<(f64, f64, f64), String> {
        Ok((
            self.max_bytes,
            self.compression_ratio_from_bytes,
            self.max_compression_ratio,
        ))
    }
}

/// What a canvas is for, by its header (`FigFileKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Design,
    Board,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Design => "design",
            Kind::Board => "board",
        }
    }
}

/// `figFileKind`: the kind the first eight bytes name, or `None`.
pub fn fig_file_kind(binary: &[u8]) -> Option<Kind> {
    match binary.get(..8) {
        Some(b"fig-kiwi") => Some(Kind::Design),
        Some(b"fig-jam.") => Some(Kind::Board),
        _ => None,
    }
}

/// `Math.round`.
fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x == x.trunc() {
        return x;
    }
    let floor = x.floor();
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

/// `assertDataSizeAllowed`.
fn assert_size(bytes: f64, compressed: f64, limits: &dyn Limits) -> Result<(), String> {
    let (max_bytes, ratio_from, max_ratio) = limits.numbers()?;
    if bytes > max_bytes {
        return Err(format!(
            "RangeError: fig-kiwi data unpacks to more than {} ({})",
            megabytes(max_bytes),
            megabytes(bytes)
        ));
    }
    if bytes > ratio_from && bytes > compressed * max_ratio {
        return Err(format!(
            "RangeError: fig-kiwi data expands {} times to {}, more than {} times allowed",
            number_to_string(math_round(bytes / compressed)),
            megabytes(bytes),
            number_to_string(max_ratio)
        ));
    }
    Ok(())
}

/// `unpackedCap`: `Math.min` and `Math.max` give NaN for a NaN operand.
fn unpacked_cap(compressed: f64, limits: &dyn Limits) -> Result<f64, String> {
    let (max_bytes, ratio_from, max_ratio) = limits.numbers()?;
    Ok(js_min(
        max_bytes,
        js_max(ratio_from, compressed * max_ratio),
    ))
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `capExceeded`'s message.
fn cap_exceeded(compressed: f64, limits: &dyn Limits) -> Result<String, String> {
    let cap = unpacked_cap(compressed, limits)?;
    let (max_bytes, _, max_ratio) = limits.numbers()?;
    if cap == max_bytes {
        return Ok(format!(
            "RangeError: fig-kiwi data unpacks to more than {}",
            megabytes(max_bytes)
        ));
    }
    Ok(format!(
        "RangeError: fig-kiwi data expands {} times or more, past {}, more than {} times allowed",
        number_to_string((cap / compressed).floor()),
        megabytes(cap),
        number_to_string(max_ratio)
    ))
}

/// The error of a chunk that does not decompress.
pub const FAILED: &str = "Failed to decompress fig-kiwi data";

/// `inflateFigKiwiChunk` of a byte array, whose `length` is `compressed_len` and which is empty
/// when `empty_array` (the napi wrappers pass other values; a typed array passes
/// `data.len() as f64` and `data.is_empty()`).
pub fn inflate_chunk_as(
    data: &[u8],
    compressed_len: f64,
    empty_array: bool,
    limits: &dyn Limits,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut inflater = Inflate::new();
    let mut ondata = |chunk: &[u8]| -> Result<(), String> {
        out.extend_from_slice(chunk);
        assert_size(out.len() as f64, compressed_len, limits)
    };
    let mut run = || -> Result<(), String> {
        // fflate reports the final empty chunk of an empty input, which the limit check sees
        // before the stream ends; our inflater has no chunk to report there.
        if data.is_empty() {
            // The original reports its final empty chunk only when the input's length is zero;
            // an input with no length at all (undefined/NaN) is never checked.
            if empty_array {
                ondata(&[])?;
            }
            return Ok(());
        }
        let mut start = 0;
        while start < data.len() {
            let end = start + INFLATE_STEP_BYTES;
            inflater.push(
                &data[start..end.min(data.len())],
                end >= data.len(),
                &mut ondata,
            )?;
            start = end;
        }
        Ok(())
    };
    match run() {
        Err(e) if e.starts_with("RangeError: ") => Err(e),
        Err(_) => Err(FAILED.into()),
        Ok(()) => Ok(out),
    }
}

/// `inflateFigKiwiChunk`.
pub fn inflate_chunk(data: &[u8], limits: &dyn Limits) -> Result<Vec<u8>, String> {
    inflate_chunk_as(data, data.len() as f64, data.is_empty(), limits)
}

/// `zstdDeclaredSize`.
fn zstd_declared_size(data: &[u8]) -> Result<f64, String> {
    let corrupt = || format!("{FAILED}: malformed zstd frame");
    let u32le = |at: usize| -> u32 {
        u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
    };
    let mut total = 0.0;
    let mut at = 0usize;
    while at < data.len() {
        if at + 8 > data.len() {
            return Err(corrupt());
        }
        let magic = u32le(at);
        if magic & 0xffff_fff0 == 0x184d_2a50 {
            at += 8 + u32le(at + 4) as usize;
            continue;
        }
        if magic != 0xfd2f_b528 {
            return Err(corrupt());
        }
        let descriptor = data[at + 4];
        let size_flag = descriptor >> 6;
        let single = descriptor & 0x20 != 0;
        let checksum = descriptor & 0x04 != 0;
        let dictionary = [0, 1, 2, 4][usize::from(descriptor & 3)];
        let size_bytes = [usize::from(single), 2, 4, 8][usize::from(size_flag)];
        let mut cursor = at + 5 + usize::from(!single) + dictionary;
        if cursor + size_bytes > data.len() {
            return Err(corrupt());
        }
        let declared = match size_bytes {
            1 => Some(f64::from(data[cursor])),
            2 => Some(f64::from(u16::from_le_bytes([data[cursor], data[cursor + 1]])) + 256.0),
            4 => Some(f64::from(u32le(cursor))),
            8 => Some(f64::from(u32le(cursor)) + f64::from(u32le(cursor + 4)) * 4_294_967_296.0),
            _ => None,
        };
        cursor += size_bytes;
        let mut block_bytes = 0.0;
        loop {
            if cursor + 3 > data.len() {
                return Err(corrupt());
            }
            let header = u32::from(data[cursor])
                | (u32::from(data[cursor + 1]) << 8)
                | (u32::from(data[cursor + 2]) << 16);
            let last = header & 1 == 1;
            let kind = (header >> 1) & 3;
            let size = header >> 3;
            if kind == 3 {
                return Err(corrupt());
            }
            if kind != 2 {
                block_bytes += f64::from(size);
            }
            cursor += 3 + if kind == 1 { 1 } else { size as usize };
            if last {
                break;
            }
        }
        at = cursor + if checksum { 4 } else { 0 };
        if at > data.len() {
            return Err(corrupt());
        }
        total += declared.unwrap_or(block_bytes);
    }
    Ok(total)
}

/// `decompressZstd` with the zstd of `node:zlib`, which stops past `maxOutputLength`.
pub fn decompress_zstd(data: &[u8], limits: &dyn Limits) -> Result<Vec<u8>, String> {
    let len = data.len() as f64;
    let declared = zstd_declared_size(data)?;
    assert_size(declared, len, limits)?;
    let cap = unpacked_cap(len, limits)?;
    if cap.is_infinite() || cap < 1.0 || cap > 9_007_199_254_740_991.0 {
        return Err(format!(
            "{FAILED}: The value of \"options.maxOutputLength\" is out of range."
        ));
    }
    let failed = |e: std::io::Error| format!("{FAILED}: {e}");
    let decoder = zstd::stream::read::Decoder::with_buffer(data).map_err(failed)?;
    let mut out = Vec::new();
    // Room for all of it at once, and for the empty read that ends it. A frame may declare no size,
    // and without the room the bytes are still read, a part at a time.
    let _ = out.try_reserve_exact((declared as usize).saturating_add(64));
    if cap.is_nan() {
        let mut decoder = decoder;
        decoder.read_to_end(&mut out).map_err(failed)?;
        out.shrink_to_fit();
        return Ok(out);
    }
    decoder
        .take(cap as u64 + 1)
        .read_to_end(&mut out)
        .map_err(failed)?;
    if out.len() as f64 > cap {
        return Err(cap_exceeded(len, limits)?);
    }
    // A document keeps this while it is open, and `read_to_end` doubles its room.
    out.shrink_to_fit();
    Ok(out)
}

/// `isZstdCompressed`.
pub fn is_zstd(data: &[u8]) -> bool {
    data.starts_with(&[0x28, 0xb5, 0x2f, 0xfd])
}

/// `decompressFigKiwiData`.
pub fn decompress_data(compressed: &[u8], limits: &dyn Limits) -> Result<Vec<u8>, String> {
    if is_zstd(compressed) {
        decompress_zstd(compressed, limits)
    } else {
        inflate_chunk(compressed, limits)
    }
}

/// `parseFigKiwiChunks`: the chunks of a raw container, or `None` for other data or fewer than two
/// chunks. Fewer than four trailing bytes declare no chunk; a chunk longer than the bytes left is
/// an error.
pub fn parse_chunks(binary: &[u8]) -> Result<Option<Vec<&[u8]>>, String> {
    if fig_file_kind(binary).is_none() {
        return Ok(None);
    }
    let mut offset = 12;
    let mut chunks = Vec::new();
    while offset + 4 <= binary.len() {
        let len = u32::from_le_bytes([
            binary[offset],
            binary[offset + 1],
            binary[offset + 2],
            binary[offset + 3],
        ]) as usize;
        offset += 4;
        if len > binary.len() - offset {
            return Err(format!(
                "Corrupted .fig file: chunk at offset {} declares length {len} but only {} bytes remain",
                offset - 4,
                binary.len() - offset
            ));
        }
        chunks.push(&binary[offset..offset + len]);
        offset += len;
    }
    Ok((chunks.len() >= 2).then_some(chunks))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_kind_from_the_header() {
        assert_eq!(fig_file_kind(b"fig-kiwi\0\0\0\0"), Some(Kind::Design));
        assert_eq!(fig_file_kind(b"fig-jam."), Some(Kind::Board));
        assert_eq!(fig_file_kind(b"fig-kiw"), None);
    }

    #[test]
    fn splits_chunks_and_refuses_an_overlong_one() {
        let mut data = b"fig-kiwi\x65\0\0\0".to_vec();
        data.extend_from_slice(&[2, 0, 0, 0, 7, 8, 1, 0, 0, 0, 9]);
        assert_eq!(
            parse_chunks(&data),
            Ok(Some(vec![&[7u8, 8][..], &[9u8][..]]))
        );
        data.extend_from_slice(&[9, 0, 0, 0]);
        assert!(parse_chunks(&data).is_err());
    }

    #[test]
    fn inflates_within_limits() {
        let packed = fflate::deflate_sync(b"hello hello hello");
        assert_eq!(
            inflate_chunk(&packed, &FIG_DATA_LIMITS),
            Ok(b"hello hello hello".to_vec())
        );
        let tight = DataLimits {
            max_bytes: 4.0,
            ..FIG_DATA_LIMITS
        };
        let error = inflate_chunk(&packed, &tight).err().unwrap_or_default();
        assert!(error.starts_with("RangeError: fig-kiwi data unpacks to more than"));
    }
}
