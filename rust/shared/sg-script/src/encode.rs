//! Output text with the markers of `core/codec.ts`: `{"$undefined":true}`, `{"$num":"NaN"}`, ...

use scene_graph::scene::{Flags, ParentArg};
use scene_graph::types::{Field, JsString, NodePatch, encode_node_patch};

/// `JSON.stringify(text)`.
pub fn enc_str(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    enc_units(&units)
}

pub fn enc_units(units: &[u16]) -> String {
    let mut out = Vec::new();
    js_json::quote(units, &mut out);
    String::from_utf16_lossy(&out)
}

/// `encode(string)`.
pub fn enc_js(text: &JsString) -> String {
    enc_units(&text.0)
}

/// `encode(number)`: NaN, the infinities and -0 as markers.
pub fn enc_num(n: f64) -> String {
    if n.is_nan() {
        r#"{"$num":"NaN"}"#.into()
    } else if n == f64::INFINITY {
        r#"{"$num":"Infinity"}"#.into()
    } else if n == f64::NEG_INFINITY {
        r#"{"$num":"-Infinity"}"#.into()
    } else if n == 0.0 && n.is_sign_negative() {
        r#"{"$num":"-0"}"#.into()
    } else {
        js_json::number_to_string(n)
    }
}

pub const UNDEFINED: &str = r#"{"$undefined":true}"#;

/// `encode(node.parentId)`.
pub fn enc_parent(parent: &ParentArg) -> String {
    match parent {
        Field::Value(Some(id)) => enc_js(id),
        Field::Value(None) => "null".into(),
        Field::Absent | Field::Undefined => UNDEFINED.into(),
    }
}

/// `encode(node.id)`.
pub fn enc_id_field(id: &Field<JsString>) -> String {
    match id {
        Field::Value(id) => enc_js(id),
        Field::Absent | Field::Undefined => UNDEFINED.into(),
    }
}

/// `encode(changes)` of a node patch, in the patch's own key order.
pub fn enc_patch(patch: &NodePatch) -> String {
    encode_node_patch(patch)
}

/// `encode(list of ids)`.
pub fn enc_ids<'a>(ids: impl IntoIterator<Item = &'a JsString>) -> String {
    let items: Vec<String> = ids.into_iter().map(enc_js).collect();
    format!("[{}]", items.join(","))
}

/// The scope getters true at a delivery, as `flags()` writes them (core.ts:213).
pub fn flags_text(flags: Flags) -> String {
    let mut out = String::new();
    for (on, letter) in [
        (flags.layout, 'L'),
        (flags.derived_layout, 'D'),
        (flags.imported_state, 'I'),
        (flags.component_derived, 'C'),
        (flags.source_metadata, 'S'),
    ] {
        if on {
            out.push(letter);
        }
    }
    out
}
