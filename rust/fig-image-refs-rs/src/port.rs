//! The Rust port of `image-refs.ts` (`forEachImageReference` in
//! `packages/fig/src/node-change/images.ts:56`).
//!
//! Reuses `shared/fig-image-walk` and `shared/js-value`.

#![forbid(unsafe_code)]

use fig_image_walk::collect_image_references as walk_collect;
use serde_json::Value;

/// Port of `collectImageReferences` (`image-refs.ts:9`).
pub fn collect_image_references(changes: Value) -> Result<Vec<Value>, String> {
    let val = js_value::from_marker_json(&changes.to_string())?;
    let mut refs = Vec::new();
    walk_collect(&val, &mut refs);
    refs.into_iter()
        .map(|item| crate::js::from_json(&js_value::to_marker_json(&item)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn collects_bytes_and_string_refs_and_skips_plugin_data() {
        let input = json!([{
            "fillPaints": [
                { "image": { "hash": { "$bytes": [1, 2, 3] }, "dataBlob": 0 } },
                { "imageThumbnail": { "hash": "abcd" }, "animatedImage": { "hash": { "$undefined": true } } }
            ],
            "pluginData": [{
                "pluginID": "pairdraw",
                "key": "shader",
                "image": { "hash": "ignored" }
            }],
            "textData": {
                "styleOverrideTable": [{ "fillPaints": [{ "animatedImage": { "hash": "ef01" } }] }]
            }
        }]);
        let refs = collect_image_references(input).unwrap_or_default();
        assert_eq!(refs.len(), 4);
        assert_eq!(refs[0]["hash"], json!({ "$bytes": [1, 2, 3] }));
        assert_eq!(refs[1]["hash"], json!("abcd"));
        assert_eq!(refs[2]["hash"], json!({ "$undefined": true }));
        assert_eq!(refs[3]["hash"], json!("ef01"));
    }

    #[test]
    fn handles_empty_and_non_array_inputs() {
        assert_eq!(collect_image_references(json!([])), Ok(vec![]));
        assert_eq!(collect_image_references(Value::Null), Ok(vec![]));
    }
}
