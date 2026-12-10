//! `editor/nudge.ts`: arrow-key nudges, which reorder a layer inside its auto layout flow and
//! move every other layer, recorded as one step once the keys pause. The pause is the TS timer;
//! here it ends at [`Editor::flush_nudge`], which undo and redo call first, as TS does.

use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use scene_graph::scene::Graph;
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodeField, Slot};

use super::{e, flag, mode, num};
use crate::{Act, Editor, R, child_ids, patch};

/// The nudge run still open: what TS keeps in `createNudgeActions`' closure.
#[derive(Clone, Debug, Default)]
pub struct Nudge {
    originals: Option<IndexMap<JsString, (f64, f64)>>,
    reorder: Option<IndexMap<JsString, Vec<JsString>>>,
    /// The commit timer is set.
    pending: bool,
    /// `closeNudgeEdit`: the handle of the open edit.
    edit: Option<usize>,
}

/// `flowStep(parent, dx, dy)`.
fn flow_step(parent: &scene_graph::types::SceneNode, dx: f64, dy: f64) -> i8 {
    let row = mode(parent) == "HORIZONTAL";
    let along = if row { dx } else { dy };
    let rtl = row && e(&parent.layout_direction, |d| d.as_str()) == "RTL";
    let visual = if rtl { -along } else { along };
    if visual == 0.0 {
        0
    } else if visual > 0.0 {
        1
    } else {
        -1
    }
}

/// `steppedFlow(flow, selected, step)`.
fn stepped_flow(flow: &[JsString], selected: &IndexSet<JsString>, step: i8) -> Vec<JsString> {
    let mut order = flow.to_vec();
    let len = order.len();
    let indices: Vec<usize> = if step > 0 {
        (0..len).rev().collect()
    } else {
        (0..len).collect()
    };
    for i in indices {
        let Some(j) = i.checked_add_signed(isize::from(step)) else {
            continue;
        };
        if !selected.contains(&order[i]) || j >= len || selected.contains(&order[j]) {
            continue;
        }
        order.swap(i, j);
    }
    order
}

fn absolute(node: &scene_graph::types::SceneNode) -> bool {
    e(&node.layout_positioning, |p| p.as_str()) == "ABSOLUTE"
}

impl Editor {
    /// `flowParent(ctx, node)`: the row or column an arrow key moves the layer along.
    fn flow_parent(g: &Graph, id: &JsString) -> Option<JsString> {
        let node = g.node(id)?;
        if absolute(node) {
            return None;
        }
        let parent_id = crate::truthy_parent(node)?;
        let parent = g.node(parent_id)?;
        matches!(mode(parent), "HORIZONTAL" | "VERTICAL").then(|| parent_id.clone())
    }

    /// `applyOrder(parentId, order)`.
    pub(crate) fn apply_order(
        &mut self,
        g: &mut Graph,
        parent: &JsString,
        order: &[JsString],
    ) -> R<()> {
        for (index, id) in order.iter().enumerate() {
            g.insert_child_at(id, parent, index as f64)?;
        }
        self.run_layout_for_parents(g, std::slice::from_ref(parent))
    }

    /// `commitReorder()`.
    fn commit_reorder(&mut self, g: &mut Graph) -> R<()> {
        let Some(originals) = self.layout.nudge.reorder.take() else {
            return Ok(());
        };
        let finals: Vec<(JsString, Vec<JsString>)> = originals
            .keys()
            .map(|id| {
                (
                    id.clone(),
                    g.node(id)
                        .map(|n| child_ids(n).to_vec())
                        .unwrap_or_default(),
                )
            })
            .collect();
        if finals
            .iter()
            .all(|(id, order)| originals.get(id) == Some(order))
        {
            return Ok(());
        }
        let originals: Vec<(JsString, Vec<JsString>)> = originals.into_iter().collect();
        self.push(
            g,
            &JsString::from("Reorder"),
            Program::Run(Act::Orders(Rc::new(finals))),
            Program::Run(Act::Orders(Rc::new(originals))),
        );
        Ok(())
    }

    /// `commitMove()`.
    fn commit_nudge_move(&mut self, g: &mut Graph) -> R<()> {
        let Some(originals) = self.layout.nudge.originals.take() else {
            return Ok(());
        };
        let finals: Vec<(JsString, f64, f64)> = originals
            .keys()
            .filter_map(|id| g.node(id).map(|n| (id.clone(), num(&n.x), num(&n.y))))
            .collect();
        let parent_ids: Vec<JsString> = originals
            .keys()
            .filter_map(|id| {
                g.node(id)
                    .and_then(|n| n.parent_id.value().cloned().flatten())
            })
            .collect();
        let originals: Vec<(JsString, f64, f64)> = originals
            .into_iter()
            .map(|(id, (x, y))| (id, x, y))
            .collect();
        self.run_batch(g, &JsString::from("Nudge"), |e, g| {
            e.push(
                g,
                &JsString::from("Nudge"),
                Program::Run(Act::Positions(Rc::new(finals))),
                Program::Run(Act::Positions(Rc::new(originals))),
            );
            e.fit_enclosing_groups_with_undo(g, &parent_ids)
        })?;
        self.request_render();
        Ok(())
    }

    /// `commitNudge()`: the timer's end of the run.
    fn commit_nudge(&mut self, g: &mut Graph) -> R<()> {
        self.layout.nudge.pending = false;
        let result = self
            .commit_reorder(g)
            .and_then(|()| self.commit_nudge_move(g));
        if let Some(edit) = self.layout.nudge.edit.take() {
            self.undo.close_edit(edit);
        }
        result
    }

    /// `reorderInFlows(movable, dx, dy)`: the layers it handled.
    fn reorder_in_flows(
        &mut self,
        g: &mut Graph,
        movable: &[JsString],
        dx: f64,
        dy: f64,
    ) -> R<IndexSet<JsString>> {
        let mut by_parent: IndexMap<JsString, IndexSet<JsString>> = IndexMap::new();
        for id in movable {
            if let Some(parent) = Self::flow_parent(g, id) {
                by_parent.entry(parent).or_default().insert(id.clone());
            }
        }
        let mut handled = IndexSet::new();
        for (parent_id, selected) in by_parent {
            handled.extend(selected.iter().cloned());
            let Some(parent) = g.node(&parent_id) else {
                continue;
            };
            let step = flow_step(parent, dx, dy);
            if step == 0 {
                continue;
            }
            let children: Vec<(JsString, bool)> = child_ids(parent)
                .iter()
                .filter_map(|id| g.node(id).map(|c| (id.clone(), absolute(c))))
                .collect();
            let current = child_ids(parent).to_vec();
            let flow: Vec<JsString> = children
                .iter()
                .filter(|(_, abs)| !abs)
                .map(|(id, _)| id.clone())
                .collect();
            let moved = stepped_flow(&flow, &selected, step);
            if moved == flow {
                continue;
            }
            self.layout
                .nudge
                .reorder
                .get_or_insert_with(IndexMap::new)
                .entry(parent_id.clone())
                .or_insert(current);
            let mut next = moved.into_iter();
            let order: Vec<JsString> = children
                .into_iter()
                .map(|(id, abs)| if abs { Some(id) } else { next.next() })
                .collect::<Option<_>>()
                .unwrap_or_default();
            self.apply_order(g, &parent_id, &order)?;
        }
        Ok(handled)
    }

    /// `nudgeSelected(dx, dy)`.
    pub fn nudge_selected(&mut self, g: &mut Graph, dx: f64, dy: f64) -> R<()> {
        let movable: Vec<JsString> = self
            .state
            .selected_ids
            .iter()
            .filter(|id| g.node(id).is_some_and(|n| !flag(&n.locked)))
            .cloned()
            .collect();
        if movable.is_empty() {
            return Ok(());
        }
        if self.layout.nudge.edit.is_none() {
            self.layout.nudge.edit = Some(self.undo.open_edit());
        }
        let reordered = self.reorder_in_flows(g, &movable, dx, dy)?;
        let nudged: Vec<JsString> = movable
            .into_iter()
            .filter(|id| !reordered.contains(id))
            .collect();
        if !nudged.is_empty() {
            let originals = self
                .layout
                .nudge
                .originals
                .get_or_insert_with(IndexMap::new);
            for id in &nudged {
                if let Some(n) = g.node(id) {
                    originals
                        .entry(id.clone())
                        .or_insert((num(&n.x), num(&n.y)));
                }
            }
        }
        for id in &nudged {
            let Some(n) = g.node(id) else { continue };
            let (x, y) = (num(&n.x) + dx, num(&n.y) + dy);
            g.update_node(
                id,
                patch(vec![
                    NodeField::X(Slot::Value(x)),
                    NodeField::Y(Slot::Value(y)),
                ]),
            )?;
        }
        self.layout.nudge.pending = true;
        self.request_render();
        Ok(())
    }

    /// `flushNudge()`: commits a run still waiting for its timer.
    pub fn flush_nudge(&mut self, g: &mut Graph) -> R<()> {
        if self.layout.nudge.pending {
            self.commit_nudge(g)?;
        }
        Ok(())
    }
}
