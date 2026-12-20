//! The `LibraryCatalog` seam (`@pairdraw/core/library`) and `PublishLibraryInput`.

use js_value::JsValue;
use scene_graph::scene::Graph;

use crate::revision::{Revision, Summary, graph_portable};
use crate::util::{array, object, string_value};
use crate::{LibraryError, Result};

/// `PublishLibraryInput` with the graph by reference.
pub struct PublishInput<'a> {
    pub library_id: &'a str,
    pub name: &'a str,
    pub graph: &'a Graph,
    pub description: Option<&'a str>,
    pub previous_revision_id: Option<&'a str>,
    pub asset_node_ids: Option<&'a [String]>,
    pub published_at: Option<&'a str>,
}

/// `LibraryCatalog`: the three catalog operations, synchronous over the Rust seams.
pub trait LibraryCatalog {
    fn list_libraries(&mut self) -> Result<Vec<Summary>>;
    fn get_revision(&mut self, library_id: &str, revision_id: Option<&str>) -> Result<Revision>;
    fn publish_revision(&mut self, input: &PublishInput<'_>) -> Result<Revision>;
}

/// The `createLibraryRevision` input value of a publish.
pub fn publish_input_value(input: &PublishInput<'_>) -> Result<JsValue> {
    let graph_value = graph_portable(input.graph)?;
    let mut entries: Vec<(&str, js_value::JsValue)> = vec![
        ("libraryId", string_value(input.library_id)),
        ("name", string_value(input.name)),
        ("graph", graph_value),
    ];
    if let Some(description) = input.description {
        entries.push(("description", string_value(description)));
    }
    entries.push((
        "previousRevisionId",
        match input.previous_revision_id {
            Some(previous) => string_value(previous),
            None => js_value::JsValue::Null,
        },
    ));
    if let Some(ids) = input.asset_node_ids {
        entries.push((
            "assetNodeIds",
            array(ids.iter().map(|id| string_value(id)).collect()),
        ));
    }
    if let Some(published_at) = input.published_at {
        entries.push(("publishedAt", string_value(published_at)));
    }
    Ok(object(entries))
}

/// `createLibraryRevision(input)`: the manifest and snapshot graph, the clock `now` when
/// `input.published_at` is absent.
pub fn create_revision(input: &PublishInput<'_>, now: &str) -> Result<Revision> {
    let value = publish_input_value(input)?;
    let (manifest, graph) = core_library::create::create_revision_with_now(&value, now)
        .map_err(LibraryError::from_js_error)?;
    Ok(Revision { manifest, graph })
}

/// `MemoryLibraryCatalog` (`@pairdraw/core/library`) over the injectable clock.
pub struct MemoryCatalog {
    inner: core_library::registry::MemoryLibraryCatalog,
    clock: crate::store::Clock,
}

impl MemoryCatalog {
    pub fn new(clock: crate::store::Clock) -> Self {
        Self {
            inner: core_library::registry::MemoryLibraryCatalog::new(),
            clock,
        }
    }
}

impl LibraryCatalog for MemoryCatalog {
    fn list_libraries(&mut self) -> Result<Vec<Summary>> {
        let value = self
            .inner
            .list_libraries()
            .map_err(LibraryError::from_js_error)?;
        let JsValue::Array(items) = value else {
            return Ok(Vec::new());
        };
        Ok(items.iter().map(Summary::from_value).collect())
    }

    fn get_revision(&mut self, library_id: &str, revision_id: Option<&str>) -> Result<Revision> {
        let library = string_value(library_id);
        let requested = revision_id.map(string_value);
        let (manifest, graph) = self.inner.get_revision(&library, requested.as_ref())?;
        Ok(Revision { manifest, graph })
    }

    fn publish_revision(&mut self, input: &PublishInput<'_>) -> Result<Revision> {
        let value = publish_input_value(input)?;
        let now = self.clock.now_iso();
        let (manifest, graph) = self.inner.publish_revision_with_now(&value, &now)?;
        Ok(Revision { manifest, graph })
    }
}

/// `new LibraryRevisionNotFoundError` error helper.
pub fn not_found(library_id: &str, revision_id: Option<&str>) -> LibraryError {
    LibraryError::not_found(library_id, revision_id.map(str::to_owned))
}
