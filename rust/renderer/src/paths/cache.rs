//! `canvas/paths/cache.ts`: the paths a renderer builds for each node, keyed by node id (stroke
//! outlines by `<nodeId>|…`).
//!
//! The TS cache weighs its entries by point count and evicts to a budget, which decides how much
//! memory a frame holds, not what it draws: a path is never changed after it is built, so an
//! evicted path is built again from the same node and draws the same pixels. This port keeps every
//! path for the life of the renderer and names the budget as a difference in the result file.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use skia_safe::Path;

/// One cache of built paths.
#[derive(Default)]
pub struct PathCache {
    entries: HashMap<String, Rc<Vec<Path>>>,
}

impl PathCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, key: &str) -> Option<Rc<Vec<Path>>> {
        self.entries.get(key).cloned()
    }

    /// Stores `paths`, handing back the shared entry so the caller draws the same paths.
    pub fn store(&mut self, key: String, paths: Vec<Path>) -> Rc<Vec<Path>> {
        let shared = Rc::new(paths);
        self.entries.insert(key, Rc::clone(&shared));
        shared
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

impl std::fmt::Debug for PathCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PathCache")
            .field("entries", &self.entries.len())
            .finish()
    }
}

/// `NodePathCaches` (`cache.ts:52`): the five caches `SkiaRenderer.nodePaths` holds.
#[derive(Default, Debug)]
pub struct PathCaches {
    /// `vector`: a network's fill paths.
    pub vector: PathCache,
    /// `vectorStroke`: a network's stroke runs.
    pub vector_stroke: PathCache,
    /// `strokeOutline`, shared with `fill-union` and outlined-dash keys.
    pub stroke_outline: PathCache,
    /// `fillGeometry`: saved fill geometry.
    pub fill_geometry: PathCache,
    /// `strokeGeometry`: saved stroke geometry.
    pub stroke_geometry: PathCache,
}

impl PathCaches {
    pub fn new() -> Self {
        Self::default()
    }

    /// `invalidate(nodeId)`: deletes every path built for a node, stroke outlines and shared keys
    /// included.
    pub fn invalidate(&mut self, node_id: &str) {
        self.vector.invalidate(node_id);
        self.vector_stroke.invalidate(node_id);
        self.stroke_outline.invalidate(node_id);
        self.fill_geometry.invalidate(node_id);
        self.stroke_geometry.invalidate(node_id);
    }

    /// [`Self::invalidate`] for many nodes in one pass over the caches.
    pub fn invalidate_all_of(&mut self, node_ids: &HashSet<String>) {
        if node_ids.is_empty() {
            return;
        }
        for cache in [
            &mut self.vector,
            &mut self.vector_stroke,
            &mut self.stroke_outline,
            &mut self.fill_geometry,
            &mut self.stroke_geometry,
        ] {
            cache.entries.retain(|key, _| {
                !node_ids.contains(key)
                    && !key
                        .match_indices('|')
                        .any(|(end, _)| node_ids.contains(&key[..end]))
            });
        }
    }

    /// `clear()`: drops every cached path.
    pub fn clear(&mut self) {
        self.vector.clear();
        self.vector_stroke.clear();
        self.stroke_outline.clear();
        self.fill_geometry.clear();
        self.stroke_geometry.clear();
    }
}

impl PathCache {
    /// Deletes the entries keyed by `node_id` and every key that starts with `<node_id>|`.
    fn invalidate(&mut self, node_id: &str) {
        let prefix = format!("{node_id}|");
        self.entries
            .retain(|key, _| key != node_id && !key.starts_with(&prefix));
    }
}
