//! `canvas/paths/cache.ts`: the paths a renderer builds for each node, keyed by node id (stroke
//! outlines by `<nodeId>|…`).
//!
//! The entries weigh their points and stay within a budget. A path is never changed after it is
//! built, so one let go of is built again from the same node and draws the same pixels.

use std::collections::HashSet;
use std::rc::Rc;

use skia_safe::Path;

use crate::cache::ResourceCache;

/// Points one cache keeps, about 64 MB: a page of 20,000 icons with 100 points each takes half.
const PATH_CACHE_POINTS: usize = 4_000_000;
const PATH_CACHE_ENTRIES: usize = 65_536;
/// Weight of a path beyond its points, so many tiny paths still count.
const PATH_OVERHEAD_POINTS: usize = 8;

/// One cache of built paths.
#[derive(Debug)]
pub struct PathCache {
    entries: ResourceCache<String, Rc<Vec<Path>>>,
}

impl Default for PathCache {
    fn default() -> Self {
        Self {
            entries: ResourceCache::new(PATH_CACHE_ENTRIES, PATH_CACHE_POINTS, |paths| {
                paths
                    .iter()
                    .map(|path| path.count_points() as usize + PATH_OVERHEAD_POINTS)
                    .sum()
            }),
        }
    }
}

impl PathCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&mut self, key: &str) -> Option<Rc<Vec<Path>>> {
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
            cache.entries.retain(|key| {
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
            .retain(|key| key != node_id && !key.starts_with(&prefix));
    }
}
