//! `parseJSXAttributes` from `packages/design-jsx/src/attributes.ts`: each attribute of
//! `<Frame ${source} />` as written, or the `SyntaxError` message the TS function throws.
//!
//! The TS function reads a Lezer tree, and Lezer's error recovery is the behaviour callers see:
//! the diff tools refuse an input whose tree has an error node or a spread, and the recorded
//! recovery spans differ from what a hand scanner produces. So the parse runs on the real
//! `@lezer/javascript` package, pinned and vendored by `refresh-lezer.sh`, inside
//! `js_sandbox::lezer` — the same treatment `transform.ts` gives sucrase/acorn. The wrapper string is
//! `attributes.ts`'s own loop, verbatim.
//!
//! One wire limit: the sandbox input is a `str`, so a lone surrogate in `source` (which JSON can
//! carry) becomes U+FFFD. Nothing in the document pipeline produces one; the differential fuzz
//! skips them.

use js_sandbox::lezer;

/// One attribute as written: the name identifier and the full span, both UTF-16 code units.
pub struct AttributeSource {
    pub name: Vec<u16>,
    pub source: Vec<u16>,
}

/// `parseJSXAttributes(source)`: each attribute as written, or the thrown message.
pub fn parse_jsx_attributes(source: &[u16]) -> Result<Vec<AttributeSource>, String> {
    let text = String::from_utf16_lossy(source);
    Ok(lezer::parse_jsx_attributes(&text)?
        .into_iter()
        .map(|attribute| AttributeSource {
            name: attribute.name.encode_utf16().collect(),
            source: attribute.source.encode_utf16().collect(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn reads_names_and_values() {
        let attributes = parse_jsx_attributes(&units("w={200} bg=\"#fff\"")).expect("attributes");
        let spelled: Vec<(String, String)> = attributes
            .into_iter()
            .map(|attribute| {
                (
                    String::from_utf16_lossy(&attribute.name),
                    String::from_utf16_lossy(&attribute.source),
                )
            })
            .collect();
        assert_eq!(
            spelled,
            vec![
                ("w".to_owned(), "w={200}".to_owned()),
                ("bg".to_owned(), "bg=\"#fff\"".to_owned()),
            ]
        );
    }

    #[test]
    fn refuses_spreads() {
        assert!(
            matches!(
                parse_jsx_attributes(&units("{...s}")),
                Err(message) if message == "Invalid JSX attributes: {...s}"
            ),
            "a spread must be refused"
        );
    }

    #[test]
    fn recovers_like_lezer() {
        // A bare member name is read as two attributes, split at the dot, as the recorded TS
        // cases show (`{"source":"Switch.Root"}` gives `Switch`/`Switch.` and `Root`/`Root`).
        let attributes = parse_jsx_attributes(&units("Switch.Root")).expect("attributes");
        let spelled: Vec<(String, String)> = attributes
            .into_iter()
            .map(|attribute| {
                (
                    String::from_utf16_lossy(&attribute.name),
                    String::from_utf16_lossy(&attribute.source),
                )
            })
            .collect();
        assert_eq!(
            spelled,
            vec![
                ("Switch".to_owned(), "Switch.".to_owned()),
                ("Root".to_owned(), "Root".to_owned()),
            ]
        );
        // The same member name with a value is an error node, which the TS function throws on.
        assert!(parse_jsx_attributes(&units("Switch.Root={1}")).is_err());
    }
}
