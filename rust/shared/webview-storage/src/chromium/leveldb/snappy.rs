use super::super::error;
use crate::ReadError;

/// Snappy's densest element makes 64 bytes of 3, so a longer claim is a lie about the size.
const DENSEST: usize = 22;

pub fn decompress(compressed: &[u8]) -> Result<Vec<u8>, ReadError> {
    let broken = |cause| ReadError::new(format!("compressed data is damaged: {cause}"));
    let length = snap::raw::decompress_len(compressed).map_err(broken)?;
    if length / DENSEST > compressed.len() {
        return error("compressed data claims an impossible size");
    }
    snap::raw::Decoder::new()
        .decompress_vec(compressed)
        .map_err(broken)
}
