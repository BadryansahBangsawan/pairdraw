//! The Rust port of `packages/fig/src/node-change/text/`, with the paragraph helpers of
//! `packages/scene-graph/src/text/paragraphs.ts` it calls.
//!
//! The originals are typed, but run as plain JavaScript, so arguments of any shape reach them;
//! `jsv` holds what JavaScript does with such values.

#![forbid(unsafe_code)]

// The port lives in the shared `fig-import` crate, where `nodeChangeToProps` calls it too.
pub use fig_import::text::*;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn paragraphs_and_lengths() {
        let lines = json!([{ "lineType": "ORDERED_LIST", "indentationLevel": 9, "styleId": 2 },
            { "lineType": "PLAIN" }]);
        let overrides = json!([{ "styleID": 2, "paragraphSpacing": 8 }]);
        assert_eq!(
            import_paragraph_styles(Some(lines), overrides),
            Ok(vec![
                json!({ "listType": "ORDERED", "indentation": 5, "paragraphSpacing": 8 })
            ])
        );
        let raw = json!({ "value": 1.5, "units": "RAW" });
        assert_eq!(
            convert_line_height(Some(raw)),
            Ok(json!({ "value": 150, "unit": "PERCENT" }))
        );
        let auto = json!({ "value": 100, "units": "PERCENT" });
        assert_eq!(convert_line_height(Some(auto)), Ok(Value::Null));
        assert_eq!(
            figma_line_height(None),
            Ok(json!({ "value": 100, "units": "PERCENT" }))
        );
        assert_eq!(map_text_decoration(Some("x".into())), Ok("NONE".into()));
    }
}
