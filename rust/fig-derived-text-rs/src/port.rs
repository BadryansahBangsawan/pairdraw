//! The Rust port of `packages/fig/src/node-change/derived-text/`: a record's saved glyphs as
//! scene glyphs, and an emoji glyph's fields. Building derived text data stays in TypeScript (see
//! the crate's README).
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads, spreads
//! and `for...of` do to them, so a malformed record fails, or passes through, where the original
//! does.

#![forbid(unsafe_code)]

// The port lives in the shared `fig-import` crate, where `nodeChangeToProps` calls it too.
pub use fig_import::derived_text::*;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn copies_emoji_fields() {
        let glyph = json!({ "emojiCodePoints": [128512], "emojiImageSet": "NOTO" });
        assert_eq!(
            emoji_glyph_fields(glyph),
            Ok(json!({ "emojiCodePoints": [128512], "emojiImageSet": "NOTO" }))
        );
        assert_eq!(
            emoji_glyph_fields(json!({ "emojiCodePoints": [] })),
            Ok(json!({}))
        );
        assert!(emoji_glyph_fields(Value::Null).is_err());
    }

    #[test]
    fn converts_glyphs_until_truncation() {
        let glyph = |x: f64| json!({ "commandsBlob": 0, "position": { "x": x, "y": 5 }, "fontSize": 10, "advance": 0.5 });
        let data = json!({ "glyphs": [glyph(0.0), glyph(1.0)], "truncationStartIndex": 1 });
        let out = convert_figma_derived_text_glyphs(data, json!([{ "$bytes": [1] }]), json!("ab"));
        assert_eq!(out.map(|g| g.len()), Ok(1));
        let missing = json!({ "glyphs": [glyph(0.0)] });
        assert_eq!(
            convert_figma_derived_text_glyphs(missing, json!([]), json!("a")),
            Ok(vec![])
        );
    }
}
