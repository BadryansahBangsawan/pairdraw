//! `packages/dom-css/src/behaviours/states/layers.ts`: a variant projected to DOM, keyed so the
//! same layer matches across variants, and the merged markup tree the stylesheet writes.
//!
//! The projection takes `shown` for the layers a component reveals itself (tab panels); a
//! projected element keeps its source id, so the layer path can be found in the graph.

use std::collections::{HashMap, HashSet};

use dom_css_graph::behaviour::string_member;
use dom_css_project::{DesignNode, Element, ProjectOptions, scene_nodes_to_design_document};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::read_behaviour;
use scene_graph::scene::extra::part_binding;
use scene_graph::scene::icons::read_icon;
use scene_graph::scene::slots::slot_property_id;
use scene_graph::types::{ComponentPropertyReferenceField, JsString, NodeType, SceneNode};

/// Where the set places a variant, which is not the component's own style.
pub const PLACEMENT: [&str; 6] = ["position", "left", "top", "right", "bottom", "inset"];

#[derive(Clone, Debug)]
pub enum LayerNode {
    Text(String),
    Element(Box<VariantLayer>),
}

#[derive(Clone, Debug)]
pub struct VariantLayer {
    pub key: String,
    pub kind: Option<String>,
    pub name: String,
    /// The projected element: its tag, attrs, inline style and the whole projected subtree.
    pub element: Element,
    pub children: Vec<LayerNode>,
}

#[derive(Clone, Debug)]
pub enum StateNode {
    Text(String),
    Element(Box<StateElement>),
}

#[derive(Clone, Debug)]
pub struct StateElement {
    pub key: String,
    pub kind: Option<String>,
    pub name: String,
    pub tag_name: String,
    pub attrs: indexmap::IndexMap<String, String>,
    pub base: indexmap::IndexMap<String, String>,
    pub rules: Vec<crate::model::StateRule>,
    pub children: Vec<StateNode>,
}

fn js_text(value: &Option<JsString>) -> String {
    value
        .as_ref()
        .map(|value| String::from_utf16_lossy(&value.0))
        .unwrap_or_default()
}

fn node_name(node: &SceneNode) -> String {
    js_text(&node.name.value().cloned())
}

fn node_id(node: &SceneNode) -> String {
    js_text(&node.id.value().cloned())
}

fn js_string(text: &str) -> JsString {
    JsString(text.encode_utf16().collect())
}

/// The text a projected element draws directly, or `None` when it holds no text child.
fn text_content(element: &Element) -> Option<String> {
    let texts: Vec<&str> = element
        .children
        .iter()
        .filter_map(|child| match child {
            DesignNode::Text(text) => Some(text.as_str()),
            DesignNode::Element(_) => None,
        })
        .collect();
    (!texts.is_empty()).then(|| texts.join(""))
}

/// `layerKind`: an instance of a component (with the behaviour owner's id), or an icon.
pub fn layer_kind(graph: &Graph, node: Option<&SceneNode>) -> Option<String> {
    let node = node?;
    if node.type_.value() == Some(&NodeType::Instance) {
        let main = node
            .id
            .value()
            .and_then(|id| graph.instance_main_component(id))
            .and_then(|id| graph.node(&id));
        let owner = main.and_then(|main| graph.behaviour_owner(main));
        return Some(format!(
            "instance {}",
            owner.map(node_id).unwrap_or_default()
        ));
    }
    read_icon(node)
        .and_then(|icon| string_member(&icon, "name").cloned())
        .map(|name| format!("icon {}", String::from_utf16_lossy(&name)))
}

fn icon_name(node: &SceneNode) -> Option<String> {
    read_icon(node)
        .and_then(|icon| string_member(&icon, "name").cloned())
        .map(|name| String::from_utf16_lossy(&name))
}

/// The path of a projected element inside its variant, or `parent/~index` when it has no source.
fn layer_path_of(
    graph: &Graph,
    variant: &SceneNode,
    source_id: &str,
    parent_key: &str,
    index: usize,
) -> String {
    if source_id.is_empty() {
        return format!("{parent_key}/~{index}");
    }
    variant
        .id
        .value()
        .and_then(|variant_id| graph.layer_path(variant_id, &js_string(source_id)).ok())
        .map(|path| String::from_utf16_lossy(&path.0))
        .unwrap_or_else(|| format!("{parent_key}/~{index}"))
}

fn variant_layer(
    graph: &Graph,
    variant: &SceneNode,
    node: &DesignNode,
    parent_key: &str,
    index: usize,
) -> Result<LayerNode, String> {
    match node {
        DesignNode::Text(text) => Ok(LayerNode::Text(text.clone())),
        DesignNode::Element(element) => {
            let source_id = element.source_id.clone();
            let path = layer_path_of(graph, variant, &source_id, parent_key, index);
            let source = graph.node(&js_string(&source_id));
            let kind = layer_kind(graph, source);
            let text = text_content(element);
            let key = [Some(path), kind.clone(), text]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\u{0}");
            let name = source
                .map(node_name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| element.tag_name.clone());
            let mut children = Vec::new();
            for (child_index, child) in element.children.iter().enumerate() {
                children.push(variant_layer(graph, variant, child, &key, child_index)?);
            }
            Ok(LayerNode::Element(Box::new(VariantLayer {
                key,
                kind,
                name,
                element: (**element).clone(),
                children,
            })))
        }
    }
}

/// The tab panels a variant draws hidden behind the first; the generated tabs show each when
/// its tab is chosen, so they are projected as drawn.
fn tab_panels(graph: &Graph, variant: &SceneNode) -> HashSet<String> {
    let owner = graph.behaviour_owner(variant);
    let property: Option<JsString> = owner.and_then(|owner| {
        let behaviour = read_behaviour(owner)?;
        let kind = string_member(&behaviour, "kind")?;
        if *kind != "tabs".encode_utf16().collect::<Vec<_>>() {
            return None;
        }
        match part_binding(&behaviour, "panels")? {
            JsValue::String(units) => Some(JsString(units)),
            _ => None,
        }
    });
    let mut panels = HashSet::new();
    if let Some(property) = property {
        for frame in graph.instance_slot_frames(variant) {
            let Some(frame_node) = graph.node(&frame) else {
                continue;
            };
            if slot_property_id(frame_node) != Some(property.clone()) {
                continue;
            }
            for child in frame_node
                .child_ids
                .value()
                .map(Vec::as_slice)
                .unwrap_or_default()
            {
                panels.insert(String::from_utf16_lossy(&child.0));
            }
        }
    }
    panels
}

/// The layers a boolean property shows or hides, projected however the variant draws them.
fn visibility_bound(graph: &Graph, variant: &SceneNode) -> HashSet<String> {
    let mut bound = HashSet::new();
    let mut stack = vec![variant.id.value().cloned().unwrap_or_default()];
    while let Some(id) = stack.pop() {
        for child in graph.get_children(&id) {
            let Some(node) = graph.node(&child) else {
                continue;
            };
            if node
                .component_property_references
                .value()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .any(|item| item.field == ComponentPropertyReferenceField::Visible)
            {
                bound.insert(String::from_utf16_lossy(&child.0));
            }
            if node.type_.value() != Some(&NodeType::Instance) {
                stack.push(child);
            }
        }
    }
    bound
}

/// `projectVariant`: the variant projected to DOM, without where the set places it.
pub fn project_variant(graph: &Graph, variant: &SceneNode) -> Result<Option<VariantLayer>, String> {
    let mut shown = tab_panels(graph, variant);
    shown.extend(visibility_bound(graph, variant));
    let options = ProjectOptions {
        include_source_ids: false,
        include_layer_names: false,
        vector_element: None,
        tokens: false,
        shown: Some(&shown),
    };
    let Some(id) = variant.id.value().cloned() else {
        return Ok(None);
    };
    let document = scene_nodes_to_design_document(graph, &[id], &options)?;
    let Some(DesignNode::Element(root)) = document.children.first() else {
        return Ok(None);
    };
    let mut root = (**root).clone();
    if let Some(style) = &mut root.inline_style {
        let position = style.get("position").cloned();
        for property in PLACEMENT {
            style.shift_remove(property);
        }
        if position.is_some_and(|value| !value.is_empty()) {
            style.insert("position".into(), "relative".into());
        }
    }
    let name = node_name(variant);
    let mut children = Vec::new();
    for (index, child) in root.children.iter().enumerate() {
        children.push(variant_layer(graph, variant, child, "", index)?);
    }
    Ok(Some(VariantLayer {
        key: String::new(),
        kind: None,
        name,
        element: root,
        children,
    }))
}

/// Every layer of a projected variant by key.
pub fn layers_by_key(root: &VariantLayer) -> HashMap<String, VariantLayer> {
    fn visit(layer: &VariantLayer, into: &mut HashMap<String, VariantLayer>) {
        into.insert(layer.key.clone(), layer.clone());
        for child in &layer.children {
            if let LayerNode::Element(child) = child {
                visit(child, into);
            }
        }
    }
    let mut into = HashMap::new();
    visit(root, &mut into);
    into
}

/// A merged layer starting from a variant's layer, with that layer's style as its base.
pub fn state_element(layer: &VariantLayer) -> StateElement {
    StateElement {
        key: layer.key.clone(),
        kind: layer.kind.clone(),
        name: layer.name.clone(),
        tag_name: layer.element.tag_name.clone(),
        attrs: layer.element.attrs.clone(),
        base: layer.element.inline_style.clone().unwrap_or_default(),
        rules: Vec::new(),
        children: layer
            .children
            .iter()
            .map(|child| match child {
                LayerNode::Text(text) => StateNode::Text(text.clone()),
                LayerNode::Element(element) => StateNode::Element(Box::new(state_element(element))),
            })
            .collect(),
    }
}

fn hide_at_rest(element: &mut StateElement, hidden: &mut HashSet<String>) {
    element.base.insert("display".into(), "none".into());
    hidden.insert(element.key.clone());
    for child in &mut element.children {
        if let StateNode::Element(child) = child {
            hide_at_rest(child, hidden);
        }
    }
}

/// Adds the layers only `variant` draws to the merged tree after the sibling they follow there,
/// hidden at rest.
pub fn merge_variant(
    into: &mut StateElement,
    variant: &VariantLayer,
    hidden: &mut HashSet<String>,
) {
    let mut previous: isize = -1;
    for child in &variant.children {
        let LayerNode::Element(child) = child else {
            continue;
        };
        let index = into.children.iter().position(|item| match item {
            StateNode::Element(element) => element.key == child.key,
            StateNode::Text(_) => false,
        });
        if let Some(index) = index {
            if let StateNode::Element(existing) = &mut into.children[index] {
                merge_variant(existing, child, hidden);
            }
            previous = index as isize;
            continue;
        }
        let mut added = state_element(child);
        hide_at_rest(&mut added, hidden);
        previous += 1;
        into.children
            .insert(previous as usize, StateNode::Element(Box::new(added)));
    }
}

/// Every element of the merged tree, root first, by path (index path from the root).
pub fn all_element_paths(root: &StateElement) -> Vec<Vec<usize>> {
    fn visit(element: &StateElement, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        out.push(path.clone());
        for (index, child) in element.children.iter().enumerate() {
            if let StateNode::Element(child) = child {
                path.push(index);
                visit(child, path, out);
                path.pop();
            }
        }
    }
    let mut out = Vec::new();
    visit(root, &mut Vec::new(), &mut out);
    out
}

/// The element at a path from `all_element_paths`.
pub fn element_at<'a>(root: &'a StateElement, path: &[usize]) -> Option<&'a StateElement> {
    let mut element = root;
    for index in path {
        let StateNode::Element(child) = element.children.get(*index)? else {
            return None;
        };
        element = child;
    }
    Some(element)
}

/// The icon name of a node, for `layerKind` callers.
pub fn node_icon_name(node: &SceneNode) -> Option<String> {
    icon_name(node)
}

/// Every element of a tree in document order, the root first (`allElements`).
pub fn all_elements(root: &StateElement) -> Vec<&StateElement> {
    fn visit<'a>(element: &'a StateElement, out: &mut Vec<&'a StateElement>) {
        out.push(element);
        for child in &element.children {
            if let StateNode::Element(child) = child {
                visit(child, out);
            }
        }
    }
    let mut out = Vec::new();
    visit(root, &mut out);
    out
}

/// The element at a key, mutated (`elementAt` by key, for the ports that hold keys).
pub fn element_at_mut<'a>(root: &'a mut StateElement, key: &str) -> Option<&'a mut StateElement> {
    fn visit<'a>(element: &'a mut StateElement, key: &str) -> Option<&'a mut StateElement> {
        if element.key == key {
            return Some(element);
        }
        for child in &mut element.children {
            if let StateNode::Element(child) = child
                && let Some(found) = visit(child, key)
            {
                return Some(found);
            }
        }
        None
    }
    visit(root, key)
}
