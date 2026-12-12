//! The Rust port of `packages/fig/src/node-change/images.ts`: renames image references to the
//! SHA-1 Figma reads them under, and lists a `.fig` archive's image entries.
//!
//! Arguments arrive as marker JSON (`$map`, `$bytes`), read into `js_value` values so property
//! reads and `String()` behave as in the original. The renaming walk itself is shared with the
//! clipboard embedder and lives in `fig_image_walk::rename`.

#![forbid(unsafe_code)]

use fig_image_walk::rename::{image_hash, iterate_pairs, map_get};
use js_value::ops::{nullish, same_value_zero, to_js_string};
use js_value::{JsValue as Js, units};
use serde_json::Value;

fn from_value(v: &Value) -> Result<Js, String> {
    js_value::from_marker_json(&v.to_string())
}

fn to_value(v: &Js) -> Result<Value, String> {
    crate::js::from_json(&js_value::to_marker_json(v))
}

// ---------------------------------------------------------------------------------------------

/// Port of `nameImagesForFigma` (`packages/fig/src/node-change/images.ts:83`).
pub fn name_images_for_figma(changes: &mut Value, images: Value) -> Result<Value, String> {
    let images = from_value(&images)?;
    let mut tree = from_value(changes)?;
    let names = fig_image_walk::rename::name_images_for_figma(&mut tree, &images);
    *changes = to_value(&tree)?;
    to_value(&names?)
}

/// Port of `figImageEntries` (`packages/fig/src/node-change/images.ts:114`).
pub fn fig_image_entries(images: Value, names: Value) -> Result<Vec<Value>, String> {
    let names = from_value(&names)?;
    let mut entries: Vec<(Js, Js)> = Vec::new();
    for pair in iterate_pairs(&from_value(&images)?)? {
        let (name, data) = pair?;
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
    use fig_image_walk::rename::bytes_to_hex;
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
