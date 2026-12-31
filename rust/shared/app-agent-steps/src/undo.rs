//! Taking steps back while everything done since stays.
//!
//! Every property a step changed is looked at on its own: when it still has the value the step
//! gave it, it gets the one from before; when somebody changed it since, theirs stays and the
//! answer says so. Steps are taken back newest first, on paper; the document then changes once,
//! as one undo step of the person.

use std::collections::{HashMap, HashSet};

use core_editor::Editor;
use core_editor::e4::Change;
use indexmap::IndexSet;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::comments::{COMMENTS, comment_threads_of, put_back_comments};
use scene_graph::scene::fields::{FIELD_NAMES, get, remove, set};
use scene_graph::scene::plugin_data::without_plugin_data;
use scene_graph::scene::variables::Tables;
use scene_graph::types::{Field, JsString, NodeField, SceneNode, Slot};

use crate::log::{Delta, Entry, StepLog};
use crate::{child_ids, kind, name, parent_id};

/// Who changed something after the step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum By {
    Person,
    /// The session of an agent.
    Agent(String),
}

/// What stayed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// The layer the step made: somebody changed it or put layers in it.
    Layer,
    /// One property, by its name in the document.
    Property(&'static str),
    /// Where the layer is, or its order among its neighbours.
    Place,
    /// The layer stays deleted: what it was in is gone.
    Deleted,
    /// A variable or collection.
    Variable,
}

/// Something a step did that was not taken back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The layer, or the variable.
    pub id: JsString,
    pub name: String,
    pub what: What,
    pub by: By,
}

/// What came of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Undone {
    /// Whether the document changed.
    pub changed: bool,
    pub kept: Vec<Kept>,
}

/// Properties that follow from others or only say where a value came from. They go back when they
/// can; that they stayed is not news to anybody.
const SILENT: [&str; 8] = [
    "source",
    "derivedLayout",
    "derivedTextGlyphs",
    "derivedTextHeight",
    "textPicture",
    "fillGeometry",
    "strokeGeometry",
    "instanceOverrides",
];

/// The document on paper: what is written lies over the real one.
struct Paper<'a> {
    g: &'a Graph,
    written: HashMap<JsString, Option<SceneNode>>,
}

impl Paper<'_> {
    fn get(&self, id: &JsString) -> Option<&SceneNode> {
        match self.written.get(id) {
            Some(layer) => layer.as_ref(),
            None => self.g.node(id),
        }
    }

    fn edit(&mut self, id: &JsString, edit: impl FnOnce(&mut SceneNode)) {
        let mut layer = match self.get(id) {
            Some(layer) => layer.clone(),
            None => return,
        };
        edit(&mut layer);
        self.written.insert(id.clone(), Some(layer));
    }

    fn children(&self, id: &JsString) -> Vec<JsString> {
        self.get(id)
            .map(|one| child_ids(one).to_vec())
            .unwrap_or_default()
    }

    fn set_children(&mut self, id: &JsString, children: Vec<JsString>) {
        if self.children(id) != children {
            self.edit(id, |one| one.child_ids = Field::Value(children));
        }
    }

    fn take_out(&mut self, parent: &JsString, id: &JsString) {
        let mut children = self.children(parent);
        children.retain(|one| one != id);
        self.set_children(parent, children);
    }

    /// Puts `id` in `parent`, after the neighbour it followed in `order`.
    fn put_in(&mut self, parent: &JsString, id: &JsString, order: &[JsString]) {
        let mut children = self.children(parent);
        children.retain(|one| one != id);
        let before = order
            .iter()
            .position(|one| one == id)
            .unwrap_or(order.len());
        let at = order[..before]
            .iter()
            .rev()
            .find_map(|one| children.iter().position(|child| child == one))
            .map_or(0, |at| at + 1);
        children.insert(at, id.clone());
        self.set_children(parent, children);
        let parent = parent.clone();
        self.edit(id, |one| one.parent_id = Field::Value(Some(parent)));
    }

    /// Whether the size and place of the layer come from a layout.
    fn is_laid_out(&self, layer: &SceneNode) -> bool {
        let flows = |one: &SceneNode| {
            one.layout_mode
                .value()
                .is_some_and(|mode| mode.as_str() != "NONE")
        };
        flows(layer)
            || kind(layer) == "TEXT"
            || parent_id(layer)
                .and_then(|parent| self.get(parent))
                .is_some_and(flows)
    }
}

/// Takes the steps `ids` back as one undo step named `label`. Steps that are undone already are
/// left out. An error leaves the document as it was.
pub fn undo_steps(
    log: &mut StepLog,
    editor: &mut Editor,
    g: &mut Graph,
    ids: &[u64],
    label: &str,
) -> Result<Undone, String> {
    let mut steps: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|id| {
            log.step(*id)
                .is_some_and(|step| step.changed && !step.is_undone(editor))
        })
        .collect();
    steps.sort_unstable_by(|a, b| b.cmp(a));
    steps.dedup();
    let (undone, entry) = change_back(log, editor, g, &steps, label, false)?;
    for id in &steps {
        if let (Some(step), Some(_)) = (log.step_mut(*id), entry) {
            step.taken_back = entry;
        }
    }
    Ok(undone)
}

/// Does what the step `id` did again, as one undo step named `label`, after it was undone or taken back. What
/// somebody changed since stays, as in [`undo_steps`].
pub fn redo_step(
    log: &mut StepLog,
    editor: &mut Editor,
    g: &mut Graph,
    id: u64,
    label: &str,
) -> Result<Undone, String> {
    if !log.step(id).is_some_and(|step| step.is_undone(editor)) {
        return Ok(Undone::default());
    }
    let (redone, entry) = change_back(log, editor, g, &[id], label, true)?;
    if let (Some(step), Some(_)) = (log.step_mut(id), entry) {
        step.entry = entry;
        step.taken_back = None;
    }
    Ok(redone)
}

/// Undoes the `steps`, newest first, or does them again: a step again is the way back from its undo. The answer has
/// the history entry it made.
fn change_back(
    log: &mut StepLog,
    editor: &mut Editor,
    g: &mut Graph,
    steps: &[u64],
    label: &str,
    again: bool,
) -> Result<(Undone, Option<u64>), String> {
    log.begin(g);

    let mut paper = Paper {
        g,
        written: HashMap::new(),
    };
    let mut variables: Option<Tables> = None;
    let mut comments = None;
    let mut kept = Vec::new();
    for id in steps {
        let Some(step) = log.step(*id) else { continue };
        let turned = again.then(|| step.delta.turned());
        let delta = turned.as_ref().unwrap_or(&step.delta);
        let mut left = Left::default();
        if let Some((before, after)) = comment_change(g, delta) {
            let now = comments.unwrap_or_else(|| g.comment_threads());
            comments = Some(put_back_comments(&now, &after, &before));
        }
        take_back(&mut paper, delta, &mut left);
        if let Some((before, after)) = &delta.variables {
            let now = variables.as_ref().unwrap_or_else(|| g.vars());
            let (tables, stayed) = now.without_change(before, after);
            variables = Some(tables);
            left.0
                .extend(stayed.into_iter().map(|id| (id, What::Variable)));
        }
        for (layer, what) in left.0 {
            let name = match what {
                What::Variable => variable_name(g.vars(), &layer),
                What::Deleted => delta
                    .layers
                    .iter()
                    .find(|one| one.id == layer)
                    .and_then(|one| one.before.as_deref().map(name))
                    .unwrap_or_default(),
                _ => paper.get(&layer).map(name).unwrap_or_default(),
            };
            let one = Kept {
                by: who_changed(log, *id, steps, &layer, &what),
                id: layer,
                name,
                what,
            };
            if !kept.contains(&one) {
                kept.push(one);
            }
        }
    }

    let written = paper.written;
    // One order for the same steps, whatever the map's.
    let ids: IndexSet<JsString> = steps
        .iter()
        .filter_map(|id| log.step(*id))
        .flat_map(|step| step.delta.layers.iter().map(|one| one.id.clone()))
        .chain({
            let mut rest: Vec<JsString> = written.keys().cloned().collect();
            rest.sort();
            rest
        })
        .filter(|id| written.contains_key(id))
        .collect();
    let size = g.nodes().len() + written.len();
    let change = {
        let after = |id: &JsString| match written.get(id) {
            Some(layer) => layer.as_ref(),
            None => g.node(id),
        };
        Change::between(ids, &|id| g.node(id), &after, size)
    };
    let changed = editor
        .make_change(g, label, &change, variables.as_ref(), comments.as_deref())
        .map_err(|error| format!("{error:?}"))?;
    let entry = changed.then(|| editor.undo.peek_undo(0.0).map(|entry| entry.id));
    Ok((Undone { changed, kept }, entry.flatten()))
}

/// The comment threads before and after a step that wrote in them.
fn comment_change(g: &Graph, delta: &Delta) -> Option<(Vec<JsValue>, Vec<JsValue>)> {
    let root = delta.layers.iter().find(|one| one.id == *g.root_id())?;
    let before = comment_threads_of(root.before.as_deref()?);
    let after = comment_threads_of(root.after.as_deref()?);
    (before != after).then_some((before, after))
}

/// What could not be taken back.
#[derive(Default)]
struct Left(Vec<(JsString, What)>);

impl Left {
    fn add(&mut self, id: &JsString, what: What) {
        self.0.push((id.clone(), what));
    }
}

fn take_back(paper: &mut Paper<'_>, delta: &Delta, left: &mut Left) {
    let before: HashMap<&JsString, &SceneNode> = delta
        .layers
        .iter()
        .filter_map(|one| Some((&one.id, one.before.as_deref()?)))
        .collect();
    let both = || {
        delta
            .layers
            .iter()
            .filter_map(|one| Some((&one.id, one.before.as_deref()?, one.after.as_deref()?)))
    };
    for (id, was, became) in both() {
        take_back_properties(paper, id, was, became, left);
    }
    bring_back_deleted(paper, delta, &before, left);
    for (id, was, became) in both() {
        let (Some(from), Some(to)) = (parent_id(was), parent_id(became)) else {
            continue;
        };
        let Some(now) = paper.get(id).and_then(parent_id).cloned() else {
            continue;
        };
        if from == to || now == *from {
            continue;
        }
        if now != *to || paper.get(from).is_none() {
            left.add(id, What::Place);
            continue;
        }
        let order = before
            .get(from)
            .map_or_else(|| paper.children(from), |one| child_ids(one).to_vec());
        paper.take_out(to, id);
        paper.put_in(from, id, &order);
    }
    for (id, was, became) in both() {
        take_back_order(paper, id, child_ids(was), child_ids(became), left);
    }
    remove_created(paper, delta, left);
}

fn take_back_properties(
    paper: &mut Paper<'_>,
    id: &JsString,
    was: &SceneNode,
    became: &SceneNode,
    left: &mut Left,
) {
    let Some(now) = paper.get(id) else {
        // Somebody deleted the layer since: that stays.
        return;
    };
    let laid_out = paper.is_laid_out(now);
    let mut fields = Vec::new();
    for name in FIELD_NAMES {
        if matches!(*name, "childIds" | "parentId" | "id") {
            continue;
        }
        // The document's comments go back on their own (`comment_change`).
        let read = |node| match get(node, name) {
            Some(NodeField::Plugindata(Slot::Value(entries))) => Some(NodeField::Plugindata(
                without_plugin_data(Some(&entries), &[COMMENTS.key])
                    .map_or(Slot::Value(entries), Slot::Value),
            )),
            field => field,
        };
        let (old, new) = (read(was), read(became));
        if old == new {
            continue;
        }
        let current = read(now);
        if current == new {
            fields.push((*name, old));
        } else if current != old
            && !SILENT.contains(name)
            && !(laid_out && matches!(*name, "x" | "y" | "width" | "height"))
        {
            left.add(id, What::Property(name));
        }
    }
    // The marks of what was edited go back with the last of the edits they stand for.
    if left
        .0
        .iter()
        .any(|(layer, what)| layer == id && matches!(what, What::Property(_)))
    {
        fields.retain(|(name, _)| *name != "source");
    }
    if !fields.is_empty() {
        paper.edit(id, |layer| {
            for (name, old) in fields {
                match old {
                    Some(field) => set(layer, field),
                    None => remove(layer, name),
                }
            }
        });
    }
}

/// Deleted layers come back where they were, those that hold others first.
fn bring_back_deleted(
    paper: &mut Paper<'_>,
    delta: &Delta,
    before: &HashMap<&JsString, &SceneNode>,
    left: &mut Left,
) {
    let mut waiting: Vec<(&JsString, &SceneNode)> = delta
        .layers
        .iter()
        .filter(|one| one.after.is_none())
        .filter_map(|one| Some((&one.id, one.before.as_deref()?)))
        .filter(|(id, _)| paper.get(id).is_none())
        .collect();
    loop {
        let count = waiting.len();
        waiting.retain(|(id, layer)| {
            let Some(parent) = parent_id(layer).filter(|parent| paper.get(parent).is_some()) else {
                return true;
            };
            let mut back = (*layer).clone();
            back.child_ids = Field::Value(Vec::new());
            paper.written.insert((*id).clone(), Some(back));
            let order = before
                .get(parent)
                .map_or_else(|| paper.children(parent), |one| child_ids(one).to_vec());
            paper.put_in(parent, id, &order);
            false
        });
        if waiting.len() == count {
            break;
        }
    }
    for (id, _) in waiting {
        left.add(id, What::Deleted);
    }
}

/// The step changed the order of layers that were there before and after it.
fn take_back_order(
    paper: &mut Paper<'_>,
    id: &JsString,
    was: &[JsString],
    became: &[JsString],
    left: &mut Left,
) {
    let stayed: HashSet<&JsString> = was.iter().filter(|one| became.contains(one)).collect();
    let only = |list: &[JsString]| -> Vec<JsString> {
        list.iter()
            .filter(|one| stayed.contains(one))
            .cloned()
            .collect()
    };
    let (was, became) = (only(was), only(became));
    if was == became || paper.get(id).is_none() {
        return;
    }
    let now = paper.children(id);
    let here = only(&now);
    let in_order = |order: &[JsString]| -> Vec<JsString> {
        order
            .iter()
            .filter(|one| here.contains(one))
            .cloned()
            .collect()
    };
    if here == in_order(&was) {
        return;
    }
    if here != in_order(&became) {
        left.add(id, What::Place);
        return;
    }
    let mut old = in_order(&was).into_iter();
    let children = now
        .into_iter()
        .map(|one| {
            if stayed.contains(&one) {
                old.next().unwrap_or(one)
            } else {
                one
            }
        })
        .collect();
    paper.set_children(id, children);
}

/// The layers the step made go, but for those somebody changed since or put others in.
fn remove_created(paper: &mut Paper<'_>, delta: &Delta, left: &mut Left) {
    let made: Vec<(&JsString, &SceneNode)> = delta
        .layers
        .iter()
        .filter(|one| one.before.is_none())
        .filter_map(|one| Some((&one.id, one.after.as_deref()?)))
        .filter(|(id, _)| paper.get(id).is_some())
        .collect();
    let mut going: HashSet<&JsString> = made
        .iter()
        .filter(|(id, became)| {
            paper
                .get(id)
                .is_some_and(|now| untouched(paper, now, became))
        })
        .map(|(id, _)| *id)
        .collect();
    loop {
        let count = going.len();
        let staying: Vec<&JsString> = going
            .iter()
            .copied()
            .filter(|id| {
                paper
                    .children(id)
                    .iter()
                    .any(|child| !going.contains(child))
            })
            .collect();
        for id in staying {
            going.remove(id);
        }
        if going.len() == count {
            break;
        }
    }
    for (id, _) in &made {
        if going.contains(id) {
            if let Some(parent) = paper.get(id).and_then(parent_id).cloned()
                && !going.contains(&parent)
            {
                paper.take_out(&parent, id);
            }
        } else {
            left.add(id, What::Layer);
        }
    }
    for id in going {
        paper.written.insert(id.clone(), None);
    }
}

/// Whether nobody changed a layer the step made, but for what a layout writes.
fn untouched(paper: &Paper<'_>, now: &SceneNode, became: &SceneNode) -> bool {
    let laid_out = paper.is_laid_out(now);
    FIELD_NAMES.iter().all(|name| {
        *name == "childIds"
            || SILENT.contains(name)
            || (laid_out && matches!(*name, "x" | "y" | "width" | "height"))
            || get(now, name) == get(became, name)
    })
}

/// Who changed it last after step `id`, leaving out the steps that are taken back too.
fn who_changed(log: &StepLog, id: u64, taken: &[u64], layer: &JsString, what: &What) -> By {
    let later = log.entries.iter().skip(
        usize::try_from(id.saturating_sub(log.first))
            .unwrap_or(usize::MAX)
            .saturating_add(1),
    );
    let touched = |delta: &Delta| match what {
        What::Variable => delta.variables.is_some(),
        What::Layer => delta.layers.iter().any(|one| {
            one.id == *layer
                || one
                    .after
                    .as_deref()
                    .and_then(parent_id)
                    .is_some_and(|parent| parent == layer)
        }),
        What::Property(name) => delta.layers.iter().any(|one| {
            one.id == *layer
                && match (&one.before, &one.after) {
                    (Some(before), Some(after)) => get(before, name) != get(after, name),
                    _ => true,
                }
        }),
        What::Place | What::Deleted => delta.layers.iter().any(|one| one.id == *layer),
    };
    let mut by = By::Person;
    for entry in later {
        match entry {
            Entry::Person(delta) if touched(delta) => by = By::Person,
            Entry::Step(step) if !taken.contains(&step.id) && touched(&step.delta) => {
                by = By::Agent(step.session.clone());
            }
            _ => {}
        }
    }
    by
}

fn variable_name(tables: &Tables, id: &JsString) -> String {
    let variable = tables.variables().get(id).map(|one| one.name.to_string());
    variable
        .or_else(|| tables.collections().get(id).map(|one| one.name.to_string()))
        .unwrap_or_default()
}
