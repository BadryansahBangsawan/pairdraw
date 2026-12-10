//! The Rust port of `isTextContent` from `packages/design-jsx/src/text-content.ts`, with the
//! `isTreeNode` check from `packages/design-jsx/src/tree.ts` it reads.

#![forbid(unsafe_code)]

use js_value::JsValue;

/// `<Span>` and `<Paragraph>`, which are part of their text, not layers.
const TEXT_CONTENT_TYPES: [&str; 2] = ["text-span", "text-paragraph"];

/// The type of a tree node: an object with a string `type`, `props`, and an array `children`.
fn tree_node_type(x: &JsValue) -> Option<&[u16]> {
    let JsValue::Object(object) = x else {
        return None;
    };
    let Some(JsValue::String(kind)) = object.get("type") else {
        return None;
    };
    (object.contains_key("props") && matches!(object.get("children"), Some(JsValue::Array(_))))
        .then_some(kind.as_slice())
}

/// Port of `isTextContent` (`packages/design-jsx/src/text-content.ts:94`).
pub fn is_text_content(child: serde_json::Value) -> Result<bool, String> {
    let child = js_value::from_marker_json(&child.to_string())?;
    Ok(tree_node_type(&child).is_some_and(|kind| {
        TEXT_CONTENT_TYPES
            .iter()
            .any(|t| t.encode_utf16().eq(kind.iter().copied()))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_and_paragraphs_are_text_content() {
        let span = serde_json::json!({"type": "text-span", "props": {}, "children": []});
        assert_eq!(is_text_content(span), Ok(true));
        let frame = serde_json::json!({"type": "frame", "props": {}, "children": []});
        assert_eq!(is_text_content(frame), Ok(false));
        let no_children = serde_json::json!({"type": "text-span", "props": {}});
        assert_eq!(is_text_content(no_children), Ok(false));
        assert_eq!(is_text_content(serde_json::json!("text")), Ok(false));
    }
}
