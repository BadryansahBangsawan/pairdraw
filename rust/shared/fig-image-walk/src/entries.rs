//! The image list a `.fig` archive stores: `figImageEntries`
//! (`packages/fig/src/node-change/images.ts:114`).
//!
//! Each image goes under the name the renamer gave it, or the SHA-1 of its bytes when no record
//! references it, and each name once, so images stored twice under different names are written
//! once (at the first name's position, with the last data seen for it).

use std::collections::HashMap;

use js_value::{JsValue as Js, ops};

use crate::rename::{image_hash, iterate_pairs, map_get};

/// `figImageEntries(images, names)`: `images` is the graph's `Map<string, Uint8Array>` and
/// `names` the map `nameImagesForFigma` returned.
pub fn fig_image_entries(images: &Js, names: &Js) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut position: HashMap<String, usize> = HashMap::new();
    for pair in iterate_pairs(images)? {
        let (key, data) = pair?;
        // `names.get(name)`: read per image, so a `names` without it fails only on the first one.
        let name = match map_get(names, "names", &key)?
            .filter(|name| !matches!(name, Js::Null | Js::Undefined))
        {
            Some(name) => name.clone(),
            None => Js::String(image_hash(&data)?),
        };
        let name = format!(
            "images/{}",
            String::from_utf16_lossy(&ops::to_js_string(&name)?)
        );
        // The graph stores every image as bytes; anything else is an internal invariant, not a
        // script value a recorded case can pass.
        let data = match data {
            Js::Bytes(bytes) | Js::Buffer(bytes) => bytes,
            _ => return Err("internal: a graph image that is not bytes".to_owned()),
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
