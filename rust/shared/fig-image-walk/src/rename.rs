//! The renamer behind `nameImagesForFigma` (`packages/fig/src/node-change/images.ts:76`): walks a
//! `NodeChange` tree and rewrites each image reference and shader plugin-data image to the SHA-1
//! Figma reads it under, returning the `name -> hash` map it recorded.
//!
//! Arguments arrive as `js_value` values so property reads and `String()` behave as in the
//! original. The shader plugin data is decoded on the shared Valibot mirror and written back as
//! `JSON.stringify` does.

use js_json::{self as jsjson, Json as J};
use js_value::ops::{self, same_value_zero, to_js_string, truthy};
use js_value::{JsObject, JsValue as Js, units};
use sha1::{Digest, Sha1};
use valibot::{self as vb, Schema};

const PAIRDRAW_PLUGIN_ID: &str = "pairdraw";
const SHADER_KEY: &str = "shader";

fn hex(bytes: &[u8]) -> Vec<u16> {
    bytes
        .iter()
        .flat_map(|b| units(&format!("{b:02x}")))
        .collect()
}

/// `computeImageHash(data)`: the hex SHA-1 of a `Uint8Array`; noble throws for anything else.
pub fn image_hash(data: &Js) -> Result<Vec<u16>, String> {
    match data {
        Js::Bytes(bytes) | Js::Buffer(bytes) => Ok(hex(&Sha1::digest(bytes))),
        _ => Err(format!(
            "TypeError: expected Uint8Array, got type={}",
            ops::type_of(data)
        )),
    }
}

/// `bytesToHex(bytes)` (`bytes.ts`): `toHex` for a `Uint8Array`, else one table entry per
/// element up to a numeric `length`, empty for an element that names no byte.
pub fn bytes_to_hex(v: &Js) -> Result<Vec<u16>, String> {
    let elements: Vec<Js> = match v {
        Js::Bytes(bytes) | Js::Buffer(bytes) => return Ok(hex(bytes)),
        Js::Null => return ops::check_readable(v, "toHex").map(|()| Vec::new()),
        Js::Array(items) => items.clone(),
        Js::Object(object) => {
            let length = match object.get("length") {
                Some(Js::Number(n)) if *n > 0.0 => n.floor(),
                _ => 0.0,
            };
            if length > f64::from(u32::MAX) {
                return Err("RangeError: Invalid array length".to_owned());
            }
            (0..length as u32)
                .map(|i| object.get(&i.to_string()).cloned().unwrap_or(Js::Undefined))
                .collect()
        }
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for element in &elements {
        // `String(element)` names a table entry; a date's text never does.
        let key = to_js_string(element).unwrap_or_default();
        if let Some(byte) = jsjson::array_index(&key).filter(|&b| b < 256) {
            out.extend(hex(&[byte as u8]));
        }
    }
    Ok(out)
}

/// `map.get(key)` on a `Map` argument named `name`.
pub fn map_get<'a>(map: &'a Js, name: &str, key: &Js) -> Result<Option<&'a Js>, String> {
    match map {
        Js::Map(entries) => Ok(entries
            .iter()
            .find(|(k, _)| same_value_zero(k, key))
            .map(|(_, v)| v)),
        Js::Null | Js::Undefined => ops::check_readable(map, "get").map(|()| None),
        _ => Err(format!("TypeError: {name}.get is not a function")),
    }
}

/// The elements `for (const item of value)` visits, or `None` when `value` is not iterable.
fn elements(value: &Js) -> Option<Vec<Js>> {
    match value {
        Js::Array(items) | Js::Set(items) => Some(items.clone()),
        Js::Map(entries) => Some(
            entries
                .iter()
                .map(|(k, v)| Js::Array(vec![k.clone(), v.clone()]))
                .collect(),
        ),
        Js::String(units) => {
            let mut out = Vec::new();
            let mut i = 0;
            while i < units.len() {
                let width = if (0xD800..0xDC00).contains(&units[i]) && i + 1 < units.len() {
                    2
                } else {
                    1
                };
                out.push(Js::String(units[i..i + width].to_vec()));
                i += width;
            }
            Some(out)
        }
        Js::Bytes(bytes) | Js::Buffer(bytes) => {
            Some(bytes.iter().map(|b| Js::Number(f64::from(*b))).collect())
        }
        _ => None,
    }
}

/// `const [first, second] = item`: the first two values `item` iterates, `undefined` when it is
/// shorter, or the message the destructuring throws for a non-iterable item.
fn first_two(item: &Js) -> Result<(Js, Js), String> {
    let mut values = elements(item).ok_or_else(|| "TypeError: .for is not iterable".to_owned())?;
    let second = if values.len() > 1 {
        values.swap_remove(1)
    } else {
        Js::Undefined
    };
    let first = values.into_iter().next().unwrap_or(Js::Undefined);
    Ok((first, second))
}

/// One element destructured by the loop: its first two values, or the message it throws.
pub type Pair = Result<(Js, Js), String>;

/// The `[name, data]` pairs `for (const [name, data] of images)` reads: each element destructured
/// in the order the loop reaches it, so a failing item only throws once the pairs before it ran.
/// The outer error is the loop's own; an inner one is the destructuring of that element.
pub fn iterate_pairs(images: &Js) -> Result<Vec<Pair>, String> {
    let items = elements(images).ok_or_else(|| "TypeError: images is not iterable".to_owned())?;
    Ok(items.iter().map(first_two).collect())
}

struct Renamer<'a> {
    images: &'a Js,
    names: Vec<(Vec<u16>, Vec<u16>)>,
}

impl Renamer<'_> {
    /// `figmaName(name)`: the SHA-1 an image goes by, or `None` when `images` lacks it.
    fn figma_name(&mut self, name: &[u16]) -> Result<Option<Vec<u16>>, String> {
        if let Some((_, known)) = self.names.iter().find(|(k, _)| k == name) {
            return Ok(Some(known.clone()));
        }
        let bytes = map_get(self.images, "images", &Js::String(name.to_vec()))?;
        let Some(bytes) = bytes.filter(|b| truthy(b)) else {
            return Ok(None);
        };
        let hash = image_hash(bytes)?;
        self.names.push((name.to_vec(), hash.clone()));
        Ok(Some(hash))
    }

    fn image(&mut self, image: &mut JsObject) -> Result<(), String> {
        let name = match image.get("hash") {
            None | Some(Js::Undefined) => return Ok(()),
            Some(Js::String(name)) => name.clone(),
            Some(hash) => bytes_to_hex(hash)?,
        };
        let is_string = matches!(image.get("hash"), Some(Js::String(_)));
        if name.is_empty() {
            return Ok(());
        }
        let Some(renamed) = self.figma_name(&name)? else {
            return Ok(());
        };
        if renamed == name {
            return Ok(());
        }
        let value = if is_string {
            Js::String(renamed)
        } else {
            Js::Bytes(
                renamed
                    .chunks(2)
                    .map(|pair| {
                        u8::from_str_radix(&String::from_utf16_lossy(pair), 16).unwrap_or(0)
                    })
                    .collect(),
            )
        };
        image.insert("hash", value);
        Ok(())
    }

    fn plugin_data(&mut self, entry: &mut JsObject) -> Result<(), String> {
        let is = |key: &str, want: &str| matches!(entry.get(key), Some(Js::String(s)) if *s == units(want));
        if !is("pluginID", PAIRDRAW_PLUGIN_ID) || !is("key", SHADER_KEY) {
            return Ok(());
        }
        let value = entry.get("value").cloned().unwrap_or(Js::Undefined);
        let decoded = vb::safe_parse(&stored_shader_paint(), value);
        let (true, Js::Object(mut paint)) = (decoded.success, decoded.output) else {
            return Ok(());
        };
        let Some(Js::String(image)) = paint.get("image").cloned() else {
            return Ok(());
        };
        let Some(renamed) = self.figma_name(&image)? else {
            return Ok(());
        };
        if renamed == image {
            return Ok(());
        }
        paint.insert("image", Js::String(renamed));
        let text = jsjson::stringify(&plain_json(&Js::Object(paint)));
        entry.insert("value", Js::String(text));
        Ok(())
    }

    fn walk(&mut self, value: &mut Js) -> Result<(), String> {
        crate::walk_mut(value, self, Self::image, Self::plugin_data)
    }
}

/// `shader.decode`'s schema: `v.pipe(v.string(), v.parseJson(), shaderPaintSchema)`, with
/// `shaderPaintSchema` from the shared shader model.
fn stored_shader_paint() -> Schema {
    let paint = sg_shaders::shader_paint_schema();
    vb::pipe(vb::string(), [vb::parse_json().into(), paint.into()])
}

/// `JSON.stringify` of a value `JSON.parse` returned.
fn plain_json(value: &Js) -> J {
    match value {
        Js::Bool(b) => J::Bool(*b),
        Js::Number(n) => J::Num(*n),
        Js::String(s) => J::Str(s.clone()),
        Js::Array(items) => J::Arr(items.iter().map(plain_json).collect()),
        Js::Object(object) => J::Obj(
            object
                .iter()
                .map(|(k, v)| (k.to_vec(), plain_json(v)))
                .collect(),
        ),
        _ => J::Null,
    }
}

/// Port of `nameImagesForFigma` (`packages/fig/src/node-change/images.ts:76`).
///
/// `changes` is renamed in place even when the walk fails, before the error is returned, as the
/// original writes the renamed tree back and then rethrows.
pub fn name_images_for_figma(changes: &mut Js, images: &Js) -> Result<Js, String> {
    let mut renamer = Renamer {
        images,
        names: Vec::new(),
    };
    let walked = renamer.walk(changes);
    walked?;
    Ok(Js::Map(
        renamer
            .names
            .into_iter()
            .map(|(k, v)| (Js::String(k), Js::String(v)))
            .collect(),
    ))
}

/// `nameImagesForFigma(records, images)` over a writer's record list: the walk keeps every
/// record an object and renames them in place, as the original writes them back.
pub fn name_images_in_records(records: &mut Vec<JsObject>, images: &Js) -> Result<Js, String> {
    let mut value = Js::Array(
        std::mem::take(records)
            .into_iter()
            .map(Js::Object)
            .collect(),
    );
    let names = name_images_for_figma(&mut value, images)?;
    if let Js::Array(items) = value {
        *records = items
            .into_iter()
            .filter_map(|item| match item {
                Js::Object(record) => Some(record),
                _ => None,
            })
            .collect();
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use js_value::from_marker_json;
    use serde_json::json;

    fn from_value(v: &serde_json::Value) -> Result<Js, String> {
        from_marker_json(&v.to_string())
    }

    #[test]
    fn renames_string_hashes_and_shader_data() -> Result<(), String> {
        let mut changes = from_value(&json!([{
            "fillPaints": [{ "image": { "hash": "aa" } }],
            "pluginData": [{
                "pluginID": "pairdraw",
                "key": "shader",
                "value": "{\"extra\":1,\"preset\":{\"components\":[{\"type\":\"A\"}]},\"image\":\"aa\"}"
            }]
        }]))?;
        let images = from_value(&json!({ "$map": [["aa", { "$bytes": [1] }]] }))?;
        let names = name_images_for_figma(&mut changes, &images)?;
        let sha = "bf8b4530d8d246dd74ac53a13471bba17941dff7";
        assert_eq!(
            js_value::to_marker_json(&names),
            format!("{{\"$map\":[[\"aa\",\"{sha}\"]]}}")
        );
        assert!(js_value::to_marker_json(&changes).contains(sha));
        Ok(())
    }

    #[test]
    fn hex_of_arrays_skips_non_bytes() -> Result<(), String> {
        assert_eq!(
            bytes_to_hex(&from_value(&json!([1, "2", 300, [4]]))?),
            Ok(units("010204"))
        );
        assert!(bytes_to_hex(&Js::Null).is_err());
        Ok(())
    }
}
