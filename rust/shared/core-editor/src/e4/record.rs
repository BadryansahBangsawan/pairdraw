//! The undo records the component actions share: subtree snapshots (`history/subtree.ts`,
//! `components/slots/history.ts`) and `recordEdit` (`history/edit.ts`) with the document change it
//! stores (`history/document-change.ts`).
//!
//! `recordEdit`'s TS recorder watches the graph while the edit runs and copies a layer the first
//! time the edit is about to change it. Here the edit's changes are read by comparing the graph
//! before and after, which gives the same copies for an edit nothing else writes beside (the only
//! kind a synchronous headless editor runs). The change keeps what differs: layers created and
//! deleted (parents first), the fields that changed on the others, the child lists that differ,
//! and the document's source metadata as a whole. Variables and collections are not compared (no
//! edit of this slice writes them).

use std::cell::RefCell;
use std::rc::Rc;

use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::comments::{COMMENTS, put_back_comments};
use scene_graph::scene::fields::{FIELD_NAMES, PatchExt, get, to_patch, undefined_field};
use scene_graph::scene::plugin_data::{is_plugin_data_entry, without_plugin_data};
use scene_graph::scene::undo::Program;
use scene_graph::scene::variables::Tables;
use scene_graph::types::{Field, JsString, NodeField, NodePatch, PluginDataEntry, SceneNode, Slot};

use crate::{Act, Editor, R, child_ids, kind, node_id, truthy_parent};
use scene_graph::scene::variations::NODE_KEY_ORDER;

/// `withLiveComments(entries, live)` (`comments/document.ts:43`): the entries' comments replaced
/// by the live ones, as undo never takes comments back.
fn with_live_comments(
    entries: &[PluginDataEntry],
    live: &[PluginDataEntry],
) -> Vec<PluginDataEntry> {
    let mut out = without_plugin_data(Some(entries), &[COMMENTS.key]).unwrap_or_default();
    out.extend(
        live.iter()
            .filter(|entry| is_plugin_data_entry(entry, COMMENTS.key))
            .cloned(),
    );
    out
}

/// `markedLike(editedFields, live)`: the document's `pluginData` mark follows its live comments.
fn marked_like(edited: &mut Vec<JsString>, live: &SceneNode) {
    let key = JsString::from("pluginData");
    let marked = live
        .source
        .value()
        .is_some_and(|source| source.edited_fields.contains(&key));
    let includes = edited.contains(&key);
    if includes == marked {
        return;
    }
    if marked {
        edited.push(key);
    } else {
        edited.retain(|field| *field != key);
    }
}

/// `snapshotSubtree(graph, rootId)`: copies of a layer and its layers by id, in walk order.
#[derive(Clone, Debug, Default)]
pub struct Subtree(pub IndexMap<JsString, SceneNode>);

/// `snapshotSubtree(graph, rootId)`.
pub fn snapshot_subtree(g: &Graph, root: &JsString) -> Subtree {
    let mut index = IndexMap::new();
    let mut stack = vec![root.clone()];
    // The TS walk is a depth-first recursion in child order.
    fn walk(g: &Graph, id: &JsString, index: &mut IndexMap<JsString, SceneNode>) {
        let Some(node) = g.node(id) else { return };
        index.insert(id.clone(), node.clone());
        for child in child_ids(node) {
            walk(g, child, index);
        }
    }
    if let Some(id) = stack.pop() {
        walk(g, &id, &mut index);
    }
    Subtree(index)
}

/// `restoreSubtree(graph, snapshot, parentId, index)`: the layer under `parent`, then its layers
/// in order.
pub fn restore_subtree(
    g: &mut Graph,
    snapshot: &SceneNode,
    parent: &JsString,
    index: &Subtree,
) -> R<()> {
    let mut props = to_patch(snapshot);
    props.drop_key("parentId");
    props.drop_key("childIds");
    props.put(NodeField::Id(scene_graph::types::Slot::Value(node_id(
        snapshot,
    ))));
    g.create_node(kind(snapshot), parent, &props)?;
    for child in child_ids(snapshot) {
        if let Some(child_node) = index.0.get(child) {
            restore_subtree(g, child_node, &node_id(snapshot), index)?;
        }
    }
    Ok(())
}

/// A slot edit's undo step: the subtrees it changed, before and after.
#[derive(Debug)]
pub struct SubtreeStep {
    pub roots: Vec<JsString>,
    pub before: Vec<Subtree>,
    pub after: Vec<Subtree>,
}

/// One layer's fields on both sides of an edit.
#[derive(Clone, Debug)]
pub struct Update {
    id: JsString,
    before: NodePatch,
    after: NodePatch,
    absent_before: Vec<String>,
    absent_after: Vec<String>,
}

impl Update {
    /// The layer the edit changed.
    pub fn id(&self) -> &JsString {
        &self.id
    }

    /// Its fields as they were.
    pub fn before(&self) -> &NodePatch {
        &self.before
    }

    /// Its fields as they are now.
    pub fn after(&self) -> &NodePatch {
        &self.after
    }

    /// The fields the edit removed.
    pub fn absent_after(&self) -> &[String] {
        &self.absent_after
    }
}

/// `DocumentChange`: what one edit did to the document.
#[derive(Debug, Default)]
pub struct Change {
    page_ids: Vec<JsString>,
    created: Vec<SceneNode>,
    deleted: Vec<SceneNode>,
    updated: Vec<Update>,
    children_before: Vec<(JsString, Vec<JsString>)>,
    children_after: Vec<(JsString, Vec<JsString>)>,
}

/// What was selected around a recorded edit. It belongs to the edit's step and goes with it.
#[derive(Debug)]
pub struct StepSelection {
    page_ids: Vec<JsString>,
    before: Vec<JsString>,
    /// Read as the edit is undone: some edits choose their layers only after they are recorded.
    pub(super) after: RefCell<Vec<JsString>>,
}

/// The two sides of a recorded edit that keeps its selection: undo selects what was selected before
/// the edit, redo what was selected when it was undone.
fn with_selection(
    change: &Change,
    before: Vec<JsString>,
    forward: Program<Act>,
    inverse: Program<Act>,
) -> (Program<Act>, Program<Act>) {
    let step = Rc::new(StepSelection {
        page_ids: change.page_ids.clone(),
        before,
        after: RefCell::default(),
    });
    let run = |act| Program::Run(Act::E4(act));
    let select = |side| run(super::Act::Select(Rc::clone(&step), side));
    (
        Program::Seq(vec![forward, select(Side::After)]),
        Program::Seq(vec![
            run(super::Act::NoteSelection(Rc::clone(&step))),
            inverse,
            select(Side::Before),
        ]),
    )
}

impl Change {
    /// The layers the edit created, as they are now.
    pub fn created(&self) -> &[SceneNode] {
        &self.created
    }

    /// The layers the edit deleted, as they were.
    pub fn deleted(&self) -> &[SceneNode] {
        &self.deleted
    }

    /// The layers the edit changed.
    pub fn updated(&self) -> &[Update] {
        &self.updated
    }

    /// `isEmptyDocumentChange`.
    fn is_empty(&self) -> bool {
        self.created.is_empty()
            && self.deleted.is_empty()
            && self.updated.is_empty()
            && self.children_before.is_empty()
            && self.children_after.is_empty()
    }
}

/// Which side of a change an undo step puts back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

/// A document at one moment: the layer an id names.
pub type Look<'f, 'a> = &'f dyn Fn(&JsString) -> Option<&'a SceneNode>;

/// The `parentId` chain depth of a layer in `nodes` (`depthIn`): the layers above it that have a
/// parent.
fn depth_in<'a>(nodes: Look<'_, 'a>, id: &JsString, size: usize) -> usize {
    let mut depth = 0;
    let mut node = nodes(id);
    let mut steps = 0;
    while let Some(n) = node {
        if steps >= size {
            break;
        }
        if let Some(parent) = truthy_parent(n) {
            depth += 1;
            node = nodes(parent);
        } else {
            node = None;
        }
        steps += 1;
    }
    depth
}

/// The page a layer is on in `nodes` (`pageOf`).
fn page_in<'a>(nodes: Look<'_, 'a>, id: &JsString, size: usize) -> Option<JsString> {
    let mut node = nodes(id);
    let mut steps = 0;
    while let Some(n) = node {
        if steps >= size {
            break;
        }
        if kind(n) == "CANVAS" {
            return Some(node_id(n));
        }
        node = truthy_parent(n).and_then(nodes);
        steps += 1;
    }
    None
}

fn diff_layer(previous: &SceneNode, current: &SceneNode) -> Option<Update> {
    let mut update = Update {
        id: node_id(current),
        before: NodePatch::default(),
        after: NodePatch::default(),
        absent_before: Vec::new(),
        absent_after: Vec::new(),
    };
    let rest = FIELD_NAMES.iter().filter(|n| !NODE_KEY_ORDER.contains(n));
    // `restoreLayer` adds the source metadata, compared a level down, after the other fields.
    for name in NODE_KEY_ORDER
        .iter()
        .chain(rest)
        .filter(|n| **n != "source")
        .chain(&["source"])
    {
        if matches!(*name, "childIds" | "parentId") {
            continue;
        }
        let (was, is) = (get(previous, name), get(current, name));
        if was == is {
            continue;
        }
        match was {
            Some(field) => update.before.put(field),
            None => {
                if let Some(field) = undefined_field(name) {
                    update.before.put(field);
                }
                update.absent_before.push((*name).to_owned());
            }
        }
        match is {
            Some(field) => update.after.put(field),
            None => {
                if let Some(field) = undefined_field(name) {
                    update.after.put(field);
                }
                update.absent_after.push((*name).to_owned());
            }
        }
    }
    (!update.after.0.is_empty()).then_some(update)
}

/// `SceneMutationImpact`: the layers and parents the graph events of an open edit touched, in the
/// order the events came (`recordSceneMutations`, mutation-impact.ts).
#[derive(Default)]
struct Impact {
    changed: Vec<JsString>,
    previous_parents: Vec<JsString>,
    current_parents: Vec<JsString>,
}

fn add(list: &mut Vec<JsString>, id: &JsString) {
    if !list.contains(id) {
        list.push(id.clone());
    }
}

thread_local! {
    /// The impacts of the edits open now, innermost last; every event reaches each of them.
    static OPEN: std::cell::RefCell<Vec<Impact>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The check of the script's recorder for this slice: feeds the open edits' impacts.
pub fn note_event(event: &scene_graph::scene::NodeEvent) -> R<()> {
    use scene_graph::scene::NodeEvent;
    let parent = |p: &scene_graph::scene::ParentArg| {
        p.value().cloned().flatten().filter(|p| !p.0.is_empty())
    };
    OPEN.with(|open| {
        for impact in open.borrow_mut().iter_mut() {
            match event {
                NodeEvent::Created(node) => {
                    add(&mut impact.changed, &node_id(node));
                    if let Some(p) = truthy_parent(node) {
                        add(&mut impact.current_parents, p);
                    }
                }
                NodeEvent::Updated(id, _) => add(&mut impact.changed, id),
                NodeEvent::Deleted(id, p) => {
                    if let Some(p) = parent(p) {
                        add(&mut impact.previous_parents, &p);
                    }
                    add(&mut impact.changed, id);
                }
                NodeEvent::Reparented(id, old, new) => {
                    add(&mut impact.changed, id);
                    if let Some(p) = parent(old) {
                        add(&mut impact.previous_parents, &p);
                    }
                    add(&mut impact.current_parents, new);
                }
                NodeEvent::Reordered(id, p, _, previous) => {
                    add(&mut impact.changed, id);
                    if let Some(previous) = parent(previous)
                        && previous != *p
                    {
                        add(&mut impact.previous_parents, &previous);
                    }
                    add(&mut impact.current_parents, p);
                }
                NodeEvent::PreviewUpdated(..) => {}
            }
        }
    });
    Ok(())
}

/// The document before an edit.
pub struct Recording {
    nodes: IndexMap<JsString, SceneNode>,
}

impl Recording {
    /// `recordDocumentChange(graph, pageId)`.
    pub fn start(g: &Graph) -> Self {
        OPEN.with(|open| open.borrow_mut().push(Impact::default()));
        Recording {
            nodes: g
                .nodes()
                .map(|n| (node_id(n), n.clone()))
                .collect::<IndexMap<_, _>>(),
        }
    }

    /// `finish()`: what the edit changed.
    pub fn finish(self, g: &Graph) -> Change {
        let impact = OPEN
            .with(|open| open.borrow_mut().pop())
            .unwrap_or_default();
        // The layers the edit's events touched, in the order they came; a layer changed without
        // telling observers has no state to go back to.
        let mut ids: Vec<JsString> = Vec::new();
        for id in impact
            .changed
            .iter()
            .chain(&impact.previous_parents)
            .chain(&impact.current_parents)
        {
            add(&mut ids, id);
        }
        let size = self.nodes.len().max(g.nodes().len());
        Change::between(ids, &|id| self.nodes.get(id), &|id| g.node(id), size)
    }
}

impl Change {
    /// What differs between two moments of a document on the layers `ids`. `size` is at least the
    /// number of layers of either.
    pub fn between(
        ids: impl IntoIterator<Item = JsString>,
        before: Look<'_, '_>,
        after: Look<'_, '_>,
        size: usize,
    ) -> Change {
        let mut change = Change::default();
        let mut touched: Vec<JsString> = Vec::new();
        for id in ids {
            let (previous, current) = (before(&id), after(&id));
            let differs = match (previous, current) {
                (None, None) => false,
                (Some(a), Some(b)) => a != b,
                _ => true,
            };
            if !differs {
                continue;
            }
            touched.push(id.clone());
            let prev_children: Vec<JsString> =
                previous.map(|n| child_ids(n).to_vec()).unwrap_or_default();
            let cur_children: Vec<JsString> =
                current.map(|n| child_ids(n).to_vec()).unwrap_or_default();
            if previous.is_some() && prev_children != cur_children {
                change
                    .children_before
                    .push((id.clone(), prev_children.clone()));
            }
            if current.is_some() && cur_children != prev_children {
                change
                    .children_after
                    .push((id.clone(), cur_children.clone()));
            }
            match (previous, current) {
                (None, Some(cur)) => change.created.push(cur.clone()),
                (Some(prev), None) => change.deleted.push(prev.clone()),
                (Some(prev), Some(cur)) => {
                    if let Some(update) = diff_layer(prev, cur) {
                        change.updated.push(update);
                    }
                }
                (None, None) => {}
            }
        }
        let mut pages: Vec<JsString> = Vec::new();
        for id in &touched {
            for page in [page_in(before, id, size), page_in(after, id, size)]
                .into_iter()
                .flatten()
            {
                if !pages.contains(&page) {
                    pages.push(page);
                }
            }
        }
        change.page_ids = pages;
        let depth_after = |id: &JsString| depth_in(after, id, size);
        let depth_before = |id: &JsString| depth_in(before, id, size);
        change.created.sort_by_key(|n| depth_after(&node_id(n)));
        change.children_after.sort_by_key(|(id, _)| depth_after(id));
        change.deleted.sort_by_key(|n| depth_before(&node_id(n)));
        change
            .children_before
            .sort_by_key(|(id, _)| depth_before(id));
        change
    }
}

impl Editor {
    /// `applyDocumentChange(graph, change, side)`.
    fn apply_document_change(g: &mut Graph, change: &Change, side: Side) -> R<()> {
        let (restored, removed) = match side {
            Side::Before => (&change.deleted, &change.created),
            Side::After => (&change.created, &change.deleted),
        };
        let lists = match side {
            Side::Before => &change.children_before,
            Side::After => &change.children_after,
        };
        let root = g.root_id().clone();
        g.preserve_source_metadata_during(|g| -> R<()> {
            for node in restored {
                let Some(parent) = truthy_parent(node).cloned() else {
                    continue;
                };
                if g.node(&parent).is_none() {
                    continue;
                }
                let mut fields = to_patch(node);
                fields.drop_key("parentId");
                fields.put(NodeField::Childids(scene_graph::types::Slot::Value(
                    Vec::new(),
                )));
                g.create_node(kind(node), &parent, &fields)?;
            }
            for (id, ids) in lists {
                for (index, child) in ids.iter().enumerate() {
                    let at = g.node(id).and_then(|n| child_ids(n).get(index));
                    if at != Some(child) {
                        g.insert_child_at(child, id, index as f64)?;
                    }
                }
            }
            for node in removed {
                g.delete_node(&node_id(node))?;
            }
            for update in &change.updated {
                let Some(live) = g.node(&update.id).cloned() else {
                    continue;
                };
                let (fields, absent) = match side {
                    Side::Before => (&update.before, &update.absent_before),
                    Side::After => (&update.after, &update.absent_after),
                };
                let mut fields = fields.clone();
                if update.id == root {
                    // The document node's comments are never undone, and its `pluginData` mark
                    // follows them (`restoreLayer`).
                    for field in &mut fields.0 {
                        match field {
                            NodeField::Plugindata(Slot::Value(entries)) => {
                                *entries = with_live_comments(
                                    entries,
                                    live.plugin_data.value().map(Vec::as_slice).unwrap_or(&[]),
                                );
                            }
                            NodeField::Source(Slot::Value(source)) => {
                                marked_like(&mut source.edited_fields, &live);
                            }
                            _ => {}
                        }
                    }
                }
                g.restore_node_properties(&update.id, fields, absent)?;
            }
            Ok(())
        })?;
        g.clear_abs_pos_cache();
        Ok(())
    }

    /// `rollBack(ctx, graph, change)` (`edit.ts:140`): the document goes back as an undo would,
    /// and the history change the undo manager did not take is reported after it.
    fn roll_back_change(&mut self, g: &mut Graph, change: &Change) -> R<()> {
        self.restore_document_change(g, change, Side::Before, true)?;
        self.undo.note_external_change();
        Ok(())
    }

    /// `restoreDocumentChange(ctx, change, side, options)`.
    fn restore_document_change(
        &mut self,
        g: &mut Graph,
        change: &Change,
        side: Side,
        keep_selection: bool,
    ) -> R<()> {
        Self::apply_document_change(g, change, side)?;
        for page in &change.page_ids {
            if g.node(page).is_some() {
                crate::layout::compute_all_layouts(&mut self.layout, g, Some(page))?;
            }
        }
        if keep_selection {
            let live: Vec<JsString> = self
                .state
                .selected_ids
                .iter()
                .filter(|id| g.node(id).is_some())
                .cloned()
                .collect();
            if live.len() != self.state.selected_ids.len() {
                self.set_selected_ids(live);
            }
        } else if change.page_ids.contains(&self.state.current_page_id) {
            self.set_selected_ids(Vec::new());
        }
        self.request_render();
        Ok(())
    }

    /// Puts a change's layers back as they were before it, for a refused edit: the design guard's
    /// undo, as `applyDocumentChange(graph, change, 'before')` does without a history step.
    pub fn revert_document_change(&mut self, g: &mut Graph, change: &Change) -> R<()> {
        Self::apply_document_change(g, change, Side::Before)
    }

    /// Puts the document back as it was before an edit that ran outside the editor's own actions and is to run again:
    /// `change` and `variables` as for [`Editor::push_recorded_edit`]. Nothing is laid out and no history is written.
    pub fn take_back(&mut self, g: &mut Graph, change: &Change, variables: Tables) -> R<()> {
        self.revert_document_change(g, change)?;
        let same = variables.variables() == g.vars().variables()
            && variables.collections() == g.vars().collections()
            && variables.active_mode() == g.vars().active_mode();
        if !same {
            g.will_change_variables()?;
            g.restore_variables(variables);
        }
        Ok(())
    }

    /// `recordEdit(ctx, { label, rollbackOnThrow, ownStep }, run)`: the edit's changes are one
    /// undo step, also when it throws part way (`rollbackOnThrow` puts them back instead).
    /// `ownStep` records it with `pushStep`: a step of its own, outside the batches being built
    /// and without the graph's pending edited-field marks.
    pub(crate) fn record_edit<T>(
        &mut self,
        g: &mut Graph,
        label: &str,
        rollback_on_throw: bool,
        own_step: bool,
        run: impl FnOnce(&mut Self, &mut Graph) -> R<T>,
    ) -> R<T> {
        let selected = self
            .keeps_selection
            .then(|| self.state.selected_ids.clone());
        let recording = Recording::start(g);
        let result = run(self, g);
        let change = recording.finish(g);
        let failed = result.is_err();
        if failed
            && rollback_on_throw
            && !change.is_empty()
            && self.roll_back_change(g, &change).is_ok()
        {
            // The app puts the document back, settles its history and throws what the edit threw.
            return result;
        }
        if !change.is_empty() {
            let change = Rc::new(change);
            let step = |side| Program::Run(Act::E4(super::Act::Change(change.clone(), side)));
            let label = JsString::from(label);
            let (mut forward, mut inverse) = (step(Side::After), step(Side::Before));
            if let Some(before) = selected {
                (forward, inverse) = with_selection(&change, before, forward, inverse);
            }
            if own_step {
                self.push_own_step(g, &label, forward, inverse);
            } else {
                self.push(g, &label, forward, inverse);
            }
        }
        result
    }

    /// Selects those of the step's layers that are on the page in front, when the edit is on that page.
    pub(super) fn select_live(&mut self, g: &Graph, step: &StepSelection, side: Side) {
        let page = &self.state.current_page_id;
        if !step.page_ids.contains(page) {
            return;
        }
        let after = step.after.borrow();
        let ids = match side {
            Side::Before => &step.before,
            Side::After => &*after,
        };
        let live = ids
            .iter()
            .filter(|id| g.page_of(id).as_ref() == Some(page))
            .cloned()
            .collect();
        self.set_selected_ids(live);
    }

    /// `recordEdit(ctx, { label, ownStep: true }, run)` for an edit that ran outside the editor's
    /// own actions, such as an agent's tool: `change` is what its [`Recording`] saw and
    /// `variables` are the tables it started from. Returns whether there was anything to record.
    pub fn push_recorded_edit(
        &mut self,
        g: &mut Graph,
        label: &str,
        change: Change,
        variables: Tables,
    ) -> bool {
        self.push_agent_step(g, label, change, variables, None)
    }

    /// An agent's edit of the document's comments, which ran already, as one undo step: `before`
    /// are the threads it started from. Undoing it takes back what it wrote and nothing else
    /// ([`put_back_comments`]); a person's own comments are no steps. Returns whether there was
    /// anything to record.
    pub fn push_comment_edit(&mut self, g: &mut Graph, label: &str, before: Vec<JsValue>) -> bool {
        let (variables, after) = (g.vars().clone(), g.comment_threads());
        self.push_agent_step(
            g,
            label,
            Change::default(),
            variables,
            Some((before, after)),
        )
    }

    fn push_agent_step(
        &mut self,
        g: &mut Graph,
        label: &str,
        change: Change,
        variables: Tables,
        comments: Option<(Vec<JsValue>, Vec<JsValue>)>,
    ) -> bool {
        let comments = comments.filter(|(before, after)| before != after);
        let changed_variables = variables.variables() != g.vars().variables()
            || variables.collections() != g.vars().collections();
        if change.is_empty() && !changed_variables && comments.is_none() {
            return false;
        }
        let tables = changed_variables.then(|| (variables, g.vars().clone()));
        let (before, after) = tables.unzip();
        let change = Rc::new(change);
        let mut step = |tables: Option<Tables>, side| {
            let layers = Program::Run(Act::E4(super::Act::Change(change.clone(), side)));
            let mut parts = Vec::new();
            if let Some(tables) = tables {
                parts.push(
                    self.custom_action(move |editor, g| editor.put_back_variables(g, &tables)),
                );
            }
            if let Some((before, after)) = comments.clone() {
                let (from, to) = match side {
                    Side::Before => (after, before),
                    Side::After => (before, after),
                };
                parts.push(self.custom_action(move |_, g| {
                    let threads = put_back_comments(&g.comment_threads(), &from, &to);
                    g.write_comments(&threads)
                }));
            }
            if parts.is_empty() {
                return layers;
            }
            parts.push(layers);
            Program::Seq(parts)
        };
        let (forward, inverse) = (step(after, Side::After), step(before, Side::Before));
        self.push_own_step(g, &JsString::from(label), forward, inverse);
        true
    }

    /// Makes a change that was worked out on paper ([`Change::between`]) to the document, with
    /// the variables and comment threads it goes with, as one undo step. Returns whether the
    /// document changed; when it fails the document is as it was.
    pub fn make_change(
        &mut self,
        g: &mut Graph,
        label: &str,
        change: &Change,
        variables: Option<&Tables>,
        comments: Option<&[JsValue]>,
    ) -> R<bool> {
        let variables_before = g.vars().clone();
        let comments_before = g.comment_threads();
        let recording = Recording::start(g);
        let made = match variables {
            Some(tables) => self.put_back_variables(g, tables),
            None => Ok(()),
        }
        .and_then(|()| self.restore_document_change(g, change, Side::After, true));
        // What layout moved along with it belongs to the step too.
        let change = recording.finish(g);
        if let Err(error) = made {
            self.put_back_variables(g, &variables_before)?;
            self.roll_back_change(g, &change)?;
            return Err(error);
        }
        let comments = match comments {
            Some(threads) => {
                g.write_comments(threads)?;
                Some((comments_before, threads.to_vec()))
            }
            None => None,
        };
        Ok(self.push_agent_step(g, label, change, variables_before, comments))
    }

    /// `restoreRecords` of the variables and collections; the modes chosen since stay, and the
    /// page on screen is laid out again, as bound values follow their variables.
    fn put_back_variables(&mut self, g: &mut Graph, tables: &Tables) -> R<()> {
        g.will_change_variables()?;
        let active = g.vars().active_mode().clone();
        g.restore_variables(tables.clone());
        for (collection, mode) in active {
            let known = g
                .vars()
                .collections()
                .get(&collection)
                .is_some_and(|found| found.modes.iter().any(|one| one.mode_id == mode));
            if known {
                g.set_active_mode(collection, mode);
            }
        }
        let page = self.state.current_page_id.clone();
        if g.node(&page).is_some() {
            crate::layout::compute_all_layouts(&mut self.layout, g, Some(&page))?;
        }
        Ok(())
    }

    /// `replaceSubtree(ctx, rootId, snapshot)` (slots/history.ts:9).
    fn replace_subtree(g: &mut Graph, root_id: &JsString, snapshot: &Subtree) -> R<()> {
        let Some(root) = snapshot.0.get(root_id) else {
            return Ok(());
        };
        let Some(parent) = truthy_parent(root).cloned() else {
            return Ok(());
        };
        let index = g
            .node(&parent)
            .map(|p| child_ids(p).iter().position(|c| c == root_id));
        g.delete_node(root_id)?;
        restore_subtree(g, root, &parent, snapshot)?;
        if let Some(Some(at)) = index {
            g.insert_child_at(root_id, &parent, at as f64)?;
        }
        Ok(())
    }

    /// `apply(snapshots)` of `recordSubtreeEdit` (slots/history.ts:30).
    pub(super) fn apply_subtrees(
        &mut self,
        g: &mut Graph,
        step: &SubtreeStep,
        redo: bool,
    ) -> R<()> {
        let snapshots = if redo { &step.after } else { &step.before };
        for (root, snapshot) in step.roots.iter().zip(snapshots) {
            Self::replace_subtree(g, root, snapshot)?;
        }
        for root in &step.roots {
            self.run_layout_for_node(g, root)?;
        }
        self.request_render();
        Ok(())
    }

    /// `recordSubtreeEdit(ctx, label, rootIds, mutate)` (slots/history.ts:19).
    pub(crate) fn record_subtree_edit(
        &mut self,
        g: &mut Graph,
        label: &str,
        roots: &[JsString],
        mutate: impl FnOnce(&mut Self, &mut Graph) -> R<()>,
    ) -> R<()> {
        let before: Vec<Subtree> = roots.iter().map(|id| snapshot_subtree(g, id)).collect();
        mutate(self, g)?;
        let after: Vec<Subtree> = roots.iter().map(|id| snapshot_subtree(g, id)).collect();
        for root in roots {
            self.run_layout_for_node(g, root)?;
        }
        self.request_render();
        let step = Rc::new(SubtreeStep {
            roots: roots.to_vec(),
            before,
            after,
        });
        self.push(
            g,
            &JsString::from(label),
            Program::Run(Act::E4(super::Act::Subtrees(step.clone(), true))),
            Program::Run(Act::E4(super::Act::Subtrees(step, false))),
        );
        Ok(())
    }

    pub(super) fn run_change(&mut self, g: &mut Graph, change: &Change, side: Side) -> R<()> {
        self.restore_document_change(g, change, side, self.keeps_selection)
    }
}

/// Whether a node's field is the value `Field::Absent`.
#[allow(dead_code)]
fn is_absent<T>(field: &Field<T>) -> bool {
    matches!(field, Field::Absent)
}

#[cfg(test)]
mod tests {
    use scene_graph::scene::Delivery;

    use super::*;

    #[test]
    fn a_kept_selection_goes_with_its_step() {
        let mut next = 0;
        let ids = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let sink = Box::new(|delivery: &Delivery, _| match delivery {
            Delivery::Node(event) => note_event(event),
            _ => Ok(()),
        });
        let mut g = Graph::with_events_sink(ids, sink).expect("graph");
        let mut editor = Editor::new(&g).expect("editor");
        editor.keeps_selection = true;
        let page = editor.state.current_page_id.clone();
        let layer = g
            .create_node("RECTANGLE", &page, &Default::default())
            .expect("layer");
        editor.set_selected_ids(vec![layer.clone()]);
        editor
            .record_edit(&mut g, "Remove", false, false, |editor, g| {
                editor.set_selected_ids(Vec::new());
                g.delete_node(&layer)
            })
            .expect("edit");
        // Callbacks stay for as long as the editor lives; a step in the history does not.
        assert!(editor.custom_actions.is_empty());
        editor.undo_or_redo(&mut g, false).expect("undo");
        assert_eq!(editor.state.selected_ids, [layer]);
        editor.undo_or_redo(&mut g, true).expect("redo");
        assert!(editor.state.selected_ids.is_empty());
    }
}
