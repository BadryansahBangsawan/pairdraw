//! `library/diff.ts`: [`diff_library_manifests`].

use js_value::{JsValue, ops};

use crate::util::{R, asset_key, assets_of, find_assets_last, object, prop};

/// `diffLibraryManifests(previous, next)`: added, modified, renamed and removed assets.
pub fn diff_library_manifests(previous: &JsValue, next: &JsValue) -> R<JsValue> {
    if !ops::strict_equals(&prop(previous, "libraryId"), &prop(next, "libraryId")) {
        return Err("Cannot diff manifests from different libraries".into());
    }
    let previous_assets = assets_of(previous)?;
    let next_assets = assets_of(next)?;
    let mut changes: Vec<JsValue> = Vec::new();
    for asset in &next_assets {
        let key = asset_key(asset);
        match find_assets_last(&previous_assets, &key) {
            None => changes.push(object(vec![
                ("kind", JsValue::String("added".encode_utf16().collect())),
                ("asset", asset.clone()),
            ])),
            Some(old) => {
                if !ops::strict_equals(&prop(&old, "contentHash"), &prop(asset, "contentHash")) {
                    changes.push(object(vec![
                        ("kind", JsValue::String("modified".encode_utf16().collect())),
                        ("previous", old),
                        ("asset", asset.clone()),
                    ]));
                } else if !ops::strict_equals(&prop(&old, "name"), &prop(asset, "name"))
                    || !ops::strict_equals(&prop(&old, "description"), &prop(asset, "description"))
                {
                    changes.push(object(vec![
                        ("kind", JsValue::String("renamed".encode_utf16().collect())),
                        ("previous", old),
                        ("asset", asset.clone()),
                    ]));
                }
            }
        }
    }
    for asset in &previous_assets {
        let key = asset_key(asset);
        if find_assets_last(&next_assets, &key).is_none() {
            changes.push(object(vec![
                ("kind", JsValue::String("removed".encode_utf16().collect())),
                ("asset", asset.clone()),
            ]));
        }
    }
    Ok(JsValue::Array(changes))
}
