//! The Rust port of `packages/scene-graph/src/coordinate.ts`.

#![forbid(unsafe_code)]

/// Port of `isTranslationOnly` (`packages/scene-graph/src/coordinate.ts:280`).
pub fn is_translation_only(matrix: Vec<f64>) -> Result<bool, String> {
    // A missing entry reads as `undefined`, which equals neither 0 nor 1.
    let entry = |i: usize| matrix.get(i).copied().unwrap_or(f64::NAN);
    Ok(entry(0) == 1.0 && entry(1) == 0.0 && entry(3) == 0.0 && entry(4) == 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_translation() {
        assert_eq!(
            is_translation_only(vec![1.0, -0.0, 5.0, 0.0, 1.0]),
            Ok(true)
        );
        assert_eq!(is_translation_only(vec![1.0, 0.0, 0.0, 0.0]), Ok(false));
        assert_eq!(
            is_translation_only(vec![2.0, 0.0, 0.0, 0.0, 1.0]),
            Ok(false)
        );
    }
}
