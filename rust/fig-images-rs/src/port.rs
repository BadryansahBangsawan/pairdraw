//! The Rust port of `packages/fig/src/node-change/images.ts`: renames image references to the
//! SHA-1 Figma reads them under, and lists a `.fig` archive's image entries.
//!
//! Arguments arrive as marker JSON (`$map`, `$bytes`), read into `js_value` values so property
//! reads and `String()` behave as in the original. The shader plugin data is decoded on the shared
//! Valibot mirror and written back as `JSON.stringify` does.

#![forbid(unsafe_code)]

use js_json::{self as jsjson, Json as J};
use js_value::ops::{self, nullish, same_value_zero, to_js_string, truthy};
use js_value::{JsObject, JsValue as Js, units};
use serde_json::Value;
use sha1::{Digest, Sha1};
use valibot::{self as vb, Item, Schema};

const IMAGE_FIELDS: [&str; 3] = ["image", "imageThumbnail", "animatedImage"];
const PAIRDRAW_PLUGIN_ID: &str = "pairdraw";
const SHADER_KEY: &str = "shader";

fn from_value(v: &Value) -> Result<Js, String> {
    js_value::from_marker_json(&v.to_string())
}

fn to_value(v: &Js) -> Result<Value, String> {
    crate::js::from_json(&js_value::to_marker_json(v))
}

fn hex(bytes: &[u8]) -> Vec<u16> {
    bytes
        .iter()
        .flat_map(|b| units(&format!("{b:02x}")))
        .collect()
}

/// `computeImageHash(data)`: the hex SHA-1 of a `Uint8Array`; noble throws for anything else.
fn image_hash(data: &Js) -> Result<Vec<u16>, String> {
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
fn bytes_to_hex(v: &Js) -> Result<Vec<u16>, String> {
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
fn map_get<'a>(map: &'a Js, name: &str, key: &Js) -> Result<Option<&'a Js>, String> {
    match map {
        Js::Map(entries) => Ok(entries
            .iter()
            .find(|(k, _)| same_value_zero(k, key))
            .map(|(_, v)| v)),
        Js::Null | Js::Undefined => ops::check_readable(map, "get").map(|()| None),
        _ => Err(format!("TypeError: {name}.get is not a function")),
    }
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
        match value {
            Js::Array(items) => items.iter_mut().try_for_each(|item| self.walk(item)),
            Js::Object(record) => {
                if record.contains_key("pluginID") && record.contains_key("key") {
                    return self.plugin_data(record);
                }
                for field in IMAGE_FIELDS {
                    if let Some(Js::Object(image)) = record.get_mut(field)
                        && image.contains_key("hash")
                    {
                        self.image(image)?;
                    }
                }
                record.values_mut().try_for_each(|child| self.walk(child))
            }
            _ => Ok(()),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The shader paint schema (`packages/scene-graph/src/shaders/schema.ts`) on the shared Valibot.

fn piped(first: Schema, actions: Vec<Item>) -> Schema {
    vb::pipe(first, actions)
}

fn non_empty_string() -> Schema {
    piped(vb::string(), vec![vb::non_empty().into()])
}

fn component() -> Schema {
    let kind = vec![vb::non_empty().into(), vb::max_length(100.0).into()];
    let children = vb::array(vb::lazy(|_| component()));
    vb::object([
        ("type", piped(vb::string(), kind)),
        ("id", vb::optional(vb::string())),
        (
            "props",
            vb::optional(vb::record(vb::string(), vb::unknown())),
        ),
        ("children", vb::optional(children)),
    ])
}

fn frame() -> Schema {
    let size = || {
        let actions = vec![vb::finite().into(), vb::min_value(0.0).into()];
        piped(vb::number(), actions)
    };
    let entries = [
        ("width", size()),
        ("height", size()),
        ("preset", non_empty_string()),
    ];
    vb::optional(vb::object(entries))
}

/// `shader.decode`'s schema: `v.pipe(v.string(), v.parseJson(), shaderPaintSchema)`.
fn stored_shader_paint() -> Schema {
    let uniform = vb::union([
        vb::number(),
        vb::boolean(),
        vb::string(),
        vb::array(vb::number()),
    ]);
    let source = vb::object([
        ("image", non_empty_string()),
        ("source", non_empty_string()),
        ("uniforms", vb::optional(vb::record(vb::string(), uniform))),
        (
            "uniformBindings",
            vb::optional(vb::record(vb::string(), vb::string())),
        ),
        ("frame", frame()),
    ]);
    let components = piped(vb::array(component()), vec![vb::min_length(1.0).into()]);
    let preset = vb::object([
        ("components", components),
        ("structureVersion", vb::optional(vb::number())),
    ]);
    let preset_paint = vb::object([
        ("image", non_empty_string()),
        ("preset", preset),
        ("frame", frame()),
    ]);
    let paint = vb::union([source, preset_paint]);
    piped(vb::string(), vec![vb::parse_json().into(), paint.into()])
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
// ---------------------------------------------------------------------------------------------

/// Port of `nameImagesForFigma` (`packages/fig/src/node-change/images.ts:83`).
pub fn name_images_for_figma(changes: &mut Value, images: Value) -> Result<Value, String> {
    let images = from_value(&images)?;
    let mut tree = from_value(changes)?;
    let mut renamer = Renamer {
        images: &images,
        names: Vec::new(),
    };
    let walked = renamer.walk(&mut tree);
    *changes = to_value(&tree)?;
    walked?;
    to_value(&Js::Map(
        renamer
            .names
            .into_iter()
            .map(|(k, v)| (Js::String(k), Js::String(v)))
            .collect(),
    ))
}

/// The `[name, data]` pairs `for (const [name, data] of images)` reads from a `Map` or an array
/// of pairs.
fn iterate_pairs(images: Js) -> Result<Vec<(Js, Js)>, String> {
    let item = |item: Js| match item {
        Js::Array(pair) => {
            let mut pair = pair.into_iter();
            let name = pair.next().unwrap_or(Js::Undefined);
            Ok((name, pair.next().unwrap_or(Js::Undefined)))
        }
        _ => Err("TypeError: item is not iterable".to_owned()),
    };
    match images {
        Js::Array(items) => items.into_iter().map(item).collect(),
        Js::Map(entries) => Ok(entries),
        _ => Err("TypeError: images is not iterable".to_owned()),
    }
}

/// Port of `figImageEntries` (`packages/fig/src/node-change/images.ts:114`).
pub fn fig_image_entries(images: Value, names: Value) -> Result<Vec<Value>, String> {
    let names = from_value(&names)?;
    let mut entries: Vec<(Js, Js)> = Vec::new();
    for (name, data) in iterate_pairs(from_value(&images)?)? {
        let key = match map_get(&names, "names", &name)?.filter(|n| !nullish(n)) {
            Some(key) => key.clone(),
            None => Js::String(image_hash(&data)?),
        };
        match entries.iter_mut().find(|(k, _)| same_value_zero(k, &key)) {
            Some(slot) => slot.1 = data,
            None => entries.push((key, data)),
        }
    }
    entries
        .into_iter()
        .map(|(key, data)| {
            let mut name = units("images/");
            name.extend(to_js_string(&key)?);
            to_value(&Js::Object(
                [("name", Js::String(name)), ("data", data)]
                    .into_iter()
                    .collect(),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renames_string_hashes_and_shader_data() {
        let mut changes = json!([{
            "fillPaints": [{ "image": { "hash": "aa" } }],
            "pluginData": [{
                "pluginID": "pairdraw",
                "key": "shader",
                "value": "{\"extra\":1,\"preset\":{\"components\":[{\"type\":\"A\"}]},\"image\":\"aa\"}"
            }]
        }]);
        let images = json!({ "$map": [["aa", { "$bytes": [1] }]] });
        let names = name_images_for_figma(&mut changes, images);
        let sha = "bf8b4530d8d246dd74ac53a13471bba17941dff7";
        assert_eq!(names, Ok(json!({ "$map": [["aa", sha]] })));
        assert_eq!(changes[0]["fillPaints"][0]["image"]["hash"], json!(sha));
        assert_eq!(
            changes[0]["pluginData"][0]["value"],
            json!(format!(
                "{{\"image\":\"{sha}\",\"preset\":{{\"components\":[{{\"type\":\"A\"}}]}}}}"
            ))
        );
    }

    #[test]
    fn writes_each_name_once() {
        let images = json!({ "$map": [["a", { "$bytes": [1] }], ["b", { "$bytes": [2] }]] });
        let names = json!({ "$map": [["a", "x"], ["b", "x"]] });
        assert_eq!(
            fig_image_entries(images, names),
            Ok(vec![
                json!({ "name": "images/x", "data": { "$bytes": [2] } })
            ])
        );
        assert!(fig_image_entries(json!({ "$map": [["a", 5]] }), json!({ "$map": [] })).is_err());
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
