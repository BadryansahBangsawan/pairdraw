//! The Rust port of `core.ts`: the S1 parity driver over the typed graph of
//! `scene_graph::scene`. It reads a JSON op list, applies each op to a fresh graph, and writes
//! `{"results","events","rootId","state","nodes"}` exactly as `runGraphScript` does.

#![forbid(unsafe_code)]

mod encode;
mod ops;

use std::cell::RefCell;
use std::rc::Rc;

use js_json::Json;
use scene_graph::scene::{Delivery, Flags, Graph, IdGen, NodeEvent};

use self::encode::{enc_parent, enc_patch, enc_str, flags_text};
use self::ops::Ctx;

/// The node events of `onNodeEvents`, in subscription order (`NODE_EVENTS`).
const NODE_EVENTS: [&str; 6] = [
    "created",
    "updated",
    "previewUpdated",
    "deleted",
    "reparented",
    "reordered",
];
/// The change hooks of `observeNodeChanges` (`CHANGE_HOOKS`).
const CHANGE_HOOKS: [&str; 5] = ["before", "created", "beforeVariables", "pause", "resume"];

/// What a listener the script holds listens to.
enum Kind {
    Events(Vec<String>),
    Changes(u64, Vec<String>),
}

struct Listener {
    name: String,
    kind: Kind,
    throws: Option<String>,
}

/// The listeners and the events they received; the graph's sink writes here.
#[derive(Default)]
struct Listeners {
    list: Vec<Listener>,
    events: Vec<String>,
}

impl Listeners {
    /// `deliver(listener, event, args, throws)` (core.ts:224).
    fn send(
        &mut self,
        at: usize,
        event: &str,
        args: &[String],
        flags: Flags,
    ) -> Result<(), String> {
        let Some(listener) = self.list.get(at) else {
            return Ok(());
        };
        let mut line = format!(
            "[{},{},{}",
            enc_str(&listener.name),
            enc_str(event),
            enc_str(&flags_text(flags))
        );
        for arg in args {
            line.push(',');
            line.push_str(arg);
        }
        line.push(']');
        self.events.push(line);
        if listener.throws.as_deref() == Some(event) {
            return Err(format!(
                "Error: listener {} threw on {event}",
                listener.name
            ));
        }
        Ok(())
    }

    fn observer(&self, id: u64) -> Option<(usize, &Vec<String>)> {
        self.list
            .iter()
            .enumerate()
            .find_map(|(at, l)| match &l.kind {
                Kind::Changes(o, hooks) if *o == id => Some((at, hooks)),
                _ => None,
            })
    }

    fn change_hook(
        &mut self,
        observer: u64,
        hook: &str,
        args: &[String],
        flags: Flags,
    ) -> Result<(), String> {
        let Some((at, hooks)) = self.observer(observer) else {
            return Ok(());
        };
        if !hooks.iter().any(|h| h == hook) {
            return Ok(());
        }
        self.send(at, hook, args, flags)
    }

    /// One delivery of the graph, to the script's listeners in their order.
    fn receive(&mut self, delivery: &Delivery, flags: Flags) -> Result<(), String> {
        match delivery {
            Delivery::Node(event) => {
                let (name, args) = node_event(event);
                let targets: Vec<usize> = self
                    .list
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| matches!(&l.kind, Kind::Events(events) if events.iter().any(|e| e == name)))
                    .map(|(at, _)| at)
                    .collect();
                for at in targets {
                    self.send(at, name, &args, flags)?;
                }
                Ok(())
            }
            Delivery::Before { observer, node } => self.change_hook(
                *observer,
                "before",
                &[scene_graph::types::encode_node(node)],
                flags,
            ),
            Delivery::ObserverCreated { observer, id } => {
                self.change_hook(*observer, "created", &[encode::enc_id_field(id)], flags)
            }
            Delivery::BeforeVariables { observer } => {
                self.change_hook(*observer, "beforeVariables", &[], flags)
            }
            Delivery::PreviewBefore { id, changes } => {
                let mut line = format!(
                    "[\"preview\",\"beforeUpdate\",{}",
                    enc_str(&flags_text(flags))
                );
                line.push(',');
                line.push_str(&encode::enc_id_field(id));
                line.push(',');
                line.push_str(&enc_patch(changes));
                line.push(']');
                self.events.push(line);
                Ok(())
            }
        }
    }
}

/// A node event's name and encoded arguments.
fn node_event(event: &NodeEvent) -> (&'static str, Vec<String>) {
    use encode::{enc_js, enc_num};
    match event {
        NodeEvent::Created(node) => ("created", vec![scene_graph::types::encode_node(node)]),
        NodeEvent::Updated(id, changes) => ("updated", vec![enc_js(id), enc_patch(changes)]),
        NodeEvent::PreviewUpdated(id, changes) => {
            ("previewUpdated", vec![enc_js(id), enc_patch(changes)])
        }
        NodeEvent::Deleted(id, parent) => ("deleted", vec![enc_js(id), enc_parent(parent)]),
        NodeEvent::Reparented(id, old, new) => {
            ("reparented", vec![enc_js(id), enc_parent(old), enc_js(new)])
        }
        NodeEvent::Reordered(id, parent, index, previous) => (
            "reordered",
            vec![
                enc_js(id),
                enc_js(parent),
                enc_num(*index),
                enc_parent(previous),
            ],
        ),
    }
}

/// A fresh graph with the counter generator, "main" on every node event and "recorder" on every
/// change hook (core.ts:211).
fn fresh() -> Result<(Graph, Rc<RefCell<Listeners>>), String> {
    let listeners = Rc::new(RefCell::new(Listeners::default()));
    let sink_listeners = Rc::clone(&listeners);
    let mut counter = 0u64;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("0:{counter}")
    }));
    let sink = Box::new(move |delivery: &Delivery, flags: Flags| {
        sink_listeners.borrow_mut().receive(delivery, flags)
    });
    let mut graph = Graph::with_sink(ids, sink, Rc::new(RefCell::new(Vec::new())))?;
    let recorder = graph.observe_node_changes();
    let mut list = listeners.borrow_mut();
    list.list.push(Listener {
        name: "main".into(),
        kind: Kind::Events(own(&NODE_EVENTS)),
        throws: None,
    });
    list.list.push(Listener {
        name: "recorder".into(),
        kind: Kind::Changes(recorder, own(&CHANGE_HOOKS)),
        throws: None,
    });
    drop(list);
    Ok((graph, listeners))
}

fn own(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// Port of `runGraphScript` (`core.ts:596`).
pub fn run_graph_script(script: String) -> Result<String, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(Json::Arr(list)) = &parsed else {
        return Ok(r#"{"error":"script is not a JSON list"}"#.to_owned());
    };
    let (mut graph, listeners) = fresh()?;
    let mut ctx = Ctx {
        results: Vec::new(),
        listeners,
        imported: Rc::new(RefCell::new(0)),
    };
    for op in list {
        let _ = ctx.run_one(&mut graph, op, false);
    }
    Ok(ctx.output(&graph))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_script_that_is_not_a_list() {
        assert_eq!(
            run_graph_script("{}".into()),
            Ok(r#"{"error":"script is not a JSON list"}"#.to_owned())
        );
    }

    #[test]
    fn runs_an_empty_script() {
        let out = run_graph_script("[]".into()).unwrap_or_default();
        assert!(out.starts_with(
            r#"{"results":[],"events":[],"rootId":"0:1","state":{"positionPreviewVersion":0"#
        ));
    }

    #[test]
    fn records_a_created_node_and_its_parent_change() {
        let out = run_graph_script(
            r#"[{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"x":5}}]"#.into(),
        )
        .unwrap_or_default();
        assert!(out.contains(r#"{"ok":"0:3"}"#));
        assert!(out.contains(r#"["recorder","before","","#));
        assert!(out.contains(r#"["main","created","",{"#));
    }

    #[test]
    fn a_nested_error_ends_its_scope() {
        let out = run_graph_script(r#"[{"op":"withLayoutMutations","ops":[{"op":"throw","message":"stop"},{"op":"getPages"}]}]"#.into())
            .unwrap_or_default();
        assert!(out.starts_with(r#"{"results":[{"error":"Error: stop"},{"error":"Error: stop"}]"#));
    }
}
