//! The component tools of `tools/create/components.ts`: `create_component`, `create_instance`,
//! `combine_as_variants` and `detach_instance`.

use js_value::JsValue;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use super::json::node_summary;
use crate::R;
use crate::e8::value::{V, obj, units};

fn error_object(message: Vec<u16>) -> V {
    obj(vec![("error", V::Str(message))])
}

fn text_error(parts: &[&[u16]]) -> V {
    error_object(parts.concat())
}

/// `error instanceof Error ? error.message : String(error)` for an error the Figma API threw: the
/// driver spells it `Name: message`, and the tool answers with the message.
pub(super) fn failure(error: &str) -> V {
    let message = match error.split_once(": ") {
        Some((name, rest)) if !name.is_empty() && name.chars().all(char::is_alphanumeric) => rest,
        _ => error,
    };
    error_object(units(message))
}

pub fn create_component(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(text_error(&[
            &units("Node \""),
            &id.0,
            &units("\" not found"),
        ]));
    };
    match host.api_call("createComponentFromNode", &[V::Node(node)])? {
        V::Node(component) => node_summary(host, &component),
        _ => Err("TypeError: createComponentFromNode is not a layer".to_owned()),
    }
}

pub fn create_instance(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "component_id").unwrap_or_default());
    let Some(component) = host.node_by_id(&id)? else {
        return Ok(text_error(&[
            &units("Component \""),
            &id.0,
            &units("\" not found"),
        ]));
    };
    let V::Node(instance) = host.call(&component, "createInstance", &[])? else {
        return Err("TypeError: createInstance did not make a layer".to_owned());
    };
    for key in ["x", "y"] {
        if let Some(value) = args::num(input, key) {
            host.set(&instance, key, &V::Num(value))?;
        }
    }
    node_summary(host, &instance)
}

fn type_is(host: &mut Host<'_>, id: &JsString, wanted: &str) -> R<bool> {
    Ok(matches!(host.get(id, "type")?, V::Str(t) if t == units(wanted)))
}

pub fn combine_as_variants(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let ids = args::texts(input, "ids").unwrap_or_default();
    let mut nodes = Vec::new();
    for id in ids {
        match host.node_by_id(&JsString(id))? {
            Some(node) => nodes.push(node),
            None => {
                return Ok(error_object(units("One or more node IDs were not found")));
            }
        }
    }
    if nodes.len() < 2 {
        return Ok(error_object(units(
            "Need at least 2 components to combine as variants",
        )));
    }
    for node in &nodes {
        if !type_is(host, node, "COMPONENT")? {
            return Ok(error_object(units(
                "combineAsVariants requires COMPONENT nodes",
            )));
        }
    }
    let parent = match host.get(&nodes[0], "parent")? {
        V::Node(parent) => parent,
        _ => host.current_page()?,
    };
    for node in &nodes {
        match host.get(node, "parent")? {
            V::Node(own) if own == parent => {}
            _ => {
                return Ok(error_object(units(
                    "combineAsVariants requires components to share a parent",
                )));
            }
        }
    }
    let list = V::Arr(nodes.into_iter().map(V::Node).collect());
    match host.api_call("combineAsVariants", &[list, V::Node(parent)]) {
        Ok(V::Node(set)) => node_summary(host, &set),
        Ok(_) => Err("TypeError: combineAsVariants did not make a layer".to_owned()),
        Err(error) => Ok(failure(&error)),
    }
}

pub fn detach_instance(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let ids = args::texts(input, "ids").unwrap_or_default();
    // Every id is checked before the first detach, a repeated one once.
    let mut instances: Vec<JsString> = Vec::new();
    let mut seen: Vec<Vec<u16>> = Vec::new();
    for id in ids {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id.clone());
        let Some(node) = host.node_by_id(&JsString(id.clone()))? else {
            return Ok(text_error(&[
                &units("Node \""),
                &id,
                &units("\" not found"),
            ]));
        };
        let kind = host.get(&node, "type")?;
        if !matches!(&kind, V::Str(t) if *t == units("INSTANCE")) {
            let shown = units(&kind.js_string());
            return Ok(text_error(&[
                &units("Node \""),
                &id,
                &units("\" is not an instance ("),
                &shown,
                &units(")"),
            ]));
        }
        instances.push(node);
    }
    let mut detached = Vec::new();
    for instance in &instances {
        match host.call(instance, "detachInstance", &[]) {
            Ok(V::Node(frame)) => detached.push(host.get(&frame, "id")?),
            Ok(_) => return Err("TypeError: detachInstance did not make a layer".to_owned()),
            Err(error) => return Ok(failure(&error)),
        }
    }
    Ok(obj(vec![("ids", V::Arr(detached))]))
}
