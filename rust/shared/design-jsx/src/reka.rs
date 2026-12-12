//! `packages/design-jsx/src/behaviours/index.ts` and `render.ts`: a Reka UI element as a main
//! component (or a component set), its parts as slots, its inputs as text properties, and the
//! behaviour those parts make. The behaviour spec itself is the scene-graph port
//! (`behaviour_from_spec`, `validate_choice_values`).

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::with_behaviour;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReference, ComponentPropertyReferenceField,
    ComponentPropertyType, Field, JsString, NodeField, NodePatch, Slot,
};

use crate::component_properties::PropertyIds;
use crate::export::reka::{Role, reka_role};
use crate::renderer::{TreeChild, TreeNode};

/// What a root collects from its parts while they render (`RekaScope`).
pub struct RekaScope {
    pub kind: String,
    pub owner_id: JsString,
    /// Slot property ids by part, shared by every variant of a set.
    slots: Vec<(String, JsString)>,
    /// Text property ids by value, defined once on the root.
    texts: Vec<(String, JsString)>,
}

/// `createScope(kind, ownerId)`.
#[must_use]
pub fn create_scope(kind: &str, owner_id: JsString) -> RekaScope {
    RekaScope {
        kind: kind.to_owned(),
        owner_id,
        slots: Vec::new(),
        texts: Vec::new(),
    }
}

/// `containerPart(type)`: the container a `reka-container:` type names.
#[must_use]
pub fn container_part(kind: &str) -> Option<&str> {
    kind.strip_prefix("reka-container:")
}

/// `namesComponent(props)`: whether props name an existing component.
#[must_use]
pub fn names_component(props: &JsValue) -> bool {
    let JsValue::Object(object) = props else {
        return false;
    };
    ["of", "component", "componentId"].iter().any(|key| {
        object
            .get(*key)
            .is_some_and(|value| !matches!(value, JsValue::Undefined))
    })
}

/// The container a repeated part or a group's item goes in when written directly under its root.
fn container_of(child: &TreeNode, kind: &str) -> Option<String> {
    let role = reka_role(&child.kind)?;
    match role {
        Role::Repeat(container) => Some(container.to_owned()),
        Role::Root(_) if matches!(kind, "radioGroup" | "toggleGroup" | "accordion") => {
            names_component(&child.props).then(|| "items".to_owned())
        }
        _ => None,
    }
}

/// The name a container gets when JSX leaves it implicit.
fn container_name(container: &str) -> String {
    match container {
        "list" => "List".to_owned(),
        "panels" => "Panels".to_owned(),
        "items" => "Items".to_owned(),
        other => other.to_owned(),
    }
}

fn container_node(container: &str, kind: &str) -> TreeNode {
    let mut props = JsObject::new();
    props.insert(
        "name",
        JsValue::String(container_name(container).encode_utf16().collect()),
    );
    props.insert(
        "flex",
        JsValue::String(
            (if kind == "toggleGroup" { "row" } else { "col" })
                .encode_utf16()
                .collect(),
        ),
    );
    props.insert(
        "gap",
        JsValue::Number(if kind == "toggleGroup" { 4.0 } else { 8.0 }),
    );
    TreeNode {
        kind: format!("reka-container:{container}"),
        props: JsValue::Object(props),
        children: Vec::new(),
    }
}

/// `wrapRepeatedParts(tree, kind)`: a root's children with repeated parts and group items that
/// are written directly under it wrapped in their container slot.
#[must_use]
pub fn wrap_repeated_parts(tree: &TreeNode, kind: &str) -> Vec<TreeChild> {
    let mut result: Vec<TreeChild> = Vec::new();
    let mut open: Option<usize> = None;
    for child in &tree.children {
        let container = match child {
            TreeChild::Node(child) => container_of(child, kind),
            TreeChild::Text(_) => None,
        };
        let Some(container) = container else {
            open = None;
            result.push(child.clone());
            continue;
        };
        let expected = format!("reka-container:{container}");
        let reuse = open
            .and_then(|index| result.get(index))
            .is_some_and(|entry| match entry {
                TreeChild::Node(node) => node.kind == expected,
                TreeChild::Text(_) => false,
            });
        if !reuse {
            result.push(TreeChild::Node(Box::new(container_node(&container, kind))));
            open = Some(result.len() - 1);
        }
        if let Some(TreeChild::Node(node)) = open.and_then(|index| result.get_mut(index)) {
            node.children.push(child.clone());
        }
    }
    result
}

/// `bindPart(graph, scope, frame, partId)`: makes a rendered part frame its part's slot.
///
/// # Errors
/// `<part> must be inside a main component`.
pub fn bind_part(
    graph: &mut Graph,
    scope: &mut RekaScope,
    frame: &JsString,
    part_id: &str,
    ids: &mut PropertyIds,
) -> Result<(), String> {
    let id = match scope.slots.iter().find(|(known, _)| known == part_id) {
        Some((_, id)) => id.clone(),
        None => ids.next_component_property_id()?,
    };
    if graph.create_slot_property(frame, &id)?.is_none() {
        return Err(format!("<{part_id}> must be inside a main component"));
    }
    match scope.slots.iter_mut().find(|(known, _)| known == part_id) {
        Some((_, known)) => *known = id,
        None => scope.slots.push((part_id.to_owned(), id)),
    }
    Ok(())
}

/// `bindInput(graph, scope, text, valueId, propertyName)`: makes a text layer show the value's
/// text property, defined on the root.
///
/// # Errors
/// A graph write fails.
pub fn bind_input(
    graph: &mut Graph,
    scope: &mut RekaScope,
    text: &JsString,
    value_id: &str,
    property_name: &str,
    ids: &mut PropertyIds,
) -> Result<Option<JsString>, String> {
    let existing = scope
        .texts
        .iter()
        .find(|(known, _)| known == value_id)
        .map(|(_, id)| id.clone());
    let (id, created) = match existing {
        Some(id) => (id, false),
        None => {
            let id = ids.next_component_property_id()?;
            let owner = graph.node(&scope.owner_id).cloned();
            let mut definitions = owner
                .as_ref()
                .and_then(|owner| owner.component_property_definitions.value().cloned())
                .unwrap_or_default();
            let text_value = graph
                .node(text)
                .and_then(|node| node.text.value().cloned())
                .unwrap_or_default();
            definitions.push(ComponentPropertyDefinition {
                default_value: text_value,
                description: Field::Absent,
                id: id.clone(),
                name: JsString(property_name.encode_utf16().collect()),
                preferred_values: Field::Absent,
                slot_settings: Field::Absent,
                type_: ComponentPropertyType::Text,
                variant_options: Field::Absent,
            });
            graph.update_node(
                &scope.owner_id,
                NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
                    definitions,
                ))]),
            )?;
            scope.texts.push((value_id.to_owned(), id.clone()));
            (id, true)
        }
    };
    let mut references = graph
        .node(text)
        .and_then(|node| node.component_property_references.value().cloned())
        .unwrap_or_default();
    references.push(ComponentPropertyReference {
        field: ComponentPropertyReferenceField::Text,
        property_id: id.clone(),
    });
    graph.update_node(
        text,
        NodePatch(vec![NodeField::Componentpropertyreferences(Slot::Value(
            references,
        ))]),
    )?;
    Ok(created.then_some(id))
}

fn is_binding(value: Option<&JsValue>) -> bool {
    match value {
        Some(JsValue::String(_)) => true,
        Some(JsValue::Object(object)) => matches!(object.get("property"), Some(JsValue::String(_))),
        _ => false,
    }
}

fn binding_value(value: &JsValue) -> JsValue {
    match value {
        JsValue::Object(object) => {
            let mut out = JsObject::new();
            if let Some(property) = object.get("property") {
                out.insert("property", property.clone());
            }
            if let Some(on) = object.get("on") {
                out.insert("on", on.clone());
            }
            if let Some(off) = object.get("off") {
                out.insert("off", off.clone());
            }
            JsValue::Object(out)
        }
        other => other.clone(),
    }
}

/// `rootSpec(kind, props)`: values by property name, a range, and states.
fn root_spec(kind: &str, props: &JsValue) -> JsValue {
    let props = match props {
        JsValue::Object(object) => object.clone(),
        _ => JsObject::new(),
    };
    let mut values = JsObject::new();
    let main = props.get(if kind == "collapsible" {
        "open"
    } else {
        "modelValue"
    });
    if is_binding(main) {
        values.insert(
            if kind == "collapsible" {
                "open"
            } else {
                "value"
            },
            binding_value(main.unwrap_or(&JsValue::Undefined)),
        );
    }
    for key in ["disabled", "filled"] {
        if is_binding(props.get(key)) {
            values.insert(
                key,
                binding_value(props.get(key).unwrap_or(&JsValue::Undefined)),
            );
        }
    }
    let mut range = JsObject::new();
    for key in ["min", "max", "step"] {
        if let Some(JsValue::Number(number)) = props.get(key) {
            range.insert(key, JsValue::Number(*number));
        }
    }
    if let Some(JsValue::Number(number)) = props.get("defaultValue") {
        range.insert("default", JsValue::Number(*number));
    }
    let mut spec = JsObject::new();
    spec.insert("kind", JsValue::String(kind.encode_utf16().collect()));
    if values.iter().next().is_some() {
        spec.insert("values", JsValue::Object(values));
    }
    if range.iter().next().is_some() {
        let mut numbers = JsObject::new();
        numbers.insert("value", JsValue::Object(range));
        spec.insert("numbers", JsValue::Object(numbers));
    }
    if let Some(JsValue::String(states)) = props.get("states") {
        spec.insert("states", JsValue::String(states.clone()));
    }
    JsValue::Object(spec)
}

/// `finishRoot(graph, scope, props)`: stores the behaviour the rendered root describes, with the
/// slots and texts its parts made.
///
/// # Errors
/// The behaviour spec's or the tabs check's message, or a graph write's.
pub fn finish_root(graph: &mut Graph, scope: &RekaScope, props: &JsValue) -> Result<(), String> {
    let Some(owner) = graph.node(&scope.owner_id).cloned() else {
        return Ok(());
    };
    let spec = root_spec(&scope.kind, props);
    let mut behaviour = graph.behaviour_from_spec(&owner, &spec)?;
    let JsValue::Object(object) = &mut behaviour else {
        return Ok(());
    };
    let mut parts = match object.get("parts") {
        Some(JsValue::Object(parts)) => parts.clone(),
        _ => JsObject::new(),
    };
    for (part, id) in &scope.slots {
        parts.insert(part, JsValue::String(id.0.clone()));
    }
    object.insert("parts", JsValue::Object(parts));
    let mut texts = match object.get("texts") {
        Some(JsValue::Object(texts)) => texts.clone(),
        _ => JsObject::new(),
    };
    for (value, id) in &scope.texts {
        let mut binding = JsObject::new();
        binding.insert("propertyId", JsValue::String(id.0.clone()));
        texts.insert(value, JsValue::Object(binding));
    }
    object.insert("texts", JsValue::Object(texts));
    graph.validate_choice_values(&owner, &behaviour)?;
    let entries = with_behaviour(&owner, Some(&behaviour))?;
    graph.update_node(
        &scope.owner_id,
        NodePatch(vec![NodeField::Plugindata(Slot::Value(entries))]),
    )
}
