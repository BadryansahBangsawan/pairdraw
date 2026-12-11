//! `packages/design-jsx/src/refs.ts`: the `ref()` handle and the layers a render marked with it.
//!
//! A `ref()` handle is a symbol-keyed frozen object in TS, which JSON cannot carry; the tree seam
//! carries it as `{"$ref": "<id>"}`, one id per handle. The TS driver revives each id into one
//! cached handle, so two `$ref` markers with the same id are the same layer reference, as
//! `ref={card}` and `of={card}` are.

use js_value::JsValue;
use scene_graph::types::JsString;

/// The marker key a `ref()` handle crosses the tree seam as.
pub const REF_MARKER: &str = "$ref";

/// `isLayerRef(value)`: the id the `$ref` marker carries, or `None` for anything else.
pub fn layer_ref_of(value: &JsValue) -> Option<String> {
    let JsValue::Object(object) = value else {
        return None;
    };
    match object.get(REF_MARKER) {
        Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// The layers a render marked with `ref={…}`, for the elements that refer to them (`LayerRefs`).
#[derive(Default)]
pub struct LayerRefs {
    /// The warnings `mark` collected, in the order it saw them.
    pub warnings: Vec<String>,
    /// One layer per handle id: its node id and name, in first-marked order.
    layers: Vec<(String, JsString, String)>,
}

impl LayerRefs {
    /// `mark(value, node)`: marks `node_id` with the `ref` prop its element passed, if any.
    pub fn mark(&mut self, value: Option<&JsValue>, node_id: &JsString, node_name: &str) {
        let Some(value) = value else {
            return;
        };
        let Some(handle) = layer_ref_of(value) else {
            self.warnings.push(format!(
                "ref on \"{node_name}\" is not a ref() and is ignored."
            ));
            return;
        };
        if let Some((_, _, first_name)) = self.layers.iter().find(|(id, _, _)| *id == handle) {
            self.warnings.push(format!(
                "One ref() marks both \"{first_name}\" and \"{node_name}\"; it refers to \"{first_name}\"."
            ));
            return;
        }
        self.layers
            .push((handle, node_id.clone(), node_name.to_owned()));
    }

    /// The id of the layer the handle marks, if one does (`layerOf`).
    pub fn layer_of(&self, value: &JsValue) -> Option<JsString> {
        let handle = layer_ref_of(value)?;
        self.layers
            .iter()
            .find(|(id, _, _)| *id == handle)
            .map(|(_, node, _)| node.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use js_value::JsObject;

    fn handle(id: &str) -> JsValue {
        let mut object = JsObject::new();
        object.insert(REF_MARKER, JsValue::String(id.encode_utf16().collect()));
        JsValue::Object(object)
    }

    #[test]
    fn marks_each_handle_once() {
        let mut refs = LayerRefs::default();
        refs.mark(Some(&handle("card")), &JsString::from("0:3"), "Card holder");
        refs.mark(Some(&handle("card")), &JsString::from("0:4"), "Other");
        assert_eq!(refs.layer_of(&handle("card")), Some(JsString::from("0:3")));
        assert_eq!(
            refs.warnings,
            vec![
                "One ref() marks both \"Card holder\" and \"Other\"; it refers to \"Card holder\"."
            ]
        );
    }

    #[test]
    fn ignores_or_warns_on_non_refs() {
        let mut refs = LayerRefs::default();
        refs.mark(None, &JsString::from("0:3"), "A");
        assert!(refs.warnings.is_empty());
        refs.mark(
            Some(&JsValue::String("card".encode_utf16().collect())),
            &JsString::from("0:3"),
            "A",
        );
        assert_eq!(
            refs.warnings,
            vec!["ref on \"A\" is not a ref() and is ignored."]
        );
    }
}
