//! `src/app/editor/fonts/status.ts`: the document's font status and its retry, as plain state
//! over a store seam (the Vue composable's `ref`s and `computed`).

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

/// A font the document needs but does not have (`FontIssue`), as the readiness pass reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct FontIssue {
    pub family: String,
    pub style: String,
    pub node_ids: Vec<JsString>,
}

/// What `readFontReadiness` reports for a page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FontReadiness {
    pub issues: Vec<FontIssue>,
    pub faithful: bool,
}

/// What the status reads from the editor (`graph`, `state.currentPageId`, `preparationController`,
/// `renderer`, `select`, `requestRender`).
pub trait FontStatusStore {
    fn graph(&self) -> &Graph;
    fn current_page_id(&self) -> &JsString;
    fn preparation_begin(&mut self, kind: &str) -> FontRetryHandle;
    fn invalidate_all_pictures(&mut self);
    fn apply_derived_layout(&mut self);
    fn request_render(&mut self);
    fn select(&mut self, ids: &[JsString]);
    fn has_renderer(&self) -> bool;
}

/// The retry's preparation handle, as much as the status uses.
#[derive(Clone, Debug, PartialEq)]
pub struct FontRetryHandle {
    pub id: f64,
    pub aborted: bool,
}

impl FontRetryHandle {
    pub fn update(&mut self, _phase: &str) {}
    pub fn complete(self) {}
    pub fn fail(&mut self, _code: &str, _message: &str, _retryable: bool) {}
}

/// The font functions the retry calls (`fontManager`, `fontResolver`, `requestLocalFontAccess`,
/// `loadFont`), as a seam the UI fills with the real ones.
pub trait FontRetryHost {
    fn local_access_state(&self) -> &'static str;
    fn request_local_font_access(&mut self) -> Result<(), String>;
    fn reset_web_font_failures(&mut self, family: &str, style: &str);
    fn reset_resolver(&mut self, key: &str);
    fn load_font(&mut self, family: &str, style: &str, characters: &str) -> Result<(), String>;
    fn wait_for_presentation(&mut self, id: f64, scene_version: f64);
    fn scene_version(&self) -> f64;
}

/// The document's font status (`useDocumentFontStatus`): `status`, `retrying`, `retry`,
/// `selectAffectedNodes`. The events that refresh it (`font:resolution-changed`, `font:loaded`,
/// `graph:replaced`, `page:changed`, `node:created/updated/deleted`) call `refresh`.
pub struct DocumentFontStatus {
    pub retrying: bool,
    pub status: FontReadiness,
}

impl DocumentFontStatus {
    /// Reads the status for the current page.
    pub fn read(
        store: &dyn FontStatusStore,
        readiness: impl Fn(&Graph, &JsString) -> FontReadiness,
    ) -> Self {
        Self {
            retrying: false,
            status: readiness(store.graph(), store.current_page_id()),
        }
    }

    /// `retry()`: loads every missing face again and lays the page out. An error while the
    /// preparation is not aborted fails it as a retryable `font-failed`.
    pub fn retry(
        &mut self,
        store: &mut dyn FontStatusStore,
        host: &mut dyn FontRetryHost,
    ) -> Result<(), String> {
        if self.retrying {
            return Ok(());
        }
        self.retrying = true;
        let mut preparation = store.preparation_begin("font-retry");
        let mut succeeded = false;
        let outcome = (|| -> Result<(), String> {
            if host.local_access_state() == "prompt" {
                let _ = host.request_local_font_access();
            }
            let issues = self.status.issues.clone();
            for issue in &issues {
                host.reset_web_font_failures(&issue.family, &issue.style);
                let key = format!(
                    "face:{}:{}",
                    issue.family.trim().to_lowercase(),
                    issue.style.to_lowercase()
                );
                host.reset_resolver(&key);
                host.load_font(&issue.family, &issue.style, "")?;
            }
            store.invalidate_all_pictures();
            // `graph.applyDerivedLayoutDuring(() => computeAllLayouts(graph, pageId))`: the
            // layout is the store's, running `computeAllLayouts` on the current page.
            store.apply_derived_layout();
            preparation.update("preparing-render");
            store.request_render();
            if store.has_renderer() {
                let version = host.scene_version();
                host.wait_for_presentation(preparation.id, version);
            }
            succeeded = true;
            Ok(())
        })();
        if let Err(error) = &outcome
            && !preparation.aborted
        {
            preparation.fail("font-failed", error, true);
        }
        if succeeded {
            preparation.complete();
        }
        self.retrying = false;
        outcome
    }

    /// `selectAffectedNodes()`.
    pub fn select_affected_nodes(&self, store: &mut dyn FontStatusStore) {
        let ids: Vec<JsString> = self
            .status
            .issues
            .iter()
            .flat_map(|issue| issue.node_ids.iter().cloned())
            .collect();
        store.select(&ids);
    }
}
