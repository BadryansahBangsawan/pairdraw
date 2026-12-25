//! A copy of a graph another thread can read. A [`Graph`] holds listeners and stays on the thread
//! that made it; the copy takes the layers and variables alone, a slice of them at a time.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use super::Graph;
use super::variables::Tables;
use crate::types::{JsString, SceneNode};

/// Layers copied between two looks at the clock.
const STEP: usize = 32;

pub struct ReadingCopy {
    nodes: Vec<(JsString, SceneNode)>,
    root_id: JsString,
    vars: Tables,
    document_kind: JsString,
    document_color_space: JsString,
}

impl ReadingCopy {
    /// Begins a copy of `graph`, without its layers.
    pub fn start(graph: &Graph) -> Self {
        Self {
            nodes: Vec::with_capacity(graph.nodes.len()),
            root_id: graph.root_id.clone(),
            vars: graph.vars.clone(),
            document_kind: graph.document_kind.clone(),
            document_color_space: graph.document_color_space.clone(),
        }
    }

    /// Copies layers for about `budget`; whether all are copied now. `graph` must not have changed
    /// since the copy began.
    pub fn take(&mut self, graph: &Graph, budget: Duration) -> bool {
        let start = Instant::now();
        while self.nodes.len() < graph.nodes.len() {
            let rest = graph.nodes.iter().skip(self.nodes.len()).take(STEP);
            self.nodes
                .extend(rest.map(|(id, node)| (id.clone(), node.clone())));
            if start.elapsed() >= budget {
                break;
            }
        }
        self.nodes.len() == graph.nodes.len()
    }

    /// The copy as a graph for reading.
    pub fn into_graph(self) -> Graph {
        Graph {
            nodes: self.nodes.into_iter().collect(),
            root_id: self.root_id,
            vars: self.vars,
            document_kind: self.document_kind,
            document_color_space: self.document_color_space,
            ..Graph::placeholder()
        }
    }
}

impl Graph {
    /// Puts layers into a copy as another moment of the document had them: `None` takes one out.
    /// Nothing is delivered or recorded; the lists of instances and connectors are read again.
    pub fn put_layers(&mut self, layers: impl IntoIterator<Item = (JsString, Option<SceneNode>)>) {
        let mut gone = HashSet::new();
        for (id, layer) in layers {
            match layer {
                Some(layer) => {
                    gone.remove(&id);
                    self.nodes.insert(id, layer);
                }
                None => {
                    gone.insert(id);
                }
            }
        }
        let mut nodes = std::mem::take(&mut self.nodes);
        if !gone.is_empty() {
            nodes.retain(|id, _| !gone.contains(id));
        }
        self.replace_nodes(nodes, self.root_id.clone());
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::types::NodePatch;

    #[test]
    fn a_copy_taken_in_slices_reads_the_same_on_another_thread() {
        let mut next = 0;
        let ids = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let mut graph = Graph::new(ids).expect("graph");
        let page = graph.get_pages(false)[0].clone();
        for _ in 0..100 {
            graph
                .create_node("FRAME", &page, &NodePatch(Vec::new()))
                .expect("node");
        }
        let mut copy = ReadingCopy::start(&graph);
        let mut turns = 1;
        while !copy.take(&graph, Duration::ZERO) {
            turns += 1;
        }
        assert!(turns > 1, "the copy pauses when its time is up");
        let copied = std::thread::spawn(move || {
            let graph = copy.into_graph();
            let page = graph.get_pages(false)[0].clone();
            let children = graph.node(&page).expect("page").child_ids.clone();
            (graph.nodes.into_iter().collect::<Vec<_>>(), children)
        })
        .join()
        .expect("thread");
        assert_eq!(copied.0.len(), graph.nodes.len());
        assert!(
            copied
                .0
                .iter()
                .zip(&graph.nodes)
                .all(|(copy, node)| (&copy.0, &copy.1) == node)
        );
        assert_eq!(copied.1, graph.node(&page).expect("page").child_ids);
    }
}
