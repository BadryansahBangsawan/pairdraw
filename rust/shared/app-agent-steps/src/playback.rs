//! The document as it was after a step, on a copy of its own: the open document and its undo
//! history are not touched until the person asks to go back there.

use std::rc::Rc;

use core_editor::Editor;
use core_editor::e4::Change;
use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::scene::reading_copy::ReadingCopy;
use scene_graph::scene::variables::Tables;
use scene_graph::types::{JsString, SceneNode};

use crate::log::StepLog;

/// A moment of the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// Before the first step the log still knows.
    Start,
    /// After this step.
    Step(u64),
    /// As it is.
    Now,
}

/// The layers and variables that differ between two moments, as they are at the second one.
#[derive(Default)]
struct Path {
    layers: IndexMap<JsString, Option<Rc<SceneNode>>>,
    variables: Option<Rc<Tables>>,
}

impl StepLog {
    /// How many entries have happened at a moment; `None` for a step the log does not know.
    fn position(&self, moment: Moment) -> Option<u64> {
        match moment {
            Moment::Start => {
                let first = self.steps().next().map(|step| step.id);
                Some(first.unwrap_or_else(|| self.end()))
            }
            Moment::Step(id) => self.step(id).map(|step| step.id + 1),
            Moment::Now => Some(self.end()),
        }
    }

    /// What changes on the way from one position to another.
    fn path(&self, from: u64, to: u64) -> Path {
        let mut path = Path::default();
        let entry = |at: u64| {
            let at = usize::try_from(at.checked_sub(self.first)?).ok()?;
            self.entries.get(at)
        };
        let mut take = |at: u64, forward: bool| {
            let Some(entry) = entry(at) else { return };
            let delta = entry.delta();
            for one in &delta.layers {
                let state = if forward { &one.after } else { &one.before };
                path.layers.insert(one.id.clone(), state.clone());
            }
            if let Some((before, after)) = &delta.variables {
                path.variables = Some(Rc::clone(if forward { after } else { before }));
            }
        };
        if from < to {
            (from..to).for_each(|at| take(at, true));
        } else {
            (to..from).rev().for_each(|at| take(at, false));
        }
        path
    }
}

/// A copy of the document that moves between the moments of its steps.
pub struct Playback {
    graph: Graph,
    at: u64,
}

impl Playback {
    /// Starts at now. `copy` is a complete [`ReadingCopy`] of `g`, taken in slices when the
    /// document is large; `g` must not have changed since it began.
    pub fn open(log: &mut StepLog, g: &Graph, copy: ReadingCopy) -> Self {
        log.begin(g);
        let mut graph = copy.into_graph();
        graph.images = g.images.clone();
        graph.put_layers(None);
        Playback {
            graph,
            at: log.end(),
        }
    }

    /// The document at the moment shown.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// The graph to draw from: drawing measures positions, which it caches.
    pub fn graph_mut(&mut self) -> &mut Graph {
        &mut self.graph
    }

    /// Shows another moment. The answer is the layers that differ from the one shown before, for
    /// the caches of what draws them; `None` when the log does not know that step any more.
    pub fn show(&mut self, log: &StepLog, moment: Moment) -> Option<Vec<JsString>> {
        let to = log.position(moment)?;
        if self.at < log.first {
            return None;
        }
        let path = log.path(self.at, to);
        let ids = path.layers.keys().cloned().collect();
        self.graph.put_layers(
            path.layers
                .into_iter()
                .map(|(id, layer)| (id, layer.map(|layer| (*layer).clone()))),
        );
        if let Some(variables) = path.variables {
            self.graph.restore_variables((*variables).clone());
        }
        self.at = to;
        Some(ids)
    }
}

/// "Back to here": the open document becomes what it was at `moment`, as one undo step named
/// `label`. Returns whether anything changed; an error leaves the document as it was.
pub fn back_to(
    log: &mut StepLog,
    editor: &mut Editor,
    g: &mut Graph,
    moment: Moment,
    label: &str,
) -> Result<bool, String> {
    log.begin(g);
    let to = log
        .position(moment)
        .ok_or("This step is not in the list any more")?;
    let path = log.path(log.end(), to);
    let size = g.nodes().len() + path.layers.len();
    let change = {
        let after = |id: &JsString| match path.layers.get(id) {
            Some(layer) => layer.as_deref(),
            None => g.node(id),
        };
        let ids = path.layers.keys().cloned();
        Change::between(ids, &|id| g.node(id), &after, size)
    };
    editor
        .make_change(g, label, &change, path.variables.as_deref(), None)
        .map_err(|error| format!("{error:?}"))
}
