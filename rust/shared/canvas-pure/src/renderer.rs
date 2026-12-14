//! Port of `packages/core/src/canvas/renderer/effect-raster-cache.ts` pure helpers.

use crate::js_helpers::{js_max, js_min};

const MAX_EFFECT_RASTER_ENTRY_PIXELS: f64 = 1_000_000.0;
const MIN_EFFECT_RASTER_SCALE: f64 = 1.0;
const MAX_EFFECT_RASTER_SCALE: f64 = 4.0;
const EFFECT_RASTER_SCALE_STEP: f64 = 0.25;
const MIN_REUSABLE_SCALE_RATIO: f64 = 0.85;
const MAX_REUSABLE_SCALE_RATIO: f64 = 1.25;

/// `effectRasterScale` (`renderer/effect-raster-cache.ts:35`).
pub fn effect_raster_scale(target_scale: f64) -> f64 {
    let quantized = (target_scale / EFFECT_RASTER_SCALE_STEP).ceil() * EFFECT_RASTER_SCALE_STEP;
    js_min(
        MAX_EFFECT_RASTER_SCALE,
        js_max(MIN_EFFECT_RASTER_SCALE, quantized),
    )
}

/// `effectRasterScaleMatches` (`renderer/effect-raster-cache.ts:40`).
pub fn effect_raster_scale_matches(cached_scale: f64, target_scale: f64) -> bool {
    let ratio = cached_scale / target_scale;
    (MIN_REUSABLE_SCALE_RATIO..=MAX_REUSABLE_SCALE_RATIO).contains(&ratio)
}

/// `canCacheEffectRaster` (`renderer/effect-raster-cache.ts:45`).
pub fn can_cache_effect_raster(width: f64, height: f64, scale: f64) -> bool {
    width > 0.0
        && height > 0.0
        && (width * scale).ceil() * (height * scale).ceil() <= MAX_EFFECT_RASTER_ENTRY_PIXELS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_cache_helpers() {
        assert_eq!(effect_raster_scale(0.5), 1.0);
        assert_eq!(effect_raster_scale(1.1), 1.25);
        assert_eq!(effect_raster_scale(5.0), 4.0);
        assert!(effect_raster_scale_matches(2.0, 2.0));
        assert!(!effect_raster_scale_matches(1.6, 2.0));
        assert!(can_cache_effect_raster(100.0, 100.0, 2.0));
        assert!(!can_cache_effect_raster(2000.0, 2000.0, 1.0));
    }
}
