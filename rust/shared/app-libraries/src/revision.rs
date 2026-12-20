//! `ComponentLibraryRevision`: the manifest and typed graph, and conversions to the portable
//! `serializeLibraryRevision` shape the catalogs and `core-library` read.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::util::{array, js_string, number_field, object, own, string_value, text_or_empty};
use crate::{LibraryError, Result};

/// `ComponentLibraryRevision` = `{ manifest, graph }`.
pub struct Revision {
    pub manifest: JsValue,
    pub graph: Graph,
}

/// `LibrarySummary` (`types.ts:43`).
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub library_id: String,
    pub name: String,
    pub latest_revision_id: String,
    pub published_at: String,
    pub asset_count: f64,
}

impl Summary {
    pub fn to_value(&self) -> JsValue {
        object(vec![
            ("libraryId", string_value(&self.library_id)),
            ("name", string_value(&self.name)),
            ("latestRevisionId", string_value(&self.latest_revision_id)),
            ("publishedAt", string_value(&self.published_at)),
            ("assetCount", JsValue::Number(self.asset_count)),
        ])
    }

    pub fn from_value(value: &JsValue) -> Self {
        Self {
            library_id: text_or_empty(value, "libraryId"),
            name: text_or_empty(value, "name"),
            latest_revision_id: text_or_empty(value, "latestRevisionId"),
            published_at: text_or_empty(value, "publishedAt"),
            asset_count: number_field(value, "assetCount").unwrap_or(0.0),
        }
    }
}

impl Revision {
    pub fn manifest_text(&self, key: &str) -> String {
        text_or_empty(&self.manifest, key)
    }

    pub fn library_id(&self) -> String {
        self.manifest_text("libraryId")
    }

    pub fn revision_id(&self) -> String {
        self.manifest_text("revisionId")
    }

    pub fn name(&self) -> String {
        self.manifest_text("name")
    }

    pub fn previous_revision_id(&self) -> Option<String> {
        match own(&self.manifest, "previousRevisionId") {
            Some(JsValue::String(units)) => Some(String::from_utf16_lossy(&units)),
            _ => None,
        }
    }

    pub fn published_at(&self) -> String {
        self.manifest_text("publishedAt")
    }

    pub fn description(&self) -> String {
        self.manifest_text("description")
    }

    pub fn assets(&self) -> Vec<JsValue> {
        match own(&self.manifest, "assets") {
            Some(JsValue::Array(items)) => items,
            _ => Vec::new(),
        }
    }

    pub fn asset_keys(&self) -> Vec<String> {
        self.assets()
            .iter()
            .map(|asset| text_or_empty(asset, "key"))
            .collect()
    }

    pub fn asset_source_node_ids(&self) -> Vec<String> {
        self.assets()
            .iter()
            .map(|asset| text_or_empty(asset, "sourceNodeId"))
            .collect()
    }

    /// The summary of this revision's manifest, as `LibrarySummary`.
    pub fn summary(&self) -> Summary {
        Summary {
            library_id: self.library_id(),
            name: self.name(),
            latest_revision_id: self.revision_id(),
            published_at: self.published_at(),
            asset_count: self.assets().len() as f64,
        }
    }

    /// A fresh copy with the same manifest and graph (round-tripped through the portable shape,
    /// as the built-in catalog returns a fresh revision per read).
    pub fn clone_revision(&self) -> Result<Self> {
        let value = revision_value(self)?;
        revision_from_value(&value)
    }
}

/// The portable `SerializedComponentLibraryRevision` value of a revision, built from the typed
/// graph with the raw node values and refused fields preserved.
pub fn revision_value(revision: &Revision) -> Result<JsValue> {
    core_library::stored::serialize_typed_revision_with_raw(&revision.manifest, &revision.graph)
        .map_err(LibraryError::from_js_error)
}

/// The portable graph shape of a typed graph (`serializeLibraryRevision(...).graph`).
pub fn graph_portable(graph: &Graph) -> Result<JsValue> {
    let serialized = core_library::stored::serialize_typed_revision_with_raw(&JsValue::Null, graph)
        .map_err(LibraryError::from_js_error)?;
    Ok(own(&serialized, "graph").unwrap_or(JsValue::Undefined))
}

/// A revision from its portable value `{manifest, graph}`.
pub fn revision_from_value(value: &JsValue) -> Result<Revision> {
    let manifest = own(value, "manifest").unwrap_or(JsValue::Undefined);
    let graph =
        core_library::revision::deserialize_revision(value).map_err(LibraryError::from_js_error)?;
    Ok(Revision { manifest, graph })
}

/// The graph of a revision value, for the functions that take a typed graph.
pub fn graph_from_value(value: &JsValue) -> Result<Graph> {
    core_library::revision::deserialize_revision(value).map_err(LibraryError::from_js_error)
}

/// `Revision` from the `core_library::memory` pair `(manifest, graph)`.
pub fn from_parts(manifest: JsValue, graph: Graph) -> Revision {
    Revision { manifest, graph }
}

/// `JsString` of a Rust string.
pub fn js_str(text: &str) -> JsString {
    JsString::from(text)
}

/// A string array value.
pub fn strings_value(items: &[String]) -> JsValue {
    array(items.iter().map(|item| string_value(item)).collect())
}

/// A list of ids as `JsValue`.
pub fn ids_value(ids: &[JsString]) -> JsValue {
    array(ids.iter().map(js_string).collect())
}
