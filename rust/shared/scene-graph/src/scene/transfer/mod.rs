//! Cross-document transfer (`transfer/`, slice S7): [`prepare_graph_transfer`],
//! [`apply_graph_transfer`], [`remove_graph_transfer`], [`capture_transferred_state`],
//! [`prepare_node_transfer`], [`prepare_variable_transfer`], and [`remap_copied_references`].

mod apply;
mod copied;
mod nodes;
mod plan;
mod variables;

use indexmap::IndexMap;

use super::GraphResult;
use super::images::Images;
use crate::types::{JsString, NodePatch};

pub use self::apply::{
    apply_graph_transfer, capture_transferred_state, remove_graph_transfer,
    validate_transfer_references,
};
pub use self::copied::remap_copied_references;
pub use self::nodes::{
    NodeTransferReferences, clone_node_props_for_transfer, prepare_node_transfer,
    remap_instance_override_state, remap_style_run_references, semantic_transfer_references,
    style_run_references,
};
pub use self::plan::{GraphTransferInput, prepare_graph_transfer};
pub use self::variables::{
    VariableTransferReferences, map_variable_value_references, prepare_variable_transfer,
    variable_identity_references,
};

use super::variables::{Collection, Variable};

/// One node entry inside a [`GraphTransferPlan`].
#[derive(Clone, Debug)]
pub struct TransferNode {
    pub id: JsString,
    pub type_: JsString,
    pub parent_id: JsString,
    pub props: NodePatch,
}

/// `GraphTransferPlan` (`transfer/apply.ts:9`, return type of `prepareGraphTransfer`).
#[derive(Clone, Debug)]
pub struct GraphTransferPlan {
    pub node_ids: IndexMap<JsString, JsString>,
    pub root_ids: Vec<JsString>,
    pub dependency_page_ids: Vec<JsString>,
    pub nodes: Vec<TransferNode>,
    pub variables: Vec<Variable>,
    pub collections: Vec<Collection>,
    pub active_modes: IndexMap<JsString, JsString>,
    pub images: Images,
}

/// `requireTransferReference(ids, id, kind)` (`transfer/references.ts:1`).
pub fn require_transfer_reference(
    ids: &IndexMap<JsString, JsString>,
    id: &JsString,
    kind: &str,
) -> GraphResult<JsString> {
    ids.get(id)
        .cloned()
        .ok_or_else(|| format!("Error: Missing {kind} transfer mapping: {}", id.spelled()))
}
