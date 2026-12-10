//! The Rust port of `packages/core/src/io/formats/raster/`: `exportRenderScale`, the one export
//! that takes plain values. Rendering, codecs and graph preparation stay in TypeScript.

#![forbid(unsafe_code)]

/// `SUPERSAMPLE_PIXELS` (`render.ts`): intermediate pixels above which 2x supersampling stops.
const SUPERSAMPLE_PIXELS: f64 = 150_000_000.0;

/// Port of `exportRenderScale` (`packages/core/src/io/formats/raster/render.ts:41`).
pub fn export_render_scale(width: f64, height: f64) -> Result<f64, String> {
    Ok(if width * height * 4.0 <= SUPERSAMPLE_PIXELS {
        2.0
    } else {
        1.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supersamples_within_the_budget() {
        assert_eq!(export_render_scale(6250.0, 6000.0), Ok(2.0));
        assert_eq!(export_render_scale(6250.0, 6001.0), Ok(1.0));
        assert_eq!(export_render_scale(f64::NAN, 1.0), Ok(1.0));
    }
}
