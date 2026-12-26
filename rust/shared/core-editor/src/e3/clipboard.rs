//! Copy and paste of Pairdraw snapshots inside one document: the snapshot `prepareCopy` takes
//! (`clipboard/snapshot.ts`, `placement.ts` `clipboardPlacement`), and `pasteSnapshot`
//! (`clipboard.ts`) with its same-document dependency import (`dependencies.ts`), paste target
//! (`paste/target.ts`), placement (`placement.ts`) and undo (`clipboard/history.ts`).
//!
//! Not ported: the font load a paste starts runs after its undo step, past the end of a script.

use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use scene_graph::matrix::{Mat3, invert, map_point, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{Bounds, local_transform_from_world, node_local_matrix};
use scene_graph::scene::extra::STYLE_LINK_FIELDS;
use scene_graph::scene::fields::{PatchExt, to_patch};
use scene_graph::scene::icons::accepts_content;
use scene_graph::scene::images::Images;
use scene_graph::scene::slots::SlotScope;
use scene_graph::scene::transfer::style_run_references;
use scene_graph::scene::undo::Program;
use scene_graph::scene::variables::AppliedBoundPaints;
use scene_graph::types::{InstanceOverrideState, JsString, NodeField, NodePatch, SceneNode, Slot};

use super::Act as E3Act;
use super::clipboard_dependencies::{
    ClipboardImportChoice, resolved_clipboard_bindings, with_clipboard_origin,
};
use super::clipboard_variables::{
    ClipboardVariables, capture_clipboard_variables, style_link_value,
};
use super::delete::{DeletedEntry, restore_deleted_entries, snapshot_subtree};
use crate::e7::Scope;
use crate::{Act, Editor, R, child_ids, kind, node_id, parent_or, truthy_parent};

/// A copied layer's frame and that frame's canvas box (`ClipboardSource`).
pub type Source = (JsString, Bounds);

impl CreatedStep {
    /// The step of a paste whose undo/redo is its transfer plan (`pushCreatedNodesUndo` with a
    /// `PasteHistoryOperation`).
    pub(super) fn pasted(
        roots: &[JsString],
        page: &JsString,
        previous: &[JsString],
        transfer: Rc<TransferStep>,
    ) -> CreatedStep {
        CreatedStep {
            roots: roots.to_vec(),
            snapshots: Vec::new(),
            paste: Some((page.clone(), previous.to_vec())),
            transfer: Some(transfer),
        }
    }
}

/// `ClipboardNodeTree`: a copied layer with its copied layers.
#[derive(Clone, Debug)]
pub struct Tree {
    pub node: SceneNode,
    pub children: Vec<Tree>,
}

impl Tree {
    /// A tree from a node and its restored children (the clipboard payload's shape).
    pub(super) fn new(node: SceneNode, children: Vec<Tree>) -> Tree {
        Tree { node, children }
    }

    /// The copied layer.
    pub(super) fn node(&self) -> &SceneNode {
        &self.node
    }
}

/// `ClipboardSnapshot` of layers that bring no styles, variables, images or fonts.
#[derive(Clone, Debug)]
pub struct ClipboardSnapshot {
    /// `sourceRootId`: the document the snapshot was copied from.
    pub source_root_id: JsString,
    pub component_dependencies: Vec<Tree>,
    /// `styleDefinitions`: the shared style layers the copied layers link.
    pub style_definitions: Vec<SceneNode>,
    /// `variableDependencies`: the variables, collections and active modes the layers bind.
    pub variable_dependencies: ClipboardVariables,
    pub nodes: Vec<Tree>,
    /// `placement.transforms`.
    pub transforms: Vec<Mat3>,
    /// `placement.sources`: the copied layer's frame and its canvas box.
    pub sources: Vec<Option<Source>>,
    /// `appliedBoundPaints`: the colours the copied layers' bindings last applied.
    pub applied_bound_paints: AppliedBoundPaints,
    /// `images`: the bytes of the image paints the copied layers name.
    pub images: Images,
    /// `resolvedBindings`: by copied layer, the values its bindings showed, for a paste as is.
    pub resolved_bindings: IndexMap<JsString, NodePatch>,
}

/// What `importClipboardDependencies` (`dependencies.ts`) hands the paste beside its layers.
#[derive(Clone, Debug, Default)]
pub(super) struct DependencyImport {
    /// By a dependency's id, the component of this document it becomes.
    pub component_matches: IndexMap<JsString, JsString>,
    /// The copying document's root id, recorded on each dependency the paste creates.
    pub clipboard_origin: Option<JsString>,
    /// Whether the layers bind this document's variables and resolve them once placed.
    pub resolve_bindings: bool,
}

/// The undo step of layers a paste created (`pushCreatedNodesUndo`, clipboard.ts:186) or of the
/// component dependencies it imported (clipboard.ts:446).
#[derive(Debug)]
pub struct CreatedStep {
    roots: Vec<JsString>,
    snapshots: Vec<SceneNode>,
    /// The pasted layers' page and the selection before; `None` for imported dependencies, which
    /// go back on the current page and leave the selection and layout alone.
    paste: Option<(JsString, Vec<JsString>)>,
    /// A styled paste's transfer plan (`PasteHistoryOperation`): undo removes it, redo applies
    /// the state captured when the step was pushed.
    transfer: Option<Rc<TransferStep>>,
}

/// `PasteHistoryOperation` (`replace.ts`): the transfer state a styled paste's undo step needs.
#[derive(Debug)]
pub struct TransferStep {
    plan: scene_graph::scene::transfer::GraphTransferPlan,
    captured: std::cell::RefCell<Option<scene_graph::scene::transfer::GraphTransferPlan>>,
}

impl TransferStep {
    pub(super) fn capture(&self, g: &Graph) -> R<()> {
        let state = scene_graph::scene::transfer::capture_transferred_state(g, &self.plan)?;
        *self.captured.borrow_mut() = Some(state);
        Ok(())
    }

    fn plan(&self) -> scene_graph::scene::transfer::GraphTransferPlan {
        match self.captured.borrow().as_ref() {
            Some(plan) => plan.clone(),
            None => self.plan.clone(),
        }
    }

    /// A step around a transfer plan the paste already prepared.
    pub(super) fn new(plan: scene_graph::scene::transfer::GraphTransferPlan) -> TransferStep {
        TransferStep {
            plan,
            captured: std::cell::RefCell::new(None),
        }
    }

    fn redo(&self, g: &mut Graph) -> R<()> {
        scene_graph::scene::transfer::apply_graph_transfer(g, &self.plan())
    }

    fn undo(&self, g: &mut Graph) -> R<()> {
        scene_graph::scene::transfer::remove_graph_transfer(g, &self.plan())
    }
}

/// `PasteOptions` (clipboard.ts:56) without a dependency choice.
#[derive(Clone, Copy, Debug, Default)]
pub struct PasteOptions {
    pub replace_selection: bool,
    pub replace_in_instance: bool,
}

/// The undo step of a paste that replaced the selection (`pushPasteReplaceUndo`, replace.ts:54).
#[derive(Debug)]
pub struct ReplaceStep {
    created: Vec<JsString>,
    snapshots: Vec<SceneNode>,
    deleted: Vec<DeletedEntry>,
    page: JsString,
    prev_selection: Vec<JsString>,
    /// A paste's transfer plan: redo applies its captured state and undo removes it, as
    /// `pushPasteReplaceUndo` uses a `PasteHistoryOperation`.
    transfer: Option<Rc<TransferStep>>,
}

/// `reorderCreatedAtReplacementIndex(ctx, created, deleted)` (replace.ts:35).
fn reorder_created(g: &mut Graph, created: &[JsString], deleted: &[DeletedEntry]) -> R<()> {
    let Some(first) = deleted.first().filter(|d| !d.parent_id.0.is_empty()) else {
        return Ok(());
    };
    for (i, id) in created.iter().enumerate() {
        if g.node(id).and_then(truthy_parent) != Some(&first.parent_id) {
            continue;
        }
        g.insert_child_at(id, &first.parent_id, first.index + i as f64)?;
    }
    Ok(())
}

/// `patternSourceReport(nodeIds)` (clipboard.ts:483): the pattern sources among the layers and
/// how many of them the document lacks.
pub(super) fn pattern_source_report(g: &Graph, ids: &[JsString]) -> (usize, usize) {
    let mut sources: IndexSet<JsString> = IndexSet::new();
    let mut missing: IndexSet<JsString> = IndexSet::new();
    for node in collect_subtrees(g, ids) {
        for fill in node.fills.value().map_or(&[][..], Vec::as_slice) {
            let Some(source) = fill.source_node_id.value().filter(|s| !s.0.is_empty()) else {
                continue;
            };
            if fill.type_.as_str() != "PATTERN" {
                continue;
            }
            sources.insert(source.clone());
            let found = g.node(source).is_some()
                || g.nodes().any(|n| {
                    n.source
                        .value()
                        .and_then(|s| s.id.as_ref())
                        .is_some_and(|id| id == source)
                });
            if !found {
                missing.insert(source.clone());
            }
        }
    }
    (sources.len(), missing.len())
}

/// `captureClipboardSnapshot(graph, selectedNodes)` (snapshot.ts:52).
pub fn capture_snapshot(g: &Graph, selected: &[SceneNode]) -> R<ClipboardSnapshot> {
    fn capture(g: &Graph, node: &SceneNode) -> R<Tree> {
        let children = g
            .get_children(&node_id(node))
            .iter()
            .filter_map(|id| g.node(id))
            .map(|child| capture(g, child))
            .collect::<R<Vec<Tree>>>()?;
        Ok(Tree {
            node: node.clone(),
            children,
        })
    }
    fn visit(
        g: &Graph,
        tree: &Tree,
        selected: &[JsString],
        deps: &mut IndexMap<JsString, Tree>,
    ) -> R<()> {
        if let Some(Some(component)) = tree.node.component_id.value() {
            capture_component(g, component, selected, deps)?;
        }
        for child in &tree.children {
            visit(g, child, selected, deps)?;
        }
        Ok(())
    }
    fn capture_component(
        g: &Graph,
        id: &JsString,
        selected: &[JsString],
        deps: &mut IndexMap<JsString, Tree>,
    ) -> R<()> {
        if deps.contains_key(id) || selected.contains(id) {
            return Ok(());
        }
        let Some(component) = g.node(id) else {
            return Ok(());
        };
        if !matches!(kind(component), "COMPONENT" | "COMPONENT_SET") {
            return Ok(());
        }
        let carried = match truthy_parent(component).and_then(|p| g.node(p)) {
            Some(set) if kind(set) == "COMPONENT_SET" => set,
            _ => component,
        };
        let carried_id = node_id(carried);
        if deps.contains_key(&carried_id) || selected.contains(&carried_id) {
            return Ok(());
        }
        let tree = capture(g, carried)?;
        deps.insert(carried_id, tree.clone());
        visit(g, &tree, selected, deps)
    }
    let selected_ids: Vec<JsString> = selected.iter().map(node_id).collect();
    let mut copied_roots: Vec<&SceneNode> = Vec::new();
    for node in selected {
        if truthy_parent(node).is_some_and(|p| selected_ids.contains(p)) {
            continue;
        }
        let root = match truthy_parent(node).and_then(|p| g.node(p)) {
            Some(set) if kind(node) == "COMPONENT" && kind(set) == "COMPONENT_SET" => set,
            _ => node,
        };
        if !copied_roots.iter().any(|r| node_id(r) == node_id(root)) {
            copied_roots.push(root);
        }
    }
    let nodes = copied_roots
        .iter()
        .map(|node| capture(g, node))
        .collect::<R<Vec<Tree>>>()?;
    let mut deps: IndexMap<JsString, Tree> = IndexMap::new();
    for tree in &nodes {
        visit(g, tree, &selected_ids, &mut deps)?;
    }
    let parent_of = |node: &SceneNode| truthy_parent(node).and_then(|p| g.node(p));
    let transforms = copied_roots
        .iter()
        .map(|node| {
            let parent = parent_of(node).map(node_id);
            multiply(
                &g.parent_world_matrix_of(parent.as_ref()),
                &node_local_matrix(node),
            )
        })
        .collect();
    let sources = copied_roots
        .iter()
        .map(|node| match parent_of(node) {
            Some(parent) if kind(parent) != "CANVAS" && node_id(parent) != *g.root_id() => {
                Some((node_id(parent), g.axis_aligned_world_bounds(parent)))
            }
            _ => None,
        })
        .collect();
    fn ids_of(tree: &Tree, out: &mut Vec<JsString>) {
        out.push(node_id(&tree.node));
        for child in &tree.children {
            ids_of(child, out);
        }
    }
    let mut captured: Vec<JsString> = Vec::new();
    for tree in nodes.iter().chain(deps.values()) {
        ids_of(tree, &mut captured);
    }
    let mut images = Images::new();
    for id in &captured {
        let Some(node) = g.node(id) else { continue };
        let Some(fills) = node.fills.value() else {
            continue;
        };
        for fill in fills {
            let Some(hash) = fill.image_hash.value().filter(|hash| !hash.0.is_empty()) else {
                continue;
            };
            if !images.contains_key(hash)
                && let Some(bytes) = g.images.get(hash)
            {
                images.insert(hash.clone(), bytes.clone());
            }
        }
    }
    let mut style_ids: IndexSet<JsString> = IndexSet::new();
    for id in &captured {
        let Some(node) = g.node(id) else { continue };
        for field in STYLE_LINK_FIELDS {
            if let Some(Some(style_id)) = style_link_value(node, field)
                && !style_id.0.is_empty()
            {
                style_ids.insert(style_id);
            }
        }
        if let Some(runs) = node.style_runs.value() {
            for style_id in style_run_references(runs).styles {
                style_ids.insert(style_id);
            }
        }
    }
    let style_definitions: Vec<SceneNode> = g
        .nodes()
        .filter(|node| {
            node.source
                .value()
                .and_then(|source| source.id.as_ref())
                .is_some_and(|id| style_ids.contains(id))
        })
        .cloned()
        .collect();
    let variable_dependencies = capture_clipboard_variables(g, &captured);
    let resolved_bindings = captured
        .iter()
        .filter_map(|id| Some((id.clone(), resolved_clipboard_bindings(g, g.node(id)?)?)))
        .collect();
    Ok(ClipboardSnapshot {
        source_root_id: g.root_id().clone(),
        component_dependencies: deps.into_values().collect(),
        style_definitions,
        variable_dependencies,
        nodes,
        transforms,
        sources,
        applied_bound_paints: g.capture_applied_bound_paints(&captured),
        images,
        resolved_bindings,
    })
}

/// `collectSubtrees(graph, rootIds)` (history/subtree.ts:5).
pub(super) fn collect_subtrees(g: &Graph, roots: &[JsString]) -> Vec<SceneNode> {
    fn walk(g: &Graph, id: &JsString, out: &mut Vec<SceneNode>) {
        let Some(node) = g.node(id) else { return };
        out.push(node.clone());
        for child in child_ids(node) {
            walk(g, child, out);
        }
    }
    let mut out = Vec::new();
    for id in roots {
        walk(g, id, &mut out);
    }
    out
}

/// `recreateSnapshots(ctx, snapshots, pageId)` (clipboard/history.ts:15).
fn recreate_snapshots(g: &mut Graph, snapshots: &[SceneNode], page: &JsString) -> R<()> {
    for snapshot in snapshots {
        let mut props = to_patch(snapshot);
        props.drop_key("parentId");
        props.drop_key("childIds");
        g.create_node(kind(snapshot), &parent_or(snapshot, page), &props)?;
    }
    Ok(())
}

/// `deleteIds(ctx, ids)` (clipboard/history.ts:24).
fn delete_ids(g: &mut Graph, ids: &[JsString]) -> R<()> {
    for id in ids.iter().rev() {
        g.delete_node(id)?;
    }
    Ok(())
}

fn overlaps(a: &Bounds, b: &Bounds) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// `frameFitShift(box, frame, fromFrame)` (placement.ts:121).
fn frame_fit_shift(b: &Bounds, frame: &Bounds, from_frame: bool) -> (f64, f64) {
    let outside = |start: f64, size: f64, frame_start: f64, frame_size: f64| {
        let offset = start - frame_start;
        offset >= frame_size || (!from_frame && offset + size <= 0.0)
    };
    let out_x = outside(b.x, b.width, frame.x, frame.width);
    let out_y = outside(b.y, b.height, frame.y, frame.height);
    if !out_x && !out_y {
        return (0.0, 0.0);
    }
    let centred = (
        frame.x + (frame.width - b.width) / 2.0 - b.x,
        frame.y + (frame.height - b.height) / 2.0 - b.y,
    );
    if b.width <= frame.width && b.height <= frame.height {
        return (
            if out_x { centred.0 } else { 0.0 },
            if out_y { centred.1 } else { 0.0 },
        );
    }
    if from_frame {
        (frame.x - b.x, frame.y - b.y)
    } else {
        centred
    }
}

/// `translateOnCanvas(graph, nodeIds, dx, dy)` (placement.ts:98).
fn translate_on_canvas(g: &mut Graph, ids: &[JsString], dx: f64, dy: f64) -> R<()> {
    if dx == 0.0 && dy == 0.0 {
        return Ok(());
    }
    for id in ids {
        let Some(node) = g.node(id) else { continue };
        let parent = truthy_parent(node).cloned();
        let Some(to_parent) = invert(&g.parent_world_matrix_of(parent.as_ref())) else {
            continue;
        };
        let origin = map_point(&to_parent, 0.0, 0.0);
        let moved = map_point(&to_parent, dx, dy);
        let x = num(&node.x) + moved.0 - origin.0;
        let y = num(&node.y) + moved.1 - origin.1;
        g.update_node(
            id,
            NodePatch(vec![
                NodeField::X(Slot::Value(x)),
                NodeField::Y(Slot::Value(y)),
            ]),
        )?;
    }
    Ok(())
}

fn num(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn nodes_of<'g>(g: &'g Graph, ids: &[JsString]) -> Vec<&'g SceneNode> {
    ids.iter().filter_map(|id| g.node(id)).collect()
}

/// `canvasBounds(graph, nodes)` (placement.ts:93).
fn canvas_bounds(g: &Graph, ids: &[JsString]) -> Bounds {
    let root = g.root_id().clone();
    g.axis_aligned_bounds_in_parent(&nodes_of(g, ids), &root)
}

/// `centerNodesAtCanvasPoint(nodeIds, point)` (placement.ts:281).
fn center_at(g: &mut Graph, ids: &[JsString], x: f64, y: f64) -> R<()> {
    if nodes_of(g, ids).is_empty() {
        return Ok(());
    }
    let b = canvas_bounds(g, ids);
    translate_on_canvas(
        g,
        ids,
        x - (b.x + b.width / 2.0),
        y - (b.y + b.height / 2.0),
    )
}

/// `pastedComponentIds(graph, trees)` (paste/target.ts:61).
fn pasted_component_ids(g: &Graph, trees: &[&Tree]) -> Vec<JsString> {
    fn visit(tree: &Tree, copied: &mut IndexSet<JsString>, referenced: &mut IndexSet<JsString>) {
        copied.insert(node_id(&tree.node));
        if kind(&tree.node) == "INSTANCE"
            && let Some(Some(component)) = tree.node.component_id.value()
            && !component.0.is_empty()
        {
            referenced.insert(component.clone());
        }
        for child in &tree.children {
            visit(child, copied, referenced);
        }
    }
    let mut copied = IndexSet::new();
    let mut referenced = IndexSet::new();
    for tree in trees {
        visit(tree, &mut copied, &mut referenced);
    }
    referenced
        .into_iter()
        .filter(|id| !copied.contains(id) && g.node(id).is_some_and(|n| kind(n) == "COMPONENT"))
        .collect()
}

/// `acceptingParent(ctx, parentId)` (slots/index.ts:43).
pub(super) fn accepting_parent(g: &Graph, parent: &JsString) -> JsString {
    let mut id = parent.clone();
    loop {
        if let Some(node) = g.node(&id)
            && kind(node) == "SLICE"
            && let Some(p) = truthy_parent(node)
        {
            id = p.clone();
            continue;
        }
        let SlotScope::Locked { owner } = g.slot_scope(&id) else {
            return id;
        };
        match g.node(&owner).and_then(truthy_parent) {
            Some(p) => id = p.clone(),
            None => return id,
        }
    }
}

impl Editor {
    /// `resolvePasteTarget(ctx)` (paste/target.ts:11).
    pub(super) fn resolve_paste_target(&self, g: &Graph) -> JsString {
        let page = &self.state.current_page_id;
        let candidate = if let Some(entered) = &self.state.entered_container_id {
            entered.clone()
        } else if self.state.selected_ids.len() != 1 {
            page.clone()
        } else {
            match g.node(&self.state.selected_ids[0]) {
                None => page.clone(),
                Some(node) if accepts_content(node) => node_id(node),
                Some(node) => parent_or(node, page),
            }
        };
        accepting_parent(g, &candidate)
    }

    /// `sourcePasteTarget(ctx, sourceIds)` (paste/target.ts:30).
    fn source_paste_target(&self, g: &Graph, sources: &[Option<JsString>]) -> Option<JsString> {
        let (Some(Some(id)), rest) = (sources.first(), sources.get(1..).unwrap_or(&[])) else {
            return None;
        };
        if id.0.is_empty() || rest.iter().any(|other| other.as_ref() != Some(id)) {
            return None;
        }
        if !self.state.selected_ids.is_empty() || self.state.entered_container_id.is_some() {
            return None;
        }
        if g.node(id).is_none() || g.page_of(id).as_ref() != Some(&self.state.current_page_id) {
            return None;
        }
        (accepting_parent(g, id) == *id).then(|| id.clone())
    }

    /// `pastePairdrawNodes` (clipboard.ts:353) for a clipboard payload: the nodes and images it
    /// carries, placed with the transforms `clipboardPlacement` read on this graph, and no
    /// dependencies or applied bound paints.
    #[expect(
        clippy::too_many_arguments,
        reason = "the paste's parts, as pastePairdrawNodes takes them"
    )]
    pub(super) fn paste_raw_clipboard(
        &mut self,
        g: &mut Graph,
        nodes: &[Tree],
        images: &[(JsString, Vec<u8>)],
        transforms: &[Mat3],
        sources: &[Option<Source>],
        cursor: Option<(f64, f64)>,
        options: PasteOptions,
    ) -> R<Vec<JsString>> {
        for (hash, bytes) in images {
            g.images.insert(hash.clone(), bytes.clone());
        }
        let snapshot = ClipboardSnapshot {
            source_root_id: g.root_id().clone(),
            component_dependencies: Vec::new(),
            style_definitions: Vec::new(),
            variable_dependencies: ClipboardVariables::default(),
            nodes: nodes.to_vec(),
            transforms: transforms.to_vec(),
            sources: sources.to_vec(),
            applied_bound_paints: AppliedBoundPaints::default(),
            images: images.iter().cloned().collect(),
            resolved_bindings: IndexMap::new(),
        };
        let import = DependencyImport::default();
        self.paste_pairdraw_nodes(g, &snapshot, &[], &import, cursor, options)
    }

    /// `pasteSnapshot(snapshot, cursorPos, options)` (clipboard.ts:210), up to the font load it
    /// starts after its undo step. `choice` is `options.dependencies`: how a copy from another
    /// document brings its variables and styles.
    pub fn paste_snapshot(
        &mut self,
        g: &mut Graph,
        snapshot: &ClipboardSnapshot,
        cursor: Option<(f64, f64)>,
        options: PasteOptions,
        choice: Option<&ClipboardImportChoice>,
    ) -> R<()> {
        let own = snapshot.source_root_id == *g.root_id();
        let created = self.run_batch(g, &JsString::from("Paste"), |e, g| {
            let imported = e.import_clipboard_dependencies_with_undo(g, snapshot, choice)?;
            for (hash, bytes) in &snapshot.images {
                if !g.images.contains_key(hash) {
                    g.images.insert(hash.clone(), bytes.clone());
                }
            }
            let ready = ClipboardSnapshot {
                source_root_id: snapshot.source_root_id.clone(),
                component_dependencies: Vec::new(),
                style_definitions: Vec::new(),
                variable_dependencies: ClipboardVariables::default(),
                nodes: imported.nodes,
                transforms: snapshot.transforms.clone(),
                sources: snapshot.sources.clone(),
                // Records from another document name its variables and modes, not the pasted ones.
                applied_bound_paints: if own {
                    snapshot.applied_bound_paints.clone()
                } else {
                    AppliedBoundPaints::default()
                },
                images: Images::new(),
                resolved_bindings: IndexMap::new(),
            };
            e.paste_pairdraw_nodes(
                g,
                &ready,
                &imported.component_dependencies,
                &imported.paste,
                cursor,
                options,
            )
        })?;
        let (total, missing) = pattern_source_report(g, &created);
        if missing > 0 {
            self.emit_e3(
                "clipboard:pattern-sources-missing",
                &[format!(r#"{{"total":{total},"missing":{missing}}}"#)],
            );
        }
        Ok(())
    }

    fn create_node_tree(
        g: &mut Graph,
        source: &Tree,
        parent: &JsString,
        origin: Option<&JsString>,
        copied: &mut IndexMap<JsString, JsString>,
        pasted: &mut Vec<JsString>,
    ) -> R<JsString> {
        let source_id = node_id(&source.node);
        if let Some(existing) = copied.get(&source_id)
            && g.node(existing).is_some()
        {
            return Ok(existing.clone());
        }
        let mut props = to_patch(&source.node);
        props.drop_key("id");
        props.drop_key("parentId");
        props.drop_key("childIds");
        if let Some(document) = origin {
            props.put(with_clipboard_origin(&source.node, document)?);
        }
        let id = g.create_node(kind(&source.node), parent, &props)?;
        copied.insert(source_id, id.clone());
        pasted.push(id.clone());
        for child in &source.children {
            Self::create_node_tree(g, child, &id, origin, copied, pasted)?;
        }
        Ok(id)
    }

    /// `pastePairdrawNodes(...)` (clipboard.ts:353).
    fn paste_pairdraw_nodes(
        &mut self,
        g: &mut Graph,
        snapshot: &ClipboardSnapshot,
        deps: &[Tree],
        import: &DependencyImport,
        cursor: Option<(f64, f64)>,
        options: PasteOptions,
    ) -> R<Vec<JsString>> {
        let prev_selection = self.state.selected_ids.clone();
        let replacement_targets = if options.replace_selection {
            self.selected_replacement_targets(g)
        } else {
            Vec::new()
        };
        let instance_targets = if options.replace_in_instance {
            self.replaceable_instance_layers(g, &prev_selection)
        } else {
            Vec::new()
        };
        let replaced_parent = replacement_targets
            .first()
            .and_then(|id| g.node(id))
            .and_then(|n| n.parent_id.value().cloned().flatten());
        let mut created: Vec<JsString> = Vec::new();
        let mut copied: IndexMap<JsString, JsString> = import
            .component_matches
            .iter()
            .filter(|(_, existing)| g.node(existing).is_some())
            .map(|(source, existing)| (source.clone(), existing.clone()))
            .collect();
        let mut pasted: Vec<JsString> = Vec::new();
        let source_ids: Vec<Option<JsString>> = snapshot
            .sources
            .iter()
            .map(|s| s.as_ref().map(|(id, _)| id.clone()))
            .collect();
        let returning_to =
            if replaced_parent.as_ref().is_some_and(|p| !p.0.is_empty()) || cursor.is_some() {
                None
            } else {
                self.source_paste_target(g, &source_ids)
            };
        let requested = replaced_parent
            .or_else(|| returning_to.clone())
            .unwrap_or_else(|| self.resolve_paste_target(g));
        let trees: Vec<&Tree> = snapshot.nodes.iter().chain(deps).collect();
        let target = g.cycle_safe_parent(&requested, &pasted_component_ids(g, &trees));
        if !self.prepare_slot_edits(g, std::slice::from_ref(&target))? {
            return Ok(created);
        }
        let page = self.state.current_page_id.clone();
        let mut dependency_roots: Vec<JsString> = Vec::new();
        for dep in deps {
            if copied.contains_key(&node_id(&dep.node)) {
                continue;
            }
            let root = Self::create_node_tree(
                g,
                dep,
                &page,
                import.clipboard_origin.as_ref(),
                &mut copied,
                &mut pasted,
            )?;
            dependency_roots.push(root);
        }
        for node in &snapshot.nodes {
            created.push(Self::create_node_tree(
                g,
                node,
                &target,
                None,
                &mut copied,
                &mut pasted,
            )?);
        }
        for id in &pasted {
            let Some(node) = g.node(id) else { continue };
            let component = match node.component_id.value() {
                Some(Some(c)) if !c.0.is_empty() => copied.get(c).cloned(),
                _ => None,
            };
            let owned = node
                .instance_overrides
                .value()
                .cloned()
                .unwrap_or(InstanceOverrideState {
                    descendants: Vec::new(),
                    self_: Vec::new(),
                });
            let overrides = InstanceOverrideState {
                self_: owned.self_,
                descendants: owned
                    .descendants
                    .into_iter()
                    .map(|(target, fields)| {
                        (copied.get(&target).cloned().unwrap_or(target), fields)
                    })
                    .collect(),
            };
            let component_id = match component {
                Some(c) => Slot::Value(Some(c)),
                None => crate::slot(&node.component_id),
            };
            g.update_node(
                id,
                NodePatch(vec![
                    NodeField::Componentid(component_id),
                    NodeField::Instanceoverrides(Slot::Value(overrides)),
                ]),
            )?;
        }
        let copies: Vec<(JsString, JsString)> =
            copied.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        g.keep_pasted_bound_paints(&copies, &snapshot.applied_bound_paints)?;
        // Variables of this document can give the layers other values than the copied ones.
        if import.resolve_bindings {
            let subtrees = dependency_roots.iter().chain(&created).cloned().collect();
            let affected = self.reconcile_variable_layouts(g, &Scope::Subtrees(subtrees))?;
            crate::e6::load_bound_fonts(g, &affected)?;
        }
        if !dependency_roots.is_empty() {
            let step = Rc::new(CreatedStep {
                snapshots: collect_subtrees(g, &dependency_roots),
                roots: dependency_roots,
                paste: None,
                transfer: None,
            });
            self.push_created(g, "Import component dependencies", step);
        }
        if created.is_empty() {
            return Ok(created);
        }
        self.keep_canvas_transforms(g, &created, &snapshot.transforms)?;
        if !replacement_targets.is_empty() {
            self.replace_targets_with_created(g, &created, &replacement_targets, prev_selection)?;
            return Ok(created);
        }
        if let Some((x, y)) = cursor {
            center_at(g, &created, x, y)?;
        } else if returning_to.as_ref() == Some(&target) {
            self.place_returned(g, &created)?;
        } else {
            self.place_pasted(g, &created, &snapshot.sources, &target, &requested)?;
        }
        crate::layout::compute_all_layouts(&mut self.layout, g, Some(&page))?;
        self.set_selected_ids(created.clone());
        let step = Rc::new(CreatedStep {
            snapshots: collect_subtrees(g, &created),
            roots: created.clone(),
            paste: Some((page, prev_selection)),
            transfer: None,
        });
        self.push_created(g, "Paste", step);
        self.replace_instance_layers_with(g, &instance_targets, &created)?;
        Ok(created)
    }

    /// `selectedReplacementTargets(ctx)` (replace.ts:24).
    pub(super) fn selected_replacement_targets(&self, g: &Graph) -> Vec<JsString> {
        let selected: Vec<JsString> = self
            .state
            .selected_ids
            .iter()
            .filter(|id| {
                g.node(id).is_some_and(|n| {
                    n.locked.value() != Some(&true) && crate::assert_node_editable(g, id).is_ok()
                })
            })
            .cloned()
            .collect();
        selected
            .iter()
            .filter(|id| {
                g.node(id)
                    .and_then(truthy_parent)
                    .is_none_or(|p| !selected.contains(p))
            })
            .cloned()
            .collect()
    }

    /// `replaceTargetsWithCreated(ctx, created, targets, prevSelection)` (replace.ts:96).
    pub(super) fn replace_targets_with_created(
        &mut self,
        g: &mut Graph,
        created: &[JsString],
        targets: &[JsString],
        prev_selection: Vec<JsString>,
    ) -> R<()> {
        self.replace_targets_with_created_with(g, created, targets, prev_selection, None)
    }

    /// `replaceTargetsWithCreated` with a paste's transfer operation (`replace.ts:96`).
    pub(super) fn replace_targets_with_created_with(
        &mut self,
        g: &mut Graph,
        created: &[JsString],
        targets: &[JsString],
        prev_selection: Vec<JsString>,
        transfer: Option<Rc<TransferStep>>,
    ) -> R<()> {
        if created.is_empty() || targets.is_empty() {
            return Ok(());
        }
        let page = self.state.current_page_id.clone();
        let deleted: Vec<DeletedEntry> = targets
            .iter()
            .map(|id| {
                let parent_id = g
                    .node(id)
                    .map_or_else(|| page.clone(), |n| parent_or(n, &page));
                let index = g
                    .node(&parent_id)
                    .map_or(-1.0, |p| crate::index_of(child_ids(p), id));
                DeletedEntry {
                    id: id.clone(),
                    parent_id,
                    index,
                    subtree: snapshot_subtree(g, id),
                }
            })
            .collect();
        let root = g.root_id().clone();
        let from = g.axis_aligned_bounds_in_parent(&nodes_of(g, created), &root);
        let to = g.axis_aligned_bounds_in_parent(&nodes_of(g, targets), &root);
        translate_on_canvas(g, created, to.x - from.x, to.y - from.y)?;
        reorder_created(g, created, &deleted)?;
        for entry in &deleted {
            g.delete_node(&entry.id)?;
        }
        crate::layout::compute_all_layouts(&mut self.layout, g, Some(&page))?;
        self.set_selected_ids(created.to_vec());
        if let Some(transfer) = &transfer {
            transfer.capture(g)?;
        }
        let step = Rc::new(ReplaceStep {
            snapshots: collect_subtrees(g, created),
            created: created.to_vec(),
            deleted,
            page,
            prev_selection,
            transfer,
        });
        self.push(
            g,
            &JsString::from("Paste to replace"),
            Program::Run(Act::E3(E3Act::Replace(step.clone(), true))),
            Program::Run(Act::E3(E3Act::Replace(step, false))),
        );
        Ok(())
    }

    pub(crate) fn run_replace_act(
        &mut self,
        g: &mut Graph,
        step: &ReplaceStep,
        redo: bool,
    ) -> R<()> {
        if redo {
            g.with_buffered_events(|g| {
                match &step.transfer {
                    Some(transfer) => transfer.redo(g)?,
                    None => recreate_snapshots(g, &step.snapshots, &step.page)?,
                }
                for entry in &step.deleted {
                    g.delete_node(&entry.id)?;
                }
                reorder_created(g, &step.created, &step.deleted)
            })?;
        } else {
            match &step.transfer {
                Some(transfer) => transfer.undo(g)?,
                None => delete_ids(g, &step.created)?,
            }
            restore_deleted_entries(g, &step.deleted)?;
        }
        crate::layout::compute_all_layouts(&mut self.layout, g, Some(&step.page))?;
        self.set_selected_ids(if redo {
            step.created.clone()
        } else {
            step.prev_selection.clone()
        });
        Ok(())
    }

    pub(super) fn push_created(&mut self, g: &mut Graph, label: &str, step: Rc<CreatedStep>) {
        self.push(
            g,
            &JsString::from(label),
            Program::Run(Act::E3(E3Act::Created(step.clone(), true))),
            Program::Run(Act::E3(E3Act::Created(step, false))),
        );
    }

    pub(crate) fn run_created_act(
        &mut self,
        g: &mut Graph,
        step: &CreatedStep,
        redo: bool,
    ) -> R<()> {
        match (&step.paste, redo) {
            (None, true) => {
                let page = self.state.current_page_id.clone();
                recreate_snapshots(g, &step.snapshots, &page)
            }
            (None, false) => delete_ids(g, &step.roots),
            (Some((page, prev)), redo) => {
                if let Some(transfer) = &step.transfer {
                    if redo {
                        transfer.redo(g)?;
                    } else {
                        transfer.undo(g)?;
                    }
                } else if redo {
                    recreate_snapshots(g, &step.snapshots, page)?;
                } else {
                    delete_ids(g, &step.roots)?;
                }
                crate::layout::compute_all_layouts(&mut self.layout, g, Some(page))?;
                self.set_selected_ids(if redo {
                    step.roots.clone()
                } else {
                    prev.clone()
                });
                Ok(())
            }
        }
    }

    /// `viewportRect()` (placement.ts:141).
    fn viewport_rect(&self) -> Option<Bounds> {
        let (width, height) = self.viewport_size;
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let p = self.view.place;
        Some(Bounds {
            x: -p.pan_x / p.zoom,
            y: -p.pan_y / p.zoom,
            width: width / p.zoom,
            height: height / p.zoom,
        })
    }

    /// `keepCanvasTransforms(nodeIds, transforms)` (placement.ts:199).
    pub(super) fn keep_canvas_transforms(
        &self,
        g: &mut Graph,
        ids: &[JsString],
        transforms: &[Mat3],
    ) -> R<()> {
        for (index, world) in transforms.iter().enumerate() {
            let Some(id) = ids.get(index) else { continue };
            let Some(node) = g.node(id) else { continue };
            let parent = truthy_parent(node).cloned();
            let parent_world = g.parent_world_matrix_of(parent.as_ref());
            if let Some(local) = local_transform_from_world(node, world, &parent_world) {
                g.update_node(
                    id,
                    NodePatch(vec![
                        NodeField::Rotation(Slot::Value(local.rotation)),
                        NodeField::Flipx(Slot::Value(local.flip_x)),
                        NodeField::Flipy(Slot::Value(local.flip_y)),
                        NodeField::X(Slot::Value(local.x)),
                        NodeField::Y(Slot::Value(local.y)),
                    ]),
                )?;
            }
        }
        Ok(())
    }

    /// `placePasted(nodeIds, placement, targetId, requestedId)` (placement.ts:219).
    fn place_pasted(
        &self,
        g: &mut Graph,
        ids: &[JsString],
        sources: &[Option<Source>],
        target: &JsString,
        requested: &JsString,
    ) -> R<()> {
        if requested != target {
            let Some(over) = g.node(requested) else {
                return Ok(());
            };
            let (w, h) = (num(&over.width), num(&over.height));
            let (x, y) = map_point(&g.world_matrix_of(over), w / 2.0, h / 2.0);
            return center_at(g, ids, x, y);
        }
        if nodes_of(g, ids).is_empty() {
            return Ok(());
        }
        let frame = g
            .node(target)
            .filter(|t| kind(t) != "CANVAS")
            .map(|t| g.axis_aligned_world_bounds(t));
        if let Some(frame) = frame {
            let mut groups: IndexMap<JsString, Vec<(JsString, Option<&Source>)>> = IndexMap::new();
            for (index, id) in ids.iter().enumerate() {
                let source = sources.get(index).and_then(Option::as_ref);
                let key = source.map(|(s, _)| s.clone()).unwrap_or_default();
                groups.entry(key).or_default().push((id.clone(), source));
            }
            for group in groups.values() {
                let group_ids: Vec<JsString> = group.iter().map(|(id, _)| id.clone()).collect();
                let source = group.first().and_then(|(_, s)| *s);
                if let Some((_, b)) = source {
                    translate_on_canvas(g, &group_ids, frame.x - b.x, frame.y - b.y)?;
                }
                let shift =
                    frame_fit_shift(&canvas_bounds(g, &group_ids), &frame, source.is_some());
                translate_on_canvas(g, &group_ids, shift.0, shift.1)?;
            }
        }
        let Some(view) = self.viewport_rect() else {
            return Ok(());
        };
        let b = canvas_bounds(g, ids);
        if !overlaps(&b, &view) {
            translate_on_canvas(
                g,
                ids,
                view.x + (view.width - b.width) / 2.0 - b.x,
                view.y + (view.height - b.height) / 2.0 - b.y,
            )?;
        }
        Ok(())
    }

    /// `placeReturned(nodeIds)` (placement.ts:268).
    fn place_returned(&self, g: &mut Graph, ids: &[JsString]) -> R<()> {
        let Some(view) = self.viewport_rect() else {
            return Ok(());
        };
        if overlaps(&canvas_bounds(g, ids), &view) {
            return Ok(());
        }
        for id in ids {
            g.reparent_node(id, &self.state.current_page_id)?;
        }
        center_at(
            g,
            ids,
            view.x + view.width / 2.0,
            view.y + view.height / 2.0,
        )
    }
}

impl Editor {
    /// The next `crypto.randomUUID()` of this script, as the E3 driver's counted stub mints it;
    /// the transfer plan's namespace for pasted layers.
    pub(crate) fn next_uuid(&mut self) -> String {
        self.e3.uuid += 1;
        scene_graph::scene::uuid::random_uuid()
            .unwrap_or_else(|| format!("00000000-0000-4000-8000-{:012}", self.e3.uuid))
    }

    /// `pasteStyledDocument(styled, cursorPos, options)` (`clipboard/styled.ts`): the styled DOM's
    /// layers as one undoable paste, placed as a paste from another app is.
    pub(crate) fn paste_styled_document(
        &mut self,
        g: &mut Graph,
        styled: &dom_css_import::DesignDocument,
        name: Option<&str>,
        cursor: Option<(f64, f64)>,
    ) -> R<Vec<JsString>> {
        let ids: scene_graph::scene::IdGen = Rc::new(std::cell::RefCell::new(|_: &Graph| {
            pen::read::ids::generate_id()
        }));
        let mut source = core_html_import::design_document_to_scene_graph(
            styled,
            &core_html_import::Options::default(),
            ids,
        )?;
        // `sceneGraphFromStyledHTML` lays the source out before the paste copies it.
        let pages = source.get_pages(false);
        crate::e9::layout_authored_nodes(&mut source, &pages)?;
        let page = pages.into_iter().next();
        let roots: Vec<JsString> = page
            .as_ref()
            .and_then(|page| source.node(page))
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default();
        if roots.is_empty() {
            return Ok(Vec::new());
        }
        if let (Some(name), [only]) = (name, roots.as_slice()) {
            source.update_node(
                only,
                NodePatch(vec![NodeField::Name(Slot::Value(JsString::from(name)))]),
            )?;
        }
        self.place_pasted_layers(g, &source, &roots, "Paste", cursor)
    }

    /// `placePastedLayers(ctx, deps, source, label, cursorPos)` (`paste/run.ts`): the source
    /// graph's roots as one undoable paste, laid out, placed, selected and reported.
    fn place_pasted_layers(
        &mut self,
        g: &mut Graph,
        source: &Graph,
        roots: &[JsString],
        label: &str,
        cursor: Option<(f64, f64)>,
    ) -> R<Vec<JsString>> {
        let previous = self.state.selected_ids.clone();
        let page = self.state.current_page_id.clone();
        let label_js = JsString::from(label);
        let parent = self.resolve_paste_target(g);
        self.run_batch(g, &label_js, |e, g| {
            if !e.prepare_slot_edits(g, std::slice::from_ref(&parent))? {
                return Ok(Vec::new());
            }
            let namespace = e.next_uuid();
            let plan = scene_graph::scene::transfer::prepare_graph_transfer(
                &scene_graph::scene::transfer::GraphTransferInput {
                    source,
                    root_ids: roots,
                    dependency_page_ids: &[],
                    target: g,
                    parent_id: &parent,
                    namespace: &namespace,
                },
            )?;
            scene_graph::scene::transfer::apply_graph_transfer(g, &plan)?;
            let ids = plan.root_ids.clone();
            crate::e9::layout_authored_nodes(g, &ids)?;
            e.place_foreign_paste(g, &ids, &parent, cursor)?;
            crate::layout::compute_all_layouts(&mut e.layout, g, Some(&page))?;
            e.set_selected_ids(ids.clone());
            let transfer = Rc::new(TransferStep {
                plan: plan.clone(),
                captured: std::cell::RefCell::new(None),
            });
            transfer.capture(g)?;
            let step = Rc::new(CreatedStep {
                snapshots: collect_subtrees(g, &ids),
                roots: ids.clone(),
                paste: Some((page.clone(), previous.clone())),
                transfer: Some(transfer),
            });
            e.push_created(g, label, step);
            Ok(ids)
        })
    }

    /// `placeForeignPaste(nodeIds, parentId, cursor)` (`placement.ts:168`).
    pub(super) fn place_foreign_paste(
        &self,
        g: &mut Graph,
        ids: &[JsString],
        parent: &JsString,
        cursor: Option<(f64, f64)>,
    ) -> R<()> {
        if let Some((x, y)) = cursor {
            return center_at(g, ids, x, y);
        }
        if let Some(view) = self.viewport_rect() {
            center_at(
                g,
                ids,
                view.x + view.width / 2.0,
                view.y + view.height / 2.0,
            )?;
        }
        // `fitInside`: centres each axis of the layers that does not fit inside their frame.
        let Some(frame) = g.node(parent) else {
            return Ok(());
        };
        if kind(frame) == "CANVAS" {
            return Ok(());
        }
        let items: Vec<&SceneNode> = g.node(parent).into_iter().collect();
        let _ = items;
        let nodes: Vec<&SceneNode> = ids.iter().filter_map(|id| g.node(id)).collect();
        if nodes.is_empty() {
            return Ok(());
        }
        let (frame_width, frame_height) = (num(&frame.width), num(&frame.height));
        let boxed = node_bounds(&nodes);
        let fits_x = boxed.x >= 0.0 && boxed.x + boxed.width <= frame_width;
        let fits_y = boxed.y >= 0.0 && boxed.y + boxed.height <= frame_height;
        let dx = if fits_x {
            0.0
        } else {
            (frame_width - boxed.width) / 2.0 - boxed.x
        };
        let dy = if fits_y {
            0.0
        } else {
            (frame_height - boxed.height) / 2.0 - boxed.y
        };
        if dx == 0.0 && dy == 0.0 {
            return Ok(());
        }
        for id in ids {
            if let Some(node) = g.node(id) {
                let (x, y) = (num(&node.x) + dx, num(&node.y) + dy);
                g.update_node(
                    id,
                    NodePatch(vec![
                        NodeField::X(Slot::Value(x)),
                        NodeField::Y(Slot::Value(y)),
                    ]),
                )?;
            }
        }
        Ok(())
    }

    /// `pastePlainText(text, cx, cy)` (`clipboard.ts:322`) up to its font load: the part before
    /// the first await. The layout, placement, selection and undo step run after it, past a
    /// script's end, so a script sees the text layer created on its target.
    pub(crate) fn paste_plain_text(
        &mut self,
        g: &mut Graph,
        text: &str,
        cx: Option<f64>,
        cy: Option<f64>,
    ) -> R<Vec<JsString>> {
        let content = text.replace("\r\n", "\n").replace('\r', "\n");
        let name = text_layer_name(&content);
        if name.0.is_empty() {
            return Ok(Vec::new());
        }
        let _ = (cx, cy);
        let parent = self.resolve_paste_target(g);
        if !self.prepare_slot_edits(g, std::slice::from_ref(&parent))? {
            return Ok(Vec::new());
        }
        let id = g.create_node(
            "TEXT",
            &parent,
            &NodePatch(vec![
                NodeField::Name(Slot::Value(name)),
                NodeField::Text(Slot::Value(JsString::from(content.as_str()))),
                NodeField::Textautoresize(Slot::Value(
                    scene_graph::types::TextAutoResize::WidthAndHeight,
                )),
                NodeField::X(Slot::Value(0.0)),
                NodeField::Y(Slot::Value(0.0)),
                NodeField::Fills(Slot::Value(vec![core_html_import::style::solid_fill(
                    core_html_import::style::BLACK,
                )])),
            ]),
        )?;
        Ok(vec![id])
    }
}

/// The name Figma gives pasted text: its first line, at most 64 characters.
fn text_layer_name(text: &str) -> JsString {
    let first = text.split('\n').next().unwrap_or("");
    let mut name = JsString::from(first.trim_matches(js_value::ops::is_js_space));
    if name.0.len() > 64 {
        name.0.truncate(63);
        name.0.push(0x2026);
    }
    name
}

/// `computeBounds(items)` of nodes: the smallest box holding their own boxes.
fn node_bounds(nodes: &[&SceneNode]) -> Bounds {
    let mut x = f64::INFINITY;
    let mut y = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    let mut bottom = f64::NEG_INFINITY;
    for node in nodes {
        x = x.min(num(&node.x));
        y = y.min(num(&node.y));
        right = right.max(num(&node.x) + num(&node.width));
        bottom = bottom.max(num(&node.y) + num(&node.height));
    }
    Bounds {
        x,
        y,
        width: right - x,
        height: bottom - y,
    }
}

/// A schema error as the TS driver spells it.
fn styled_expected(path: &str, what: &str) -> String {
    format!("InvalidOp: {path}: expected {what}")
}

/// A JS object of strings (`attrs`, `inlineStyle`, `computedStyle`).
fn style_map(value: &js_json::Json, path: &str) -> R<dom_css_import::StyleMap> {
    let js_json::Json::Obj(entries) = value else {
        return Err(styled_expected(path, "object"));
    };
    let mut map = dom_css_import::StyleMap::new();
    for (key, value) in entries {
        let key_text = String::from_utf16_lossy(key);
        let js_json::Json::Str(units) = value else {
            return Err(styled_expected(&format!("{path}.{key_text}"), "string"));
        };
        map.insert(key_text, String::from_utf16_lossy(units));
    }
    Ok(map)
}

fn optional_style(
    value: Option<&js_json::Json>,
    path: &str,
) -> R<Option<dom_css_import::StyleMap>> {
    match value {
        None | Some(js_json::Json::Null) => Ok(None),
        Some(value) => style_map(value, path).map(Some),
    }
}

/// A `DesignNode` as the driver's typed `styled` argument holds it.
fn design_node(value: &js_json::Json, path: &str) -> R<dom_css_import::DesignNode> {
    let kind = match value.get("type") {
        Some(js_json::Json::Str(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    };
    match kind.as_deref() {
        Some("text") => {
            let Some(js_json::Json::Str(text)) = value.get("text") else {
                return Err(styled_expected(&format!("{path}.text"), "string"));
            };
            Ok(dom_css_import::DesignNode::Text(String::from_utf16_lossy(
                text,
            )))
        }
        Some("element") => {
            let Some(js_json::Json::Str(tag)) = value.get("tagName") else {
                return Err(styled_expected(&format!("{path}.tagName"), "string"));
            };
            let Some(attrs_value) = value.get("attrs") else {
                return Err(styled_expected(&format!("{path}.attrs"), "object"));
            };
            let attrs = style_map(attrs_value, &format!("{path}.attrs"))?;
            let Some(js_json::Json::Arr(children)) = value.get("children") else {
                return Err(styled_expected(&format!("{path}.children"), "array"));
            };
            let children = children
                .iter()
                .enumerate()
                .map(|(index, child)| design_node(child, &format!("{path}.children[{index}]")))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(dom_css_import::DesignNode::Element(Box::new(
                dom_css_import::DesignElement {
                    tag_name: String::from_utf16_lossy(tag),
                    attrs,
                    children,
                    inline_style: optional_style(
                        value.get("inlineStyle"),
                        &format!("{path}.inlineStyle"),
                    )?,
                    computed_style: optional_style(
                        value.get("computedStyle"),
                        &format!("{path}.computedStyle"),
                    )?,
                },
            )))
        }
        _ => Err(styled_expected(
            &format!("{path}.type"),
            "\"text\" or \"element\"",
        )),
    }
}

/// The styled DOM a `pasteStyledHTML` script holds: `sceneGraphFromStyledHTML`'s input, checked
/// against the `DesignDocument` shape the TS driver checks.
pub(crate) fn design_document(value: &js_json::Json) -> R<dom_css_import::DesignDocument> {
    let Some(js_json::Json::Arr(children)) = value.get("children") else {
        return Err(styled_expected("styled.children", "array"));
    };
    Ok(dom_css_import::DesignDocument {
        children: children
            .iter()
            .enumerate()
            .map(|(index, child)| design_node(child, &format!("styled.children[{index}]")))
            .collect::<Result<Vec<_>, _>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::text_layer_name;

    /// Names TS `pastePlainText` gives (`packages/core/src/editor/clipboard.ts`, `textLayerName`).
    #[test]
    fn pasted_text_is_named_as_in_the_original() {
        let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        assert_eq!(text_layer_name("\u{feff}Hi\u{feff}\nyou").0, units("Hi"));
        assert_eq!(text_layer_name("\u{feff}").0, units(""));
        assert_eq!(text_layer_name("\u{85}Hi").0, units("\u{85}Hi"));
    }

    /// The cut falls inside an emoji: its first half stays, as `slice(0, 63)` leaves it.
    #[test]
    fn a_long_pasted_name_is_cut_by_utf16_unit() {
        let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        let mut cut = units(&"x".repeat(62));
        cut.extend([0xd83d, 0x2026]);
        assert_eq!(
            text_layer_name(&format!("{}\u{1f600}yz", "x".repeat(62))).0,
            cut
        );
    }
}
