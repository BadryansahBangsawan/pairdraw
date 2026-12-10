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
    Field, JsMap, JsString, KeyOrder, Record, Slot, Unknown, Val, read_spelled, spell_units,
};

/// A whole node from marker JSON text, as `checkNode` accepts it.
pub fn decode_node(text: &str) -> Result<SceneNode, String> {
    generated::decode_node(Val::parse(text)?)
}

/// A partial node from marker JSON text, as `checkNodeFields` accepts it.
pub fn decode_node_patch(text: &str) -> Result<NodePatch, String> {
    generated::decode_node_patch(Val::parse(text)?)
}

/// The node's canonical text (`canonicalNode`).
pub fn encode_node(node: &SceneNode) -> String {
    let mut out = Vec::new();
    generated::encode_node(node, &mut out);
    String::from_utf16_lossy(&out)
}

/// The patch as marker JSON in its own key order (`canonicalNodeFields`).
pub fn encode_node_patch(patch: &NodePatch) -> String {
    let mut out = Vec::new();
    generated::encode_node_patch(patch, &mut out);
    String::from_utf16_lossy(&out)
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
