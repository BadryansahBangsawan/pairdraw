//! `create_slot` (`tools/create/behaviours.ts`, on `PairdrawAPI.createSlot`) and
//! `expose_instance_swap` (`tools/create/components.ts`, on `figma-api/components.ts`).

use js_value::JsValue;
use scene_graph::scene::slots::slot_property_id;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReference, ComponentPropertyReferenceField,
    ComponentPropertyType, Field, JsString, NodeField, NodePatch, SceneNode, Slot, SlotSettings,
};

use super::args;
use super::components::failure;
use super::host::Host;
use super::json::node_summary;
use crate::driver::with_editor;
use crate::e8::value::{V, obj, units};
use crate::text::js_trim;
use crate::{R, kind, node_id, truthy_parent};

fn failed(message: &str) -> V {
    obj(vec![("error", V::Str(units(message)))])
}

fn number_text(n: f64) -> String {
    js_json::number_to_string(n)
}

fn mint(host: &mut Host<'_>) -> R<JsString> {
    with_editor(host.script, |e| Ok(e.mint_property_id()))
}

// --- create_slot -------------------------------------------------------------------------------

/// `preferredValue(graph, id)`: a component's key, else its id.
fn preferred_value(host: &Host<'_>, id: &[u16]) -> Result<JsString, String> {
    let component = host.g.node(&JsString(id.to_vec()));
    match component {
        Some(c) if matches!(kind(c), "COMPONENT" | "COMPONENT_SET") => Ok(c
            .component_key
            .value()
            .and_then(Option::as_ref)
            .filter(|key| !key.0.is_empty())
            .cloned()
            .unwrap_or_else(|| node_id(c))),
        _ => {
            let mut message = units("\"");
            message.extend(id);
            message.extend(units("\" is not a component or component set"));
            Err(format!("Error: {}", String::from_utf16_lossy(&message)))
        }
    }
}

/// The settings of the slot `frame` already is, or `None` while it is not one.
fn current_slot_settings(host: &Host<'_>, frame: Option<&SceneNode>) -> Option<SlotSettings> {
    let frame = frame?;
    let owner = host.g.slot_owner(frame)?;
    let property = slot_property_id(frame)?;
    host.g
        .node(&owner)?
        .component_property_definitions
        .value()?
        .iter()
        .find(|definition| definition.id == property)
        .and_then(|definition| definition.slot_settings.value().cloned())
}

/// A count after a Figma change: `null` clears it, `undefined` keeps the current one.
fn count(change: &JsValue, current: &Field<f64>) -> Option<f64> {
    match change {
        JsValue::Null => None,
        JsValue::Number(n) => Some(*n),
        _ => current.value().copied(),
    }
}

/// `mergeSlotSettings(current, changes)`.
fn merge_slot_settings(
    current: Option<SlotSettings>,
    allow_preferred_only: Option<bool>,
    min_children: &JsValue,
    max_children: &JsValue,
) -> SlotSettings {
    let base = current.unwrap_or(SlotSettings {
        allow_preferred_values_only: false,
        display_empty_by_default: false,
        max_children: Field::Absent,
        min_children: Field::Absent,
        stretch_child_on_insert: false,
    });
    // `minChildren: settings.minChildren` writes the key even when it is `undefined`.
    let to_field = |n: Option<f64>| n.map_or(Field::Undefined, Field::Value);
    SlotSettings {
        allow_preferred_values_only: allow_preferred_only
            .unwrap_or(base.allow_preferred_values_only),
        display_empty_by_default: base.display_empty_by_default,
        max_children: to_field(count(max_children, &base.max_children)),
        min_children: to_field(count(min_children, &base.min_children)),
        stretch_child_on_insert: base.stretch_child_on_insert,
    }
}

fn arg_or_undefined(input: &JsValue, key: &str) -> JsValue {
    args::raw(input, key).cloned().unwrap_or(JsValue::Undefined)
}

fn create_slot_inner(host: &mut Host<'_>, input: &JsValue) -> Result<V, String> {
    host.fresh()?;
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let preferred = match args::texts(input, "preferred_ids") {
        Some(ids) => {
            let mut values = Vec::new();
            for given in &ids {
                values.push(preferred_value(host, given)?);
            }
            Some(values)
        }
        None => None,
    };
    let preferred_only = args::boolean(input, "preferred_only");
    let min_children = arg_or_undefined(input, "min_children");
    let max_children = arg_or_undefined(input, "max_children");
    let changes_settings = preferred_only.is_some()
        || !matches!(min_children, JsValue::Undefined)
        || !matches!(max_children, JsValue::Undefined);
    // Checked against the limits the slot keeps, before anything changes.
    let frame = host.g.node(&id).cloned();
    let settings = merge_slot_settings(
        current_slot_settings(host, frame.as_ref()),
        preferred_only,
        &min_children,
        &max_children,
    );
    if let (Some(min), Some(max)) = (settings.min_children.value(), settings.max_children.value())
        && min > max
    {
        return Err(format!(
            "Error: min_children ({}) must not be more than max_children ({})",
            number_text(*min),
            number_text(*max)
        ));
    }
    // `PairdrawAPI.createSlot(id)`: `makeSlot`.
    host.fresh()?;
    let Some(frame) = host.g.node(&id).cloned() else {
        return Err(format!(
            "Error: No node {}",
            String::from_utf16_lossy(&id.0)
        ));
    };
    if slot_property_id(&frame).is_none() {
        let property = mint(host)?;
        if host.g.create_slot_property(&id, &property)?.is_none() {
            let name = frame.name.value().cloned().unwrap_or_default();
            return Err(format!(
                "Error: {} cannot become a slot: it must be a frame inside a main component",
                String::from_utf16_lossy(&name.0)
            ));
        }
    }
    let after = host.g.node(&id).cloned().unwrap_or_else(|| frame.clone());
    let property = slot_property_id(&after);
    let owner = host.g.slot_owner(&frame);
    let name = match (&owner, &property) {
        (Some(owner), Some(property)) => host
            .g
            .node(owner)
            .and_then(|n| n.component_property_definitions.value())
            .and_then(|definitions| definitions.iter().find(|d| d.id == *property))
            .map(|d| d.name.clone()),
        _ => None,
    }
    .unwrap_or_else(|| frame.name.value().cloned().unwrap_or_default());
    host.fresh()?;
    let frame = host.g.node(&id).cloned();
    let owner = frame.as_ref().and_then(|f| host.g.slot_owner(f));
    let property = frame.as_ref().and_then(slot_property_id);
    if let (Some(owner), Some(property)) = (owner, property)
        && (preferred.is_some() || changes_settings)
    {
        let mut definitions = host
            .g
            .node(&owner)
            .and_then(|n| n.component_property_definitions.value().cloned())
            .unwrap_or_default();
        if let Some(current) = definitions
            .iter_mut()
            .find(|d| d.id == property && d.type_ == ComponentPropertyType::Slot)
        {
            if let Some(values) = preferred {
                current.preferred_values = Field::Value(values);
            }
            current.slot_settings = Field::Value(settings);
            host.g.update_node(
                &owner,
                NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
                    definitions,
                ))]),
            )?;
        }
    }
    Ok(obj(vec![("slot", V::Str(name.0))]))
}

pub fn create_slot(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    match create_slot_inner(host, input) {
        Ok(result) => Ok(result),
        Err(error) if error.starts_with("Unported") || error.starts_with("InvalidOp") => Err(error),
        Err(error) => Ok(failure(&error)),
    }
}

// --- expose_instance_swap ----------------------------------------------------------------------

/// `findPropertyHost(graph, nodeId)`.
fn find_property_host(host: &Host<'_>, from: Option<&JsString>) -> Option<SceneNode> {
    let mut current = from.and_then(|id| host.g.node(id));
    let mut fallback: Option<&SceneNode> = None;
    while let Some(node) = current {
        if kind(node) == "COMPONENT_SET" {
            return Some(node.clone());
        }
        if kind(node) == "COMPONENT" && fallback.is_none() {
            fallback = Some(node);
        }
        current = truthy_parent(node).and_then(|id| host.g.node(id));
    }
    fallback.cloned()
}

fn expose_inner(
    host: &mut Host<'_>,
    slots: &[JsString],
    candidates: &[JsString],
    property_name: Option<Vec<u16>>,
) -> Result<JsString, String> {
    host.fresh()?;
    let name = property_name.unwrap_or_else(|| units("Instance"));
    let fail = |message: &str| Err(format!("Error: {message}"));
    if slots.is_empty() {
        return fail("Provide at least one instance to expose");
    }
    if candidates.is_empty() {
        return fail("Provide at least one candidate component");
    }
    let name = JsString(js_trim(&name).to_vec());
    if name.0.is_empty() {
        return fail("Property name must not be empty");
    }
    let slot_nodes: Vec<Option<SceneNode>> =
        slots.iter().map(|s| host.g.node(s).cloned()).collect();
    let mut seen: Vec<Option<JsString>> = Vec::new();
    for node in &slot_nodes {
        let id = node.as_ref().map(node_id);
        if !seen.contains(&id) {
            seen.push(id);
        }
    }
    if seen.len() != slot_nodes.len() {
        return fail("exposeInstanceSwap requires distinct INSTANCE nodes");
    }
    let mut instances = Vec::new();
    for node in &slot_nodes {
        match node {
            Some(n) if kind(n) == "INSTANCE" => instances.push(n.clone()),
            _ => return fail("exposeInstanceSwap requires INSTANCE nodes"),
        }
    }
    let has_swap = |node: &SceneNode| {
        node.component_property_references
            .value()
            .is_some_and(|refs| {
                refs.iter()
                    .any(|r| r.field == ComponentPropertyReferenceField::InstanceSwap)
            })
    };
    if instances.iter().any(has_swap) {
        return fail("Instance already has an INSTANCE_SWAP property");
    }
    let mut candidate_ids: Vec<JsString> = Vec::new();
    let mut total = 0;
    for candidate in candidates {
        match host.g.node(candidate) {
            Some(n) if matches!(kind(n), "COMPONENT" | "COMPONENT_SET") => {
                total += 1;
                let id = node_id(n);
                if !candidate_ids.contains(&id) {
                    candidate_ids.push(id);
                }
            }
            _ => return fail("Candidates must be COMPONENT or COMPONENT_SET nodes"),
        }
    }
    if candidate_ids.len() != total {
        return fail("Candidates must be distinct");
    }
    let parent = truthy_parent(&instances[0]).cloned();
    let Some(property_host) = find_property_host(host, parent.as_ref()) else {
        return fail("Instance must be nested inside a COMPONENT or COMPONENT_SET");
    };
    let existing = property_host
        .component_property_definitions
        .value()
        .cloned()
        .unwrap_or_default();
    if existing.iter().any(|definition| definition.name == name) {
        return Err(format!(
            "Error: A component property named \"{}\" already exists",
            String::from_utf16_lossy(&name.0)
        ));
    }
    let host_id = node_id(&property_host);
    if !instances.iter().all(|node| {
        find_property_host(host, truthy_parent(node))
            .is_some_and(|found| node_id(&found) == host_id)
    }) {
        return fail("All instances must belong to the same component or component set");
    }
    let property = mint(host)?;
    let default_value = instances[0]
        .component_id
        .value()
        .and_then(Option::as_ref)
        .cloned()
        .unwrap_or_else(|| candidate_ids[0].clone());
    let definition = ComponentPropertyDefinition {
        default_value,
        description: Field::Absent,
        id: property.clone(),
        name,
        preferred_values: Field::Value(candidate_ids),
        slot_settings: Field::Absent,
        type_: ComponentPropertyType::InstanceSwap,
        variant_options: Field::Absent,
    };
    let mut definitions = existing;
    definitions.push(definition);
    host.g.update_node(
        &host_id,
        NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
            definitions,
        ))]),
    )?;
    for node in &instances {
        host.fresh()?;
        let mut references = node
            .component_property_references
            .value()
            .cloned()
            .unwrap_or_default();
        references.push(ComponentPropertyReference {
            field: ComponentPropertyReferenceField::InstanceSwap,
            property_id: property.clone(),
        });
        host.g.update_node(
            &node_id(node),
            NodePatch(vec![NodeField::Componentpropertyreferences(Slot::Value(
                references,
            ))]),
        )?;
    }
    Ok(host_id)
}

pub fn expose_instance_swap(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let lookup = |host: &mut Host<'_>, key: &str| -> R<Option<Vec<JsString>>> {
        let mut found = Vec::new();
        for id in args::texts(input, key).unwrap_or_default() {
            if let Some(node) = host.node_by_id(&JsString(id))? {
                found.push(node);
            }
        }
        Ok(
            if found.len() == args::texts(input, key).unwrap_or_default().len() {
                Some(found)
            } else {
                None
            },
        )
    };
    let Some(slots) = lookup(host, "instance_ids")? else {
        return Ok(failed("One or more instance IDs were not found"));
    };
    let Some(candidates) = lookup(host, "candidate_ids")? else {
        return Ok(failed("One or more candidate IDs were not found"));
    };
    match expose_inner(
        host,
        &slots,
        &candidates,
        args::text(input, "property_name"),
    ) {
        Ok(host_id) => {
            // `figma.wrapNode(host.id)`.
            let proxy = host.node_by_id(&host_id)?.unwrap_or(host_id);
            node_summary(host, &proxy)
        }
        Err(error) if error.starts_with("Unported") || error.starts_with("InvalidOp") => Err(error),
        Err(error) => Ok(failure(&error)),
    }
}
