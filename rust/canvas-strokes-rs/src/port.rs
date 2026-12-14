//! The Rust port of `packages/core/src/canvas/strokes/`.

#![forbid(unsafe_code)]

/// Port of `strokeAlignShare` (`packages/core/src/canvas/strokes/sides.ts:28`).
pub fn stroke_align_share(align: serde_json::Value) -> Result<f64, String> {
    Ok(canvas_pure::strokes::stroke_align_share_value(&align))
}

/// Port of `fittedDashPattern` (`packages/core/src/canvas/strokes/sides.ts:140`).
pub fn fitted_dash_pattern(
    length: f64,
    pattern: Vec<f64>,
) -> Result<Option<serde_json::Value>, String> {
    Ok(canvas_pure::strokes::fitted_dash_pattern_value(
        length, &pattern,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn basic_strokes() {
        assert_eq!(stroke_align_share(json!("OUTSIDE")).ok(), Some(1.0));
        assert!(
            fitted_dash_pattern(100.0, vec![10.0, 5.0])
                .ok()
                .flatten()
                .is_some()
        );
    }
}
