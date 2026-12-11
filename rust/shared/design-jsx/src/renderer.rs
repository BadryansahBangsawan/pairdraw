//! `packages/design-jsx/src/renderer.ts`: the resolved tree into graph layers, ported for the
//! element path that needs no renderer host.
//!
//! What this covers: plain elements (frames, shapes, components, text with string children),
//! `elementOverrides`, written child order, root positions, `deferLayout`, and the error paths
//! that need no graph state. What is listed, not faked:
//!
//! - `Icon`, `<svg>`, `Vector` artwork: `DesignJSXServices::icon`/`svg`/`createArtwork` and
//!   `vectorBounds` are the renderer host's (icon library, vector conversion, Skia). A tree that
//!   reaches them fails with the host's message.
//! - `layout`: the host's (taffy with Yoga defaults, font host for text); a render without
//!   `deferLayout` calls [`RenderHost::layout`] and fails when the host has none.
//! - Instances and component properties (`bindProperties`, `inferComponentSetProperties`), own
//!   layer elements (`renderStickyNode`, `renderShapeNode`, `renderConnectorNode`), Reka
//!   behaviours, variable binding (`variables/graph.ts`) and `<Span>`/`<Paragraph>` runs
//!   (`text-content.ts`) are not ported yet; each returns an error naming what it needs instead
//!   of drawing something else.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::Fallback;
use scene_graph::scene::variables::model::VarValue;
use scene_graph::types::{Color, JsString, decode_node_patch};

use crate::design_vars::{require_variable_id, variable_handle, variable_modes};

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
}

/// Engine work a render needs. The driver supplies a host that reports what it cannot do.
pub trait RenderHost {
    /// Size and lay out the rendered roots once they are in place.
    ///
    /// # Errors
    /// The host's message.
    fn layout(&self, graph: &mut Graph, root_ids: &[JsString]) -> Result<(), String>;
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

fn kind_of(node_type: &str) -> Option<&'static str> {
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

fn ref_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "icon" | "svg" => Some("artwork (icon/svg/createArtwork)"),
        "instance" => Some("Instances (bindProperties)"),
        "sticky" | "shape" | "connector" => Some("own-layer element renderer"),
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

fn has_vector_paths(props: &JsValue) -> bool {
    let JsValue::Object(object) = props else {
        return false;
    };
    object.get("d").is_some() || object.get("paths").is_some()
}

/// Texts that name a text layer (`textContentFields`' first branch).
fn plain_text(tree: &TreeNode) -> Result<Option<String>, String> {
    if tree.children.iter().any(
        |child| matches!(child, TreeChild::Node(node) if text_content_name(&node.kind).is_some()),
    ) {
        return Err(
            "<Span>/<Paragraph> runs need the text-content port, which is not in Rust yet"
                .to_owned(),
        );
    }
    let child_text: String = tree
        .children
        .iter()
        .filter_map(|child| match child {
            TreeChild::Text(text) => Some(text.as_str()),
            TreeChild::Node(_) => None,
        })
        .collect();
    if !child_text.is_empty() {
        return Ok(Some(child_text));
    }
    let JsValue::Object(props) = &tree.props else {
        return Ok(None);
    };
    for key in ["text", "characters", "content", "label", "value", "title"] {
        if let Some(JsValue::String(units)) = props.get(key)
            && let Ok(text) = String::from_utf16(units)
        {
            return Ok(Some(text));
        }
    }
    Ok(None)
}

/// `String.prototype.trim`: JavaScript's whitespace includes U+FEFF, which Rust's `trim` keeps.
fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| {
        matches!(
            c,
            '\u{0009}'
                | '\u{000A}'
                | '\u{000B}'
                | '\u{000C}'
                | '\u{000D}'
                | '\u{0020}'
                | '\u{00A0}'
                | '\u{1680}'
                | '\u{2000}'
                ..='\u{200A}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202F}'
                    | '\u{205F}'
                    | '\u{3000}'
                    | '\u{FEFF}'
        )
    })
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

fn is_variable_marker(value: &JsValue) -> bool {
    let JsValue::Object(object) = value else {
        return false;
    };
    ["$ref"].iter().any(|key| object.get(*key).is_some())
        || (object.get("name").is_some() && object.get("collection").is_some())
}

fn refuses_host_work(tree: &TreeNode) -> Result<(), String> {
    let JsValue::Object(props) = &tree.props else {
        return Ok(());
    };
    for key in [
        "bg",
        "fill",
        "stroke",
        "color",
        "fills",
        "strokes",
        "style",
        "properties",
        "component",
        "componentId",
        "of",
        "overrides",
    ] {
        if let Some(value) = props.get(key)
            && (is_variable_marker(value)
                || matches!(value, JsValue::Object(object) if object.get("defaultValue").is_some()))
        {
            return Err(format!(
                "the `{key}` prop needs the variables/property/ref port, which is not in Rust yet"
            ));
        }
    }
    Ok(())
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

/// `resolveForLayer(graph, id, parentId, modes)`: the value in the layer's pinned or inherited
/// modes; `None` when it cannot be resolved.
fn resolve_for_layer(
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
fn bind_variable_prop(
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

fn prepare_scalar_bindings(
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

/// The fields and variable bindings an element's props set on a `node_type` node under
/// `parent_id` (`elementOverrides`).
///
/// # Errors
/// The prop schema's error, or the error naming the port a variable/property prop needs.
pub fn element_overrides(
    graph: &Graph,
    node_type: &str,
    tree: &TreeNode,
    parent_id: &JsString,
) -> Result<(JsObject, Vec<(String, String)>), String> {
    refuses_host_work(tree)?;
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
    let (props, bindings) = prepare_props(graph, &tree.props, is_text, &layer)?;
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
    if let Some(JsValue::Object(modes)) = modes {
        overrides.insert("variableModes", JsValue::Object(modes));
    }
    if is_text {
        if let Some(text) = plain_text(tree)? {
            overrides.insert("text", string_value(&text));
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

fn create_node(
    graph: &mut Graph,
    node_type: &str,
    parent_id: &JsString,
    overrides: &JsObject,
) -> Result<JsString, String> {
    let value = JsValue::Object(overrides.clone());
    let text = String::from_utf16_lossy(&js_json::stringify(&js_value::to_json(&value)));
    let patch = decode_node_patch(&text)?;
    graph.create_node(node_type, parent_id, &patch)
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
        None => graph
            .get_pages(true)
            .first()
            .cloned()
            .ok_or_else(|| "no page in the graph".to_owned())?,
    };
    // The TS order renders components before the roots naming them; no supported element names
    // another one (that needs Instances), so the written order is the order here.
    let original_child_count = graph.get_children(&parent_id).len();
    let mut created = Vec::with_capacity(roots.len());
    for (index, root) in roots.iter().enumerate() {
        assert_alive(graph, &parent_id)?;
        let id = render_node(graph, root, &parent_id)?;
        let (x, y) = options
            .positions
            .get(index)
            .copied()
            .unwrap_or((options.x, options.y));
        if x.is_some() || y.is_some() {
            let mut patch = JsObject::new();
            if let Some(x) = x {
                patch.insert("x", JsValue::Number(x));
            }
            if let Some(y) = y {
                patch.insert("y", JsValue::Number(y));
            }
            let fields = js_value::to_json(&JsValue::Object(patch));
            graph.update_node(&id, decode_node_patch(&js_string(&fields))?)?;
        }
        created.push(id);
    }
    for (index, id) in created.iter().enumerate() {
        graph.insert_child_at(id, &parent_id, (original_child_count + index) as f64)?;
    }
    if !options.defer_layout {
        host.layout(graph, &created)?;
    }
    Ok(created
        .iter()
        .filter_map(|id| result_of(graph, id, &[]))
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

fn render_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
) -> Result<JsString, String> {
    assert_alive(graph, parent_id)?;
    if let Some(needs) = ref_kind(&tree.kind) {
        if tree.kind == "svg" {
            // Inline SVG is artwork; the host's `svg()` decides whether it has supported shapes.
            return Err("<svg> needs the renderer host's svg()/createArtwork; not available in the Rust port yet".to_owned());
        }
        return Err(format!(
            "<{}> needs the {needs} port, which is not in Rust yet",
            tree.kind
        ));
    }
    if text_content_name(&tree.kind).is_some() {
        return Err(format!(
            "<{}> must be inside <Text>",
            text_content_name(&tree.kind).unwrap_or_default()
        ));
    }
    let node_type =
        kind_of(&tree.kind).ok_or_else(|| format!("Unknown element: <{}>", tree.kind))?;
    let (overrides, bindings) = element_overrides(graph, node_type, tree, parent_id)?;
    let node = create_node(graph, node_type, parent_id, &overrides)?;
    for (field, variable_id) in bindings {
        graph.bind_variable(&node, &field, &JsString::from(variable_id.as_str()))?;
    }
    if node_type == "VECTOR" && has_vector_paths(&tree.props) {
        return Err("vectorBounds needs the renderer host".to_owned());
    }
    for child in &tree.children {
        let TreeChild::Node(child) = child else {
            continue;
        };
        if graph
            .node(&node)
            .is_some_and(|n| n.type_.value().map(|kind| kind.as_str()) == Some("TEXT"))
        {
            return Err(format!("<{}> cannot be inside <Text>", child.kind));
        }
        assert_alive(graph, &node)?;
        render_node(graph, child, &node)?;
    }
    Ok(node)
}

fn assert_alive(graph: &Graph, id: &JsString) -> Result<(), String> {
    if graph.node(id).is_none() {
        return Err("Render aborted: target parent was removed while rendering".to_owned());
    }
    Ok(())
}

fn js_string(value: &js_json::Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(value))
}
