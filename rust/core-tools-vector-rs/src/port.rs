//! The Rust port of `boundedRasterScale` from `packages/core/src/tools/vector/`.
//!
//! `parseVectorNetworkJSON` stays in TypeScript: it needs `validateVectorNetwork`, which is ported
//! only inside the napi crate `vector-network-rs`, and Valibot's issue messages. The tools and the
//! vectorizer registry take functions and stay in TypeScript too.

#![forbid(unsafe_code)]

/// `Math.max(a, b)`: NaN wins, and `+0` is larger than `-0`.
fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)`: NaN wins, and `-0` is smaller than `+0`.
fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// Port of `boundedRasterScale` (`packages/core/src/tools/vector/export.ts:58`).
pub fn bounded_raster_scale(
    width: f64,
    height: f64,
    scale: f64,
    max_edge: f64,
) -> Result<f64, String> {
    let longest_edge = max(width, height);
    Ok(if longest_edge > 0.0 {
        min(scale, max_edge / longest_edge)
    } else {
        0.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_fits_the_longest_edge() {
        assert_eq!(bounded_raster_scale(100.0, 50.0, 4.0, 200.0), Ok(2.0));
        assert_eq!(bounded_raster_scale(0.0, 0.0, 4.0, 200.0), Ok(0.0));
        assert!(min(0.0, -0.0).is_sign_negative());
        assert!(max(-0.0, 0.0).is_sign_positive());
    }
}
