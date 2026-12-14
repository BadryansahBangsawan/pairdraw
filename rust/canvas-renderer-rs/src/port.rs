//! The Rust port of `packages/core/src/canvas/renderer/`.

#![forbid(unsafe_code)]

/// Port of `effectRasterScale` (`packages/core/src/canvas/renderer/effect-raster-cache.ts:35`).
pub fn effect_raster_scale(target_scale: f64) -> Result<f64, String> {
    Ok(canvas_pure::renderer::effect_raster_scale(target_scale))
}

/// Port of `effectRasterScaleMatches` (`packages/core/src/canvas/renderer/effect-raster-cache.ts:40`).
pub fn effect_raster_scale_matches(cached_scale: f64, target_scale: f64) -> Result<bool, String> {
    Ok(canvas_pure::renderer::effect_raster_scale_matches(
        cached_scale,
        target_scale,
    ))
}

/// Port of `canCacheEffectRaster` (`packages/core/src/canvas/renderer/effect-raster-cache.ts:45`).
pub fn can_cache_effect_raster(width: f64, height: f64, scale: f64) -> Result<bool, String> {
    Ok(canvas_pure::renderer::can_cache_effect_raster(
        width, height, scale,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_renderer() {
        assert_eq!(effect_raster_scale(1.1).ok(), Some(1.25));
        assert_eq!(effect_raster_scale_matches(2.0, 2.0).ok(), Some(true));
        assert_eq!(can_cache_effect_raster(100.0, 100.0, 2.0).ok(), Some(true));
    }
}
