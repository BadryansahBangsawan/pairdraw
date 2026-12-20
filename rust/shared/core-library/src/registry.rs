//! `library/registry.ts`: [`MemoryLibraryCatalog`].

use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;

use crate::create::create_revision_with_now;
use crate::revision::deserialize_revision;
use crate::stored::own;
use crate::util::{R, display, manifest_of, object, prop};
use crate::validate::LibraryError;

fn revision_key(library_id: &str, revision_id: &str) -> String {
    format!("{library_id}\u{0}{revision_id}")
}

/// The optional string a catalog key or revision id names; `null` and `undefined` are absent.
fn optional_text(value: Option<&JsValue>) -> Option<String> {
    match value {
        None => None,
        Some(JsValue::Undefined) | Some(JsValue::Null) => None,
        Some(value) => Some(display(value)),
    }
}

/// `MemoryLibraryCatalog` (`registry.ts:15`): revisions by `libraryId/revisionId`, latest by
/// library, each returned as a fresh deserialized copy.
#[derive(Default)]
pub struct MemoryLibraryCatalog {
    latest: IndexMap<String, String>,
    revisions: IndexMap<String, JsValue>,
}

impl MemoryLibraryCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    fn stored(&self, library_id: &str, revision_id: &str) -> Option<(JsValue, Graph)> {
        let stored = self.revisions.get(&revision_key(library_id, revision_id))?;
        let manifest = manifest_of(stored);
        let graph = deserialize_revision(stored).ok()?;
        Some((manifest, graph))
    }

    /// `listLibraries()` (`registry.ts:19`).
    pub fn list_libraries(&self) -> R<JsValue> {
        let mut out = Vec::new();
        for (library_id, revision_id) in &self.latest {
            let Some(stored) = self.revisions.get(&revision_key(library_id, revision_id)) else {
                continue;
            };
            let manifest = manifest_of(stored);
            let asset_count = match own(&manifest, "assets") {
                Some(JsValue::Array(items)) => items.len(),
                _ => 0,
            };
            out.push(object(vec![
                (
                    "libraryId",
                    JsValue::String(library_id.encode_utf16().collect()),
                ),
                ("name", prop(&manifest, "name")),
                (
                    "latestRevisionId",
                    JsValue::String(revision_id.encode_utf16().collect()),
                ),
                ("publishedAt", prop(&manifest, "publishedAt")),
                ("assetCount", JsValue::Number(asset_count as f64)),
            ]));
        }
        Ok(JsValue::Array(out))
    }

    /// `getRevision(libraryId, revisionId?)` (`registry.ts:35`).
    pub fn get_revision(
        &self,
        library_id: &JsValue,
        revision_id: Option<&JsValue>,
    ) -> Result<(JsValue, Graph), LibraryError> {
        let library_text = display(library_id);
        let requested = optional_text(revision_id);
        let resolved = requested
            .clone()
            .or_else(|| self.latest.get(&library_text).cloned());
        if let Some(resolved_id) = resolved
            && let Some(found) = self.stored(&library_text, &resolved_id)
        {
            return Ok(found);
        }
        Err(LibraryError::not_found(library_text, requested))
    }

    /// `publishRevision(input)` (`registry.ts:49`).
    pub fn publish_revision(&mut self, input: &JsValue) -> Result<(JsValue, Graph), LibraryError> {
        self.publish_revision_with_now(input, &crate::util::now_iso())
    }

    /// `publishRevision(input)` with `now` as the clock when `publishedAt` is absent.
    pub fn publish_revision_with_now(
        &mut self,
        input: &JsValue,
        now: &str,
    ) -> Result<(JsValue, Graph), LibraryError> {
        let library_id = display(&prop(input, "libraryId"));
        let previous = optional_text(own(input, "previousRevisionId").as_ref());
        let latest = self.latest.get(&library_id).cloned();
        if previous != latest {
            return Err(LibraryError::Message(
                "Library revision conflict: latest revision has changed".into(),
            ));
        }
        let (manifest, graph) =
            create_revision_with_now(input, now).map_err(LibraryError::from_js_error)?;
        let current_latest = self.latest.get(&library_id).cloned();
        if previous != current_latest {
            return Err(LibraryError::Message(
                "Library revision conflict: latest revision has changed".into(),
            ));
        }
        let revision_id = display(&prop(&manifest, "revisionId"));
        // `stored = deserialize(serialize(revision))`, returned as another fresh copy.
        let serialized = crate::stored::serialize_typed_revision_with_raw(&manifest, &graph)
            .map_err(LibraryError::from_js_error)?;
        let stored_manifest = manifest_of(&serialized);
        let stored_graph =
            deserialize_revision(&serialized).map_err(LibraryError::from_js_error)?;
        let stored =
            crate::stored::serialize_typed_revision_with_raw(&stored_manifest, &stored_graph)
                .map_err(LibraryError::from_js_error)?;
        let returned_manifest = manifest_of(&stored);
        let returned_graph = deserialize_revision(&stored).map_err(LibraryError::from_js_error)?;
        self.revisions
            .insert(revision_key(&library_id, &revision_id), stored);
        self.latest.insert(library_id, revision_id);
        Ok((returned_manifest, returned_graph))
    }
}
