//! `container.ts`: the raw `fig-kiwi` container and its data chunks, unpacked within limits.

use std::io::Read;

use super::jsv::{self, Js};
use fflate::Inflate;

const MIB: f64 = 1024.0 * 1024.0;
const INFLATE_STEP_BYTES: usize = 4096;

/// `FIG_DATA_LIMITS`, or the limits a caller passed, read only where the original reads them.
pub struct Limits(Js);

impl Limits {
    pub fn of(limits: &Js) -> Self {
        Self(if matches!(limits, Js::Undefined) {
            jsv::object([
                ("maxBytes", Js::Number(1024.0 * MIB)),
                ("compressionRatioFromBytes", Js::Number(64.0 * MIB)),
                ("maxCompressionRatio", Js::Number(200.0)),
            ])
        } else {
            limits.clone()
        })
    }

    fn numbers(&self) -> Result<(f64, f64, f64), String> {
        let n = |key| jsv::get(&self.0, key).map(|v| jsv::compare_number(&v));
        Ok((
            n("maxBytes")?,
            n("compressionRatioFromBytes")?,
            n("maxCompressionRatio")?,
        ))
    }
}

fn megabytes(bytes: f64) -> String {
    let v = bytes / MIB;
    if v.is_finite() {
        format!("{v:.1} MiB")
    } else {
        format!("{} MiB", crate::js::number_to_string(v))
    }
}

/// `assertDataSizeAllowed`.
fn assert_size(bytes: f64, compressed: f64, limits: &Limits) -> Result<(), String> {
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
            crate::js::number_to_string(crate::js::math_round(bytes / compressed)),
            megabytes(bytes),
            crate::js::number_to_string(max_ratio)
        ));
    }
    Ok(())
}

fn unpacked_cap(compressed: f64, limits: &Limits) -> Result<f64, String> {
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

fn cap_exceeded(compressed: f64, limits: &Limits) -> Result<String, String> {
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
        crate::js::number_to_string((cap / compressed).floor()),
        megabytes(cap),
        crate::js::number_to_string(max_ratio)
    ))
}

const FAILED: &str = "Failed to decompress fig-kiwi data";

/// `inflateFigKiwiChunk`. A non-array input reads as having no bytes, or fails on `subarray`.
pub fn inflate_chunk(compressed: &Js, limits: &Limits) -> Result<Vec<u8>, String> {
    let length = jsv::get(compressed, "length")?;
    let data: &[u8] = match compressed {
        Js::Bytes(data) | Js::Buffer(data) => data,
        _ => {
            // Every step calls `subarray`, which only a typed array has.
            if jsv::compare_number(&length) > 0.0 || jsv::is_number(&length, 0.0) {
                return Err(FAILED.into());
            }
            &[]
        }
    };
    let compressed_len = jsv::compare_number(&length);
    let empty_array = jsv::is_number(&length, 0.0);
    let mut out = Vec::new();
    let mut inflater = Inflate::new();
    let mut ondata = |chunk: &[u8]| -> Result<(), String> {
        out.extend_from_slice(chunk);
        assert_size(out.len() as f64, compressed_len, limits)
    };
    let mut run = || -> Result<(), String> {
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
        if empty_array {
            inflater.push(&[], true, &mut ondata)?;
        }
        Ok(())
    };
    match run() {
        Err(e) if e.starts_with("RangeError: ") => Err(e),
        Err(_) => Err(FAILED.into()),
        Ok(()) => Ok(out),
    }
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
fn decompress_zstd(compressed: &Js, limits: &Limits) -> Result<Vec<u8>, String> {
    let (Js::Bytes(data) | Js::Buffer(data)) = compressed else {
        return Err(
            "TypeError: First argument to DataView constructor must be an ArrayBuffer".into(),
        );
    };
    let len = data.len() as f64;
    assert_size(zstd_declared_size(data)?, len, limits)?;
    let cap = unpacked_cap(len, limits)?;
    if cap.is_infinite() || cap < 1.0 || cap > 9_007_199_254_740_991.0 {
        return Err(format!(
            "{FAILED}: The value of \"options.maxOutputLength\" is out of range."
        ));
    }
    let failed = |e: std::io::Error| format!("{FAILED}: {e}");
    let decoder = zstd::stream::read::Decoder::with_buffer(&data[..]).map_err(failed)?;
    let mut out = Vec::new();
    if cap.is_nan() {
        let mut decoder = decoder;
        decoder.read_to_end(&mut out).map_err(failed)?;
        return Ok(out);
    }
    decoder
        .take(cap as u64 + 1)
        .read_to_end(&mut out)
        .map_err(failed)?;
    if out.len() as f64 > cap {
        return Err(cap_exceeded(len, limits)?);
    }
    Ok(out)
}

/// `isZstdCompressed`.
pub fn is_zstd(data: &Js) -> Result<bool, String> {
    // `!(x >= 4)` is also true when the length is NaN.
    let length = jsv::compare_number(&jsv::get(data, "length")?);
    if length < 4.0 || length.is_nan() {
        return Ok(false);
    }
    for (i, b) in [0x28, 0xb5, 0x2f, 0xfd].into_iter().enumerate() {
        if !jsv::is_number(&jsv::get_at(data, i as f64)?, f64::from(b)) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `decompressFigKiwiData`.
pub fn decompress_data(compressed: &Js, limits: &Js) -> Result<Vec<u8>, String> {
    let zstd = is_zstd(compressed)?;
    let limits = Limits::of(limits);
    if zstd {
        decompress_zstd(compressed, &limits)
    } else {
        inflate_chunk(compressed, &limits)
    }
}

/// `figFileKind(binary) !== null`.
fn is_fig_file(binary: &Js) -> Result<bool, String> {
    let header = jsv::utf8_decode(jsv::buffer_source(&jsv::slice(binary, 0, Some(8))?)?);
    Ok(header == "fig-kiwi" || header == "fig-jam.")
}

/// `parseFigKiwiChunks`.
pub fn parse_chunks(binary: &Js) -> Result<Option<Vec<Vec<u8>>>, String> {
    if !is_fig_file(binary)? {
        return Ok(None);
    }
    let data = jsv::buffer_source(binary)?;
    let mut offset = 12;
    let mut chunks = Vec::new();
    while offset + 4 <= data.len() {
        let len = u32::from_le_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        offset += 4;
        if len > data.len() - offset {
            return Err(format!(
                "Corrupted .fig file: chunk at offset {} declares length {len} but only {} bytes remain",
                offset - 4,
                data.len() - offset
            ));
        }
        chunks.push(data[offset..offset + len].to_vec());
        offset += len;
    }
    Ok((chunks.len() >= 2).then_some(chunks))
}
