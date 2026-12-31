//! The Core engine's editor on the Rust graph (`MAP.md` row 2.1, slice E1a): the editor state a
//! headless `createEditor` keeps, selection (`editor/selection.ts`), the structure commands that
//! need no layout engine, path operations or text shaping (`editor/structure.ts` and
//! `editor/structure/*`), and undo and redo (`editor/undo.ts`, `editor/bridges/undo.ts`).
//!
//! As in the scene graph (ADR-028), the editor never runs a closure: each undo step is a
//! [`Program`] of [`Act`]s, which [`Editor::run_act`] performs on the graph. Selection changes are
//! kept as `selection:changed` events the caller drains; `history:changed` is the undo manager's
//! change count.
//!
//! Slice E1b adds the rest of E1 that needs no layout engine, path operations, text shaping or
//! CanvasKit: the editor's view state, render requests, tools and profiles, read-only, document
//! settings ([`view`]), canvas views ([`views`]), tree navigation and selecting at a point
//! (`selection`), masks, visibility and moves to another page (`layers`), and the parity driver's
//! operations ([`driver`]), which later slices chain.
//!
//! Slice E2 adds auto layout on the ported Yoga fork ([`layout`]) and arrow-key nudges.
//!
//! Slice E4 adds components, instances, variants, variations, statuses and play ([`e4`]).
//!
//! Not ported yet (each refused with an `Unported` error where TS would go on): a boolean
//! operation or flatten of text, which needs the font manager's loaded faces, and laying path text
//! out along its path, which needs glyph outlines (milestone 3).

#![forbid(unsafe_code)]

pub mod canvas_input;
mod color_space;
pub mod driver;
pub mod e10;
pub use e10::icons;
pub mod e11;
pub mod e3;
pub mod e4;
pub mod e5;
pub mod e6;
pub mod e7;
pub mod e8;
pub mod e9;
pub mod edit_scope;
pub mod error;
pub mod follow;
pub mod layer_type;
mod layers;
pub mod layout;
pub mod libraries;
pub mod panel;
pub mod paths;
mod rename;
mod selection;
mod structure;
mod text;
pub mod view;
mod views;

use std::collections::HashMap;
use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::undo::{Program, UndoEntry, UndoManager};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, SceneNode};

pub use layer_type::{LayerType, LayerTypeOptions, layer_type_options};
pub use structure::ContainerType;
/// The z-order commands.
pub mod structure_ops {
    pub use crate::structure::ZOrder;
}

pub type R<T> = Result<T, String>;

/// One thing an undo step does; a step's program composes them (`Program::Seq`).
#[derive(Clone, Debug)]
pub enum Act {
    /// `ctx.setSelectedIds(new Set(ids))`.
    Select(Vec<JsString>),
    /// `graph.updateNode(id, patch)`.
    Update(JsString, NodePatch),
    /// `applyChildOrder(parentId, childIds)` (reorder.ts:101).
    ChildOrder(JsString, Vec<JsString>),
    /// The redo of a wrap (container-wrap.ts:132).
    Wrap(Rc<structure::Wrap>),
    /// The undo of a wrap (container-wrap.ts:141).
    Unwrap(Rc<structure::Wrap>),
    /// The redo of an ungroup (ungroup.ts:38).
    Ungroup(JsString),
    /// The undo of an ungroup (ungroup.ts:45).
    Regroup(Rc<structure::Regroup>),
    /// A visibility edit's `show(shown)` (structure/state.ts:27).
    Show(JsString, bool),
    /// A visibility edit's `forward` (structure/state.ts:35).
    ShowOverridden(JsString, bool),
    /// A group fit's redo (`true`) or undo (`false`) (group/bounds.ts:30).
    GroupFit(Rc<layers::Fit>, bool),
    /// A move to another page (structure.ts:182).
    Move(Rc<layers::Move>),
    /// Its undo (structure.ts:193).
    Unmove(Rc<layers::Move>),
    /// `applyPositions(ctx, positions)` (history/position.ts:48): `(id, x, y)` in order.
    Positions(Rc<Vec<(JsString, f64, f64)>>),
    /// A nudge's `applyOrder(parentId, order)` per parent (nudge.ts:59), in order (slice E2).
    Orders(Rc<Vec<(JsString, Vec<JsString>)>>),
    /// A committed node preview's redo (`true`) or undo (`false`) (node-preview.ts:150, slice E2).
    Preview(Rc<layout::PreviewStep>, bool),
    /// A wrap in a new auto layout frame: redo (`true`) or undo (`false`) (auto-layout-wrap.ts:98).
    AutoWrap(Rc<layout::AutoWrap>, bool),
    /// A step of slice E4: components, instances, variants, variations and statuses.
    E4(e4::Act),
    /// A step of slice E7: variables and design memory.
    /// A step of slice E6: text editing and the editor's node updates.
    E6(e6::Act),
    /// A step of slice E5: shapes, guides, alignment and scale.
    E5(e5::Act),
    E7(e7::Act),
    /// A step of slice E3: delete, duplicate, pages and compression.
    E3(e3::Act),
    /// A layer move of `reorderChildWithUndo`: redo (`true`) or undo (`false`) (reorder.ts:84).
    Reorder(Rc<structure::Reorder>, bool),
    /// A layer type menu conversion (layer-type.ts): frame, group and section switches.
    LayerType(layer_type::Act),
    /// A command recorded with [`Editor::push_undo_entry`]: its registered callback.
    Callback(u64),
}

/// A command recorded with `pushUndoEntry`: an editor step run on the graph.
pub type EditorAction = Box<dyn FnMut(&mut Editor, &mut Graph) -> R<()>>;

/// A command recorded with `pushUndoEntry`, kept by id so a [`Program`] stays clonable.
pub struct CustomAction(EditorAction);

impl std::fmt::Debug for CustomAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CustomAction")
    }
}

type Entry = UndoEntry<Act>;

/// `EditorState`, the members this slice reads and writes.
#[derive(Clone, Debug, Default)]
pub struct EditorState {
    pub current_page_id: JsString,
    /// `selectedIds`, a set in insertion order.
    pub selected_ids: Vec<JsString>,
    pub entered_container_id: Option<JsString>,
    /// `theme`: the interface theme new pages take their background from; light when unset.
    pub theme: Option<e3::InterfaceTheme>,
}

/// A headless editor on a graph (`createEditor({ graph })`).
#[derive(Debug)]
pub struct Editor {
    pub state: EditorState,
    pub undo: UndoManager<Act>,
    /// `selection:changed` events not drained yet: `(selected, previous)`.
    pub selection_events: Vec<(Vec<JsString>, Vec<JsString>)>,
    /// The state slice E1b reads and writes: tools, views, overlays, versions, settings.
    pub view: view::View,
    /// Slice E2's layout state.
    pub layout: layout::State,
    /// Slice E4's state: component sync, minted property ids.
    pub e4: e4::State,
    /// Slice E6's state: the text being edited and its in-edit history.
    pub e6: e6::State,
    /// Slice E5's state: pen and pencil, guides, drawing drafts.
    pub e5: e5::State,
    /// Slice E7's state: the counted style source ids.
    pub e7: e7::State,
    /// Slice E8's state: the script's Figma plugin API.
    pub e8: e8::State,
    /// The graph events the editor follows: component sync and connector routing.
    pub follow: follow::State,
    /// Slice E3's state: page viewports, page switches.
    pub e3: e3::State,
    /// Slice E10's state: the reaction ids `set_reactions` mints.
    pub e10: e10::State,
    /// Wraps whose undo step may still spread their container (`containerNode`).
    live_wraps: Vec<std::rc::Weak<structure::Wrap>>,
    /// Custom commands of the undo entries recorded with `push_undo_entry`, by callback id.
    custom_actions: HashMap<u64, CustomAction>,
    /// The next custom callback id.
    next_custom_action: u64,
    /// `getViewportSize()`: the editor's canvas size in CSS pixels (800x600 headless default).
    pub viewport_size: (f64, f64),
    /// Undo and redo of a recorded edit leave its layers selected. The TypeScript steps clear the
    /// selection (`restoreDocumentChange`), as the headless drivers still do; the app sets this.
    pub keeps_selection: bool,
}

/// What reading `member` of `undefined` throws.
fn undefined_read(member: &str) -> String {
    format!("TypeError: Cannot read properties of undefined (reading '{member}')")
}

/// The error for behaviour a later slice ports.
pub fn unported(what: &str) -> String {
    format!("Unported: {what}")
}

/// `extractExportGraph(graph, target)` (`io/subgraph.ts`) for the CLI's `export` page and node
/// scope: the extracted graph and the page it would render a thumbnail of.
pub fn extract_export_scope(
    graph: &Graph,
    scope: &str,
    ids: &[scene_graph::types::JsString],
) -> R<(Graph, Option<scene_graph::types::JsString>)> {
    let target = match scope {
        "page" => e9::subgraph::Target::Page(ids.first().cloned().unwrap_or_default()),
        _ => e9::subgraph::Target::Node(ids.first().cloned().unwrap_or_default()),
    };
    let extracted = e9::subgraph::extract_export_graph(graph, &target)?;
    Ok((extracted.graph, extracted.page_id))
}

pub(crate) fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

pub(crate) fn node_id(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

/// `node.parentId` when truthy.
pub(crate) fn truthy_parent(node: &SceneNode) -> Option<&JsString> {
    match &node.parent_id {
        Field::Value(Some(p)) if !p.0.is_empty() => Some(p),
        _ => None,
    }
}

/// `node.parentId ?? fallback`.
pub(crate) fn parent_or(node: &SceneNode, fallback: &JsString) -> JsString {
    match &node.parent_id {
        Field::Value(Some(p)) => p.clone(),
        _ => fallback.clone(),
    }
}

pub(crate) fn child_ids(node: &SceneNode) -> &[JsString] {
    node.child_ids.value().map_or(&[], Vec::as_slice)
}

/// `list.indexOf(id)` as a number.
pub(crate) fn index_of(list: &[JsString], id: &JsString) -> f64 {
    list.iter().position(|c| c == id).map_or(-1.0, |i| i as f64)
}

/// `field` as a patch value: an absent or undefined member spreads as `undefined`.
pub(crate) fn slot<T: Clone>(field: &Field<T>) -> scene_graph::types::Slot<T> {
    match field.value() {
        Some(v) => scene_graph::types::Slot::Value(v.clone()),
        None => scene_graph::types::Slot::Undefined,
    }
}

/// A `Set` built from `ids`: duplicates after the first dropped.
fn unique(ids: impl IntoIterator<Item = JsString>) -> Vec<JsString> {
    let mut out: Vec<JsString> = Vec::new();
    for id in ids {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// `generatedFrameOwner(graph, node)` (generated/index.ts:42).
pub(crate) fn generated_frame_owner(g: &Graph, node: &SceneNode) -> R<Option<JsString>> {
    let Some(parent) = truthy_parent(node) else {
        return Ok(None);
    };
    g.closest(parent, &mut |_, n| {
        Ok(matches!(
            kind(n),
            "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR"
        ))
    })
}

impl Editor {
    /// `createEditor({ graph })`: the first page is current, nothing is selected, and the undo
    /// manager takes the graph's edited-field marks.
    pub fn set_viewport_size(&mut self, width: f64, height: f64) {
        self.viewport_size = (width, height);
    }

    pub fn new(g: &Graph) -> R<Self> {
        let page = g
            .get_pages(false)
            .into_iter()
            .next()
            .ok_or_else(|| undefined_read("id"))?;
        let mut editor = Editor {
            state: EditorState {
                current_page_id: page,
                ..EditorState::default()
            },
            undo: UndoManager::new(None, true),
            selection_events: Vec::new(),
            view: view::View::for_graph(g),
            layout: Default::default(),
            e4: Default::default(),
            e6: Default::default(),
            e5: Default::default(),
            e7: Default::default(),
            e8: Default::default(),
            follow: Default::default(),
            e3: Default::default(),
            e10: Default::default(),
            live_wraps: Vec::new(),
            custom_actions: HashMap::new(),
            keeps_selection: false,
            next_custom_action: 0,
            viewport_size: (800.0, 600.0),
        };
        editor.sync_page_color(g)?;
        Ok(editor)
    }

    /// `createEditor({ graph, state: { ...defaults, theme } })`: as [`Editor::new`], and a new
    /// document's first page takes the theme's default background unless it stores one of its own
    /// (create.ts:234-240). `None` is an editor with no theme, as [`Editor::new`] makes.
    pub fn new_with_theme(g: &mut Graph, theme: Option<e3::InterfaceTheme>) -> R<Self> {
        let mut editor = Editor::new(g)?;
        editor.state.theme = theme;
        if theme.is_some() {
            let page = editor.state.current_page_id.clone();
            let stored = g.node(&page).is_some_and(e3::has_stored_background);
            if !stored {
                e3::set_default_page_background(g, &page, theme)?;
                // The editor already listens to the graph (`subscribeToGraph`), so the page's
                // update requests a render (`onNodeUpdated`, graph-events.ts:104).
                editor.request_render();
            }
        }
        editor.sync_page_color(g)?;
        Ok(editor)
    }

    /// Brings the container objects wraps hold up to date: call before every script operation,
    /// as a TS object reflects each write to its layer until the layer is deleted.
    pub fn observe(&mut self, g: &Graph) {
        self.live_wraps.retain(|weak| match weak.upgrade() {
            Some(wrap) => {
                wrap.observe(g);
                true
            }
            None => false,
        });
    }

    /// `setSelectedIds(ids)` (create.ts:179).
    pub fn set_selected_ids(&mut self, ids: Vec<JsString>) {
        let previous = std::mem::replace(&mut self.state.selected_ids, ids);
        if self.state.selected_ids.is_empty() {
            self.view.measurement_mode = "off";
        }
        if let Some(spacing) = &self.view.layout_spacing_node_id
            && !self.state.selected_ids.contains(spacing)
        {
            self.view.layout_spacing_node_id = None;
        }
        if previous != self.state.selected_ids {
            self.selection_events
                .push((self.state.selected_ids.clone(), previous));
            self.image_edit_selection_changed();
        }
    }

    // --- selection (selection.ts) ---------------------------------------------------------

    /// `select(requested, additive)` (selection.ts:36).
    pub fn select(&mut self, g: &Graph, requested: &[JsString], additive: bool) -> R<()> {
        let mut ids = Vec::with_capacity(requested.len());
        for id in requested {
            let owner = match g.node(id) {
                Some(node) => generated_frame_owner(g, node)?,
                None => None,
            };
            ids.push(owner.unwrap_or_else(|| id.clone()));
        }
        if !additive {
            let mut kept = Vec::new();
            for id in &ids {
                let parent = g.node(id).and_then(truthy_parent);
                let inside = match parent {
                    None => false,
                    Some(p) => g
                        .closest(p, &mut |_, n| Ok(ids.contains(&node_id(n))))?
                        .is_some(),
                };
                if !inside {
                    kept.push(id.clone());
                }
            }
            self.set_selected_ids(unique(kept));
            return Ok(());
        }
        let mut next = self.state.selected_ids.clone();
        for id in ids {
            if let Some(at) = next.iter().position(|o| *o == id) {
                next.remove(at);
                continue;
            }
            next.retain(|other| !(g.is_descendant(other, &id) || g.is_descendant(&id, other)));
            next.push(id);
        }
        self.set_selected_ids(next);
        Ok(())
    }

    pub fn clear_selection(&mut self) {
        self.set_selected_ids(Vec::new());
    }

    pub fn select_all(&mut self, g: &Graph) {
        let children = g.get_children(&self.state.current_page_id);
        self.set_selected_ids(unique(children));
    }

    pub fn select_inverse(&mut self, g: &Graph) {
        let children = g.get_children(&self.state.current_page_id);
        let next = children
            .into_iter()
            .filter(|id| !self.state.selected_ids.contains(id));
        self.set_selected_ids(unique(next));
    }

    pub fn enter_container(&mut self, id: JsString) {
        self.state.entered_container_id = Some(id);
    }

    /// `validateEnteredContainer()` (selection/container.ts:4).
    fn validate_entered_container(&mut self, g: &Graph) {
        if let Some(id) = &self.state.entered_container_id
            && !id.0.is_empty()
            && g.node(id).is_none()
        {
            self.state.entered_container_id = None;
        }
    }

    /// `getSelectedNodes()`: copies, in selection order, of the layers that exist.
    pub fn selected_nodes(&self, g: &Graph) -> Vec<SceneNode> {
        self.state
            .selected_ids
            .iter()
            .filter_map(|id| g.node(id).cloned())
            .collect()
    }

    /// `getSelectedNode()`: the one selected layer's copy.
    pub(crate) fn selected_node(&self, g: &Graph) -> Option<SceneNode> {
        match self.state.selected_ids.as_slice() {
            [id] => g.node(id).cloned(),
            _ => None,
        }
    }

    // --- history ----------------------------------------------------------------------------

    /// `ctx.undo.push(entry)`: recorded with the graph's pending edited-field marks.
    pub(crate) fn push(
        &mut self,
        g: &mut Graph,
        label: &JsString,
        forward: Program<Act>,
        inverse: Program<Act>,
    ) {
        // TS hears of a connector the edit moved as it moves, before the step is recorded.
        let _ = self.read_edits(g);
        let entry = self.undo.entry(label.clone(), forward, inverse, None);
        let marks = self.undo.uses_marks().then(|| g.take_source_marks());
        self.undo.record(entry, marks);
        // `history:changed`: the ends connectors were carried to join this step (slice E5).
        self.note_step(g);
    }

    /// `pushUndoEntry({label, forward, inverse})` (`undo.ts:297`): records a step whose forward
    /// and inverse are arbitrary editor commands. The caller runs the forward side first, as TS
    /// does; redo and undo then run the recorded commands.
    pub fn push_undo_entry(
        &mut self,
        g: &mut Graph,
        label: &JsString,
        forward: impl FnMut(&mut Editor, &mut Graph) -> R<()> + 'static,
        inverse: impl FnMut(&mut Editor, &mut Graph) -> R<()> + 'static,
    ) {
        let forward = self.custom_action(forward);
        let inverse = self.custom_action(inverse);
        self.push(g, label, forward, inverse);
    }

    /// Keeps `action` for the undo steps that run it.
    pub(crate) fn custom_action(
        &mut self,
        action: impl FnMut(&mut Editor, &mut Graph) -> R<()> + 'static,
    ) -> Program<Act> {
        self.next_custom_action += 1;
        let id = self.next_custom_action;
        self.custom_actions
            .insert(id, CustomAction(Box::new(action)));
        Program::Run(Act::Callback(id))
    }

    /// `ctx.undo.pushStep(entry)`: a step of its own, outside the batches being built and
    /// without the graph's pending edited-field marks (`undo.ts` `pushStep`; `recordEdit`'s
    /// `ownStep`). TS settles coalescing hooks first; the headless editor registers none.
    pub(crate) fn push_own_step(
        &mut self,
        g: &mut Graph,
        label: &JsString,
        forward: Program<Act>,
        inverse: Program<Act>,
    ) {
        let _ = self.read_edits(g);
        let entry = self.undo.entry(label.clone(), forward, inverse, None);
        self.undo.push_step(entry);
        // `history:changed`: the ends connectors were carried to join this step (slice E5).
        self.note_step(g);
    }

    /// `ctx.undo.runBatch(label, run)`: one undo step for everything `run` pushes; a failure
    /// rolls back what it did.
    pub fn run_batch<T>(
        &mut self,
        g: &mut Graph,
        label: &JsString,
        run: impl FnOnce(&mut Self, &mut Graph) -> R<T>,
    ) -> R<T> {
        self.undo.begin_batch(label.clone(), None);
        match run(self, g) {
            Ok(value) => {
                let _ = self.read_edits(g);
                self.undo.commit_batch();
                self.note_step(g);
                Ok(value)
            }
            Err(error) => {
                for program in self.undo.rollback_batch() {
                    self.exec(g, &program)?;
                }
                Err(error)
            }
        }
    }

    /// Runs a step's program.
    fn exec(&mut self, g: &mut Graph, program: &Program<Act>) -> R<()> {
        match program {
            Program::Run(act) => self.run_act(g, act),
            Program::Seq(list) => list.iter().try_for_each(|p| self.exec(g, p)),
            Program::AddMarks(marks) => g.apply_mark_program(marks, true),
            Program::RemoveMarks(marks) => g.apply_mark_program(marks, false),
            Program::Preserve(inner) => g.preserve_source_metadata_during(|g| self.exec(g, inner)),
        }
    }

    fn run_act(&mut self, g: &mut Graph, act: &Act) -> R<()> {
        match act {
            Act::Select(ids) => {
                self.set_selected_ids(ids.clone());
                Ok(())
            }
            Act::Update(id, patch) => g.update_node(id, patch.clone()),
            Act::ChildOrder(parent, ids) => self.apply_child_order(g, parent, ids),
            Act::Wrap(wrap) => self.redo_wrap(g, wrap),
            Act::Unwrap(wrap) => self.undo_wrap(g, wrap),
            Act::Ungroup(id) => self.ungroup(g, id),
            Act::Regroup(regroup) => self.regroup(g, regroup),
            Act::Show(id, shown) => self.show(g, id, *shown),
            Act::ShowOverridden(id, shown) => self.show_overridden(g, id, *shown),
            Act::GroupFit(fit, redo) => self.replay_group_fit(g, fit, *redo),
            Act::Move(moved) => self.redo_move(g, moved),
            Act::Unmove(moved) => self.undo_move(g, moved),
            Act::Positions(positions) => Self::apply_positions(g, positions),
            Act::Orders(orders) => orders
                .iter()
                .try_for_each(|(parent, order)| self.apply_order(g, parent, order)),
            Act::Preview(step, redo) => self.run_preview_act(g, step, *redo),
            Act::AutoWrap(wrap, redo) => self.run_auto_wrap_act(g, wrap, *redo),
            Act::E4(act) => self.run_e4_act(g, act),
            Act::E6(act) => self.run_e6_act(g, act),
            Act::E5(act) => self.run_e5_act(g, act),
            Act::E7(act) => self.run_e7_act(g, act),
            Act::E3(act) => self.run_e3_act(g, act),
            Act::Reorder(step, redo) => self.run_reorder_act(g, step, *redo),
            Act::LayerType(act) => self.run_layer_type_conversion(g, act),
            Act::Callback(id) => self.run_custom_action(g, *id),
        }
    }

    /// Runs a command recorded with [`Editor::push_undo_entry`], putting it back for redo/undo.
    fn run_custom_action(&mut self, g: &mut Graph, id: u64) -> R<()> {
        let Some(mut action) = self.custom_actions.remove(&id) else {
            return Ok(());
        };
        let result = (action.0)(self, g);
        self.custom_actions.insert(id, action);
        result
    }

    /// `undoAction()` (`true`) or `redoAction()` (`false`) (undo.ts:259, :267).
    pub fn undo_or_redo(&mut self, g: &mut Graph, redo: bool) -> R<()> {
        self.flush_nudge(g)?;
        self.read_edits(g)?;
        let entry: Option<Entry> = if redo {
            self.undo.begin_redo()
        } else {
            self.undo.begin_undo()
        };
        if let Some(entry) = entry {
            let program = if redo {
                entry.forward.clone()
            } else {
                entry.inverse.clone()
            };
            let ran = self.exec(g, &program);
            // Read while the step replays: its connectors take their ends from the step.
            let _ = self.read_edits(g);
            if redo {
                self.undo.finish_redo(entry, ran.is_ok());
            } else {
                self.undo.finish_undo(entry, ran.is_ok());
            }
            ran?;
        }
        self.record_carried_ends(g, false);
        self.validate_entered_container(g);
        self.request_render();
        Ok(())
    }

    /// `ctx.runLayoutForParents(ids)` (layout/mutations.ts:33): only an auto layout places its
    /// children (slice E2).
    pub fn run_layout_for_parents(&mut self, g: &mut Graph, ids: &[JsString]) -> R<()> {
        for id in unique(ids.iter().cloned()) {
            if g.node(&id)
                .map(|n| n.layout_mode.value().map(|m| m.as_str()))
                != Some(Some("NONE"))
            {
                self.run_layout_for_node(g, &id)?;
            }
        }
        Ok(())
    }
}

/// `assertNodeEditable(graph, nodeId)` (capabilities.ts:46).
pub fn assert_node_editable(g: &Graph, id: &JsString) -> R<()> {
    let mut current = g.node(id);
    while let Some(node) = current {
        if let Some(Some(source)) = node.library_source.value()
            && source.read_only
        {
            return Err(format!(
                "ReadOnlyLibraryDefinitionError: This component belongs to library {}. Edit the source library to change it.",
                source.identity.library_id.spelled()
            ));
        }
        current = truthy_parent(node).and_then(|p| g.node(p));
    }
    Ok(())
}

/// A patch of fields in order.
pub(crate) fn patch(fields: Vec<NodeField>) -> NodePatch {
    NodePatch(fields)
}

pub use core_web_font::later;
pub mod nesting;
pub use text::{default_node_name, js_trim};
