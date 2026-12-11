//! `export/behaviours.ts` with the Reka tables of `behaviours/index.ts`: how a main component
//! with a behaviour is written as Reka UI elements.

use indexmap::{IndexMap, IndexSet};
use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::read_behaviour;
use scene_graph::scene::slots::slot_property_id;
use scene_graph::types::{ComponentPropertyReferenceField, JsString, SceneNode};

use crate::values::{prop, s};

/// `rekaRole(type) != undefined`: whether the type names a Reka element.
#[must_use]
pub fn is_reka_element(kind: &str) -> bool {
    reka_role(kind).is_some()
}

/// `rekaRole(type)?.role === 'root'`: whether a Reka element is a behaviour's root.
#[must_use]
pub fn is_reka_root(kind: &str) -> bool {
    reka_role(kind).is_some_and(|role| matches!(role, Role::Root(_)))
}

pub(crate) fn reka_role(kind: &str) -> Option<Role> {
    let (namespace, part) = kind.split_once('.')?;
    PARTS
        .iter()
        .find(|(name, _)| *name == namespace)
        .and_then(|(_, parts)| parts.iter().find(|(name, _)| *name == part))
        .map(|(_, role)| *role)
}

/// A Reka element's role (`RekaRole`).
#[derive(Clone, Copy)]
pub(crate) enum Role {
    Root(&'static str),
    Part(&'static str),
    Repeat(&'static str),
    Input(&'static str),
    Frame,
}

/// `REKA_PARTS`, in the order the TS table has them.
const PARTS: &[(&str, &[(&str, Role)])] = &[
    ("Button", &[("Root", Role::Root("button"))]),
    ("Toggle", &[("Root", Role::Root("toggle"))]),
    (
        "Switch",
        &[
            ("Root", Role::Root("switch")),
            ("Thumb", Role::Part("thumb")),
        ],
    ),
    (
        "Checkbox",
        &[
            ("Root", Role::Root("checkbox")),
            ("Indicator", Role::Part("indicator")),
        ],
    ),
    (
        "RadioGroup",
        &[
            ("Root", Role::Root("radioGroup")),
            ("Item", Role::Root("radio")),
            ("Indicator", Role::Part("indicator")),
        ],
    ),
    (
        "ToggleGroup",
        &[
            ("Root", Role::Root("toggleGroup")),
            ("Item", Role::Root("toggle")),
        ],
    ),
    (
        "Slider",
        &[
            ("Root", Role::Root("slider")),
            ("Track", Role::Part("track")),
            ("Range", Role::Part("range")),
            ("Thumb", Role::Part("thumb")),
        ],
    ),
    (
        "Progress",
        &[
            ("Root", Role::Root("progress")),
            ("Track", Role::Part("track")),
            ("Indicator", Role::Part("indicator")),
        ],
    ),
    (
        "Tabs",
        &[
            ("Root", Role::Root("tabs")),
            ("List", Role::Part("list")),
            ("Trigger", Role::Repeat("list")),
            ("Content", Role::Repeat("panels")),
        ],
    ),
    (
        "Collapsible",
        &[
            ("Root", Role::Root("collapsible")),
            ("Trigger", Role::Part("trigger")),
            ("Content", Role::Part("content")),
        ],
    ),
    (
        "Accordion",
        &[
            ("Root", Role::Root("accordion")),
            ("Item", Role::Root("collapsible")),
            ("Header", Role::Frame),
            ("Trigger", Role::Part("trigger")),
            ("Content", Role::Part("content")),
        ],
    ),
    (
        "NumberField",
        &[
            ("Root", Role::Root("numberField")),
            ("Input", Role::Input("text")),
            ("Increment", Role::Part("increment")),
            ("Decrement", Role::Part("decrement")),
        ],
    ),
    (
        "TextField",
        &[
            ("Root", Role::Root("textField")),
            ("Input", Role::Input("value")),
        ],
    ),
    (
        "Textarea",
        &[
            ("Root", Role::Root("textarea")),
            ("Input", Role::Input("value")),
        ],
    ),
];

/// `ROOTS`: the namespace and element a behaviour kind's component is written as.
fn root_of(kind: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        "button" => ("Button", "Root"),
        "toggle" => ("Toggle", "Root"),
        "switch" => ("Switch", "Root"),
        "checkbox" => ("Checkbox", "Root"),
        "radio" => ("RadioGroup", "Item"),
        "radioGroup" => ("RadioGroup", "Root"),
        "toggleGroup" => ("ToggleGroup", "Root"),
        "slider" => ("Slider", "Root"),
        "progress" => ("Progress", "Root"),
        "tabs" => ("Tabs", "Root"),
        "collapsible" => ("Collapsible", "Root"),
        "accordion" => ("Accordion", "Root"),
        "numberField" => ("NumberField", "Root"),
        "textField" => ("TextField", "Root"),
        "textarea" => ("Textarea", "Root"),
        _ => return None,
    })
}

/// `RekaExport`: element names by layer, props a layer adds, and containers written as children.
#[derive(Clone, Default)]
pub struct RekaExport {
    pub tags: IndexMap<JsString, String>,
    pub props: IndexMap<JsString, Vec<JsValue>>,
    pub flatten: IndexSet<JsString>,
}

impl RekaExport {
    /// `mergeReka(outer, inner)`: the inner entries win.
    #[must_use]
    pub fn merged(&self, inner: Option<&RekaExport>) -> RekaExport {
        let mut out = self.clone();
        if let Some(inner) = inner {
            out.tags.extend(inner.tags.clone());
            out.props.extend(inner.props.clone());
            out.flatten.extend(inner.flatten.iter().cloned());
        }
        out
    }
}

/// `elementFor(namespace, match)`: the first element of the namespace whose role matches.
fn element_for(namespace: &str, matches: impl Fn(Role) -> bool) -> Option<String> {
    let parts = PARTS.iter().find(|(name, _)| *name == namespace)?.1;
    parts
        .iter()
        .find(|(_, role)| matches(*role))
        .map(|(element, _)| format!("{namespace}.{element}"))
}

fn member(value: &JsValue, key: &str) -> JsValue {
    ops::get(value, key).unwrap_or(JsValue::Undefined)
}

fn entries(value: &JsValue) -> Vec<(Vec<u16>, JsValue)> {
    match value {
        JsValue::Object(object) => object
            .iter()
            .map(|(k, v)| (k.to_vec(), v.clone()))
            .collect(),
        _ => Vec::new(),
    }
}

fn has_own(value: &JsValue, key: &[u16]) -> bool {
    matches!(value, JsValue::Object(object) if object.keys().any(|k| k == key))
}

fn text_of(value: &JsValue) -> Option<Vec<u16>> {
    match value {
        JsValue::String(units) => Some(units.clone()),
        _ => None,
    }
}

/// `rootProps(graph, owner)`: the behaviour a root binds, as props.
fn root_props(graph: &Graph, owner: &SceneNode, behaviour: &JsValue) -> Vec<JsValue> {
    let properties = graph.behaviour_properties(owner);
    let name_of = |id: Option<Vec<u16>>| -> Option<Vec<u16>> {
        let id = id?;
        properties
            .iter()
            .find(|item| item.id.0 == id)
            .map(|item| item.name.0.clone())
    };
    let texts = member(behaviour, "texts");
    let mut props = Vec::new();
    for (value_id, binding) in entries(&member(behaviour, "booleans")) {
        if has_own(&texts, &value_id) {
            continue;
        }
        let Some(name) = name_of(text_of(&member(&binding, "propertyId"))) else {
            continue;
        };
        let on = member(&binding, "on");
        let off = member(&binding, "off");
        let truthy = |v: &JsValue| ops::truthy(v);
        let value = if truthy(&on) || truthy(&off) {
            let mut object = js_value::JsObject::new();
            object.insert("property", JsValue::String(name));
            for (key, v) in [("on", on), ("off", off)] {
                if !matches!(v, JsValue::Undefined) {
                    object.insert(key, v);
                }
            }
            JsValue::Object(object)
        } else {
            JsValue::String(name)
        };
        let key = if value_id == "value".encode_utf16().collect::<Vec<u16>>() {
            "modelValue".encode_utf16().collect()
        } else {
            value_id
        };
        props.push(JsValue::Array(vec![JsValue::String(key), value]));
    }
    let range = member(&member(behaviour, "numbers"), "value");
    if matches!(range, JsValue::Object(_)) {
        for key in ["min", "max", "step"] {
            let value = member(&range, key);
            if !matches!(value, JsValue::Undefined) {
                props.push(prop(key, value));
            }
        }
        let default = member(&range, "default");
        if !matches!(default, JsValue::Undefined) {
            props.push(prop("defaultValue", default));
        }
    }
    let states = member(behaviour, "states");
    if let Some(name) = name_of(text_of(&member(&states, "propertyId")))
        && matches!(states, JsValue::Object(_))
    {
        props.push(JsValue::Array(vec![s("states"), JsValue::String(name)]));
    }
    props
}

fn descendants<'g>(graph: &'g Graph, id: &JsString, out: &mut Vec<&'g SceneNode>) {
    for child in graph.get_children(id) {
        if let Some(node) = graph.node(&child) {
            out.push(node);
            descendants(graph, &child, out);
        }
    }
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

/// `exportPart(graph, namespace, layer, partId, result)`.
fn export_part(
    graph: &Graph,
    namespace: &str,
    layer: &SceneNode,
    part_id: &[u16],
    result: &mut RekaExport,
) {
    let part_text = String::from_utf16_lossy(part_id);
    let tag = element_for(
        namespace,
        |role| matches!(role, Role::Part(p) if p == part_text),
    );
    let repeated = element_for(
        namespace,
        |role| matches!(role, Role::Repeat(p) if p == part_text),
    );
    let layer_id = id_of(layer);
    match tag {
        Some(tag) => {
            result.tags.insert(layer_id.clone(), tag);
        }
        None => {
            result.flatten.insert(layer_id.clone());
        }
    }
    for child in graph.get_children(&layer_id) {
        if let Some(repeated) = &repeated {
            result.tags.insert(child.clone(), repeated.clone());
        }
        let item = graph
            .node(&child)
            .filter(|node| kind(node) == "INSTANCE")
            .and_then(|_| graph.instance_main_component(&child))
            .and_then(|main| graph.node(&main));
        if part_text != "items" {
            continue;
        }
        let Some(item) = item else { continue };
        let set = item
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|id| graph.node(id));
        result
            .tags
            .insert(child.clone(), format!("{namespace}.Item"));
        let of = match set {
            Some(set) if kind(set) == "COMPONENT_SET" => id_of(set),
            _ => id_of(item),
        };
        result
            .props
            .insert(child, vec![prop("of", JsValue::String(of.0))]);
    }
}

/// `rekaExport(graph, owner)`: `None` for a layer that is not a main component with a behaviour.
#[must_use]
pub fn reka_export(graph: &Graph, owner: &SceneNode) -> Option<RekaExport> {
    let behaviour = read_behaviour(owner)?;
    if !matches!(kind(owner), "COMPONENT" | "COMPONENT_SET") {
        return None;
    }
    let behaviour_kind = String::from_utf16_lossy(&text_of(&member(&behaviour, "kind"))?);
    let (namespace, element) = root_of(&behaviour_kind)?;
    let owner_id = id_of(owner);
    let mut result = RekaExport::default();
    result
        .tags
        .insert(owner_id.clone(), format!("{namespace}.{element}"));
    result
        .props
        .insert(owner_id.clone(), root_props(graph, owner, &behaviour));
    // `textIds`: a text property's id to the value that shows it.
    let mut text_ids: Vec<(Option<Vec<u16>>, Vec<u16>)> = Vec::new();
    for (value_id, binding) in entries(&member(&behaviour, "texts")) {
        text_ids.push((text_of(&member(&binding, "propertyId")), value_id));
    }
    let parts = member(&behaviour, "parts");
    let mut layers = Vec::new();
    descendants(graph, &owner_id, &mut layers);
    for layer in layers {
        if kind(layer) == "INSTANCE" {
            continue;
        }
        let slot = slot_property_id(layer);
        let part_id = entries(&parts)
            .into_iter()
            .find(|(_, id)| text_of(id).is_some_and(|id| Some(JsString(id)) == slot))
            .map(|(part_id, _)| part_id);
        if let Some(part_id) = part_id {
            export_part(graph, namespace, layer, &part_id, &mut result);
            continue;
        }
        let reference = layer
            .component_property_references
            .value()
            .and_then(|refs| {
                refs.iter()
                    .find(|r| r.field == ComponentPropertyReferenceField::Text)
            });
        let value_id = reference.and_then(|reference| {
            text_ids
                .iter()
                .rev()
                .find(|(property, _)| {
                    property.as_deref() == Some(reference.property_id.0.as_slice())
                })
                .map(|(_, value)| value.clone())
        });
        if kind(layer) == "TEXT"
            && let Some(value_id) = value_id
        {
            let wanted = String::from_utf16_lossy(&value_id);
            if let Some(tag) = element_for(
                namespace,
                |role| matches!(role, Role::Input(p) if p == wanted),
            ) {
                result.tags.insert(id_of(layer), tag);
            }
        }
    }
    Some(result)
}
