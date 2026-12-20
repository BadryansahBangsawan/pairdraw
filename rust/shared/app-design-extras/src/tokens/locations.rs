//! `src/app/editor/tokens/locations.ts`: where a document's linked code is on this computer,
//! which the document never records. The IndexedDB store is the UI slice's adapter; the
//! session map is the plain state the TS keeps as well.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Where a document's linked code is on this computer: a path on desktop, the file handle a
/// Chromium browser granted (an opaque token here), and whether the link was watched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenSourceLocation {
    /// The document root's id and the link's id.
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    pub watching: bool,
}

/// `tokenSourceLocationKey(documentId, sourceId)`.
pub fn token_source_location_key(document_id: &str, source_id: &str) -> String {
    format!("{document_id}:{source_id}")
}

/// The locations kept this session (`sessionLocations`), so a document reopened in another tab
/// finds its file even where the browser cannot store a file handle.
#[derive(Clone, Debug, Default)]
pub struct SessionLocations {
    entries: IndexMap<String, TokenSourceLocation>,
}

impl SessionLocations {
    pub fn read(&self, key: &str) -> Option<&TokenSourceLocation> {
        self.entries.get(key)
    }

    pub fn write(&mut self, location: TokenSourceLocation) {
        self.entries.insert(location.key.clone(), location);
    }

    pub fn forget(&mut self, key: &str) {
        self.entries.shift_remove(key);
    }
}
