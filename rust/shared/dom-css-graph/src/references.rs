//! `referenceValues`, `placementOnly` and `referencedLayers` (`export/components/references.ts`):
//! what a generated component's references set, over state elements and component models the
//! driver takes as plain data (`stateElementOf` and `componentModelOf` in `graph.ts`).

use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::icons::read_icon;
use scene_graph::types::{JsString, NodeType, SceneNode};
use sg_script::read::invalid;

use crate::behaviour::{layer_kind, member as value_member};
use crate::drawn;
use crate::read::R;

type Units = Vec<u16>;

fn units(text: &str) -> Units {
    js_value::units(text)
}

// ---- reading the driver's plain data ----

fn object<'a>(value: Option<&'a Json>, what: &str) -> R<&'a Json> {
    match value {
        Some(object @ Json::Obj(_)) => Ok(object),
        _ => Err(invalid(format!("{what} must be an object"))),
    }
}

fn list<'a>(value: Option<&'a Json>, what: &str) -> R<&'a [Json]> {
    match value {
        Some(Json::Arr(items)) => Ok(items),
        _ => Err(invalid(format!("{what} must be a list"))),
    }
}

/// `value ?? fallback`.
fn or<'a>(value: Option<&'a Json>, fallback: &'a Json) -> &'a Json {
    match value {
        None | Some(Json::Null) => fallback,
        Some(other) => other,
    }
}

fn text(item: &Json, key: &str) -> R<Units> {
    match item.get(key) {
        Some(Json::Str(text)) => Ok(text.clone()),
        _ => Err(invalid(format!("\"{key}\" must be a string"))),
    }
}

fn boolean(item: &Json, key: &str) -> R<bool> {
    match item.get(key) {
        Some(Json::Bool(flag)) => Ok(*flag),
        _ => Err(invalid(format!("\"{key}\" must be a boolean"))),
    }
}

/// `plainStyle(value)`: an object of text.
fn style(value: &Json) -> R<JsObject> {
    let Json::Obj(entries) = value else {
        return Err(invalid("\"style\" must be an object"));
    };
    let mut out = JsObject::new();
    for (key, item) in entries {
        let Json::Str(text) = item else {
            return Err(invalid("\"style\" values must be text"));
        };
        out.insert(key.as_slice(), JsValue::String(text.clone()));
    }
    Ok(out)
}

// ---- a generated component, as `referenceValues` reads it ----

struct BooleanArg {
    name: Units,
    on: Units,
}

struct States {
    property: Units,
    disabled: Option<Units>,
}

struct Prop {
    name: Units,
    key: Units,
    default: Units,
}

struct Flag {
    name: Units,
    id: Units,
    default: bool,
}

pub struct Component {
    name: Units,
    model: Option<Units>,
    value_prop: bool,
    booleans: Vec<(Units, BooleanArg)>,
    states: Option<States>,
    props: Vec<Prop>,
    texts: Vec<Prop>,
    flags: Vec<Flag>,
}

/// `componentModelOf(value)`.
pub fn component(value: Option<&Json>) -> R<Component> {
    let item = object(value, "a component")?;
    let name = text(item, "name")?;
    let model = match item.get("model") {
        Some(Json::Null) => None,
        Some(Json::Str(model)) => Some(model.clone()),
        _ => return Err(invalid("\"model\" must be text or null")),
    };
    let value_prop = boolean(item, "valueProp")?;
    let args = object(item.get("args"), "\"args\"")?;
    let mut booleans: Vec<(Units, BooleanArg)> = Vec::new();
    for pair in list(args.get("booleans"), "\"booleans\"")? {
        let entry = list(Some(pair), "a boolean arg")?;
        let [Json::Str(property), arg] = entry else {
            return Err(invalid("a boolean arg must be [property, arg]"));
        };
        let arg_object = object(Some(arg), "a boolean arg")?;
        let arg = BooleanArg {
            name: text(arg_object, "name")?,
            on: text(arg_object, "on")?,
        };
        text(arg_object, "off")?;
        // `new Map(pairs)`: a repeated property replaces the value and keeps its place.
        match booleans.iter_mut().find(|(key, _)| key == property) {
            Some(slot) => slot.1 = arg,
            None => booleans.push((property.clone(), arg)),
        }
    }
    let states = match args.get("states") {
        None => None,
        Some(value) => {
            let entry = object(Some(value), "\"states\"")?;
            let disabled = match entry.get("disabled") {
                None => None,
                Some(Json::Str(disabled)) => Some(disabled.clone()),
                Some(_) => return Err(invalid("\"disabled\" must be text")),
            };
            Some(States {
                property: text(entry, "property")?,
                disabled,
            })
        }
    };
    let mut props = Vec::new();
    for prop in list(item.get("props"), "\"props\"")? {
        let entry = object(Some(prop), "a prop")?;
        props.push(Prop {
            name: text(entry, "name")?,
            key: text(entry, "property")?,
            default: text(entry, "default")?,
        });
    }
    let mut texts = Vec::new();
    for prop in list(item.get("texts"), "\"texts\"")? {
        let entry = object(Some(prop), "a text prop")?;
        texts.push(Prop {
            name: text(entry, "name")?,
            key: text(entry, "id")?,
            default: text(entry, "default")?,
        });
    }
    let mut flags = Vec::new();
    for flag in list(item.get("booleans"), "\"booleans\"")? {
        let entry = object(Some(flag), "a boolean prop")?;
        flags.push(Flag {
            name: text(entry, "name")?,
            id: text(entry, "id")?,
            default: boolean(entry, "default")?,
        });
    }
    Ok(Component {
        name,
        model,
        value_prop,
        booleans,
        states,
        props,
        texts,
        flags,
    })
}

fn prop(name: &Units, value: JsValue) -> JsValue {
    let mut out = JsObject::new();
    out.insert("name", JsValue::String(name.clone()));
    out.insert("value", value);
    JsValue::Object(out)
}

/// `referenceValues(graph, instance, component)`: `{ props, model }`.
pub fn reference_values(g: &Graph, instance: &SceneNode, component: &Component) -> R<JsValue> {
    let main = instance
        .id
        .value()
        .and_then(|id| g.instance_main_component(id))
        .and_then(|id| g.node(&id));
    let values: &[(JsString, JsString)] = main
        .and_then(|main| main.component_property_values.value())
        .map_or(&[], |record| &record.0);
    let value_of = |property: &[u16]| values.iter().find(|(key, _)| key.0 == property);
    let mut props = Vec::new();
    let mut model: Option<&Units> = None;
    for (property, arg) in &component.booleans {
        if value_of(property).is_none_or(|(_, value)| value.0 != arg.on) {
            continue;
        }
        let on = component.model.as_ref() == Some(&arg.name)
            || (component.value_prop && arg.name != units("disabled"));
        if on {
            model = Some(&arg.name);
        } else {
            props.push(prop(&arg.name, JsValue::Bool(true)));
        }
    }
    if let Some(states) = &component.states
        && let Some(disabled) = states.disabled.as_ref().filter(|d| !d.is_empty())
        && value_of(&states.property).is_some_and(|(_, value)| value.0 == *disabled)
    {
        props.push(prop(&units("disabled"), JsValue::Bool(true)));
    }
    for item in &component.props {
        if let Some((_, value)) = value_of(&item.key)
            && value.0 != item.default
        {
            props.push(prop(&item.name, JsValue::String(value.0.clone())));
        }
    }
    for item in &component.texts {
        let shown = drawn::shown_text(g, instance, &JsString(item.key.clone()))?;
        if let Some(value) = shown
            && value.0 != item.default
        {
            props.push(prop(&item.name, JsValue::String(value.0)));
        }
    }
    for item in &component.flags {
        let assigned = instance
            .component_property_assignments
            .value()
            .and_then(|record| record.0.iter().find(|(key, _)| key.0 == item.id));
        let value = match assigned {
            Some((_, assigned)) => assigned.0 == units("true"),
            None => item.default,
        };
        if value != item.default {
            props.push(prop(&item.name, JsValue::Bool(value)));
        }
    }
    let mut out = JsObject::new();
    out.insert("props", JsValue::Array(props));
    out.insert(
        "model",
        model.map_or(JsValue::Null, |name| JsValue::String(name.clone())),
    );
    Ok(JsValue::Object(out))
}

// ---- state elements ----

struct Rule {
    label: Units,
    style: JsObject,
}

pub struct Element {
    key: Units,
    kind: Option<Units>,
    base: JsObject,
    rules: Vec<Rule>,
    children: Vec<Node>,
}

enum Node {
    Element(Element),
    Text(Units),
}

/// `stateElementOf(value)`.
pub fn element(value: Option<&Json>) -> R<Element> {
    let item = object(value, "an element")?;
    if item.get("type") != Some(&Json::Str(units("element"))) {
        return Err(invalid("an element must have type \"element\""));
    }
    let kind = match item.get("kind") {
        None => None,
        Some(Json::Str(kind)) => Some(kind.clone()),
        Some(_) => return Err(invalid("\"kind\" must be text")),
    };
    let key = text(item, "key")?;
    let base = style(or(item.get("base"), &Json::Obj(Vec::new())))?;
    let mut rules = Vec::new();
    for rule in list(
        Some(or(item.get("rules"), &Json::Arr(Vec::new()))),
        "\"rules\"",
    )? {
        let entry = object(Some(rule), "a rule")?;
        let label = match or(entry.get("label"), &Json::Str(Vec::new())) {
            Json::Str(label) => label.clone(),
            _ => return Err(invalid("\"label\" must be a string")),
        };
        rules.push(Rule {
            label,
            style: style(or(entry.get("style"), &Json::Obj(Vec::new())))?,
        });
    }
    let mut children = Vec::new();
    for child in list(
        Some(or(item.get("children"), &Json::Arr(Vec::new()))),
        "\"children\"",
    )? {
        let entry = object(Some(child), "a child")?;
        children.push(match entry.get("type") {
            Some(Json::Str(kind)) if *kind == units("element") => {
                Node::Element(element(Some(entry))?)
            }
            Some(Json::Str(kind)) if *kind == units("text") => Node::Text(text(entry, "text")?),
            _ => return Err(invalid("\"type\" must be \"element\" or \"text\"")),
        });
    }
    Ok(Element {
        key,
        kind,
        base,
        rules,
        children,
    })
}

fn style_value(style: &JsObject) -> JsValue {
    JsValue::Object(style.clone())
}

/// The element as the driver encodes it, key by key as `stateElementOf` builds it.
pub fn encode_element(element: &Element) -> JsValue {
    let mut out = JsObject::new();
    out.insert("type", JsValue::string("element"));
    out.insert("key", JsValue::String(element.key.clone()));
    out.insert(
        "kind",
        element
            .kind
            .as_ref()
            .map_or(JsValue::Undefined, |kind| JsValue::String(kind.clone())),
    );
    out.insert("name", JsValue::string(""));
    out.insert("tagName", JsValue::string("div"));
    out.insert("attrs", JsValue::Object(JsObject::new()));
    out.insert("base", style_value(&element.base));
    let rules = element
        .rules
        .iter()
        .map(|rule| {
            let mut entry = JsObject::new();
            entry.insert("label", JsValue::String(rule.label.clone()));
            entry.insert("conditions", JsValue::Array(Vec::new()));
            entry.insert("style", style_value(&rule.style));
            JsValue::Object(entry)
        })
        .collect();
    out.insert("rules", JsValue::Array(rules));
    let children = element
        .children
        .iter()
        .map(|child| match child {
            Node::Element(child) => encode_element(child),
            Node::Text(text) => {
                let mut entry = JsObject::new();
                entry.insert("type", JsValue::string("text"));
                entry.insert("text", JsValue::String(text.clone()));
                JsValue::Object(entry)
            }
        })
        .collect();
    out.insert("children", JsValue::Array(children));
    JsValue::Object(out)
}

/// `PLACEMENT.test(property)`, over UTF-16 units (`.` skips line terminators).
fn is_placement(property: &[u16]) -> bool {
    const WHOLE: [&str; 25] = [
        "position",
        "inset",
        "left",
        "top",
        "right",
        "bottom",
        "width",
        "height",
        "min-width",
        "max-width",
        "min-height",
        "max-height",
        "margin",
        "flex",
        "flex-grow",
        "flex-shrink",
        "flex-basis",
        "align-self",
        "justify-self",
        "order",
        "transform",
        "transform-origin",
        "rotate",
        "translate",
        "scale",
    ];
    // `(-.+)?`: a dash and at least one character that is not a line terminator.
    let suffixed = |prefix: &str| {
        let head = units(prefix);
        property.strip_prefix(head.as_slice()).is_some_and(|rest| {
            rest.split_first().is_some_and(|(dash, tail)| {
                *dash == u16::from(b'-')
                    && !tail.is_empty()
                    && tail
                        .iter()
                        .all(|unit| !matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029))
            })
        })
    };
    WHOLE.iter().any(|name| units(name) == property)
        || units("z-index") == property
        || suffixed("margin")
        || ["grid-area", "grid-column", "grid-row"]
            .iter()
            .any(|name| units(name) == property || suffixed(name))
}

/// `placement(style)` of `placementOnly`.
fn placement(style: &JsObject) -> JsObject {
    let mut out = JsObject::new();
    for (property, value) in style.iter() {
        let visibility = property == units("display").as_slice()
            && matches!(value, JsValue::String(text) if *text == units("none") || *text == units("revert"));
        if is_placement(property) || visibility {
            out.insert(property, value.clone());
        }
    }
    out
}

/// `placementOnly(element)`.
fn placement_only(element: &mut Element) {
    element.base = placement(&element.base);
    let rules = std::mem::take(&mut element.rules);
    element.rules = rules
        .into_iter()
        .map(|rule| Rule {
            label: rule.label,
            style: placement(&rule.style),
        })
        .filter(|rule| !rule.style.is_empty())
        .collect();
}

/// `placementOnly` on an element, as the op returns it.
pub fn placement_only_op(mut element: Element) -> JsValue {
    placement_only(&mut element);
    encode_element(&element)
}

// ---- referencedLayers ----

/// `ownerId(graph, component)`.
fn owner_id(g: &Graph, component: &SceneNode) -> JsString {
    let parent = component
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .filter(|id| !id.0.is_empty())
        .and_then(|id| g.node(id));
    match parent {
        Some(parent) if parent.type_.value() == Some(&NodeType::ComponentSet) => {
            parent.id.value().cloned().unwrap_or_default()
        }
        _ => component.id.value().cloned().unwrap_or_default(),
    }
}

fn locale_order(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    scene_graph::scene::components::locale_compare(a, b)
        .partial_cmp(&0.0)
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// `usedLayer(graph, variantIds, element, references)`.
fn used_layer(
    g: &Graph,
    variants: &[JsString],
    element: &Element,
    references: &[(Units, Component)],
) -> R<Option<JsValue>> {
    let path = element
        .key
        .split(|unit| *unit == 0)
        .next()
        .unwrap_or_default();
    let mut found = Vec::new();
    for id in variants {
        found.push(g.find_layer_by_path(id, &JsString(path.to_vec()))?);
    }
    let node = found
        .into_iter()
        .flatten()
        .filter_map(|id| g.node(&id))
        .find(|node| {
            let kind = layer_kind(g, Some(node));
            match (&kind, &element.kind) {
                (JsValue::Undefined, None) => true,
                (JsValue::String(a), Some(b)) => a == b,
                _ => false,
            }
        });
    let Some(node) = node else {
        return Ok(None);
    };
    let main = if node.type_.value() == Some(&NodeType::Instance) {
        node.id
            .value()
            .and_then(|id| g.instance_main_component(id))
            .and_then(|id| g.node(&id))
    } else {
        None
    };
    let model = main
        .filter(|main| drawn::draws_as_main(g, node, main))
        .and_then(|main| {
            let id = owner_id(g, main);
            references.iter().find(|(key, _)| *key == id.0)
        });
    if let Some((_, model)) = model {
        let values = reference_values(g, node, model)?;
        let mut out = JsObject::new();
        out.insert("type", JsValue::string("reference"));
        out.insert("component", JsValue::String(model.name.clone()));
        if let JsValue::Object(values) = values {
            for (key, value) in values.iter() {
                out.insert(key, value.clone());
            }
        }
        return Ok(Some(JsValue::Object(out)));
    }
    let Some(icon) = read_icon(node) else {
        return Ok(None);
    };
    let named =
        !matches!(value_member(&icon, "options"), Some(options) if *options != JsValue::Undefined);
    if !named || g.is_icon_modified(node, &mut locale_order)? {
        return Ok(None);
    }
    let mut out = JsObject::new();
    out.insert("type", JsValue::string("icon"));
    out.insert(
        "icon",
        value_member(&icon, "name")
            .cloned()
            .unwrap_or(JsValue::Undefined),
    );
    Ok(Some(JsValue::Object(out)))
}

fn visit(
    g: &Graph,
    variants: &[JsString],
    element: &mut Element,
    references: &[(Units, Component)],
    taken: &[Units],
    used: &mut Vec<(Units, JsValue)>,
) -> R<()> {
    for child in &mut element.children {
        let Node::Element(child) = child else {
            continue;
        };
        if taken.contains(&child.key) {
            continue;
        }
        let Some(layer) = used_layer(g, variants, child, references)? else {
            visit(g, variants, child, references, taken, used)?;
            continue;
        };
        let reference = matches!(value_member(&layer, "type"), Some(JsValue::String(kind)) if *kind == units("reference"));
        used.push((child.key.clone(), layer));
        child.children = Vec::new();
        if reference {
            placement_only(child);
        }
    }
    Ok(())
}

/// The `referencedLayers` op: `{ used: [[key, layer], ...], root }`.
pub fn referenced_layers(
    g: &Graph,
    mut root: Element,
    variants: &[JsString],
    references: &[(Units, Component)],
    taken: &[Units],
) -> R<JsValue> {
    let mut used = Vec::new();
    visit(g, variants, &mut root, references, taken, &mut used)?;
    let mut out = JsObject::new();
    out.insert(
        "used",
        JsValue::Array(
            used.into_iter()
                .map(|(key, layer)| JsValue::Array(vec![JsValue::String(key), layer]))
                .collect(),
        ),
    );
    out.insert("root", encode_element(&root));
    Ok(JsValue::Object(out))
}
