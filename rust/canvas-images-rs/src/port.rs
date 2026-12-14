//! The Rust port of `packages/core/src/canvas/images/`.

#![forbid(unsafe_code)]

/// Port of `hasImageAdjustments` (`packages/core/src/canvas/images/adjustments.ts:165`).
pub fn has_image_adjustments(filters: Option<serde_json::Value>) -> Result<bool, String> {
    Ok(canvas_pure::images::has_image_adjustments_value(
        filters.as_ref(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn basic_images() {
        assert_eq!(has_image_adjustments(None).ok(), Some(false));
        assert_eq!(
            has_image_adjustments(Some(json!({"exposure": 0.5}))).ok(),
            Some(true)
        );
    }
}
