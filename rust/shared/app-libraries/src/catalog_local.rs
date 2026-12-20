//! `src/app/libraries/catalog/local.ts`: `LocalLibraryCatalog` over the injectable string store.

use crate::catalog::LibraryCatalog;
use crate::catalog::{PublishInput, not_found};
use crate::revision::{Revision, Summary, revision_from_value, revision_value};
use crate::store::{Clock, SharedStore};
use crate::util::{js_json_parse, js_json_stringify, utf16_cmp};
use crate::{LibraryError, Result};

const PREFIX: &str = "pairdraw:libraries";

fn latest_key(library_id: &str) -> String {
    format!("{PREFIX}/{library_id}/latest")
}

fn revision_key(library_id: &str, revision_id: &str) -> String {
    format!("{PREFIX}/{library_id}/revisions/{revision_id}")
}

/// `LocalLibraryCatalog` (`local.ts:60`): revisions and latest summaries in the string store.
pub struct LocalLibraryCatalog {
    store: SharedStore,
    clock: Clock,
}

impl LocalLibraryCatalog {
    pub fn new(store: SharedStore, clock: Clock) -> Self {
        Self { store, clock }
    }

    fn read_summary(&self, key: &str) -> Result<Option<Summary>> {
        let raw = self.store.borrow().get(key);
        let Some(raw) = raw else {
            return Ok(None);
        };
        let value = js_json_parse(&raw)
            .ok_or_else(|| LibraryError::plain("Invalid stored library summary"))?;
        Ok(Some(Summary::from_value(&value)))
    }

    /// `cacheRevision(revision, updateLatest = true)`.
    pub fn cache_revision(&mut self, revision: &Revision, update_latest: bool) -> Result<()> {
        let library_id = revision.library_id();
        let revision_id = revision.revision_id();
        let portable = revision_value(revision)?;
        let stored = js_value::to_marker_json(&portable);
        self.store
            .borrow_mut()
            .set(&revision_key(&library_id, &revision_id), stored);
        if update_latest {
            let summary = revision.summary();
            self.store.borrow_mut().set(
                &latest_key(&library_id),
                js_json_stringify(&summary.to_value()),
            );
        }
        Ok(())
    }

    pub fn summary_of_key(&self, key: &str) -> Result<Option<Summary>> {
        self.read_summary(key)
    }
}

impl LibraryCatalog for LocalLibraryCatalog {
    fn list_libraries(&mut self) -> Result<Vec<Summary>> {
        let mut keys: Vec<String> = self
            .store
            .borrow()
            .keys()
            .into_iter()
            .filter(|key| key.starts_with(&format!("{PREFIX}/")) && key.ends_with("/latest"))
            .collect();
        keys.sort_by(|left, right| utf16_cmp(left, right));
        let mut out = Vec::new();
        for key in keys {
            if let Some(summary) = self.read_summary(&key)? {
                out.push(summary);
            }
        }
        Ok(out)
    }

    fn get_revision(&mut self, library_id: &str, revision_id: Option<&str>) -> Result<Revision> {
        let resolved = match revision_id {
            Some(id) => Some(id.to_owned()),
            None => self
                .read_summary(&latest_key(library_id))?
                .map(|summary| summary.latest_revision_id),
        };
        let stored = resolved
            .as_ref()
            .and_then(|id| self.store.borrow().get(&revision_key(library_id, id)));
        let Some(stored) = stored else {
            return Err(not_found(library_id, revision_id));
        };
        let value = js_value::from_marker_json(&stored).map_err(LibraryError::from_js_error)?;
        revision_from_value(&value)
    }

    fn publish_revision(&mut self, input: &PublishInput<'_>) -> Result<Revision> {
        const CONFLICT: &str = "Library revision conflict: latest revision has changed";
        let revision = crate::catalog::create_revision(input, &self.clock.now_iso())?;
        let library_id = revision.library_id();
        let revision_id = revision.revision_id();
        let portable = revision_value(&revision)?;
        let stored = js_value::to_marker_json(&portable);
        let latest = self.read_summary(&latest_key(&library_id))?;
        let previous = input.previous_revision_id.map(str::to_owned);
        if previous
            != latest
                .as_ref()
                .map(|summary| summary.latest_revision_id.clone())
        {
            return Err(LibraryError::plain(CONFLICT));
        }
        self.store
            .borrow_mut()
            .set(&revision_key(&library_id, &revision_id), stored);
        let summary = revision.summary();
        self.store.borrow_mut().set(
            &latest_key(&library_id),
            js_json_stringify(&summary.to_value()),
        );
        Ok(revision)
    }
}
