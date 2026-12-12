//! The Rust port of `clipboard-images.ts`: `embedClipboardImages` in records-and-blobs form.
//!
//! Arguments arrive as marker JSON (`$map`, `$bytes`), read into `js_value` values so the walk,
//! the `Map` key equality and the `blobs.push` guard behave as in the original. The renaming step
//! is shared with `fig-images-rs` and lives in `fig_image_walk::rename`.

#![forbid(unsafe_code)]

use fig_image_walk::rename::{bytes_to_hex, iterate_pairs, map_get, name_images_for_figma};
use fig_image_walk::walk_mut;
use js_value::ops::{nullish, same_value_zero, truthy};
use js_value::{JsObject, JsValue as Js};
use serde_json::Value;

fn from_value(v: &Value) -> Result<Js, String> {
    js_value::from_marker_json(&v.to_string())
}

fn to_value(v: &Js) -> Result<Value, String> {
    crate::js::from_json(&js_value::to_marker_json(v))
}

/// `blobs.length` then `blobs.push(bytes)`: only an array pushes.
fn push_blob(list: &mut Js, bytes: &Js) -> Result<f64, String> {
    match list {
        Js::Array(items) => {
            let index = items.len() as f64;
            items.push(bytes.clone());
            Ok(index)
        }
        _ => Err("TypeError: blobs.push is not a function".to_owned()),
    }
}

struct Embedder<'a> {
    bytes_by_name: Vec<(Js, Js)>,
    indexes: Vec<(Vec<u16>, f64)>,
    blobs: &'a mut Js,
}

impl Embedder<'_> {
    fn image(&mut self, image: &mut JsObject) -> Result<(), String> {
        let name = match image.get("hash") {
            None | Some(Js::Undefined) => return Ok(()),
            Some(Js::String(name)) => name.clone(),
            Some(hash) => bytes_to_hex(hash)?,
        };
        let key = Js::String(name.clone());
        let Some(bytes) = self
            .bytes_by_name
            .iter()
            .find(|(k, _)| same_value_zero(k, &key))
            .map(|(_, bytes)| bytes.clone())
        else {
            return Ok(());
        };
        if !truthy(&bytes) {
            return Ok(());
        }
        let index = match self.indexes.iter().find(|(k, _)| *k == name) {
            Some((_, index)) => *index,
            None => {
                let index = push_blob(self.blobs, &bytes)?;
                self.indexes.push((name, index));
                index
            }
        };
        image.insert("dataBlob", Js::Number(index));
        Ok(())
    }
}

/// Port of `embedClipboardImages` (`packages/fig/src/clipboard/images.ts:11`), returning the
/// records and blobs it changed. The arguments are written back even when the walk fails, as the
/// original leaves every record it reached already changed.
pub fn embed_clipboard_images(
    changes: &mut Value,
    blobs: &mut Value,
    images: Value,
) -> Result<Value, String> {
    let images = from_value(&images)?;
    let mut tree = from_value(changes)?;
    let mut list = from_value(blobs)?;
    let outcome = embed(&mut tree, &mut list, &images);
    *changes = to_value(&tree)?;
    *blobs = to_value(&list)?;
    outcome
}

fn embed(tree: &mut Js, list: &mut Js, images: &Js) -> Result<Value, String> {
    let names = name_images_for_figma(tree, images)?;
    let mut bytes_by_name: Vec<(Js, Js)> = Vec::new();
    for pair in iterate_pairs(images)? {
        let (name, bytes) = pair?;
        let key = match map_get(&names, "names", &name)?.filter(|n| !nullish(n)) {
            Some(key) => key.clone(),
            None => name,
        };
        match bytes_by_name
            .iter_mut()
            .find(|(k, _)| same_value_zero(k, &key))
        {
            Some(slot) => slot.1 = bytes,
            None => bytes_by_name.push((key, bytes)),
        }
    }
    {
        let mut embedder = Embedder {
            bytes_by_name,
            indexes: Vec::new(),
            blobs: list,
        };
        walk_mut(tree, &mut embedder, Embedder::image, |_, _| Ok(()))?;
    }
    to_value(&Js::Object(
        [("changes", tree.clone()), ("blobs", list.clone())]
            .into_iter()
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn embeds_each_image_once_under_its_figma_name() {
        let mut changes = json!([
            { "fillPaints": [{ "image": { "hash": "aa" } }, { "image": { "hash": "aa" } }] },
            { "fillPaints": [{ "image": { "hash": "bb" } }] }
        ]);
        let mut blobs = json!([]);
        let images = json!({ "$map": [["aa", { "$bytes": [1] }], ["bb", { "$bytes": [2] }]] });
        let out = embed_clipboard_images(&mut changes, &mut blobs, images);
        let sha_aa = "bf8b4530d8d246dd74ac53a13471bba17941dff7";
        let sha_bb = "c4ea21bb365bbeeaf5f2c654883e56d11e43c44e";
        let out = out.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(changes[0]["fillPaints"][0]["image"]["dataBlob"], json!(0));
        assert_eq!(changes[0]["fillPaints"][1]["image"]["dataBlob"], json!(0));
        assert_eq!(changes[1]["fillPaints"][0]["image"]["dataBlob"], json!(1));
        assert_eq!(changes[0]["fillPaints"][0]["image"]["hash"], json!(sha_aa));
        assert_eq!(changes[1]["fillPaints"][0]["image"]["hash"], json!(sha_bb));
        assert_eq!(blobs, json!([{ "$bytes": [1] }, { "$bytes": [2] }]));
        assert_eq!(
            out,
            json!({
                "changes": changes,
                "blobs": blobs,
            })
        );
    }

    #[test]
    fn calls_push_on_blobs_like_the_original() {
        let mut changes = json!([{ "image": { "hash": "aa" } }]);
        let mut blobs = json!("x");
        let images = json!({ "$map": [["aa", { "$bytes": [1] }]] });
        assert_eq!(
            embed_clipboard_images(&mut changes, &mut blobs, images),
            Err("TypeError: blobs.push is not a function".to_owned())
        );
        assert!(blobs.as_str() == Some("x"));
    }
}
