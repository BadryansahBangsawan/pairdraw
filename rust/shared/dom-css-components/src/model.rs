//! `components/model.ts`: the component a set with a behaviour generates — its markup, its
//! props, the value it binds two ways, and its group's items.

use std::collections::{HashMap, HashSet};

use dom_css_graph::behaviour::behaviour_args;
use dom_css_graph::components::{BUTTON_RESET, input_value};
use dom_css_states::layers::{StateElement, all_elements, element_at_mut};
use dom_css_states::model::{StateStyles, owner_variants, rest_layer_of, state_styles};
use dom_css_states::names::{layer_class_names, prop_attribute};
use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::{behaviour_contract, read_behaviour};
use scene_graph::scene::components::VariantProperty;
use scene_graph::scene::extra::text_binding;
use scene_graph::scene::slots::slot_property_id;
use scene_graph::types::{ComponentPropertyType, JsString, SceneNode};

use crate::fields::{
    RangeModel, TextModel, block_root, free_placed_parts, input_layers, number_input, range_model,
    text_model,
};
use crate::groups::{group_items, is_group};
use crate::model_types::{ComponentBinding, ComponentModel, UsedLayer, VariantProp};
use crate::names::{claim_prop_name, identifier_name};
use crate::properties::{boolean_props, slot_props, text_props};
use crate::repeats::{ChoiceModel, RepeatedPart, active_triggers, element_at, tab_parts};
use crate::shaders::shader_layers;
use crate::tree::{TreeLabels, component_tree};

/// Kinds generated as components so far; the rest keep static stories.
pub const GENERATED_KINDS: [&str; 14] = [
    "button",
    "switch",
    "checkbox",
    "toggle",
    "collapsible",
    "tabs",
    "radioGroup",
    "toggleGroup",
    "accordion",
    "slider",
    "progress",
    "numberField",
    "textField",
    "textarea",
];

/// A group's item kind, which only lives in the group.
fn group_item_kind(item_of: &str) -> Option<&'static str> {
    crate::groups::GROUP_ITEMS
        .iter()
        .find(|(group, _)| *group == item_of)
        .map(|(_, item)| *item)
}

/// What an owner generates as: a group's item when it is one, its own kind, or nothing.
pub fn generated_kind(kind: &str, item_of: Option<&str>) -> Option<&'static str> {
    if let Some(item_of) = item_of {
        return group_item_kind(item_of);
    }
    GENERATED_KINDS
        .iter()
        .copied()
        .find(|generated| *generated == kind)
}

/// Parts each kind renders as a native button, which the reset clears for the design.
fn button_parts(kind: &str) -> &'static [&'static str] {
    match kind {
        "button" | "switch" | "checkbox" => &["root"],
        "collapsible" | "tabs" => &["trigger"],
        "numberField" => &["increment", "decrement"],
        "radioGroupItem" | "toggleGroupItem" => &["root"],
        "accordionItem" => &["trigger"],
        _ => &[],
    }
}

pub fn js_string(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn string_member(value: &JsValue, key: &str) -> Option<String> {
    match member(value, key) {
        Some(JsValue::String(text)) => Some(String::from_utf16_lossy(text)),
        _ => None,
    }
}

fn text_of_value(value: Option<&JsValue>) -> Option<String> {
    match value {
        Some(JsValue::String(text)) => Some(String::from_utf16_lossy(text)),
        _ => None,
    }
}

/// `behaviour.booleans[valueId]`, as the behaviour's own record holds it.
fn boolean_binding(behaviour: &JsValue, value_id: &str) -> Option<JsValue> {
    match member(behaviour, "booleans") {
        Some(JsValue::Object(booleans)) => booleans.get(value_id).cloned(),
        _ => None,
    }
}

/// The boolean args' `[property name, arg name]` pairs in the map's order.
fn boolean_args(args: &JsValue) -> Vec<(String, String)> {
    let Some(JsValue::Map(entries)) = member(args, "booleans") else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|(property, arg)| {
            let JsValue::String(property) = property else {
                return None;
            };
            Some((
                String::from_utf16_lossy(property),
                string_member(arg, "name").unwrap_or_default(),
            ))
        })
        .collect()
}

fn states_property(args: &JsValue) -> Option<String> {
    member(args, "states").and_then(|states| string_member(states, "property"))
}

fn filled_property(args: &JsValue) -> Option<String> {
    member(args, "filled").and_then(|filled| string_member(filled, "property"))
}

fn states_disabled(args: &JsValue) -> bool {
    matches!(
        member(args, "states").and_then(|states| member(states, "disabled")),
        Some(JsValue::String(_))
    )
}

fn empty_args() -> JsValue {
    let mut object = JsObject::new();
    object.insert("booleans", JsValue::Map(Vec::new()));
    JsValue::Object(object)
}

fn uniq(values: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(values.len());
    for value in values {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

/// Layer paths of the slot frames that draw each part, the same in every variant.
fn part_paths(graph: &Graph, set: &SceneNode, behaviour: &JsValue) -> HashMap<String, String> {
    let mut part_of_slot: HashMap<String, String> = HashMap::new();
    if let Some(JsValue::Object(parts)) = member(behaviour, "parts") {
        for (part, slot) in parts.iter() {
            if let JsValue::String(slot) = slot {
                part_of_slot.insert(
                    String::from_utf16_lossy(slot),
                    String::from_utf16_lossy(part),
                );
            }
        }
    }
    let mut paths = HashMap::new();
    for variant in owner_variants(graph, set) {
        let Some(variant_id) = variant.id.value() else {
            continue;
        };
        for child in graph.get_children(variant_id) {
            visit_layer(graph, variant_id, &child, &part_of_slot, &mut paths);
        }
    }
    paths
}

fn visit_layer(
    graph: &Graph,
    variant_id: &JsString,
    id: &JsString,
    part_of_slot: &HashMap<String, String>,
    paths: &mut HashMap<String, String>,
) {
    let Some(node) = graph.node(id) else {
        return;
    };
    if let Some(part) = slot_property_id(node).and_then(|slot| {
        part_of_slot
            .get(&String::from_utf16_lossy(&slot.0))
            .cloned()
    }) && let Ok(path) = graph.layer_path(variant_id, id)
    {
        paths.insert(String::from_utf16_lossy(&path.0), part);
    }
    for child in graph.get_children(id) {
        visit_layer(graph, variant_id, &child, part_of_slot, paths);
    }
}

/// Each layer's behaviour part: the root, and the slot frames that draw the others.
fn behaviour_parts(
    graph: &Graph,
    set: &SceneNode,
    behaviour: &JsValue,
    root: &StateElement,
) -> HashMap<String, String> {
    let paths = part_paths(graph, set, behaviour);
    let kind = string_member(behaviour, "kind").unwrap_or_default();
    let contract = behaviour_contract(&kind)
        .map(|contract| contract.parts)
        .unwrap_or(&[]);
    let mut parts = HashMap::from([(root.key.clone(), "root".to_owned())]);
    for element in all_elements(root) {
        let Some(part) = paths.get(&element.key) else {
            continue;
        };
        if contract.iter().any(|item| item.id == part) {
            parts.insert(element.key.clone(), part.clone());
        }
    }
    parts
}

/// Clears the native button look from the parts a kind renders as buttons.
fn reset_buttons(
    kind: &str,
    parts: &HashMap<String, String>,
    repeated: &[(String, RepeatedPart)],
    root: &mut StateElement,
) {
    let wanted = button_parts(kind);
    let all = parts
        .iter()
        .map(|(key, part)| (key.clone(), part.as_str()))
        .chain(
            repeated
                .iter()
                .map(|(key, item)| (key.clone(), item.part.as_str())),
        );
    for (key, part) in all {
        if !wanted.contains(&part) {
            continue;
        }
        let Some(element) = element_at_mut(root, &key) else {
            continue;
        };
        let mut base: IndexMap<String, String> = BUTTON_RESET
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        for (key, value) in &element.base {
            base.insert(key.clone(), value.clone());
        }
        element.base = base;
    }
}

/// The variant properties that are not values or states, as props set as `data-*`.
fn variant_props(
    graph: &Graph,
    set: &SceneNode,
    args: &JsValue,
    taken: &mut HashSet<String>,
) -> Vec<VariantProp> {
    let mut bound: HashSet<String> = boolean_args(args)
        .into_iter()
        .map(|(property, _)| property)
        .collect();
    if let Some(property) = states_property(args) {
        bound.insert(property);
    }
    if let Some(property) = filled_property(args) {
        bound.insert(property);
    }
    let variants = owner_variants(graph, set);
    graph
        .behaviour_properties(set)
        .into_iter()
        .filter(|definition| {
            definition.type_ == ComponentPropertyType::Variant
                && !bound.contains(&js_string(&definition.name))
        })
        .map(|definition| {
            let name = claim_prop_name(&js_string(&definition.name), taken, "Prop");
            let mut options: Vec<String> = definition
                .variant_options
                .value()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(js_string)
                .collect();
            for variant in &variants {
                let value = variant
                    .component_property_values
                    .value()
                    .and_then(|values| {
                        values
                            .0
                            .iter()
                            .find(|(key, _)| *key == definition.name)
                            .map(|(_, value)| js_string(value))
                    })
                    .unwrap_or_default();
                options.push(value);
            }
            let options = uniq(options)
                .into_iter()
                .filter(|option| !option.is_empty())
                .collect();
            let default = set
                .id
                .value()
                .map(|id| {
                    graph.variant_default_value(
                        id,
                        &VariantProperty {
                            name: definition.name.clone(),
                            default_value: definition.default_value.clone(),
                            variant_options: definition.variant_options.value().cloned(),
                        },
                    )
                })
                .map(|value| js_string(&value))
                .unwrap_or_else(|| js_string(&definition.default_value));
            VariantProp {
                name,
                property: js_string(&definition.name),
                options,
                default,
            }
        })
        .collect()
}

/// What the root binds: its model, an item's value, `disabled`, and its variant props.
fn root_bindings(
    model: Option<&str>,
    item: bool,
    disabled: bool,
    props: &[VariantProp],
    choice: Option<(&str, String)>,
) -> Vec<ComponentBinding> {
    let mut bindings = Vec::new();
    if let Some(model) = model {
        bindings.push(ComponentBinding::Model {
            name: model.to_owned(),
        });
        if let Some((_, attribute)) = &choice {
            bindings.push(ComponentBinding::ModelProp {
                name: model.to_owned(),
                attribute: attribute.clone(),
            });
        }
    }
    if item {
        bindings.push(ComponentBinding::Value);
    }
    if disabled {
        bindings.push(ComponentBinding::Disabled);
    }
    for prop in props {
        bindings.push(ComponentBinding::Prop {
            prop: prop.clone(),
            attribute: prop_attribute(&prop.property),
        });
    }
    bindings
}

/// The variant props a component takes, without the property its choice draws.
fn choice_props(
    graph: &Graph,
    set: &SceneNode,
    args: &JsValue,
    taken: &mut HashSet<String>,
    choice: Option<&(String, Vec<String>)>,
) -> Vec<VariantProp> {
    taken.insert(choice.map(|(name, _)| name.clone()).unwrap_or_default());
    variant_props(graph, set, args, taken)
        .into_iter()
        .filter(|prop| choice.map(|(name, _)| name) != Some(&prop.property))
        .collect()
}

/// The value the component binds two ways.
fn model_name(args: &JsValue, item: bool, valued: bool) -> Option<String> {
    if valued {
        return Some("value".to_owned());
    }
    if item {
        return None;
    }
    boolean_args(args)
        .into_iter()
        .map(|(_, name)| name)
        .find(|name| name != "disabled")
}

/// Whether the set draws a disabled look, as a boolean or an interaction state.
fn draws_disabled(args: &JsValue) -> bool {
    boolean_args(args)
        .iter()
        .any(|(_, name)| name == "disabled")
        || states_disabled(args)
}

/// The layers used rather than drawn: a group's items, then other generated components.
fn used_layers(
    graph: &Graph,
    root: &mut StateElement,
    variant_ids: &[JsString],
    items: Option<Vec<(String, UsedLayer)>>,
    references: Option<&HashMap<String, ComponentModel>>,
) -> IndexMap<String, UsedLayer> {
    let mut used: IndexMap<String, UsedLayer> = IndexMap::new();
    if let Some(items) = items {
        for (key, layer) in items {
            used.insert(key, layer);
        }
    }
    if let Some(references) = references {
        let taken: HashSet<String> = used.keys().cloned().collect();
        for (key, layer) in
            crate::references::referenced_layers(graph, root, variant_ids, references, &taken)
        {
            used.insert(key, layer);
        }
    }
    used
}

/// Sizes the design gives include a layer's padding and border, which the component's own
/// stylesheet has to say. A root without a width hugs its content, as the design draws it.
fn border_boxes(root: &mut StateElement) {
    if !root.base.contains_key("width") {
        root.base.insert("width".into(), "fit-content".into());
    }
    fn visit(element: &mut StateElement) {
        let has = |property: &str| element.base.contains_key(property);
        if (has("width") || has("height")) && !has("box-sizing") {
            let mut base = IndexMap::from([("box-sizing".to_owned(), "border-box".to_owned())]);
            for (key, value) in &element.base {
                base.insert(key.clone(), value.clone());
            }
            element.base = base;
        }
        for child in &mut element.children {
            if let dom_css_states::layers::StateNode::Element(child) = child {
                visit(child);
            }
        }
    }
    visit(root);
}

/// What `drawnParts` hands the model: the parts, tabs' repetition, and the choice property.
struct DrawnParts {
    parts: HashMap<String, String>,
    tabs: Option<TabParts>,
    repeated: Vec<(String, RepeatedPart)>,
    choice_property: Option<(String, Vec<String>)>,
}

struct TabParts {
    repeated: Vec<(String, RepeatedPart)>,
    choice: Option<ChoiceModel>,
}

/// Each layer's part, and tabs' triggers and panels, with the styles the generated parts need.
fn drawn_parts(
    graph: &Graph,
    set: &SceneNode,
    behaviour: Option<&JsValue>,
    kind: &str,
    root: &mut StateElement,
) -> DrawnParts {
    let parts = match behaviour {
        Some(behaviour) => behaviour_parts(graph, set, behaviour, root),
        None => HashMap::from([(root.key.clone(), "root".to_owned())]),
    };
    let is_tabs = behaviour
        .and_then(|behaviour| string_member(behaviour, "kind"))
        .as_deref()
        == Some("tabs");
    let mut choice_property = None;
    if is_tabs && let Some(behaviour) = behaviour {
        let property_id = boolean_binding(behaviour, "value")
            .and_then(|binding| string_member(&binding, "propertyId"));
        if let Some(property_id) = property_id {
            let definition = graph.behaviour_properties(set).into_iter().find(|item| {
                js_string(&item.id) == property_id && item.type_ == ComponentPropertyType::Variant
            });
            if let Some(definition) = definition {
                let options: Vec<String> = definition
                    .variant_options
                    .value()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(js_string)
                    .collect();
                choice_property = Some((js_string(&definition.name), options));
            }
        }
    }
    let tabs = if is_tabs {
        let options = choice_property
            .as_ref()
            .map(|(_, options)| options.clone())
            .unwrap_or_default();
        let (repeated, choice) = tab_parts(root, &parts, &options);
        Some(TabParts { repeated, choice })
    } else {
        None
    };
    let repeated = tabs
        .as_ref()
        .map(|tabs| tabs.repeated.clone())
        .unwrap_or_default();
    active_triggers(root, &repeated);
    reset_buttons(kind, &parts, &repeated, root);
    let part_pairs: Vec<(String, String)> = parts
        .iter()
        .map(|(key, part)| (key.clone(), part.clone()))
        .collect();
    free_placed_parts(kind, root, &part_pairs);
    block_root(kind, root);
    border_boxes(root);
    DrawnParts {
        parts,
        tabs,
        repeated,
        choice_property,
    }
}

/// The number or text the component holds, and the text property a field's input shows.
fn value_models(
    graph: &Graph,
    set: &SceneNode,
    kind: &str,
    behaviour: Option<&JsValue>,
    args: &JsValue,
) -> (Option<RangeModel>, Option<TextModel>, Option<String>) {
    let Some(behaviour) = behaviour else {
        return (None, None, None);
    };
    let input_property = input_value(kind)
        .and_then(|value_text| text_binding(behaviour, value_text))
        .and_then(|property_id| text_of_value(Some(&property_id)));
    let definition = input_property.as_ref().and_then(|id| {
        graph
            .behaviour_properties(set)
            .into_iter()
            .find(|item| &js_string(&item.id) == id)
    });
    let range = range_model(kind, behaviour);
    let filled = member(args, "filled").is_some();
    let text = text_model(
        kind,
        definition
            .map(|item| js_string(&item.default_value))
            .as_deref(),
        filled,
    );
    (range, text, input_property)
}

/// Options for `component_model`.
#[derive(Default, Clone)]
pub struct ComponentModelOptions {
    /// The other components generated alongside, which instances of them use.
    pub references: Option<HashMap<String, ComponentModel>>,
    /// The component's identifier and file name; the owner's name by default.
    pub name: Option<String>,
    /// A group's item component's name; the group's name with `Item` by default.
    pub item_name: Option<String>,
    /// Generate the owner as the item of a group of this kind.
    pub item_of: Option<&'static str>,
}

/// `componentModel(graph, set, options)`: the component a set generates, or `None` when its
/// kind is not generated or its variants have no rest state.
pub fn component_model(
    graph: &Graph,
    set: &SceneNode,
    options: &ComponentModelOptions,
) -> Result<Option<ComponentModel>, String> {
    let behaviour = read_behaviour(set);
    let kind = match &behaviour {
        Some(behaviour) => generated_kind(
            &string_member(behaviour, "kind").unwrap_or_default(),
            options.item_of,
        ),
        None => Some("plain"),
    };
    let styles = match kind {
        Some(_) => state_styles(graph, set)?,
        None => None,
    };
    let args = match behaviour_args(graph, set) {
        JsValue::Null => empty_args(),
        args => args,
    };
    let (Some(kind), Some(mut styles)) = (kind, styles) else {
        return Ok(None);
    };
    let name = options.name.clone().unwrap_or_else(|| {
        identifier_name(
            &js_string(&set.name.value().cloned().unwrap_or_default()),
            "Component",
        )
    });

    let drawn = drawn_parts(graph, set, behaviour.as_ref(), kind, &mut styles.root);
    let parts = drawn.parts;
    let repeated = drawn.repeated;
    let choice_property = drawn.choice_property;
    let tabs = drawn.tabs;

    // A group's items first, so its item component is used for them rather than a standalone one.
    let mut variant_ids = vec![JsString(styles.rest_id.encode_utf16().collect())];
    variant_ids.extend(
        owner_variants(graph, set)
            .into_iter()
            .filter_map(|variant| variant.id.value().cloned()),
    );
    let items = match &behaviour {
        Some(behaviour) if options.item_of.is_none() => {
            let group_kind = string_member(behaviour, "kind").unwrap_or_default();
            if is_group(&group_kind) {
                let items_element = parts
                    .iter()
                    .find(|(_, part)| *part == "items")
                    .and_then(|(key, _)| element_at(&styles.root, key));
                let item_options = ComponentModelOptions {
                    references: options.references.clone(),
                    name: Some(
                        options
                            .item_name
                            .clone()
                            .unwrap_or_else(|| format!("{name}Item")),
                    ),
                    item_name: None,
                    item_of: group_item_kind(&group_kind),
                };
                group_items(graph, &variant_ids, items_element, |owner| {
                    component_model(graph, owner, &item_options).ok().flatten()
                })
            } else {
                None
            }
        }
        _ => None,
    };

    let choice = tabs
        .as_ref()
        .and_then(|tabs| tabs.choice.clone())
        .or_else(|| items.as_ref().map(|(_, _, choice)| choice.clone()));
    let (range, text, input_property) = value_models(graph, set, kind, behaviour.as_ref(), &args);
    let model = model_name(
        &args,
        options.item_of.is_some(),
        choice.is_some() || range.is_some() || text.is_some(),
    );
    let mut taken = HashSet::from(["disabled".to_owned(), "value".to_owned()]);
    if let Some(model) = &model {
        taken.insert(model.clone());
    }
    let props = choice_props(graph, set, &args, &mut taken, choice_property.as_ref());
    let disabled = draws_disabled(&args);
    let used = used_layers(
        graph,
        &mut styles.root,
        &variant_ids,
        items.as_ref().map(|(_, used, _)| used.clone()),
        options.references.as_ref(),
    );
    let elements: Vec<StateElement> = all_elements(&styles.root).into_iter().cloned().collect();
    let (texts, bound, input) =
        text_props(graph, set, &elements, &mut taken, input_property.as_deref());
    let input = input_layers(&mut styles.root, &input);
    number_input(&mut styles.root, input.as_ref(), range.as_ref());
    let elements: Vec<StateElement> = all_elements(&styles.root).into_iter().cloned().collect();
    let (booleans, shown_by) = boolean_props(graph, set, &elements, &mut taken);
    let (slots, slot_of) = slot_props(graph, set, &elements, &mut taken, &parts);

    let labels = TreeLabels {
        parts: parts.clone(),
        classes: layer_class_names(&styles).into_iter().collect(),
        texts: bound.into_iter().collect(),
        used: used.into_iter().collect(),
        repeated: repeated.into_iter().collect(),
        input,
        shown_by: shown_by.into_iter().collect(),
        slot_of: slot_of.into_iter().collect(),
        shaders: shader_layers(graph, &styles.rest_id, &elements)
            .into_iter()
            .collect(),
        layer_ids: all_elements(&styles.root)
            .into_iter()
            .filter_map(|element| {
                rest_layer_of(graph, &styles.rest_id, element).map(|id| (element.key.clone(), id))
            })
            .collect(),
    };

    let bindings = root_bindings(
        model.as_deref(),
        options.item_of.is_some(),
        disabled,
        &props,
        choice_property
            .as_ref()
            .map(|(name, _)| (name.as_str(), prop_attribute(name))),
    );
    let tree = component_tree(&styles.root, &labels, &bindings);

    let item = items.map(|(item, _, _)| Box::new(item));
    Ok(Some(ComponentModel {
        name,
        kind: kind.to_owned(),
        styles: StateStyles {
            name: styles.name,
            rest_id: styles.rest_id,
            root: styles.root,
        },
        tree,
        model,
        choice,
        range,
        text,
        value_prop: options.item_of.is_some(),
        item,
        disabled,
        props,
        texts,
        booleans,
        slots,
        args,
    }))
}
