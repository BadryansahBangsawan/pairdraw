//! The Rust port of `packages/scene-graph/src/asset-keys.ts`: SHA-1 of the UTF-8 text, as
//! `@noble/hashes` computes it.

#![forbid(unsafe_code)]

use std::fmt::Write as _;

use sha1::{Digest, Sha1};

/// Largest part of a Figma GUID, which Figma reads as a signed 32-bit integer.
const MAX_GUID_PART: u32 = 0x7fff_ffff;

fn sha1(text: &str) -> [u8; 20] {
    Sha1::digest(text.as_bytes()).into()
}

/// Port of `derivedAssetKey` (`packages/scene-graph/src/asset-keys.ts:9`).
pub fn derived_asset_key(seed: String) -> Result<String, String> {
    Ok(sha1(&seed)
        .iter()
        .fold(String::with_capacity(40), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        }))
}

/// Port of `derivedAssetVersion` (`packages/scene-graph/src/asset-keys.ts:22`).
pub fn derived_asset_version(content: String) -> Result<String, String> {
    let digest = sha1(&content);
    let part = |at: usize| {
        u32::from_be_bytes([digest[at], digest[at + 1], digest[at + 2], digest[at + 3]])
            & MAX_GUID_PART
    };
    Ok(format!("{}:{}", part(0), part(4)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_sha1_hex() {
        assert_eq!(
            derived_asset_key("abc".into()),
            Ok("a9993e364706816aba3e25717850c26c9cd0d89d".into())
        );
        // a9993e36 & 0x7fffffff = 697908790, 4706816a = 1191608682.
        assert_eq!(
            derived_asset_version("abc".into()),
            Ok("697908790:1191608682".into())
        );
    }
}
