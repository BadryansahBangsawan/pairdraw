//! The steps of a document, and what changed in each.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use app_presence::tools::{Work, call_kind, touched_layers};
use core_editor::Editor;
use scene_graph::scene::Graph;
use scene_graph::scene::undo::EntryState;
use scene_graph::scene::variables::Tables;
use scene_graph::types::{JsString, SceneNode};
use serde_json::Value;

use crate::{kind, name, parent_id};

/// The entries kept per document, steps and the person's edits between them. The oldest go first.
pub const MAX_ENTRIES: usize = 2_000;

/// A layer before and after; `None` where it did not exist.
#[derive(Clone)]
pub(crate) struct LayerChange {
    pub id: JsString,
    pub before: Option<Rc<SceneNode>>,
    pub after: Option<Rc<SceneNode>>,
}

/// What differs between two moments of the document.
#[derive(Clone, Default)]
pub(crate) struct Delta {
    pub layers: Vec<LayerChange>,
    pub variables: Option<(Rc<Tables>, Rc<Tables>)>,
}

impl Delta {
    /// The change the other way round.
    pub(crate) fn turned(&self) -> Self {
        let layers = self.layers.iter();
        Delta {
            layers: layers
                .map(|one| LayerChange {
                    id: one.id.clone(),
                    before: one.after.clone(),
                    after: one.before.clone(),
                })
                .collect(),
            variables: (self.variables.as_ref())
                .map(|(before, after)| (Rc::clone(after), Rc::clone(before))),
        }
    }

    fn is_empty(&self) -> bool {
        self.layers.is_empty() && self.variables.is_none()
    }
}

/// What a step did, for its line in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Made,
    /// Put pictures in.
    Placed,
    Wrote,
    Changed,
    Moved,
    Removed,
    Read,
}

/// What a step was about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subject {
    /// The names of the layers, at most three.
    pub names: Vec<String>,
    /// Their type when they all have the same one, such as `FRAME`.
    pub kind: Option<&'static str>,
    pub count: usize,
    /// The top frame they are in.
    pub inside: Option<String>,
}

/// One step of an agent.
#[derive(Clone)]
pub struct Step {
    pub id: u64,
    /// The MCP session that made it.
    pub session: String,
    pub tool: String,
    pub verb: Verb,
    pub subject: Subject,
    pub at: f64,
    /// The layers it changed or read, those it was about first.
    pub layers: Vec<JsString>,
    pub page: Option<JsString>,
    /// Whether it changed the document; a step that only read has nothing to take back.
    pub changed: bool,
    pub(crate) delta: Delta,
    /// Its entry in the document's undo history.
    pub(crate) entry: Option<u64>,
    /// The entry of the undo that took it back on its own.
    pub(crate) taken_back: Option<u64>,
}

impl Step {
    /// The step in English, such as "Placed 2 items" or "Made the frame Checkout".
    pub fn name(&self) -> String {
        let verb = match self.verb {
            Verb::Made => "Made",
            Verb::Placed => "Placed",
            Verb::Wrote => "Wrote",
            Verb::Changed => "Changed",
            Verb::Moved => "Moved",
            Verb::Removed => "Removed",
            Verb::Read => "Read",
        };
        let Subject {
            names, kind, count, ..
        } = &self.subject;
        match (names.as_slice(), count) {
            (_, 0) if self.verb == Verb::Read => "Read the page".to_owned(),
            (_, 0) => format!("{verb} the document's settings"),
            ([one], 1) => match kind {
                Some("FRAME") => format!("{verb} the frame {one}"),
                Some("COMPONENT") => format!("{verb} the component {one}"),
                _ => format!("{verb} {one}"),
            },
            ([one, two], 2) => format!("{verb} {one} and {two}"),
            (_, count) => format!("{verb} {count} items"),
        }
    }

    /// Where it happened: the top frame it is in.
    pub fn detail(&self) -> Option<&str> {
        self.subject.inside.as_deref()
    }

    /// How many layers it made, those inside others too.
    pub fn made(&self) -> usize {
        let layers = self.delta.layers.iter();
        layers.filter(|one| one.before.is_none()).count()
    }

    /// Whether its work is out of the document now: taken back on its own, or undone in the
    /// document's history.
    pub fn is_undone(&self, editor: &Editor) -> bool {
        // An entry nobody can find any more is past the end of the history, unless it was undone then.
        let undone = |entry: u64| {
            editor.undo.state_of(entry) == Some(EntryState::Undone)
                || editor.undo.was_dropped(entry)
        };
        self.entry.is_some_and(undone) || self.taken_back.is_some_and(|entry| !undone(entry))
    }
}

pub(crate) enum Entry {
    /// What the person did, or anybody who is not an agent.
    Person(Delta),
    Step(Box<Step>),
}

impl Entry {
    pub(crate) fn delta(&self) -> &Delta {
        match self {
            Entry::Person(delta) => delta,
            Entry::Step(step) => &step.delta,
        }
    }
}

/// A tool call that ended.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub session: &'a str,
    pub tool: &'a str,
    pub args: &'a Value,
    pub result: Option<&'a Value>,
    pub at: f64,
}

/// The steps agents made in one document, oldest first. It is empty and costs nothing until the
/// first call of an agent; from then on it holds a copy of the layers.
#[derive(Default)]
pub struct StepLog {
    /// The document as the log saw it last.
    seen: Option<Seen>,
    pub(crate) entries: VecDeque<Entry>,
    /// The number of the first entry; numbers go on when old ones are dropped.
    pub(crate) first: u64,
}

struct Seen {
    layers: HashMap<JsString, Rc<SceneNode>>,
    variables: Rc<Tables>,
}

impl StepLog {
    /// The steps, oldest first.
    pub fn steps(&self) -> impl DoubleEndedIterator<Item = &Step> {
        self.entries.iter().filter_map(|entry| match entry {
            Entry::Step(step) => Some(&**step),
            Entry::Person(_) => None,
        })
    }

    pub fn step(&self, id: u64) -> Option<&Step> {
        match self
            .entries
            .get(usize::try_from(id.checked_sub(self.first)?).ok()?)?
        {
            Entry::Step(step) => Some(step),
            Entry::Person(_) => None,
        }
    }

    pub(crate) fn step_mut(&mut self, id: u64) -> Option<&mut Step> {
        let at = usize::try_from(id.checked_sub(self.first)?).ok()?;
        match self.entries.get_mut(at)? {
            Entry::Step(step) => Some(step),
            Entry::Person(_) => None,
        }
    }

    /// The number the next entry gets.
    pub(crate) fn end(&self) -> u64 {
        self.first + self.entries.len() as u64
    }

    /// Before a tool call runs: what happened since the last one was not an agent's.
    pub fn begin(&mut self, g: &Graph) {
        let delta = self.look(g);
        if !delta.is_empty() {
            self.push(Entry::Person(delta));
        }
    }

    /// After the call, and after its edit went into the undo history: `entry` is the id of that
    /// history entry. The answer is the step, when the call was one: it changed something or it
    /// read layers. A run of readings of one agent is one step.
    pub fn finish(&mut self, g: &Graph, call: Call<'_>, entry: Option<u64>) -> Option<u64> {
        let delta = self.look(g);
        let changed = !delta.is_empty();
        if call.tool == "history" {
            // An agent that undoes its last step: that step says so itself, and there is no new
            // one to take back.
            if changed {
                self.push(Entry::Person(delta));
            }
            return None;
        }
        let work = call_kind(call.tool, call.args).map(|(work, _)| work);
        let mut layers: Vec<JsString> = touched_layers(call.tool, call.args, call.result)
            .iter()
            .map(|id| JsString::from(id.as_str()))
            .filter(|id| {
                g.node(id)
                    .is_some_and(|node| kind(node) != "CANVAS" && parent_id(node).is_some())
            })
            .collect();
        if !changed {
            if layers.is_empty() || !matches!(work, Some(Work::Reads | Work::Plans)) {
                return None;
            }
            if let Some(Entry::Step(last)) = self.entries.back_mut()
                && !last.changed
                && last.session == call.session
            {
                for id in layers {
                    if !last.layers.contains(&id) {
                        last.layers.push(id);
                    }
                }
                last.at = call.at;
                last.subject = subject(g, &last.layers);
                return Some(last.id);
            }
        }
        let (verb, about) = if changed {
            describe(&delta, work, &layers)
        } else {
            (Verb::Read, layers.clone())
        };
        let subject = if verb == Verb::Removed {
            removed_subject(g, &delta, &about)
        } else {
            subject(g, &about)
        };
        let page = about
            .iter()
            .chain(&layers)
            .find_map(|id| g.page_of(id))
            .or_else(|| {
                let gone = delta.layers.iter().filter_map(|one| one.before.as_ref());
                gone.filter_map(|node| parent_id(node))
                    .find_map(|parent| g.page_of(parent))
            });
        // Pages and the document itself are where it worked, not what it worked on.
        let changed_ids = delta
            .layers
            .iter()
            .filter(|one| {
                let node = one.after.as_ref().or(one.before.as_ref());
                node.is_some_and(|node| !matches!(kind(node), "CANVAS" | "DOCUMENT"))
            })
            .map(|one| &one.id);
        let mut all = about;
        let mut known: HashSet<JsString> = all.iter().cloned().collect();
        for id in layers.drain(..).chain(changed_ids.cloned()) {
            if known.insert(id.clone()) {
                all.push(id);
            }
        }
        let id = self.end();
        self.push(Entry::Step(Box::new(Step {
            id,
            session: call.session.to_owned(),
            tool: call.tool.to_owned(),
            verb,
            subject,
            at: call.at,
            layers: all,
            page,
            changed,
            delta,
            entry: entry.filter(|_| changed),
            taken_back: None,
        })));
        Some(id)
    }

    fn push(&mut self, entry: Entry) {
        self.entries.push_back(entry);
        while self.entries.len() > MAX_ENTRIES {
            self.entries.pop_front();
            self.first += 1;
        }
    }

    /// Compares the document with how the log saw it last, and remembers it as it is now. The
    /// first look only remembers.
    fn look(&mut self, g: &Graph) -> Delta {
        let mut delta = Delta::default();
        let Some(seen) = &mut self.seen else {
            self.seen = Some(Seen {
                layers: g
                    .nodes()
                    .filter_map(|node| Some((node.id.value()?.clone(), Rc::new(node.clone()))))
                    .collect(),
                variables: Rc::new(g.vars().clone()),
            });
            return delta;
        };
        for node in g.nodes() {
            let Some(id) = node.id.value() else { continue };
            match seen.layers.get_mut(id) {
                Some(was) if **was == *node => {}
                Some(was) => {
                    let now = Rc::new(node.clone());
                    delta.layers.push(LayerChange {
                        id: id.clone(),
                        before: Some(std::mem::replace(was, Rc::clone(&now))),
                        after: Some(now),
                    });
                }
                None => {
                    let now = Rc::new(node.clone());
                    seen.layers.insert(id.clone(), Rc::clone(&now));
                    delta.layers.push(LayerChange {
                        id: id.clone(),
                        before: None,
                        after: Some(now),
                    });
                }
            }
        }
        if seen.layers.len() > g.nodes().len() {
            seen.layers.retain(|id, was| {
                let stays = g.node(id).is_some();
                if !stays {
                    delta.layers.push(LayerChange {
                        id: id.clone(),
                        before: Some(Rc::clone(was)),
                        after: None,
                    });
                }
                stays
            });
        }
        if seen.variables.variables() != g.vars().variables()
            || seen.variables.collections() != g.vars().collections()
        {
            let now = Rc::new(g.vars().clone());
            let was = std::mem::replace(&mut seen.variables, Rc::clone(&now));
            delta.variables = Some((was, now));
        }
        delta
    }
}

/// What a change did and the layers it is about.
fn describe(delta: &Delta, work: Option<Work>, named: &[JsString]) -> (Verb, Vec<JsString>) {
    let created: Vec<&LayerChange> = delta
        .layers
        .iter()
        .filter(|one| one.before.is_none())
        .collect();
    let deleted: Vec<&LayerChange> = delta
        .layers
        .iter()
        .filter(|one| one.after.is_none())
        .collect();
    // The topmost ones: a frame, not each layer in it.
    let top = |list: &[&LayerChange]| -> Vec<JsString> {
        let ids: HashSet<&JsString> = list.iter().map(|one| &one.id).collect();
        list.iter()
            .filter(|one| {
                let node = one.after.as_ref().or(one.before.as_ref());
                node.and_then(|node| parent_id(node))
                    .is_none_or(|parent| !ids.contains(parent))
            })
            .map(|one| one.id.clone())
            .collect()
    };
    if !created.is_empty() {
        let verb = if work == Some(Work::Places) {
            Verb::Placed
        } else {
            Verb::Made
        };
        return (verb, top(&created));
    }
    if !deleted.is_empty() {
        return (Verb::Removed, top(&deleted));
    }
    let changed = || delta.layers.iter().filter(|one| one.after.is_some());
    let named: Vec<JsString> = named
        .iter()
        .filter(|id| changed().any(|one| one.id == **id))
        .cloned()
        .collect();
    let about = if named.is_empty() {
        changed().map(|one| one.id.clone()).collect()
    } else {
        named
    };
    let verb = match work {
        Some(Work::Places) => Verb::Placed,
        Some(Work::Writes) if !delta.layers.is_empty() => Verb::Wrote,
        _ if !about.is_empty() && changed().all(only_moved) => Verb::Moved,
        _ => Verb::Changed,
    };
    (verb, about)
}

/// Whether nothing but the place of a layer changed.
fn only_moved(one: &LayerChange) -> bool {
    let (Some(before), Some(after)) = (&one.before, &one.after) else {
        return false;
    };
    let mut moved = (**before).clone();
    moved.x = after.x.clone();
    moved.y = after.y.clone();
    moved.parent_id = after.parent_id.clone();
    moved.child_ids = after.child_ids.clone();
    moved.source = after.source.clone();
    moved == **after
}

fn subject(g: &Graph, ids: &[JsString]) -> Subject {
    let nodes: Vec<&SceneNode> = ids
        .iter()
        .filter_map(|id| g.node(id))
        .filter(|node| !matches!(kind(node), "CANVAS" | "DOCUMENT"))
        .collect();
    subject_of(g, &nodes)
}

fn removed_subject(g: &Graph, delta: &Delta, ids: &[JsString]) -> Subject {
    let nodes: Vec<&SceneNode> = delta
        .layers
        .iter()
        .filter(|one| ids.contains(&one.id))
        .filter_map(|one| one.before.as_deref())
        .collect();
    subject_of(g, &nodes)
}

fn subject_of(g: &Graph, nodes: &[&SceneNode]) -> Subject {
    let first = nodes.first();
    let same = first
        .map(|node| kind(node))
        .filter(|one| nodes.iter().all(|node| kind(node) == *one));
    Subject {
        names: nodes.iter().take(3).map(|node| name(node)).collect(),
        kind: same,
        count: nodes.len(),
        inside: first.and_then(|node| top_frame(g, node)),
    }
}

/// The name of the outermost layer around `node`, when there is one.
fn top_frame(g: &Graph, node: &SceneNode) -> Option<String> {
    let mut top = None;
    let mut parent = parent_id(node).and_then(|id| g.node(id));
    while let Some(one) = parent {
        if matches!(kind(one), "CANVAS" | "DOCUMENT") {
            break;
        }
        top = Some(one);
        parent = parent_id(one).and_then(|id| g.node(id));
    }
    top.map(name)
}
