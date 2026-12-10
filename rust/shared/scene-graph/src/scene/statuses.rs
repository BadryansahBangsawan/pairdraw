//! Layer statuses and the document's workflow: `statuses/` (slice S5).

use js_value::{JsObject, JsValue};

use super::plugin_data::schema::{self, Obj, member, units};
use super::plugin_data::{fields, read_plugin_data};
use super::{Graph, GraphResult, kind_of};
use crate::types::{JsString, SceneNode};

/// A channel from 0 to 1 (schema.ts:7).
fn unit(value: &JsValue) -> Option<JsValue> {
    schema::number(value)
        .filter(|n| (0.0..=1.0).contains(n))
        .map(JsValue::Number)
}

fn color_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("r", unit)?
        .req("g", unit)?
        .req("b", unit)?
        .req("a", unit)?
        .end()
}

/// `statusStateSchema` (schema.ts:14).
fn status_state_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("id", schema::non_empty)?
        .req("name", |v| schema::trimmed_text(v, 100))?
        .req("color", color_schema)?
        .end()
}

/// `statusWorkflowSchema` (schema.ts:24): at least one state, ids unique.
pub fn status_workflow_schema(value: &JsValue) -> Option<JsValue> {
    let out = Obj::new(value)?
        .opt("preset", schema::any_string)?
        .req("states", |v| {
            schema::array(v, 1, usize::MAX, status_state_schema)
        })?
        .end()?;
    let Some(JsValue::Array(states)) = member(&out, "states") else {
        return None;
    };
    let ids: Vec<&JsValue> = states.iter().filter_map(|s| member(s, "id")).collect();
    let unique = ids
        .iter()
        .enumerate()
        .all(|(at, id)| !ids[..at].contains(id));
    unique.then_some(out)
}

/// A preset state: `{ id, name, color: parseColor(hex) }` (workflow.ts:21).
fn state(id: &str, name: &str, rgb: [u8; 3]) -> JsValue {
    let mut color = JsObject::new();
    for (key, channel) in ["r", "g", "b"].iter().zip(rgb) {
        color.insert(*key, JsValue::Number(f64::from(channel) / 255.0));
    }
    color.insert("a", JsValue::Number(1.0));
    let mut out = JsObject::new();
    out.insert("id", units(id));
    out.insert("name", units(name));
    out.insert("color", JsValue::Object(color));
    JsValue::Object(out)
}

/// `STATUS_WORKFLOW_PRESETS.handoff.states` (workflow.ts:36).
fn handoff_states() -> Vec<JsValue> {
    vec![
        state("ready-for-dev", "Ready for dev", [0x14, 0xae, 0x5c]),
        state("completed", "Completed", [0x8a, 0x8a, 0x8a]),
    ]
}

/// `STATUS_WORKFLOW_PRESETS.handoff`.
fn handoff() -> JsValue {
    let mut out = JsObject::new();
    out.insert("preset", units("handoff"));
    out.insert("states", JsValue::Array(handoff_states()));
    JsValue::Object(out)
}

/// `findStatusState(workflow, stateId)` (workflow.ts:87).
fn find_status_state(workflow: &JsValue, id: &JsString) -> Option<JsValue> {
    let is =
        |state: &&JsValue| matches!(member(state, "id"), Some(JsValue::String(s)) if *s == id.0);
    let own = match member(workflow, "states") {
        Some(JsValue::Array(states)) => states.iter().find(is).cloned(),
        _ => None,
    };
    own.or_else(|| handoff_states().iter().find(is).cloned())
}

/// `STATUS_NODE_TYPES` (node.ts:5).
const STATUS_NODE_TYPES: [&str; 5] = ["SECTION", "FRAME", "COMPONENT", "COMPONENT_SET", "INSTANCE"];

/// The id string of an optional string field that is set and not empty.
fn truthy(field: Option<&Option<JsString>>) -> Option<&JsString> {
    field.and_then(Option::as_ref).filter(|s| !s.0.is_empty())
}

impl Graph {
    /// `readStoredStatusWorkflow(graph)` (workflow.ts:70).
    pub fn read_stored_status_workflow(&self) -> Option<JsValue> {
        read_plugin_data(self.root_entries(), &fields::STATUSES)
    }

    /// `readStatusWorkflow(graph)` (workflow.ts:65); `cachedStatusWorkflow` reads the same.
    pub fn read_status_workflow(&self) -> JsValue {
        self.read_stored_status_workflow().unwrap_or_else(handoff)
    }

    /// `writeStatusWorkflow(graph, workflow)` (workflow.ts:75); `None` removes it.
    pub fn write_status_workflow(&mut self, workflow: Option<&JsValue>) -> GraphResult<()> {
        self.write_root_plugin_data(&fields::STATUSES, workflow)
    }

    /// `isPlacedForStatus(graph, node)` (node.ts:24).
    fn is_placed_for_status(&self, node: &SceneNode) -> bool {
        let parent = truthy(node.parent_id.value()).and_then(|p| self.nodes.get(p));
        STATUS_NODE_TYPES.contains(&kind_of(node))
            && parent.is_some_and(|p| matches!(kind_of(p), "CANVAS" | "SECTION"))
    }

    /// `showingStatusOwner(graph, node)` (node.ts:42): the outermost layer below the page whose
    /// status shows.
    fn showing_status_owner(&self, id: &JsString) -> Option<JsString> {
        let mut chain: Vec<JsString> = Vec::new();
        let root = self.root_id.clone();
        let _ = self.closest(id, &mut |_, current| {
            if kind_of(current) == "CANVAS" || current.id.value() == Some(&root) {
                return Ok(true);
            }
            chain.push(current.id.value().cloned().unwrap_or_default());
            Ok(false)
        });
        chain.into_iter().rev().find(|at| {
            self.nodes.get(at).is_some_and(|current| {
                !matches!(current.status.value(), Some(None)) && self.is_placed_for_status(current)
            })
        })
    }

    /// `statusPlacement(graph, node)` (node.ts:48).
    pub fn status_placement(&self, node: &SceneNode) -> &'static str {
        if !STATUS_NODE_TYPES.contains(&kind_of(node)) {
            return "type";
        }
        if !self.is_placed_for_status(node) {
            return "parent";
        }
        let id = node.id.value().cloned().unwrap_or_default();
        match self.showing_status_owner(&id) {
            Some(owner) if owner != id => "ancestor",
            _ => "ok",
        }
    }

    /// `effectiveStatus(graph, node)` (node.ts:60).
    pub fn effective_status(&self, node: &SceneNode) -> Option<JsString> {
        let status = truthy(node.status.value())?;
        let id = node.id.value().cloned().unwrap_or_default();
        (self.showing_status_owner(&id) == Some(id)).then(|| status.clone())
    }

    /// `shownStatusState(graph, node)` (workflow.ts:120).
    pub fn shown_status_state(&self, node: &SceneNode) -> Option<JsValue> {
        let id = self.effective_status(node)?;
        find_status_state(&self.read_status_workflow(), &id)
    }
}
