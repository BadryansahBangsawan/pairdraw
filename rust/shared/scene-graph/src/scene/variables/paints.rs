//! Bound paints (`variables/paints.ts`): a paint bound to a color variable keeps its color as a
//! cache of the variable, refreshed when the color its variable gives the layer, or the layer's
//! modes, change. What each binding last applied lives in `Tables::applied`.

use std::collections::HashMap;

use super::Applied;
use super::resolve::{Fallback, ReaderMemo};
use crate::scene::fields::PatchExt;
use crate::scene::{Graph, GraphResult};
use crate::types::{Color, JsString, NodeField, NodePatch, SceneNode, Slot};

/// `AppliedBoundPaints` (paints.ts:121): what copied layers' bindings last applied, by layer id,
/// as a copy captured them.
pub type AppliedBoundPaints = HashMap<JsString, Vec<(JsString, Applied)>>;

/// `PaintBindingList`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintList {
    Fills,
    Strokes,
}

impl PaintList {
    pub fn as_str(self) -> &'static str {
        match self {
            PaintList::Fills => "fills",
            PaintList::Strokes => "strokes",
        }
    }
}

/// `Number(digits)` of a binding path's index.
fn index_of(digits: &str) -> f64 {
    digits.parse::<f64>().unwrap_or(f64::NAN)
}

/// `paintBindingTarget(field)` (fields.ts:122): `fills/<n>/color` or `strokes/<n>/color`.
pub fn paint_binding_target(field: &str) -> Option<(PaintList, f64)> {
    let rest = field.strip_suffix("/color")?;
    let (list, digits) = rest.split_once('/')?;
    let list = match list {
        "fills" => PaintList::Fills,
        "strokes" => PaintList::Strokes,
        _ => return None,
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((list, index_of(digits)))
}

/// `node[list].at(index)` of a whole-number index from a binding path.
fn at<T>(items: &[T], index: f64) -> Option<&T> {
    if index >= items.len() as f64 {
        return None;
    }
    items.get(index as usize)
}

/// A paint's color and opacity, as `paintColor` reads them.
fn paint(node: &SceneNode, list: PaintList, index: f64) -> Option<(Color, f64)> {
    match list {
        PaintList::Fills => node
            .fills
            .value()
            .and_then(|f| at(f, index))
            .map(|p| (p.color.clone(), p.opacity)),
        PaintList::Strokes => node
            .strokes
            .value()
            .and_then(|s| at(s, index))
            .map(|p| (p.color.clone(), p.opacity)),
    }
}

/// `BoundPaint`.
/// Sets the color and opacity of paint `index` of `list` in `updates`.
fn set_paint(updates: &mut NodePatch, list: PaintList, index: usize, color: Color, opacity: f64) {
    for field in &mut updates.0 {
        match (list, field) {
            (PaintList::Fills, NodeField::Fills(Slot::Value(paints))) => {
                if let Some(p) = paints.get_mut(index) {
                    p.color = color;
                    p.opacity = opacity;
                }
                return;
            }
            (PaintList::Strokes, NodeField::Strokes(Slot::Value(paints))) => {
                if let Some(p) = paints.get_mut(index) {
                    p.color = color;
                    p.opacity = opacity;
                }
                return;
            }
            _ => {}
        }
    }
}

struct Bound {
    field: JsString,
    list: PaintList,
    index: f64,
    variable_id: JsString,
}

/// `boundPaints(node)` (paints.ts:39).
fn bound_paints(node: &SceneNode) -> Vec<Bound> {
    let Some(bound) = node.bound_variables.value() else {
        return Vec::new();
    };
    bound
        .0
        .iter()
        .filter_map(|(field, variable_id)| {
            let (list, index) = paint_binding_target(&field.to_string())?;
            paint(node, list, index)?;
            Some(Bound {
                field: field.clone(),
                list,
                index,
                variable_id: variable_id.clone(),
            })
        })
        .collect()
}

/// `hasBoundPaints(node)` (paints.ts:49).
pub fn has_bound_paints(node: &SceneNode) -> bool {
    node.bound_variables.value().is_some_and(|b| {
        b.0.iter()
            .any(|(f, _)| paint_binding_target(&f.to_string()).is_some())
    })
}

/// Saved colors are single precision (paints.ts:67).
const COLOR_TOLERANCE: f64 = 1e-6;

fn same_color(a: &Color, b: &Color) -> bool {
    (a.r - b.r).abs() <= COLOR_TOLERANCE
        && (a.g - b.g).abs() <= COLOR_TOLERANCE
        && (a.b - b.b).abs() <= COLOR_TOLERANCE
        && (a.a - b.a).abs() <= COLOR_TOLERANCE
}

/// `paintColor(paint)`: the color with the opacity as alpha.
fn paint_color((color, opacity): &(Color, f64)) -> Color {
    Color {
        a: *opacity,
        b: color.b,
        g: color.g,
        r: color.r,
    }
}

/// `showsColor(paint, color)` (paints.ts:182).
fn shows_color(p: &(Color, f64), color: &Color) -> bool {
    same_color(&paint_color(p), color) && p.0.a == 1.0
}

type Modes = Vec<(JsString, Option<JsString>)>;

/// es-toolkit `isEqual` of two `explicitModes` records.
fn same_modes(a: &Modes, b: &Modes) -> bool {
    a.len() == b.len() && a.iter().all(|entry| b.contains(entry))
}

impl Graph {
    /// `explicitModes(graph, node, variableId)` (paints.ts:82).
    fn explicit_modes(&self, node_id: &JsString, variable_id: &JsString) -> Modes {
        self.collections_resolving(std::slice::from_ref(variable_id))
            .into_iter()
            .map(|c| {
                let mode = self.get_node_explicit_variable_mode_id(node_id, &c);
                (c, mode)
            })
            .collect()
    }

    fn applied_entry(&self, node_id: &JsString, field: &JsString) -> Option<&Applied> {
        self.vars
            .applied
            .get(node_id)?
            .iter()
            .find(|(f, _)| f == field)
            .map(|(_, a)| a)
    }

    /// `staleApplied(node, bound, paint, color, modes)` (paints.ts:98).
    fn stale_applied(
        &self,
        node_id: &JsString,
        bound: &Bound,
        p: &(Color, f64),
        color: &Color,
        modes: &Modes,
    ) -> bool {
        match self.applied_entry(node_id, &bound.field) {
            Some(entry) if entry.variable_id == bound.variable_id => {
                !same_color(&entry.color, color) || !same_modes(&entry.modes, modes)
            }
            _ => !same_color(&paint_color(p), color),
        }
    }

    /// `recordApplied(node, bound, color, modes)` (paints.ts:166).
    fn record_applied(&mut self, node_id: &JsString, bound: &Bound, color: &Color, modes: Modes) {
        let entries = self.vars.applied.entry(node_id.clone()).or_default();
        let applied = Applied {
            variable_id: bound.variable_id.clone(),
            color: color.clone(),
            modes,
        };
        match entries.iter_mut().find(|(f, _)| *f == bound.field) {
            Some(slot) => slot.1 = applied,
            None => entries.push((bound.field.clone(), applied)),
        }
    }

    /// `keepCopyBoundPaints(graph, target, updates)` (paints.ts:415): the paints an instance sync
    /// writes to a copy keep the copy's own color for each one still bound to the same variable,
    /// and take the variable's color for the copy once it is stale or bound anew. Sets the paints
    /// of `updates` in place.
    pub(crate) fn keep_copy_bound_paints(&mut self, target_id: &JsString, updates: &mut NodePatch) {
        let Some(target) = self.nodes.get(target_id).cloned() else {
            return;
        };
        let own_bound = target.bound_variables.value().cloned().unwrap_or_default();
        let bindings = match updates.field("boundVariables") {
            Some(NodeField::Boundvariables(Slot::Value(record))) => record.clone(),
            _ => own_bound.clone(),
        };
        for list in [PaintList::Fills, PaintList::Strokes] {
            let own_len = match list {
                PaintList::Fills => target.fills.value().map_or(0, Vec::len),
                PaintList::Strokes => target.strokes.value().map_or(0, Vec::len),
            };
            let written = matches!(
                updates.field(list.as_str()),
                Some(NodeField::Fills(Slot::Value(_)) | NodeField::Strokes(Slot::Value(_)))
            );
            let rebound = (0..own_len).any(|index| {
                let field = format!("{}/{index}/color", list.as_str());
                bindings
                    .get(&field)
                    .is_some_and(|v| own_bound.get(&field) != Some(v))
            });
            if !written && rebound {
                match list {
                    PaintList::Fills => updates.put(NodeField::Fills(Slot::Value(
                        target.fills.value().cloned().unwrap_or_default(),
                    ))),
                    PaintList::Strokes => updates.put(NodeField::Strokes(Slot::Value(
                        target.strokes.value().cloned().unwrap_or_default(),
                    ))),
                }
            }
            let len = match updates.field(list.as_str()) {
                Some(NodeField::Fills(Slot::Value(v))) => v.len(),
                Some(NodeField::Strokes(Slot::Value(v))) => v.len(),
                _ => 0,
            };
            let mut memo = ReaderMemo::new();
            for index in 0..len {
                let field = format!("{}/{index}/color", list.as_str());
                let Some(variable_id) = bindings.get(&field).filter(|v| !v.0.is_empty()).cloned()
                else {
                    continue;
                };
                #[expect(clippy::cast_precision_loss, reason = "a paint index")]
                let bound = Bound {
                    field: JsString(field.encode_utf16().collect()),
                    list,
                    index: index as f64,
                    variable_id: variable_id.clone(),
                };
                #[expect(clippy::cast_precision_loss, reason = "a paint index")]
                let own = paint(&target, list, index as f64);
                let keeps = own.is_some() && own_bound.get(&field) == Some(&variable_id);
                if keeps && let Some((color, opacity)) = &own {
                    set_paint(updates, list, index, color.clone(), *opacity);
                }
                let Some(color) =
                    self.node_color_memo(target_id, &variable_id, Fallback::Active, &mut memo)
                else {
                    continue;
                };
                let modes = self.explicit_modes(target_id, &variable_id);
                let stale = match &own {
                    Some(p) if keeps => self.stale_applied(target_id, &bound, p, &color, &modes),
                    _ => true,
                };
                if stale {
                    set_paint(
                        updates,
                        list,
                        index,
                        Color {
                            a: 1.0,
                            ..color.clone()
                        },
                        color.a,
                    );
                }
                self.record_applied(target_id, &bound, &color, modes);
            }
        }
    }

    /// `paintColorApplied(node, field)` (paints.ts:59).
    pub fn paint_color_applied(&self, node_id: &JsString, field: &JsString) -> bool {
        self.applied_entry(node_id, field).is_some()
    }

    /// `copyAppliedBoundPaints(source, copy)` (paints.ts:111).
    pub(crate) fn copy_applied_bound_paints(&mut self, source: &JsString, copy: &JsString) {
        if let Some(entries) = self.vars.applied.get(source).cloned() {
            self.vars.applied.insert(copy.clone(), entries);
        }
    }

    /// `captureAppliedBoundPaints(graph, nodeIds)` (paints.ts:127): the colours the bindings of
    /// the layers `ids` names last applied, by layer id, for a copy to carry.
    pub fn capture_applied_bound_paints(&self, ids: &[JsString]) -> AppliedBoundPaints {
        let mut captured = AppliedBoundPaints::new();
        for id in ids {
            if !self.nodes.contains_key(id) {
                continue;
            }
            if let Some(entries) = self.vars.applied.get(id) {
                captured.insert(id.clone(), entries.clone());
            }
        }
        captured
    }

    /// `keepPastedBoundPaints(graph, copies, applied)` (paints.ts:147): each pasted layer with
    /// bound paints takes the colours its source's bindings had last applied when it was copied,
    /// then refreshes; one whose source captured none counts its own paints as applied. `copies`
    /// maps each copied layer's id to its copy's, in the paste's order.
    pub fn keep_pasted_bound_paints(
        &mut self,
        copies: &[(JsString, JsString)],
        applied: &AppliedBoundPaints,
    ) -> GraphResult<()> {
        for (source_id, copy_id) in copies {
            let Some(copy) = self.nodes.get(copy_id) else {
                continue;
            };
            if !has_bound_paints(copy) {
                continue;
            }
            let Some(entries) = applied.get(source_id) else {
                let written = NodePatch(vec![
                    NodeField::Fills(Slot::Value(copy.fills.value().cloned().unwrap_or_default())),
                    NodeField::Strokes(Slot::Value(
                        copy.strokes.value().cloned().unwrap_or_default(),
                    )),
                ]);
                self.record_written_bound_paints(copy_id, &written);
                continue;
            };
            self.vars.applied.insert(copy_id.clone(), entries.clone());
            self.refresh(copy_id, &|_| false)?;
        }
        Ok(())
    }

    /// `copiesComponentPaints(graph, node, list)` (paints.ts:196).
    pub fn copies_component_paints(&self, node_id: &JsString, list: PaintList) -> bool {
        let mut copied = false;
        let overriding = self.closest(node_id, &mut |_, current| {
            if current.type_.value().map(|t| t.as_str()) != Some("INSTANCE") {
                return Ok(false);
            }
            copied = true;
            let instance = current.id.value().cloned().unwrap_or_default();
            Ok(current.instance_overrides.value().is_some_and(|state| {
                super::commands::has_override(state, &instance, node_id, list.as_str())
            }))
        });
        copied && !matches!(overriding, Ok(Some(_)))
    }

    /// `writePaints(graph, node, changes)` (paints.ts:213).
    fn write_paints(&mut self, node_id: &JsString, changes: NodePatch) -> GraphResult<()> {
        let derived = [PaintList::Fills, PaintList::Strokes]
            .into_iter()
            .all(|list| !changes.has(list.as_str()) || self.copies_component_paints(node_id, list));
        if derived {
            self.apply_component_derived_during(|g| g.update_node(node_id, changes))
        } else {
            self.update_node(node_id, changes)
        }
    }

    /// `refresh(graph, node, forced)` (paints.ts:226).
    fn refresh(
        &mut self,
        node_id: &JsString,
        forced: &dyn Fn(&JsString) -> bool,
    ) -> GraphResult<()> {
        let Some(node) = self.nodes.get(node_id) else {
            return Ok(());
        };
        let bounds = bound_paints(node);
        let mut fills = None;
        let mut strokes = None;
        let mut memo = ReaderMemo::new();
        for bound in &bounds {
            let Some(color) =
                self.node_color_memo(node_id, &bound.variable_id, Fallback::Active, &mut memo)
            else {
                continue;
            };
            let Some(node) = self.nodes.get(node_id) else {
                continue;
            };
            let Some(p) = paint(node, bound.list, bound.index) else {
                continue;
            };
            let modes = self.explicit_modes(node_id, &bound.variable_id);
            let stale = self.stale_applied(node_id, bound, &p, &color, &modes);
            self.record_applied(node_id, bound, &color, modes);
            if (!forced(&bound.field) && !stale) || shows_color(&p, &color) {
                continue;
            }
            let Some(node) = self.nodes.get(node_id) else {
                continue;
            };
            let index = bound.index as usize;
            match bound.list {
                PaintList::Fills => {
                    let list = fills
                        .get_or_insert_with(|| node.fills.value().cloned().unwrap_or_default());
                    if let Some(p) = list.get_mut(index) {
                        p.color = Color {
                            a: 1.0,
                            ..color.clone()
                        };
                        p.opacity = color.a;
                    }
                }
                PaintList::Strokes => {
                    let list = strokes
                        .get_or_insert_with(|| node.strokes.value().cloned().unwrap_or_default());
                    if let Some(p) = list.get_mut(index) {
                        p.color = Color {
                            a: 1.0,
                            ..color.clone()
                        };
                        p.opacity = color.a;
                    }
                }
            }
        }
        let mut changes = NodePatch::default();
        if let Some(fills) = fills {
            changes.put(NodeField::Fills(Slot::Value(fills)));
        }
        if let Some(strokes) = strokes {
            changes.put(NodeField::Strokes(Slot::Value(strokes)));
        }
        if changes.0.is_empty() {
            return Ok(());
        }
        self.write_paints(node_id, changes)
    }

    /// `refreshBoundPaints(graph, node)` (paints.ts:268).
    pub fn refresh_bound_paints(&mut self, node_id: &JsString) -> GraphResult<()> {
        if self.nodes.get(node_id).is_some_and(has_bound_paints) {
            self.refresh(node_id, &|_| false)?;
        }
        Ok(())
    }

    /// `applyBoundPaintColor(graph, node, field)` (paints.ts:277).
    pub fn apply_bound_paint_color(
        &mut self,
        node_id: &JsString,
        field: &JsString,
    ) -> GraphResult<()> {
        if paint_binding_target(&field.to_string()).is_some() {
            let target = field.clone();
            self.refresh(node_id, &move |bound| *bound == target)?;
        }
        Ok(())
    }

    /// `subtreeNodes(graph, roots)` (subtree.ts:5): ids in the order the walk finds them.
    pub fn subtree_nodes(&self, roots: &[JsString]) -> Vec<JsString> {
        let mut out = Vec::new();
        let mut pending: Vec<JsString> = roots.to_vec();
        while let Some(id) = pending.pop() {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            out.push(id);
            pending.extend(node.child_ids.value().cloned().unwrap_or_default());
        }
        out
    }

    /// `applyBoundPaintColorsIn(graph, rootId)` (paints.ts:291).
    pub fn apply_bound_paint_colors_in(&mut self, root: &JsString) -> GraphResult<()> {
        for id in self.subtree_nodes(std::slice::from_ref(root)) {
            if self.nodes.get(&id).is_some_and(has_bound_paints) {
                self.refresh(&id, &|_| true)?;
            }
        }
        Ok(())
    }

    /// `refreshBoundPaintsIn(graph, rootId)` (paints.ts:303).
    pub fn refresh_bound_paints_in(&mut self, root: &JsString) -> GraphResult<()> {
        for id in self.subtree_nodes(std::slice::from_ref(root)) {
            self.refresh_bound_paints(&id)?;
        }
        Ok(())
    }

    /// `recordWrittenBoundPaints(graph, node, written)` (paints.ts:316).
    pub fn record_written_bound_paints(&mut self, node_id: &JsString, written: &NodePatch) {
        let Some(node) = self.nodes.get(node_id) else {
            return;
        };
        let mut memo = ReaderMemo::new();
        for bound in bound_paints(node) {
            if !written.has(bound.list.as_str()) {
                continue;
            }
            if let Some(color) =
                self.node_color_memo(node_id, &bound.variable_id, Fallback::Active, &mut memo)
            {
                let modes = self.explicit_modes(node_id, &bound.variable_id);
                self.record_applied(node_id, &bound, &color, modes);
            }
        }
    }

    /// `shownPaintBindings(graph, node)` (paints.ts:337): the fills and strokes the layer shows.
    pub fn shown_paint_bindings(&self, node_id: &JsString) -> NodePatch {
        let mut changes = NodePatch::default();
        let Some(node) = self.nodes.get(node_id) else {
            return changes;
        };
        let mut fills: Option<Vec<_>> = None;
        let mut strokes: Option<Vec<_>> = None;
        let mut memo = ReaderMemo::new();
        for bound in bound_paints(node) {
            if self.paint_color_applied(node_id, &bound.field) {
                continue;
            }
            let Some(color) =
                self.node_color_memo(node_id, &bound.variable_id, Fallback::Active, &mut memo)
            else {
                continue;
            };
            let Some(p) = paint(node, bound.list, bound.index) else {
                continue;
            };
            if shows_color(&p, &color) {
                continue;
            }
            let index = bound.index as usize;
            match bound.list {
                PaintList::Fills => {
                    let list = fills
                        .get_or_insert_with(|| node.fills.value().cloned().unwrap_or_default());
                    if let Some(p) = list.get_mut(index) {
                        p.color = Color {
                            a: 1.0,
                            ..color.clone()
                        };
                        p.opacity = color.a;
                    }
                }
                PaintList::Strokes => {
                    let list = strokes
                        .get_or_insert_with(|| node.strokes.value().cloned().unwrap_or_default());
                    if let Some(p) = list.get_mut(index) {
                        p.color = Color {
                            a: 1.0,
                            ..color.clone()
                        };
                        p.opacity = color.a;
                    }
                }
            }
        }
        if let Some(fills) = fills {
            changes.put(NodeField::Fills(Slot::Value(fills)));
        }
        if let Some(strokes) = strokes {
            changes.put(NodeField::Strokes(Slot::Value(strokes)));
        }
        changes
    }

    /// `refreshMovedBoundPaints(graph, nodeId, previousParentId)` (paints.ts:366).
    pub(crate) fn refresh_moved_bound_paints(
        &mut self,
        node_id: &JsString,
        previous_parent: Option<&JsString>,
    ) -> GraphResult<()> {
        if self.depths.imported_state > 0 || self.vars.collections.is_empty() {
            return Ok(());
        }
        let Some(parent) = self
            .nodes
            .get(node_id)
            .and_then(|n| crate::scene::truthy_id(&n.parent_id))
            .cloned()
        else {
            return Ok(());
        };
        let previous = previous_parent
            .filter(|p| !p.0.is_empty() && self.nodes.contains_key(*p))
            .cloned();
        let changed: Vec<JsString> = self
            .vars
            .collections
            .keys()
            .filter(|c| match &previous {
                None => true,
                Some(prev) => {
                    self.get_node_explicit_variable_mode_id(prev, c)
                        != self.get_node_explicit_variable_mode_id(&parent, c)
                }
            })
            .cloned()
            .collect();
        if changed.is_empty() {
            return Ok(());
        }
        let mut reaches: Vec<(JsString, bool)> = Vec::new();
        for id in self.subtree_nodes(std::slice::from_ref(node_id)) {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            let mut any = false;
            for bound in bound_paints(node) {
                let found = match reaches.iter().find(|(v, _)| *v == bound.variable_id) {
                    Some((_, found)) => *found,
                    None => {
                        let found = self
                            .collections_resolving(std::slice::from_ref(&bound.variable_id))
                            .iter()
                            .any(|c| changed.contains(c));
                        reaches.push((bound.variable_id.clone(), found));
                        found
                    }
                };
                if found {
                    any = true;
                    break;
                }
            }
            if any {
                self.refresh(&id, &|_| false)?;
            }
        }
        Ok(())
    }
}
