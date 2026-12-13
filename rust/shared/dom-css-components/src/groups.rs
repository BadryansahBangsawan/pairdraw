//! `components/groups.ts`: a group's items share a generated component, and each item in the
//! items slot is a use of it with the value it stands for.

use crate::model_types::{ComponentModel, ComponentReference, ReferenceProp, UsedLayer};
use crate::references::{placement_only, reference_values, shown_text};
use crate::repeats::{ChoiceModel, RepeatedPart, slug_values, text_of};
use dom_css_states::layers::{StateElement, StateNode};
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{NodeType, SceneNode};

/// Groups whose items are their own primitive inside the group.
pub const GROUP_ITEMS: [(&str, &str); 3] = [
    ("radioGroup", "radioGroupItem"),
    ("toggleGroup", "toggleGroupItem"),
    ("accordion", "accordionItem"),
];

/// Whether a kind is a group's.
pub fn is_group(kind: &str) -> bool {
    GROUP_ITEMS.iter().any(|(group, _)| *group == kind)
}

/// A group's item component, each item as a use of it, and the choice they make up.
pub type GroupItems = Option<(ComponentModel, Vec<(String, UsedLayer)>, ChoiceModel)>;

/// A group's items: the component they share and each item as a use of it.
pub fn group_items(
    graph: &Graph,
    variant_ids: &[scene_graph::types::JsString],
    items_element: Option<&StateElement>,
    build: impl Fn(&SceneNode) -> Option<ComponentModel>,
) -> GroupItems {
    let elements: Vec<&StateElement> = items_element
        .map(|element| {
            element
                .children
                .iter()
                .filter_map(|child| match child {
                    StateNode::Element(child) => Some(child.as_ref()),
                    StateNode::Text(_) => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let instances: Vec<Option<(&SceneNode, Option<&SceneNode>)>> = elements
        .iter()
        .map(|element| {
            let path = element.key.split('\0').next().unwrap_or_default();
            let node = variant_ids.iter().find_map(|id| {
                let id = graph
                    .find_layer_by_path(
                        id,
                        &scene_graph::types::JsString(path.encode_utf16().collect()),
                    )
                    .ok()??;
                let node = graph.node(&id)?;
                (node.type_.value() == Some(&NodeType::Instance)).then_some(node)
            });
            node.map(|node| {
                let main = node
                    .id
                    .value()
                    .and_then(|id| graph.instance_main_component(id))
                    .and_then(|id| graph.node(&id));
                (node, main.and_then(|main| graph.behaviour_owner(main)))
            })
        })
        .collect();
    let owner = instances
        .iter()
        .find_map(|instance| instance.as_ref().and_then(|(_, owner)| *owner))?;
    let item = build(owner)?;
    let label = item.texts.first();
    let labels: Vec<String> = elements
        .iter()
        .zip(&instances)
        .map(|(element, instance)| {
            let node = instance.as_ref().map(|(node, _)| *node);
            label
                .and_then(|label| node.and_then(|node| shown_text(graph, node, &label.id)))
                .unwrap_or_else(|| text_of(&StateNode::Element(Box::new((*element).clone()))))
        })
        .collect();
    let values = slug_values(&labels);
    let mut used = Vec::new();
    let mut chosen: Option<String> = None;
    let owner_id = owner.id.value().cloned();
    for (index, element) in elements.iter().enumerate() {
        let Some(Some((node, instance_owner))) = instances.get(index) else {
            continue;
        };
        if instance_owner.and_then(|owner| owner.id.value()) != owner_id.as_ref() {
            continue;
        }
        let Some(value) = values.get(index) else {
            continue;
        };
        let (props, model) = reference_values(graph, node, &item);
        if model.is_some() && chosen.is_none() {
            chosen = Some(value.clone());
        }
        let mut all = vec![ReferenceProp {
            name: "value".into(),
            value: JsValue::String(value.encode_utf16().collect()),
        }];
        all.extend(props);
        used.push((
            element.key.clone(),
            UsedLayer::Reference(ComponentReference {
                layer_id: None,
                component: item.name.clone(),
                class_name: String::new(),
                props: all,
                model: None,
            }),
        ));
        let mut cleared = (*element).clone();
        cleared.children.clear();
        placement_only(&mut cleared);
        let _ = cleared;
    }
    Some((
        item,
        used,
        ChoiceModel {
            options: values,
            default: chosen,
        },
    ))
}

/// An empty `JsObject`, the driver's stand-in for a set's behaviour args.
#[allow(dead_code)]
fn empty_args() -> JsValue {
    JsValue::Object(JsObject::new())
}

/// A `RepeatedPart` for a group's item, which the group's markup repeats.
#[allow(dead_code)]
fn repeated(value: &str) -> RepeatedPart {
    RepeatedPart {
        part: "content".into(),
        value: value.into(),
    }
}
