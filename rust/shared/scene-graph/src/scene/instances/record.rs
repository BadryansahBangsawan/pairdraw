//! Recording edits of instance layers as overrides (`instances/index.ts`): `recordInstanceOverride`,
//! `instanceOverrideFields` and `canReplaceInstanceLayer`.

use js_value::JsValue;

use super::super::fields::PatchExt;
use super::super::rules::changes_more_than_stroke_lines;
use super::super::slots::SlotScope;
use super::super::{Graph, GraphResult, kind_of, truthy_id};
use super::overrides::{
    get_instance_override, has_instance_override, set_instance_override,
    variable_mode_override_field,
};
use crate::instance_fields::INSTANCE_OVERRIDE_FIELDS;
use crate::types::{Field, JsString, NodeField, NodePatch, SceneNode, Slot};

/// `instanceOverrideFields(node, changes)` (instances/index.ts:539): the fields `changes`
/// overrides; new strokes that change only the line fields override those fields only.
pub fn instance_override_fields(node: &SceneNode, changes: &NodePatch) -> Vec<JsString> {
    let fields: Vec<JsString> = changes.keys().into_iter().map(JsString::from).collect();
    let strokes = matches!(
        changes.field("strokes"),
        Some(NodeField::Strokes(Slot::Value(_)))
    );
    if !strokes || changes_more_than_stroke_lines(node, changes) {
        return fields;
    }
    fields.into_iter().filter(|f| f != "strokes").collect()
}

/// `differingVariableModeCollections(node, source)` (instances/modes.ts:8).
fn differing_variable_mode_collections(node: &SceneNode, source: &SceneNode) -> Vec<JsString> {
    let modes = |n: &SceneNode| n.variable_modes.value().cloned().unwrap_or_default();
    let (mine, theirs) = (modes(node), modes(source));
    let mut keys: Vec<JsString> = Vec::new();
    for (key, _) in theirs.0.iter().chain(mine.0.iter()) {
        if !keys.contains(key) {
            keys.push(key.clone());
        }
    }
    keys.into_iter()
        .filter(|key| {
            let get = |r: &crate::types::Record<JsString>| {
                r.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
            };
            get(&mine) != get(&theirs)
        })
        .collect()
}

impl Graph {
    /// `copiedLayer(graph, instance, node)` (instances/index.ts:453).
    fn copied_layer(&self, instance: &JsString, node: &JsString) -> Option<&SceneNode> {
        let owner = self.nodes.get(instance)?;
        let layer = self.nodes.get(node)?;
        let id = if node == instance {
            owner.component_id.value().cloned().flatten()
        } else {
            let state = owner.instance_overrides.value()?;
            match get_instance_override(state, instance, node, "sourceComponentId") {
                Some(JsValue::String(units)) => Some(JsString(units.clone())),
                _ => layer.component_id.value().cloned().flatten(),
            }
        };
        id.filter(|id| !id.0.is_empty())
            .and_then(|id| self.nodes.get(&id))
    }

    /// `overrideFieldsOf(graph, instance, nodeId, fields)` (instances/index.ts:466).
    fn override_fields_of(
        &self,
        instance: &JsString,
        node_id: &JsString,
        fields: Vec<JsString>,
    ) -> Vec<JsString> {
        if !fields.iter().any(|f| f == "variableModes") {
            return fields;
        }
        let (Some(node), Some(source)) = (
            self.nodes.get(node_id),
            self.copied_layer(instance, node_id),
        ) else {
            return fields;
        };
        let mut result: Vec<JsString> = fields
            .into_iter()
            .filter(|f| f != "variableModes")
            .collect();
        result.extend(
            differing_variable_mode_collections(node, source)
                .iter()
                .map(|c| variable_mode_override_field(&String::from_utf16_lossy(&c.0))),
        );
        result
    }

    /// `recordInstanceOverride(graph, nodeId, fields)` (instances/index.ts:545).
    pub fn record_instance_override(
        &mut self,
        node_id: &JsString,
        fields: &[JsString],
    ) -> GraphResult<()> {
        let Some(instance) = self.find_instance_ancestor(node_id) else {
            return Ok(());
        };
        let parent = self
            .nodes
            .get(node_id)
            .and_then(|n| truthy_id(&n.parent_id).cloned());
        if let Some(parent) = parent
            && let Some((frame, owner, property)) = self.enclosing_slot_scope(&parent)
        {
            self.claim_slot_content(&frame, &owner, &property)?;
        }
        let candidates: Vec<JsString> = fields
            .iter()
            .filter(|f| {
                let name = String::from_utf16_lossy(&f.0);
                INSTANCE_OVERRIDE_FIELDS.contains(&name.as_str())
                    || name.starts_with("componentPropertyAssignments/")
            })
            .cloned()
            .collect();
        let relevant = self.override_fields_of(&instance, node_id, candidates);
        // `hasNodeInstanceOverride` reads `state.self`/`state.descendants` only for a field to
        // check, so an empty list returns before TS reads the missing state.
        if relevant.is_empty() {
            return Ok(());
        }
        let Some(Field::Value(state)) = self.nodes.get(&instance).map(|n| &n.instance_overrides)
        else {
            let member = if &instance == node_id {
                "self"
            } else {
                "descendants"
            };
            return Err(format!(
                "TypeError: Cannot read properties of undefined (reading '{member}')"
            ));
        };
        let added: Vec<JsString> = relevant
            .into_iter()
            .filter(|f| {
                !has_instance_override(state, &instance, node_id, &String::from_utf16_lossy(&f.0))
            })
            .collect();
        if added.is_empty() {
            return Ok(());
        }
        let mut overrides = state.clone();
        for field in &added {
            set_instance_override(
                &mut overrides,
                &instance,
                node_id,
                field,
                JsValue::Bool(true),
            );
        }
        self.update_node(
            &instance,
            NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(overrides))]),
        )
    }

    /// `canReplaceInstanceLayer(graph, nodeId)` (instances/index.ts:600): the layer sits in the
    /// part of an instance its component owns.
    pub fn can_replace_instance_layer(&self, node_id: &JsString) -> bool {
        let Some(node) = self.nodes.get(node_id) else {
            return false;
        };
        let owner = self.owning_instance(node_id);
        let (Some(parent), Some(owner)) = (truthy_id(&node.parent_id), owner) else {
            return false;
        };
        let SlotScope::Locked { owner: locked } = self.slot_scope(parent) else {
            return false;
        };
        if self.nodes.get(&locked).map(kind_of) != Some("INSTANCE") {
            return false;
        }
        if self.replaced_layer_in(Some(&owner), node_id).is_some() {
            return true;
        }
        let mapped = self
            .nodes
            .get(&owner)
            .and_then(|o| o.instance_overrides.value())
            .and_then(|state| get_instance_override(state, &owner, node_id, "sourceComponentId"));
        // `copiedComponentLayerId` is the recorded string, else the layer's `componentId`, which
        // is `null` (not `undefined`) on every layer that has the field.
        matches!(mapped, Some(JsValue::String(_))) || !matches!(node.component_id, Field::Absent)
    }
}
