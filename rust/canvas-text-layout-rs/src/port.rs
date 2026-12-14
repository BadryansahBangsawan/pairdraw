//! The Rust port of `packages/core/src/canvas/text/layout/`.

#![forbid(unsafe_code)]

/// Port of `allSame` (`packages/core/src/canvas/text/layout/lines.ts:122`).
pub fn all_same(values: Vec<f64>) -> Result<bool, String> {
    Ok(canvas_pure::text_layout::all_same(&values))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_text_layout() {
        assert_eq!(all_same(vec![10.0, 10.005]).ok(), Some(true));
        assert_eq!(all_same(vec![10.0, 10.5]).ok(), Some(false));
    }
}
