//! `senceNodesToDesignDocument` (`export/projection.ts`): the document assembly for the
//! layout-and-paint subset; every declined feature fails with `Unported: <what>`.

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, MaskType, NodeType, SceneNode};

use crate::layout::{Style, style_from_scene_node};
use crate::text;
use crate::tokens::{CssModes, DesignTokens};
use crate::{DesignNode, Document, Element, SourcePlacement};

/// Draws a vector-shaped layer as an `<svg>` element, as the HTML export's `vectorElement` does.
pub type VectorElementRenderer<'a> =
    &'a dyn Fn(&Graph, &SceneNode) -> Result<Option<Element>, String>;

#[derive(Default)]
pub struct ProjectOptions<'a> {
    pub include_source_ids: bool,
    pub include_layer_names: bool,
    /// Draws a vector-shaped layer as the renderer's `<svg>`; without it the layer is a box.
    pub vector_element: Option<VectorElementRenderer<'a>>,
    /// Bound fields as `var(--name)` and mode attributes (`sceneNodesToDesignDocument`'s
    /// `tokens`, which defaults to true in the original).
    pub tokens: bool,
    /// Hidden layers to project as shown, such as the tab panels a component reveals itself.
    pub shown: Option<&'a std::collections::HashSet<String>>,
}

fn unported(what: &str) -> String {
    format!("Unported: {what}")
}

fn number(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

fn placement_of(node: &SceneNode) -> Option<SourcePlacement> {
    Some(SourcePlacement {
        x: number(&node.x),
        y: number(&node.y),
        width: number(&node.width),
        height: number(&node.height),
    })
}

fn id_of(node: &SceneNode) -> String {
    node.id
        .value()
        .map(|id| String::from_utf16_lossy(&id.0))
        .unwrap_or_default()
}

fn text_of(value: Option<&JsString>) -> String {
    value
        .map(|value| String::from_utf16_lossy(&value.0))
        .unwrap_or_default()
}

fn own_layer_name(node: &SceneNode) -> Option<String> {
    let name = text_of(node.name.value());
    let kind = node.type_.value().map(|kind| kind.as_str()).unwrap_or("");
    (name != kind && !name.is_empty()).then_some(name)
}

fn image_source_url(node: &SceneNode) -> Option<String> {
    node.plugin_data
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .find(|entry| {
            text_of(Some(&entry.plugin_id)) == "pairdraw-dom-css"
                && text_of(Some(&entry.key)) == "image-source-url"
        })
        .map(|entry| text_of(Some(&entry.value)))
}

fn has_image_fill(node: &SceneNode) -> bool {
    node.fills
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .any(|fill| {
            matches!(
                fill.type_,
                scene_graph::types::FillType::Image
                    | scene_graph::types::FillType::Video
                    | scene_graph::types::FillType::Mesh
                    | scene_graph::types::FillType::Pattern
                    | scene_graph::types::FillType::Noise
                    | scene_graph::types::FillType::Custom
            )
        })
}

fn decline_node(node: &SceneNode) -> Result<(), String> {
    if scene_graph::scene::icons::read_icon(node).is_some() {
        return Err(unported("icons"));
    }
    if has_image_fill(node) {
        return Err(unported("image paints"));
    }
    Ok(())
}

fn attrs_for_node(node: &SceneNode, options: &ProjectOptions<'_>) -> IndexMap<String, String> {
    let mut attrs = IndexMap::new();
    if options.include_layer_names
        && let Some(name) = own_layer_name(node)
    {
        attrs.insert("data-name".to_owned(), name);
    }
    if options.include_source_ids {
        attrs.insert("data-pairdraw-node-id".to_owned(), id_of(node));
    }
    if let Some(source) = image_source_url(node) {
        attrs.insert("src".to_owned(), source);
    }
    attrs
}

fn tag_name_for_node(node: &SceneNode) -> &'static str {
    if node.type_.value() == Some(&NodeType::Section) {
        return "section";
    }
    let image = image_source_url(node).is_some();
    let children = node
        .child_ids
        .value()
        .map(|children| !children.is_empty())
        .unwrap_or(false);
    if !image || children {
        return "div";
    }
    "img"
}

fn node_children<'a>(graph: &'a Graph, node: &SceneNode) -> Vec<&'a SceneNode> {
    node.child_ids
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|id| graph.node(id))
        .collect()
}

/// A vector mask's outline as `clip-path`, in the sibling's own box; null where CSS cannot.
fn vector_mask_clip(mask: &SceneNode, sibling: &SceneNode) -> Option<String> {
    if mask.mask_type.value() != Some(&MaskType::Vector)
        || mask
            .child_ids
            .value()
            .is_some_and(|children| !children.is_empty())
        || number(&mask.rotation) != 0.0
    {
        return None;
    }
    let left = number(&mask.x) - number(&sibling.x);
    let top = number(&mask.y) - number(&sibling.y);
    if mask.type_.value() == Some(&NodeType::Rectangle) {
        let right = left + number(&mask.width);
        let bottom = top + number(&mask.height);
        return Some(format!(
            "polygon({} {}, {} {}, {} {}, {} {})",
            crate::css::plain_px(left),
            crate::css::plain_px(top),
            crate::css::plain_px(right),
            crate::css::plain_px(top),
            crate::css::plain_px(right),
            crate::css::plain_px(bottom),
            crate::css::plain_px(left),
            crate::css::plain_px(bottom)
        ));
    }
    if mask.type_.value() == Some(&NodeType::Ellipse) {
        let rx = number(&mask.width) / 2.0;
        let ry = number(&mask.height) / 2.0;
        return Some(format!(
            "ellipse({} {} at {} {})",
            crate::css::plain_px(rx),
            crate::css::plain_px(ry),
            crate::css::plain_px(left + rx),
            crate::css::plain_px(top + ry)
        ));
    }
    None
}

/// What a vector's own SVG draws, so the placement wrapper leaves it out; a backdrop stays on it.
fn vector_wrapper_paint(property: &str) -> bool {
    ["background", "border", "box-shadow", "outline", "filter"]
        .iter()
        .any(|prefix| property.starts_with(prefix))
}

/// A vector layer as the renderer's `<svg>`, placed where the layer's box would be: its
/// position, size, opacity, and transform stay, and its paint is the SVG's, not the box's.
fn vector_design_node(
    graph: &Graph,
    options: &ProjectOptions<'_>,
    node: &SceneNode,
    attrs: IndexMap<String, String>,
    style: Style,
) -> Result<Option<Element>, String> {
    let Some(renderer) = options.vector_element else {
        return Ok(None);
    };
    let Some(drawn) = renderer(graph, node)? else {
        return Ok(None);
    };
    let placement: Style = style
        .into_iter()
        .filter(|(property, _)| !vector_wrapper_paint(property))
        .collect();
    let mut merged_attrs = drawn.attrs;
    for (key, value) in attrs {
        merged_attrs.insert(key, value);
    }
    let mut inline = drawn.inline_style.unwrap_or_default();
    for (key, value) in placement {
        inline.insert(key, value);
    }
    Ok(Some(Element {
        tag_name: drawn.tag_name,
        attrs: merged_attrs,
        inline_style: Some(inline),
        children: drawn.children,
        source_id: id_of(node),
        source_type: node
            .type_
            .value()
            .map(|kind| kind.as_str().to_owned())
            .unwrap_or_default(),
        source_name: node
            .name
            .value()
            .map(|name| String::from_utf16_lossy(&name.0)),
        source: placement_of(node),
    }))
}

fn project_children(
    graph: &Graph,
    parent: &SceneNode,
    options: &ProjectOptions<'_>,
    tokens: Option<&DesignTokens<'_>>,
    modes: &CssModes,
    root: bool,
) -> Result<Vec<DesignNode>, String> {
    let mut projected = Vec::new();
    let mut masks: Vec<&SceneNode> = Vec::new();
    let mut after_mask = false;
    for child in node_children(graph, parent) {
        let is_mask = child.is_mask.value() == Some(&true);
        if child.visible.value() == Some(&true) && is_mask {
            masks = if after_mask {
                [masks, vec![child]].concat()
            } else {
                vec![child]
            };
            after_mask = true;
            continue;
        }
        after_mask = false;
        let Some(projected_node) =
            scene_node_to_design_node(graph, child, options, tokens, modes, root)?
        else {
            continue;
        };
        let mask = (masks.len() == 1).then(|| masks[0]);
        let mut projected_node = projected_node;
        if let (Some(mask), DesignNode::Element(element)) = (mask, &mut projected_node)
            && let Some(clip) = vector_mask_clip(mask, child)
        {
            let style = element.inline_style.get_or_insert_with(Style::new);
            style.insert("clip-path".to_owned(), clip);
        }
        projected.push(projected_node);
    }
    Ok(projected)
}

fn scene_node_to_design_node(
    graph: &Graph,
    node: &SceneNode,
    options: &ProjectOptions<'_>,
    tokens: Option<&DesignTokens<'_>>,
    inherited: &CssModes,
    root: bool,
) -> Result<Option<DesignNode>, String> {
    let shown = options
        .shown
        .is_some_and(|shown| shown.contains(&id_of(node)));
    if (node.visible.value() != Some(&true) && !shown) || node.internal_only.value() == Some(&true)
    {
        return Ok(None);
    }
    if node.type_.value() == Some(&NodeType::Slice) {
        return Ok(None);
    }
    decline_node(node)?;
    let parent = node
        .parent_id
        .value()
        .as_ref()
        .and_then(|id| id.as_ref())
        .and_then(|id| graph.node(id));
    let (entered_attrs, modes) = tokens.map_or_else(
        || (IndexMap::new(), inherited.clone()),
        |tokens| tokens.enter(node, inherited, root),
    );
    let mut attrs = attrs_for_node(node, options);
    attrs.extend(entered_attrs);
    let identity = || Element {
        tag_name: String::new(),
        attrs: attrs.clone(),
        inline_style: None,
        children: Vec::new(),
        source_id: id_of(node),
        source_type: node
            .type_
            .value()
            .map(|kind| kind.as_str().to_owned())
            .unwrap_or_default(),
        source_name: node
            .name
            .value()
            .map(|name| String::from_utf16_lossy(&name.0)),
        source: placement_of(node),
    };
    let css = |field: &str, literal: String| {
        tokens
            .and_then(|tokens| tokens.reference(node, field, &modes))
            .unwrap_or(literal)
    };
    if node.type_.value() == Some(&NodeType::Text) {
        let style = text::style_from_text_node(node, parent, &css)?;
        let content = text::text_element_content(node, style)?;
        return Ok(Some(DesignNode::Element(Box::new(Element {
            tag_name: content.tag_name,
            attrs,
            inline_style: Some(content.style),
            children: content.children,
            source_id: id_of(node),
            source_type: "TEXT".to_owned(),
            source_name: node
                .name
                .value()
                .map(|name| String::from_utf16_lossy(&name.0)),
            source: placement_of(node),
        }))));
    }
    let vector_shape = matches!(
        node.type_.value(),
        Some(NodeType::Vector | NodeType::BooleanOperation | NodeType::Star | NodeType::Polygon)
    );
    if (vector_shape || scene_graph::scene::icons::read_icon(node).is_some())
        && let Some(element) = vector_design_node(
            graph,
            options,
            node,
            attrs.clone(),
            style_from_scene_node(node, parent, &css)?,
        )?
    {
        return Ok(Some(DesignNode::Element(Box::new(element))));
    }
    let children = project_children(graph, node, options, tokens, &modes, false)?;
    if node.type_.value() == Some(&NodeType::Canvas) {
        return Ok(Some(DesignNode::Element(Box::new(Element {
            tag_name: "main".to_owned(),
            children,
            ..identity()
        }))));
    }
    let style = style_from_scene_node(node, parent, &css)?;
    let tag_name = tag_name_for_node(node);
    Ok(Some(DesignNode::Element(Box::new(Element {
        tag_name: tag_name.to_owned(),
        children,
        inline_style: Some(style),
        ..identity()
    }))))
}

/// `sceneGraphToDesignDocument`: project the children of `root` (the page root when omitted).
pub fn scene_graph_to_design_document(
    graph: &Graph,
    root: Option<&JsString>,
    options: &ProjectOptions<'_>,
) -> Result<Document, String> {
    let tokens = options.tokens.then(|| DesignTokens::new(graph));
    let modes = tokens
        .as_ref()
        .map(DesignTokens::default_modes)
        .unwrap_or_default();
    let root_id = root.unwrap_or_else(|| graph.root_id());
    let children = match graph.node(root_id) {
        Some(root) => project_children(graph, root, options, tokens.as_ref(), &modes, true)?,
        None => Vec::new(),
    };
    Ok(Document {
        children,
        theme_variables: tokens
            .as_ref()
            .map(DesignTokens::theme_variables)
            .unwrap_or_default(),
        stylesheet_variables: tokens
            .as_ref()
            .map(DesignTokens::stylesheet_variables)
            .unwrap_or_default(),
    })
}

/// `sceneNodesToDesignDocument`: project several nodes, including each own box.
pub fn scene_nodes_to_design_document(
    graph: &Graph,
    node_ids: &[JsString],
    options: &ProjectOptions<'_>,
) -> Result<Document, String> {
    let tokens = options.tokens.then(|| DesignTokens::new(graph));
    let modes = tokens
        .as_ref()
        .map(DesignTokens::default_modes)
        .unwrap_or_default();
    let mut children = Vec::new();
    for node_id in node_ids {
        let Some(node) = graph.node(node_id) else {
            continue;
        };
        if let Some(projected) =
            scene_node_to_design_node(graph, node, options, tokens.as_ref(), &modes, true)?
        {
            children.push(projected);
        }
    }
    Ok(Document {
        children,
        theme_variables: tokens
            .as_ref()
            .map(DesignTokens::theme_variables)
            .unwrap_or_default(),
        stylesheet_variables: tokens
            .as_ref()
            .map(DesignTokens::stylesheet_variables)
            .unwrap_or_default(),
    })
}
