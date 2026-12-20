//! `library/definitions.ts`: [`find_library_definition`].

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::util::{library_source, node_id, str_eq};

/// `findLibraryDefinition(graph, libraryId, assetKey, revisionId)`.
pub fn find_library_definition(
    graph: &Graph,
    library_id: &str,
    asset_key: &str,
    revision_id: &str,
) -> Option<JsString> {
    for node in graph.nodes() {
        if let Some(source) = library_source(node) {
            let identity = &source.identity;
            if str_eq(&identity.library_id, library_id)
                && str_eq(&identity.asset_key, asset_key)
                && str_eq(&identity.revision_id, revision_id)
            {
                return Some(node_id(node));
            }
        }
    }
    None
}
