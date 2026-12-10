//! The Rust port of `packages/scene-graph/src/images.ts`.
//!
//! `imageHeader` reads headers through `rust/shared/sg-images`, which reads them as `image-size`
//! 2.0.4 does.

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

fn header_of(data: &Value) -> Option<(&'static str, f64, f64)> {
    sg_images::image_header(&bytes_of(data)?)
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
