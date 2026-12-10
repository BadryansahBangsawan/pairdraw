//! `statuses.ts`: the document's status workflow and the status a layer shows, with their undo.

use std::rc::Rc;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodeField, Slot};
use sg_script::encode::{UNDEFINED, enc_num, enc_units};

use super::Act;
use crate::{Act as RootAct, Editor, R, node_id, patch};

/// A status per layer, in the order the layers were first named.
pub type Statuses = Vec<(JsString, Option<JsString>)>;

/// A JSON value of the plain kinds as the script codec writes it.
pub fn enc(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => UNDEFINED.into(),
        JsValue::Null => "null".into(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => enc_num(*n),
        JsValue::String(s) => enc_units(s),
        JsValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(enc).collect();
            format!("[{}]", parts.join(","))
        }
        JsValue::Object(object) => {
            let parts: Vec<String> = object
                .iter()
                .map(|(key, item)| format!("{}:{}", enc_units(key), enc(item)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        // Plain JSON never holds the other kinds.
        _ => UNDEFINED.into(),
    }
}

fn run(act: Act) -> Program<RootAct> {
    Program::Run(RootAct::E4(act))
}

impl Editor {
    /// `statusWorkflow()`.
    pub fn status_workflow(&self, g: &Graph) -> JsValue {
        g.read_status_workflow()
    }

    /// `getShownStatus(nodeId)`.
    pub fn get_shown_status(&self, g: &Graph, id: &JsString) -> Option<JsValue> {
        g.node(id).and_then(|n| g.shown_status_state(n))
    }

    /// The `write` of `applyStatuses`.
    pub(super) fn write_statuses(&mut self, g: &mut Graph, values: &Statuses) -> R<()> {
        for (id, status) in values {
            g.update_node(
                id,
                patch(vec![NodeField::Status(Slot::Value(status.clone()))]),
            )?;
        }
        self.request_render();
        Ok(())
    }

    /// `applyStatuses(label, statuses)`.
    fn apply_statuses(&mut self, g: &mut Graph, label: &str, statuses: Statuses) -> R<()> {
        let previous: Statuses = statuses
            .iter()
            .map(|(id, _)| {
                let status = g.node(id).and_then(|n| n.status.value().cloned().flatten());
                (id.clone(), status)
            })
            .collect();
        self.write_statuses(g, &statuses)?;
        self.push(
            g,
            &JsString::from(label),
            run(Act::Statuses(Rc::new(statuses))),
            run(Act::Statuses(Rc::new(previous))),
        );
        Ok(())
    }

    /// `setStatus(nodeIds, stateId)`: how many layers changed.
    pub fn set_status(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        state: Option<&JsString>,
    ) -> R<usize> {
        let mut statuses: Statuses = Vec::new();
        for id in ids {
            let Some(node) = g.node(id) else {
                continue;
            };
            let shown = node.status.value();
            if shown.is_some_and(|s| s.as_ref() == state) {
                continue;
            }
            if state.is_some() && g.status_placement(node) != "ok" {
                continue;
            }
            let has = shown.is_some_and(|s| s.as_ref().is_some_and(|s| !s.0.is_empty()));
            if state.is_none() && !has {
                continue;
            }
            match statuses.iter_mut().find(|(seen, _)| seen == id) {
                Some(entry) => entry.1 = state.cloned(),
                None => statuses.push((id.clone(), state.cloned())),
            }
        }
        let count = statuses.len();
        if count > 0 {
            let label = if state.is_none() {
                "Remove status"
            } else {
                "Set status"
            };
            self.apply_statuses(g, label, statuses)?;
        }
        Ok(count)
    }

    /// The `write` of `setStatusWorkflow`.
    pub(super) fn write_workflow(&mut self, g: &mut Graph, value: &Option<JsValue>) -> R<()> {
        let root = g.root_id().clone();
        if g.node(&root).is_none() {
            return Ok(());
        }
        g.write_status_workflow(value.as_ref())?;
        self.request_render();
        Ok(())
    }

    /// `setStatusWorkflow(next, moves)`.
    pub fn set_status_workflow(
        &mut self,
        g: &mut Graph,
        next: JsValue,
        moves: &[(JsString, Option<JsString>)],
    ) -> R<()> {
        let previous = g.read_stored_status_workflow();
        let mut moved: Statuses = Vec::new();
        for node in g.nodes() {
            let Some(Some(status)) = node.status.value().cloned() else {
                continue;
            };
            if status.0.is_empty() {
                continue;
            }
            if let Some((_, target)) = moves.iter().find(|(k, _)| *k == status) {
                moved.push((node_id(node), target.clone()));
            }
        }
        let next = Some(next);
        self.run_batch(g, &JsString::from("Edit statuses"), |e, g| {
            e.write_workflow(g, &next)?;
            e.push(
                g,
                &JsString::from("Edit statuses"),
                run(Act::Workflow(Rc::new(next.clone()))),
                run(Act::Workflow(Rc::new(previous))),
            );
            if !moved.is_empty() {
                e.apply_statuses(g, "Edit statuses", moved)?;
            }
            Ok(())
        })
    }
}
