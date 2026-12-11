//! `known.ts`: the document's variables by custom property name, and its modes by the scope they
//! apply in.

#![forbid(unsafe_code)]

use indexmap::IndexMap;

use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{Collection, Mode, Variable};

use crate::names::{
    collection_variables, default_mode_condition, is_library_collection, text, variable_css_names,
};

/// A variable the stylesheet names, with the collection that holds it.
pub struct KnownVariable {
    pub variable: Variable,
    pub collection: Collection,
    /// Whether a library holds it, so an import leaves it alone.
    pub library: bool,
}

/// A mode by the scope it applies in.
pub struct KnownMode {
    pub collection: Collection,
    pub mode: Mode,
}

/// The document's variables by custom property name, and its modes by scope.
pub struct KnownTokens {
    pub by_css_name: IndexMap<String, KnownVariable>,
    pub by_condition: IndexMap<String, KnownMode>,
}

/// `knownTokens(graph)`.
pub fn known_tokens(graph: &Graph) -> KnownTokens {
    let variables = collection_variables(graph);
    let names = variable_css_names(&variables);
    let tables = graph.vars();
    let mut by_css_name = IndexMap::new();
    for variable in variables {
        let Some(collection) = tables.collections().get(&variable.collection_id) else {
            continue;
        };
        let Some(name) = names.get(&text(&variable.id)) else {
            continue;
        };
        by_css_name.insert(
            name.clone(),
            KnownVariable {
                library: is_library_collection(collection),
                variable,
                collection: collection.clone(),
            },
        );
    }
    let mut by_condition = IndexMap::new();
    for collection in tables.collections().values() {
        if collection.is_deleted() || is_library_collection(collection) {
            continue;
        }
        for mode in &collection.modes {
            if mode.mode_id == collection.default_mode_id {
                continue;
            }
            let condition = match &mode.condition {
                scene_graph::types::Field::Value(condition) => text(condition),
                _ => default_mode_condition(collection, mode),
            };
            let key = dom_css_tokens::mode_condition_key(&condition);
            if !by_condition.contains_key(&key) {
                by_condition.insert(
                    key,
                    KnownMode {
                        collection: collection.clone(),
                        mode: mode.clone(),
                    },
                );
            }
        }
    }
    KnownTokens {
        by_css_name,
        by_condition,
    }
}
