//! The boolean tools of `tools/vector/boolean.ts`: `boolean_union`, `boolean_subtract`,
//! `boolean_intersect` and `boolean_exclude`, each combining layers in the first one's parent.

use js_value::JsValue;
use scene_graph::types::JsString;

use super::args;
use super::components::failure;
use super::host::Host;
use super::json::node_summary;
use crate::R;
use crate::e8::value::{V, obj, s};

fn boolean_of(host: &mut Host<'_>, input: &JsValue, operation: &str) -> R<V> {
    let ids = args::texts(input, "ids").unwrap_or_default();
    let mut nodes = Vec::new();
    for id in ids {
        match host.node_by_id(&JsString(id))? {
            Some(node) => nodes.push(node),
            None => {
                return Ok(obj(vec![(
                    "error",
                    s("One or more node IDs were not found"),
                )]));
            }
        }
    }
    let parent = match host.get(&nodes[0], "parent")? {
        V::Node(parent) => parent,
        _ => host.current_page()?,
    };
    let list = V::Arr(nodes.into_iter().map(V::Node).collect());
    match host.api_call(operation, &[list, V::Node(parent)]) {
        Ok(V::Node(result)) => node_summary(host, &result),
        Ok(_) => Ok(failure(&format!(
            "TypeError: {operation} did not make a layer"
        ))),
        Err(error) => Ok(failure(&error)),
    }
}

pub fn boolean_union(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    boolean_of(host, input, "union")
}

pub fn boolean_subtract(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    boolean_of(host, input, "subtract")
}

pub fn boolean_intersect(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    boolean_of(host, input, "intersect")
}

pub fn boolean_exclude(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    boolean_of(host, input, "exclude")
}
