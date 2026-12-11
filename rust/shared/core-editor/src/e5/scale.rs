//! `scale/`: the Scale tool's edits. A scale in progress captures the layers it scales, so every
//! update scales from where they were when it began, and shows through a node preview.

use js_json::Json;
use scene_graph::matrix::{IDENTITY, Mat3};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{Bounds, js_max, local_transform_from_world};
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::scene::scaling::{
    MIN_RESCALE, assert_rescale_factor, is_rescalable, scale_node_changes,
};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, Record, SceneNode, Slot};
use sg_script::Op;
use sg_script::encode::{enc_ids, enc_num};
use sg_script::read::{field, invalid};

use crate::layout::num;
use crate::{Editor, R, kind, node_id, unported};

/// A scale anchor: one of the grid's nine points or a canvas point.
#[derive(Clone, Debug)]
pub enum Anchor {
    Named(String),
    Point(f64, f64),
}

const ANCHORS: [(&str, f64, f64); 9] = [
    ("top-left", 0.0, 0.0),
    ("top", 0.5, 0.0),
    ("top-right", 1.0, 0.0),
    ("left", 0.0, 0.5),
    ("center", 0.5, 0.5),
    ("right", 1.0, 0.5),
    ("bottom-left", 0.0, 1.0),
    ("bottom", 0.5, 1.0),
    ("bottom-right", 1.0, 1.0),
];

/// The op's `anchor`: a named point, a `{x, y}` point, or the default `top-left`.
pub(super) fn read_anchor(op: Op<'_>) -> R<Anchor> {
    match field(op, "anchor") {
        None => Ok(Anchor::Named("top-left".to_owned())),
        Some(Json::Str(units)) => {
            let name = String::from_utf16_lossy(units);
            if ANCHORS.iter().any(|(n, ..)| *n == name) {
                Ok(Anchor::Named(name))
            } else {
                Err(invalid(format!(
                    "\"anchor\" must be one of {}",
                    ANCHORS.map(|(n, ..)| n).join(", ")
                )))
            }
        }
        Some(point @ Json::Obj(_)) => match (point.get("x"), point.get("y")) {
            (Some(Json::Num(x)), Some(Json::Num(y))) => Ok(Anchor::Point(*x, *y)),
            _ => Err(invalid("\"anchor\" must be a name or a point")),
        },
        Some(_) => Err(invalid("\"anchor\" must be a name or a point")),
    }
}

fn anchor_point(bounds: &Bounds, name: &str) -> (f64, f64) {
    let (x, y) = ANCHORS
        .iter()
        .find(|(n, ..)| *n == name)
        .map_or((0.0, 0.0), |(_, x, y)| (*x, *y));
    (bounds.x + bounds.width * x, bounds.y + bounds.height * y)
}

/// One layer a rescale scales, with its sublayers, as they were when it was captured.
#[derive(Debug)]
struct Root {
    id: JsString,
    nodes: Vec<SceneNode>,
    world: Mat3,
    parent_world: Mat3,
}

/// What a rescale scales, captured before it changes anything (`RescaleSnapshot`).
#[derive(Debug)]
pub struct Session {
    roots: Vec<Root>,
    bounds: Bounds,
}

/// `{...a, ...b}` for patches: a key already in `a` takes `b`'s value in place.
fn merge(into: &mut Vec<NodeField>, fields: Vec<NodeField>) {
    for field in fields {
        match into.iter_mut().find(|f| f.name() == field.name()) {
            Some(slot) => *slot = field,
            None => into.push(field),
        }
    }
}

/// The numeric fields a rescale scales (`SCALED_FIELDS` of scaling.rs).
const SCALED_FIELDS: [&str; 31] = [
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "x",
    "y",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
    "strokeWeight",
    "borderTopWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "borderRightWeight",
    "fontSize",
    "letterSpacing",
    "lineHeight",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "paddingBottom",
    "itemSpacing",
    "counterAxisSpacing",
    "gridRowGap",
    "gridColumnGap",
    "paragraphSpacing",
    "paragraphIndent",
];

fn record_number(record: &Record<Slot<f64>>, key: &str) -> Option<f64> {
    record
        .0
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| match v {
            Slot::Value(n) => Some(*n),
            Slot::Undefined => None,
        })
}

fn record_set(record: &mut Record<Slot<f64>>, key: &str, value: f64) {
    match record.0.iter_mut().find(|(k, _)| k == key) {
        Some(entry) => entry.1 = Slot::Value(value),
        None => record.0.push((JsString::from(key), Slot::Value(value))),
    }
}

/// `scaleVariableBindingUnits(node, factor, runs)` (variables/units.ts:83), the layer part;
/// runs that bind variables are not ported.
fn binding_units(
    node: &SceneNode,
    factor: f64,
    runs: &[scene_graph::types::StyleRun],
) -> R<Vec<NodeField>> {
    if runs
        .iter()
        .any(|run| matches!(run.style.bound_variables, Field::Value(_)))
    {
        return Err(unported("rescaling style runs bound to variables"));
    }
    let mut binding = node
        .variable_binding_scales
        .value()
        .cloned()
        .unwrap_or_default();
    let mut assignment = node
        .variable_assignment_scales
        .value()
        .cloned()
        .unwrap_or_default();
    let bound = node.bound_variables.value();
    let instance = kind(node) == "INSTANCE";
    for name in SCALED_FIELDS {
        if bound.is_some_and(|b| b.0.iter().any(|(k, _)| k == name)) {
            let current = record_number(&binding, name).unwrap_or(1.0);
            record_set(&mut binding, name, current * factor);
        }
        if instance {
            let current = record_number(&assignment, name).unwrap_or(1.0);
            record_set(&mut assignment, name, current * factor);
        }
    }
    Ok(vec![
        NodeField::Variablebindingscales(Slot::Value(binding)),
        NodeField::Variableassignmentscales(Slot::Value(assignment)),
    ])
}

/// `rescaleNodeTreeChanges(graph, nodes, rootId, scale)` over captured copies (tree.ts:52).
fn tree_changes(
    g: &Graph,
    nodes: &[SceneNode],
    root_id: &JsString,
    factor: f64,
) -> R<Vec<(JsString, NodePatch)>> {
    let mut changes: Vec<(JsString, NodePatch)> = Vec::new();
    for node in nodes {
        let id = node_id(node);
        let NodePatch(mut fields) = scale_node_changes(node, factor, id != *root_id)?;
        let runs = fields
            .iter()
            .find_map(|f| match f {
                NodeField::Styleruns(Slot::Value(runs)) => Some(runs.clone()),
                _ => None,
            })
            .unwrap_or_default();
        merge(&mut fields, binding_units(node, factor, &runs)?);
        let own = num(&node.component_scale);
        let component_scale = if g.find_instance_ancestor(&id).is_some() {
            own * factor
        } else {
            own
        };
        merge(
            &mut fields,
            vec![NodeField::Componentscale(Slot::Value(component_scale))],
        );
        match changes.iter_mut().find(|(k, _)| *k == id) {
            Some(entry) => entry.1 = NodePatch(fields),
            None => changes.push((id, NodePatch(fields))),
        }
    }
    Ok(changes)
}

/// `rescaleRoots(graph, ids)` (rescale.ts:44).
fn rescale_roots(g: &Graph, ids: &[JsString]) -> Vec<JsString> {
    let mut listed: Vec<JsString> = Vec::new();
    for id in ids {
        if !listed.contains(id) {
            listed.push(id.clone());
        }
    }
    listed
        .iter()
        .filter(|id| {
            let Some(node) = g.node(id) else { return false };
            if !is_rescalable(node) {
                return false;
            }
            let parent = node
                .parent_id
                .value()
                .cloned()
                .flatten()
                .filter(|p| !p.0.is_empty());
            if let Some(p) = &parent
                && g.find_instance_ancestor(p).is_some()
            {
                return false;
            }
            // `hasAncestorIn`: an ancestor listed too scales this layer with it.
            let mut current = parent;
            let mut steps = 0;
            while let Some(p) = current {
                if listed.contains(&p) {
                    return false;
                }
                steps += 1;
                if steps > 100_000 {
                    break;
                }
                current = g
                    .node(&p)
                    .and_then(|n| n.parent_id.value().cloned().flatten())
                    .filter(|p| !p.0.is_empty());
            }
            true
        })
        .cloned()
        .collect()
}

fn bounds_text(b: &Bounds) -> String {
    format!(
        r#"{{"x":{},"y":{},"width":{},"height":{}}}"#,
        enc_num(b.x),
        enc_num(b.y),
        enc_num(b.width),
        enc_num(b.height)
    )
}

impl Editor {
    /// `unlocked(ids)`: the layers whose `locked` is `false`.
    fn unlocked(g: &Graph, ids: &[JsString]) -> Vec<JsString> {
        ids.iter()
            .filter(|id| g.node(id).is_some_and(|n| n.locked.value() == Some(&false)))
            .cloned()
            .collect()
    }

    /// `rescaleBounds(graph, ids)`.
    fn rescale_bounds(g: &Graph, ids: &[JsString]) -> Option<Bounds> {
        let roots = rescale_roots(g, ids);
        if roots.is_empty() {
            return None;
        }
        let boxes: Vec<Bounds> = roots
            .iter()
            .filter_map(|id| g.node(id).map(|n| g.axis_aligned_world_bounds(n)))
            .collect();
        Some(compute_bounds(&boxes))
    }

    /// `scaleSelectionBounds()` as the driver writes it.
    pub fn scale_selection_bounds_text(&self, g: &Graph) -> String {
        let ids = Self::unlocked(g, &self.state.selected_ids);
        Self::rescale_bounds(g, &ids).map_or_else(|| "null".to_owned(), |b| bounds_text(&b))
    }

    /// `captureRescale(graph, ids)`.
    fn capture_rescale(g: &Graph, ids: &[JsString]) -> Option<Session> {
        let roots = rescale_roots(g, ids);
        if roots.is_empty() {
            return None;
        }
        let boxes: Vec<Bounds> = roots
            .iter()
            .filter_map(|id| g.node(id).map(|n| g.axis_aligned_world_bounds(n)))
            .collect();
        let roots = roots
            .iter()
            .filter_map(|id| {
                let node = g.node(id)?;
                let parent = node.parent_id.value().cloned().flatten();
                Some(Root {
                    id: id.clone(),
                    nodes: g
                        .rescale_subtree(id)
                        .iter()
                        .filter_map(|n| g.node(n).cloned())
                        .collect(),
                    world: g.world_matrix_of(node),
                    parent_world: parent.map_or(IDENTITY, |p| {
                        if p.0.is_empty() {
                            IDENTITY
                        } else {
                            g.parent_world_matrix_of(Some(&p))
                        }
                    }),
                })
            })
            .collect();
        Some(Session {
            roots,
            bounds: compute_bounds(&boxes),
        })
    }

    /// `rescaleChanges(graph, snapshot, factor, anchor)` (rescale.ts:104).
    fn rescale_changes(
        g: &Graph,
        snapshot: &Session,
        factor: f64,
        anchor: &Anchor,
    ) -> R<Vec<(JsString, NodePatch)>> {
        assert_rescale_factor(factor)?;
        let origin = match anchor {
            Anchor::Named(name) => anchor_point(&snapshot.bounds, name),
            Anchor::Point(x, y) => (*x, *y),
        };
        let mut changes: Vec<(JsString, NodePatch)> = Vec::new();
        for root in &snapshot.roots {
            for (id, change) in tree_changes(g, &root.nodes, &root.id, factor)? {
                match changes.iter_mut().find(|(k, _)| *k == id) {
                    Some(entry) => entry.1 = change,
                    None => changes.push((id, change)),
                }
            }
            let Some(original) = root.nodes.first() else {
                continue;
            };
            // `scaledRootPosition(root, original, factor, origin)` (rescale.ts:84).
            let corner = (
                origin.0 + (root.world[2] - origin.0) * factor,
                origin.1 + (root.world[5] - origin.1) * factor,
            );
            let mut world = root.world;
            world[2] = corner.0;
            world[5] = corner.1;
            let mut scaled = original.clone();
            scaled.width = Field::Value(num(&original.width) * factor);
            scaled.height = Field::Value(num(&original.height) * factor);
            let position = local_transform_from_world(&scaled, &world, &root.parent_world);
            if let (Some(position), Some(entry)) =
                (position, changes.iter_mut().find(|(k, _)| *k == root.id))
            {
                merge(
                    &mut entry.1.0,
                    vec![
                        NodeField::X(Slot::Value(position.x)),
                        NodeField::Y(Slot::Value(position.y)),
                    ],
                );
            }
        }
        Ok(changes)
    }

    /// `beginScale(ids, label)`: the session's bounds and roots as the driver writes them, or
    /// `null` when no layer can scale.
    pub fn begin_scale(&mut self, g: &mut Graph, ids: &[JsString], label: JsString) -> R<String> {
        let ids = Self::unlocked(g, ids);
        let Some(snapshot) = Self::capture_rescale(g, &ids) else {
            return Ok("null".to_owned());
        };
        self.begin_node_preview(g, label)?;
        let text = format!(
            r#"{{"bounds":{},"rootIds":{}}}"#,
            bounds_text(&snapshot.bounds),
            enc_ids(snapshot.roots.iter().map(|r| &r.id))
        );
        self.e5.scale = Some(snapshot);
        Ok(text)
    }

    /// `session.update(factor, anchor)`.
    pub fn scale_update(&mut self, g: &mut Graph, factor: f64, anchor: &Anchor) -> R<()> {
        let Some(session) = self.e5.scale.take() else {
            return Ok(());
        };
        let result = (|| {
            let factor = js_max(MIN_RESCALE, factor);
            for (id, change) in Self::rescale_changes(g, &session, factor, anchor)? {
                self.preview_update(g, &id, change)?;
            }
            Ok(())
        })();
        self.e5.scale = Some(session);
        result
    }

    /// `session.commit()`.
    pub fn scale_commit(&mut self, g: &mut Graph) -> R<()> {
        self.commit_preview(g)
    }

    /// `session.cancel()`.
    pub fn scale_cancel(&mut self, g: &mut Graph) -> R<()> {
        self.cancel_preview(g)
    }

    /// `scaleNodes(ids, factor, anchor)`: the ids of the layers it scaled.
    pub fn scale_nodes(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        factor: f64,
        anchor: &Anchor,
    ) -> R<Vec<JsString>> {
        if !factor.is_finite() || factor <= 0.0 || factor == 1.0 {
            return Ok(Vec::new());
        }
        let ids = Self::unlocked(g, ids);
        let Some(snapshot) = Self::capture_rescale(g, &ids) else {
            return Ok(Vec::new());
        };
        self.begin_node_preview(g, JsString::from("Scale"))?;
        let roots: Vec<JsString> = snapshot.roots.iter().map(|r| r.id.clone()).collect();
        self.e5.scale = Some(snapshot);
        self.scale_update(g, factor, anchor)?;
        self.commit_preview(g)?;
        Ok(roots)
    }
}
