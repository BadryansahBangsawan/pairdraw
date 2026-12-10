//! Selection that walks the layer tree (`editor/selection/navigation.ts`), enters and leaves
//! containers (`selection/container.ts`), and selects at a point (`selection/hit-test.ts`, with no
//! renderer, as a headless editor has none).

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use crate::{Editor, R, child_ids, generated_frame_owner, kind, node_id, truthy_parent};

/// `isGeneratedFrame(node)`.
fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(kind(node), "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR")
}

impl Editor {
    /// The selected layers that exist, as the graph holds them.
    fn live_selected(&self, g: &Graph) -> Vec<SceneNode> {
        self.selected_nodes(g)
    }

    /// `selectChildren()` (navigation.ts:21).
    pub fn select_children(&mut self, g: &Graph) -> R<()> {
        let nodes = self.live_selected(g);
        let opens = |n: &SceneNode| !is_generated_frame(n) && !child_ids(n).is_empty();
        if !nodes.iter().any(opens) {
            return Ok(());
        }
        let ids: Vec<JsString> = nodes
            .iter()
            .flat_map(|n| {
                if opens(n) {
                    child_ids(n).to_vec()
                } else {
                    vec![node_id(n)]
                }
            })
            .collect();
        self.select(g, &ids, false)
    }

    /// `selectParent()` (navigation.ts:31).
    pub fn select_parent(&mut self, g: &Graph) -> R<()> {
        let nodes = self.live_selected(g);
        let parents: Vec<JsString> = nodes
            .iter()
            .map(|n| match truthy_parent(n).and_then(|p| g.node(p)) {
                Some(parent) if kind(parent) != "CANVAS" => node_id(parent),
                _ => node_id(n),
            })
            .collect();
        if parents.iter().zip(&nodes).any(|(id, n)| *id != node_id(n)) {
            return self.select(g, &parents, false);
        }
        Ok(())
    }

    /// `selectSibling(step)` (navigation.ts:44): `1` for the next, `-1` for the previous.
    pub fn select_sibling(&mut self, g: &Graph, step: i64) -> R<()> {
        let nodes = self.live_selected(g);
        if nodes.is_empty() {
            return Ok(());
        }
        let mut ids = Vec::with_capacity(nodes.len());
        for n in &nodes {
            if generated_frame_owner(g, n)?.is_some() {
                ids.push(node_id(n));
                continue;
            }
            let siblings: Vec<JsString> = truthy_parent(n)
                .and_then(|p| g.node(p))
                .map(|p| child_ids(p).to_vec())
                .unwrap_or_default();
            let id = node_id(n);
            match siblings.iter().position(|s| *s == id) {
                None => ids.push(id),
                Some(index) => {
                    let len = siblings.len() as i64;
                    let at = (index as i64 - step + len).rem_euclid(len);
                    ids.push(siblings[at as usize].clone());
                }
            }
        }
        self.select(g, &ids, false)
    }

    /// `enterContainerOf(nodeId)` (container.ts:19).
    pub fn enter_container_of(&mut self, g: &mut Graph, id: &JsString) {
        let parent = g.node(id).and_then(|n| match &n.parent_id {
            scene_graph::types::Field::Value(Some(p)) => Some(p.clone()),
            _ => None,
        });
        let entered = match parent {
            Some(p) if !p.0.is_empty() && p != self.state.current_page_id => {
                (!g.is_open_container(&p)).then_some(p)
            }
            _ => None,
        };
        self.state.entered_container_id = entered;
    }

    /// `exitContainer()` (container.ts:26).
    pub fn exit_container(&mut self, g: &Graph) {
        let Some(entered) = self
            .state
            .entered_container_id
            .clone()
            .filter(|id| !id.0.is_empty())
        else {
            return;
        };
        let parent = g.node(&entered).and_then(truthy_parent).cloned();
        self.state.entered_container_id = parent.filter(|p| *p != self.state.current_page_id);
        self.set_selected_ids(vec![entered]);
    }

    pub fn exit_containers(&mut self) {
        self.state.entered_container_id = None;
    }

    /// `validateEnteredContainer()`, as the editor offers it.
    pub fn validate_container(&mut self, g: &Graph) {
        self.validate_entered_container(g);
    }

    /// `selectAtPoint(cx, cy)` (hit-test.ts:57) with no renderer: no label and no layer is hit,
    /// so only a frame or section whose empty area is under the point is selected.
    pub fn select_at_point(&mut self, g: &mut Graph, x: f64, y: f64) -> R<()> {
        let scope = self
            .state
            .entered_container_id
            .clone()
            .unwrap_or_else(|| self.state.current_page_id.clone());
        match g.hit_test_open_container(x, y, &scope)? {
            Some(hit) => {
                if !self.state.selected_ids.contains(&hit) {
                    self.select(g, &[hit], false)?;
                }
            }
            None => self.clear_selection(),
        }
        Ok(())
    }
}
