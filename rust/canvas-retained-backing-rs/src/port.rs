//! The Rust port of `packages/core/src/canvas/renderer/retained-backing/`.

#![forbid(unsafe_code)]

/// Port of `clamp` (`packages/core/src/canvas/renderer/retained-backing/timing.ts:1`).
pub fn clamp(value: f64, min: f64, max: f64) -> Result<f64, String> {
    Ok(canvas_pure::retained_backing::clamp(value, min, max))
}

/// Port of `smoothAverage` (`packages/core/src/canvas/renderer/retained-backing/timing.ts:5`).
pub fn smooth_average(previous: f64, next: f64, weight: Option<f64>) -> Result<f64, String> {
    Ok(canvas_pure::retained_backing::smooth_average(
        previous, next, weight,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_timing() {
        assert_eq!(clamp(5.0, 0.0, 10.0).ok(), Some(5.0));
        assert_eq!(smooth_average(10.0, 20.0, Some(0.5)).ok(), Some(15.0));
    }
}
