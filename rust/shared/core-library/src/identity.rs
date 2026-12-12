//! `packages/core/src/library/identity.ts`: what a library ID and an asset key may be.

/// `isValidLibraryAssetKey`: a non-empty key under 257 characters that starts with an ASCII
/// letter or digit and otherwise holds only letters, digits and `._:/-`.
pub fn is_valid_asset_key(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && chars.take(256).count() <= 255
        && value
            .chars()
            .skip(1)
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '/' | '-'))
}

/// `assertLibraryAssetKey`.
pub fn assert_asset_key(value: &str) -> Result<(), String> {
    if is_valid_asset_key(value) {
        Ok(())
    } else {
        Err(format!("Invalid library asset key: {value}"))
    }
}
