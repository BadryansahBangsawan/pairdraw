//! `component-properties.ts` and `renderer.ts`: what a component's graph says about the props an
//! `<Instance>` takes.

use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::{ComponentPropertyDefinition, ComponentPropertyType, JsString, SceneNode};

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn definitions(node: &SceneNode) -> Vec<ComponentPropertyDefinition> {
    node.component_property_definitions
        .value()
        .cloned()
        .unwrap_or_default()
}

/// `node.parentId ? graph.getNode(node.parentId) : undefined`.
fn parent_of<'g>(graph: &'g Graph, node: &SceneNode) -> Option<&'g SceneNode> {
    match node.parent_id.value() {
        Some(Some(id)) if !id.0.is_empty() => graph.node(id),
        _ => None,
    }
}

/// `componentPropertyScope(graph, parentId)`: the properties a layer under `parent` takes.
fn component_property_scope(
    graph: &Graph,
    parent: Option<&SceneNode>,
) -> Option<Vec<ComponentPropertyDefinition>> {
    let mut parent = parent;
    while let Some(node) = parent {
        match kind(node) {
            "INSTANCE" => return Some(graph.component_property_definitions(node)),
            "COMPONENT_SET" => return Some(definitions(node)),
            "COMPONENT" => {
                return Some(match parent_of(graph, node) {
                    Some(set) if kind(set) == "COMPONENT_SET" => {
                        let mut all = definitions(set);
                        all.extend(definitions(node));
                        all
                    }
                    _ => definitions(node),
                });
            }
            _ => {}
        }
        parent = parent_of(graph, node);
    }
    None
}

/// `componentPropNames(graph, component)`: the names an instance of `component` takes, its
/// properties' and its exposed instances'.
#[must_use]
pub fn component_prop_names(graph: &Graph, component: &SceneNode) -> Vec<JsString> {
    let mut names: Vec<JsString> = component_property_scope(graph, Some(component))
        .unwrap_or_default()
        .into_iter()
        .map(|definition| definition.name)
        .collect();
    for id in graph.exposable_instances(&id_of(component)) {
        if let Some(node) = graph.node(&id)
            && node.is_exposed_instance.value().copied().unwrap_or(false)
        {
            names.push(node.name.value().cloned().unwrap_or_default());
        }
    }
    names
}

fn is_component_kind(node: &SceneNode) -> bool {
    matches!(kind(node), "COMPONENT" | "COMPONENT_SET")
}

/// `componentsNamed(graph, ref)`: the component or set `ref` is the id of, else every component,
/// then every set, with that name.
pub(crate) fn components_named<'g>(graph: &'g Graph, name: &JsString) -> Vec<&'g SceneNode> {
    if let Some(found) = graph.node(name)
        && is_component_kind(found)
    {
        return vec![found];
    }
    let mut components = Vec::new();
    let mut sets = Vec::new();
    for node in graph.nodes() {
        if node.name.value() != Some(name) {
            continue;
        }
        match kind(node) {
            "COMPONENT" => components.push(node),
            "COMPONENT_SET" => sets.push(node),
            _ => {}
        }
    }
    components.extend(sets);
    components
}

/// `selectsVariant(set, props)`: whether a prop names one of the set's variant properties.
fn selects_variant(set: &SceneNode, props: &JsValue) -> bool {
    let defined = definitions(set);
    let JsValue::Object(object) = props else {
        return false;
    };
    object.iter().any(|(key, _)| {
        defined
            .iter()
            .any(|d| d.type_ == ComponentPropertyType::Variant && d.name.0 == *key)
    })
}

/// `componentReferenceWarnings(graph, props)`.
///
/// # Errors
/// A read of `props` fails.
pub fn component_reference_warnings(
    graph: &Graph,
    props: &JsValue,
) -> Result<Vec<JsValue>, String> {
    let mut reference = JsValue::Undefined;
    for key in ["component", "componentId", "of"] {
        reference = ops::get(props, key)?;
        if !ops::nullish(&reference) {
            break;
        }
    }
    let JsValue::String(units) = &reference else {
        return Ok(Vec::new());
    };
    let name = JsString(units.clone());
    let matches = components_named(graph, &name);
    if matches.len() < 2 {
        return Ok(Vec::new());
    }
    // `namedComponent(graph, props)`: the first set that props select a variant of, else the first.
    let chosen = matches
        .iter()
        .find(|node| kind(node) == "COMPONENT_SET" && selects_variant(node, props))
        .or(matches.first());
    let choices: Vec<String> = matches
        .iter()
        .map(|node| {
            format!(
                "{} ({})",
                String::from_utf16_lossy(&id_of(node).0),
                if kind(node) == "COMPONENT_SET" {
                    "component set"
                } else {
                    "component"
                }
            )
        })
        .collect();
    let joined = if chosen.is_some_and(|node| kind(node) == "COMPONENT_SET") {
        "the component set"
    } else {
        "the first"
    };
    let mut message: Vec<u16> = "<Instance> of \"".encode_utf16().collect();
    message.extend(units);
    message.extend(
        format!(
            "\" names {} components and joins {joined}; name the one you mean by its ID: {}.",
            matches.len(),
            choices.join(", ")
        )
        .encode_utf16(),
    );
    Ok(vec![JsValue::String(message)])
}
