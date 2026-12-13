//! The Rust port of `packages/core/src/io/formats/fig/export/payload.ts`: frames the parts of a
//! `.fig` save into one buffer for the desktop shell.
//!
//! The argument arrives as marker JSON (`$bytes`, `$utf16`), read into `js_value` values so
//! property reads, `TextEncoder.encode`, the `+` sums, `DataView.setUint32` and
//! `Uint8Array.prototype.set` behave as V8 runs them, malformed parts included.

#![forbid(unsafe_code)]

use js_value::JsValue as Js;
use js_value::ops::{self, check_readable, get, to_js_string, to_number, to_uint8, to_uint32};
use serde_json::Value;

/// `FIG_FILE_PAYLOAD_VERSION`.
const FIG_FILE_PAYLOAD_VERSION: f64 = 1.0;

const OUT_OF_VIEW: &str = "RangeError: Offset is outside the bounds of the DataView";
const SET_OUT_OF_BOUNDS: &str = "RangeError: offset is out of bounds";
const MAX_SAFE: f64 = 9_007_199_254_740_991.0;

/// A primitive a `+` chain holds: a number, or a string once a string joined it.
#[derive(Clone, Debug)]
enum Prim {
    Num(f64),
    Str(Vec<u16>),
}

impl Prim {
    fn number(&self) -> f64 {
        match self {
            Prim::Num(n) => *n,
            Prim::Str(s) => ops::string_to_number(s),
        }
    }
}

/// `a + b`, with `b` any value: objects convert to their string form first.
fn add(a: Prim, b: &Js) -> Result<Prim, String> {
    let b = match b {
        Js::String(s) => Prim::Str(s.clone()),
        Js::BigInt(_) => {
            return Err(
                "TypeError: Cannot mix BigInt and other types, use explicit conversions".into(),
            );
        }
        Js::Object(_)
        | Js::Array(_)
        | Js::Map(_)
        | Js::Set(_)
        | Js::Bytes(_)
        | Js::Buffer(_)
        | Js::Date(_) => Prim::Str(to_js_string(b)?),
        other => Prim::Num(to_number(other)?),
    };
    Ok(match (a, b) {
        (Prim::Num(x), Prim::Num(y)) => Prim::Num(x + y),
        (a, b) => Prim::Str([prim_units(&a), prim_units(&b)].concat()),
    })
}

fn prim_units(p: &Prim) -> Vec<u16> {
    match p {
        Prim::Num(n) => js_value::units(&js_json::number_to_string(*n)),
        Prim::Str(s) => s.clone(),
    }
}

fn integer(n: f64) -> f64 {
    if n.is_nan() { 0.0 } else { n.trunc() + 0.0 }
}

/// `text.encode(value)`: `undefined` encodes nothing, anything else as `String(value)`, with
/// lone surrogates as U+FFFD.
fn encode(value: &Js) -> Result<Js, String> {
    if matches!(value, Js::Undefined) {
        return Ok(Js::Bytes(Vec::new()));
    }
    let text: String = char::decode_utf16(to_js_string(value)?)
        .map(|c| c.unwrap_or('\u{FFFD}'))
        .collect();
    Ok(Js::Bytes(text.into_bytes()))
}

/// `list.map((entry) => text.encode(entry.name))`, `list` read as `parts.<field>`.
fn names(list: &Js, field: &str) -> Result<Vec<Js>, String> {
    check_readable(list, "map")?;
    match list {
        Js::Array(items) => items
            .iter()
            .map(|entry| encode(&get(entry, "name")?))
            .collect(),
        // A typed array's `map` stores each encoded name as a number: 0.
        Js::Bytes(bytes) | Js::Buffer(bytes) => Ok(vec![Js::Number(0.0); bytes.len()]),
        _ => Err(format!("TypeError: parts.{field}.map is not a function")),
    }
}

/// `[...list.entries()]` values for a list `names` accepted.
fn entries(list: &Js) -> Vec<Js> {
    match list {
        Js::Array(items) => items.clone(),
        Js::Bytes(bytes) | Js::Buffer(bytes) => {
            bytes.iter().map(|b| Js::Number(f64::from(*b))).collect()
        }
        _ => Vec::new(),
    }
}

fn byte_length(value: &Js) -> Result<Js, String> {
    get(value, "byteLength")
}

/// The buffer being framed and the write offset, which a `+` may turn into a string.
struct Frame {
    bytes: Vec<u8>,
    offset: Prim,
}

impl Frame {
    /// `view.setUint32(offset, value, true); offset += 4`.
    fn u32(&mut self, value: &Js) -> Result<(), String> {
        let index = integer(self.offset.number());
        if !(0.0..=MAX_SAFE).contains(&index) {
            return Err(OUT_OF_VIEW.into());
        }
        let number = to_number(value)?;
        if index + 4.0 > self.bytes.len() as f64 {
            return Err(OUT_OF_VIEW.into());
        }
        let at = index as usize;
        self.bytes[at..at + 4].copy_from_slice(&to_uint32(number).to_le_bytes());
        self.offset = add(self.offset.clone(), &Js::Number(4.0))?;
        Ok(())
    }

    /// `u32(value.byteLength); bytes.set(value, offset); offset += value.byteLength`.
    fn raw(&mut self, value: &Js) -> Result<(), String> {
        self.u32(&byte_length(value)?)?;
        let target = integer(self.offset.number());
        if target < 0.0 {
            return Err(SET_OUT_OF_BOUNDS.into());
        }
        // A real byte buffer copies directly, so a payload above the old 2 GiB cap never
        // materialises one enum value per byte first.
        if let Js::Bytes(b) | Js::Buffer(b) = value {
            if target + b.len() as f64 > self.bytes.len() as f64 {
                return Err(SET_OUT_OF_BOUNDS.into());
            }
            let at = target as usize;
            self.bytes[at..at + b.len()].copy_from_slice(b);
            self.offset = add(self.offset.clone(), &byte_length(value)?)?;
            return Ok(());
        }
        let source: Vec<Js> = match value {
            Js::String(s) => s.iter().map(|u| Js::String(vec![*u])).collect(),
            Js::Array(items) => items.clone(),
            Js::Object(_) => {
                let length = integer(to_number(&get(value, "length")?)?).clamp(0.0, MAX_SAFE);
                if target + length > self.bytes.len() as f64 {
                    return Err(SET_OUT_OF_BOUNDS.into());
                }
                (0..length as usize)
                    .map(|k| get(value, &k.to_string()))
                    .collect::<Result<_, _>>()?
            }
            _ => Vec::new(),
        };
        if target + source.len() as f64 > self.bytes.len() as f64 {
            return Err(SET_OUT_OF_BOUNDS.into());
        }
        let at = target as usize;
        for (k, item) in source.iter().enumerate() {
            self.bytes[at + k] = to_uint8(to_number(item)?);
        }
        self.offset = add(self.offset.clone(), &byte_length(value)?)?;
        Ok(())
    }
}

/// `new Uint8Array(length)` for a primitive length.
fn allocate(length: &Prim) -> Result<Vec<u8>, String> {
    let n = length.number();
    let index = integer(n);
    if !(0.0..=MAX_SAFE).contains(&index) {
        return Err(format!(
            "RangeError: Invalid typed array length: {}",
            js_json::number_to_string(n)
        ));
    }
    // V8 allocates lazily and throws only when the backing store cannot be made; so does this,
    // without the fixed 2 GiB cap that failed where Node succeeded.
    let size = index as usize;
    let mut out = Vec::new();
    out.try_reserve_exact(size)
        .map_err(|_| "RangeError: Array buffer allocation failed".to_owned())?;
    out.resize(size, 0);
    Ok(out)
}

fn encode_payload(parts: &Js) -> Result<Js, String> {
    let meta = encode(&get(parts, "metaJSON")?)?;
    let fonts_json_value = get(parts, "fontsJSON")?;
    let fonts_json = if ops::truthy(&fonts_json_value) {
        Some(encode(&fonts_json_value)?)
    } else {
        None
    };
    let image_names = names(&get(parts, "images")?, "images")?;
    let font_names = names(&get(parts, "fonts")?, "fonts")?;

    // lengthOf
    let mut total = add(Prim::Num(4.0 + 4.0), &byte_length(&meta)?)?;
    total = add(total, &Js::Number(4.0))?;
    let fonts_length = match &fonts_json {
        Some(bytes) => byte_length(bytes)?,
        None => Js::Number(0.0),
    };
    total = add(total, &fonts_length)?;
    for field in ["schemaDeflated", "kiwiData", "thumbnailPNG"] {
        let length = add(Prim::Num(4.0), &byte_length(&get(parts, field)?)?)?;
        total = add_prim(total, &length)?;
    }
    for (field, list_names) in [("images", &image_names), ("fonts", &font_names)] {
        total = add(total, &Js::Number(4.0))?;
        for (index, entry) in entries(&get(parts, field)?).iter().enumerate() {
            let mut length = add(Prim::Num(4.0), &byte_length(&list_names[index])?)?;
            length = add(length, &Js::Number(4.0))?;
            length = add(length, &byte_length(&get(entry, "data")?)?)?;
            total = add_prim(total, &length)?;
        }
    }

    let mut frame = Frame {
        bytes: allocate(&total)?,
        offset: Prim::Num(0.0),
    };
    frame.u32(&Js::Number(FIG_FILE_PAYLOAD_VERSION))?;
    frame.raw(&meta)?;
    frame.raw(&fonts_json.unwrap_or(Js::Bytes(Vec::new())))?;
    for field in ["schemaDeflated", "kiwiData", "thumbnailPNG"] {
        frame.raw(&get(parts, field)?)?;
    }
    for (field, list_names) in [("images", &image_names), ("fonts", &font_names)] {
        let list = get(parts, field)?;
        frame.u32(&get(&list, "length")?)?;
        for (index, entry) in entries(&list).iter().enumerate() {
            frame.raw(&list_names[index])?;
            frame.raw(&get(entry, "data")?)?;
        }
    }
    Ok(Js::Bytes(frame.bytes))
}

/// `total += <primitive>`.
fn add_prim(a: Prim, b: &Prim) -> Result<Prim, String> {
    match b {
        Prim::Num(n) => add(a, &Js::Number(*n)),
        Prim::Str(s) => add(a, &Js::String(s.clone())),
    }
}

/// Port of `encodeFigFilePayload` (`packages/core/src/io/formats/fig/export/payload.ts:50`).
pub fn encode_fig_file_payload(parts: Value) -> Result<Value, String> {
    let parts = js_value::from_marker_json(&parts.to_string())?;
    let out = encode_payload(&parts)?;
    crate::js::from_json(&js_value::to_marker_json(&out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parts(images: Value, fonts_json: &str) -> Value {
        json!({
            "schemaDeflated": {"$bytes": [1, 2]},
            "kiwiData": {"$bytes": [3, 4, 5]},
            "thumbnailPNG": {"$bytes": [6, 7]},
            "metaJSON": "{}",
            "fontsJSON": fonts_json,
            "images": images,
            "fonts": []
        })
    }

    #[test]
    fn frames_every_part_in_order() {
        let out =
            encode_fig_file_payload(parts(json!([{"name": "a", "data": {"$bytes": [9]}}]), ""))
                .unwrap();
        let expected: Vec<u8> = [
            &[1, 0, 0, 0][..],
            &[2, 0, 0, 0, b'{', b'}'],
            &[0, 0, 0, 0],
            &[2, 0, 0, 0, 1, 2],
            &[3, 0, 0, 0, 3, 4, 5],
            &[2, 0, 0, 0, 6, 7],
            &[1, 0, 0, 0, 1, 0, 0, 0, b'a', 1, 0, 0, 0, 9],
            &[0, 0, 0, 0],
        ]
        .concat();
        assert_eq!(out, json!({"$bytes": expected}));
    }

    #[test]
    fn a_fonts_manifest_is_framed_when_present() {
        let out = encode_fig_file_payload(parts(json!([]), "x")).unwrap();
        let bytes = out["$bytes"].as_array().unwrap();
        assert_eq!(
            bytes[10..15],
            [json!(1), json!(0), json!(0), json!(0), json!(b'x')]
        );
    }

    #[test]
    fn malformed_parts_throw_as_v8_does() {
        assert_eq!(
            encode_fig_file_payload(Value::Null).unwrap_err(),
            "TypeError: Cannot read properties of null (reading 'metaJSON')"
        );
        assert_eq!(
            encode_fig_file_payload(json!({})).unwrap_err(),
            "TypeError: Cannot read properties of undefined (reading 'map')"
        );
        assert_eq!(
            encode_fig_file_payload(parts(json!("s"), "")).unwrap_err(),
            "TypeError: parts.images.map is not a function"
        );
    }

    #[test]
    fn allocation_matches_v8_limits() {
        assert_eq!(
            allocate(&Prim::Num(f64::from(1u32))).map(|b| b.len()),
            Ok(1)
        );
        assert_eq!(
            allocate(&Prim::Num(9_007_199_254_740_992.0)).unwrap_err(),
            "RangeError: Invalid typed array length: 9007199254740992"
        );
        assert_eq!(
            allocate(&Prim::Num(4_503_599_627_370_496.0)).unwrap_err(),
            "RangeError: Array buffer allocation failed"
        );
    }

    #[test]
    fn lone_surrogates_encode_as_replacement() {
        let encoded = encode(&Js::String(vec![0xD800, u16::from(b'a')])).unwrap();
        assert_eq!(encoded, Js::Bytes(vec![0xEF, 0xBF, 0xBD, b'a']));
    }
}
