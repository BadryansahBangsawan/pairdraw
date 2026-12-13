//! The image list a `.fig` archive stores: `figImageEntries`
//! (`packages/fig/src/node-change/images.ts:104`).
//!
//! Each image goes under the name the renamer gave it, or the SHA-1 of its bytes when no record
//! references it, and each name once, so images stored twice under different names are written
//! once (at the first name's position, with the last data seen for it).

use std::collections::HashMap;

use js_value::JsValue as Js;

use crate::rename::image_hash;

/// `figImageEntries(images, names)`: `images` is the graph's `Map<string, Uint8Array>` and
/// `names` the map `nameImagesForFigma` returned.
pub fn fig_image_entries(images: &Js, names: &Js) -> Result<Vec<(String, Vec<u8>)>, String> {
    let Js::Map(images) = images else {
        return Err("TypeError: images.get is not a function".to_owned());
    };
    let by_name: HashMap<&Vec<u16>, &Vec<u16>> = match names {
        Js::Map(entries) => entries
            .iter()
            .filter_map(|(key, value)| match (key, value) {
                (Js::String(key), Js::String(value)) => Some((key, value)),
                _ => None,
            })
            .collect(),
        _ => HashMap::new(),
    };
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut position: HashMap<String, usize> = HashMap::new();
    for (key, data) in images {
        let Js::String(key) = key else {
            continue;
        };
        let name = match by_name.get(key) {
            Some(name) => (*name).clone(),
            None => image_hash(data)?,
        };
        let name = format!("images/{}", String::from_utf16_lossy(&name));
        let data = match data {
            Js::Bytes(bytes) | Js::Buffer(bytes) => bytes.clone(),
            _ => return Err("TypeError: images contains a non-bytes value".to_owned()),
        };
        if let Some(at) = position.get(&name) {
            out[*at].1 = data;
        } else {
            position.insert(name.clone(), out.len());
            out.push((name, data));
        }
    }
    Ok(out)
}
