//! The Rust port of `packages/scene-graph/src/export-scale.ts`.

#![forbid(unsafe_code)]

const MIN_EXPORT_SCALE: f64 = 0.01;
const MAX_EXPORT_SCALE: f64 = 1024.0;

/// Port of `clampExportScale` (`packages/scene-graph/src/export-scale.ts:9`): `Math.min` and
/// `Math.max` pass NaN through, which `f64::clamp` does too.
pub fn clamp_export_scale(scale: f64) -> Result<f64, String> {
    Ok(scale.clamp(MIN_EXPORT_SCALE, MAX_EXPORT_SCALE))
}

/// Port of `isValidExportScale` (`packages/scene-graph/src/export-scale.ts:14`).
pub fn is_valid_export_scale(scale: f64) -> Result<bool, String> {
    Ok(scale.is_finite() && (MIN_EXPORT_SCALE..=MAX_EXPORT_SCALE).contains(&scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_clamp_and_validate() {
        assert!(clamp_export_scale(f64::NAN).is_ok_and(f64::is_nan));
        assert_eq!(clamp_export_scale(0.0), Ok(0.01));
        assert_eq!(clamp_export_scale(5000.0), Ok(1024.0));
        assert_eq!(is_valid_export_scale(1024.0), Ok(true));
        assert_eq!(is_valid_export_scale(f64::INFINITY), Ok(false));
    }
}
