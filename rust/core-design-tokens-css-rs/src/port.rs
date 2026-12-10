//! The Rust port of the plain-value helpers of `packages/core/src/io/formats/design-tokens/css/`.
//!
//! Everything that takes a `SceneGraph` or a parsed token value stays in TypeScript, and so does
//! `formatCSSColor`, whose `colorToCSS` is ported only in the napi crate `sg-color-rs`.

#![forbid(unsafe_code)]

/// Port of `namesFont` (`packages/core/src/io/formats/design-tokens/css/values.ts:173`).
pub fn names_font(name: String) -> Result<bool, String> {
    Ok(name == "font" || name.starts_with("font-") || name.ends_with("-font"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fonts() {
        assert_eq!(names_font("font-sans".into()), Ok(true));
        assert_eq!(names_font("heading-font".into()), Ok(true));
        assert_eq!(names_font("fonts".into()), Ok(false));
    }
}
