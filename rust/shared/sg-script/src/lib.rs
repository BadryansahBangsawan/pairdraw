//! The scene-graph parity script interpreter: the Rust side of
//! `rust/parity/scene-graph/core.ts`. It reads a JSON op list, applies each op to a fresh
//! `scene_graph::scene::Graph`, and writes `{"results","events","rootId","state","nodes"}`
//! exactly as `runGraphScript` does.
//!
//! Slice drivers (S2, S3, S5) reuse every S1 op and add their own through one [`ExtraOps`]
//! function, the counterpart of `runGraphScriptWith(script, extraOps)` in `core.ts`.

#![forbid(unsafe_code)]

pub mod encode;
mod ops;

pub use ops::{ExtraOps, Op, RecordCheck, RecordedEvent, RecorderLog, Script, no_extra_ops, read};

use std::cell::RefCell;
use std::rc::Rc;

use js_json::Json;
use scene_graph::scene::{Delivery, Flags, Graph, IdGen, NodeEvent};
use scene_graph::types::JsString;

use self::encode::{enc_js, enc_parent, enc_patch, enc_str, flags_text};

/// The node events of `onNodeEvents`, in subscription order (`NODE_EVENTS`).
pub(crate) const NODE_EVENTS: [&str; 6] = [
    "created",
    "updated",
    "previewUpdated",
    "deleted",
    "reparented",
    "reordered",
];
/// The change hooks of `observeNodeChanges` (`CHANGE_HOOKS`).
pub(crate) const CHANGE_HOOKS: [&str; 5] =
    ["before", "created", "beforeVariables", "pause", "resume"];

/// What a listener the script holds listens to.
pub(crate) enum Kind {
    Events(Vec<String>),
    Changes(u64, Vec<String>),
    /// A slice's recorder ([`Script::record_node_events`]): it keeps the node events it receives
    /// in log `log`, writes no event line, and has no name a script can claim or unsubscribe.
    Record {
        events: Vec<String>,
        log: usize,
        check: RecordCheck,
    },
}

pub(crate) struct Listener {
    name: JsString,
    kind: Kind,
    throws: Option<String>,
}

/// The listeners and the events they received; the graph's sink writes here.
#[derive(Default)]
pub(crate) struct Listeners {
    list: Vec<Listener>,
    events: Vec<String>,
    /// The recorders' logs, by the index [`Script::record_node_events`] returned.
    logs: Vec<Vec<RecordedEvent>>,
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
            enc_js(&listener.name),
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
                    .filter(|(_, l)| match &l.kind {
                        Kind::Events(events) | Kind::Record { events, .. } => {
                            events.iter().any(|e| e == name)
                        }
                        Kind::Changes(..) => false,
                    })
                    .map(|(at, _)| at)
                    .collect();
                for at in targets {
                    if let Some(Kind::Record { log, check, .. }) =
                        self.list.get(at).map(|l| &l.kind)
                    {
                        let (log, check) = (*log, *check);
                        check(event)?;
                        if let Some(entries) = self.logs.get_mut(log) {
                            entries.push(RecordedEvent {
                                event: event.clone(),
                                flags,
                                after_op: None,
                            });
                        }
                        continue;
                    }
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

impl Listeners {
    /// Notes in every unsettled record the node its event names as the graph holds it now, once
    /// the op that delivered the event has ended.
    pub(crate) fn settle(&mut self, graph: &Graph) {
        for record in self.logs.iter_mut().flatten() {
            if record.after_op.is_none() {
                let id = match &record.event {
                    NodeEvent::Created(node) => node.id.value().cloned().unwrap_or_default(),
                    NodeEvent::Updated(id, _)
                    | NodeEvent::PreviewUpdated(id, _)
                    | NodeEvent::Deleted(id, _)
                    | NodeEvent::Reparented(id, ..)
                    | NodeEvent::Reordered(id, ..) => id.clone(),
                };
                record.after_op = Some(graph.node(&id).cloned().map(Box::new));
            }
        }
    }
}

pub(crate) fn own(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// `runGraphScript(script)`: the S1 ops only.
pub fn run_graph_script(script: &str) -> Result<String, String> {
    run_graph_script_with(script, no_extra_ops)
}

/// `runGraphScriptWith(script, extraOps)`: every S1 op, plus the ops `extra` handles. `extra`
/// sees each op first, so it may also take an op S1 leaves to a later slice.
pub fn run_graph_script_with(script: &str, extra: ExtraOps) -> Result<String, String> {
    run_graph_script_settling(script, extra, |_, _, out| out)
}

/// The graph a script builds, for drivers that read it after the ops run (`layerComponents`,
/// `layerMarkup`).
pub fn build_graph(script: &str, extra: ExtraOps) -> Result<Graph, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(Json::Arr(list)) = &parsed else {
        return Err("script is not a JSON list".to_owned());
    };
    let (mut graph, listeners) = fresh()?;
    let mut script = Script::new(listeners, extra);
    for op in list {
        let _ = script.run_one(&mut graph, op, false);
    }
    Ok(graph)
}

/// `run_graph_script_with`, then `settle(script, graph, output)` on the result: the driver's
/// deferred work (the reads TS defers with `deferHtml`) runs once every op is done, before the
/// output is final.
pub fn run_graph_script_settling(
    script: &str,
    extra: ExtraOps,
    settle: impl FnOnce(&mut Script, &mut Graph, String) -> String,
) -> Result<String, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(Json::Arr(list)) = &parsed else {
        return Ok(r#"{"error":"script is not a JSON list"}"#.to_owned());
    };
    let (mut graph, listeners) = fresh()?;
    let mut script = Script::new(listeners, extra);
    for op in list {
        let _ = script.run_one(&mut graph, op, false);
    }
    let out = script.output(&graph);
    Ok(settle(&mut script, &mut graph, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::scene::Graph;

    #[test]
    fn keeps_a_lone_surrogate_in_an_error_message() {
        let units = [0x55, 0xd83d, 0x20, 0xfdd0, 0xd83d, 0xdc4d];
        let text = scene_graph::types::spell_units(&units);
        assert_eq!(scene_graph::types::read_spelled(&text), units);
        fn quoting(
            _: &mut Script,
            _: &mut Graph,
            name: &str,
            _: Op<'_>,
        ) -> Option<Result<String, String>> {
            (name == "quote").then(|| Err(scene_graph::types::spell_units(&[0x27, 0xd83d, 0x27])))
        }
        let out = run_graph_script_with(r#"[{"op":"quote"}]"#, quoting).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"error":"'\ud83d'"}]"#),
            "{out}"
        );
    }

    #[test]
    fn rejects_a_script_that_is_not_a_list() {
        assert_eq!(
            run_graph_script("{}"),
            Ok(r#"{"error":"script is not a JSON list"}"#.to_owned())
        );
    }

    #[test]
    fn runs_an_empty_script() {
        let out = run_graph_script("[]").unwrap_or_default();
        assert!(out.starts_with(
            r#"{"results":[],"events":[],"rootId":"0:1","state":{"positionPreviewVersion":0"#
        ));
    }

    #[test]
    fn records_a_created_node_and_its_parent_change() {
        let out = run_graph_script(
            r#"[{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"x":5}}]"#,
        )
        .unwrap_or_default();
        assert!(out.contains(r#"{"ok":"0:3"}"#));
        assert!(out.contains(r#"["recorder","before","","#));
        assert!(out.contains(r#"["main","created","",{"#));
    }

    #[test]
    fn a_nested_error_ends_its_scope() {
        let out = run_graph_script(r#"[{"op":"withLayoutMutations","ops":[{"op":"throw","message":"stop"},{"op":"getPages"}]}]"#)
            .unwrap_or_default();
        assert!(out.starts_with(r#"{"results":[{"error":"Error: stop"},{"error":"Error: stop"}]"#));
    }

    /// A slice's op: `countChildren` reads the graph, `twice` runs its nested list two times.
    fn slice_ops(
        script: &mut Script,
        graph: &mut Graph,
        name: &str,
        op: Op<'_>,
    ) -> Option<Result<String, String>> {
        Some(match name {
            "countChildren" => {
                read::text(op, "id").map(|id| encode::enc_num(graph.get_children(&id).len() as f64))
            }
            "twice" => read::op_list(op).and_then(|ops| {
                script.nested(graph, ops)?;
                script.nested(graph, ops)?;
                Ok(encode::UNDEFINED.to_owned())
            }),
            "hitTest" => Ok(encode::enc_str("taken by the slice")),
            _ => return None,
        })
    }

    #[test]
    fn extra_ops_add_to_the_s1_ops() {
        let script = r#"[{"op":"twice","ops":[{"op":"createNode","type":"FRAME","parent":"0:2"}]},{"op":"countChildren","id":"0:2"},{"op":"countChildren"},{"op":"hitTest"},{"op":"nope"}]"#;
        let out = run_graph_script_with(script, slice_ops).unwrap_or_default();
        assert!(out.starts_with(
            r#"{"results":[{"ok":"0:3"},{"ok":"0:4"},{"ok":{"$undefined":true}},{"ok":2},{"error":"InvalidOp: \"id\" must be a string"},{"ok":"taken by the slice"},{"error":"InvalidOp: unknown operation"}]"#
        ), "{out}");
        let plain = run_graph_script(r#"[{"op":"hitTest"}]"#).unwrap_or_default();
        assert!(
            plain.starts_with(r#"{"results":[{"error":"InvalidOp: hitTest belongs to slice S2"}]"#)
        );
    }

    /// Expected text from `runGraphScript` under node (core.ts).
    #[test]
    fn node_fields_keep_negative_zero_and_lone_surrogates() {
        let out = run_graph_script(
            r#"[{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"x":-0,"name":"a\ud800"}}]"#,
        )
        .unwrap_or_default();
        assert!(out.contains(r#""name":{"$utf16":[97,55296]}"#), "{out}");
        assert!(out.contains(r#""x":{"$num":"-0"}"#), "{out}");
    }

    /// A slice's recorder sees the node events and keeps per-script state.
    fn recorder_ops(
        script: &mut Script,
        _: &mut Graph,
        name: &str,
        _: Op<'_>,
    ) -> Option<Result<String, String>> {
        (name == "seen").then(|| {
            script.with_slice_state(|script, handle: &mut Option<usize>| {
                let at = *handle.get_or_insert_with(|| {
                    script.record_node_events(&["created", "deleted"], |_| Ok(()))
                });
                let seen = script.take_recorded(at);
                let settled = seen.iter().all(|r| r.after_op.is_some());
                Ok(encode::enc_str(&format!("{} {settled}", seen.len())))
            })
        })
    }

    /// `liveCount` reads its recorder's log through a [`RecorderLog`] after an edit in the same op.
    fn live_ops(
        script: &mut Script,
        graph: &mut Graph,
        name: &str,
        _: Op<'_>,
    ) -> Option<Result<String, String>> {
        (name == "liveCount").then(|| {
            let at = script.record_node_events(&["created"], |_| Ok(()));
            let log = script.recorder_log(at);
            let page = graph.get_pages(false).first().cloned().unwrap_or_default();
            graph.create_node("FRAME", &page, &scene_graph::types::NodePatch::default())?;
            let first = log.take().len();
            let second = log.take().len();
            Ok(encode::enc_str(&format!("{first} {second}")))
        })
    }

    #[test]
    fn a_recorder_log_reads_events_mid_op() {
        let out = run_graph_script_with(r#"[{"op":"liveCount"}]"#, live_ops).unwrap_or_default();
        assert!(out.starts_with(r#"{"results":[{"ok":"1 0"}]"#), "{out}");
    }

    #[test]
    fn a_slice_recorder_receives_node_events() {
        let script = r#"[{"op":"seen"},{"op":"createNode","type":"FRAME","parent":"0:2"},{"op":"deleteNode","id":"0:3"},{"op":"seen"},{"op":"seen"}]"#;
        let out = run_graph_script_with(script, recorder_ops).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":"0 true"},{"ok":"0:3"},{"ok":{"$undefined":true}},{"ok":"2 true"},{"ok":"0 true"}]"#),
            "{out}"
        );
    }
}
