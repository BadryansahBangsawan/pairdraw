//! The Rust port of `packages/scene-graph/src/shape-with-text/`: the two size helpers that take
//! plain numbers.

#![forbid(unsafe_code)]

/// JS `Math.min`: NaN if any argument is NaN, and `-0` below `0`.
fn js_min(values: &[f64]) -> f64 {
    values.iter().fold(f64::INFINITY, |low, &v| {
        if low.is_nan() || v.is_nan() {
            f64::NAN
        } else if v < low || (v == low && v.is_sign_negative()) {
            v
        } else {
            low
        }
    })
}

/// Port of `databaseCap` (`packages/scene-graph/src/shape-with-text/fit.ts:4`).
pub fn database_cap(w: f64, h: f64) -> Result<f64, String> {
    Ok(js_min(&[24.0, h * 0.25, w * 0.25]))
}

/// Port of `parallelogramSlant` (`packages/scene-graph/src/shape-with-text/geometry.ts:142`).
pub fn parallelogram_slant(w: f64, h: f64) -> Result<f64, String> {
    Ok(js_min(&[h * 0.43, w * 0.45]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_math_min() {
        assert_eq!(database_cap(400.0, 400.0), Ok(24.0));
        assert_eq!(parallelogram_slant(100.0, 100.0), Ok(43.0));
        assert!(database_cap(f64::NAN, 1.0).is_ok_and(f64::is_nan));
        assert!(parallelogram_slant(0.0, -0.0).is_ok_and(|v| v == 0.0 && v.is_sign_negative()));
    }
}
