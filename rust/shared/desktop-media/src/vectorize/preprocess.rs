//! Vectorize image preparation (`packages/core/src/vector/vectorize/preprocess.ts`): the pure
//! dimension clamp plus the decode/resize orchestration behind a renderer trait.

pub const MIN_DIMENSION: f64 = 256.0;
pub const MAX_DIMENSION: f64 = 4096.0;
pub const MAX_MEGAPIXELS: f64 = 16_000_000.0;
pub const MAX_BYTES: usize = 5 * 1024 * 1024;

use crate::js::round_js;

/// `clampDimensions`: raise the short side to 256, cap the long side at 4096, cap at 16 MP.
pub fn clamp_dimensions(width: f64, height: f64) -> (f64, f64) {
    let mut w = width;
    let mut h = height;
    let min_dim = w.min(h);
    if min_dim > 0.0 && min_dim < MIN_DIMENSION {
        let scale = MIN_DIMENSION / min_dim;
        w = round_js(w * scale);
        h = round_js(h * scale);
    }
    let max_dim = w.max(h);
    if max_dim > MAX_DIMENSION {
        let scale = MAX_DIMENSION / max_dim;
        w = round_js(w * scale);
        h = round_js(h * scale);
    }
    if w * h > MAX_MEGAPIXELS {
        let scale = (MAX_MEGAPIXELS / (w * h)).sqrt();
        w = round_js(w * scale).max(1.0);
        h = round_js(h * scale).max(1.0);
    }
    (w, h)
}

/// What the renderer (CanvasKit/Skia) supplies for `preprocessForVectorize`.
pub trait VectorizeImageEngine {
    /// `ck.MakeImageFromEncoded(bytes)` decoded size, or `None` when it cannot decode.
    fn decode_size(&mut self, bytes: &[u8]) -> Option<(f64, f64)>;
    /// Encode the decoded image as PNG at its original size.
    fn encode_source_png(&mut self, bytes: &[u8]) -> Option<Vec<u8>>;
    /// Draw the decoded image into a new surface of `width` × `height` and encode PNG.
    fn resize_png(&mut self, bytes: &[u8], width: f64, height: f64) -> Option<Vec<u8>>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreprocessedImage {
    pub png_bytes: Vec<u8>,
    pub original_width: f64,
    pub original_height: f64,
    pub width: f64,
    pub height: f64,
}

/// `preprocessForVectorize`: decodes, clamps dimensions, re-encodes PNG, and rejects empty or
/// larger-than-5 MiB results.
pub fn preprocess_for_vectorize(
    engine: &mut dyn VectorizeImageEngine,
    bytes: &[u8],
) -> Option<PreprocessedImage> {
    let (original_width, original_height) = engine.decode_size(bytes)?;
    if original_width <= 0.0 || original_height <= 0.0 {
        return None;
    }
    let (width, height) = clamp_dimensions(original_width, original_height);
    let png_bytes = if width == original_width && height == original_height {
        engine.encode_source_png(bytes)?
    } else {
        engine.resize_png(bytes, width, height)?
    };
    if png_bytes.is_empty() || png_bytes.len() > MAX_BYTES {
        return None;
    }
    Some(PreprocessedImage {
        png_bytes,
        original_width,
        original_height,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_raises_small_and_caps_large() {
        assert_eq!(clamp_dimensions(100.0, 50.0), (512.0, 256.0));
        assert_eq!(clamp_dimensions(8000.0, 4000.0), (4096.0, 2048.0));
        assert_eq!(clamp_dimensions(1024.0, 1024.0), (1024.0, 1024.0));
    }
}
