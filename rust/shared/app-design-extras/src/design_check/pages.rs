//! `src/app/editor/design-check/pages.ts`: keeps every loaded page checked, one page at a time
//! while the editor is idle. Vue's `ref`/`shallowRef`/`useTimeoutFn` are a plain state struct
//! and a timer seam: `delay`/`timer_pending` record what the host's timer does, and calling
//! [`PageChecks::fire`] is the timer callback firing.

use std::cell::RefCell;

use indexmap::{IndexMap, IndexSet};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::Value;

/// Pause after an edit before other pages are checked in the background.
pub const BACKGROUND_DELAY_MS: f64 = 800.0;
/// Pause between two background page checks, which keeps input responsive.
pub const BACKGROUND_STEP_MS: f64 = 32.0;

/// What the page checks read of the app: the graph, the current page, which pages a large file
/// has not loaded, whether the editor is busy, and how one page is checked.
pub trait PageChecksHost {
    /// `graph.getPages().map((page) => page.id)`.
    fn pages(&self) -> Vec<String>;
    /// Whether `graph.getNode(pageId)` exists.
    fn has_node(&self, page_id: &str) -> bool;
    fn current_page_id(&self) -> String;
    /// `isFigPagePending(graph, pageId)`.
    fn is_pending(&self, page_id: &str) -> bool;
    /// An interactive edit or an agent's reply is under way.
    fn is_busy(&self) -> bool;
    /// `checkPage(pageId)`: the issues the page reports now.
    fn check(&mut self, page_id: &str) -> Result<Vec<Value>, String>;
}

/// The page holding a layer, or the page itself.
pub fn page_of(graph: &Graph, node_id: Option<&str>) -> Option<String> {
    let node_id = node_id.filter(|id| !id.is_empty())?;
    graph
        .page_of(&JsString::from(node_id))
        .map(|page| String::from_utf16_lossy(&page.0))
}

/// The state of `createPageChecks(options)`.
#[derive(Clone, Debug)]
pub struct PageChecks {
    /// `results`: the last issues per page, in `Map` insertion order.
    pub results: IndexMap<String, Vec<Value>>,
    /// `stale`: pages whose result is out of date.
    pub stale: IndexSet<String>,
    pub active: bool,
    /// The delay the pending timer runs with.
    pub delay: f64,
    /// Whether the host timer is scheduled (`useTimeoutFn`'s pending state).
    pub timer_pending: bool,
    idle: f64,
    step_delay: f64,
    /// Counts replacements of `results`, which is what the TS `computed` values depend on.
    results_version: u64,
    queued_cache: RefCell<Option<(u64, Vec<String>)>>,
    not_loaded_cache: RefCell<Option<(u64, Vec<String>)>>,
}

impl PageChecks {
    /// `createPageChecks(options)` with `options.delays` defaulting to 800 and 32 ms.
    pub fn new(delays: Option<(f64, f64)>) -> Self {
        let (idle, step_delay) = delays.unwrap_or((BACKGROUND_DELAY_MS, BACKGROUND_STEP_MS));
        PageChecks {
            results: IndexMap::new(),
            stale: IndexSet::new(),
            active: false,
            delay: idle,
            timer_pending: false,
            idle,
            step_delay,
            results_version: 0,
            queued_cache: RefCell::new(None),
            not_loaded_cache: RefCell::new(None),
        }
    }

    fn schedule(&mut self, wait: f64) {
        if !self.active {
            return;
        }
        self.delay = wait;
        self.timer_pending = true;
    }

    fn store(&mut self, page_id: &str, issues: Option<Vec<Value>>) {
        match issues {
            Some(issues) => {
                self.results.insert(page_id.to_owned(), issues);
            }
            None => {
                self.results.shift_remove(page_id);
            }
        }
        self.results_version += 1;
    }

    fn next_page<H: PageChecksHost>(&mut self, host: &H) -> Option<String> {
        let current = host.current_page_id();
        let candidates: Vec<String> = self.stale.iter().cloned().collect();
        for page_id in candidates {
            if !self.stale.contains(&page_id) {
                continue;
            }
            if !host.has_node(&page_id) {
                self.stale.shift_remove(&page_id);
                self.store(&page_id, None);
                continue;
            }
            if page_id != current && !host.is_pending(&page_id) {
                return Some(page_id);
            }
        }
        None
    }

    /// The timer callback: checks one stale page when idle, and schedules the next.
    pub fn step<H: PageChecksHost>(&mut self, host: &mut H) -> Result<(), String> {
        if !self.active {
            return Ok(());
        }
        if host.is_busy() {
            let idle = self.idle;
            self.schedule(idle);
            return Ok(());
        }
        let Some(page_id) = self.next_page(host) else {
            return Ok(());
        };
        self.stale.shift_remove(&page_id);
        let issues = host.check(&page_id)?;
        self.store(&page_id, Some(issues));
        if self.next_page(host).is_some() {
            self.schedule(self.step_delay);
        }
        Ok(())
    }

    /// The host timer fired: `useTimeoutFn` clears its pending state, then runs `step`.
    pub fn fire<H: PageChecksHost>(&mut self, host: &mut H) -> Result<(), String> {
        if !self.timer_pending {
            return Ok(());
        }
        self.timer_pending = false;
        self.step(host)
    }

    /// The live result for the current page.
    pub fn report(&mut self, page_id: &str, issues: Vec<Value>) {
        self.stale.shift_remove(page_id);
        self.store(page_id, Some(issues));
    }

    /// `pageId`'s last result, if nothing on the page changed since it was checked.
    pub fn fresh(&self, page_id: &str) -> Option<&Vec<Value>> {
        if self.stale.contains(page_id) {
            return None;
        }
        self.results.get(page_id)
    }

    /// A page changed: its result is out of date until it is checked again.
    pub fn invalidate<H: PageChecksHost>(&mut self, host: &H, page_id: Option<&str>) {
        let _ = host;
        let Some(page_id) = page_id.filter(|id| !id.is_empty()) else {
            return;
        };
        self.stale.insert(page_id.to_owned());
        let idle = self.idle;
        self.schedule(idle);
    }

    /// Rules or the document changed: every page is checked again.
    pub fn invalidate_all<H: PageChecksHost>(&mut self, host: &H) {
        self.results = IndexMap::new();
        self.results_version += 1;
        self.stale.clear();
        for page in host.pages() {
            self.stale.insert(page);
        }
        let idle = self.idle;
        self.schedule(idle);
    }

    pub fn start<H: PageChecksHost>(&mut self, host: &H) {
        if self.active {
            return;
        }
        self.active = true;
        self.invalidate_all(host);
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.timer_pending = false;
        self.stale.clear();
        self.results = IndexMap::new();
        self.results_version += 1;
    }

    fn unchecked<H: PageChecksHost>(&self, host: &H) -> Vec<String> {
        host.pages()
            .into_iter()
            .filter(|page| !self.results.contains_key(page))
            .collect()
    }

    /// Loaded pages waiting for their check. As the TS `computed` values do, this is cached
    /// until `results` is replaced; `isPending` and `isBusy` read plain state the TS never tracks.
    pub fn queued<H: PageChecksHost>(&self, host: &H) -> Vec<String> {
        let version = self.results_version;
        if let Some((cached_version, cached)) = self.queued_cache.borrow().as_ref()
            && *cached_version == version
        {
            return cached.clone();
        }
        let value: Vec<String> = self
            .unchecked(host)
            .into_iter()
            .filter(|page| !host.is_pending(page))
            .collect();
        *self.queued_cache.borrow_mut() = Some((version, value.clone()));
        value
    }

    /// Pages a large file has not loaded yet; they are checked once opened.
    pub fn not_loaded<H: PageChecksHost>(&self, host: &H) -> Vec<String> {
        let version = self.results_version;
        if let Some((cached_version, cached)) = self.not_loaded_cache.borrow().as_ref()
            && *cached_version == version
        {
            return cached.clone();
        }
        let value: Vec<String> = self
            .unchecked(host)
            .into_iter()
            .filter(|page| host.is_pending(page))
            .collect();
        *self.not_loaded_cache.borrow_mut() = Some((version, value.clone()));
        value
    }
}
