//! Structure commands (`editor/structure.ts`, `structure/container-wrap.ts`,
//! `structure/group/ungroup.ts`, `structure/reorder.ts`, `structure/state.ts`) and the slot check
//! they share (`components/slots/index.ts`).

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, to_patch};
use scene_graph::scene::slots::SlotScope;
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot};

use crate::text::{default_node_name, js_trim, named_by_text, next_numbered_name};
use crate::{
    Act, Editor, R, assert_node_editable, child_ids, index_of, kind, node_id, parent_or, patch,
    slot, truthy_parent,
};

/// The containers the canvas wraps layers in (`WrapContainerType`, this slice's two).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerType {
    Group,
    Frame,
    /// Slice E4: `COMPONENT`.
    Component,
    /// Slice E4: `COMPONENT_SET`.
    ComponentSet,
}

impl ContainerType {
    fn type_name(self) -> &'static str {
        match self {
            ContainerType::Group => "GROUP",
            ContainerType::Frame => "FRAME",
            ContainerType::Component => "COMPONENT",
            ContainerType::ComponentSet => "COMPONENT_SET",
        }
    }

    /// `CONTAINER_NAMES[type]`.
    fn name(self) -> &'static str {
        match self {
            ContainerType::Group => "Group",
            ContainerType::Frame => "Frame",
            ContainerType::Component => "Component",
            ContainerType::ComponentSet => "Component Set",
        }
    }
}

/// Where a wrapped layer was: `{id, x, y, index}`.
#[derive(Clone, Debug)]
pub struct Orig {
    id: JsString,
    x: Slot<f64>,
    y: Slot<f64>,
    index: f64,
}

/// What both sides of a wrap's undo step share (container-wrap.ts:105).
#[derive(Debug)]
pub struct Wrap {
    container_type: ContainerType,
    origs: Vec<Orig>,
    parent_id: JsString,
    index: f64,
    container_id: JsString,
    prev_selection: Vec<JsString>,
    /// `containerNode`: the object `createNode` returned stays live until its layer is first
    /// deleted; redo spreads what it held then. `true` once frozen.
    container: RefCell<(Option<SceneNode>, bool)>,
}

impl Wrap {
    /// Follows the live container object: a copy while its layer exists, frozen once it is gone.
    pub(crate) fn observe(&self, g: &Graph) {
        let mut cell = self.container.borrow_mut();
        if cell.1 {
            return;
        }
        match g.node(&self.container_id) {
            Some(node) => cell.0 = Some(node.clone()),
            None => cell.1 = true,
        }
    }
}

/// What an ungroup's undo puts back (ungroup.ts:24).
#[derive(Debug)]
pub struct Regroup {
    parent_id: JsString,
    group_index: f64,
    origs: Vec<Orig>,
    snapshot: SceneNode,
    prev_selection: Vec<JsString>,
}

fn run(act: Act) -> Program<Act> {
    Program::Run(act)
}

/// `inStackOrder(graph, nodes, parentId)`: siblings bottom to top (a stable sort).
pub(crate) fn in_stack_order(
    g: &Graph,
    nodes: &[SceneNode],
    parent_id: &JsString,
) -> Vec<SceneNode> {
    let order: Vec<JsString> = g
        .node(parent_id)
        .map(|p| child_ids(p).to_vec())
        .unwrap_or_default();
    let mut sorted = nodes.to_vec();
    sorted.sort_by(|a, b| {
        let (ia, ib) = (index_of(&order, &node_id(a)), index_of(&order, &node_id(b)));
        ia.total_cmp(&ib)
    });
    sorted
}

/// `wrapNodes(graph, type, nodes, parentId, index, props)` (container-wrap.ts:57).
fn wrap_nodes(
    g: &mut Graph,
    ty: ContainerType,
    nodes: &[SceneNode],
    parent_id: &JsString,
    index: f64,
    props: &NodePatch,
) -> R<JsString> {
    let stacked = in_stack_order(g, nodes, parent_id);
    let refs: Vec<&SceneNode> = match ty {
        ContainerType::Group => stacked.iter().collect(),
        _ => nodes.iter().collect(),
    };
    let bounds = match ty {
        ContainerType::Group => g.group_bounds(&refs, parent_id, (0.0, 0.0)),
        _ => g.axis_aligned_bounds_in_parent(&refs, parent_id),
    };
    let base = patch(vec![
        NodeField::Name(Slot::Value(JsString::from(ty.name()))),
        NodeField::X(Slot::Value(bounds.x)),
        NodeField::Y(Slot::Value(bounds.y)),
        NodeField::Width(Slot::Value(bounds.width)),
        NodeField::Height(Slot::Value(bounds.height)),
        NodeField::Fills(Slot::Value(Vec::new())),
    ]);
    let container = g.create_node(ty.type_name(), parent_id, &base.spread(props))?;
    for node in in_stack_order(g, nodes, parent_id) {
        g.reparent_node(&node_id(&node), &container)?;
    }
    g.insert_child_at(&container, parent_id, index)?;
    Ok(container)
}

impl Editor {
    /// `prepareSlotEdits(ctx, parentIds)` (slots/index.ts:21): false when a parent is a locked
    /// part of an instance, else each untouched slot is claimed first, as its own undo step.
    pub(crate) fn prepare_slot_edits(&mut self, g: &mut Graph, parents: &[JsString]) -> R<bool> {
        let mut slots: Vec<(JsString, JsString, JsString)> = Vec::new();
        for parent in parents {
            if g.node(parent).is_some_and(|n| kind(n) == "SLICE") {
                return Ok(false);
            }
            match g.slot_scope(parent) {
                SlotScope::Locked { .. } => return Ok(false),
                SlotScope::Slot {
                    frame,
                    instance,
                    property_id,
                } => match slots.iter_mut().find(|(f, _, _)| *f == frame) {
                    Some(entry) => *entry = (frame, instance, property_id),
                    None => slots.push((frame, instance, property_id)),
                },
                SlotScope::Free => {}
            }
        }
        for (frame, instance, property_id) in &slots {
            let owned = g
                .node(frame)
                .is_some_and(|f| g.owns_slot_content(f, Some(property_id)));
            if owned {
                continue;
            }
            self.record_subtree_edit(g, "Edit slot", std::slice::from_ref(instance), |_, g| {
                g.claim_slot_content(frame, instance, property_id)
            })?;
        }
        Ok(true)
    }

    /// `wrappableParentId(ctx, nodes)` (container-wrap.ts:29): the parent these layers share when
    /// a new container may go there. Reads only.
    pub(crate) fn wrappable_parent_id(&self, g: &Graph, nodes: &[SceneNode]) -> Option<JsString> {
        let first = nodes.first()?;
        let current = &self.state.current_page_id;
        let parent_id = parent_or(first, current);
        if nodes.iter().any(|n| parent_or(n, current) != parent_id) {
            return None;
        }
        if g.node(&parent_id).is_some_and(|n| kind(n) == "SLICE") {
            return None;
        }
        if matches!(g.slot_scope(&parent_id), SlotScope::Locked { .. }) {
            return None;
        }
        Some(parent_id)
    }

    /// `wrapParentId(ctx, nodes)` (container-wrap.ts:43): that parent, claiming an untouched slot
    /// first.
    pub(crate) fn wrap_parent_id(
        &mut self,
        g: &mut Graph,
        nodes: &[SceneNode],
    ) -> R<Option<JsString>> {
        let Some(parent_id) = self.wrappable_parent_id(g, nodes) else {
            return Ok(None);
        };
        Ok(self
            .prepare_slot_edits(g, std::slice::from_ref(&parent_id))?
            .then_some(parent_id))
    }

    /// `groupSelected()` and `frameSelection()`: `wrapSelectionInContainer` (container-wrap.ts:96).
    pub fn wrap_selection(&mut self, g: &mut Graph, ty: ContainerType) -> R<Option<JsString>> {
        self.wrap_selection_with(g, ty, &NodePatch::default())
    }

    /// `wrapSelectionInContainer(ctx, type, selectedNodes, extraProps)`: `extra` is spread after
    /// the numbered name.
    pub(crate) fn wrap_selection_with(
        &mut self,
        g: &mut Graph,
        ty: ContainerType,
        extra: &NodePatch,
    ) -> R<Option<JsString>> {
        let nodes = self.selected_nodes(g);
        self.wrap_nodes_with(g, ty, nodes, extra)
    }

    /// `wrapSelectionInContainer(ctx, type, nodes, extraProps)` for given layers.
    pub(crate) fn wrap_nodes_with(
        &mut self,
        g: &mut Graph,
        ty: ContainerType,
        nodes: Vec<SceneNode>,
        extra: &NodePatch,
    ) -> R<Option<JsString>> {
        let Some(parent_id) = self.wrap_parent_id(g, &nodes)? else {
            return Ok(None);
        };
        let Some(parent) = g.node(&parent_id) else {
            return Ok(None);
        };
        let siblings = child_ids(parent).to_vec();
        let prev_selection = self.state.selected_ids.clone();
        let mut origs: Vec<Orig> = nodes
            .iter()
            .map(|n| Orig {
                id: node_id(n),
                x: slot(&n.x),
                y: slot(&n.y),
                index: index_of(&siblings, &node_id(n)),
            })
            .collect();
        origs.sort_by(|a, b| a.index.total_cmp(&b.index));
        let top = nodes
            .iter()
            .map(|n| index_of(&siblings, &node_id(n)))
            .fold(f64::NEG_INFINITY, f64::max);
        let index = top - (nodes.len() as f64 - 1.0);
        let props = if ty == ContainerType::ComponentSet {
            // `NUMBERED_WHEN_WRAPPED` leaves a set unnamed here: `wrapNodes` names it.
            extra.clone()
        } else {
            let name = next_numbered_name(g, &parent_id, ty.name());
            patch(vec![NodeField::Name(Slot::Value(name))]).spread(extra)
        };
        let container_id = wrap_nodes(g, ty, &nodes, &parent_id, index, &props)?;
        self.set_selected_ids(vec![container_id.clone()]);
        let label = match ty {
            ContainerType::ComponentSet => "Combine as variants".to_owned(),
            _ => format!("Create {}", ty.type_name().to_ascii_lowercase()),
        };
        let wrap = Rc::new(Wrap {
            container_type: ty,
            origs,
            parent_id,
            index,
            container_id: container_id.clone(),
            prev_selection,
            container: RefCell::new((g.node(&container_id).cloned(), false)),
        });
        self.live_wraps.push(Rc::downgrade(&wrap));
        self.push(
            g,
            &JsString::from(label.as_str()),
            run(Act::Wrap(wrap.clone())),
            run(Act::Unwrap(wrap)),
        );
        Ok(Some(container_id))
    }

    /// The wrap's `forward` (container-wrap.ts:132).
    pub(crate) fn redo_wrap(&mut self, g: &mut Graph, wrap: &Wrap) -> R<()> {
        let nodes: Vec<SceneNode> = wrap
            .origs
            .iter()
            .filter_map(|o| g.node(&o.id).cloned())
            .collect();
        let mut props = wrap
            .container
            .borrow()
            .0
            .as_ref()
            .map(to_patch)
            .unwrap_or_default();
        props.put(NodeField::Childids(Slot::Value(Vec::new())));
        props.put(NodeField::Id(Slot::Value(wrap.container_id.clone())));
        wrap_nodes(
            g,
            wrap.container_type,
            &nodes,
            &wrap.parent_id,
            wrap.index,
            &props,
        )?;
        self.set_selected_ids(vec![wrap.container_id.clone()]);
        Ok(())
    }

    /// The wrap's `inverse` (container-wrap.ts:141).
    pub(crate) fn undo_wrap(&mut self, g: &mut Graph, wrap: &Wrap) -> R<()> {
        for orig in &wrap.origs {
            g.reparent_node(&orig.id, &wrap.parent_id)?;
            g.update_node(
                &orig.id,
                patch(vec![
                    NodeField::X(orig.x.clone()),
                    NodeField::Y(orig.y.clone()),
                ]),
            )?;
        }
        wrap.observe(g);
        wrap.container.borrow_mut().1 = true;
        g.delete_node(&wrap.container_id)?;
        for orig in &wrap.origs {
            g.insert_child_at(&orig.id, &wrap.parent_id, orig.index)?;
        }
        self.set_selected_ids(wrap.prev_selection.clone());
        Ok(())
    }

    /// `ungroupSelected()` (ungroup.ts:22).
    pub fn ungroup_selected(&mut self, g: &mut Graph) -> R<()> {
        let Some(node) = self.selected_node(g) else {
            return Ok(());
        };
        if kind(&node) != "GROUP" {
            return Ok(());
        }
        let parent_id = parent_or(&node, &self.state.current_page_id);
        let Some(parent) = g.node(&parent_id) else {
            return Ok(());
        };
        let group_id = node_id(&node);
        let group_index = index_of(child_ids(parent), &group_id);
        let prev_selection = self.state.selected_ids.clone();
        let origs = child_ids(&node)
            .iter()
            .map(|id| match g.node(id) {
                Some(child) => Orig {
                    id: id.clone(),
                    x: slot(&child.x),
                    y: slot(&child.y),
                    index: 0.0,
                },
                None => Orig {
                    id: id.clone(),
                    x: Slot::Value(0.0),
                    y: Slot::Value(0.0),
                    index: 0.0,
                },
            })
            .collect();
        self.ungroup(g, &group_id)?;
        let regroup = Rc::new(Regroup {
            parent_id,
            group_index,
            origs,
            snapshot: node,
            prev_selection,
        });
        self.push(
            g,
            &JsString::from("Ungroup"),
            run(Act::Ungroup(group_id)),
            run(Act::Regroup(regroup)),
        );
        Ok(())
    }

    /// `ungroup()`: `ungroupNode(graph, groupId)` (ungroup.ts:10), then the children selected.
    pub(crate) fn ungroup(&mut self, g: &mut Graph, group_id: &JsString) -> R<()> {
        let Some(node) = g.node(group_id) else {
            return Ok(());
        };
        let Some(parent) = truthy_parent(node).and_then(|p| g.node(p)) else {
            return Ok(());
        };
        let parent_id = node_id(parent);
        g.assert_child_placement(&parent_id, "ungroup")?;
        let (Some(node), Some(parent)) = (g.node(group_id), g.node(&parent_id)) else {
            return Ok(());
        };
        let index = index_of(child_ids(parent), group_id);
        let children = child_ids(node).to_vec();
        for (i, id) in children.iter().enumerate() {
            g.reparent_node(id, &parent_id)?;
            g.insert_child_at(id, &parent_id, index + i as f64)?;
        }
        g.delete_node(group_id)?;
        self.set_selected_ids(crate::unique(children));
        Ok(())
    }

    /// The ungroup's `inverse` (ungroup.ts:45).
    pub(crate) fn regroup(&mut self, g: &mut Graph, regroup: &Regroup) -> R<()> {
        let group_id = node_id(&regroup.snapshot);
        let mut overrides = to_patch(&regroup.snapshot);
        overrides.put(NodeField::Childids(Slot::Value(Vec::new())));
        overrides.put(NodeField::Id(Slot::Value(group_id.clone())));
        let created = g.create_node("GROUP", &regroup.parent_id, &overrides)?;
        g.insert_child_at(&created, &regroup.parent_id, regroup.group_index)?;
        for orig in &regroup.origs {
            g.reparent_node(&orig.id, &created)?;
            g.update_node(
                &orig.id,
                patch(vec![
                    NodeField::X(orig.x.clone()),
                    NodeField::Y(orig.y.clone()),
                ]),
            )?;
        }
        self.set_selected_ids(regroup.prev_selection.clone());
        Ok(())
    }

    /// `reparentNodes(nodeIds, newParentId)` (structure.ts:37).
    pub fn reparent_nodes(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        new_parent: &JsString,
    ) -> R<bool> {
        let parent_kind = g.node(new_parent).map(kind);
        let movable: Vec<JsString> = ids
            .iter()
            .filter(|id| {
                let section = g.node(id).is_some_and(|n| kind(n) == "SECTION");
                (!section || matches!(parent_kind, None | Some("CANVAS" | "SECTION")))
                    && !g.creates_component_cycle(id, new_parent)
            })
            .cloned()
            .collect();
        if movable.is_empty() {
            return Ok(true);
        }
        let mut parents = vec![new_parent.clone()];
        for id in &movable {
            if let Some(current) = g.node(id).and_then(truthy_parent)
                && current != new_parent
                && !parents.contains(current)
            {
                parents.push(current.clone());
            }
        }
        if !self.prepare_slot_edits(g, &parents)? {
            return Ok(false);
        }
        for id in &movable {
            g.reparent_node(id, new_parent)?;
        }
        Ok(true)
    }

    /// `applyChildOrder(parentId, childIds)` (reorder.ts:101).
    pub(crate) fn apply_child_order(
        &mut self,
        g: &mut Graph,
        parent_id: &JsString,
        order: &[JsString],
    ) -> R<()> {
        assert_node_editable(g, parent_id)?;
        let current: Vec<JsString> = g
            .node(parent_id)
            .map(|p| child_ids(p).to_vec())
            .unwrap_or_default();
        for (index, child) in order.iter().enumerate() {
            if current.get(index) != Some(child) {
                assert_node_editable(g, child)?;
            }
        }
        for (index, child) in order.iter().enumerate() {
            if g.node(parent_id).and_then(|p| child_ids(p).get(index)) == Some(child) {
                continue;
            }
            g.insert_child_at(child, parent_id, index as f64)?;
        }
        self.run_layout_for_parents(g, std::slice::from_ref(parent_id))?;
        self.request_render();
        Ok(())
    }

    /// `setChildOrder(parentId, order, label)` (reorder.ts:115).
    pub fn set_child_order(
        &mut self,
        g: &mut Graph,
        parent_id: &JsString,
        order: &[JsString],
        label: &JsString,
    ) -> R<()> {
        let Some(before) = g.node(parent_id).map(|p| child_ids(p).to_vec()) else {
            return Ok(());
        };
        if order
            .iter()
            .enumerate()
            .all(|(i, id)| before.get(i) == Some(id))
        {
            return Ok(());
        }
        self.run_batch(g, label, |ed, g| {
            if !ed.prepare_slot_edits(g, std::slice::from_ref(parent_id))? {
                return Ok(());
            }
            let previous: Vec<JsString> = g
                .node(parent_id)
                .map(|p| child_ids(p).to_vec())
                .unwrap_or_default();
            let next = order.to_vec();
            ed.apply_child_order(g, parent_id, &next)?;
            ed.push(
                g,
                label,
                run(Act::ChildOrder(parent_id.clone(), next)),
                run(Act::ChildOrder(parent_id.clone(), previous)),
            );
            Ok(())
        })
    }

    /// `moveSelectionInZOrder(label, reorder)` (reorder.ts:132).
    pub fn move_in_z_order(&mut self, g: &mut Graph, order: ZOrder) -> R<()> {
        let selected = self.state.selected_ids.clone();
        for id in &selected {
            assert_node_editable(g, id)?;
        }
        let mut parents: Vec<JsString> = Vec::new();
        for id in &selected {
            if let Some(p) = g.node(id).and_then(truthy_parent)
                && !parents.contains(p)
            {
                parents.push(p.clone());
            }
        }
        let mut before = Vec::new();
        let mut after = Vec::new();
        for parent in parents {
            let Some(children) = g.node(&parent).map(|p| child_ids(p).to_vec()) else {
                continue;
            };
            let next = order.reorder(&children, &selected);
            if next
                .iter()
                .enumerate()
                .all(|(i, id)| children.get(i) == Some(id))
            {
                continue;
            }
            before.push(run(Act::ChildOrder(parent.clone(), children)));
            after.push(run(Act::ChildOrder(parent.clone(), next.clone())));
            self.apply_child_order(g, &parent, &next)?;
        }
        if after.is_empty() {
            return Ok(());
        }
        self.push(
            g,
            &JsString::from(order.label()),
            Program::Seq(after),
            Program::Seq(before),
        );
        Ok(())
    }

    /// `toggleNodeLock(id)` (state.ts:64).
    pub fn toggle_node_lock(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        assert_node_editable(g, id)?;
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let locked = !node.locked.value().copied().unwrap_or(false);
        let set = |value: bool| patch(vec![NodeField::Locked(Slot::Value(value))]);
        g.update_node(id, set(locked))?;
        let label = if locked { "Lock layer" } else { "Unlock layer" };
        self.push(
            g,
            &JsString::from(label),
            run(Act::Update(id.clone(), set(locked))),
            run(Act::Update(id.clone(), set(!locked))),
        );
        Ok(())
    }

    /// `toggleLock()` (state.ts:90).
    pub fn toggle_lock(&mut self, g: &mut Graph) -> R<()> {
        let selected = self.state.selected_ids.clone();
        for id in &selected {
            assert_node_editable(g, id)?;
        }
        self.run_batch(g, &JsString::from("Toggle lock"), |ed, g| {
            selected
                .iter()
                .try_for_each(|id| ed.toggle_node_lock(g, id))
        })
    }

    /// `previewRenameSelected(options)` (structure.ts:199): the names, in selection order, and
    /// whether the pattern is not a regular expression.
    pub(crate) fn preview_rename_selected(
        &self,
        g: &Graph,
        pattern: &JsString,
        replacement: &JsString,
        start_number: f64,
    ) -> (Vec<(JsString, JsString)>, bool) {
        let nodes = self.selected_nodes(g);
        let preview =
            crate::rename::preview_renamed_nodes(&nodes, pattern, replacement, start_number);
        let names = nodes
            .iter()
            .zip(preview.names)
            .map(|(node, name)| (node_id(node), name))
            .collect();
        (names, preview.invalid)
    }

    /// `renameSelected(options)` (structure.ts:203): every selected layer named by the pattern,
    /// as one undo step; a layer named by its text keeps the name it is given.
    pub fn rename_selected(
        &mut self,
        g: &mut Graph,
        pattern: &JsString,
        replacement: &JsString,
        start_number: f64,
    ) -> R<()> {
        let nodes = self.selected_nodes(g);
        if nodes.is_empty() {
            return Ok(());
        }
        let preview =
            crate::rename::preview_renamed_nodes(&nodes, pattern, replacement, start_number);
        if preview.invalid {
            return Ok(());
        }
        let before: Vec<Act> = nodes
            .iter()
            .map(|node| {
                let name = node
                    .name
                    .value()
                    .cloned()
                    .unwrap_or_else(|| JsString::from(""));
                Act::Update(node_id(node), named_fields(node, &name))
            })
            .collect();
        let names: Vec<Act> = nodes
            .iter()
            .zip(preview.names)
            .map(|(node, name)| Act::Update(node_id(node), named_fields(node, &name)))
            .collect();
        for act in &names {
            if let Act::Update(id, fields) = act {
                g.update_node(id, fields.clone())?;
            }
        }
        self.push(
            g,
            &JsString::from("Rename selection"),
            Program::Seq(names.iter().map(|act| run(act.clone())).collect()),
            Program::Seq(before.into_iter().map(run).collect()),
        );
        Ok(())
    }

    /// `renameNode(id, name)` (structure.ts:233).
    pub fn rename_node(&mut self, g: &mut Graph, id: &JsString, name: &JsString) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let previous = patch(vec![
            NodeField::Name(slot(&node.name)),
            NodeField::Autorename(slot(&node.auto_rename)),
        ]);
        let trimmed = js_trim(&name.0);
        let next = if trimmed.is_empty() {
            default_node_name(kind(node))
        } else {
            JsString(trimmed.to_vec())
        };
        if node.name.value() == Some(&next) {
            return Ok(());
        }
        let auto_rename = if named_by_text(node) {
            Slot::Value(false)
        } else {
            slot(&node.auto_rename)
        };
        let renamed = patch(vec![
            NodeField::Name(Slot::Value(next)),
            NodeField::Autorename(auto_rename),
        ]);
        g.update_node(id, renamed.clone())?;
        self.push(
            g,
            &JsString::from("Rename"),
            run(Act::Update(id.clone(), renamed)),
            run(Act::Update(id.clone(), previous)),
        );
        Ok(())
    }
}

/// The `{ name, autoRename }` patch a rename writes; a layer named by its text stops being
/// renamed by it (`namedByText(node) ? false : node.autoRename`).
fn named_fields(node: &SceneNode, name: &JsString) -> NodePatch {
    let auto_rename = if named_by_text(node) {
        Slot::Value(false)
    } else {
        slot(&node.auto_rename)
    };
    patch(vec![
        NodeField::Name(Slot::Value(name.clone())),
        NodeField::Autorename(auto_rename),
    ])
}

/// The four z-order commands (reorder.ts:168-205).
#[derive(Clone, Copy, Debug)]
pub enum ZOrder {
    BringForward,
    SendBackward,
    BringToFront,
    SendToBack,
}

impl ZOrder {
    fn label(self) -> &'static str {
        match self {
            ZOrder::BringForward => "Bring forward",
            ZOrder::SendBackward => "Send backward",
            ZOrder::BringToFront => "Bring to front",
            ZOrder::SendToBack => "Send to back",
        }
    }

    fn reorder(self, children: &[JsString], selected: &[JsString]) -> Vec<JsString> {
        let picked = |id: &JsString| selected.contains(id);
        match self {
            ZOrder::BringForward => move_adjacent(children, selected, true),
            ZOrder::SendBackward => move_adjacent(children, selected, false),
            ZOrder::BringToFront => {
                let (sel, rest): (Vec<JsString>, Vec<JsString>) =
                    children.iter().cloned().partition(picked);
                rest.into_iter().chain(sel).collect()
            }
            ZOrder::SendToBack => {
                let (sel, rest): (Vec<JsString>, Vec<JsString>) =
                    children.iter().cloned().partition(picked);
                sel.into_iter().chain(rest).collect()
            }
        }
    }
}

/// `moveAdjacent(childIds, selectedIds, direction)` (reorder.ts:149).
fn move_adjacent(children: &[JsString], selected: &[JsString], forward: bool) -> Vec<JsString> {
    let mut result = children.to_vec();
    let len = result.len() as i64;
    let (start, end, step) = if forward {
        (len - 2, -1, -1)
    } else {
        (1, len, 1)
    };
    let mut index = start;
    // TS loops without end when a parent lists none of its children; that never happens here.
    while index != end && (-1..=len).contains(&index) {
        let neighbor = index - step;
        if (0..len).contains(&index) && (0..len).contains(&neighbor) {
            let (i, n) = (index as usize, neighbor as usize);
            if selected.contains(&result[i]) && !selected.contains(&result[n]) {
                result.swap(i, n);
            }
        }
        index += step;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<JsString> {
        list.iter().map(|s| JsString::from(*s)).collect()
    }

    #[test]
    fn moves_selected_layers_one_step() {
        let children = ids(&["a", "b", "c", "d"]);
        assert_eq!(
            move_adjacent(&children, &ids(&["a", "c"]), true),
            ids(&["b", "a", "d", "c"])
        );
        assert_eq!(
            move_adjacent(&children, &ids(&["b", "d"]), false),
            ids(&["b", "a", "d", "c"])
        );
    }
}

/// A layer's move by `reorderChildWithUndo` (reorder.ts:66): what its redo and undo replay.
#[derive(Debug)]
pub struct Reorder {
    node: JsString,
    orig_parent: JsString,
    new_parent: JsString,
    index: f64,
    orig_index: f64,
    reparents: bool,
    orig_place: NodePatch,
}

impl Editor {
    /// `reorderChildWithUndo(nodeId, newParentId, insertIndex)` (reorder.ts:66): moves a layer to
    /// `index` among `new_parent`'s children, counted without the layer, in one `Reorder` step. A
    /// new parent keeps the layer where it is drawn; a move that would put a component inside
    /// itself is refused.
    pub fn reorder_child_with_undo(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        new_parent: &JsString,
        index: f64,
    ) -> R<()> {
        self.run_batch(g, &JsString::from("Reorder"), |e, g| {
            e.reorder_child(g, id, new_parent, index)
        })
    }

    /// `reorderChild(nodeId, newParentId, insertIndex)` (reorder.ts:71).
    fn reorder_child(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        new_parent: &JsString,
        index: f64,
    ) -> R<()> {
        assert_node_editable(g, id)?;
        assert_node_editable(g, new_parent)?;
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let orig_parent = parent_or(node, &self.state.current_page_id);
        let reparents = orig_parent != *new_parent;
        if reparents && g.creates_component_cycle(id, new_parent) {
            return Ok(());
        }
        if !self.prepare_slot_edits(g, &[orig_parent.clone(), new_parent.clone()])? {
            return Ok(());
        }
        let orig_index = g
            .node(&orig_parent)
            .map_or(0.0, |parent| index_of(child_ids(parent), id));
        let mut orig_place = NodePatch::default();
        if let Some(node) = g.node(id) {
            for key in ["x", "y", "rotation", "flipX", "flipY"] {
                if let Some(value) = scene_graph::scene::fields::get(node, key) {
                    orig_place.put(value);
                }
            }
        }
        let step = Rc::new(Reorder {
            node: id.clone(),
            orig_parent: orig_parent.clone(),
            new_parent: new_parent.clone(),
            index,
            orig_index,
            reparents,
            orig_place,
        });
        self.run_reorder_act(g, &step, true)?;
        self.push(
            g,
            &JsString::from("Reorder"),
            Program::Run(Act::Reorder(step.clone(), true)),
            Program::Run(Act::Reorder(step, false)),
        );
        self.fit_enclosing_groups_with_undo(g, &[orig_parent, new_parent.clone()])
    }

    /// The move's `place()` (`true`) or its inverse (`false`) (reorder.ts:84, 96).
    pub(crate) fn run_reorder_act(&mut self, g: &mut Graph, step: &Reorder, redo: bool) -> R<()> {
        let id = &step.node;
        if redo {
            if step.reparents {
                g.reparent_node(id, &step.new_parent)?;
            }
            g.insert_child_at(id, &step.new_parent, step.index)?;
            if step.reparents {
                self.run_layout_for_node(g, id)?;
            }
            self.run_layout_for_parents(g, &[step.new_parent.clone(), step.orig_parent.clone()])
        } else {
            g.insert_child_at(id, &step.orig_parent, step.orig_index)?;
            g.update_node(id, step.orig_place.clone())?;
            if step.reparents {
                self.run_layout_for_node(g, id)?;
            }
            self.run_layout_for_parents(g, &[step.orig_parent.clone(), step.new_parent.clone()])
        }
    }
}
