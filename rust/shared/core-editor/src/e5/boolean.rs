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
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::fields::get;
use scene_graph::scene::group_bounds::{BooleanBounds, GroupFit};
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot, decode_node_patch};

use super::Act as E5Act;
use crate::e4::{Subtree, restore_subtree, snapshot_subtree};
use crate::layout::flag;
use crate::paths::MadeNode;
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

/// `canMakeBooleanSourceNode(node, graph)` (canvas/boolean.ts:41). With a path backend installed
/// the host answers it for every layer (text needs the loaded fonts); headless, a text layer is
/// the one shape this crate cannot give.
fn can_make_boolean_source(g: &Graph, node: &SceneNode) -> R<bool> {
    if let Some(backend) = crate::paths::current() {
        return backend.can_make_boolean_source_node(g, node);
    }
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
        let backend = crate::paths::current();
        let measure = |graph: &Graph, node: &SceneNode| -> Option<Bounds> {
            backend
                .as_ref()
                .and_then(|backend| backend.boolean_result_bounds(graph, node))
        };
        let measurer: Option<BooleanBounds<'_>> =
            backend.as_ref().map(|_| &measure as BooleanBounds<'_>);
        let fit =
            g.fit_enclosing_groups_with(std::slice::from_ref(&container), &mut fits, measurer)?;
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

    /// `flattenSelected(selectedNodes)` (flatten.ts:23): one layer keeps its own appearance, as
    /// Figma's Flatten does; several become one silhouette painted with the topmost layer's fills.
    /// Null with no renderer, or when the layers give no path.
    pub fn flatten_selected(
        &mut self,
        g: &mut Graph,
        selected: Vec<SceneNode>,
    ) -> R<Option<JsString>> {
        self.flatten_selected_labeled(g, selected, "Flatten")
    }

    fn flatten_selected_labeled(
        &mut self,
        g: &mut Graph,
        selected: Vec<SceneNode>,
        label: &'static str,
    ) -> R<Option<JsString>> {
        let Some((top, parent_id)) = self.shared_parent(g, &selected) else {
            return Ok(None);
        };
        for node in &top {
            if !can_make_boolean_source(g, node)? {
                return Ok(None);
            }
        }
        let ids: Vec<JsString> = top.iter().map(node_id).collect();
        g.assert_group_placement(&parent_id, &ids, "flatten")?;
        let Some(backend) = crate::paths::current() else {
            return Ok(None);
        };
        let prev_selection = self.state.selected_ids.clone();
        let snapshots: Vec<(JsString, Subtree)> = ids
            .iter()
            .map(|id| (id.clone(), snapshot_subtree(g, id)))
            .collect();
        let siblings = g
            .node(&parent_id)
            .map(|p| child_ids(p).to_vec())
            .unwrap_or_default();
        let first_index = ids
            .iter()
            .filter_map(|id| {
                siblings
                    .iter()
                    .position(|child| child == id)
                    .map(|index| index as f64)
            })
            .fold(f64::INFINITY, f64::min);
        let props = if top.len() == 1 && !container_kind(&top[0]) {
            backend.flatten_layer(g, &top[0])
        } else {
            backend.flatten_nodes(g, &top)
        };
        let Some(mut props) = props else {
            return Ok(None);
        };
        {
            use scene_graph::scene::fields::PatchExt;
            props.put(NodeField::Name(Slot::Value(JsString::from(label))));
        }
        let vector_id = g.create_node("VECTOR", &parent_id, &props)?;
        g.insert_child_at(&vector_id, &parent_id, first_index)?;
        for id in &ids {
            g.delete_node(id)?;
        }
        self.set_selected_ids(vec![vector_id.clone()]);
        let step = Rc::new(FlattenStep {
            parent_id,
            index: first_index,
            snapshots,
            vector: RefCell::new(
                g.node(&vector_id)
                    .map(scene_graph::scene::fields::to_patch)
                    .unwrap_or_default(),
            ),
            prev_selection,
        });
        self.push(
            g,
            &JsString::from(label),
            run(E5Act::Flatten(step.clone(), true)),
            run(E5Act::Flatten(step, false)),
        );
        Ok(g.node(&vector_id).map(|_| vector_id))
    }

    /// `outlineTextSelected(selectedNodes)` (structure.ts:142): flatten of text layers only.
    pub fn outline_text_selected(
        &mut self,
        g: &mut Graph,
        selected: Vec<SceneNode>,
    ) -> R<Option<JsString>> {
        if selected.is_empty() || selected.iter().any(|n| kind(n) != "TEXT") {
            return Ok(None);
        }
        self.flatten_selected_labeled(g, selected, "Outline text")
    }

    /// A Flatten step's redo (`true`) or undo (`false`).
    pub(super) fn run_flatten_step(
        &mut self,
        g: &mut Graph,
        step: &FlattenStep,
        redo: bool,
    ) -> R<()> {
        if redo {
            let props = step.vector.borrow().clone();
            let vector_id = g.create_node("VECTOR", &step.parent_id, &props)?;
            g.insert_child_at(&vector_id, &step.parent_id, step.index)?;
            for (id, _) in &step.snapshots {
                g.delete_node(id)?;
            }
            self.set_selected_ids(vec![vector_id]);
            return Ok(());
        }
        let vector_id = step.vector.borrow().0.iter().find_map(|field| match field {
            NodeField::Id(Slot::Value(id)) => Some(id.clone()),
            _ => None,
        });
        if let Some(vector_id) = vector_id.filter(|id| g.node(id).is_some()) {
            g.delete_node(&vector_id)?;
        }
        for (index, (id, subtree)) in step.snapshots.iter().enumerate() {
            let Some(root) = subtree.0.get(id) else {
                continue;
            };
            if g.node(id).is_none() {
                restore_subtree(g, root, &step.parent_id, subtree)?;
            }
            g.insert_child_at(id, &step.parent_id, step.index + index as f64)?;
        }
        self.set_selected_ids(step.prev_selection.clone());
        Ok(())
    }

    /// `outlineStrokeSelected(selectedNodes)` (outline-stroke.ts:52): every stroked layer replaced
    /// in place by its fill and its stroke as shapes of their own, both selected. Null with no
    /// renderer, or when no selected layer has a stroke.
    pub fn outline_stroke_selected(
        &mut self,
        g: &mut Graph,
        selected: Vec<SceneNode>,
    ) -> R<Option<Vec<JsString>>> {
        let Some(backend) = crate::paths::current() else {
            return Ok(None);
        };
        let layers = backend.layers_to_outline(g, &selected);
        if layers.is_empty() {
            return Ok(None);
        }
        let mut plan: Vec<(JsString, JsString, f64, Subtree)> = Vec::new();
        for node in &layers {
            let id = node_id(node);
            let parent = parent_or(node, &self.state.current_page_id);
            let index = g
                .node(&parent)
                .and_then(|p| child_ids(p).iter().position(|child| *child == id))
                .map_or(-1.0, |index| index as f64);
            plan.push((id.clone(), parent, index, snapshot_subtree(g, &id)));
        }
        let mut made_ids: Vec<(JsString, JsString)> = Vec::new();
        let mut replaced = Vec::new();
        for node in &layers {
            let id = node_id(node);
            let Some(outlined) = backend.outline_stroke(g, node) else {
                continue;
            };
            let mut pieces = Vec::new();
            if let Some(fill) = outlined.fill {
                pieces.push(fill);
            }
            pieces.push(outlined.stroke);
            let Some((_, parent, index, _)) = plan.iter().find(|(target, ..)| *target == id) else {
                continue;
            };
            for (offset, piece) in pieces.into_iter().enumerate() {
                let created = Self::create_outline_piece(g, &piece, parent, index + offset as f64)?;
                made_ids.push((created, parent.clone()));
            }
            replaced.push(id);
        }
        if replaced.is_empty() {
            return Ok(None);
        }
        for id in &replaced {
            g.delete_node(id)?;
        }
        // A layer that gave no outline stays, so the step is not about it.
        plan.retain(|(id, ..)| replaced.contains(id));
        // Kept as made, so redo brings back the same ids later steps name.
        let made: Vec<OutlineMade> = made_ids
            .into_iter()
            .map(|(id, parent)| {
                let index = g
                    .node(&parent)
                    .and_then(|p| child_ids(p).iter().position(|child| *child == id))
                    .map_or(-1.0, |index| index as f64);
                let subtree = snapshot_subtree(g, &id);
                OutlineMade {
                    id,
                    parent,
                    index,
                    subtree,
                }
            })
            .collect();
        let prev_selection = self.state.selected_ids.clone();
        let made_ids: Vec<JsString> = made.iter().map(|entry| entry.id.clone()).collect();
        self.set_selected_ids(made_ids.clone());
        let step = Rc::new(OutlineStep {
            layers: plan,
            made,
            prev_selection,
        });
        self.push(
            g,
            &JsString::from("Outline stroke"),
            run(E5Act::OutlineStroke(step.clone(), true)),
            run(E5Act::OutlineStroke(step, false)),
        );
        Ok(Some(made_ids))
    }

    /// `createPiece(ctx, piece, parentId, index)`: a vector, or a group holding its glyph vectors.
    fn create_outline_piece(
        g: &mut Graph,
        piece: &MadeNode,
        parent: &JsString,
        index: f64,
    ) -> R<JsString> {
        let created = g.create_node(&piece.kind, parent, &piece.props)?;
        let id = created.clone();
        g.insert_child_at(&id, parent, index)?;
        for (offset, child) in piece.children.iter().enumerate() {
            let made = g.create_node("VECTOR", &id, child)?;
            g.insert_child_at(&made, &id, offset as f64)?;
        }
        Ok(created)
    }

    /// An Outline stroke step's redo (`true`) or undo (`false`).
    pub(super) fn run_outline_stroke_step(
        &mut self,
        g: &mut Graph,
        step: &OutlineStep,
        redo: bool,
    ) -> R<()> {
        if !redo {
            for entry in &step.made {
                if g.node(&entry.id).is_some() {
                    g.delete_node(&entry.id)?;
                }
            }
            for (id, parent, index, subtree) in &step.layers {
                let Some(root) = subtree.0.get(id) else {
                    continue;
                };
                if g.node(id).is_none() {
                    restore_subtree(g, root, parent, subtree)?;
                }
                g.insert_child_at(id, parent, *index)?;
            }
            self.set_selected_ids(step.prev_selection.clone());
            return Ok(());
        }
        for (id, ..) in &step.layers {
            if g.node(id).is_some() {
                g.delete_node(id)?;
            }
        }
        for entry in &step.made {
            let Some(root) = entry.subtree.0.get(&entry.id) else {
                continue;
            };
            if g.node(&entry.id).is_none() {
                restore_subtree(g, root, &entry.parent, &entry.subtree)?;
            }
            g.insert_child_at(&entry.id, &entry.parent, entry.index)?;
        }
        self.set_selected_ids(step.made.iter().map(|entry| entry.id.clone()).collect());
        Ok(())
    }
}

/// A Flatten step: the vector it made and the layers it replaced.
#[derive(Debug)]
pub struct FlattenStep {
    parent_id: JsString,
    index: f64,
    snapshots: Vec<(JsString, Subtree)>,
    vector: RefCell<NodePatch>,
    prev_selection: Vec<JsString>,
}

/// One shape Outline stroke made, as it was made, and where it sits.
#[derive(Debug)]
struct OutlineMade {
    id: JsString,
    parent: JsString,
    index: f64,
    subtree: Subtree,
}

/// `plan`, `made` and `prevSelection` (outline-stroke.ts:52): the layers it replaced and the
/// shapes it made.
#[derive(Debug)]
pub struct OutlineStep {
    layers: Vec<(JsString, JsString, f64, Subtree)>,
    made: Vec<OutlineMade>,
    prev_selection: Vec<JsString>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::{OutlinedLayer, PathBackend, install};
    use scene_graph::scene::IdGen;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A host that knows one shape without Skia: every layer gives a box, and only text is one it
    /// can outline. It stands in for the renderer's `PathBackend` host on a headless machine.
    struct TextBackend;

    impl PathBackend for TextBackend {
        fn text_outline_supported(&self, node: &SceneNode) -> bool {
            kind(node) == "TEXT"
        }

        fn can_make_boolean_source_node(&self, _graph: &Graph, node: &SceneNode) -> R<bool> {
            Ok(kind(node) == "TEXT")
        }

        fn flatten_layer(&self, _graph: &Graph, _node: &SceneNode) -> Option<NodePatch> {
            Some(patch(vec![
                NodeField::Name(Slot::Value(JsString::from("Flatten"))),
                NodeField::X(Slot::Value(1.0)),
                NodeField::Y(Slot::Value(2.0)),
                NodeField::Width(Slot::Value(3.0)),
                NodeField::Height(Slot::Value(4.0)),
            ]))
        }

        fn flatten_nodes(&self, _graph: &Graph, _nodes: &[SceneNode]) -> Option<NodePatch> {
            None
        }

        fn can_outline_stroke(&self, _node: &SceneNode) -> bool {
            false
        }

        fn outline_stroke(&self, _graph: &Graph, _node: &SceneNode) -> Option<OutlinedLayer> {
            None
        }

        fn layers_to_outline(&self, _graph: &Graph, _selected: &[SceneNode]) -> Vec<SceneNode> {
            Vec::new()
        }

        fn boolean_result_bounds(&self, _graph: &Graph, _node: &SceneNode) -> Option<Bounds> {
            None
        }
    }

    /// A page holding one text layer, the way `createNode` makes it.
    fn text_graph() -> (Graph, JsString) {
        let counter = Rc::new(RefCell::new(0_u64));
        let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            let mut next = counter.borrow_mut();
            *next += 1;
            format!("0:{next}")
        }));
        let mut g = Graph::new(ids).expect("graph");
        let page = g.get_pages(false).into_iter().next().expect("page");
        let props = decode_node_patch(r#"{"text":"Hi","width":40,"height":20}"#).expect("props");
        let text = g.create_node("TEXT", &page, &props).expect("text");
        let next = g.node(&page).map_or(0.0, |node| {
            node.child_ids.value().map_or(0.0, |ids| ids.len() as f64)
        });
        g.insert_child_at(&text, &page, next).expect("insert");
        (g, text)
    }

    #[test]
    fn text_flattens_through_the_installed_backend() {
        let (mut g, text) = text_graph();
        let node = g.node(&text).cloned().expect("text");
        // Headless (no renderer) keeps the TS answer for a missing font manager.
        let headless = can_make_boolean_source(&g, &node);
        assert!(
            headless
                .as_ref()
                .is_err_and(|message| message.contains("Unported")),
            "{headless:?}"
        );
        let mut editor = Editor::new(&g).expect("editor");
        let guard = install(Rc::new(TextBackend));
        let made = editor.flatten_selected(&mut g, vec![node]);
        drop(guard);
        let made = made.expect("flatten").expect("a vector");
        let layer = g.node(&made).expect("layer");
        assert_eq!(kind(layer), "VECTOR");
        assert!(g.node(&text).is_none());
    }

    /// Outlines every selected layer into a fill vector under a stroke group of one glyph.
    struct StrokeBackend;

    impl PathBackend for StrokeBackend {
        fn text_outline_supported(&self, _node: &SceneNode) -> bool {
            false
        }

        fn can_make_boolean_source_node(&self, _graph: &Graph, _node: &SceneNode) -> R<bool> {
            Ok(false)
        }

        fn flatten_layer(&self, _graph: &Graph, _node: &SceneNode) -> Option<NodePatch> {
            None
        }

        fn flatten_nodes(&self, _graph: &Graph, _nodes: &[SceneNode]) -> Option<NodePatch> {
            None
        }

        fn can_outline_stroke(&self, _node: &SceneNode) -> bool {
            true
        }

        fn outline_stroke(&self, _graph: &Graph, _node: &SceneNode) -> Option<OutlinedLayer> {
            let props =
                |name: &str| patch(vec![NodeField::Name(Slot::Value(JsString::from(name)))]);
            Some(OutlinedLayer {
                fill: Some(MadeNode {
                    kind: "VECTOR".to_owned(),
                    props: props("Fill"),
                    children: Vec::new(),
                }),
                stroke: MadeNode {
                    kind: "GROUP".to_owned(),
                    props: props("Stroke"),
                    children: vec![props("Glyph")],
                },
            })
        }

        fn layers_to_outline(&self, _graph: &Graph, selected: &[SceneNode]) -> Vec<SceneNode> {
            selected.to_vec()
        }

        fn boolean_result_bounds(&self, _graph: &Graph, _node: &SceneNode) -> Option<Bounds> {
            None
        }
    }

    /// The layers of the page, each with its children, in order.
    fn layers(g: &Graph) -> Vec<(JsString, Vec<JsString>)> {
        let page = g.get_pages(false).into_iter().next().expect("page");
        child_ids(g.node(&page).expect("page"))
            .iter()
            .map(|id| (id.clone(), child_ids(g.node(id).expect("layer")).to_vec()))
            .collect()
    }

    #[test]
    fn redoing_an_outline_brings_back_the_layers_later_steps_name() {
        let (mut g, text) = text_graph();
        let node = g.node(&text).cloned().expect("text");
        let mut editor = Editor::new(&g).expect("editor");
        let guard = install(Rc::new(StrokeBackend));
        let before = layers(&g);
        let made = editor
            .outline_stroke_selected(&mut g, vec![node])
            .expect("outline")
            .expect("shapes");
        drop(guard);
        let outlined = layers(&g);
        assert_eq!(made.len(), 2);
        assert_eq!(outlined[1].1.len(), 1, "the stroke group holds its glyph");
        editor.delete_nodes(&mut g, &made, None).expect("delete");
        assert!(layers(&g).is_empty());
        for round in 0..2 {
            editor.undo_or_redo(&mut g, false).expect("undo delete");
            assert_eq!(layers(&g), outlined, "round {round}");
            editor.undo_or_redo(&mut g, false).expect("undo outline");
            assert_eq!(layers(&g), before, "round {round}");
            editor.undo_or_redo(&mut g, true).expect("redo outline");
            assert_eq!(layers(&g), outlined, "round {round}");
            editor.undo_or_redo(&mut g, true).expect("redo delete");
            assert!(layers(&g).is_empty(), "round {round}: {:?}", layers(&g));
        }
    }
}
