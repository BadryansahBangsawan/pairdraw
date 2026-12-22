//! `packages/vue/src/controls/icon/search.ts`: the picker's search state machine as plain data.
//!
//! The UI owns the debounce timer and the provider calls: `set_query` marks a debounce due,
//! `take_debounced_request` / `begin_request` returns what to fetch, and `finish_search`,
//! `finish_browse` or `fail_request` feeds the answer back. Answers carrying an older version are
//! dropped, so a slow search from an old query can never overwrite a newer one.

use std::collections::HashSet;

use core_editor::icons::{IconCollection, IconSearchResult};
use indexmap::IndexMap;
use js_value::JsValue;

/// `SEARCH_DEBOUNCE_MS` (search.ts:7).
pub const SEARCH_DEBOUNCE_MS: f64 = 250.0;
/// `SEARCH_LIMIT` (search.ts:9): hits for a search over every set.
pub const SEARCH_LIMIT: usize = 64;
/// `SET_SEARCH_LIMIT` (search.ts:11): hits for a search within one set.
pub const SET_SEARCH_LIMIT: usize = 999;
/// `PAGE_SIZE` (search.ts:13): icons shown at first and added each `load_more`.
pub const PAGE_SIZE: usize = 96;

/// What the provider should be asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IconSearchRequest {
    Search {
        version: u64,
        query: String,
        prefix: Option<String>,
        limit: usize,
    },
    Browse {
        version: u64,
        prefix: String,
    },
}

impl IconSearchRequest {
    pub fn version(&self) -> u64 {
        match self {
            IconSearchRequest::Search { version, .. }
            | IconSearchRequest::Browse { version, .. } => *version,
        }
    }
}

/// The picker's search state (`useIconSearch`).
#[derive(Clone, Debug)]
pub struct IconSearch {
    pub query: String,
    /// The set to search or browse, by prefix; `None` searches every set.
    pub set: Option<String>,
    /// The icon names found, or `None` before anything is asked.
    pub results: Option<Vec<String>>,
    /// The search filled its limit.
    pub capped: bool,
    pub loading: bool,
    pub failed: bool,
    /// How many icons are shown now.
    pub shown: usize,
    pub sets: Vec<IconCollection>,
    pub sets_loading: bool,
    /// Set names by prefix, from the catalogue and from search answers.
    pub set_names: IndexMap<String, String>,
    /// Each icon's SVG markup, once drawn.
    pub previews: IndexMap<String, String>,
    version: u64,
    debounce_due: bool,
    requested: HashSet<String>,
    pending_previews: Vec<String>,
}

impl Default for IconSearch {
    fn default() -> Self {
        Self::new()
    }
}

impl IconSearch {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            set: None,
            results: None,
            capped: false,
            loading: false,
            failed: false,
            shown: PAGE_SIZE,
            sets: Vec::new(),
            sets_loading: false,
            set_names: IndexMap::new(),
            previews: IndexMap::new(),
            version: 0,
            debounce_due: false,
            requested: HashSet::new(),
            pending_previews: Vec::new(),
        }
    }

    /// A new query or set outdates the shown icons at once, before the answer arrives.
    fn invalidate(&mut self) {
        self.version += 1;
        self.shown = PAGE_SIZE;
        self.failed = false;
        self.loading = !self.query.trim().is_empty() || self.set.is_some();
        if !self.loading {
            self.results = None;
        }
    }

    /// The query changed: invalidate and let the debounce timer run `take_debounced_request`.
    /// Returns whether the query changed (Vue's watcher only fires on a change).
    pub fn set_query(&mut self, query: &str) -> bool {
        if query == self.query {
            return false;
        }
        self.query = query.to_owned();
        self.invalidate();
        self.debounce_due = true;
        true
    }

    /// The set changed: invalidate, and the caller requests at once with [`begin_request`].
    /// Returns whether the set changed.
    ///
    /// [`begin_request`]: IconSearch::begin_request
    pub fn set_set(&mut self, set: Option<&str>) -> bool {
        if self.set.as_deref() == set {
            return false;
        }
        self.set = set.map(str::to_owned);
        self.invalidate();
        true
    }

    /// The debounce timer fired: returns the request to make, if any.
    pub fn take_debounced_request(&mut self) -> Option<IconSearchRequest> {
        if !self.debounce_due {
            return None;
        }
        self.debounce_due = false;
        self.begin_request()
    }

    /// `run()`: what to fetch for the current query and set; `None` when there is nothing to ask.
    pub fn begin_request(&mut self) -> Option<IconSearchRequest> {
        let term = self.query.trim().to_owned();
        let prefix = self.set.clone();
        if term.is_empty() && prefix.is_none() {
            return None;
        }
        if !term.is_empty() {
            let limit = if prefix.is_some() {
                SET_SEARCH_LIMIT
            } else {
                SEARCH_LIMIT
            };
            return Some(IconSearchRequest::Search {
                version: self.version,
                query: term,
                prefix,
                limit,
            });
        }
        prefix.map(|prefix| IconSearchRequest::Browse {
            version: self.version,
            prefix,
        })
    }

    /// A search answer; stale answers are dropped and return `false`.
    pub fn finish_search(
        &mut self,
        request: &IconSearchRequest,
        result: &Result<IconSearchResult, String>,
    ) -> bool {
        let (version, limit) = match request {
            IconSearchRequest::Search { version, limit, .. } => (*version, *limit),
            IconSearchRequest::Browse { .. } => return false,
        };
        if version != self.version {
            return false;
        }
        match result {
            Ok(found) => {
                if let Some(collections) = found.collections.as_object() {
                    for (key, info) in collections {
                        let name = info
                            .get("name")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or_default()
                            .to_owned();
                        self.set_names.insert(key.clone(), name);
                    }
                }
                self.capped = found.icons.len() >= limit;
                self.results = Some(found.icons.clone());
                self.loading = false;
            }
            Err(_) => {
                self.fail_request(version);
            }
        }
        true
    }

    /// A browse answer; stale answers are dropped and return `false`.
    pub fn finish_browse(&mut self, request: &IconSearchRequest, names: &[String]) -> bool {
        let version = match request {
            IconSearchRequest::Browse { version, .. } => *version,
            IconSearchRequest::Search { .. } => return false,
        };
        if version != self.version {
            return false;
        }
        self.capped = false;
        self.results = Some(names.to_vec());
        self.loading = false;
        true
    }

    /// The request failed, unless a newer query already replaced it.
    pub fn fail_request(&mut self, version: u64) -> bool {
        if version != self.version {
            return false;
        }
        self.failed = true;
        self.loading = false;
        true
    }

    /// `loadSets()`: `true` when the catalogue should be fetched.
    pub fn begin_load_sets(&mut self) -> bool {
        if !self.sets.is_empty() || self.sets_loading {
            return false;
        }
        self.sets_loading = true;
        true
    }

    /// The catalogue answer; a failure leaves the names already known and stops loading.
    pub fn finish_load_sets(&mut self, result: &Result<Vec<IconCollection>, String>) {
        if let Ok(sets) = result {
            self.sets = sets.clone();
            for info in sets {
                self.set_names
                    .insert(info.prefix.clone(), info.name.clone());
            }
        }
        self.sets_loading = false;
    }

    /// The icons to show now.
    pub fn visible(&self) -> Vec<String> {
        self.results
            .as_ref()
            .map(|results| results.iter().take(self.shown).cloned().collect())
            .unwrap_or_default()
    }

    /// How many icons were found.
    pub fn found(&self) -> usize {
        self.results.as_ref().map_or(0, Vec::len)
    }

    pub fn has_more(&self) -> bool {
        self.results.as_ref().map_or(0, Vec::len) > self.shown
    }

    pub fn load_more(&mut self) {
        if self.has_more() {
            self.shown += PAGE_SIZE;
        }
    }

    /// Asks for previews outside the visible list (recent or placed icons); the returned names
    /// are the new ones to fetch (a batch, as the microtask batches them).
    pub fn want(&mut self, names: &[String]) -> Vec<String> {
        for name in names {
            if self.requested.contains(name) {
                continue;
            }
            self.requested.insert(name.clone());
            self.pending_previews.push(name.clone());
        }
        std::mem::take(&mut self.pending_previews)
    }

    /// Drains names queued by [`want`] for one previews request.
    ///
    /// [`want`]: IconSearch::want
    pub fn take_preview_request(&mut self) -> Option<Vec<String>> {
        if self.pending_previews.is_empty() {
            None
        } else {
            Some(std::mem::take(&mut self.pending_previews))
        }
    }

    /// The previews answer: merges drawn SVGs; a failed batch can be asked for again.
    pub fn finish_previews(
        &mut self,
        batch: &[String],
        drawn: Result<IndexMap<String, String>, String>,
    ) {
        match drawn {
            Ok(drawn) => {
                for (name, svg) in drawn {
                    self.previews.insert(name, svg);
                }
            }
            Err(_) => {
                for name in batch {
                    self.requested.remove(name);
                }
            }
        }
    }

    /// The name of the set an icon belongs to, or its prefix while unknown (`setName`), as the
    /// UTF-16 code units JS's `slice(0, name.indexOf(':'))` yields (which can split a surrogate
    /// pair when the name has no colon).
    pub fn set_name_units(&self, name: &str) -> Vec<u16> {
        let units: Vec<u16> = name.encode_utf16().collect();
        let end = match units.iter().position(|unit| *unit == u16::from(b':')) {
            Some(colon) => colon,
            None => units.len().saturating_sub(1),
        };
        let prefix = &units[..end];
        for (key, value) in &self.set_names {
            if key.encode_utf16().eq(prefix.iter().copied()) {
                return value.encode_utf16().collect();
            }
        }
        prefix.to_vec()
    }

    /// The name of the set an icon belongs to, or its prefix while unknown (`setName`).
    pub fn set_name(&self, name: &str) -> String {
        String::from_utf16_lossy(&self.set_name_units(name))
    }

    /// Reads a watch of the visible names: queues previews for icons shown outside a search
    /// result (the `watch(visible, want, { immediate: true })`).
    pub fn want_visible(&mut self) -> Vec<String> {
        let visible = self.visible();
        self.want(&visible)
    }

    /// `options` helper: the icon's drawn options as a JS value for `Editor` methods.
    pub fn option_value<'a>(options: Option<&'a JsValue>, key: &str) -> Option<&'a JsValue> {
        match options {
            Some(JsValue::Object(object)) => object.get(key),
            _ => None,
        }
    }
}
