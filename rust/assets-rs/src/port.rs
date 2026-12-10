//! The Rust port of `packages/pen/src/assets.ts`.
//!
//! `penAssets` stays in TypeScript: its document type crosses the bridge only as plain JSON.

#![forbid(unsafe_code)]

use serde_json::json;

use crate::js;

/// `ICON_SETS[library]` as JavaScript reads it: the table's own sets, and what a plain object
/// inherits from `Object.prototype`, printed as `${}` prints it.
fn icon_set(library: &str) -> Option<String> {
    let set = match library {
        "lucide" => "lucide",
        "feather" => "feather",
        "phosphor" => "ph",
        "Material Symbols Outlined" => "material-symbols-outlined",
        "Material Symbols Rounded" => "material-symbols-rounded",
        "Material Symbols Sharp" => "material-symbols-sharp",
        _ => return js_object::inherited(library).map(js_object::Inherited::to_js_string),
    };
    Some(set.to_owned())
}

/// Port of `iconName` (`packages/pen/src/assets.ts:28`).
pub fn icon_name(library: String, icon: String) -> Result<Option<String>, String> {
    Ok(icon_set(&library).map(|set| format!("{set}:{icon}")))
}

/// Port of `iconOptions` (`packages/pen/src/assets.ts:34`).
pub fn icon_options(
    library: String,
    weight: Option<f64>,
) -> Result<Option<serde_json::Value>, String> {
    let weighted = matches!(
        library.as_str(),
        "Material Symbols Outlined" | "Material Symbols Rounded" | "Material Symbols Sharp"
    );
    Ok(weighted.then(|| json!({ "wght": js::number(weight.unwrap_or(200.0)) })))
}

/// `/^[a-z][a-z0-9+.-]*:/i`, whose case folding without the `u` flag stays in ASCII.
fn has_scheme(url: &str) -> bool {
    let mut bytes = url.bytes();
    if !bytes.next().is_some_and(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    for b in bytes {
        if b == b':' {
            return true;
        }
        if !(b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-')) {
            return false;
        }
    }
    false
}

/// Port of `isDocumentAssetPath` (`packages/pen/src/assets.ts:51`).
pub fn is_document_asset_path(url: String) -> Result<bool, String> {
    if has_scheme(&url) || url.starts_with('/') || url.starts_with('\\') {
        return Ok(false);
    }
    Ok(!url.split(['/', '\\']).any(|step| step == ".."))
}

/// Port of `isDataURL` (`packages/pen/src/assets.ts:57`).
pub fn is_data_url(url: String) -> Result<bool, String> {
    Ok(url
        .get(..5)
        .is_some_and(|start| start.eq_ignore_ascii_case("data:")))
}

/// Port of `parseImportedImageURL` (`packages/pen/src/assets.ts:68`).
pub fn parse_imported_image_url(url: String) -> Result<Option<serde_json::Value>, String> {
    let Some(rest) = url.strip_prefix("pen-import:") else {
        return Ok(None);
    };
    Ok(match rest.find('/') {
        Some(slash) if slash > 0 => {
            Some(json!({ "alias": &rest[..slash], "url": &rest[slash + 1..] }))
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_paths_and_imports() {
        assert_eq!(
            icon_name("phosphor".into(), "x".into()),
            Ok(Some("ph:x".into()))
        );
        assert_eq!(icon_name("nope".into(), "x".into()), Ok(None));
        for key in js_object::OBJECT_PROTOTYPE_KEYS {
            assert!(
                matches!(icon_name(key.into(), "x".into()), Ok(Some(name)) if name.ends_with(":x"))
            );
        }
        assert_eq!(is_document_asset_path("a/b.png".into()), Ok(true));
        assert_eq!(is_document_asset_path("https://x".into()), Ok(false));
        assert_eq!(is_document_asset_path("a\\..\\b".into()), Ok(false));
        assert_eq!(is_data_url("DATA:x".into()), Ok(true));
        assert_eq!(
            parse_imported_image_url("pen-import:ui/a.png".into()),
            Ok(Some(json!({ "alias": "ui", "url": "a.png" })))
        );
        assert_eq!(parse_imported_image_url("pen-import:/a".into()), Ok(None));
        assert_eq!(
            icon_options("Material Symbols Sharp".into(), None),
            Ok(Some(json!({ "wght": 200 })))
        );
    }
}
