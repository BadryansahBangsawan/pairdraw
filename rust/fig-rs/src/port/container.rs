//! `container.ts`: the raw `fig-kiwi` container and its data chunks, unpacked within limits. The
//! unpacking is `rust/shared/fig-kiwi`; this layer reads the JavaScript values a caller passes.

use super::jsv::{self, Js};
use fig_kiwi::container as shared;

const MIB: f64 = 1024.0 * 1024.0;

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
}

impl shared::Limits for Limits {
    fn numbers(&self) -> Result<(f64, f64, f64), String> {
        let n = |key| jsv::get(&self.0, key).map(|v| jsv::compare_number(&v));
        Ok((
            n("maxBytes")?,
            n("compressionRatioFromBytes")?,
            n("maxCompressionRatio")?,
        ))
    }
}

/// `inflateFigKiwiChunk`. A non-array input reads as having no bytes, or fails on `subarray`.
pub fn inflate_chunk(compressed: &Js, limits: &Limits) -> Result<Vec<u8>, String> {
    let length = jsv::get(compressed, "length")?;
    let data: &[u8] = match compressed {
        Js::Bytes(data) | Js::Buffer(data) => data,
        _ => {
            // Only a typed array decompresses. A zero-length array still runs the limit check
            // before the original's inflater refuses it; an absent length reports no chunk at
            // all, so the original never checks it and returns empty bytes.
            if jsv::is_number(&length, 0.0) {
                return match shared::inflate_chunk_as(&[], 0.0, true, limits) {
                    Err(error) if error.starts_with("RangeError: ") => Err(error),
                    _ => Err(shared::FAILED.into()),
                };
            }
            if jsv::compare_number(&length) > 0.0 {
                return Err(shared::FAILED.into());
            }
            &[]
        }
    };
    let compressed_len = jsv::compare_number(&length);
    let empty_array = jsv::is_number(&length, 0.0);
    shared::inflate_chunk_as(data, compressed_len, empty_array, limits)
}

/// `decompressZstd` with the zstd of `node:zlib`, which stops past `maxOutputLength`.
fn decompress_zstd(compressed: &Js, limits: &Limits) -> Result<Vec<u8>, String> {
    let (Js::Bytes(data) | Js::Buffer(data)) = compressed else {
        return Err(
            "TypeError: First argument to DataView constructor must be an ArrayBuffer".into(),
        );
    };
    shared::decompress_zstd(data, limits)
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

/// `new TextDecoder().decode(value)`: only bytes and buffers decode.
fn text_decode(value: &Js) -> Result<String, String> {
    match value {
        Js::Bytes(data) | Js::Buffer(data) => Ok(jsv::utf8_decode(data)),
        _ => Err(
            "TypeError: The \"list\" argument must be an instance of SharedArrayBuffer, ArrayBuffer or ArrayBufferView."
                .to_owned(),
        ),
    }
}

/// `figFileKind(binary) !== null`.
fn is_fig_file(binary: &Js) -> Result<bool, String> {
    let header = text_decode(&jsv::slice(binary, 0, Some(8))?)?;
    Ok(header == "fig-kiwi" || header == "fig-jam.")
}

/// `parseFigKiwiChunks`.
pub fn parse_chunks(binary: &Js) -> Result<Option<Vec<Vec<u8>>>, String> {
    if !is_fig_file(binary)? {
        return Ok(None);
    }
    let data = jsv::buffer_source(binary)?;
    Ok(shared::parse_chunks(data)?.map(|chunks| chunks.into_iter().map(<[u8]>::to_vec).collect()))
}
