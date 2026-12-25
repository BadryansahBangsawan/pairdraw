//! A document two parties work in: an agent whose calls the log watches, and a person.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use app_agent_steps::{Call, StepLog};
use core_editor::Editor;
use core_editor::e4::{Recording, note_event};
use scene_graph::scene::{Delivery, Flags, Graph, IdGen, Sink};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, SceneNode, Slot};
use serde_json::{Value, json};

pub struct Document {
    pub g: Graph,
    pub editor: Editor,
    pub log: StepLog,
    pub now: f64,
}

/// A graph whose edits can be recorded, as the app's is.
pub fn recorded_graph(prefix: &str) -> Graph {
    let (mut next, prefix) = (0, prefix.to_owned());
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        next += 1;
        format!("{prefix}:{next}")
    }));
    let sink: Sink = Box::new(|delivery: &Delivery, _: Flags| {
        if let Delivery::Node(event) = delivery {
            note_event(event)?;
        }
        Ok(())
    });
    Graph::with_events_sink(ids, sink).expect("a graph")
}

impl Document {
    pub fn new() -> Self {
        Self::of(recorded_graph("0"))
    }

    pub fn of(g: Graph) -> Self {
        let editor = Editor::new(&g).expect("an editor");
        Document {
            g,
            editor,
            log: StepLog::default(),
            now: 0.0,
        }
    }

    pub fn page(&self) -> JsString {
        self.g.get_pages(false)[0].clone()
    }

    /// One tool call of a session; the id of its step.
    pub fn agent_call<T>(
        &mut self,
        session: &str,
        tool: &str,
        args: Value,
        edit: impl FnOnce(&mut Graph) -> T,
    ) -> (Option<u64>, T) {
        self.now += 1000.0;
        self.log.begin(&self.g);
        let (made, entry) = self.edit(&format!("Agent: {tool}"), edit);
        let call = Call {
            session,
            tool,
            args: &args,
            result: None,
            at: self.now,
        };
        (self.log.finish(&self.g, call, entry), made)
    }

    /// A changing call of the agent "claude".
    pub fn agent<T>(&mut self, edit: impl FnOnce(&mut Graph) -> T) -> (u64, T) {
        let (step, made) = self.agent_call("claude", "batch_update", json!({}), edit);
        (step.expect("a step"), made)
    }

    pub fn person<T>(&mut self, edit: impl FnOnce(&mut Graph) -> T) -> T {
        self.edit("Edit", edit).0
    }

    fn edit<T>(&mut self, label: &str, edit: impl FnOnce(&mut Graph) -> T) -> (T, Option<u64>) {
        let variables = self.g.vars().clone();
        let recording = Recording::start(&self.g);
        let made = edit(&mut self.g);
        let change = recording.finish(&self.g);
        let pushed = self
            .editor
            .push_recorded_edit(&mut self.g, label, change, variables);
        let entry = self.editor.undo.peek_undo(0.0).map(|entry| entry.id);
        (made, entry.filter(|_| pushed))
    }

    pub fn node(&self, id: &JsString) -> &SceneNode {
        self.g.node(id).expect("the layer")
    }

    pub fn layers(&self) -> Vec<(JsString, SceneNode)> {
        layers(&self.g)
    }
}

/// Every layer, by id: the order they are stored in says nothing.
pub fn layers(g: &Graph) -> Vec<(JsString, SceneNode)> {
    let mut all: Vec<(JsString, SceneNode)> = g
        .nodes()
        .map(|node| (node.id.value().expect("an id").clone(), node.clone()))
        .collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

pub fn text(value: &str) -> Slot<JsString> {
    Slot::Value(JsString::from(value))
}

pub fn make(g: &mut Graph, kind: &str, parent: &JsString, name: &str) -> JsString {
    let fields = NodePatch(vec![
        NodeField::Name(text(name)),
        NodeField::Width(Slot::Value(100.0)),
        NodeField::Height(Slot::Value(50.0)),
    ]);
    g.create_node(kind, parent, &fields).expect("a layer")
}

pub fn set(g: &mut Graph, id: &JsString, field: NodeField) {
    g.update_node(id, NodePatch(vec![field])).expect("updates");
}

pub fn set_x(g: &mut Graph, id: &JsString, x: f64) {
    set(g, id, NodeField::X(Slot::Value(x)));
}

pub fn set_opacity(g: &mut Graph, id: &JsString, opacity: f64) {
    set(g, id, NodeField::Opacity(Slot::Value(opacity)));
}

pub fn rename(g: &mut Graph, id: &JsString, name: &str) {
    set(g, id, NodeField::Name(text(name)));
}

pub fn number(field: &Field<f64>) -> f64 {
    *field.value().expect("a number")
}

pub fn name(node: &SceneNode) -> String {
    node.name.value().expect("a name").to_string()
}

pub fn children(g: &Graph, id: &JsString) -> Vec<JsString> {
    let node = g.node(id).expect("the parent");
    node.child_ids.value().cloned().unwrap_or_default()
}

pub fn child_names(g: &Graph, id: &JsString) -> Vec<String> {
    children(g, id)
        .iter()
        .map(|id| name(g.node(id).expect("the child")))
        .collect()
}
