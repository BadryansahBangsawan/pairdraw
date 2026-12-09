//! The Rust port of `packages/fig/src/thumbnail.ts`.
//!
//! `isPNG` asks `imageHeader` (`packages/scene-graph/src/images.ts:109`), which asks `image-size`
//! 2.0.4. For bytes whose PNG signature sits at offsets 1..8 no other `image-size` detector claims
//! them before PNG, whatever the first byte, so the answer is PNG's own `validate` and
//! `calculate`: the `IHDR` chunk name (after a `CgBI` chunk for Apple's PNGs) and the size words
//! inside the bytes. Any value that is not a `Uint8Array` makes `image-size` throw, which
//! `imageHeader` turns into null. A small Node `Buffer` (under 4 KiB) sits in Node's shared
//! 8 KiB pool, so the size read past its end reads the pool and does not throw.

#![forbid(unsafe_code)]

const PNG_SIGNATURE: &[u8] = b"PNG\r\n\x1a\n";

/// The bytes of a `Uint8Array` argument and whether it is a pooled Node `Buffer`, or `None` for
/// any other value.
fn uint8_array(value: &serde_json::Value) -> Option<(Vec<u8>, bool)> {
    let object = value.as_object().filter(|o| o.len() == 1)?;
    let (items, buffer) = match (object.get("$bytes"), object.get("$buffer")) {
        (Some(items), _) => (items, false),
        (_, Some(items)) => (items, true),
        _ => return None,
    };
    let bytes: Vec<u8> = items
        .as_array()?
        .iter()
        .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()))
        .collect::<Option<_>>()?;
    let pooled = buffer && bytes.len() < 4096;
    Some((bytes, pooled))
}

/// `image-size`'s PNG detection and size read, without the values.
fn image_size_reads_png(bytes: &[u8], pooled: bool) -> bool {
    if bytes.get(1..8) != Some(PNG_SIGNATURE) {
        return false;
    }
    let fried = bytes.get(12..16) == Some(b"CgBI");
    let chunk = if fried { 28..32 } else { 12..16 };
    if bytes.get(chunk) != Some(b"IHDR") {
        return false;
    }
    // `readUInt32BE` builds a DataView at the offset, which throws past the end.
    let last_word = if fried { 36 } else { 20 };
    pooled || bytes.len() >= last_word + 4
}

/// Port of `isPNG` (`packages/fig/src/thumbnail.ts:51`).
pub fn is_png(bytes: serde_json::Value) -> Result<bool, String> {
    Ok(uint8_array(&bytes).is_some_and(|(b, pooled)| image_size_reads_png(&b, pooled)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(b: &[u8]) -> serde_json::Value {
        serde_json::json!({ "$bytes": b })
    }

    #[test]
    fn reads_the_ihdr_chunk() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend([0, 0, 1, 0, 0, 0, 0, 0x80]);
        assert_eq!(is_png(bytes(&png)), Ok(true));
        assert_eq!(is_png(bytes(&png[..23])), Ok(false));
        png[0] = 0;
        assert_eq!(is_png(bytes(&png)), Ok(true));
        png[12] = b'i';
        assert_eq!(is_png(bytes(&png)), Ok(false));
        assert_eq!(is_png(serde_json::Value::Null), Ok(false));
        png[12] = b'I';
        let short = serde_json::json!({ "$buffer": &png[..23] });
        assert_eq!(is_png(short), Ok(true));
    }
}
