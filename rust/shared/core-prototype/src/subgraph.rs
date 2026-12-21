//! `io/subgraph.ts` helpers play needs: `findPageId`; `extractPageContext` is
//! `core_editor::e9::subgraph::extract_page_context`.

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

pub use core_editor::e9::subgraph::{Options as ExtractOptions, extract_page_context};

/// `findPageId(source, nodeId)` (`io/subgraph.ts:238`): the CANVAS page holding a node (itself
/// included).
pub fn find_page_id(source: &Graph, node_id: &JsString) -> Option<JsString> {
    source.page_of(node_id)
}
