//! `woff2.ts`: the signature test, and the sfnt a WOFF2 file decompresses to.

/// `wOF2`, the signature a WOFF2 file starts with.
const WOFF2_SIGNATURE: u32 = 0x774f_4632;

/// `isWOFF2`.
pub fn is_woff2(data: &[u8]) -> bool {
    data.len() >= 4 && u32::from_be_bytes([data[0], data[1], data[2], data[3]]) == WOFF2_SIGNATURE
}

/// `sfntFont`: WOFF2 decoded with Google's reference algorithm, every other file unchanged.
pub fn sfnt_font(data: Vec<u8>) -> Result<Vec<u8>, String> {
    if !is_woff2(&data) {
        return Ok(data);
    }
    wuff::decompress_woff2(&data).map_err(|error| format!("WOFF2 decode failed: {error:?}"))
}
