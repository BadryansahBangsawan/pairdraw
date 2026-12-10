//! The Rust port of `packages/fig/src/node-change/annotations.ts`: annotations, measurements and
//! annotation categories between `.fig` records and the scene graph.
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads, `??`,
//! `||` and `${}` do to them, so a malformed record fails, or passes through, where the original
//! does. Lookup tables read own keys only.

#![forbid(unsafe_code)]

// The port lives in the shared `fig-import` crate, where `nodeChangeToProps` calls it too.
pub use fig_import::annotations::*;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn reads_labels_and_properties() {
        let change =
            json!({ "label": "a", "properties": [{ "type": "FILL" }, { "type": "X" }, {}] });
        assert_eq!(
            annotation_from_change(change),
            Ok(
                json!({ "label": "a", "labelMarkdown": "a", "properties": ["fills"], "categoryId": null })
            )
        );
        assert!(annotation_from_change(Value::Null).is_err());
    }

    #[test]
    fn writes_label_v2_only_when_it_differs() {
        let one = json!({ "label": "a", "labelMarkdown": "a", "properties": ["opacity"], "categoryId": "1:2" });
        assert_eq!(
            annotation_to_change(one),
            Ok(
                json!({ "label": "a", "properties": [{ "type": "OPACITY" }], "categoryId": { "sessionID": 1, "localID": 2 } })
            )
        );
        let nan = json!({ "label": { "$num": "NaN" }, "labelMarkdown": 0, "properties": [] });
        assert_eq!(
            annotation_to_change(nan),
            Ok(json!({ "label": 0, "properties": [], "labelV2": { "$num": "NaN" } }))
        );
    }

    #[test]
    fn categories_round_trip() {
        let preset = json!({ "id": { "sessionID": 1, "localID": 2 }, "preset": "CONTENT" });
        assert_eq!(
            category_from_change(preset),
            Ok(
                json!({ "id": "1:2", "label": "Content", "color": "green", "isPreset": true, "customColor": null })
            )
        );
        let custom = json!({ "id": "3:4", "label": "Mine", "color": "red", "isPreset": false, "customColor": null });
        assert_eq!(
            category_to_change(custom),
            Ok(
                json!({ "id": { "sessionID": 3, "localID": 4 }, "preset": "NONE", "custom": { "color": "RED", "label": "Mine" } })
            )
        );
    }
}
