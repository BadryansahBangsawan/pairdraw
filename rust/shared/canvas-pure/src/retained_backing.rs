//! Port of `packages/core/src/canvas/renderer/retained-backing/timing.ts`.

use crate::js_helpers::{js_max, js_min};

/// `clamp` (`retained-backing/timing.ts:1`).
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    js_min(max, js_max(min, value))
}

/// `smoothAverage` (`retained-backing/timing.ts:5`).
pub fn smooth_average(previous: f64, next: f64, weight: Option<f64>) -> f64 {
    let w = weight.unwrap_or(0.2);
    previous * (1.0 - w) + next * w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_helpers() {
        assert_eq!(clamp(5.0, 0.0, 10.0), 5.0);
        assert_eq!(clamp(-5.0, 0.0, 10.0), 0.0);
        assert_eq!(smooth_average(10.0, 20.0, Some(0.5)), 15.0);
    }
}
