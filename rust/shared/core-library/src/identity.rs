//! `packages/core/src/library/identity.ts`: what a library ID and an asset key may be.

use scene_graph::types::JsString;

fn matches_key(value: &str, extra: &[char], max_rest: usize) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let rest: Vec<char> = chars.collect();
    first.is_ascii_alphanumeric()
        && rest.len() <= max_rest
        && rest
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

/// `isValidLibraryId`: a non-empty id under 129 characters that starts with an ASCII letter or
/// digit and otherwise holds only letters, digits and `._:-`.
pub fn is_valid_library_id(value: &str) -> bool {
    matches_key(value, &['.', '_', ':', '-'], 127)
}

/// `isValidLibraryAssetKey`: a non-empty key under 257 characters that starts with an ASCII
/// letter or digit and otherwise holds only letters, digits and `._:/-`.
pub fn is_valid_asset_key(value: &str) -> bool {
    matches_key(value, &['.', '_', ':', '/', '-'], 255)
}

/// `isValidLibraryAssetKey`.
pub fn is_valid_library_asset_key(value: &str) -> bool {
    is_valid_asset_key(value)
}

/// `assertLibraryId`.
pub fn assert_library_id(value: &str) -> Result<(), String> {
    if is_valid_library_id(value) {
        Ok(())
    } else {
        Err(format!("Invalid library ID: {value}"))
    }
}

/// `assertLibraryAssetKey`.
pub fn assert_asset_key(value: &str) -> Result<(), String> {
    if is_valid_asset_key(value) {
        Ok(())
    } else {
        Err(format!("Invalid library asset key: {value}"))
    }
}

/// `libraryAssetIdentityKey(libraryId, assetKey)`.
pub fn library_asset_identity_key(library_id: &str, asset_key: &str) -> Result<String, String> {
    assert_library_id(library_id)?;
    assert_asset_key(asset_key)?;
    Ok(format!("{library_id}\u{0}{asset_key}"))
}

/// `isValidLibraryId` over a JS string.
pub fn is_valid_library_id_js(value: &JsString) -> bool {
    is_valid_library_id(&String::from_utf16_lossy(&value.0))
}

/// `isValidLibraryAssetKey` over a JS string.
pub fn is_valid_library_asset_key_js(value: &JsString) -> bool {
    is_valid_asset_key(&String::from_utf16_lossy(&value.0))
}
