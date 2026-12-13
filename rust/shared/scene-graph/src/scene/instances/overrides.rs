//! The instance override state as the instance helpers read and write it (`instances/overrides.ts`).

use js_value::JsValue;

use crate::types::{Field, InstanceOverrideState, JsMap, JsString, SceneNode, Unknown};

/// `REPLACED_LAYER_OVERRIDE` (overrides.ts:66).
pub const REPLACED_LAYER_OVERRIDE: &str = "replacedLayer";

/// The fields `state` records for `node` of `instance`.
fn fields_of<'a>(
    state: &'a InstanceOverrideState,
    instance: &JsString,
    node: &JsString,
) -> Option<&'a JsMap<JsString, Unknown>> {
    if node == instance {
        return Some(&state.self_);
    }
    state
        .descendants
        .iter()
        .find(|(k, _)| k == node)
        .map(|(_, v)| v)
}

/// `getInstanceOverride(state, instanceId, nodeId, field)` (overrides.ts:251).
pub fn get_instance_override<'a>(
    state: &'a InstanceOverrideState,
    instance: &JsString,
    node: &JsString,
    field: &str,
) -> Option<&'a Unknown> {
    fields_of(state, instance, node)?
        .iter()
        .find(|(k, _)| k == field)
        .map(|(_, v)| v)
}

/// `hasInstanceOverride(state, instanceId, nodeId, field)` (overrides.ts:273).
pub fn has_instance_override(
    state: &InstanceOverrideState,
    instance: &JsString,
    node: &JsString,
    field: &str,
) -> bool {
    get_instance_override(state, instance, node, field).is_some()
}

/// `map.set(key, value)` on a map's entries: in place when the key exists.
pub(super) fn set_entry<V>(map: &mut JsMap<JsString, V>, key: &JsString, value: V) {
    match map.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = value,
        None => map.push((key.clone(), value)),
    }
}

/// `setInstanceOverride(state, instanceId, nodeId, field, value)` (overrides.ts:283). TS's
/// `value: unknown = true` stores `true` for an `undefined` argument, so the port does too.
pub fn set_instance_override(
    state: &mut InstanceOverrideState,
    instance: &JsString,
    node: &JsString,
    field: &JsString,
    value: Unknown,
) {
    let value = if matches!(value, js_value::JsValue::Undefined) {
        js_value::JsValue::Bool(true)
    } else {
        value
    };
    if node == instance {
        set_entry(&mut state.self_, field, value);
        return;
    }
    match state.descendants.iter_mut().find(|(k, _)| k == node) {
        Some((_, fields)) => set_entry(fields, field, value),
        None => state
            .descendants
            .push((node.clone(), vec![(field.clone(), value)])),
    }
}

/// `forEachInstanceOverride(state, callback)` (overrides.ts:316): the instance's own fields with
/// an empty node id, then every descendant's fields, each in insertion order.
pub fn for_each_instance_override(
    state: &InstanceOverrideState,
    mut callback: impl FnMut(&JsString, &JsString, &Unknown),
) {
    let empty = JsString::default();
    for (field, value) in &state.self_ {
        callback(&empty, field, value);
    }
    for (node_id, fields) in &state.descendants {
        for (field, value) in fields {
            callback(node_id, field, value);
        }
    }
}

/// `copiedComponentLayerId(state, instanceId, node)` (overrides.ts:264): the recorded
/// `sourceComponentId`, or else the layer's `componentId` (`null` gives `None`).
pub fn copied_component_layer_id(
    state: &InstanceOverrideState,
    instance: &JsString,
    node: &SceneNode,
) -> Option<JsString> {
    let id = node.id.value().cloned().unwrap_or_default();
    if let Some(JsValue::String(units)) =
        get_instance_override(state, instance, &id, "sourceComponentId")
    {
        return Some(JsString(units.clone()));
    }
    node.component_id.value().cloned().flatten()
}

/// `assignmentOverrideField(propertyId)` (overrides.ts:50).
pub fn assignment_override_field(property: &JsString) -> JsString {
    let mut units: Vec<u16> = "componentPropertyAssignments/".encode_utf16().collect();
    units.extend_from_slice(&property.0);
    JsString(units)
}

/// A node's override state, or the TS `TypeError` of reading `member` from `undefined`.
pub(super) fn state_of<'a>(
    node: &'a SceneNode,
    member: &str,
) -> Result<&'a InstanceOverrideState, String> {
    match &node.instance_overrides {
        Field::Value(state) => Ok(state),
        _ => Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{member}')"
        )),
    }
}

fn prefixed(prefix: &str, rest: &str) -> JsString {
    JsString(prefix.encode_utf16().chain(rest.encode_utf16()).collect())
}

/// `bindingOverrideField(field)` (overrides.ts:14).
pub fn binding_override_field(field: &str) -> JsString {
    prefixed("boundVariables/", field)
}

/// `overriddenBindingField(field)` (overrides.ts:19).
pub fn overridden_binding_field(field: &str) -> Option<&str> {
    field.strip_prefix("boundVariables/")
}

/// `variableModeOverrideField(collectionId)` (overrides.ts:27).
pub fn variable_mode_override_field(collection: &str) -> JsString {
    prefixed("variableModes/", collection)
}

/// `overriddenVariableModeCollection(field)` (overrides.ts:32).
pub fn overridden_variable_mode_collection(field: &str) -> Option<&str> {
    field.strip_prefix("variableModes/")
}

/// `isLayerReferenceOverride(field)` (overrides.ts:69).
pub fn is_layer_reference_override(field: &str) -> bool {
    matches!(field, "componentId" | "sourceComponentId") || field == REPLACED_LAYER_OVERRIDE
}

/// The field names `state` records for `node` of `instance`, in map order.
pub(super) fn override_keys(
    state: &InstanceOverrideState,
    instance: &JsString,
    node: &JsString,
) -> Vec<JsString> {
    fields_of(state, instance, node)
        .map(|fields| fields.iter().map(|(k, _)| k.clone()).collect())
        .unwrap_or_default()
}

/// The fields `state.descendants` records for `node` (`descendants.get(node)`).
pub(super) fn descendant_fields<'a>(
    state: &'a InstanceOverrideState,
    node: &JsString,
) -> Option<&'a JsMap<JsString, Unknown>> {
    state
        .descendants
        .iter()
        .find(|(k, _)| k == node)
        .map(|(_, v)| v)
}

/// `createInstanceOverrideState()` (overrides.ts:75).
pub(super) fn empty_state() -> InstanceOverrideState {
    InstanceOverrideState {
        descendants: Vec::new(),
        self_: Vec::new(),
    }
}
