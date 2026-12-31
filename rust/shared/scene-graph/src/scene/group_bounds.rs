//! Group and boolean fitting (`group-bounds.ts`, slice S2): a group's box around its layers, and
//! refitting the groups around moved layers with undo and redo.

use std::collections::HashSet;

use indexmap::IndexMap;

use super::coordinate::Bounds;
use super::fields::{PatchExt, get, to_patch, undefined_field};
use super::values::{bool_truthy, num};
use super::{Graph, GraphResult, kind_of, truthy_id};
use crate::types::{
    ConnectorEndpoint, Field, JsString, NodeField, NodePatch, SceneNode, Slot, Vector,
};

/// What `fitEnclosingGroups` changed (`GroupFit`, group-bounds.ts:12). Placements are patches of
/// `x`, `y`, `width`, `height` and, for a connector, its two ends.
#[derive(Clone, Debug, Default)]
pub struct GroupFit {
    pub before: IndexMap<JsString, NodePatch>,
    pub after: IndexMap<JsString, NodePatch>,
    /// Emptied groups, outermost last, with their index in their parent.
    pub removed: Vec<(SceneNode, f64)>,
}

/// `GroupFitOptions.booleanBounds`: a boolean's result box in its parent's space, or none.
pub type BooleanBounds<'a> = &'a dyn Fn(&Graph, &SceneNode) -> Option<Bounds>;

fn key(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn is_fitted(node: &SceneNode) -> bool {
    matches!(kind_of(node), "GROUP" | "BOOLEAN_OPERATION")
}

/// `node[name]`, a missing key read as `undefined`.
fn read(node: &SceneNode, name: &str) -> Option<NodeField> {
    get(node, name).or_else(|| undefined_field(name))
}

/// `placement(node)` (group-bounds.ts:27).
fn placement(node: &SceneNode) -> NodePatch {
    let mut names = vec!["x", "y", "width", "height"];
    if kind_of(node) == "CONNECTOR" {
        names.extend(["connectorStart", "connectorEnd"]);
    }
    NodePatch(names.into_iter().filter_map(|n| read(node, n)).collect())
}

fn slot<T: Clone>(field: &Field<T>) -> Slot<T> {
    match field {
        Field::Value(v) => Slot::Value(v.clone()),
        Field::Absent | Field::Undefined => Slot::Undefined,
    }
}

/// `shiftedEnd(end, dx, dy)` (group-bounds.ts:38): a free end moves with the group's shift.
fn shifted_end(
    end: &Field<Option<ConnectorEndpoint>>,
    dx: f64,
    dy: f64,
) -> Slot<Option<ConnectorEndpoint>> {
    match end {
        Field::Value(Some(e)) if e.node_id.is_none() => Slot::Value(Some(ConnectorEndpoint {
            position: Vector {
                x: e.position.x - dx,
                y: e.position.y - dy,
            },
            ..e.clone()
        })),
        other => slot(other),
    }
}

/// `shiftedBack(child, dx, dy)` (group-bounds.ts:96).
fn shifted_back(child: &SceneNode, dx: f64, dy: f64) -> NodePatch {
    let mut patch = vec![
        NodeField::X(Slot::Value(num(&child.x) - dx)),
        NodeField::Y(Slot::Value(num(&child.y) - dy)),
    ];
    if kind_of(child) == "CONNECTOR" {
        patch.push(NodeField::Connectorstart(shifted_end(
            &child.connector_start,
            dx,
            dy,
        )));
        patch.push(NodeField::Connectorend(shifted_end(
            &child.connector_end,
            dx,
            dy,
        )));
    }
    NodePatch(patch)
}

fn bounds_patch(b: &Bounds) -> NodePatch {
    NodePatch(vec![
        NodeField::X(Slot::Value(b.x)),
        NodeField::Y(Slot::Value(b.y)),
        NodeField::Width(Slot::Value(b.width)),
        NodeField::Height(Slot::Value(b.height)),
    ])
}

/// `groupBoundingLayers(children)` (group-bounds.ts:72): shown layers, and above the first mask
/// only masks.
fn group_bounding_layers<'n>(children: &[&'n SceneNode]) -> Vec<&'n SceneNode> {
    let shown: Vec<&SceneNode> = children
        .iter()
        .copied()
        .filter(|c| bool_truthy(&c.visible))
        .collect();
    let Some(first_mask) = shown.iter().position(|c| bool_truthy(&c.is_mask)) else {
        return shown;
    };
    let mut layers = shown[..first_mask].to_vec();
    layers.extend(
        shown[first_mask..]
            .iter()
            .copied()
            .filter(|c| bool_truthy(&c.is_mask)),
    );
    layers
}

impl Graph {
    /// `groupBounds(graph, children, parentId, origin)` (group-bounds.ts:82).
    pub fn group_bounds(
        &self,
        children: &[&SceneNode],
        parent: &JsString,
        origin: (f64, f64),
    ) -> Bounds {
        let layers = group_bounding_layers(children);
        if layers.is_empty() {
            return Bounds {
                x: origin.0,
                y: origin.1,
                width: 0.0,
                height: 0.0,
            };
        }
        self.axis_aligned_bounds_in_parent(&layers, parent)
    }

    /// `fittedAncestors(graph, parentIds)` (group-bounds.ts:49): groups and booleans holding the
    /// parents, innermost first.
    fn fitted_ancestors(&self, parent_ids: &[JsString]) -> Vec<JsString> {
        let mut found: IndexMap<JsString, f64> = IndexMap::new();
        // A walk that reaches a holder found before ends there, as everything above it is in
        // already: a file of nested groups walked from each costs the cube of its depth. In a
        // loop of parents a depth depends on where the walk began, so from then on each is whole.
        let mut looped = false;
        for parent in parent_ids {
            let mut chain: Vec<JsString> = Vec::new();
            let mut seen: HashSet<JsString> = HashSet::new();
            let mut above = 0.0;
            let mut node = self.nodes.get(parent);
            while let Some(n) = node.filter(|n| is_fitted(n)) {
                let id = key(n);
                if !looped && let Some(depth) = found.get(&id) {
                    above = *depth;
                    break;
                }
                if !seen.insert(id.clone()) {
                    looped = true;
                    break;
                }
                chain.push(id);
                node = truthy_id(&n.parent_id).and_then(|id| self.nodes.get(id));
            }
            let len = chain.len();
            for (index, id) in chain.into_iter().enumerate() {
                let depth = above + (len - index) as f64;
                let entry = found.entry(id).or_insert(0.0);
                *entry = entry.max(depth);
            }
        }
        let mut list: Vec<(JsString, f64)> = found.into_iter().collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        list.into_iter().map(|(id, _)| id).collect()
    }

    /// `fitGroup` (group-bounds.ts:108). A boolean's box comes from the measurer when one is given,
    /// as `GroupFitOptions.booleanBounds` does; a group's, or an unmeasured boolean's, from its
    /// layers.
    fn fit_group(
        &mut self,
        group_id: &JsString,
        children: &[JsString],
        fit: &mut GroupFit,
        boolean_bounds: Option<BooleanBounds<'_>>,
    ) -> GraphResult<()> {
        let Some(group) = self.nodes.get(group_id) else {
            return Ok(());
        };
        let rotation_zero = group.rotation.value().is_some_and(|r| *r == 0.0);
        let Some(parent) = truthy_id(&group.parent_id).cloned() else {
            return Ok(());
        };
        if !rotation_zero || bool_truthy(&group.flip_x) || bool_truthy(&group.flip_y) {
            return Ok(());
        }
        let measured = if kind_of(group) == "BOOLEAN_OPERATION" {
            let group = group.clone();
            boolean_bounds.and_then(|measure| measure(self, &group))
        } else {
            None
        };
        let nodes: Vec<&SceneNode> = children
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .collect();
        let bounds = measured
            .unwrap_or_else(|| self.group_bounds(&nodes, &parent, (num(&group.x), num(&group.y))));
        let dx = bounds.x - num(&group.x);
        let dy = bounds.y - num(&group.y);
        if dx == 0.0
            && dy == 0.0
            && bounds.width == num(&group.width)
            && bounds.height == num(&group.height)
        {
            return Ok(());
        }
        let all: Vec<JsString> = std::iter::once(group_id.clone())
            .chain(children.iter().cloned())
            .collect();
        for id in &all {
            if !fit.before.contains_key(id)
                && let Some(n) = self.nodes.get(id)
            {
                fit.before.insert(id.clone(), placement(n));
            }
        }
        self.update_node(group_id, bounds_patch(&bounds))?;
        for id in children {
            let Some(child) = self.nodes.get(id) else {
                continue;
            };
            let patch = shifted_back(child, dx, dy);
            self.update_node(id, patch)?;
        }
        for id in &all {
            if let Some(n) = self.nodes.get(id) {
                fit.after.insert(id.clone(), placement(n));
            }
        }
        Ok(())
    }

    /// `removeEmptyGroup` (group-bounds.ts:135).
    fn remove_empty_group(&mut self, group_id: &JsString, fit: &mut GroupFit) -> GraphResult<()> {
        let Some(group) = self.nodes.get(group_id) else {
            return Ok(());
        };
        let Some(parent) = truthy_id(&group.parent_id) else {
            return Ok(());
        };
        if kind_of(group) != "GROUP" {
            return Ok(());
        }
        let index = self
            .nodes
            .get(parent)
            .and_then(|p| p.child_ids.value())
            .and_then(|ids| ids.iter().position(|c| c == group_id))
            .map_or(-1.0, |i| i as f64);
        fit.removed.push((group.clone(), index));
        self.delete_node(group_id)
    }

    /// `fitEnclosingGroups(graph, parentIds)` (group-bounds.ts:161), without a boolean measurer.
    /// `fits` counts the groups looked at, as the module counter `groupFits` does.
    pub fn fit_enclosing_groups(
        &mut self,
        parent_ids: &[JsString],
        fits: &mut f64,
    ) -> GraphResult<Option<GroupFit>> {
        self.fit_enclosing_groups_with(parent_ids, fits, None)
    }

    /// `fitEnclosingGroups(graph, parentIds, { booleanBounds })` (group-bounds.ts:161): `measure`
    /// is `booleanBounds`, the tight box of a boolean's result in its parent's space; a boolean it
    /// gives nothing for falls back to its operands' box, as TS's `??` does.
    pub fn fit_enclosing_groups_with(
        &mut self,
        parent_ids: &[JsString],
        fits: &mut f64,
        measure: Option<BooleanBounds<'_>>,
    ) -> GraphResult<Option<GroupFit>> {
        let mut fit = GroupFit::default();
        for group in self.fitted_ancestors(parent_ids) {
            *fits += 1.0;
            let children = self.get_children(&group);
            if children.is_empty() {
                self.remove_empty_group(&group, &mut fit)?;
            } else {
                self.fit_group(&group, &children, &mut fit, measure)?;
            }
        }
        Ok((!fit.before.is_empty() || !fit.removed.is_empty()).then_some(fit))
    }

    /// `redoGroupFit(graph, fit)` (group-bounds.ts:177).
    pub fn redo_group_fit(&mut self, fit: &GroupFit) -> GraphResult<()> {
        for (id, value) in &fit.after {
            self.update_node(id, value.clone())?;
        }
        for (node, _) in &fit.removed {
            self.delete_node(&key(node))?;
        }
        Ok(())
    }

    /// `undoGroupFit(graph, fit)` (group-bounds.ts:183).
    pub fn undo_group_fit(&mut self, fit: &GroupFit) -> GraphResult<()> {
        for (node, index) in fit.removed.iter().rev() {
            let parent = match &node.parent_id {
                Field::Value(Some(p)) => p.clone(),
                _ => self.root_id.clone(),
            };
            let mut overrides = to_patch(node);
            overrides.put(NodeField::Childids(Slot::Value(Vec::new())));
            self.create_node(kind_of(node), &parent, &overrides)?;
            if *index >= 0.0 {
                self.insert_child_at(&key(node), &parent, *index)?;
            }
        }
        for (id, value) in &fit.before {
            self.update_node(id, value.clone())?;
        }
        Ok(())
    }
}
