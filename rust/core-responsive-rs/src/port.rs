//! The Rust port of `packages/core/src/tools/analyze/responsive/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

/// The narrower widths a responsive frame is rendered at (`NARROW_WIDTHS`).
const NARROW_WIDTHS: [f64; 2] = [375.0, 768.0];
/// Below this a narrow render is not worth it (`MIN_NARROW_WIDTH`).
const MIN_NARROW_WIDTH: f64 = 240.0;

/// `Math.round(x)`: halves round toward +Infinity.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    if (-0.5..0.0).contains(&x) {
        return -0.0;
    }
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// Port of `widthVariants` (`packages/core/src/tools/analyze/responsive/widths.ts:31`).
pub fn width_variants(frame_width: f64) -> Result<Vec<f64>, String> {
    let own = js_round(frame_width);
    Ok(NARROW_WIDTHS
        .into_iter()
        .filter(|width| *width >= MIN_NARROW_WIDTH && *width < own)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_narrower_widths() {
        assert_eq!(width_variants(1440.0), Ok(vec![375.0, 768.0]));
        assert_eq!(width_variants(768.4), Ok(vec![375.0]));
        assert_eq!(width_variants(768.5), Ok(vec![375.0, 768.0]));
        assert_eq!(width_variants(375.0), Ok(vec![]));
        assert_eq!(width_variants(f64::NAN), Ok(vec![]));
    }
}
