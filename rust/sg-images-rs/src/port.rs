//! The Rust port of `packages/scene-graph/src/images.ts`.
//!
//! `imageHeader` reads headers as `image-size` 2.0.4 does: its detector picks a format by the
//! first byte, then by the first format whose check passes, and any throw (a short read is a
//! `RangeError` from a `DataView`) makes the header unreadable.

#![forbid(unsafe_code)]

use serde_json::{Value, json};
use sha1::{Digest, Sha1};

use crate::js;

/// The bytes of a `Uint8Array` that crossed as `{"$bytes": [...]}`.
fn bytes_of(value: &Value) -> Option<Vec<u8>> {
    let items = value.as_object().filter(|o| o.len() == 1)?.get("$bytes")?;
    items
        .as_array()?
        .iter()
        .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()))
        .collect()
}

/// JS `typeof` for a value that crossed as JSON.
fn type_of(value: &Value) -> &'static str {
    if js::is_undefined(value) {
        "undefined"
    } else if js::as_number(value).is_some() {
        "number"
    } else if js::string_units(value).is_some() {
        "string"
    } else {
        match value {
            Value::Bool(_) => "boolean",
            _ => "object",
        }
    }
}

/// Port of `computeImageHash` (`packages/scene-graph/src/images.ts:14`).
pub fn compute_image_hash(data: serde_json::Value) -> Result<String, String> {
    let bytes = bytes_of(&data).ok_or_else(|| {
        format!(
            "TypeError: expected Uint8Array, got type={}",
            type_of(&data)
        )
    })?;
    Ok(hex::encode(Sha1::digest(&bytes)))
}

/// A property of an object received from JS, `undefined` when absent or on a primitive.
fn property<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(o) if js::as_number(value).is_none() && js::string_units(value).is_none() => {
            o.get(key)
        }
        _ => None,
    }
}

fn nullish_error(value: &Value, key: &str) -> Option<String> {
    let what = if value.is_null() {
        "null"
    } else if js::is_undefined(value) {
        "undefined"
    } else {
        return None;
    };
    Some(format!(
        "TypeError: Cannot read properties of {what} (reading '{key}')"
    ))
}

/// Port of `isSVGFile` (`packages/scene-graph/src/images.ts:95`).
pub fn is_svg_file(file: serde_json::Value) -> Result<bool, String> {
    if let Some(error) = nullish_error(&file, "type") {
        return Err(error);
    }
    let kind = property(&file, "type");
    if kind.and_then(Value::as_str) == Some("image/svg+xml") {
        return Ok(true);
    }
    if kind.and_then(Value::as_str) != Some("") {
        return Ok(false);
    }
    let name = property(&file, "name")
        .cloned()
        .unwrap_or_else(js::undefined);
    if let Some(error) = nullish_error(&name, "toLowerCase") {
        return Err(error);
    }
    let units =
        js::string_units(&name).ok_or("TypeError: file.name.toLowerCase is not a function")?;
    Ok(String::from_utf16_lossy(&units)
        .to_lowercase()
        .ends_with(".svg"))
}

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

fn header_of(data: &Value) -> Option<(&'static str, f64, f64)> {
    let (mime, size) = read_header(&bytes_of(data)?).ok()??;
    let turned = size.orientation.is_some_and(|o| o >= 5);
    Some(if turned {
        (mime, size.height, size.width)
    } else {
        (mime, size.width, size.height)
    })
}

/// Port of `imageHeader` (`packages/scene-graph/src/images.ts:109`).
pub fn image_header(data: serde_json::Value) -> Result<Option<serde_json::Value>, String> {
    Ok(header_of(&data).map(|(mime, width, height)| {
        json!({ "type": mime, "width": js::number(width), "height": js::number(height) })
    }))
}

/// JS `ToNumber` for a value that crossed as JSON (objects and arrays as NaN).
fn to_number(value: &Value) -> f64 {
    if let Some(n) = js::as_number(value) {
        return n;
    }
    if let Some(units) = js::string_units(value) {
        let text = String::from_utf16_lossy(&units);
        let text = text.trim();
        if text.is_empty() {
            return 0.0;
        }
        let unsigned = text.trim_start_matches(['+', '-']);
        let parsed = if let Some(radix) = [
            ("0x", 16),
            ("0X", 16),
            ("0o", 8),
            ("0O", 8),
            ("0b", 2),
            ("0B", 2),
        ]
        .iter()
        .find(|(prefix, _)| text.starts_with(prefix))
        {
            u64::from_str_radix(&text[2..], radix.1)
                .ok()
                .map(|n| n as f64)
        } else if unsigned == "Infinity" {
            text.len()
                .checked_sub(unsigned.len())
                .filter(|signs| *signs <= 1)
                .map(|_| {
                    if text.starts_with('-') {
                        f64::NEG_INFINITY
                    } else {
                        f64::INFINITY
                    }
                })
        } else if text
            .bytes()
            .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b))
        {
            text.parse::<f64>().ok()
        } else {
            None
        };
        return parsed.unwrap_or(f64::NAN);
    }
    match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        _ => f64::NAN,
    }
}

/// `data.length` and `data[i]` for whatever `isAVIF` is handed.
enum Indexed {
    Bytes(Vec<u8>),
    Units(Vec<u16>),
    Items(Vec<Value>),
    Object(serde_json::Map<String, Value>),
    Primitive,
}

impl Indexed {
    fn length(&self) -> f64 {
        match self {
            Self::Bytes(b) => b.len() as f64,
            Self::Units(u) => u.len() as f64,
            Self::Items(i) => i.len() as f64,
            Self::Object(o) => o.get("length").map_or(f64::NAN, to_number),
            Self::Primitive => f64::NAN,
        }
    }

    /// `data[i] ?? 0` as a number.
    fn get(&self, i: usize) -> f64 {
        let value = match self {
            Self::Bytes(b) => return b.get(i).map_or(0.0, |b| f64::from(*b)),
            Self::Units(u) => match u.get(i) {
                Some(unit) => js::utf16_string(&[*unit]),
                None => return 0.0,
            },
            Self::Items(items) => items.get(i).cloned().unwrap_or(Value::Null),
            Self::Object(o) => o.get(&i.to_string()).cloned().unwrap_or(Value::Null),
            Self::Primitive => return 0.0,
        };
        if js::is_undefined(&value) {
            0.0
        } else {
            to_number(&value)
        }
    }
}

/// JS `ToUint16`/`ToInt32` wrapping.
fn wrap(n: f64, modulus: f64) -> f64 {
    if !n.is_finite() {
        return 0.0;
    }
    n.trunc().rem_euclid(modulus)
}

fn iso_brand(data: &Indexed, start: usize, brand: &[u8; 4]) -> bool {
    if (start + 4) as f64 > data.length() {
        return brand.is_empty();
    }
    (0..4).all(|k| wrap(data.get(start + k), 65536.0) == f64::from(brand[k]))
}

/// Port of `isAVIF`.
fn is_avif(data: &Indexed) -> bool {
    if !iso_brand(data, 4, b"ftyp") {
        return false;
    }
    let int32 = |n: f64| wrap(n, 4_294_967_296.0) as u32;
    let size = (int32(data.get(0)) << 24)
        | (int32(data.get(1)) << 16)
        | (int32(data.get(2)) << 8)
        | int32(data.get(3));
    let avif = |start| iso_brand(data, start, b"avif") || iso_brand(data, start, b"avis");
    if avif(8) {
        return true;
    }
    let length = data.length();
    let end = if size >= 16 { f64::from(size) } else { length };
    let end = if length.is_nan() {
        f64::NAN
    } else {
        end.min(length)
    };
    let mut start = 16usize;
    while (start + 4) as f64 <= end {
        if avif(start) {
            return true;
        }
        start += 4;
    }
    false
}

/// Port of `imageMimeType` (`packages/scene-graph/src/images.ts:153`).
pub fn image_mime_type(data: serde_json::Value) -> Result<String, String> {
    if let Some((mime, _, _)) = header_of(&data) {
        return Ok(mime.into());
    }
    if let Some(error) = nullish_error(&data, "length") {
        return Err(error);
    }
    let indexed = if let Some(bytes) = bytes_of(&data) {
        Indexed::Bytes(bytes)
    } else if let Some(units) = js::string_units(&data) {
        Indexed::Units(units)
    } else if js::as_number(&data).is_some() {
        Indexed::Primitive
    } else {
        match data {
            Value::Array(items) => Indexed::Items(items),
            Value::Object(o) => Indexed::Object(o),
            _ => Indexed::Primitive,
        }
    };
    Ok(if is_avif(&indexed) {
        "image/avif"
    } else {
        "image/png"
    }
    .into())
}

/// Port of `imageSize` (`packages/scene-graph/src/images.ts:158`).
pub fn image_size(data: serde_json::Value) -> Result<Option<serde_json::Value>, String> {
    Ok(header_of(&data).map(
        |(_, width, height)| json!({ "width": js::number(width), "height": js::number(height) }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(b: &[u8]) -> Value {
        json!({ "$bytes": b })
    }

    #[test]
    fn hashes_bytes() {
        assert_eq!(
            compute_image_hash(bytes(b"abc")).as_deref(),
            Ok("a9993e364706816aba3e25717850c26c9cd0d89d")
        );
        assert!(compute_image_hash(json!(1)).is_err());
    }

    #[test]
    fn reads_gif_and_avif() {
        let gif = bytes(b"GIF89a\x25\x00\x15\x00");
        assert_eq!(
            image_size(gif),
            Ok(Some(json!({"width": 37, "height": 21})))
        );
        let avif = bytes(b"\0\0\0\x14ftypavif\0\0\0\0");
        assert_eq!(image_mime_type(avif).as_deref(), Ok("image/avif"));
        assert_eq!(image_mime_type(json!("x")).as_deref(), Ok("image/png"));
    }

    #[test]
    fn checks_svg_names() {
        assert_eq!(is_svg_file(json!({"type": "", "name": "A.SVG"})), Ok(true));
        assert_eq!(
            is_svg_file(json!({"type": "image/png", "name": "a.svg"})),
            Ok(false)
        );
    }
}
