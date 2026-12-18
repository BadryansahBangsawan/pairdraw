//! The Rust port of `packages/core/src/io/formats/code/`: the functions live in the shared `core-code-format` crate, which the
//! editor's Rust reader also uses.

#![forbid(unsafe_code)]

pub use core_code_format::{code_stylesheet, detect_code_text};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detects_markup_kinds() {
        let detect = |s: &str| detect_code_text(s.into());
        assert_eq!(detect("<div class=\"a\">x</div>"), Ok(Some("html".into())));
        assert_eq!(
            detect("<div className=\"a\">x</div>"),
            Ok(Some("jsx".into()))
        );
        assert_eq!(
            detect("const A = () => <div>hi</div>"),
            Ok(Some("jsx".into()))
        );
        assert_eq!(detect("text <b>bold</b> text"), Ok(None));
        assert_eq!(detect("plain"), Ok(None));
    }

    #[test]
    fn drops_imports() {
        assert_eq!(
            code_stylesheet(vec![
                Some("\n  @import a;\nb{}".into()),
                None,
                Some("@importx".into())
            ]),
            Ok(json!({ "css": "\nb{}\n@importx", "importsDropped": 1.0 }))
        );
    }
}
