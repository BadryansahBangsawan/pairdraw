//! `structure/boolean.ts`, and the headless ends of `flatten.ts`, `outline-stroke.ts` and
//! `structure.ts`'s outline-text: wrapping layers in a boolean operation, and changing the
//! operation of one. Flatten and Outline stroke draw with the renderer's path operations; a
//! headless editor has none, so after their checks they do nothing (`getRenderer()` is null).
//!
//! A layer that can only become a path through its text outline (`TEXT`) needs the font manager's
//! loaded faces (`getTextOutlineSupport`, CanvasKit's `FontMgr`): milestone 3, the font host, so
//! such a layer reports `Unported`.

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::fields::get;
use scene_graph::scene::group_bounds::GroupFit;
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot, decode_node_patch};

use super::Act as E5Act;
use crate::e4::{Subtree, restore_subtree, snapshot_subtree};
use crate::layout::flag;
use crate::structure::in_stack_order;
use crate::{
    Act, Editor, R, child_ids, index_of, kind, node_id, parent_or, patch, truthy_parent, unported,
};

/// What both sides of a boolean wrap's undo step share (`booleanOperationSelected`).
#[derive(Debug)]
pub struct BooleanStep {
    parent_id: JsString,
    operation: JsString,
    index: f64,
    boolean_id: JsString,
    snapshots: Vec<(JsString, Subtree)>,
    origins: Vec<(JsString, Slot<f64>, Slot<f64>, f64)>,
    prev_selection: Vec<JsString>,
    /// The boolean layer as the live object `createNode` returned: what it held when it was last
    /// deleted, which the redo spreads back.
    container: RefCell<NodePatch>,
    fit: RefCell<Option<GroupFit>>,
}

/// `operationLabel(operation)`.
fn operation_label(operation: &str) -> &'static str {
    match operation {
        "UNION" => "Union",
        "SUBTRACT" => "Subtract",
        "INTERSECT" => "Intersect",
        _ => "Exclude",
    }
}

fn run(act: E5Act) -> Program<Act> {
    Program::Run(Act::E5(act))
}

/// `canContainFlattenableChildren(node)`.
fn container_kind(node: &SceneNode) -> bool {
    matches!(kind(node), "GROUP" | "FRAME" | "COMPONENT" | "INSTANCE")
}

/// `canMakeBooleanSourceNode(node, graph)` (canvas/boolean.ts:41).
fn can_make_boolean_source(g: &Graph, node: &SceneNode) -> R<bool> {
    if kind(node) == "TEXT" {
        return Err(unported(
            "boolean operations and flatten of text (getTextOutlineSupport reads the loaded fonts)",
        ));
    }
    let image = match get(node, "fills") {
        Some(NodeField::Fills(Slot::Value(fills))) => fills
            .iter()
            .any(|f| f.visible && f.type_.as_str() == "IMAGE"),
        _ => false,
    };
    if matches!(kind(node), "SECTION" | "COMPONENT_SET") || image {
        return Ok(false);
    }
    if kind(node) != "BOOLEAN_OPERATION" && !container_kind(node) {
        return Ok(true);
    }
    for child in child_ids(node) {
        let Some(child) = g.node(child) else { continue };
        if !flag(&child.visible) {
            continue;
        }
        if !can_make_boolean_source(g, child)? {
            return Ok(false);
        }
    }
    Ok(true)
}

impl Editor {
    /// `selectedNodesInSharedParent(ctx, selectedNodes)` (structure/selection.ts:9): the top level
    /// layers, their shared parent id.
    fn shared_parent(
        &self,
        g: &Graph,
        selected: &[SceneNode],
    ) -> Option<(Vec<SceneNode>, JsString)> {
        let ids: Vec<JsString> = selected.iter().map(node_id).collect();
        let top: Vec<SceneNode> = selected
            .iter()
            .filter(|n| truthy_parent(n).is_none_or(|p| !ids.contains(p)))
            .cloned()
            .collect();
        if top.is_empty() || top.iter().any(|n| flag(&n.locked)) {
            return None;
        }
        let current = &self.state.current_page_id;
        let parent_id = parent_or(&top[0], current);
        if top.iter().any(|n| parent_or(n, current) != parent_id) {
            return None;
        }
        g.node(&parent_id)?;
        Some((top, parent_id))
    }

    /// `createBooleanOperation(...)` through `wrapNodes` (container-wrap.ts:57): the layer and the
    /// group fit around it.
    fn create_boolean(
        g: &mut Graph,
        nodes: &[SceneNode],
        parent_id: &JsString,
        operation: &str,
        index: f64,
        props: &NodePatch,
    ) -> R<(JsString, Option<GroupFit>)> {
        let refs: Vec<&SceneNode> = nodes.iter().collect();
        let bounds = g.axis_aligned_bounds_in_parent(&refs, parent_id);
        let base = patch(vec![
            NodeField::Name(Slot::Value(JsString::from("Boolean"))),
            NodeField::X(Slot::Value(bounds.x)),
            NodeField::Y(Slot::Value(bounds.y)),
            NodeField::Width(Slot::Value(bounds.width)),
            NodeField::Height(Slot::Value(bounds.height)),
            NodeField::Fills(Slot::Value(Vec::new())),
        ]);
        let named = decode_node_patch(&format!(
            r#"{{"name":"{}","booleanOperation":"{operation}"}}"#,
            operation_label(operation)
        ))?;
        let overrides = {
            use scene_graph::scene::fields::PatchExt;
            base.spread(&named).spread(props)
        };
        let container = g.create_node("BOOLEAN_OPERATION", parent_id, &overrides)?;
        for node in in_stack_order(g, nodes, parent_id) {
            g.reparent_node(&node_id(&node), &container)?;
        }
        g.insert_child_at(&container, parent_id, index)?;
        let mut fits = 0.0;
        let fit = g.fit_enclosing_groups(std::slice::from_ref(&container), &mut fits)?;
        Ok((container, fit))
    }

    /// `booleanOperationSelected(selectedNodes, operation)` (boolean.ts:60): the layer, or `None`.
    pub fn boolean_operation_selected(
        &mut self,
        g: &mut Graph,
        selected: Vec<SceneNode>,
        operation: &str,
    ) -> R<Option<JsString>> {
        let existing = (selected.len() == 1).then(|| selected[0].clone());
        if let Some(existing) = existing.filter(|n| kind(n) == "BOOLEAN_OPERATION") {
            if let Some(parent) = truthy_parent(&existing)
                && matches!(
                    g.slot_scope(parent),
                    scene_graph::scene::slots::SlotScope::Locked { .. }
                )
            {
                return Ok(None);
            }
            let before = match existing.boolean_operation.value() {
                Some(b) => b.as_str().to_owned(),
                None => return Ok(None),
            };
            if before == operation {
                return Ok(None);
            }
            let id = node_id(&existing);
            let label = JsString::from(operation_label(operation));
            self.apply_boolean_operation(g, &id, operation)?;
            self.push(
                g,
                &label,
                run(E5Act::BooleanSet(id.clone(), operation.to_owned())),
                run(E5Act::BooleanSet(id.clone(), before)),
            );
            return Ok(g.node(&id).map(|_| id));
        }

        let Some((top, parent_id)) = self.shared_parent(g, &selected) else {
            return Ok(None);
        };
        if top.len() < 2 {
            return Ok(None);
        }
        for node in &top {
            if !can_make_boolean_source(g, node)? {
                return Ok(None);
            }
        }
        let ids: Vec<JsString> = top.iter().map(node_id).collect();
        g.assert_group_placement(&parent_id, &ids, "boolean operation")?;

        let operands = in_stack_order(g, &top, &parent_id);
        let prev_selection = self.state.selected_ids.clone();
        let snapshots: Vec<(JsString, Subtree)> = operands
            .iter()
            .map(|n| (node_id(n), snapshot_subtree(g, &node_id(n))))
            .collect();
        let siblings = g
            .node(&parent_id)
            .map(|p| child_ids(p).to_vec())
            .unwrap_or_default();
        let origins: Vec<(JsString, Slot<f64>, Slot<f64>, f64)> = operands
            .iter()
            .map(|n| {
                (
                    node_id(n),
                    crate::slot(&n.x),
                    crate::slot(&n.y),
                    index_of(&siblings, &node_id(n)),
                )
            })
            .collect();
        let index = operands
            .iter()
            .map(|n| index_of(&siblings, &node_id(n)))
            .fold(f64::NEG_INFINITY, f64::max)
            - (operands.len() as f64 - 1.0);
        // `booleanOperationPaints(operation, operands, 'canvas')`.
        let source = if operation == "SUBTRACT" {
            operands.first()
        } else {
            operands.last()
        };
        let fills = source
            .and_then(|n| get(n, "fills"))
            .unwrap_or(NodeField::Fills(Slot::Value(Vec::new())));
        let paints = patch(vec![fills, NodeField::Strokes(Slot::Value(Vec::new()))]);
        let (boolean_id, fit) =
            Self::create_boolean(g, &operands, &parent_id, operation, index, &paints)?;
        self.set_selected_ids(vec![boolean_id.clone()]);
        let step = Rc::new(BooleanStep {
            parent_id,
            operation: JsString::from(operation),
            index,
            boolean_id: boolean_id.clone(),
            snapshots,
            origins,
            prev_selection,
            container: RefCell::new(NodePatch::default()),
            fit: RefCell::new(fit),
        });
        self.push(
            g,
            &JsString::from(operation_label(operation)),
            run(E5Act::Boolean(step.clone(), true)),
            run(E5Act::Boolean(step, false)),
        );
        Ok(g.node(&boolean_id).map(|_| boolean_id))
    }

    /// `apply(next)` (boolean.ts:75): sets the operation and lays the layer out.
    pub(super) fn apply_boolean_operation(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        operation: &str,
    ) -> R<()> {
        let changes = decode_node_patch(&format!(r#"{{"booleanOperation":"{operation}"}}"#))?;
        g.update_node(id, changes)?;
        self.run_layout_for_node(g, id)
    }

    /// A boolean wrap's redo (`true`) or undo (`false`) step.
    pub(super) fn run_boolean_step(
        &mut self,
        g: &mut Graph,
        step: &BooleanStep,
        redo: bool,
    ) -> R<()> {
        if redo {
            let nodes: Vec<SceneNode> = step
                .origins
                .iter()
                .filter_map(|(id, ..)| g.node(id).cloned())
                .collect();
            let mut props = step.container.borrow().clone();
            {
                use scene_graph::scene::fields::PatchExt;
                props.put(NodeField::Childids(Slot::Value(Vec::new())));
                props.put(NodeField::Id(Slot::Value(step.boolean_id.clone())));
            }
            let (_, fit) = Self::create_boolean(
                g,
                &nodes,
                &step.parent_id,
                step.operation.spelled().as_str(),
                step.index,
                &props,
            )?;
            *step.fit.borrow_mut() = fit;
            self.set_selected_ids(vec![step.boolean_id.clone()]);
            return Ok(());
        }
        // The groups around the boolean go back first, so the operands' places mean what they did.
        if let Some(fit) = step.fit.borrow().as_ref() {
            g.undo_group_fit(fit)?;
        }
        for (id, subtree) in &step.snapshots {
            let Some(root) = subtree.0.get(id) else {
                continue;
            };
            if g.node(id).is_none() {
                restore_subtree(g, root, &step.parent_id, subtree)?;
            } else {
                g.reparent_node(id, &step.parent_id)?;
            }
        }
        // The live object `createNode` returned stops changing when its layer is first deleted.
        if step.container.borrow().0.is_empty()
            && let Some(node) = g.node(&step.boolean_id)
        {
            *step.container.borrow_mut() = scene_graph::scene::fields::to_patch(node);
        }
        g.delete_node(&step.boolean_id)?;
        // Back to their own places in the stack, lowest first so each index is still free.
        for (id, x, y, index) in &step.origins {
            g.insert_child_at(id, &step.parent_id, *index)?;
            g.update_node(
                id,
                patch(vec![NodeField::X(x.clone()), NodeField::Y(y.clone())]),
            )?;
        }
        self.set_selected_ids(step.prev_selection.clone());
        Ok(())
    }

    /// `flattenSelected(selectedNodes)` (flatten.ts:23) in an editor with no renderer: the checks
    /// run (`assertGroupPlacement` claims untouched slots) and it returns null.
    pub fn flatten_selected(&mut self, g: &mut Graph, selected: Vec<SceneNode>) -> R<()> {
        let Some((top, parent_id)) = self.shared_parent(g, &selected) else {
            return Ok(());
        };
        for node in &top {
            if !can_make_boolean_source(g, node)? {
                return Ok(());
            }
        }
        let ids: Vec<JsString> = top.iter().map(node_id).collect();
        g.assert_group_placement(&parent_id, &ids, "flatten")?;
        Ok(())
    }

    /// `outlineTextSelected(selectedNodes)` (structure.ts:142): flatten of text layers only.
    pub fn outline_text_selected(&mut self, g: &mut Graph, selected: Vec<SceneNode>) -> R<()> {
        if selected.is_empty() || selected.iter().any(|n| kind(n) != "TEXT") {
            return Ok(());
        }
        self.flatten_selected(g, selected)
    }
}
