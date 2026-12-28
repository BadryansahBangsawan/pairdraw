//! `packages/design-jsx/src/renderer.ts`: the resolved tree into graph layers, ported for the
//! element path that needs no renderer host.
//!
//! What this covers: plain elements (frames, shapes, components, text with string children),
//! `elementOverrides`, component definitions and property binding, instances with their child
//! overrides, `ref()` layers, component-set variant properties, `RenderOrder` (components before
//! the roots naming them, written order kept), root positions, `deferLayout`, variable binding,
//! `<Span>`/`<Paragraph>` runs, and the error paths that need no graph state. Component property
//! ids draw from the seeded source in [`RenderOptions::property_seed`] (ADR-024). What is listed,
//! not faked:
//!
//! - `Icon`, `<svg>`, `Vector` artwork: `DesignJSXServices::icon`/`svg`/`createArtwork` and
//!   `vectorBounds` are the renderer host's (icon library, vector conversion, Skia). A tree that
//!   reaches them fails with the host's message.
//! - `layout`: the host's (taffy with Yoga defaults, font host for text); a render without
//!   `deferLayout` calls [`RenderHost::layout`] and fails when the host has none.
//! - Own-layer elements (`renderStickyNode`, `renderShapeNode`, `renderConnectorNode`) render
//!   through `renderOwnLayerElement`, and Reka behaviours through `renderRekaNode`.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::instances::set_instance_override;
use scene_graph::scene::variables::Fallback;
use scene_graph::scene::variables::model::VarValue;
use scene_graph::types::{
    Color, ComponentPropertyReference, ComponentPropertyType, Field, InstanceOverrideState,
    JsString, NodeField, NodePatch, Slot, VectorNetwork, decode_node_patch,
};

use crate::component_properties::{
    Lookup, PropertyIds, assign_component_properties, assign_named_properties, bind_properties,
    expose_instance, infer_component_set_properties,
};
use crate::components::components_named;
use crate::design_vars::{require_variable_id, variable_handle, variable_modes};
use crate::order::RenderOrder;
use crate::refs::LayerRefs;
use crate::reka::RekaScope;

/// One resolved element: its type, props and children, as `resolveToTree` makes it.
#[derive(Clone, Debug)]
pub struct TreeNode {
    pub kind: String,
    pub props: JsValue,
    pub children: Vec<TreeChild>,
}

/// A tree child: characters, or a layer.
#[derive(Clone, Debug)]
pub enum TreeChild {
    Text(String),
    Node(Box<TreeNode>),
}

/// Where the render puts its roots, and how it sizes them.
#[derive(Clone, Debug, Default)]
pub struct RenderOptions {
    pub parent_id: Option<JsString>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub positions: Vec<(Option<f64>, Option<f64>)>,
    pub defer_layout: bool,
    /// `crypto.getRandomValues`'s seed for component property ids (ADR-024); a recording passes
    /// its splitmix32 fixture, the app its OS random source.
    pub property_seed: Option<u32>,
    /// The counted `crypto.getRandomValues` source the E10 driver installs.
    pub property_counter: Option<std::rc::Rc<std::cell::Cell<u64>>>,
}

/// One render's shared state: the layers `ref()` marked, and the seeded property-id source.
struct RenderContext<'h> {
    host: &'h dyn RenderHost,
    refs: LayerRefs,
    ids: PropertyIds,
    connectors: Vec<(JsString, TreeNode)>,
}

/// One path of an `<Icon>` or inline `<svg>` artwork (`IconPath`).
#[derive(Clone, Debug)]
pub struct ArtworkPath {
    pub vector_network: VectorNetwork,
    pub fill: Option<String>,
    pub fill_opacity: f64,
    pub stroke: Option<String>,
    pub stroke_width: f64,
    pub stroke_cap: String,
    pub stroke_join: String,
}

/// The artwork an icon provider or an inline `<svg>` builds (`IconData`).
#[derive(Clone, Debug)]
pub struct Artwork {
    pub prefix: String,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub paths: Vec<ArtworkPath>,
    pub options: Option<JsValue>,
}

/// Inline `<svg>` content: markup, parsed shape children, or both, with the element's props.
#[derive(Clone, Debug)]
pub struct SvgSource {
    pub body: String,
    pub elements: Vec<TreeNode>,
    pub props: JsValue,
}

/// Where to place artwork: its parent, size, colour and frame overrides.
#[derive(Clone, Debug)]
pub struct ArtworkPlacement {
    pub parent_id: JsString,
    pub size: f64,
    pub color: Color,
    pub overrides: JsObject,
}

/// Engine work a render needs. The driver supplies a host that reports what it cannot do.
pub trait RenderHost {
    /// Size and lay out the rendered roots once they are in place.
    ///
    /// # Errors
    /// The host's message.
    fn layout(&self, graph: &mut Graph, root_ids: &[JsString]) -> Result<(), String>;

    /// A named icon such as `lucide:heart` at `size`, or `None` when it does not exist.
    ///
    /// # Errors
    /// The icon provider's message.
    fn icon(&self, _name: &str, _size: f64) -> Result<Option<Artwork>, String> {
        Ok(None)
    }

    /// Inline SVG scaled to `size`, or `None` when it has no supported shapes.
    ///
    /// # Errors
    /// The SVG reader's message.
    fn svg(&self, _source: &SvgSource, _size: f64) -> Result<Option<Artwork>, String> {
        Ok(None)
    }

    /// Vector nodes for the artwork, created under the placement's parent.
    ///
    /// # Errors
    /// The host's message.
    fn create_artwork(
        &self,
        _graph: &mut Graph,
        _artwork: &Artwork,
        _placement: &ArtworkPlacement,
    ) -> Result<JsString, String> {
        Err("artwork needs the renderer host".to_owned())
    }
}

/// A host with no layout: every render must set `deferLayout`, or it fails with this message.
pub struct NoLayout;

impl RenderHost for NoLayout {
    fn layout(&self, _: &mut Graph, _: &[JsString]) -> Result<(), String> {
        Err("layout needs the renderer host".to_owned())
    }
}

/// One rendered root, as `render.ts` reports it.
#[derive(Clone, Debug)]
pub struct RenderResult {
    pub id: String,
    pub name: String,
    pub node_type: String,
    pub child_ids: Vec<String>,
    pub warnings: Vec<String>,
}

/// The tree JSON the sandbox step returns, as a [`TreeNode`]; `None` when it is not a tree.
#[must_use]
pub fn tree_from_json(value: &js_json::Json) -> Option<TreeNode> {
    let js_json::Json::Obj(entries) = value else {
        return None;
    };
    let mut kind = None;
    let mut props = None;
    let mut children = None;
    for (key, item) in entries {
        match (String::from_utf16(key).ok().as_deref(), item) {
            (Some("type"), js_json::Json::Str(units)) => kind = String::from_utf16(units).ok(),
            (Some("props"), js_json::Json::Obj(_)) => props = js_value::from_json(item).ok(),
            (Some("children"), js_json::Json::Arr(items)) => {
                let mut list = Vec::with_capacity(items.len());
                for item in items {
                    match item {
                        js_json::Json::Str(units) => {
                            list.push(TreeChild::Text(String::from_utf16(units).ok()?))
                        }
                        other => list.push(TreeChild::Node(Box::new(tree_from_json(other)?))),
                    }
                }
                children = Some(list);
            }
            _ => {}
        }
    }
    Some(TreeNode {
        kind: kind?,
        props: props?,
        children: children?,
    })
}

pub(crate) fn kind_of(node_type: &str) -> Option<&'static str> {
    Some(match node_type {
        "frame" => "FRAME",
        "text" => "TEXT",
        "rectangle" => "RECTANGLE",
        "ellipse" => "ELLIPSE",
        "line" => "LINE",
        "star" => "STAR",
        "polygon" => "POLYGON",
        "vector" => "VECTOR",
        "group" => "GROUP",
        "section" => "SECTION",
        "component" => "COMPONENT",
        "component-set" | "componentset" => "COMPONENT_SET",
        "div" | "main" | "header" | "footer" | "nav" | "article" | "aside" => "FRAME",
        "span" | "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "TEXT",
        _ => return None,
    })
}

fn text_content_name(kind: &str) -> Option<&'static str> {
    match kind {
        "text-span" => Some("Span"),
        "text-paragraph" => Some("Paragraph"),
        _ => None,
    }
}

fn object_of(value: &JsValue) -> Option<&JsObject> {
    match value {
        JsValue::Object(object) => Some(object),
        _ => None,
    }
}

fn string_value(text: &str) -> JsValue {
    JsValue::String(text.encode_utf16().collect())
}

/// `String.prototype.trim`: JavaScript's whitespace includes U+FEFF, which Rust's `trim` keeps.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(js_value::ops::is_js_space)
}

/// `textLayerName(type, text)`, from `packages/scene-graph/src/node-defaults.ts`.
fn text_layer_name(node_type: &str, text: &str) -> String {
    let lines: Vec<&str> = text
        .split(['\r', '\n'])
        .map(js_trim)
        .filter(|line| !line.is_empty())
        .collect();
    if !lines.is_empty() {
        return lines.join(" ");
    }
    let words = node_type.to_lowercase().replace('_', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Where a layer is created and the modes it pins, which give a variable its value there.
pub struct LayerContext {
    pub parent_id: JsString,
    pub modes: Option<JsValue>,
}

const PADDING_FIELDS: [&str; 4] = ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"];

/// `scalarProps({text, grid, wrap})`: the number props a FLOAT variable binds, in read order.
fn scalar_props(text: bool, grid: bool, wrap: bool) -> Vec<(&'static str, Vec<&'static str>)> {
    let mut props: Vec<(&'static str, Vec<&'static str>)> = vec![
        ("w", vec!["width"]),
        ("h", vec!["height"]),
        ("p", PADDING_FIELDS.to_vec()),
        ("px", vec!["paddingLeft", "paddingRight"]),
        ("py", vec!["paddingTop", "paddingBottom"]),
        ("pt", vec!["paddingTop"]),
        ("pr", vec!["paddingRight"]),
        ("pb", vec!["paddingBottom"]),
        ("pl", vec!["paddingLeft"]),
        ("rounded", vec!["cornerRadius"]),
        ("roundedTL", vec!["topLeftRadius"]),
        ("roundedTR", vec!["topRightRadius"]),
        ("roundedBL", vec!["bottomLeftRadius"]),
        ("roundedBR", vec!["bottomRightRadius"]),
        ("strokeWidth", vec!["strokeWeight"]),
        ("opacity", vec!["opacity"]),
    ];
    if grid {
        props.push(("columnGap", vec!["gridColumnGap"]));
        props.push(("rowGap", vec!["gridRowGap"]));
        props.push(("gap", vec!["gridColumnGap", "gridRowGap"]));
    } else {
        props.push(("gap", vec!["itemSpacing"]));
        if wrap {
            props.push(("rowGap", vec!["counterAxisSpacing"]));
        }
    }
    if text {
        props.push(("fontSize", vec!["fontSize"]));
        props.push(("size", vec!["fontSize"]));
        props.push(("lineHeight", vec!["lineHeight"]));
        props.push(("letterSpacing", vec!["letterSpacing"]));
    }
    props
}

/// `paintProps({text})`: the paint props a COLOR variable binds.
fn paint_props(text: bool) -> Vec<(&'static str, &'static str)> {
    let mut props = vec![
        ("bg", "fills/0/color"),
        ("fill", "fills/0/color"),
        ("background", "fills/0/color"),
        ("backgroundColor", "fills/0/color"),
    ];
    if text {
        props.push(("color", "fills/0/color"));
    }
    props.push(("stroke", "strokes/0/color"));
    props.push(("border", "strokes/0/color"));
    props.push(("borderColor", "strokes/0/color"));
    props
}

/// A resolved variable value as a prop value, or `None` when it has no plain value.
fn literal_of(value: &VarValue) -> Option<JsValue> {
    Some(match value {
        VarValue::Num(number) => JsValue::Number(*number),
        VarValue::Str(text) => JsValue::String(text.0.clone()),
        VarValue::Bool(flag) => JsValue::Bool(*flag),
        VarValue::Color(color) => JsValue::Object(color_object(color)),
        _ => return None,
    })
}

fn color_object(color: &Color) -> JsObject {
    let mut object = JsObject::new();
    object.insert("r", JsValue::Number(color.r));
    object.insert("g", JsValue::Number(color.g));
    object.insert("b", JsValue::Number(color.b));
    object.insert("a", JsValue::Number(color.a));
    object
}

/// The driver-facing `resolveForLayer(graph, variableId, parentId, modes)`.
pub fn resolve_for_layer_api(
    graph: &Graph,
    variable_id: &JsString,
    parent_id: &JsString,
    modes: Option<JsValue>,
) -> Option<JsValue> {
    let layer = LayerContext {
        parent_id: parent_id.clone(),
        modes,
    };
    resolve_for_layer(graph, variable_id, &layer)
}

/// The driver-facing `bindVariableProp(graph, target, bindings, key, field, layer)`.
pub fn bind_variable_prop_api(
    graph: &Graph,
    props: &mut JsObject,
    bindings: &mut Vec<(String, String)>,
    key: &str,
    field: &str,
    parent_id: &JsString,
    modes: Option<JsValue>,
) -> Result<(), String> {
    let layer = LayerContext {
        parent_id: parent_id.clone(),
        modes,
    };
    bind_variable_prop(graph, props, bindings, key, field, &layer)
}

/// The driver-facing `prepareScalarBindings(graph, props, bindings, isText, layer)`.
pub fn prepare_scalar_bindings_api(
    graph: &Graph,
    props: &mut JsObject,
    bindings: &mut Vec<(String, String)>,
    is_text: bool,
    parent_id: &JsString,
    modes: Option<JsValue>,
) -> Result<(), String> {
    let layer = LayerContext {
        parent_id: parent_id.clone(),
        modes,
    };
    prepare_scalar_bindings(graph, props, bindings, is_text, &layer)
}

/// `resolveForLayer(graph, id, parentId, modes)`: the value in the layer's pinned or inherited
/// modes; `None` when it cannot be resolved.
pub fn resolve_for_layer(
    graph: &Graph,
    variable_id: &JsString,
    layer: &LayerContext,
) -> Option<JsValue> {
    let collection = graph
        .vars()
        .variables()
        .get(variable_id)?
        .collection_id
        .clone();
    let pinned = layer.modes.as_ref().and_then(|modes| match modes {
        JsValue::Object(object) => object.get(collection.0.as_slice()).cloned(),
        _ => None,
    });
    let value = match pinned {
        Some(JsValue::String(units)) => {
            graph.resolve_variable(variable_id, Some(&JsString(units)), None)
        }
        _ => graph.resolve_variable_for_node(&layer.parent_id, variable_id, Fallback::Default),
    }?;
    literal_of(&value)
}

fn property_name(handle: &crate::design_vars::VariableHandle) -> String {
    String::from_utf16_lossy(&handle.name.0)
}

/// `bindVariableProp(graph, target, bindings, key, field, layer)`.
pub fn bind_variable_prop(
    graph: &Graph,
    props: &mut JsObject,
    bindings: &mut Vec<(String, String)>,
    key: &str,
    field: &str,
    layer: &LayerContext,
) -> Result<(), String> {
    let Some(value) = props.get(key) else {
        return Ok(());
    };
    let Some(handle) = variable_handle(value)? else {
        return Ok(());
    };
    let variable_id = require_variable_id(graph, &handle)?;
    bindings.push((field.to_owned(), String::from_utf16_lossy(&variable_id.0)));
    let Some(resolved) = resolve_for_layer(graph, &variable_id, layer) else {
        return Err(format!(
            "Cannot resolve variable {} for {key}",
            property_name(&handle)
        ));
    };
    props.insert(key, resolved);
    Ok(())
}

pub fn prepare_scalar_bindings(
    graph: &Graph,
    props: &mut JsObject,
    bindings: &mut Vec<(String, String)>,
    is_text: bool,
    layer: &LayerContext,
) -> Result<(), String> {
    let grid = matches!(props.get("grid"), Some(JsValue::Bool(true)));
    let wrap = matches!(props.get("wrap"), Some(JsValue::Bool(true)));
    let mut scalar: Vec<(String, String)> = Vec::new();
    for (key, fields) in scalar_props(is_text, grid, wrap) {
        let Some(value) = props.get(key) else {
            continue;
        };
        let Some(handle) = variable_handle(value)? else {
            continue;
        };
        for field in &fields {
            scalar.retain(|(known, _)| known != field);
        }
        let variable_id = require_variable_id(graph, &handle)?;
        let variable = graph
            .vars()
            .variables()
            .get(&variable_id)
            .ok_or_else(|| format!("Unknown variable: {}", property_name(&handle)))?;
        if variable.type_.as_str() != "FLOAT" {
            return Err(format!(
                "Expected a FLOAT variable for {key}: {}",
                property_name(&handle)
            ));
        }
        let resolved = resolve_for_layer(graph, &variable_id, layer);
        let Some(JsValue::Number(number)) = resolved else {
            return Err(format!(
                "TypeError: Cannot resolve numeric variable for {key}: {}",
                property_name(&handle)
            ));
        };
        if !number.is_finite() {
            return Err(format!(
                "TypeError: Cannot resolve numeric variable for {key}: {}",
                property_name(&handle)
            ));
        }
        props.insert(key, JsValue::Number(number));
        for field in &fields {
            scalar.push((
                (*field).to_owned(),
                String::from_utf16_lossy(&variable_id.0),
            ));
        }
    }
    bindings.extend(scalar);
    Ok(())
}

/// `preparePropsForRender(graph, source, isText, layer)`.
fn prepare_props(
    graph: &Graph,
    source: &JsValue,
    is_text: bool,
    layer: &LayerContext,
) -> Result<(JsObject, Vec<(String, String)>), String> {
    let mut props = match source {
        JsValue::Object(object) => object.clone(),
        _ => JsObject::new(),
    };
    let mut bindings: Vec<(String, String)> = Vec::new();
    if let Some(JsValue::Array(fills)) = props.get("fills").cloned() {
        let mut bound = Vec::with_capacity(fills.len());
        for (index, value) in fills.into_iter().enumerate() {
            let mut fill = JsObject::new();
            fill.insert("value", value);
            bind_variable_prop(
                graph,
                &mut fill,
                &mut bindings,
                "value",
                &format!("fills/{index}/color"),
                layer,
            )?;
            bound.push(fill.get("value").cloned().unwrap_or(JsValue::Undefined));
        }
        props.insert("fills", JsValue::Array(bound));
    }
    for (prop, field) in paint_props(is_text) {
        bind_variable_prop(graph, &mut props, &mut bindings, prop, field, layer)?;
    }
    if let Some(JsValue::Object(style)) = props.get("style").cloned() {
        let mut style = style;
        for key in ["background", "backgroundColor"] {
            bind_variable_prop(
                graph,
                &mut style,
                &mut bindings,
                key,
                "fills/0/color",
                layer,
            )?;
        }
        if is_text {
            bind_variable_prop(
                graph,
                &mut style,
                &mut bindings,
                "color",
                "fills/0/color",
                layer,
            )?;
        }
        bind_variable_prop(
            graph,
            &mut style,
            &mut bindings,
            "borderColor",
            "strokes/0/color",
            layer,
        )?;
        props.insert("style", JsValue::Object(style));
    }
    prepare_scalar_bindings(graph, &mut props, &mut bindings, is_text, layer)?;
    if let Some(JsValue::Object(object)) = props.get("bind") {
        for (field, value) in object.iter() {
            if let Some(handle) = variable_handle(value)? {
                let id = require_variable_id(graph, &handle)?;
                bindings.push((
                    String::from_utf16_lossy(field),
                    String::from_utf16_lossy(&id.0),
                ));
            } else if let JsValue::String(text) = value {
                bindings.push((
                    String::from_utf16_lossy(field),
                    String::from_utf16_lossy(text),
                ));
            }
        }
    }
    Ok((props, bindings))
}

/// `props.component ?? props.componentId ?? props.of`, as the reference an element names.
fn component_ref_value(props: &JsValue) -> Option<JsValue> {
    let object = object_of(props)?;
    ["component", "componentId", "of"]
        .iter()
        .filter_map(|key| object.get(*key))
        .find(|value| !matches!(value, JsValue::Undefined | JsValue::Null))
        .cloned()
}

fn kind_of_node(node: &scene_graph::types::SceneNode) -> &'static str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

/// `selectsVariant(set, props)`: whether a prop names one of the set's variant properties.
fn selects_variant(set: &scene_graph::types::SceneNode, props: &JsValue) -> bool {
    let Some(definitions) = set.component_property_definitions.value() else {
        return false;
    };
    let Some(props) = object_of(props) else {
        return false;
    };
    props.iter().any(|(key, _)| {
        definitions.iter().any(|definition| {
            definition.type_ == ComponentPropertyType::Variant && definition.name.0 == *key
        })
    })
}

/// `findVariantInSet(graph, componentSet, props)`: the variant the props name, else the first.
fn find_variant_in_set(graph: &Graph, set: &JsString, props: &JsValue) -> Option<JsString> {
    let definitions = graph.node(set)?.component_property_definitions.value()?;
    let mut requested: Vec<(JsString, String)> = Vec::new();
    if let Some(object) = object_of(props) {
        for (key, value) in object.iter() {
            if definitions.iter().any(|definition| {
                definition.type_ == ComponentPropertyType::Variant && definition.name.0 == *key
            }) {
                let text = js_value::ops::to_js_string(value).unwrap_or_default();
                requested.push((JsString(key.to_vec()), String::from_utf16_lossy(&text)));
            }
        }
    }
    let variants: Vec<JsString> = graph
        .get_children(set)
        .into_iter()
        .filter(|id| {
            graph
                .node(id)
                .is_some_and(|node| kind_of_node(node) == "COMPONENT")
        })
        .collect();
    let matches = |id: &JsString| {
        graph.node(id).is_some_and(|node| {
            requested.iter().all(|(key, value)| {
                node.component_property_values
                    .value()
                    .and_then(|record| record.0.iter().find(|(k, _)| *k == *key))
                    .is_some_and(|(_, found)| String::from_utf16_lossy(&found.0) == *value)
            })
        })
    };
    variants
        .iter()
        .find(|id| matches(id))
        .cloned()
        .or_else(|| variants.first().cloned())
}

/// `namedComponent(graph, props, refs)`: the component or set an element names.
fn named_component(graph: &Graph, props: &JsValue, refs: Option<&LayerRefs>) -> Option<JsString> {
    let reference = component_ref_value(props)?;
    if crate::refs::layer_ref_of(&reference).is_some() {
        let marked = refs
            .and_then(|refs| refs.layer_of(&reference))
            .and_then(|id| graph.node(&id));
        return marked
            .filter(|node| matches!(kind_of_node(node), "COMPONENT" | "COMPONENT_SET"))
            .and_then(|node| node.id.value().cloned());
    }
    let JsValue::String(units) = &reference else {
        return None;
    };
    let matches = components_named(graph, &JsString(units.clone()));
    if matches.len() <= 1 {
        return matches.first().and_then(|node| node.id.value().cloned());
    }
    matches
        .iter()
        .find(|node| kind_of_node(node) == "COMPONENT_SET" && selects_variant(node, props))
        .or_else(|| matches.first())
        .and_then(|node| node.id.value().cloned())
}

/// `resolveComponent(graph, props, refs)`: the component, or the variant a set's props select.
fn resolve_component(graph: &Graph, props: &JsValue, refs: Option<&LayerRefs>) -> Option<JsString> {
    let named = named_component(graph, props, refs)?;
    if graph
        .node(&named)
        .is_some_and(|node| kind_of_node(node) == "COMPONENT_SET")
    {
        return find_variant_in_set(graph, &named, props);
    }
    Some(named)
}

/// `componentIdNamed(graph, refs)`: the component a swap default names, by id or name.
/// `componentPropNames(graph, props)` (`renderer.ts:453`), for warnings: the names an element
/// sets on its component by prop.
pub fn component_prop_names_for_props(graph: &Graph, props: &JsValue) -> Vec<JsString> {
    let Some(component) = resolve_component(graph, props, None) else {
        return Vec::new();
    };
    graph
        .node(&component)
        .map(|node| crate::components::component_prop_names(graph, node))
        .unwrap_or_default()
}

fn resolve_component_named(
    graph: &Graph,
    name: &JsString,
    refs: Option<&LayerRefs>,
) -> Option<JsString> {
    let mut props = JsObject::new();
    props.insert("of", JsValue::String(name.0.clone()));
    resolve_component(graph, &JsValue::Object(props), refs)
}

fn apply_bindings(
    graph: &mut Graph,
    node_id: &JsString,
    bindings: &[(String, String)],
) -> Result<(), String> {
    for (field, variable_id) in bindings {
        graph.bind_variable(node_id, field, &JsString::from(variable_id.as_str()))?;
    }
    Ok(())
}

fn references_value(references: &[ComponentPropertyReference]) -> JsValue {
    let mut list = Vec::with_capacity(references.len());
    for reference in references {
        let mut object = JsObject::new();
        object.insert(
            "propertyId",
            JsValue::String(reference.property_id.0.clone()),
        );
        object.insert("field", string_value(reference.field.as_str()));
        list.push(JsValue::Object(object));
    }
    JsValue::Array(list)
}

/// `layerMetadata(modes, references)`, inserted in the order the TS spread writes them.
fn insert_layer_metadata(
    overrides: &mut JsObject,
    modes: &Option<JsValue>,
    references: &[ComponentPropertyReference],
) {
    if let Some(JsValue::Object(modes)) = modes {
        overrides.insert("variableModes", JsValue::Object(modes.clone()));
    }
    if !references.is_empty() {
        overrides.insert("componentPropertyReferences", references_value(references));
    }
}

fn patch_of(fields: &JsObject) -> Result<NodePatch, String> {
    let value = JsValue::Object(fields.clone());
    let text = String::from_utf16_lossy(&js_json::stringify(&js_value::to_json(&value)));
    decode_node_patch(&text)
}

/// The fields and variable bindings an element's props set on a `node_type` node under
/// `parent_id` (`elementOverrides`).
///
/// # Errors
/// The prop schema's or component property's error.
pub fn element_overrides(
    graph: &mut Graph,
    node_type: &str,
    tree: &TreeNode,
    parent_id: &JsString,
    lookup: Lookup<'_>,
    ids: &mut PropertyIds,
    fresh: Fresh<'_>,
) -> Result<(JsObject, Vec<(String, String)>), String> {
    fresh(graph)?;
    let parent_layout = graph
        .node(parent_id)
        .and_then(|node| node.layout_mode.value().copied())
        .map_or_else(|| string_value("NONE"), |mode| string_value(mode.as_str()));
    let is_text = node_type == "TEXT";
    let modes = match object_of(&tree.props).and_then(|props| props.get("mode")) {
        Some(value) => variable_modes(graph, value)?,
        None => None,
    };
    let layer = LayerContext {
        parent_id: parent_id.clone(),
        modes: modes.clone(),
    };
    let bound = bind_properties(graph, &tree.props, node_type, parent_id, lookup, ids)?;
    let (props, bindings) = prepare_props(graph, &bound.props, is_text, &layer)?;
    let prepared = JsValue::Object(props.clone());
    let mut overrides = crate::props_overrides::props_to_overrides(
        &prepared,
        is_text,
        &parent_layout,
        &graph
            .document_color_space
            .to_rust()
            .unwrap_or_else(|| "srgb".to_owned()),
    )?;
    let shape = crate::overrides::shape_overrides(node_type, &prepared)?;
    let merged: Vec<(Vec<u16>, JsValue)> = shape
        .iter()
        .map(|(key, value)| (key.to_vec(), value.clone()))
        .collect();
    for (key, value) in merged {
        overrides.insert(&key, value);
    }
    insert_layer_metadata(&mut overrides, &modes, &bound.references);
    if is_text {
        let profile = graph
            .document_color_space
            .to_rust()
            .unwrap_or_else(|| "srgb".to_owned());
        let parent_none = string_value("NONE");
        let mut span_overrides = |span_props: &JsValue| -> Result<JsObject, String> {
            let (prepared, _) = prepare_props(graph, span_props, true, &layer)?;
            crate::props_overrides::props_to_overrides(
                &JsValue::Object(prepared),
                true,
                &parent_none,
                &profile,
            )
        };
        let fields = crate::text_content::text_content_fields(
            tree,
            &props,
            &overrides,
            &mut span_overrides,
        )?;
        let entries: Vec<(Vec<u16>, JsValue)> = fields
            .iter()
            .map(|(key, value)| (key.to_vec(), value.clone()))
            .collect();
        for (key, value) in entries {
            overrides.insert(&key, value);
        }
        let named = overrides.get("name").is_some_and(|name| match name {
            JsValue::String(units) => !units.is_empty(),
            _ => true,
        });
        if named {
            overrides.insert("autoRename", JsValue::Bool(false));
        } else if let Some(JsValue::String(units)) = overrides.get("text")
            && let Ok(text) = String::from_utf16(units)
        {
            let name = text_layer_name("TEXT", &text);
            overrides.insert("name", string_value(&name));
        }
    }
    Ok((overrides, bindings))
}

/// [`element_overrides`] of an element rendered on its own, without creating its node.
///
/// # Errors
/// The prop schema's or component property's error.
pub fn single_element_overrides(
    graph: &mut Graph,
    node_type: &str,
    tree: &TreeNode,
    parent_id: &JsString,
) -> Result<(JsObject, Vec<(String, String)>), String> {
    let lookup = |graph: &Graph, name: &JsString| resolve_component_named(graph, name, None);
    element_overrides(
        graph,
        node_type,
        tree,
        parent_id,
        &lookup,
        &mut PropertyIds::new(None),
        &mut |_| Ok(()),
    )
}

/// The patch an element's overrides make.
///
/// # Errors
/// A field a layer does not have.
pub fn overrides_patch(fields: &JsObject) -> Result<NodePatch, String> {
    patch_of(fields)
}

fn create_node(
    graph: &mut Graph,
    node_type: &str,
    parent_id: &JsString,
    overrides: &JsObject,
) -> Result<JsString, String> {
    let patch = patch_of(overrides)?;
    graph.create_node(node_type, parent_id, &patch)
}

/// `applyInstanceOverrides(graph, instance, overridesProp)`: a child's props by `name:prop`.
fn apply_instance_overrides(
    graph: &mut Graph,
    instance: &JsString,
    overrides_prop: Option<&JsValue>,
) -> Result<(), String> {
    let Some(JsValue::Object(entries)) = overrides_prop else {
        return Ok(());
    };
    if entries.iter().next().is_none() {
        return Ok(());
    }
    let mut descendants: Vec<(JsString, String)> = Vec::new();
    walk_descendants(graph, instance, &mut descendants);
    let mut state = graph
        .node(instance)
        .and_then(|node| node.instance_overrides.value().cloned())
        .unwrap_or_else(empty_override_state);
    let mut mutated = false;
    for (key, value) in entries.iter() {
        let key = String::from_utf16_lossy(key);
        let Some(separator) = key.find(':') else {
            continue;
        };
        let child_name = &key[..separator];
        let prop = &key[separator + 1..];
        let Some((child, _)) = descendants.iter().find(|(_, name)| name == child_name) else {
            continue;
        };
        let mut fields = JsObject::new();
        fields.insert(prop, value.clone());
        let Ok(patch) = patch_of(&fields) else {
            continue;
        };
        graph.update_node(child, patch)?;
        set_instance_override(
            &mut state,
            instance,
            child,
            &JsString::from(prop),
            override_value(value),
        );
        mutated = true;
    }
    if mutated {
        if let Some(node) = graph.node_mut(instance) {
            node.instance_overrides = Field::Value(state.clone());
        }
        graph.update_node(
            instance,
            NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(state))]),
        )?;
    }
    Ok(())
}

/// `setInstanceOverride`'s `value = true` default: an `undefined` argument stores `true`.
fn override_value(value: &JsValue) -> JsValue {
    if matches!(value, JsValue::Undefined) {
        JsValue::Bool(true)
    } else {
        value.clone()
    }
}

fn empty_override_state() -> InstanceOverrideState {
    InstanceOverrideState {
        descendants: Vec::new(),
        self_: Vec::new(),
    }
}

fn walk_descendants(graph: &Graph, id: &JsString, found: &mut Vec<(JsString, String)>) {
    let Some(node) = graph.node(id) else {
        return;
    };
    let name = node
        .name
        .value()
        .map_or_else(String::new, |name| String::from_utf16_lossy(&name.0));
    found.push((id.clone(), name));
    let children = node.child_ids.value().cloned().unwrap_or_default();
    for child in children {
        walk_descendants(graph, &child, found);
    }
}

/// `renderInstanceNode(graph, tree, parentId, refs)`.
fn render_instance_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    ctx: &mut RenderContext<'_>,
    fresh: Fresh<'_>,
) -> Result<JsString, String> {
    fresh(graph)?;
    let parent_layout = graph
        .node(parent_id)
        .and_then(|node| node.layout_mode.value().copied())
        .map_or("NONE", |mode| mode.as_str())
        .to_owned();
    let modes = match object_of(&tree.props).and_then(|props| props.get("mode")) {
        Some(value) => variable_modes(graph, value)?,
        None => None,
    };
    let RenderContext { refs, ids, .. } = ctx;
    let lookup = |graph: &Graph, name: &JsString| resolve_component_named(graph, name, Some(refs));
    let bound = bind_properties(graph, &tree.props, "INSTANCE", parent_id, &lookup, ids)?;
    let layer = LayerContext {
        parent_id: parent_id.clone(),
        modes: modes.clone(),
    };
    let (props, bindings) = prepare_props(graph, &bound.props, false, &layer)?;
    let prepared = JsValue::Object(props.clone());
    let Some(component) = resolve_component(graph, &prepared, Some(refs)) else {
        return Err(instance_not_found_message(&prepared));
    };
    let profile = graph
        .document_color_space
        .to_rust()
        .unwrap_or_else(|| "srgb".to_owned());
    let mut overrides = crate::props_overrides::props_to_overrides(
        &prepared,
        false,
        &string_value(&parent_layout),
        &profile,
    )?;
    insert_layer_metadata(&mut overrides, &modes, &bound.references);
    // Instances inherit their container layout, but explicitly authored dimensions
    // must also replace the inherited sizing mode on that axis.
    let layout = match overrides.get("layoutMode") {
        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
        _ => graph
            .node(&component)
            .and_then(|node| node.layout_mode.value().copied())
            .map_or_else(|| "NONE".to_owned(), |mode| mode.as_str().to_owned()),
    };
    if layout != "NONE" {
        let axes: [&str; 2] = if layout == "HORIZONTAL" {
            ["primaryAxisSizing", "counterAxisSizing"]
        } else {
            ["counterAxisSizing", "primaryAxisSizing"]
        };
        for (dimension, field) in [("w", axes[0]), ("h", axes[1])] {
            match props.get(dimension) {
                Some(JsValue::Number(_)) => {
                    overrides.insert(field, string_value("FIXED"));
                }
                Some(JsValue::String(units)) => {
                    let value = String::from_utf16_lossy(units);
                    if value == "hug" || value == "fill" {
                        overrides.insert(field, string_value("HUG"));
                    }
                }
                _ => {}
            }
        }
    }
    let patch = patch_of(&overrides)?;
    let instance = match graph.create_instance(&component, parent_id, &patch)? {
        Some(id) => id,
        None => create_node(graph, "FRAME", parent_id, &JsObject::new())?,
    };
    let result = (|| -> Result<(), String> {
        let mut state: InstanceOverrideState = graph
            .node(&instance)
            .and_then(|node| node.instance_overrides.value().cloned())
            .unwrap_or_else(empty_override_state);
        for (field, value) in overrides.iter() {
            set_instance_override(
                &mut state,
                &instance,
                &instance,
                &JsString(field.to_vec()),
                override_value(value),
            );
        }
        // TS mutates `ownInstanceOverrides(instance)` on the live object before `updateNode`, so
        // the recorder's `before` snapshot of the instance already carries the new overrides.
        if let Some(node) = graph.node_mut(&instance) {
            node.instance_overrides = Field::Value(state.clone());
        }
        graph.update_node(
            &instance,
            NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(state))]),
        )?;
        apply_bindings(graph, &instance, &bindings)?;
        let child_overrides = object_of(&tree.props).and_then(|props| props.get("overrides"));
        apply_instance_overrides(graph, &instance, child_overrides)?;
        assign_named_properties(graph, &instance, &prepared, &lookup)?;
        let properties = props
            .get("properties")
            .cloned()
            .unwrap_or(JsValue::Undefined);
        assign_component_properties(graph, &instance, &properties, &lookup)?;
        if matches!(props.get("exposed"), Some(JsValue::Bool(true))) {
            expose_instance(graph, &instance)?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        if graph.node(&instance).is_some() {
            graph.delete_node(&instance)?;
        }
        return Err(error);
    }
    Ok(instance)
}

/// `<Instance> component not found: <label>`, or the `ref()` message.
fn instance_not_found_message(props: &JsValue) -> String {
    let Some(reference) = component_ref_value(props) else {
        return "<Instance> component not found: ".to_owned();
    };
    if crate::refs::layer_ref_of(&reference).is_some() {
        return "<Instance> ref() marks no component rendered before it".to_owned();
    }
    let label = match reference {
        JsValue::String(units) => String::from_utf16_lossy(&units),
        JsValue::Number(number) => String::from_utf16_lossy(
            &js_value::ops::to_js_string(&JsValue::Number(number)).unwrap_or_default(),
        ),
        _ => String::new(),
    };
    format!("<Instance> component not found: {label}")
}

fn text_of(value: Option<&JsString>) -> String {
    value.map_or_else(String::new, |text| {
        text.to_rust().unwrap_or_else(|| text.spelled())
    })
}

fn result_of(graph: &Graph, id: &JsString, warnings: &[String]) -> Option<RenderResult> {
    let node = graph.node(id)?;
    Some(RenderResult {
        id: text_of(node.id.value()),
        name: text_of(node.name.value()),
        node_type: node
            .type_
            .value()
            .map_or_else(String::new, |kind| kind.as_str().to_owned()),
        child_ids: node
            .child_ids
            .value()
            .map(|ids| ids.iter().map(|id| text_of(Some(id))).collect())
            .unwrap_or_default(),
        warnings: warnings.to_vec(),
    })
}

/// A graph read that lays out pending edits first, as `freshReadGraph` (`figma-api/fresh-read.ts`)
/// wraps the reads of the API's graph during a render.
pub type Fresh<'a> = &'a mut dyn FnMut(&mut Graph) -> Result<(), String>;

/// Render `tree` and return its roots (`renderRoots`).
///
/// # Errors
/// The message `renderRoots` throws, or the one naming the port/host a feature needs.
pub fn render_roots(
    host: &dyn RenderHost,
    graph: &mut Graph,
    tree: &TreeNode,
    options: &RenderOptions,
) -> Result<Vec<RenderResult>, String> {
    let mut fresh = |_: &mut Graph| Ok(());
    render_roots_fresh(host, graph, tree, options, &mut fresh)
}

/// `renderRoots` on a graph whose reads flush pending layout, as the E10 render tool's graph does.
///
/// # Errors
/// The message `renderRoots` throws, or the fresh read's.
pub fn render_roots_fresh(
    host: &dyn RenderHost,
    graph: &mut Graph,
    tree: &TreeNode,
    options: &RenderOptions,
    fresh: Fresh<'_>,
) -> Result<Vec<RenderResult>, String> {
    let roots: Vec<&TreeNode> = if tree.kind.is_empty() {
        tree.children
            .iter()
            .filter_map(|child| match child {
                TreeChild::Node(node) => Some(node.as_ref()),
                TreeChild::Text(_) => None,
            })
            .collect()
    } else {
        vec![tree]
    };
    if roots.is_empty() {
        return Err("JSX must return a Figma element (Frame, Text, etc)".to_owned());
    }
    let parent_id = match &options.parent_id {
        Some(id) => id.clone(),
        None => {
            fresh(graph)?;
            graph
                .get_pages(true)
                .first()
                .cloned()
                .ok_or_else(|| "no page in the graph".to_owned())?
        }
    };
    crate::variable_defs::apply_variable_definitions(graph, tree)?;
    fresh(graph)?;
    let original_child_count = graph.get_children(&parent_id).len();
    let mut context = RenderContext {
        host,
        refs: LayerRefs::default(),
        ids: match &options.property_counter {
            Some(counter) => PropertyIds::with_counter(counter.clone()),
            None => PropertyIds::new(options.property_seed),
        },
        connectors: Vec::new(),
    };
    // Render roots that define a component before roots that name it, then keep the written layer
    // order even though components rendered first (RenderOrder).
    let order = RenderOrder::of(&roots);
    let mut nodes: Vec<Option<JsString>> = vec![None; roots.len()];
    for index in order {
        assert_alive(graph, &parent_id, fresh)?;
        let id = render_node(graph, roots[index], &parent_id, &mut context, None, fresh)?;
        let (x, y) = options
            .positions
            .get(index)
            .copied()
            .unwrap_or((options.x, options.y));
        if let Some(x) = x {
            let mut patch = JsObject::new();
            patch.insert("x", JsValue::Number(x));
            graph.update_node(&id, patch_of(&patch)?)?;
        }
        if let Some(y) = y {
            let mut patch = JsObject::new();
            patch.insert("y", JsValue::Number(y));
            graph.update_node(&id, patch_of(&patch)?)?;
        }
        nodes[index] = Some(id);
    }
    let created: Vec<JsString> = nodes.into_iter().flatten().collect();
    for (index, id) in created.iter().enumerate() {
        graph.insert_child_at(id, &parent_id, (original_child_count + index) as f64)?;
    }
    let connector_warnings = crate::own_layer::resolve_connector_ends(
        graph,
        &created,
        &context.connectors,
        &context.refs,
    )?;
    let mut warnings = std::mem::take(&mut context.refs.warnings);
    warnings.extend(connector_warnings);
    if !options.defer_layout {
        host.layout(graph, &created)?;
    }
    Ok(created
        .iter()
        .filter_map(|id| result_of(graph, id, &warnings))
        .collect())
}

/// Render `tree` and return its first root (`renderTree`).
///
/// # Errors
/// The message `renderRoots` throws.
pub fn render_tree(
    host: &dyn RenderHost,
    graph: &mut Graph,
    tree: &TreeNode,
    options: &RenderOptions,
) -> Result<RenderResult, String> {
    render_roots(host, graph, tree, options)?
        .into_iter()
        .next()
        .ok_or_else(|| "JSX must return a Figma element (Frame, Text, etc)".to_owned())
}

fn number_prop_or(value: Option<&JsValue>, fallback: f64) -> Result<f64, String> {
    match value {
        None | Some(JsValue::Undefined) | Some(JsValue::Null) => Ok(fallback),
        Some(JsValue::Number(number)) => Ok(*number),
        Some(other) => js_value::ops::to_number(other),
    }
}

/// `parseColor(typeof color === 'string' ? color : '#000000')`.
fn parse_color_value(input: &JsValue) -> Result<Color, String> {
    let text = match input {
        JsValue::String(units) => String::from_utf16_lossy(units),
        _ => "#000000".to_owned(),
    };
    let value = sg_color::parse_color(text, None)?;
    color_from_serde(&value)
}

fn color_from_serde(value: &serde_json::Value) -> Result<Color, String> {
    let channel = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(f64::NAN)
    };
    Ok(Color {
        r: channel("r"),
        g: channel("g"),
        b: channel("b"),
        a: channel("a"),
    })
}

fn color_from_js(value: &JsValue) -> Result<Color, String> {
    match value {
        JsValue::Object(object) => {
            let channel = |key: &str| -> Result<f64, String> {
                match object.get(key) {
                    Some(value) => js_value::ops::to_number(value),
                    None => Ok(f64::NAN),
                }
            };
            Ok(Color {
                r: channel("r")?,
                g: channel("g")?,
                b: channel("b")?,
                a: channel("a")?,
            })
        }
        other => parse_color_value(other),
    }
}

fn bind_solid_paints(
    graph: &mut Graph,
    node_id: &JsString,
    variable_id: &JsString,
) -> Result<(), String> {
    let Some(node) = graph.node(node_id).cloned() else {
        return Ok(());
    };
    let fill_fields: Vec<String> = node
        .fills
        .value()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, fill)| fill.type_ == scene_graph::types::FillType::Solid)
        .map(|(index, _)| format!("fills/{index}/color"))
        .collect();
    let stroke_fields: Vec<String> = node
        .strokes
        .value()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, stroke)| stroke.type_ == scene_graph::types::FillType::Solid)
        .map(|(index, _)| format!("strokes/{index}/color"))
        .collect();
    for field in fill_fields.iter().chain(stroke_fields.iter()) {
        graph.bind_variable(node_id, field, variable_id)?;
    }
    for child in graph.get_children(node_id) {
        bind_solid_paints(graph, &child, variable_id)?;
    }
    Ok(())
}

fn place_artwork(
    graph: &mut Graph,
    artwork: &Artwork,
    props: &JsValue,
    size: f64,
    parent_id: &JsString,
    context: &RenderContext<'_>,
) -> Result<JsString, String> {
    let parent_layout = graph
        .node(parent_id)
        .and_then(|node| node.layout_mode.value().copied())
        .map_or_else(|| string_value("NONE"), |mode| string_value(mode.as_str()));
    let mut overrides = JsObject::new();
    if let Some(JsValue::String(units)) = object_of(props).and_then(|props| props.get("label"))
        && !units.is_empty()
    {
        overrides.insert("name", JsValue::String(units.clone()));
    }
    let (w, h) = crate::overrides::apply_size_overrides(props, &mut overrides, &parent_layout)?;
    if !matches!(w, JsValue::Number(_)) {
        overrides.insert("width", JsValue::Number(size));
    }
    if !matches!(h, JsValue::Number(_)) {
        overrides.insert("height", JsValue::Number(size));
    }
    let modes = match object_of(props).and_then(|props| props.get("mode")) {
        Some(value) => variable_modes(graph, value)?,
        None => None,
    };
    if let Some(JsValue::Object(map)) = &modes {
        overrides.insert("variableModes", JsValue::Object(map.clone()));
    }
    let color_value = object_of(props)
        .and_then(|props| props.get("color"))
        .cloned()
        .unwrap_or(JsValue::Undefined);
    let handle = crate::design_vars::variable_handle(&color_value)?;
    let variable_id = match &handle {
        Some(handle) => Some(require_variable_id(graph, handle)?),
        None => None,
    };
    let layer = LayerContext {
        parent_id: parent_id.clone(),
        modes: modes.clone(),
    };
    let resolved = variable_id
        .as_ref()
        .and_then(|id| resolve_for_layer(graph, id, &layer));
    if let Some(handle) = &handle
        && !matches!(resolved, Some(JsValue::Object(_)))
    {
        return Err(format!(
            "Cannot resolve color variable {} for color",
            String::from_utf16_lossy(&handle.name.0)
        ));
    }
    let color = match &resolved {
        Some(value @ JsValue::Object(_)) => color_from_js(value)?,
        _ => parse_color_value(&color_value)?,
    };
    let placement = ArtworkPlacement {
        parent_id: parent_id.clone(),
        size,
        color,
        overrides,
    };
    let node = context.host.create_artwork(graph, artwork, &placement)?;
    if let Some(variable_id) = &variable_id {
        bind_solid_paints(graph, &node, variable_id)?;
    }
    Ok(node)
}

/// `renderArtworkNode`: `<Icon>` and inline `<svg>` bind component properties as a VECTOR, then
/// place their artwork and write the property references and boolean `visible` onto the frame.
fn render_artwork_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    context: &mut RenderContext<'_>,
) -> Result<JsString, String> {
    let lookup = |graph: &Graph, name: &JsString| resolve_component_named(graph, name, None);
    let bound = bind_properties(
        graph,
        &tree.props,
        "VECTOR",
        parent_id,
        &lookup,
        &mut context.ids,
    )?;
    let artwork = TreeNode {
        kind: tree.kind.clone(),
        props: bound.props.clone(),
        children: tree.children.clone(),
    };
    let node = if artwork.kind == "icon" {
        render_icon_node(graph, &artwork, parent_id, context)?
    } else {
        render_svg_node(graph, &artwork, parent_id, context)?
    };
    let mut metadata = JsObject::new();
    if !bound.references.is_empty() {
        metadata.insert(
            "componentPropertyReferences",
            references_value(&bound.references),
        );
    }
    if let JsValue::Object(props) = &bound.props
        && let Some(JsValue::Bool(visible)) = props.get("visible")
    {
        metadata.insert("visible", JsValue::Bool(*visible));
    }
    if !metadata.is_empty() {
        graph.update_node(&node, patch_of(&metadata)?)?;
    }
    Ok(node)
}

fn render_icon_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    context: &RenderContext<'_>,
) -> Result<JsString, String> {
    let props = object_of(&tree.props);
    let name_value = props.and_then(|props| props.get("name"));
    if !name_value.is_some_and(js_value::ops::truthy) {
        return Err("<Icon> requires a name prop (e.g. name=\"lucide:heart\")".to_owned());
    }
    let name = match name_value {
        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
        Some(other) => {
            String::from_utf16_lossy(&js_value::ops::to_js_string(other).unwrap_or_default())
        }
        None => String::new(),
    };
    let size = number_prop_or(props.and_then(|props| props.get("size")), 24.0)?;
    let artwork = context
        .host
        .icon(&name, size)?
        .ok_or_else(|| format!("Icon \"{name}\" not found"))?;
    place_artwork(graph, &artwork, &tree.props, size, parent_id, context)
}

fn render_svg_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    context: &RenderContext<'_>,
) -> Result<JsString, String> {
    let props = object_of(&tree.props);
    let number_of = |key: &str| match props.and_then(|props| props.get(key)) {
        Some(JsValue::Number(number)) => *number,
        _ => 0.0,
    };
    let explicit_w = number_of("w");
    let explicit_h = number_of("h");
    let size = if explicit_w > 0.0 || explicit_h > 0.0 {
        explicit_w.max(explicit_h)
    } else {
        number_prop_or(props.and_then(|props| props.get("size")), 24.0)?
    };
    let body = match props.and_then(|props| props.get("body")) {
        Some(JsValue::String(units)) if !units.is_empty() => String::from_utf16_lossy(units),
        _ => {
            let mut joined = String::new();
            for child in &tree.children {
                if let TreeChild::Text(text) = child {
                    joined.push_str(text);
                }
            }
            joined
        }
    };
    let elements: Vec<TreeNode> = tree
        .children
        .iter()
        .filter_map(|child| match child {
            TreeChild::Node(node) => Some((**node).clone()),
            TreeChild::Text(_) => None,
        })
        .collect();
    let source = SvgSource {
        body,
        elements,
        props: tree.props.clone(),
    };
    let artwork = context.host.svg(&source, size)?.ok_or_else(|| {
        "<svg> requires SVG markup, a body prop, or supported SVG shape children".to_owned()
    })?;
    place_artwork(graph, &artwork, &tree.props, size, parent_id, context)
}

fn render_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    context: &mut RenderContext<'_>,
    scope: Option<&mut RekaScope>,
    fresh: Fresh<'_>,
) -> Result<JsString, String> {
    let node = render_node_content(graph, tree, parent_id, context, scope, fresh)?;
    fresh(graph)?;
    let name = graph
        .node(&node)
        .and_then(|node| node.name.value().cloned())
        .map(|name| String::from_utf16_lossy(&name.0))
        .unwrap_or_default();
    if tree.kind == "connector" {
        // `onNode` hands a connector its tree for `resolveConnectorEnds`; it takes no `ref`.
        context.connectors.push((node.clone(), tree.clone()));
    } else {
        let ref_value = object_of(&tree.props).and_then(|props| props.get("ref"));
        context.refs.mark(ref_value, &node, &name);
    }
    Ok(node)
}

fn render_node_content(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    context: &mut RenderContext<'_>,
    mut scope: Option<&mut RekaScope>,
    fresh: Fresh<'_>,
) -> Result<JsString, String> {
    assert_alive(graph, parent_id, fresh)?;
    if tree.kind == "icon" || tree.kind == "svg" {
        return render_artwork_node(graph, tree, parent_id, context);
    }
    if let Some(rendered) =
        render_reka_node(graph, tree, parent_id, scope.as_deref_mut(), context, fresh)?
    {
        return Ok(rendered);
    }
    if text_content_name(&tree.kind).is_some() {
        return Err(format!(
            "<{}> must be inside <Text>",
            text_content_name(&tree.kind).unwrap_or_default()
        ));
    }
    if tree.kind == "instance" {
        return render_instance_node(graph, tree, parent_id, context, fresh);
    }
    if tree.kind == "sticky" {
        return render_own_layer_sticky(graph, tree, parent_id, fresh);
    }
    if tree.kind == "shape" {
        return render_own_layer_shape(graph, tree, parent_id, fresh);
    }
    if tree.kind == "connector" {
        return render_own_layer_connector(graph, tree, parent_id, fresh);
    }
    let node_type =
        kind_of(&tree.kind).ok_or_else(|| format!("Unknown element: <{}>", tree.kind))?;
    let lookup = |graph: &Graph, name: &JsString| resolve_component_named(graph, name, None);
    let (overrides, bindings) = element_overrides(
        graph,
        node_type,
        tree,
        parent_id,
        &lookup,
        &mut context.ids,
        fresh,
    )?;
    let node = create_node(graph, node_type, parent_id, &overrides)?;
    apply_bindings(graph, &node, &bindings)?;
    if node_type == "VECTOR" {
        let current = graph
            .node(&node)
            .cloned()
            .ok_or_else(|| "Node has been removed".to_owned())?;
        crate::vector_paths::place_vector_paths_computed(graph, &current, &tree.props)?;
    }
    for child in &tree.children {
        let TreeChild::Node(child) = child else {
            continue;
        };
        // Text holds characters and style runs, not layers: its `<Span>`/`<Paragraph>` children
        // are part of `textContentFields`, and any other layer is refused rather than lost.
        if graph
            .node(&node)
            .is_some_and(|n| n.type_.value().map(|kind| kind.as_str()) == Some("TEXT"))
        {
            if crate::text_content::is_text_content(child) {
                continue;
            }
            return Err(format!("<{}> cannot be inside <Text>", child.kind));
        }
        assert_alive(graph, &node, fresh)?;
        render_node(graph, child, &node, context, scope.as_deref_mut(), fresh)?;
    }
    if node_type == "COMPONENT_SET" {
        infer_component_set_properties(graph, &node, &mut context.ids)?;
    }
    Ok(node)
}

/// `renderOwnLayerElement` for a sticky note (`renderStickyNode`).
fn render_own_layer_sticky(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    fresh: Fresh<'_>,
) -> Result<JsString, String> {
    fresh(graph)?;
    let parent_layout = graph
        .node(parent_id)
        .and_then(|node| node.layout_mode.value().copied())
        .map_or_else(|| string_value("NONE"), |mode| string_value(mode.as_str()));
    let modes = match object_of(&tree.props).and_then(|props| props.get("mode")) {
        Some(value) => variable_modes(graph, value)?,
        None => None,
    };
    let layer_context = LayerContext {
        parent_id: parent_id.clone(),
        modes: modes.clone(),
    };
    let (props, bindings) = prepare_props(graph, &tree.props, false, &layer_context)?;
    let parsed = crate::own_layer::read_sticky_props(&JsValue::Object(props.clone()));
    let profile = graph
        .document_color_space
        .to_rust()
        .unwrap_or_else(|| "srgb".to_owned());
    let layer = crate::props_overrides::props_to_overrides(
        &JsValue::Object(parsed),
        false,
        &parent_layout,
        &profile,
    )?;
    let mut filtered = JsObject::new();
    for (key, value) in layer.iter() {
        if !matches!(value, JsValue::Undefined) {
            filtered.insert(key, value.clone());
        }
    }
    if let Some(JsValue::Object(modes)) = modes {
        filtered.insert("variableModes", JsValue::Object(modes));
    }
    let prepared = TreeNode {
        kind: tree.kind.clone(),
        props: JsValue::Object(props),
        children: tree.children.clone(),
    };
    let node = crate::own_layer::render_sticky_node(graph, &prepared, parent_id, &filtered)?;
    apply_bindings(graph, &node, &bindings)?;
    Ok(node)
}

/// `renderOwnLayerElement` for a FigJam shape with text (`renderShapeNode`).
fn render_own_layer_shape(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    fresh: Fresh<'_>,
) -> Result<JsString, String> {
    fresh(graph)?;
    let parent_layout = graph
        .node(parent_id)
        .and_then(|node| node.layout_mode.value().copied())
        .map_or_else(|| string_value("NONE"), |mode| string_value(mode.as_str()));
    let modes = match object_of(&tree.props).and_then(|props| props.get("mode")) {
        Some(value) => variable_modes(graph, value)?,
        None => None,
    };
    let layer_context = LayerContext {
        parent_id: parent_id.clone(),
        modes: modes.clone(),
    };
    let (props, bindings) = prepare_props(graph, &tree.props, false, &layer_context)?;
    let parsed = crate::own_layer::read_shape_props(&JsValue::Object(props.clone()));
    let profile = graph
        .document_color_space
        .to_rust()
        .unwrap_or_else(|| "srgb".to_owned());
    let layer = crate::props_overrides::props_to_overrides(
        &JsValue::Object(parsed),
        false,
        &parent_layout,
        &profile,
    )?;
    let mut filtered = JsObject::new();
    for (key, value) in layer.iter() {
        if !matches!(value, JsValue::Undefined) {
            filtered.insert(key, value.clone());
        }
    }
    if let Some(JsValue::Object(modes)) = modes {
        filtered.insert("variableModes", JsValue::Object(modes));
    }
    let prepared = TreeNode {
        kind: tree.kind.clone(),
        props: JsValue::Object(props),
        children: tree.children.clone(),
    };
    let node = crate::own_layer::render_shape_node(graph, &prepared, parent_id, &filtered)?;
    apply_bindings(graph, &node, &bindings)?;
    Ok(node)
}

/// `renderOwnLayerElement` for a FigJam connector (`renderConnectorNode`).
fn render_own_layer_connector(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    fresh: Fresh<'_>,
) -> Result<JsString, String> {
    fresh(graph)?;
    let parent_layout = graph
        .node(parent_id)
        .and_then(|node| node.layout_mode.value().copied())
        .map_or_else(|| string_value("NONE"), |mode| string_value(mode.as_str()));
    let modes = match object_of(&tree.props).and_then(|props| props.get("mode")) {
        Some(value) => variable_modes(graph, value)?,
        None => None,
    };
    let layer_context = LayerContext {
        parent_id: parent_id.clone(),
        modes: modes.clone(),
    };
    let (props, bindings) = prepare_props(graph, &tree.props, false, &layer_context)?;
    let parsed = crate::own_layer::read_own_layer_props(&JsValue::Object(props.clone()));
    let profile = graph
        .document_color_space
        .to_rust()
        .unwrap_or_else(|| "srgb".to_owned());
    let layer = crate::props_overrides::props_to_overrides(
        &JsValue::Object(parsed),
        false,
        &parent_layout,
        &profile,
    )?;
    let mut filtered = JsObject::new();
    for (key, value) in layer.iter() {
        if !matches!(value, JsValue::Undefined) {
            filtered.insert(key, value.clone());
        }
    }
    if let Some(JsValue::Object(modes)) = modes {
        filtered.insert("variableModes", JsValue::Object(modes));
    }
    let prepared = TreeNode {
        kind: tree.kind.clone(),
        props: JsValue::Object(props),
        children: tree.children.clone(),
    };
    let node = crate::own_layer::render_connector_node(graph, &prepared, parent_id, &filtered)?;
    apply_bindings(graph, &node, &bindings)?;
    Ok(node)
}

/// `renderRekaNode(graph, tree, parentId, scope, hooks)`: a Reka root, part, repeated part,
/// input or frame; `None` for any other element.
fn render_reka_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    scope: Option<&mut RekaScope>,
    context: &mut RenderContext<'_>,
    fresh: Fresh<'_>,
) -> Result<Option<JsString>, String> {
    if let Some(container) = crate::reka::container_part(&tree.kind) {
        return Ok(Some(render_reka_part(
            graph, tree, parent_id, scope, context, container, fresh,
        )?));
    }
    let Some(role) = crate::export::reka::reka_role(&tree.kind) else {
        return Ok(None);
    };
    let part_name = tree
        .kind
        .split_once('.')
        .map_or_else(|| tree.kind.clone(), |(_, part)| part.to_owned());
    match role {
        crate::export::reka::Role::Root(kind) => {
            if crate::reka::names_component(&tree.props) {
                return Ok(Some(render_instance_node(
                    graph, tree, parent_id, context, fresh,
                )?));
            }
            let variants = tree
                .children
                .iter()
                .any(|child| matches!(child, TreeChild::Node(node) if node.kind == "component"));
            let stripped = without_behaviour_props(tree);
            let root_type = if variants {
                "COMPONENT_SET"
            } else {
                "COMPONENT"
            };
            let root = create_reka_element(graph, root_type, &stripped, parent_id, context, fresh)?;
            let mut own = crate::reka::create_scope(kind, root.clone());
            for child in crate::reka::wrap_repeated_parts(tree, kind) {
                let TreeChild::Node(child) = child else {
                    continue;
                };
                render_node(graph, &child, &root, context, Some(&mut own), fresh)?;
            }
            if variants {
                infer_component_set_properties(graph, &root, &mut context.ids)?;
            }
            crate::reka::finish_root(graph, &own, &tree.props)?;
            Ok(Some(root))
        }
        crate::export::reka::Role::Part(part) => Ok(Some(render_reka_part(
            graph, tree, parent_id, scope, context, part, fresh,
        )?)),
        crate::export::reka::Role::Repeat(container) => {
            let frame = create_reka_element(
                graph,
                "FRAME",
                &laid_out(named(tree, &part_name)),
                parent_id,
                context,
                fresh,
            )?;
            if let Some(scope) = scope {
                for child in &tree.children {
                    if let TreeChild::Node(child) = child {
                        render_node(graph, child, &frame, context, Some(&mut *scope), fresh)?;
                    }
                }
            } else {
                for child in &tree.children {
                    if let TreeChild::Node(child) = child {
                        render_node(graph, child, &frame, context, None, fresh)?;
                    }
                }
            }
            if container == "panels" {
                fresh(graph)?;
                let siblings = graph.get_children(parent_id);
                let hidden = object_of(&tree.props)
                    .and_then(|props| props.get("visible"))
                    .is_none();
                if siblings.first() != Some(&frame) && hidden {
                    let mut patch = JsObject::new();
                    patch.insert("visible", JsValue::Bool(false));
                    graph.update_node(&frame, patch_of(&patch)?)?;
                }
            }
            Ok(Some(frame))
        }
        crate::export::reka::Role::Input(value_id) => {
            let Some(scope) = scope else {
                return Err(format!("<{}> must be inside its Root", tree.kind));
            };
            let text = create_reka_element(
                graph,
                "TEXT",
                &named(tree, "Text"),
                parent_id,
                context,
                fresh,
            )?;
            let property_name = match object_of(&tree.props).and_then(|props| props.get("name")) {
                Some(JsValue::String(units)) => String::from_utf16_lossy(units),
                _ => "Text".to_owned(),
            };
            crate::reka::bind_input(
                graph,
                scope,
                &text,
                value_id,
                &property_name,
                &mut context.ids,
            )?;
            Ok(Some(text))
        }
        crate::export::reka::Role::Frame => {
            let frame = create_reka_element(
                graph,
                "FRAME",
                &laid_out(named(tree, &part_name)),
                parent_id,
                context,
                fresh,
            )?;
            if let Some(scope) = scope {
                for child in &tree.children {
                    if let TreeChild::Node(child) = child {
                        render_node(graph, child, &frame, context, Some(&mut *scope), fresh)?;
                    }
                }
            }
            Ok(Some(frame))
        }
    }
}

/// A Reka part: a frame that draws the part, bound to its slot.
fn render_reka_part(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    scope: Option<&mut RekaScope>,
    context: &mut RenderContext<'_>,
    part: &str,
    fresh: Fresh<'_>,
) -> Result<JsString, String> {
    let Some(scope) = scope else {
        return Err(format!("<{}> must be inside its Root", tree.kind));
    };
    let part_name = tree
        .kind
        .split_once('.')
        .map_or_else(|| tree.kind.clone(), |(_, name)| name.to_owned());
    let frame = create_reka_element(
        graph,
        "FRAME",
        &laid_out(named(tree, &part_name)),
        parent_id,
        context,
        fresh,
    )?;
    for child in &tree.children {
        if let TreeChild::Node(child) = child {
            render_node(graph, child, &frame, context, Some(&mut *scope), fresh)?;
        }
    }
    crate::reka::bind_part(graph, scope, &frame, part, &mut context.ids)?;
    Ok(frame)
}

/// `withoutBehaviourProps(tree)`: the tree without the props that describe the behaviour.
fn without_behaviour_props(tree: &TreeNode) -> TreeNode {
    const BEHAVIOUR_PROPS: [&str; 9] = [
        "modelValue",
        "open",
        "disabled",
        "filled",
        "states",
        "min",
        "max",
        "step",
        "defaultValue",
    ];
    let props = match object_of(&tree.props) {
        Some(object) => {
            let mut kept = JsObject::new();
            for (key, value) in object.iter() {
                let key = String::from_utf16_lossy(key);
                if !BEHAVIOUR_PROPS.contains(&key.as_str()) {
                    kept.insert(&key, value.clone());
                }
            }
            JsValue::Object(kept)
        }
        None => JsValue::Object(JsObject::new()),
    };
    TreeNode {
        kind: tree.kind.clone(),
        props,
        children: tree.children.clone(),
    }
}

/// `named(tree, fallback)`: the tree with a name for a part JSX leaves unnamed.
fn named(tree: &TreeNode, fallback: &str) -> TreeNode {
    if object_of(&tree.props)
        .and_then(|props| props.get("name"))
        .is_some()
    {
        return tree.clone();
    }
    let mut props = object_of(&tree.props).cloned().unwrap_or_default();
    props.insert("name", JsValue::String(fallback.encode_utf16().collect()));
    TreeNode {
        kind: tree.kind.clone(),
        props: JsValue::Object(props),
        children: tree.children.clone(),
    }
}

/// `laidOut(tree)`: a content part with no layout of its own stacks its children in a column.
fn laid_out(tree: TreeNode) -> TreeNode {
    let content = tree
        .children
        .iter()
        .any(|child| matches!(child, TreeChild::Node(_)));
    if !content {
        return tree;
    }
    let has_layout = ["flex", "display", "w", "h"].iter().any(|name| {
        crate::overrides::design_jsx_prop(&tree.props, name)
            .is_ok_and(|value| !matches!(value, JsValue::Undefined))
    });
    if has_layout {
        return tree;
    }
    let mut props = object_of(&tree.props).cloned().unwrap_or_default();
    props.insert("flex", JsValue::String("col".encode_utf16().collect()));
    TreeNode {
        kind: tree.kind.clone(),
        props: JsValue::Object(props),
        children: tree.children,
    }
}

/// `hooks.create`: an element's overrides, its node, and its variable bindings.
fn create_reka_element(
    graph: &mut Graph,
    node_type: &str,
    tree: &TreeNode,
    parent_id: &JsString,
    context: &mut RenderContext<'_>,
    fresh: Fresh<'_>,
) -> Result<JsString, String> {
    let lookup = |graph: &Graph, name: &JsString| resolve_component_named(graph, name, None);
    let (overrides, bindings) = element_overrides(
        graph,
        node_type,
        tree,
        parent_id,
        &lookup,
        &mut context.ids,
        fresh,
    )?;
    let node = create_node(graph, node_type, parent_id, &overrides)?;
    apply_bindings(graph, &node, &bindings)?;
    Ok(node)
}

fn assert_alive(graph: &mut Graph, id: &JsString, fresh: Fresh<'_>) -> Result<(), String> {
    fresh(graph)?;
    if graph.node(id).is_none() {
        return Err("Render aborted: target parent was removed while rendering".to_owned());
    }
    Ok(())
}
