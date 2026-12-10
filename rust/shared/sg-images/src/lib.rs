//! The image helpers of `packages/scene-graph/src/images.ts` on bytes: `computeImageHash`,
//! `imageHeader` and `imageMimeType`.
//!
//! `imageHeader` reads headers as `image-size` 2.0.4 does: its detector picks a format by the
//! first byte, then by the first format whose check passes, and any throw (a short read is a
//! `RangeError` from a `DataView`) makes the header unreadable. `rust/sg-images-rs` (the parity
//! crate of `images.ts`) and the `.pen` adapter (`rust/shared/pen`) both read headers here.

#![forbid(unsafe_code)]

use sha1::{Digest, Sha1};

/// A throw inside `image-size`, which `imageHeader` turns into null.
struct Thrown;

type Read<T> = Result<T, Thrown>;

fn at(input: &[u8], start: usize, len: usize) -> Read<&[u8]> {
    input
        .get(start..start.checked_add(len).ok_or(Thrown)?)
        .ok_or(Thrown)
}

fn u16_be(input: &[u8], offset: usize) -> Read<u16> {
    let b = at(input, offset, 2)?;
    Ok(u16::from_be_bytes([b[0], b[1]]))
}

fn u16_le(input: &[u8], offset: usize) -> Read<u16> {
    let b = at(input, offset, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn u16_endian(input: &[u8], offset: usize, big: bool) -> Read<u16> {
    if big {
        u16_be(input, offset)
    } else {
        u16_le(input, offset)
    }
}

fn u32_be(input: &[u8], offset: usize) -> Read<u32> {
    let b = at(input, offset, 4)?;
    Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn u32_endian(input: &[u8], offset: usize, big: bool) -> Read<u32> {
    let b = at(input, offset, 4)?;
    let b = [b[0], b[1], b[2], b[3]];
    Ok(if big {
        u32::from_be_bytes(b)
    } else {
        u32::from_le_bytes(b)
    })
}

fn u24_le(input: &[u8], offset: usize) -> Read<u32> {
    let b = at(input, offset, 3)?;
    Ok(u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16)
}

/// `toUTF8String(input, start, end) === text` for an ASCII `text`.
fn text_at(input: &[u8], start: usize, text: &str) -> bool {
    input.get(start..start + text.len()) == Some(text.as_bytes())
}

/// `input.slice(start, end)`, clamped as JS clamps it.
fn slice(input: &[u8], start: usize, end: usize) -> &[u8] {
    let end = end.min(input.len());
    input.get(start.min(end)..end).unwrap_or_default()
}

/// The offset of the box named `name`, as `image-size`'s `findBox` walks the boxes.
fn find_box(input: &[u8], name: &str) -> Option<usize> {
    let mut offset = 0usize;
    while offset < input.len() {
        if input.len() - offset < 4 {
            break;
        }
        let size = u32_be(input, offset).ok()? as usize;
        if size < 8 {
            offset += 8;
            continue;
        }
        if input.len() - offset < 8 || input.len() - offset < size {
            break;
        }
        if text_at(input, offset + 4, name) {
            return Some(offset);
        }
        offset += size;
    }
    None
}

fn box_brand(input: &[u8], box_type: &str, brands: &[&str]) -> bool {
    if !text_at(input, 4, box_type) {
        return false;
    }
    find_box(input, "ftyp").is_some_and(|o| brands.iter().any(|b| text_at(input, o + 8, b)))
}

fn ico_type(input: &[u8], kind: u16) -> Read<bool> {
    let reserved = u16_le(input, 0)?;
    let count = u16_le(input, 4)?;
    if reserved != 0 || count == 0 {
        return Ok(false);
    }
    Ok(u16_le(input, 2)? == kind)
}

const TYPES: [&str; 20] = [
    "bmp",
    "cur",
    "dds",
    "gif",
    "heif",
    "icns",
    "ico",
    "j2c",
    "jp2",
    "jpg",
    "jxl",
    "jxl-stream",
    "ktx",
    "png",
    "pnm",
    "psd",
    "svg",
    "tga",
    "tiff",
    "webp",
];

/// `validate` of each `image-size` format the detector can reach before PNG, JPEG, GIF or WebP.
fn validate(kind: &str, input: &[u8]) -> Read<bool> {
    Ok(match kind {
        "bmp" => text_at(input, 0, "BM"),
        "cur" => ico_type(input, 2)?,
        "dds" => u32_endian(input, 0, false)? == 0x2053_4444,
        "gif" => text_at(input, 0, "GIF87a") || text_at(input, 0, "GIF89a"),
        "heif" => box_brand(
            input,
            "ftyp",
            &["avif", "mif1", "msf1", "heic", "heix", "hevc", "hevx"],
        ),
        "icns" => text_at(input, 0, "icns"),
        "ico" => ico_type(input, 1)?,
        "j2c" => u32_be(input, 0)? == 0xff4f_ff51,
        "jp2" => box_brand(input, "jP  ", &["jp2 "]),
        "jpg" => input.starts_with(&[0xff, 0xd8]),
        "jxl" => box_brand(input, "JXL ", &["jxl "]),
        "jxl-stream" => input.starts_with(&[0xff, 0x0a]),
        "ktx" => text_at(input, 1, "KTX 11") || text_at(input, 1, "KTX 20"),
        "png" => {
            if !text_at(input, 1, "PNG\r\n\x1a\n") {
                return Ok(false);
            }
            let chunk = if text_at(input, 12, "CgBI") { 28 } else { 12 };
            if !text_at(input, chunk, "IHDR") {
                return Err(Thrown);
            }
            true
        }
        "psd" => text_at(input, 0, "8BPS"),
        "tiff" => [
            [0x49, 0x49, 0x2a, 0],
            [0x4d, 0x4d, 0, 0x2a],
            [0x49, 0x49, 0x2b, 0],
            [0x4d, 0x4d, 0, 0x2b],
        ]
        .iter()
        .any(|s| input.starts_with(s)),
        "webp" => {
            text_at(input, 0, "RIFF") && text_at(input, 8, "WEBP") && text_at(input, 12, "VP8")
        }
        // pnm, svg and tga come after PNG and never decide a PNG, JPEG, GIF or WebP.
        _ => false,
    })
}

/// `image-size`'s detector.
fn detect(input: &[u8]) -> Read<Option<&'static str>> {
    let first = match input.first() {
        Some(0x00) => Some("heif"),
        Some(0x38) => Some("psd"),
        Some(0x42) => Some("bmp"),
        Some(0x44) => Some("dds"),
        Some(0x47) => Some("gif"),
        Some(0x49 | 0x4d) => Some("tiff"),
        Some(0x52) => Some("webp"),
        Some(0x69) => Some("icns"),
        Some(0x89) => Some("png"),
        Some(0xff) => Some("jpg"),
        _ => None,
    };
    if let Some(kind) = first
        && validate(kind, input)?
    {
        return Ok(Some(kind));
    }
    for kind in TYPES {
        if matches!(kind, "pnm" | "psd" | "svg" | "tga" | "tiff" | "webp") {
            // Past PNG, only formats that can never be PNG, JPEG, GIF or WebP are left.
            return Ok(None);
        }
        if validate(kind, input)? {
            return Ok(Some(kind));
        }
    }
    Ok(None)
}

/// A header's size and EXIF orientation.
struct Size {
    width: f64,
    height: f64,
    orientation: Option<u16>,
}

fn size(width: impl Into<f64>, height: impl Into<f64>) -> Size {
    Size {
        width: width.into(),
        height: height.into(),
        orientation: None,
    }
}

fn png_size(input: &[u8]) -> Read<Size> {
    let base = if text_at(input, 12, "CgBI") { 32 } else { 16 };
    Ok(size(u32_be(input, base)?, u32_be(input, base + 4)?))
}

fn exif_orientation(input: &[u8], index: usize) -> Read<Option<u16>> {
    let block = slice(input, 2, index);
    let align = slice(block, 6, 8);
    let big = align == [0x4d, 0x4d];
    if !big && align != [0x49, 0x49] {
        return Ok(None);
    }
    let entries = u16_endian(block, 14, big)?;
    for entry in 0..usize::from(entries) {
        let start = 16 + entry * 12;
        if start > block.len() {
            return Ok(None);
        }
        let item = slice(block, start, start + 12);
        if u16_endian(item, 0, big)? == 274 {
            if u16_endian(item, 2, big)? != 3 || u32_endian(item, 4, big)? != 1 {
                return Ok(None);
            }
            return Ok(Some(u16_endian(item, 8, big)?));
        }
    }
    Ok(None)
}

fn jpg_size(data: &[u8]) -> Read<Size> {
    let mut input = slice(data, 4, data.len());
    let mut orientation = None;
    while !input.is_empty() {
        let i = usize::from(u16_be(input, 0)?);
        if i > input.len() {
            return Err(Thrown);
        }
        if input.get(i) != Some(&0xff) {
            input = slice(input, 1, input.len());
            continue;
        }
        if slice(input, 2, 6) == b"Exif" {
            orientation = exif_orientation(input, i)?;
        }
        if matches!(input.get(i + 1), Some(0xc0..=0xc2)) {
            let height = u16_be(input, i + 5)?;
            let width = u16_be(input, i + 7)?;
            return Ok(Size {
                orientation: orientation.filter(|o| *o != 0),
                ..size(width, height)
            });
        }
        input = slice(input, i + 2, input.len());
    }
    Err(Thrown)
}

fn webp_size(data: &[u8]) -> Read<Size> {
    let input = slice(data, 20, 30);
    let byte = |i: usize| u32::from(input.get(i).copied().unwrap_or(0));
    if text_at(data, 12, "VP8X") {
        if byte(0) & 0xc0 == 0 && byte(0) & 0x01 == 0 {
            return Ok(size(1 + u24_le(input, 4)?, 1 + u24_le(input, 7)?));
        }
        return Err(Thrown);
    }
    if text_at(data, 12, "VP8 ") && input.first() != Some(&0x2f) {
        return Ok(size(u16_le(input, 6)? & 0x3fff, u16_le(input, 8)? & 0x3fff));
    }
    if text_at(data, 12, "VP8L") && slice(input, 3, 6) != [0x9d, 0x01, 0x2a] {
        return Ok(size(
            1 + (((byte(2) & 0x3f) << 8) | byte(1)),
            1 + (((byte(4) & 0xf) << 10) | (byte(3) << 2) | ((byte(2) & 0xc0) >> 6)),
        ));
    }
    Err(Thrown)
}

fn read_header(input: &[u8]) -> Read<Option<(&'static str, Size)>> {
    let Some(kind) = detect(input)? else {
        return Ok(None);
    };
    let (mime, size) = match kind {
        "png" => ("image/png", png_size(input)?),
        "jpg" => ("image/jpeg", jpg_size(input)?),
        "gif" => ("image/gif", size(u16_le(input, 6)?, u16_le(input, 8)?)),
        "webp" => ("image/webp", webp_size(input)?),
        _ => return Ok(None),
    };
    Ok(Some((mime, size)))
}

/// `imageHeader(data)`: the type and size, turned by an EXIF orientation of 5 to 8.
pub fn image_header(data: &[u8]) -> Option<(&'static str, f64, f64)> {
    let (mime, size) = read_header(data).ok()??;
    let turned = size.orientation.is_some_and(|o| o >= 5);
    Some(if turned {
        (mime, size.height, size.width)
    } else {
        (mime, size.width, size.height)
    })
}

/// `computeImageHash(data)`: the hex SHA-1 of the bytes.
pub fn compute_image_hash(data: &[u8]) -> String {
    Sha1::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn iso_brand(data: &[u8], start: usize) -> &[u8] {
    data.get(start..start + 4).unwrap_or_default()
}

/// `isAVIF(data)`.
fn is_avif(data: &[u8]) -> bool {
    if iso_brand(data, 4) != b"ftyp" {
        return false;
    }
    let size = u32::from_be_bytes([0, 1, 2, 3].map(|i| data.get(i).copied().unwrap_or(0)));
    let avif = |start| matches!(iso_brand(data, start), b"avif" | b"avis");
    if avif(8) {
        return true;
    }
    let end = if size >= 16 {
        (size as usize).min(data.len())
    } else {
        data.len()
    };
    let mut start = 16;
    while start + 4 <= end {
        if avif(start) {
            return true;
        }
        start += 4;
    }
    false
}

/// `imageMimeType(data)`.
pub fn image_mime_type(data: &[u8]) -> &'static str {
    match image_header(data) {
        Some((mime, _, _)) => mime,
        None if is_avif(data) => "image/avif",
        None => "image/png",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_png_header_and_hashes_bytes() {
        let mut png = vec![
            0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 0, 0, 0, 13,
        ];
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&2u32.to_be_bytes());
        png.extend_from_slice(&1u32.to_be_bytes());
        assert_eq!(image_header(&png), Some(("image/png", 2.0, 1.0)));
        assert_eq!(image_mime_type(&png), "image/png");
        assert_eq!(image_header(b"nope"), None);
        assert_eq!(image_mime_type(b"nope"), "image/png");
        assert_eq!(
            compute_image_hash(b"abc"),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
    }
}
