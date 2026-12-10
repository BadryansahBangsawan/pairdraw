//! The structure commands slice E1b adds: masks (`structure.ts` `maskSelected`), showing and
//! hiding layers (`structure/state.ts`), moving layers to another page (`structure.ts`
//! `moveToPage`), the group fits they trigger (`structure/group/bounds.ts`), and the interaction
//! commits that need no layout (`undo.ts` `commitMove`, `commitRotation`, with
//! `history/position.ts`).

use std::rc::Rc;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::group_bounds::GroupFit;
use scene_graph::scene::instances::set_instance_override;
use scene_graph::scene::undo::Program;
use scene_graph::types::{InstanceOverrideState, JsString, NodeField, SceneNode, Slot};

use crate::structure::ContainerType;
use crate::{
    Act, Editor, R, assert_node_editable, child_ids, index_of, kind, node_id, patch, slot,
    truthy_parent,
};

/// What a move to another page puts back (structure.ts:180).
#[derive(Debug)]
pub struct Move {
    page_id: JsString,
    /// `{id, parentId, index, place}`, lowest index first.
    origins: Vec<(JsString, JsString, f64, Vec<NodeField>)>,
    parent_ids: Vec<JsString>,
    prev_selection: Vec<JsString>,
}

/// A group fit's undo step: the fit and the parents laid out around it.
#[derive(Debug)]
pub struct Fit {
    fit: GroupFit,
    fitted_parents: Vec<JsString>,
}

fn run(act: Act) -> Program<Act> {
    Program::Run(act)
}

/// `bindsVisibility(node)` (authoring/visibility-edit.ts:19).
fn binds_visibility(node: &SceneNode) -> bool {
    node.component_property_references
        .value()
        .is_some_and(|refs| refs.iter().any(|r| r.field.as_str() == "VISIBLE"))
}

/// `createInstanceOverrideState()`.
fn empty_overrides() -> InstanceOverrideState {
    InstanceOverrideState {
        descendants: Default::default(),
        self_: Default::default(),
    }
}

fn visible(node: &SceneNode) -> Option<bool> {
    node.visible.value().copied()
}

impl Editor {
    // --- masks ---------------------------------------------------------------------------------

    /// `toggleMask(node)` (structure.ts:76).
    fn toggle_mask(&mut self, g: &mut Graph, id: &JsString, is_mask: bool) -> R<()> {
        let next = !is_mask;
        let changes = patch(vec![NodeField::Ismask(Slot::Value(next))]);
        g.update_node(id, changes.clone())?;
        let label = JsString::from(if next { "Use as mask" } else { "Remove mask" });
        let inverse = patch(vec![NodeField::Ismask(Slot::Value(!next))]);
        self.push(
            g,
            &label,
            run(Act::Update(id.clone(), changes)),
            run(Act::Update(id.clone(), inverse)),
        );
        Ok(())
    }

    /// `maskSelected()` (structure.ts:91).
    pub fn mask_selected(&mut self, g: &mut Graph) -> R<bool> {
        let nodes = self.selected_nodes(g);
        let is_mask = |n: &SceneNode| n.is_mask.value().copied().unwrap_or(false);
        let Some(first) = nodes.first() else {
            return Ok(false);
        };
        if nodes.len() == 1 {
            self.toggle_mask(g, &node_id(first), is_mask(first))?;
            return Ok(true);
        }
        let selected: Vec<JsString> = nodes.iter().map(node_id).collect();
        let stack: Vec<JsString> = truthy_parent(first)
            .and_then(|p| g.node(p))
            .map(|parent| {
                child_ids(parent)
                    .iter()
                    .filter(|id| selected.contains(id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if stack.len() != nodes.len() {
            self.toggle_mask(g, &node_id(first), is_mask(first))?;
            return Ok(true);
        }
        let Some(bottom) = stack.first().and_then(|id| g.node(id)).cloned() else {
            return Ok(false);
        };
        let bottom_id = node_id(&bottom);
        if is_mask(&bottom) {
            self.toggle_mask(g, &bottom_id, true)?;
            return Ok(true);
        }
        let extra = patch(vec![NodeField::Name(Slot::Value(JsString::from(
            "Mask group",
        )))]);
        let label = JsString::from("Use as mask");
        self.run_batch(g, &label, |e, g| {
            if e.wrap_selection_with(g, ContainerType::Group, &extra)?
                .is_none()
            {
                return Ok(false);
            }
            let is_mask = g.node(&bottom_id).is_some_and(is_mask);
            e.toggle_mask(g, &bottom_id, is_mask)?;
            Ok(true)
        })
    }

    // --- visibility (structure/state.ts) -----------------------------------------------------

    /// `show(shown)` (state.ts:27).
    pub(crate) fn show(&mut self, g: &mut Graph, id: &JsString, shown: bool) -> R<()> {
        g.update_node(id, patch(vec![NodeField::Visible(Slot::Value(shown))]))?;
        let Some(parent) = g.node(id).and_then(truthy_parent).cloned() else {
            return Ok(());
        };
        self.run_layout_for_parents(g, std::slice::from_ref(&parent))?;
        // `refitGroupsAroundLayers(ctx, [id])`.
        let parents: Vec<JsString> = g
            .node(id)
            .and_then(truthy_parent)
            .into_iter()
            .cloned()
            .collect();
        let mut fits = 0.0;
        g.fit_enclosing_groups(&parents, &mut fits)?;
        Ok(())
    }

    /// The visibility edit's `forward` (state.ts:35): the instance around the layer keeps a
    /// visibility override, written in place as `setInstanceOverride` does.
    pub(crate) fn show_overridden(&mut self, g: &mut Graph, id: &JsString, shown: bool) -> R<()> {
        if let Some(instance) = g.find_instance_ancestor(id) {
            let mut owned: InstanceOverrideState = g
                .node(&instance)
                .and_then(|n| n.instance_overrides.value().cloned())
                .unwrap_or_else(empty_overrides);
            set_instance_override(
                &mut owned,
                &instance,
                id,
                &JsString::from("visible"),
                JsValue::Bool(true),
            );
            g.assign_in_place(
                &instance,
                &patch(vec![NodeField::Instanceoverrides(Slot::Value(owned))]),
            )?;
        }
        self.show(g, id, shown)
    }

    /// `applyNodeVisibility(id, visible)` (state.ts:17).
    fn apply_node_visibility(&mut self, g: &mut Graph, id: &JsString, shown: bool) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let owner = g.find_instance_ancestor(id);
        let binds = binds_visibility(node);
        if owner.is_some() && binds && self.apply_bound_visibility_edit(g, id, shown)? {
            return Ok(());
        }
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        if visible(node) == Some(shown) {
            return Ok(());
        }
        let previous = owner.map(|o| {
            let state = g
                .node(&o)
                .and_then(|n| n.instance_overrides.value().cloned())
                .unwrap_or_else(empty_overrides);
            (o, state)
        });
        self.show_overridden(g, id, shown)?;
        let mut inverse = Vec::new();
        if let Some((owner, state)) = previous {
            inverse.push(run(Act::Update(
                owner,
                patch(vec![NodeField::Instanceoverrides(Slot::Value(state))]),
            )));
        }
        inverse.push(run(Act::Show(id.clone(), !shown)));
        let label = JsString::from(if shown { "Show layer" } else { "Hide layer" });
        self.push(
            g,
            &label,
            run(Act::ShowOverridden(id.clone(), shown)),
            Program::Seq(inverse),
        );
        Ok(())
    }

    /// `setNodeVisibility(id, visible)`.
    pub fn set_node_visibility(&mut self, g: &mut Graph, id: &JsString, shown: bool) -> R<()> {
        assert_node_editable(g, id)?;
        self.apply_node_visibility(g, id, shown)
    }

    /// `toggleNodeVisibility(id)`.
    pub fn toggle_node_visibility(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        assert_node_editable(g, id)?;
        match g.node(id).map(|n| !visible(n).unwrap_or(false)) {
            Some(shown) => self.apply_node_visibility(g, id, shown),
            None => Ok(()),
        }
    }

    /// `toggleVisibility()` (state.ts:76).
    pub fn toggle_visibility(&mut self, g: &mut Graph) -> R<()> {
        for id in &self.state.selected_ids {
            assert_node_editable(g, id)?;
        }
        let targets: Vec<(JsString, bool)> = self
            .state
            .selected_ids
            .iter()
            .filter_map(|id| {
                g.node(id)
                    .map(|n| (id.clone(), !visible(n).unwrap_or(false)))
            })
            .collect();
        self.run_batch(g, &JsString::from("Toggle visibility"), |e, g| {
            for (id, shown) in &targets {
                e.apply_node_visibility(g, id, *shown)?;
            }
            Ok(())
        })
    }

    // --- group fits (structure/group/bounds.ts) ------------------------------------------------

    /// `fitEnclosingGroupsWithUndo(ctx, parentIds)` (bounds.ts:14).
    pub(crate) fn fit_enclosing_groups_with_undo(
        &mut self,
        g: &mut Graph,
        parents: &[JsString],
    ) -> R<()> {
        let mut fits = 0.0;
        let Some(fit) = g.fit_enclosing_groups(parents, &mut fits)? else {
            return Ok(());
        };
        let mut fitted_parents: Vec<JsString> = fit
            .before
            .keys()
            .filter_map(|id| g.node(id).and_then(truthy_parent).cloned())
            .collect();
        fitted_parents.extend(
            fit.removed
                .iter()
                .filter_map(|(node, _)| truthy_parent(node).cloned()),
        );
        self.run_layout_for_parents(g, &fitted_parents)?;
        let fit = Rc::new(Fit {
            fit,
            fitted_parents,
        });
        self.push(
            g,
            &JsString::from("Fit groups"),
            run(Act::GroupFit(fit.clone(), true)),
            run(Act::GroupFit(fit, false)),
        );
        Ok(())
    }

    /// A group fit's redo (`true`) or undo (`false`).
    pub(crate) fn replay_group_fit(&mut self, g: &mut Graph, fit: &Fit, redo: bool) -> R<()> {
        if redo {
            g.redo_group_fit(&fit.fit)?;
        } else {
            g.undo_group_fit(&fit.fit)?;
        }
        self.run_layout_for_parents(g, &fit.fitted_parents)
    }

    // --- move to page (structure.ts:166) --------------------------------------------------------

    pub fn move_to_page(&mut self, g: &mut Graph, page_id: &JsString) -> R<()> {
        if g.node(page_id).map(kind) != Some("CANVAS") {
            return Ok(());
        }
        let mut origins = Vec::new();
        for id in &self.state.selected_ids {
            let Some(node) = g.node(id) else { continue };
            let Some(parent) = truthy_parent(node).and_then(|p| g.node(p)) else {
                continue;
            };
            let parent_id = node_id(parent);
            if parent_id == *page_id {
                continue;
            }
            let index = index_of(child_ids(parent), id);
            let place = vec![
                NodeField::X(slot(&node.x)),
                NodeField::Y(slot(&node.y)),
                NodeField::Rotation(slot(&node.rotation)),
                NodeField::Flipx(slot(&node.flip_x)),
                NodeField::Flipy(slot(&node.flip_y)),
            ];
            origins.push((id.clone(), parent_id, index, place));
        }
        origins.sort_by(|a, b| a.2.total_cmp(&b.2));
        if origins.is_empty() {
            return Ok(());
        }
        let parent_ids: Vec<JsString> = origins.iter().map(|o| o.1.clone()).collect();
        let moved = Rc::new(Move {
            page_id: page_id.clone(),
            origins,
            parent_ids: parent_ids.clone(),
            prev_selection: self.state.selected_ids.clone(),
        });
        self.redo_move(g, &moved)?;
        self.run_batch(g, &JsString::from("Move to page"), |e, g| {
            e.push(
                g,
                &JsString::from("Move to page"),
                run(Act::Move(moved.clone())),
                run(Act::Unmove(moved)),
            );
            e.fit_enclosing_groups_with_undo(g, &parent_ids)
        })
    }

    /// The move's `forward`.
    pub(crate) fn redo_move(&mut self, g: &mut Graph, moved: &Move) -> R<()> {
        for (id, ..) in &moved.origins {
            g.reparent_node(id, &moved.page_id)?;
        }
        self.run_layout_for_parents(g, &moved.parent_ids)?;
        self.set_selected_ids(Vec::new());
        Ok(())
    }

    /// The move's `inverse`.
    pub(crate) fn undo_move(&mut self, g: &mut Graph, moved: &Move) -> R<()> {
        for (id, parent, index, place) in &moved.origins {
            g.insert_child_at(id, parent, *index)?;
            g.update_node(id, patch(place.clone()))?;
        }
        self.run_layout_for_parents(g, &moved.parent_ids)?;
        self.set_selected_ids(moved.prev_selection.clone());
        Ok(())
    }

    // --- interaction commits (undo.ts) ----------------------------------------------------------

    /// `commitMove(originals)` (undo.ts:87): one undo step from `originals` to where the layers
    /// are now (`pushPositionUndo`, history/position.ts:17).
    pub fn commit_move(&mut self, g: &mut Graph, originals: Vec<(JsString, f64, f64)>) -> R<()> {
        for (id, ..) in &originals {
            assert_node_editable(g, id)?;
        }
        // `collectNodePositions` (history/position.ts:5).
        let finals: Vec<(JsString, f64, f64)> = originals
            .iter()
            .filter_map(|(id, ..)| {
                g.node(id).map(|n| {
                    let at = |f: &scene_graph::types::Field<f64>| f.value().copied().unwrap_or(0.0);
                    (id.clone(), at(&n.x), at(&n.y))
                })
            })
            .collect();
        self.push(
            g,
            &JsString::from("Move"),
            run(Act::Positions(Rc::new(finals))),
            run(Act::Positions(Rc::new(originals))),
        );
        Ok(())
    }

    /// `applyPositions(ctx, positions)` (history/position.ts:48).
    pub(crate) fn apply_positions(g: &mut Graph, positions: &[(JsString, f64, f64)]) -> R<()> {
        for (id, x, y) in positions {
            g.update_node(
                id,
                patch(vec![
                    NodeField::X(Slot::Value(*x)),
                    NodeField::Y(Slot::Value(*y)),
                ]),
            )?;
        }
        Ok(())
    }

    /// `commitRotation(nodeId, origRotation)` (undo.ts:220).
    pub fn commit_rotation(&mut self, g: &mut Graph, id: &JsString, original: f64) -> R<()> {
        assert_node_editable(g, id)?;
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let rotation = slot(&node.rotation);
        let forward = patch(vec![NodeField::Rotation(rotation)]);
        let inverse = patch(vec![NodeField::Rotation(Slot::Value(original))]);
        self.push(
            g,
            &JsString::from("Rotate"),
            run(Act::Update(id.clone(), forward)),
            run(Act::Update(id.clone(), inverse)),
        );
        Ok(())
    }
}
