//! `behaviourArgs` (`behaviours/args.ts`), `layerKind` and `ownerVariants` (`behaviours/states`).

use std::collections::HashSet;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::read_behaviour;
use scene_graph::scene::icons::read_icon;
use scene_graph::types::{ComponentPropertyDefinition, ComponentPropertyType, JsString, SceneNode};

/// `value[key]` of a record.
pub(crate) fn member<'v>(value: &'v JsValue, key: &str) -> Option<&'v JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

/// A string member, as text units; `undefined` and absent are both `None`.
pub(crate) fn string_member<'v>(value: &'v JsValue, key: &str) -> Option<&'v Vec<u16>> {
    match member(value, key) {
        Some(JsValue::String(text)) => Some(text),
        _ => None,
    }
}

/// `booleanArgName(kind, valueId)`.
fn boolean_arg_name(kind: &[u16], value_id: &[u16]) -> Vec<u16> {
    if value_id != js_value::units("value") {
        return value_id.to_vec();
    }
    js_value::units(if kind == js_value::units("toggle") {
        "pressed"
    } else {
        "checked"
    })
}

pub(crate) fn string(text: &[u16]) -> JsValue {
    JsValue::String(text.to_vec())
}

pub(crate) fn object(members: Vec<(&str, JsValue)>) -> JsValue {
    let mut out = JsObject::new();
    for (key, value) in members {
        out.insert(key, value);
    }
    JsValue::Object(out)
}

/// `behaviourArgs(graph, set)`: `null` when the set has no behaviour.
pub fn behaviour_args(g: &Graph, set: &SceneNode) -> JsValue {
    let Some(behaviour) = read_behaviour(set) else {
        return JsValue::Null;
    };
    let variants: Vec<&ComponentPropertyDefinition> = g
        .behaviour_properties(set)
        .into_iter()
        .filter(|item| item.type_ == ComponentPropertyType::Variant)
        .collect();
    let variant = |id: &[u16]| variants.iter().find(|item| item.id.0 == id).copied();
    let kind = string_member(&behaviour, "kind")
        .cloned()
        .unwrap_or_default();
    let booleans_record = member(&behaviour, "booleans");

    let mut booleans: Vec<(JsValue, JsValue)> = Vec::new();
    if let Some(JsValue::Object(record)) = booleans_record {
        for (value_id, binding) in record.iter() {
            let Some(property_id) = string_member(binding, "propertyId") else {
                continue;
            };
            let (on, off) = (string_member(binding, "on"), string_member(binding, "off"));
            let (Some(definition), Some(on), Some(off)) = (variant(property_id), on, off) else {
                continue;
            };
            if value_id == js_value::units("filled") {
                continue;
            }
            let options: HashSet<&Vec<u16>> = definition
                .variant_options
                .value()
                .into_iter()
                .flatten()
                .map(|option| &option.0)
                .collect();
            if options.len() != 2 || !options.contains(on) || !options.contains(off) {
                continue;
            }
            booleans.push((
                JsValue::String(definition.name.0.clone()),
                object(vec![
                    ("name", string(&boolean_arg_name(&kind, value_id))),
                    ("on", string(on)),
                    ("off", string(off)),
                ]),
            ));
        }
    }
    // Map keys are the property names: a later binding of the same property replaces the entry
    // in place, as `Map.prototype.set` does.
    let mut unique: Vec<(JsValue, JsValue)> = Vec::new();
    for (key, value) in booleans {
        match unique.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => unique.push((key, value)),
        }
    }

    let states_record = member(&behaviour, "states");
    let states_property = states_record
        .and_then(|s| string_member(s, "propertyId"))
        .and_then(|id| variant(id));
    let states = match (states_record, states_property) {
        (Some(record), Some(property)) => object(vec![
            ("property", JsValue::String(property.name.0.clone())),
            (
                "rest",
                string_member(record, "rest").map_or_else(
                    || JsValue::String(property.default_value.0.clone()),
                    |rest| string(rest),
                ),
            ),
            (
                "disabled",
                string_member(record, "disabled").map_or(JsValue::Undefined, |d| string(d)),
            ),
        ]),
        _ => JsValue::Undefined,
    };

    let filled = filled_arg(&behaviour, &variant);
    let mut out = vec![("booleans", JsValue::Map(unique)), ("states", states)];
    if let Some(filled) = filled {
        out.push(("filled", filled));
    }
    object(out)
}

/// `filledArg(behaviour, variant)`.
fn filled_arg<'d>(
    behaviour: &JsValue,
    variant: &dyn Fn(&[u16]) -> Option<&'d ComponentPropertyDefinition>,
) -> Option<JsValue> {
    let binding = match member(behaviour, "booleans") {
        Some(JsValue::Object(record)) => record.get("filled")?,
        _ => return None,
    };
    let definition = variant(string_member(binding, "propertyId")?)?;
    let (on, off) = (
        string_member(binding, "on")?,
        string_member(binding, "off")?,
    );
    Some(object(vec![
        ("property", JsValue::String(definition.name.0.clone())),
        ("on", string(on)),
        ("off", string(off)),
    ]))
}

/// `layerKind(graph, node)`: what a layer draws other than its own box.
pub fn layer_kind(g: &Graph, node: Option<&SceneNode>) -> JsValue {
    let Some(node) = node else {
        return JsValue::Undefined;
    };
    if node.type_.value() == Some(&scene_graph::types::NodeType::Instance) {
        let owner = node
            .id
            .value()
            .and_then(|id| g.instance_main_component(id))
            .and_then(|main| g.node(&main))
            .and_then(|main| g.behaviour_owner(main));
        let mut text = js_value::units("instance ");
        text.extend(owner.and_then(|o| o.id.value()).map_or(&[][..], |id| &id.0));
        return JsValue::String(text);
    }
    match read_icon(node) {
        Some(icon) => {
            let mut text = js_value::units("icon ");
            match member(&icon, "name") {
                Some(JsValue::String(name)) => text.extend(name),
                _ => text.extend(js_value::units("undefined")),
            }
            JsValue::String(text)
        }
        None => JsValue::Undefined,
    }
}

/// `ownerVariants(graph, owner)`, as the ids of the nodes it returns.
pub fn owner_variants(g: &Graph, owner: &SceneNode) -> Vec<JsString> {
    let own = || owner.id.value().cloned().into_iter().collect::<Vec<_>>();
    if owner.type_.value() != Some(&scene_graph::types::NodeType::ComponentSet) {
        return own();
    }
    let Some(id) = owner.id.value() else {
        return Vec::new();
    };
    g.get_children(id)
        .into_iter()
        .filter(|child| {
            g.node(child)
                .is_some_and(|n| n.type_.value() == Some(&scene_graph::types::NodeType::Component))
        })
        .collect()
}

// ---- variantConditions ----

fn units_of(text: &str) -> Vec<u16> {
    js_value::units(text)
}

/// `{ type, ... }` conditions, in the key order the TS literals write.
fn condition(members: Vec<(&str, JsValue)>) -> JsValue {
    object(members)
}

fn prop_condition(name: &[u16], value: &[u16]) -> JsValue {
    condition(vec![
        ("type", JsValue::string("prop")),
        ("name", string(name)),
        ("value", string(value)),
    ])
}

/// A value's condition: what it adds to a variant's conditions, or `None` for its rest value.
type ValueCondition<'a> = Box<dyn Fn(&[u16]) -> Option<JsValue> + 'a>;

/// `booleanCondition(arg)`.
fn boolean_condition<'a>(name: Vec<u16>, off: Vec<u16>) -> ValueCondition<'a> {
    Box::new(move |value| {
        if value == off.as_slice() {
            return None;
        }
        if name == units_of("disabled") {
            return Some(condition(vec![("type", JsValue::string("disabled"))]));
        }
        let state = [("checked", "checked"), ("pressed", "on"), ("open", "open")]
            .iter()
            .find(|(key, _)| units_of(key) == name)
            .map(|(_, state)| *state);
        Some(match state {
            Some(state) => condition(vec![
                ("type", JsValue::string("state")),
                ("value", JsValue::string(state)),
            ]),
            None => prop_condition(&name, value),
        })
    })
}

/// `interactionCondition(set, states)`.
fn interaction_condition<'a>(
    set: &SceneNode,
    property: Vec<u16>,
    rest: Vec<u16>,
    disabled: Option<Vec<u16>>,
) -> ValueCondition<'a> {
    let behaviour = read_behaviour(set);
    let within = behaviour.as_ref().is_some_and(|b| {
        string_member(b, "kind").is_some_and(|kind| {
            ["slider", "textField", "textarea", "numberField"]
                .iter()
                .any(|k| units_of(k) == *kind)
        })
    });
    let states_of = behaviour.as_ref().and_then(|b| member(b, "states"));
    let mut by_value: Vec<(Vec<u16>, JsValue)> = Vec::new();
    let mut set_value =
        |value: Vec<u16>, entry: JsValue| match by_value.iter_mut().find(|(k, _)| *k == value) {
            Some(slot) => slot.1 = entry,
            None => by_value.push((value, entry)),
        };
    for state in ["hover", "pressed", "focus"] {
        let value = states_of.and_then(|s| string_member(s, state));
        if let Some(value) = value.filter(|v| **v != rest) {
            let mut members = vec![
                ("type", JsValue::string("interaction")),
                ("state", JsValue::string(state)),
            ];
            if state == "focus" && within {
                members.push(("within", JsValue::Bool(true)));
            }
            set_value(value.clone(), condition(members));
        }
    }
    if let Some(disabled) = disabled {
        set_value(
            disabled,
            condition(vec![("type", JsValue::string("disabled"))]),
        );
    }
    Box::new(move |value| {
        if value == rest.as_slice() {
            return None;
        }
        // A value the behaviour does not map to a state still shows its variant, as a prop.
        Some(
            by_value
                .iter()
                .find(|(k, _)| k == value)
                .map_or_else(|| prop_condition(&property, value), |(_, c)| c.clone()),
        )
    })
}

/// `variantConditions(graph, set)(variant)` for each of `variants`: a list of conditions per
/// variant, or `null` for one that leaves a property out.
pub fn variant_conditions(g: &Graph, set: &SceneNode, variants: &[&SceneNode]) -> JsValue {
    let args = behaviour_args(g, set);
    let booleans: &[(JsValue, JsValue)] = match member(&args, "booleans") {
        Some(JsValue::Map(entries)) => entries,
        _ => &[],
    };
    let states = match member(&args, "states") {
        Some(states @ JsValue::Object(_)) => Some(states),
        _ => None,
    };
    let filled = member(&args, "filled");
    let set_id = set.id.value().cloned().unwrap_or_default();
    let mut by_property: Vec<(Vec<u16>, ValueCondition<'_>)> = Vec::new();
    for definition in g
        .behaviour_properties(set)
        .into_iter()
        .filter(|d| d.type_ == ComponentPropertyType::Variant)
    {
        let name = definition.name.0.clone();
        let boolean = booleans
            .iter()
            .find(|(key, _)| matches!(key, JsValue::String(k) if *k == name))
            .map(|(_, arg)| arg);
        let condition: ValueCondition<'_> = if let Some(arg) = boolean {
            boolean_condition(
                string_member(arg, "name").cloned().unwrap_or_default(),
                string_member(arg, "off").cloned().unwrap_or_default(),
            )
        } else if let Some(states) = states.filter(|s| string_member(s, "property") == Some(&name))
        {
            interaction_condition(
                set,
                name.clone(),
                string_member(states, "rest").cloned().unwrap_or_default(),
                string_member(states, "disabled").cloned(),
            )
        } else if let Some(filled) = filled.filter(|f| string_member(f, "property") == Some(&name))
        {
            let on = string_member(filled, "on").cloned().unwrap_or_default();
            Box::new(move |value| {
                (value == on.as_slice())
                    .then(|| condition(vec![("type", JsValue::string("filled"))]))
            })
        } else {
            let rest = g.variant_default_value(
                &set_id,
                &scene_graph::scene::components::VariantProperty {
                    name: definition.name.clone(),
                    default_value: definition.default_value.clone(),
                    variant_options: definition.variant_options.value().cloned(),
                },
            );
            let name = name.clone();
            Box::new(move |value| {
                (value != rest.0.as_slice()).then(|| prop_condition(&name, value))
            })
        };
        // `new Map(entries)`: a repeated name replaces the value and keeps its place.
        match by_property.iter_mut().find(|(k, _)| *k == name) {
            Some(slot) => slot.1 = condition,
            None => by_property.push((name, condition)),
        }
    }
    JsValue::Array(
        variants
            .iter()
            .map(|variant| {
                let values = variant.component_property_values.value();
                let mut conditions = Vec::new();
                for (property, condition) in &by_property {
                    let Some(value) =
                        values.and_then(|r| r.0.iter().find(|(k, _)| k.0 == *property))
                    else {
                        return JsValue::Null;
                    };
                    if let Some(added) = condition(&value.1.0) {
                        conditions.push(added);
                    }
                }
                JsValue::Array(conditions)
            })
            .collect(),
    )
}
