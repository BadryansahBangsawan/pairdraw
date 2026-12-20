//! `prepareImageForService` (`src/app/editor/image-ai/prepare.ts`): scales an image down to fit
//! 2048 px on its longer side and re-encodes PNG, keeping transparency. CanvasKit work sits behind
//! [`ImagePrepareEngine`]; the renderer implements it in the app.

use crate::js::round_js;

/// Images services answer at about 1–2 megapixels, so a larger upload only costs time.
pub const IMAGE_AI_MAX_DIMENSION: i64 = 2048;

/// `fitWithin`: scales down to fit `max_dimension` on its longer side, never up.
pub fn fit_within(width: i64, height: i64, max_dimension: i64) -> (i64, i64) {
    let longest = width.max(height);
    if longest <= max_dimension {
        return (width, height);
    }
    let scale = max_dimension as f64 / longest as f64;
    let target_width = (round_js(width as f64 * scale) as i64).max(1);
    let target_height = (round_js(height as f64 * scale) as i64).max(1);
    (target_width, target_height)
}

/// What CanvasKit supplies to `prepareImageForService`.
pub trait ImagePrepareEngine {
    /// `ck.MakeImageFromEncoded(bytes)` decoded size, or `None` when undecodable.
    fn decode_size(&mut self, bytes: &[u8]) -> Option<(i64, i64)>;
    /// Make a surface of `width` × `height`, draw the decoded image into it with the linear filter
    /// on a transparent canvas, flush, snapshot, encode PNG (quality 100), and clean up. `None`
    /// when the surface cannot be made or encoding fails.
    fn resize_png(&mut self, bytes: &[u8], width: i64, height: i64) -> Option<Vec<u8>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedImage {
    pub png: Vec<u8>,
    pub width: i64,
    pub height: i64,
}

/// `prepareImageForService`: null when the image cannot be decoded, sized, or encoded.
pub fn prepare_image_for_service(
    engine: &mut dyn ImagePrepareEngine,
    bytes: &[u8],
) -> Option<PreparedImage> {
    let (source_width, source_height) = engine.decode_size(bytes)?;
    let (width, height) = fit_within(source_width, source_height, IMAGE_AI_MAX_DIMENSION);
    if width <= 0 || height <= 0 {
        return None;
    }
    let png = engine.resize_png(bytes, width, height)?;
    if png.is_empty() {
        return None;
    }
    Some(PreparedImage { png, width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_within_scales_only_down() {
        assert_eq!(fit_within(1024, 768, 2048), (1024, 768));
        assert_eq!(fit_within(4096, 2048, 2048), (2048, 1024));
        assert_eq!(fit_within(3000, 4000, 2048), (1536, 2048));
        assert_eq!(fit_within(1, 5000, 2048), (1, 2048));
    }
}
