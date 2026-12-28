//! `canvas/labels/cache.ts`: which sections, components, component sets and frames show a name,
//! rebuilt when the scene or the rotation preview changes.

use scene_graph::matrix::map_point;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use crate::RotationPreview;
use crate::labels::layout::has_frame_title;

/// A section on the page, and whether it sits inside another section.
#[derive(Clone, Debug, PartialEq)]
pub struct CachedSection {
    pub node_id: JsString,
    pub nested: bool,
}

/// A frame on the page or in a section, which shows its name above it.
#[derive(Clone, Debug, PartialEq)]
pub struct CachedFrame {
    pub node_id: JsString,
}

/// A component or component set under the page, a section or a set.
#[derive(Clone, Debug, PartialEq)]
pub struct CachedComponent {
    pub node_id: JsString,
    pub parent_type: String,
}

const LABEL_TYPES: [&str; 2] = ["COMPONENT", "COMPONENT_SET"];
const COMPONENT_LABEL_PARENT_TYPES: [&str; 3] = ["CANVAS", "SECTION", "COMPONENT_SET"];

fn kind_of(node: &SceneNode) -> String {
    node.type_
        .value()
        .map(|kind| kind.as_str().to_owned())
        .unwrap_or_default()
}

fn is_in_viewport(abs_x: f64, abs_y: f64, w: f64, h: f64, vp: crate::Viewport) -> bool {
    abs_x + w >= vp.x && abs_y + h >= vp.y && abs_x <= vp.x + vp.w && abs_y <= vp.y + vp.h
}

/// A label the cache remembers, placed for one draw.
pub struct VisibleLabel<'a> {
    pub node: &'a SceneNode,
    pub abs_x: f64,
    pub abs_y: f64,
    pub nested: bool,
    pub parent_type: String,
}

/// `LabelCache` (`cache.ts:55`).
#[derive(Clone, Debug, Default)]
pub struct LabelCache {
    sections: Vec<CachedSection>,
    components: Vec<CachedComponent>,
    frames: Vec<CachedFrame>,
    component_sets: Vec<CachedFrame>,
    cached_scene_version: i64,
    cached_position_preview_version: i64,
    cached_page_id: Option<JsString>,
    walks: u64,
}

impl LabelCache {
    pub fn new() -> Self {
        LabelCache {
            cached_scene_version: -1,
            cached_position_preview_version: -1,
            ..Default::default()
        }
    }

    /// `update(graph, pageId, sceneVersion, positionPreviewVersion)`.
    pub fn update(
        &mut self,
        graph: &Graph,
        page_id: Option<&JsString>,
        scene_version: i64,
        position_preview_version: i64,
    ) {
        if scene_version == self.cached_scene_version
            && position_preview_version == self.cached_position_preview_version
            && page_id == self.cached_page_id.as_ref()
        {
            return;
        }
        self.rebuild(graph, page_id);
        self.cached_scene_version = scene_version;
        self.cached_position_preview_version = position_preview_version;
        self.cached_page_id = page_id.cloned();
    }

    /// `invalidate()`.
    pub fn invalidate(&mut self) {
        self.cached_scene_version = -1;
        self.cached_position_preview_version = -1;
        self.cached_page_id = None;
        self.sections.clear();
        self.components.clear();
        self.frames.clear();
        self.component_sets.clear();
    }

    /// `collectVisibleLabels`: the cached nodes whose box is in the widened viewport, placed with
    /// the preview's rotation.
    fn collect<'a>(
        graph: &'a Graph,
        viewport: crate::Viewport,
        preview: Option<RotationPreview<'_>>,
        items: impl Iterator<Item = (&'a JsString, bool, String)>,
    ) -> Vec<VisibleLabel<'a>> {
        let mut result = Vec::new();
        for (node_id, nested, parent_type) in items {
            let Some(node) = graph.node(node_id) else {
                continue;
            };
            let world = crate::scene::world_matrix(graph, node, preview);
            let bounds = scene_graph::scene::coordinate::axis_aligned_bounds_at(node, &world);
            if !is_in_viewport(bounds.x, bounds.y, bounds.width, bounds.height, viewport) {
                continue;
            }
            let (abs_x, abs_y) = map_point(&world, 0.0, 0.0);
            result.push(VisibleLabel {
                node,
                abs_x,
                abs_y,
                nested,
                parent_type,
            });
        }
        result
    }

    /// `getSections(graph, viewport, preview)`.
    pub fn sections<'a>(
        &'a self,
        graph: &'a Graph,
        viewport: crate::Viewport,
        preview: Option<RotationPreview<'_>>,
    ) -> Vec<VisibleLabel<'a>> {
        Self::collect(
            graph,
            viewport,
            preview,
            self.sections
                .iter()
                .map(|item| (&item.node_id, item.nested, String::new())),
        )
    }

    /// `getComponents`: `inside` is false for every cached component, as the TS metadata says.
    pub fn components<'a>(
        &'a self,
        graph: &'a Graph,
        viewport: crate::Viewport,
        preview: Option<RotationPreview<'_>>,
    ) -> Vec<VisibleLabel<'a>> {
        Self::collect(
            graph,
            viewport,
            preview,
            self.components
                .iter()
                .map(|item| (&item.node_id, false, item.parent_type.clone())),
        )
    }

    /// `getFrames(graph, viewport, preview)`.
    pub fn frames<'a>(
        &'a self,
        graph: &'a Graph,
        viewport: crate::Viewport,
        preview: Option<RotationPreview<'_>>,
    ) -> Vec<VisibleLabel<'a>> {
        Self::collect(
            graph,
            viewport,
            preview,
            self.frames
                .iter()
                .map(|item| (&item.node_id, false, String::new())),
        )
    }

    /// `getComponentSets(graph, viewport, preview)`.
    pub fn component_sets<'a>(
        &'a self,
        graph: &'a Graph,
        viewport: crate::Viewport,
        preview: Option<RotationPreview<'_>>,
    ) -> Vec<VisibleLabel<'a>> {
        Self::collect(
            graph,
            viewport,
            preview,
            self.component_sets
                .iter()
                .map(|item| (&item.node_id, false, String::new())),
        )
    }

    /// How often the layers of a page were walked for their labels.
    pub fn walks(&self) -> u64 {
        self.walks
    }

    fn rebuild(&mut self, graph: &Graph, page_id: Option<&JsString>) {
        self.walks += 1;
        self.sections.clear();
        self.components.clear();
        self.frames.clear();
        self.component_sets.clear();
        let page = page_id
            .filter(|id| graph.node(id).is_some())
            .cloned()
            .unwrap_or_else(|| graph.root_id().clone());
        let Some(page_node) = graph.node(&page) else {
            return;
        };
        let page_id = page_node.id.value().cloned().unwrap_or_default();
        self.walk_children(graph, &page_id, false);
    }

    fn walk_children(&mut self, graph: &Graph, parent_id: &JsString, inside_section: bool) {
        let Some(parent) = graph.node(parent_id) else {
            return;
        };
        let parent_type = kind_of(parent);
        let child_ids = parent.child_ids.value().cloned().unwrap_or_default();
        for child_id in child_ids {
            let Some(child) = graph.node(&child_id) else {
                continue;
            };
            if child.visible.value() != Some(&true) {
                continue;
            }
            let child_type = kind_of(child);
            if child_type == "SECTION" {
                self.sections.push(CachedSection {
                    node_id: child_id.clone(),
                    nested: inside_section,
                });
                self.walk_children(graph, &child_id, true);
            } else if LABEL_TYPES.contains(&child_type.as_str()) {
                if child_type == "COMPONENT_SET" {
                    self.component_sets.push(CachedFrame {
                        node_id: child_id.clone(),
                    });
                }
                if COMPONENT_LABEL_PARENT_TYPES.contains(&parent_type.as_str()) {
                    self.components.push(CachedComponent {
                        node_id: child_id.clone(),
                        parent_type: parent_type.clone(),
                    });
                }
                if child.child_ids.value().is_some_and(|ids| !ids.is_empty()) {
                    self.walk_children(graph, &child_id, inside_section);
                }
            } else {
                if has_frame_title(child, Some(parent_type.as_str())) {
                    self.frames.push(CachedFrame {
                        node_id: child_id.clone(),
                    });
                }
                if child.child_ids.value().is_some_and(|ids| !ids.is_empty()) {
                    self.walk_children(graph, &child_id, inside_section);
                }
            }
        }
    }
}
