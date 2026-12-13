//! Shared walker for `packages/fig/src/node-change/images.ts`: visits every image reference
//! (`image`, `imageThumbnail`, `animatedImage`) and plugin-data entry (`pluginID` + `key`) in a
//! `NodeChange` tree, matching JavaScript's `Object.values` traversal order.

#![forbid(unsafe_code)]

pub mod entries;
pub mod rename;

use js_value::{JsObject, JsValue};

/// The fields of a paint that reference an image (`IMAGE_FIELDS` in `images.ts`).
pub const IMAGE_FIELDS: [&str; 3] = ["image", "imageThumbnail", "animatedImage"];

/// Whether `record` is a `PluginData` entry (`'pluginID' in value && 'key' in value`).
pub fn is_plugin_data(record: &JsObject) -> bool {
    record.contains_key("pluginID") && record.contains_key("key")
}

/// Whether `value` is an `ImageReference` (`isRecord(value) && 'hash' in value`).
pub fn is_image_reference(value: &JsValue) -> bool {
    matches!(value, JsValue::Object(o) if o.contains_key("hash"))
}

/// Mutable tree walk used by `nameImagesForFigma` (`fig-images-rs`).
pub fn walk_mut<C>(
    value: &mut JsValue,
    ctx: &mut C,
    on_image: fn(&mut C, &mut JsObject) -> Result<(), String>,
    on_plugin_data: fn(&mut C, &mut JsObject) -> Result<(), String>,
) -> Result<(), String> {
    match value {
        JsValue::Array(items) => items
            .iter_mut()
            .try_for_each(|item| walk_mut(item, ctx, on_image, on_plugin_data)),
        JsValue::Object(record) => {
            if is_plugin_data(record) {
                return on_plugin_data(ctx, record);
            }
            for field in IMAGE_FIELDS {
                if let Some(JsValue::Object(image)) = record.get_mut(field)
                    && image.contains_key("hash")
                {
                    on_image(ctx, image)?;
                }
            }
            record
                .values_mut()
                .try_for_each(|child| walk_mut(child, ctx, on_image, on_plugin_data))
        }
        _ => Ok(()),
    }
}

/// Read-only walk collecting every image reference visited by `forEachImageReference` in order.
pub fn collect_image_references(value: &JsValue, out: &mut Vec<JsValue>) {
    match value {
        JsValue::Array(items) => {
            for item in items {
                collect_image_references(item, out);
            }
        }
        JsValue::Object(record) => {
            if is_plugin_data(record) {
                return;
            }
            for field in IMAGE_FIELDS {
                if let Some(image) = record.get(field)
                    && is_image_reference(image)
                {
                    out.push(image.clone());
                }
            }
            for (_, child) in record.iter() {
                collect_image_references(child, out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use js_value::from_marker_json;

    #[test]
    fn collects_in_field_and_child_order_and_skips_plugin_data() -> Result<(), String> {
        let tree = from_marker_json(
            r#"[{
                "fillPaints": [{
                    "image": {"hash": "a"},
                    "imageThumbnail": {"hash": {"$bytes": [1, 2]}},
                    "animatedImage": {"noHash": true}
                }],
                "pluginData": [{
                    "pluginID": "pairdraw",
                    "key": "shader",
                    "image": {"hash": "ignored"}
                }]
            }]"#,
        )?;
        let mut refs = Vec::new();
        collect_image_references(&tree, &mut refs);
        assert_eq!(refs.len(), 2);
        assert!(matches!(
            &refs[0],
            JsValue::Object(o) if o.get("hash") == Some(&JsValue::string("a"))
        ));
        assert!(matches!(
            &refs[1],
            JsValue::Object(o) if o.get("hash") == Some(&JsValue::Bytes(vec![1, 2]))
        ));
        Ok(())
    }
}
