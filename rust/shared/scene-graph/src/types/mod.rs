//! The typed node model of ADR-029: `SceneNode` and every type it reaches, generated from
//! `rust/parity/scene-graph/types/table.json` (itself read from `packages/scene-graph/src/types.ts`).
//!
//! - [`decode_node`] and [`decode_node_patch`] read marker JSON (the bindings' `{"$num": ...}`,
//!   `{"$map": ...}` markers) and fail with exactly the error strings of the TS checker
//!   `rust/parity/scene-graph/types/check.ts` (`InvalidField: fills[0].color.r: expected number`).
//! - [`encode_node`] writes `canonicalNode`'s text and [`encode_node_patch`] `canonicalNodeFields`'.
//!
//! Strings are UTF-16 ([`JsString`]); every node field is a three-state [`Field`]; records keep
//! JavaScript key order ([`Record`]), and vector regions their stored key order ([`KeyOrder`]);
//! `unknown` payloads are [`js_json::Json`] behind a [`Slot`], and one that holds `undefined`, a
//! `Map`, a `Set` or bytes inside fails with `Unsupported`.

mod generated;
pub mod value;

pub use generated::*;
pub use value::{
    Field, JsMap, JsString, KeyOrder, OrderedLength, Record, Shared, Slot, TextLengthOrders,
    Unknown, Val, read_spelled, spell_units,
};

/// A value a `string | null` field cannot hold (a plugin may store a number, as TS keeps it)
/// lives in that field's string as this prefix and marker JSON.
pub const RAW_FIELD_PREFIX: &str = "\u{0}raw:";

/// `value` as the string a `string | null` field holds when it has to keep it as given.
pub fn raw_field_string(value: &js_value::JsValue) -> JsString {
    JsString(
        format!("{RAW_FIELD_PREFIX}{}", js_value::to_marker_json(value))
            .encode_utf16()
            .collect(),
    )
}

/// The value such a field holds, when it holds one rather than a string.
pub fn raw_field_value(text: &JsString) -> Option<js_value::JsValue> {
    let text = String::from_utf16_lossy(&text.0);
    let rest = text.strip_prefix(RAW_FIELD_PREFIX)?;
    js_value::from_marker_json(rest).ok()
}

/// A whole node from marker JSON text, as `checkNode` accepts it.
pub fn decode_node(text: &str) -> Result<SceneNode, String> {
    generated::decode_node(Val::parse(text)?)
}

/// [`decode_node`] of marker JSON already in memory.
pub fn decode_node_json(json: js_json::Json) -> Result<SceneNode, String> {
    generated::decode_node(Val::revive(json))
}

/// A partial node from marker JSON text, as `checkNodeFields` accepts it.
pub fn decode_node_patch(text: &str) -> Result<NodePatch, String> {
    generated::decode_node_patch(Val::parse(text)?)
}

/// [`decode_node_patch`] of a value `JSON.parse` gave, or one built as it builds them.
pub fn decode_node_patch_json(json: js_json::Json) -> Result<NodePatch, String> {
    generated::decode_node_patch(Val::revive(json))
}

/// [`decode_node_patch`] of a value that is revived already, as [`Val::revive`] does it.
pub fn decode_node_patch_val(val: Val) -> Result<NodePatch, String> {
    generated::decode_node_patch(val)
}

/// The escaped JSON text of a string, as the generated encoder writes it.
fn quoted_string(text: &str) -> String {
    let mut out = Vec::new();
    value::enc_str(&JsString(text.encode_utf16().collect()), &mut out);
    String::from_utf16_lossy(&out)
}

/// Replaces a kept-as-given `textStyleId` string with the value it stores.
fn raw_text_style_id(text: String, sentinel: &JsString, raw: &js_value::JsValue) -> String {
    let from = format!(
        "\"textStyleId\":{}",
        quoted_string(&String::from_utf16_lossy(&sentinel.0))
    );
    let to = format!("\"textStyleId\":{}", js_value::to_marker_json(raw));
    text.replace(&from, &to)
}

/// The node's canonical text (`canonicalNode`).
pub fn encode_node(node: &SceneNode) -> String {
    let mut out = Vec::new();
    generated::encode_node(node, &mut out);
    let text = String::from_utf16_lossy(&out);
    match node
        .text_style_id
        .value()
        .and_then(|id| id.as_ref())
        .and_then(|id| raw_field_value(id).map(|raw| (id, raw)))
    {
        Some((sentinel, raw)) => raw_text_style_id(text, sentinel, &raw),
        None => text,
    }
}

/// The patch as marker JSON in its own key order (`canonicalNodeFields`).
pub fn encode_node_patch(patch: &NodePatch) -> String {
    let mut out = Vec::new();
    generated::encode_node_patch(patch, &mut out);
    let text = String::from_utf16_lossy(&out);
    for field in &patch.0 {
        if let NodeField::Textstyleid(Slot::Value(Some(sentinel))) = field
            && let Some(raw) = raw_field_value(sentinel)
        {
            return raw_text_style_id(text, sentinel, &raw);
        }
    }
    text
}

impl VectorNetwork {
    /// Rebuilds every region as `{ windingRule, loops }`, the key order TS's `cloneVectorNetwork`,
    /// `transformVectorNetwork` and `mergeVectorNetworks` write (vector-network.ts:34, :64, :89);
    /// `iconGlyph` hashes regions in their stored order (ADR-029, update 2026-12-10).
    pub fn rebuild_regions(&mut self) {
        for region in &mut self.regions {
            region.key_order = KeyOrder(vec!["windingRule", "loops"]);
        }
    }
}
