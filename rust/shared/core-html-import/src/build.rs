//! `designDocumentToSceneGraph` (`import/scene-graph.ts`): the layers a styled DOM describes,
//! with their boxes, paints, rich text and auto layout.

use std::borrow::Cow;
use std::collections::HashSet;

use dom_css_graph::flow::{
    Flow, ParentFlow, apply_container_layout, apply_flow_sizing, apply_grid_placement,
    apply_wrapped_align_content,
};
use dom_css_graph::stacking::{Painted, apply_stacking};
use dom_css_graph::text::{Rich, apply_paragraphs};
use dom_css_import::js::trim as js_trim;
use dom_css_import::{DesignDocument, DesignElement, DesignNode, StyleMap};
use scene_graph::scene::rules::normalize_effects;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{
    Effect, Field, JsString, LayoutAlignSelf, LayoutMode, LayoutWrap, NodeField, NodePatch,
    PluginDataEntry, SceneNode, SceneNodeLayoutPositioning, SceneNodeTextAlignHorizontal, Slot,
    StyleRun,
};

use crate::background::{Size, background_paint};
use crate::base64;
use crate::shadows::{blur_radius_for_sigma, parse_css_shadows};
use crate::style::{TRANSPARENT, color_to_stroke, merged, pick, resolve_font_family_stack, to_js};
use crate::text::{
    CharacterStyle, block_rich_text, character_style_from_css, element_link, holds_text_blocks,
    inline_rich_text, is_inline_content,
};

const DOM_CSS_PLUGIN_ID: &str = "pairdraw-dom-css";
const IMAGE_SOURCE_URL_KEY: &str = "image-source-url";

/// `DesignDocumentToSceneGraphOptions`.
#[derive(Default)]
pub struct Options {
    pub page_name: Option<String>,
    /// The families the document can draw, as a host's font service answers; `None` takes every
    /// concrete family.
    pub available_families: Option<HashSet<String>>,
}

fn set(g: &mut Graph, id: &JsString, fields: Vec<NodeField>) -> Result<(), String> {
    g.assign_in_place(id, &NodePatch(fields))
}

fn node<'a>(g: &'a Graph, id: &JsString) -> Result<&'a SceneNode, String> {
    g.node(id).ok_or_else(|| format!("TypeError: no node {id}"))
}

fn number(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

fn optional_number(field: &scene_graph::types::Field<Option<f64>>) -> Option<f64> {
    field.value().cloned().flatten()
}

/// CSS shadows as effects, each blurred as the browser blurs it.
fn css_shadows(value: Option<String>) -> Result<Vec<Effect>, String> {
    let mut effects = parse_css_shadows(value)?;
    for effect in &mut effects {
        if let Effect::ShadowEffect(shadow) = effect
            && matches!(shadow.type_.as_str(), "DROP_SHADOW" | "INNER_SHADOW")
        {
            shadow.radius = blur_radius_for_sigma(shadow.radius / 2.0);
        }
    }
    Ok(effects)
}

/// The document with every element's font stack resolved to the family its text layer draws.
fn with_resolved_font_families(
    node: &DesignNode,
    resolve: &dyn Fn(&str) -> Option<String>,
) -> Result<DesignNode, String> {
    let DesignNode::Element(element) = node else {
        return Ok(node.clone());
    };
    let resolved = |style: &Option<StyleMap>| -> Result<Option<StyleMap>, String> {
        let Some(style) = style else {
            return Ok(None);
        };
        let Some(stack) = style.get("font-family") else {
            return Ok(Some(style.clone()));
        };
        let family = resolve(stack);
        Ok(Some(match family {
            Some(family) if family != *stack => {
                let mut next = style.clone();
                next.insert("font-family".to_owned(), family);
                next
            }
            _ => style.clone(),
        }))
    };
    let computed_style = resolved(&element.computed_style)?;
    let inline_style = resolved(&element.inline_style)?;
    // Its children are made anew: a copy of the old ones for every element around them would hold a page many times.
    let children = element
        .children
        .iter()
        .map(|child| with_resolved_font_families(child, resolve))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(DesignNode::Element(Box::new(DesignElement {
        tag_name: element.tag_name.clone(),
        attrs: element.attrs.clone(),
        children,
        inline_style,
        computed_style,
    })))
}

fn text_content(node: &DesignNode) -> String {
    match node {
        DesignNode::Text(text) => text.clone(),
        DesignNode::Element(element) => element.children.iter().map(text_content).collect(),
    }
}

fn is_text_like_element(element: &DesignElement) -> bool {
    [
        "span", "p", "label", "strong", "em", "button", "a", "h1", "h2", "h3", "h4", "h5", "h6",
    ]
    .contains(&element.tag_name.as_str())
}

fn first_css_number(style: &StyleMap, properties: &[&str]) -> Option<f64> {
    for property in properties {
        if let Some(parsed) = sg_css::parse_css_number(pick(style, property))
            .ok()
            .flatten()
        {
            return Some(parsed);
        }
    }
    None
}

/// Puts one background layer behind the children, at the area a picture shows or over the whole
/// box.
fn add_background_layer(
    g: &mut Graph,
    parent: &SceneNode,
    layer: &crate::background::BackgroundLayerPaint,
) -> Result<(), String> {
    let mut fields = vec![NodeField::Name(Slot::Value(JsString::from(
        if layer.picture {
            "background image"
        } else {
            "background"
        },
    )))];
    if let Some(area) = layer.area.as_ref() {
        fields.extend([
            NodeField::X(Slot::Value(area.x)),
            NodeField::Y(Slot::Value(area.y)),
            NodeField::Width(Slot::Value(area.width)),
            NodeField::Height(Slot::Value(area.height)),
        ]);
    } else {
        fields.extend([
            NodeField::X(Slot::Value(0.0)),
            NodeField::Y(Slot::Value(0.0)),
            NodeField::Width(Slot::Value(number(&parent.width))),
            NodeField::Height(Slot::Value(number(&parent.height))),
            NodeField::Cornerradius(Slot::Value(number(&parent.corner_radius))),
            NodeField::Topleftradius(Slot::Value(number(&parent.top_left_radius))),
            NodeField::Toprightradius(Slot::Value(number(&parent.top_right_radius))),
            NodeField::Bottomrightradius(Slot::Value(number(&parent.bottom_right_radius))),
            NodeField::Bottomleftradius(Slot::Value(number(&parent.bottom_left_radius))),
            NodeField::Independentcorners(Slot::Value(
                parent.independent_corners.value().copied().unwrap_or(false),
            )),
        ]);
    }
    fields.push(NodeField::Fills(Slot::Value(vec![layer.fill.clone()])));
    fields.push(NodeField::Layoutpositioning(Slot::Value(
        if parent.layout_mode.value() == Some(&LayoutMode::None) {
            SceneNodeLayoutPositioning::Auto
        } else {
            SceneNodeLayoutPositioning::Absolute
        },
    )));
    let id = g.create_node(
        "RECTANGLE",
        &parent.id.value().cloned().unwrap_or_default(),
        &NodePatch(fields),
    )?;
    let parent_id = parent.id.value().cloned().unwrap_or_default();
    let children = g.get_children(&parent_id).len();
    g.insert_child_at(&id, &parent_id, children as f64)?;
    Ok(())
}

fn aspect_ratio_from_css(value: Option<String>) -> Option<f64> {
    let value = value?;
    if value.is_empty() || value == "auto" {
        return None;
    }
    let parts: Vec<f64> = value
        .split('/')
        .filter_map(|part| part.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
        .collect();
    match parts.as_slice() {
        [single] if *single > 0.0 => Some(*single),
        [first, second] if *first > 0.0 && *second > 0.0 => Some(first / second),
        _ => None,
    }
}

fn set_node_box(g: &mut Graph, id: &JsString, style: &StyleMap) -> Result<(), String> {
    let width = first_css_number(style, &["width"]);
    let height = first_css_number(style, &["height"]);
    let min_width = first_css_number(style, &["min-width"]);
    let max_width = first_css_number(style, &["max-width"]);
    let min_height = first_css_number(style, &["min-height"]);
    let max_height = first_css_number(style, &["max-height"]);
    let aspect_ratio = aspect_ratio_from_css(pick(style, "aspect-ratio"));
    let mut fields = Vec::new();
    if let Some(width) = width {
        fields.push(NodeField::Width(Slot::Value(width)));
    }
    if let Some(height) = height {
        fields.push(NodeField::Height(Slot::Value(height)));
    }
    if height.is_none()
        && let (Some(width), Some(ratio)) = (width, aspect_ratio)
    {
        fields.push(NodeField::Height(Slot::Value(width / ratio)));
    }
    if width.is_none()
        && let (Some(height), Some(ratio)) = (height, aspect_ratio)
    {
        fields.push(NodeField::Width(Slot::Value(height * ratio)));
    }
    if let Some(value) = min_width {
        fields.push(NodeField::Minwidth(Slot::Value(Some(value))));
    }
    if let Some(value) = max_width {
        fields.push(NodeField::Maxwidth(Slot::Value(Some(value))));
    }
    if let Some(value) = min_height {
        fields.push(NodeField::Minheight(Slot::Value(Some(value))));
    }
    if let Some(value) = max_height {
        fields.push(NodeField::Maxheight(Slot::Value(Some(value))));
    }
    set(g, id, fields)
}

fn first_stroke_color(style: &StyleMap) -> Option<String> {
    pick(style, "border-color")
        .or_else(|| pick(style, "border-top-color"))
        .or_else(|| pick(style, "border-right-color"))
        .or_else(|| pick(style, "border-bottom-color"))
        .or_else(|| pick(style, "border-left-color"))
}

fn stroke_weight_from_style(style: &StyleMap) -> Option<f64> {
    if let Some(width) = first_css_number(style, &["border-width"]) {
        return Some(width);
    }
    let side_weights: Vec<f64> = ["top", "right", "bottom", "left"]
        .into_iter()
        .filter_map(|side| first_css_number(style, &[&format!("border-{side}-width")]))
        .collect();
    side_weights.iter().copied().reduce(f64::max)
}

fn border_style_from_css(style: &StyleMap) -> Option<String> {
    pick(style, "border-style")
        .or_else(|| pick(style, "border-top-style"))
        .or_else(|| pick(style, "border-right-style"))
        .or_else(|| pick(style, "border-bottom-style"))
        .or_else(|| pick(style, "border-left-style"))
}

fn dash_pattern_from_css(style: &StyleMap, stroke_weight: f64) -> Vec<f64> {
    match border_style_from_css(style).as_deref() {
        Some("dashed") => vec![stroke_weight * 3.0, stroke_weight * 2.0],
        Some("dotted") => vec![stroke_weight, stroke_weight],
        _ => Vec::new(),
    }
}

fn set_border_weights(
    g: &mut Graph,
    id: &JsString,
    style: &StyleMap,
    stroke: &scene_graph::types::Stroke,
) -> Result<(), String> {
    let top = first_css_number(style, &["border-top-width"]).unwrap_or(stroke.weight);
    let right = first_css_number(style, &["border-right-width"]).unwrap_or(stroke.weight);
    let bottom = first_css_number(style, &["border-bottom-width"]).unwrap_or(stroke.weight);
    let left = first_css_number(style, &["border-left-width"]).unwrap_or(stroke.weight);
    set(
        g,
        id,
        vec![
            NodeField::Bordertopweight(Slot::Value(top)),
            NodeField::Borderrightweight(Slot::Value(right)),
            NodeField::Borderbottomweight(Slot::Value(bottom)),
            NodeField::Borderleftweight(Slot::Value(left)),
            NodeField::Independentstrokeweights(Slot::Value(
                [top, right, bottom, left]
                    .iter()
                    .any(|weight| *weight != stroke.weight),
            )),
        ],
    )
}

fn apply_corner_radii(g: &mut Graph, id: &JsString, style: &StyleMap) -> Result<(), String> {
    let corner_radius = first_css_number(style, &["border-radius"]);
    let top_left = first_css_number(style, &["border-top-left-radius"]);
    let top_right = first_css_number(style, &["border-top-right-radius"]);
    let bottom_right = first_css_number(style, &["border-bottom-right-radius"]);
    let bottom_left = first_css_number(style, &["border-bottom-left-radius"]);
    let mut fields = Vec::new();
    if let Some(radius) = corner_radius {
        fields.push(NodeField::Cornerradius(Slot::Value(radius)));
    }
    if top_left.is_none() && top_right.is_none() && bottom_right.is_none() && bottom_left.is_none()
    {
        return set(g, id, fields);
    }
    let fallback = corner_radius.unwrap_or(0.0);
    let top_left = top_left.unwrap_or(fallback);
    let top_right = top_right.unwrap_or(fallback);
    let bottom_right = bottom_right.unwrap_or(fallback);
    let bottom_left = bottom_left.unwrap_or(fallback);
    fields.extend([
        NodeField::Topleftradius(Slot::Value(top_left)),
        NodeField::Toprightradius(Slot::Value(top_right)),
        NodeField::Bottomrightradius(Slot::Value(bottom_right)),
        NodeField::Bottomleftradius(Slot::Value(bottom_left)),
        NodeField::Independentcorners(Slot::Value(
            [top_left, top_right, bottom_right, bottom_left]
                .iter()
                .any(|radius| *radius != fallback),
        )),
    ]);
    set(g, id, fields)
}

fn apply_auto_layout_gap(g: &mut Graph, id: &JsString, style: &StyleMap) -> Result<(), String> {
    let gap = first_css_number(style, &["gap"]);
    let row_gap = first_css_number(style, &["row-gap"]);
    let column_gap = first_css_number(style, &["column-gap"]);
    let node = node(g, id)?;
    let mode = node
        .layout_mode
        .value()
        .copied()
        .unwrap_or(LayoutMode::None);
    if mode == LayoutMode::Grid {
        return set(
            g,
            id,
            vec![
                NodeField::Gridcolumngap(Slot::Value(column_gap.or(gap).unwrap_or(0.0))),
                NodeField::Gridrowgap(Slot::Value(row_gap.or(gap).unwrap_or(0.0))),
            ],
        );
    }
    let horizontal = mode == LayoutMode::Horizontal;
    let wrapped = node.layout_wrap.value() == Some(&LayoutWrap::Wrap);
    set(
        g,
        id,
        vec![
            NodeField::Itemspacing(Slot::Value(
                (if horizontal { column_gap } else { row_gap })
                    .or(gap)
                    .unwrap_or(0.0),
            )),
            NodeField::Counteraxisspacing(Slot::Value(
                (if horizontal { row_gap } else { column_gap })
                    .or(if wrapped { gap } else { None })
                    .unwrap_or(0.0),
            )),
        ],
    )
}

fn apply_positioning(g: &mut Graph, id: &JsString, style: &StyleMap) -> Result<(), String> {
    let mut fields = Vec::new();
    if matches!(
        pick(style, "position").as_deref(),
        Some("absolute" | "fixed")
    ) {
        fields.push(NodeField::Layoutpositioning(Slot::Value(
            SceneNodeLayoutPositioning::Absolute,
        )));
    }
    if let Some(left) = first_css_number(style, &["left"]) {
        fields.push(NodeField::X(Slot::Value(left)));
    }
    if let Some(top) = first_css_number(style, &["top"]) {
        fields.push(NodeField::Y(Slot::Value(top)));
    }
    set(g, id, fields)
}

/// What CSS adds outside an explicit size: padding and borders, unless `box-sizing: border-box`.
fn content_box_extras(style: &StyleMap) -> Size {
    if pick(style, "box-sizing").is_some_and(|value| value.trim() == "border-box") {
        return Size {
            width: 0.0,
            height: 0.0,
        };
    }
    let border_style = border_style_from_css(style);
    let bordered = border_style
        .as_deref()
        .is_some_and(|style| style != "none" && style != "hidden");
    let side = |name: &str, axis: &str| {
        first_css_number(
            style,
            &[
                &format!("padding-{name}"),
                &format!("padding-{axis}"),
                "padding",
            ],
        )
        .unwrap_or(0.0)
            + if bordered {
                first_css_number(style, &[&format!("border-{name}-width"), "border-width"])
                    .unwrap_or(0.0)
            } else {
                0.0
            }
    };
    Size {
        width: side("left", "inline") + side("right", "inline"),
        height: side("top", "block") + side("bottom", "block"),
    }
}

fn apply_box_sizing(g: &mut Graph, id: &JsString, style: &StyleMap) -> Result<(), String> {
    let extras = content_box_extras(style);
    let node = node(g, id)?;
    let width = first_css_number(style, &["width"]);
    let height = first_css_number(style, &["height"]);
    let ratio = aspect_ratio_from_css(pick(style, "aspect-ratio")).is_some();
    let mut fields = Vec::new();
    if extras.width > 0.0 {
        if width.is_some() || (ratio && height.is_some()) {
            fields.push(NodeField::Width(Slot::Value(
                number(&node.width) + extras.width,
            )));
        }
        if let Some(value) = optional_number(&node.min_width) {
            fields.push(NodeField::Minwidth(Slot::Value(Some(value + extras.width))));
        }
        if let Some(value) = optional_number(&node.max_width) {
            fields.push(NodeField::Maxwidth(Slot::Value(Some(value + extras.width))));
        }
    }
    if extras.height > 0.0 {
        if height.is_some() || (ratio && width.is_some()) {
            fields.push(NodeField::Height(Slot::Value(
                number(&node.height) + extras.height,
            )));
        }
        if let Some(value) = optional_number(&node.min_height) {
            fields.push(NodeField::Minheight(Slot::Value(Some(
                value + extras.height,
            ))));
        }
        if let Some(value) = optional_number(&node.max_height) {
            fields.push(NodeField::Maxheight(Slot::Value(Some(
                value + extras.height,
            ))));
        }
    }
    set(g, id, fields)
}

fn apply_padding(g: &mut Graph, id: &JsString, style: &StyleMap) -> Result<(), String> {
    set(
        g,
        id,
        vec![
            NodeField::Paddingtop(Slot::Value(
                first_css_number(style, &["padding-top", "padding-block", "padding"])
                    .unwrap_or(0.0),
            )),
            NodeField::Paddingright(Slot::Value(
                first_css_number(style, &["padding-right", "padding-inline", "padding"])
                    .unwrap_or(0.0),
            )),
            NodeField::Paddingbottom(Slot::Value(
                first_css_number(style, &["padding-bottom", "padding-block", "padding"])
                    .unwrap_or(0.0),
            )),
            NodeField::Paddingleft(Slot::Value(
                first_css_number(style, &["padding-left", "padding-inline", "padding"])
                    .unwrap_or(0.0),
            )),
        ],
    )
}

fn image_scale_mode_from_object_fit(
    value: Option<String>,
) -> Option<scene_graph::types::ImageScaleMode> {
    match value.as_deref() {
        Some("contain" | "scale-down") => Some(scene_graph::types::ImageScaleMode::Fit),
        Some("cover") => Some(scene_graph::types::ImageScaleMode::Fill),
        _ => None,
    }
}

/// `bytesFromDataURL` of `import/scene-graph.ts`: a comma, `;base64` and a valid body.
fn bytes_from_data_url(value: Option<&str>) -> Option<Vec<u8>> {
    let value = value?;
    let value = value.strip_prefix("data:")?;
    let (metadata, body) = value.split_once(',')?;
    if !metadata.ends_with(";base64") || !base64::valid(body) {
        return None;
    }
    base64::to_bytes(body).ok()
}

fn apply_image_fill(
    g: &mut Graph,
    id: &JsString,
    element: &DesignElement,
    style: &StyleMap,
) -> Result<(), String> {
    if element.tag_name != "img" {
        return Ok(());
    }
    let kept = element.attrs.get("data-image-source-b64").cloned();
    let source = element
        .attrs
        .get("src")
        .filter(|src| !src.is_empty())
        .cloned()
        .or_else(|| {
            kept.filter(|kept| base64::valid(kept))
                .map(|kept| base64::decode_text(&kept))
        });
    let Some(source) = source else {
        return Ok(());
    };
    let Some(bytes) = bytes_from_data_url(Some(&source)) else {
        let node = node(g, id)?;
        let mut plugin_data = node.plugin_data.value().cloned().unwrap_or_default();
        plugin_data.push(PluginDataEntry {
            key: JsString::from(IMAGE_SOURCE_URL_KEY),
            plugin_id: JsString::from(DOM_CSS_PLUGIN_ID),
            value: JsString::from(source.as_str()),
        });
        return set(g, id, vec![NodeField::Plugindata(Slot::Value(plugin_data))]);
    };
    let image_hash = sg_images::compute_image_hash(&bytes);
    g.images.insert(JsString::from(image_hash.as_str()), bytes);
    let scale_mode = image_scale_mode_from_object_fit(pick(style, "object-fit"))
        .unwrap_or(scene_graph::types::ImageScaleMode::Fill);
    let fill = crate::style::image_fill(&image_hash, scale_mode, None, TRANSPARENT, 1.0);
    set(g, id, vec![NodeField::Fills(Slot::Value(vec![fill]))])
}

fn apply_element_style(
    g: &mut Graph,
    id: &JsString,
    element: &DesignElement,
    style: &StyleMap,
) -> Result<(), String> {
    set_node_box(g, id, style)?;
    apply_box_sizing(g, id, style)?;
    apply_positioning(g, id, style)?;
    apply_padding(g, id, style)?;
    apply_grid_placement(g, id, &to_js(style))?;

    let size = {
        let node = node(g, id)?;
        Size {
            width: number(&node.width),
            height: number(&node.height),
        }
    };
    let background = background_paint(g, style, size)?;
    if !background.fills.is_empty() {
        set(g, id, vec![NodeField::Fills(Slot::Value(background.fills))])?;
    }
    if !background.layers.is_empty() {
        let parent = node(g, id)?.clone();
        for layer in &background.layers {
            add_background_layer(g, &parent, layer)?;
        }
    }
    apply_image_fill(g, id, element, style)?;

    let strokes = color_to_stroke(
        first_stroke_color(style),
        stroke_weight_from_style(style).map(|weight| format!("{weight}")),
    )?;
    if let Some(mut stroke) = strokes.first().cloned() {
        let dash_pattern = dash_pattern_from_css(style, stroke.weight);
        if !dash_pattern.is_empty() {
            stroke.dash_pattern = Field::Value(dash_pattern.clone());
        }
        let mut strokes = strokes;
        strokes[0] = stroke.clone();
        let mut fields = Vec::new();
        if !dash_pattern.is_empty() {
            fields.push(NodeField::Dashpattern(Slot::Value(dash_pattern)));
        }
        fields.push(NodeField::Strokes(Slot::Value(strokes)));
        set(g, id, fields)?;
        set_border_weights(g, id, style, &stroke)?;
        set(
            g,
            id,
            vec![NodeField::Strokesincludedinlayout(Slot::Value(true))],
        )?;
    }

    let mut effects = css_shadows(pick(style, "box-shadow"))?;
    if !effects.is_empty() {
        normalize_effects(&mut effects);
        set(g, id, vec![NodeField::Effects(Slot::Value(effects))])?;
    }

    if let Some(opacity) = sg_css::parse_css_number(pick(style, "opacity"))? {
        set(g, id, vec![NodeField::Opacity(Slot::Value(opacity))])?;
    }

    apply_corner_radii(g, id, style)?;

    if matches!(pick(style, "overflow").as_deref(), Some("hidden" | "clip")) {
        set(g, id, vec![NodeField::Clipscontent(Slot::Value(true))])?;
    }

    let align_self = sg_css::parse_css_align_self(pick(style, "align-self"))?
        .and_then(|value| LayoutAlignSelf::from_units(&js_value::units(&value)))
        .unwrap_or(LayoutAlignSelf::Auto);
    if align_self != LayoutAlignSelf::Auto {
        set(
            g,
            id,
            vec![NodeField::Layoutalignself(Slot::Value(align_self))],
        )?;
    }
    Ok(())
}

fn apply_text_style(g: &mut Graph, id: &JsString, style: &StyleMap) -> Result<(), String> {
    set_node_box(g, id, style)?;
    apply_positioning(g, id, style)?;
    let base = CharacterStyle::of(node(g, id)?);
    let character = character_style_from_css(style, &base)?;
    set(g, id, character.fields())?;

    if let Some(opacity) = sg_css::parse_css_number(pick(style, "opacity"))? {
        set(g, id, vec![NodeField::Opacity(Slot::Value(opacity))])?;
    }
    let mut effects = css_shadows(pick(style, "text-shadow"))?;
    if !effects.is_empty() {
        normalize_effects(&mut effects);
        set(g, id, vec![NodeField::Effects(Slot::Value(effects))])?;
    }
    if let Some(align) = pick(style, "text-align") {
        let upper = align.to_uppercase();
        if let Some(value) = SceneNodeTextAlignHorizontal::from_units(&js_value::units(&upper))
            && matches!(
                value,
                SceneNodeTextAlignHorizontal::Center
                    | SceneNodeTextAlignHorizontal::Right
                    | SceneNodeTextAlignHorizontal::Justified
            )
        {
            set(
                g,
                id,
                vec![NodeField::Textalignhorizontal(Slot::Value(value))],
            )?;
        }
    }
    if pick(style, "white-space").as_deref() == Some("nowrap") {
        set(g, id, vec![NodeField::Maxlines(Slot::Value(Some(1.0)))])?;
    }
    Ok(())
}

fn text_layer_name(text: &str) -> String {
    let lines: Vec<&str> = text
        .split(['\r', '\n'])
        .map(js_trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.is_empty() {
        "Text".to_owned()
    } else {
        lines.join(" ")
    }
}

fn create_text_node(
    g: &mut Graph,
    parent: &JsString,
    text: &str,
    style: &StyleMap,
    display: &str,
    parent_flow: ParentFlow,
) -> Result<JsString, String> {
    let id = g.create_node(
        "TEXT",
        parent,
        &NodePatch(vec![
            NodeField::Name(Slot::Value(JsString::from(text_layer_name(text).as_str()))),
            NodeField::Text(Slot::Value(JsString::from(text))),
        ]),
    )?;
    apply_text_style(g, &id, style)?;
    apply_flow_sizing(g, &id, &to_js(style), display, parent_flow)?;
    Ok(id)
}

#[expect(
    clippy::too_many_arguments,
    reason = "the TS function takes the same eight pieces"
)]
fn create_rich_text_node(
    g: &mut Graph,
    parent: &JsString,
    element: &DesignElement,
    style: &StyleMap,
    display: &str,
    parent_flow: ParentFlow,
    is_plain: &dyn Fn(&DesignElement) -> bool,
    is_inline: &dyn Fn(&DesignElement) -> bool,
) -> Result<JsString, String> {
    let id = g.create_node(
        "TEXT",
        parent,
        &NodePatch(vec![NodeField::Name(Slot::Value(JsString::from("Text")))]),
    )?;
    apply_text_style(g, &id, style)?;
    let blocks = holds_text_blocks(element, is_plain, is_inline);
    let base = CharacterStyle::of(node(g, &id)?);
    let rich = if blocks {
        block_rich_text(element, style, base)?
    } else {
        inline_rich_text(element, style, base)?
    };
    set(
        g,
        &id,
        vec![
            NodeField::Text(Slot::Value(JsString::from(rich.text.as_str()))),
            NodeField::Name(Slot::Value(JsString::from(
                text_layer_name(&rich.text).as_str(),
            ))),
            NodeField::Styleruns(Slot::Value(rich.style_runs.clone())),
        ],
    )?;
    if blocks {
        apply_paragraphs(
            g,
            &id,
            Rich {
                paragraphs: rich.text_paragraphs.clone(),
                space_after: rich.space_after.clone(),
                indents: rich.indents.clone(),
                hanging_list: rich.hanging_list,
            },
        )?;
    }
    apply_flow_sizing(g, &id, &to_js(style), display, parent_flow)?;
    Ok(id)
}

const BOX_PROPERTIES: [&str; 20] = [
    "aspect-ratio",
    "background-color",
    "border-radius",
    "box-shadow",
    "display",
    "height",
    "width",
    "min-width",
    "max-width",
    "min-height",
    "max-height",
    "object-fit",
    "overflow",
    "position",
    "top",
    "right",
    "bottom",
    "left",
    "flex-wrap",
    "align-self",
];

const PADDING_PROPERTIES: [&str; 7] = [
    "padding",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "padding-block",
    "padding-inline",
];

/// Whether every length of a value is zero.
fn is_zero_length(value: &str) -> bool {
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.is_empty() {
        return false;
    }
    parts.iter().all(|part| {
        sg_css::parse_css_number(Some((*part).to_owned()))
            .ok()
            .flatten()
            == Some(0.0)
    })
}

fn draws_border(style: &StyleMap) -> bool {
    ["top", "right", "bottom", "left"].iter().any(|side| {
        let border_style =
            pick(style, &format!("border-{side}-style")).or_else(|| pick(style, "border-style"));
        if border_style
            .as_deref()
            .is_none_or(|style| style == "none" || style == "hidden")
        {
            return false;
        }
        match pick(style, &format!("border-{side}-width")).or_else(|| pick(style, "border-width")) {
            Some(width) => !is_zero_length(&width),
            None => true,
        }
    })
}

fn has_box_style(style: &StyleMap) -> bool {
    if BOX_PROPERTIES
        .iter()
        .any(|property| style.contains_key(*property))
    {
        return true;
    }
    if PADDING_PROPERTIES.iter().any(|property| {
        style
            .get(*property)
            .is_some_and(|value| !is_zero_length(value))
    }) {
        return true;
    }
    draws_border(style)
}

fn has_content(element: &DesignElement) -> bool {
    element.children.iter().any(|child| match child {
        DesignNode::Text(text) => !js_trim(text).is_empty(),
        DesignNode::Element(_) => true,
    })
}

fn is_in_line(node: &DesignNode) -> bool {
    match node {
        DesignNode::Text(_) => true,
        DesignNode::Element(element) => {
            if element.tag_name == "br" {
                return true;
            }
            let style = merged(element);
            let display = element_display(element, &style);
            let position = pick(&style, "position");
            display.starts_with("inline")
                || display == "none"
                || matches!(position.as_deref(), Some("absolute" | "fixed"))
        }
    }
}

fn holds_inline_boxes(element: &DesignElement) -> bool {
    element
        .children
        .iter()
        .any(|child| matches!(child, DesignNode::Element(_)))
        && element.children.iter().all(is_in_line)
}

fn holds_rich_text(
    element: &DesignElement,
    is_plain: &dyn Fn(&DesignElement) -> bool,
    is_inline: &dyn Fn(&DesignElement) -> bool,
) -> bool {
    if !element
        .children
        .iter()
        .any(|child| matches!(child, DesignNode::Element(_)))
    {
        return false;
    }
    if holds_text_blocks(element, is_plain, is_inline) {
        return true;
    }
    is_inline_content(element, is_inline)
}

const INLINE_TAGS: [&str; 18] = [
    "a", "abbr", "b", "code", "del", "em", "i", "ins", "kbd", "label", "mark", "s", "small",
    "span", "strong", "sub", "sup", "u",
];
const INLINE_BLOCK_TAGS: [&str; 5] = ["button", "img", "input", "select", "textarea"];
const CENTERED_TAGS: [&str; 1] = ["button"];

/// The element's `display`, or the one browsers give its tag by default.
fn element_display(element: &DesignElement, style: &StyleMap) -> String {
    if let Some(display) = pick(style, "display") {
        let display = display.trim().to_lowercase();
        if !display.is_empty() {
            return display;
        }
    }
    let tag = element.tag_name.as_str();
    if INLINE_TAGS.contains(&tag) {
        return "inline".to_owned();
    }
    if INLINE_BLOCK_TAGS.contains(&tag) {
        return "inline-block".to_owned();
    }
    "block".to_owned()
}

fn flow_of(display: &str) -> Flow {
    match display {
        "flex" | "inline-flex" => Flow::Flex,
        "grid" | "inline-grid" => Flow::Grid,
        "inline" => Flow::Inline,
        _ => Flow::Block,
    }
}

/// The style a run of text directly inside an element takes from it.
const TEXT_PROPERTIES: [&str; 12] = [
    "color",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "letter-spacing",
    "line-height",
    "text-align",
    "text-decoration-line",
    "text-shadow",
    "text-transform",
    "white-space",
];

fn inherited_text_style(element: &DesignElement, style: &StyleMap) -> StyleMap {
    let mut inherited = StyleMap::new();
    for property in TEXT_PROPERTIES {
        if let Some(value) = pick(style, property) {
            inherited.insert(property.to_owned(), value);
        }
    }
    if !inherited.contains_key("text-align") && CENTERED_TAGS.contains(&element.tag_name.as_str()) {
        inherited.insert("text-align".to_owned(), "center".to_owned());
    }
    inherited
}

fn container_flow(
    element: &DesignElement,
    display: &str,
    is_plain: &dyn Fn(&DesignElement) -> bool,
    is_inline: &dyn Fn(&DesignElement) -> bool,
) -> (Option<Flow>, bool, bool) {
    let flow_kind = flow_of(display);
    let own = if has_content(element) || matches!(flow_kind, Flow::Flex | Flow::Grid) {
        Some(flow_kind)
    } else {
        None
    };
    let rich_text = !matches!(own, Some(Flow::Flex | Flow::Grid))
        && holds_rich_text(element, is_plain, is_inline);
    let lines = own == Some(Flow::Block) && !rich_text && holds_inline_boxes(element);
    let flow = if lines { Some(Flow::Inline) } else { own };
    (flow, rich_text, lines)
}

fn flex_order(node: &DesignNode) -> f64 {
    match node {
        DesignNode::Text(_) => 0.0,
        DesignNode::Element(element) => sg_css::parse_css_number(pick(&merged(element), "order"))
            .ok()
            .flatten()
            .unwrap_or(0.0),
    }
}

fn paint_children(
    g: &mut Graph,
    id: &JsString,
    element: &DesignElement,
    style: &StyleMap,
    flow: ParentFlow,
    is_plain: &dyn Fn(&DesignElement) -> bool,
    is_inline: &dyn Fn(&DesignElement) -> bool,
) -> Result<(), String> {
    let children: Vec<&DesignNode> = if matches!(
        flow,
        ParentFlow::Of(Flow::Flex) | ParentFlow::Of(Flow::Grid)
    ) {
        let mut children: Vec<&DesignNode> = element.children.iter().collect();
        children.sort_by(|a, b| {
            flex_order(a)
                .partial_cmp(&flex_order(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        children
    } else {
        element.children.iter().collect()
    };
    let inherited = inherited_text_style(element, style);
    let mut painted: Vec<Painted> = Vec::new();
    for child in children {
        let layer = create_design_node(g, id, child, flow, &inherited, is_plain, is_inline)?;
        if let Some(layer) = layer {
            let child_style = match child {
                DesignNode::Element(element) => merged(element),
                DesignNode::Text(_) => StyleMap::new(),
            };
            painted.push(Painted {
                id: layer,
                style: to_js(&child_style),
            });
        }
    }
    apply_stacking(g, id, &to_js(style), &painted)
}

fn create_element_node(
    g: &mut Graph,
    parent: &JsString,
    element: &DesignElement,
    parent_flow: ParentFlow,
    is_plain: &dyn Fn(&DesignElement) -> bool,
    is_inline: &dyn Fn(&DesignElement) -> bool,
) -> Result<Option<JsString>, String> {
    let style = merged(element);
    let display = element_display(element, &style);
    if display == "none" || element.tag_name == "br" {
        return Ok(None);
    }
    if is_text_like_element(element)
        && !has_box_style(&style)
        && element
            .children
            .iter()
            .all(|child| matches!(child, DesignNode::Text(_)))
    {
        let text = text_content(&DesignNode::Element(Box::new(element.clone())));
        let id = create_text_node(g, parent, &text, &style, &display, parent_flow)?;
        if let Some(link) = element_link(element) {
            let node = node(g, &id)?;
            let length = node.text.value().map_or(0.0, |text| text.0.len() as f64);
            if length > 0.0 {
                set(
                    g,
                    &id,
                    vec![NodeField::Styleruns(Slot::Value(vec![StyleRun {
                        start: 0.0,
                        length,
                        style: scene_graph::types::CharacterStyleOverride {
                            hyperlink: scene_graph::types::Field::Value(Some(link)),
                            ..Default::default()
                        },
                    }]))],
                )?;
            }
        }
        return Ok(Some(id));
    }
    if !has_box_style(&style) && holds_rich_text(element, is_plain, is_inline) {
        let id = create_rich_text_node(
            g,
            parent,
            element,
            &style,
            &display,
            parent_flow,
            is_plain,
            is_inline,
        )?;
        return Ok(Some(id));
    }
    // A box's name comes from its attributes, which a document may leave out.
    if element.attrs.contains_key("\u{0}missing-attrs") {
        return Err(
            "TypeError: Cannot read properties of undefined (reading 'data-name')".to_owned(),
        );
    }
    let name = ["data-name", "id", "class"]
        .iter()
        .filter_map(|key| element.attrs.get(*key))
        .find(|value| !value.is_empty())
        .cloned()
        .unwrap_or_else(|| element.tag_name.clone());
    let id = g.create_node(
        "FRAME",
        parent,
        &NodePatch(vec![
            NodeField::Name(Slot::Value(JsString::from(name.as_str()))),
            NodeField::Clipscontent(Slot::Value(false)),
        ]),
    )?;
    apply_element_style(g, &id, element, &style)?;
    let (flow, rich_text, lines) = container_flow(element, &display, is_plain, is_inline);
    if let Some(flow) = flow {
        apply_container_layout(g, &id, &element.tag_name, &to_js(&style), flow)?;
        if matches!(flow, Flow::Flex | Flow::Grid) {
            apply_auto_layout_gap(g, &id, &style)?;
        }
        if lines {
            set(
                g,
                &id,
                vec![NodeField::Layoutwrap(Slot::Value(LayoutWrap::Wrap))],
            )?;
        }
    }
    apply_flow_sizing(g, &id, &to_js(&style), &display, parent_flow)?;

    if rich_text {
        let text_style = inherited_text_style(element, &style);
        let text_display = if flow == Some(Flow::Inline) {
            "inline"
        } else {
            "block"
        };
        create_rich_text_node(
            g,
            &id,
            element,
            &text_style,
            text_display,
            flow.map_or(ParentFlow::None, ParentFlow::Of),
            is_plain,
            is_inline,
        )?;
        return Ok(Some(id));
    }
    paint_children(
        g,
        &id,
        element,
        &style,
        flow.map_or(ParentFlow::None, ParentFlow::Of),
        is_plain,
        is_inline,
    )?;
    if flow == Some(Flow::Flex) {
        apply_wrapped_align_content(g, &id, &to_js(&style))?;
    }
    Ok(Some(id))
}

/// A text field with the text a browser draws in it, its value or else its placeholder.
fn with_field_text(element: &DesignElement) -> Cow<'_, DesignElement> {
    if element.tag_name != "input" || !element.children.is_empty() {
        return Cow::Borrowed(element);
    }
    let kind = element
        .attrs
        .get("type")
        .map_or_else(String::new, |kind| kind.trim().to_lowercase());
    const TEXT_INPUT_TYPES: [&str; 8] = [
        "", "text", "email", "search", "url", "tel", "number", "password",
    ];
    if !TEXT_INPUT_TYPES.contains(&kind.as_str()) {
        return Cow::Borrowed(element);
    }
    let value = element
        .attrs
        .get("value")
        .filter(|value| !value.is_empty())
        .or_else(|| {
            element
                .attrs
                .get("placeholder")
                .filter(|value| !value.is_empty())
        });
    let Some(value) = value else {
        return Cow::Borrowed(element);
    };
    let text = if kind == "password" && element.attrs.get("value").is_some_and(|v| !v.is_empty()) {
        "•".repeat(value.chars().count())
    } else {
        value.clone()
    };
    let mut next = element.clone();
    next.children = vec![DesignNode::Text(text)];
    Cow::Owned(next)
}

fn create_design_node(
    g: &mut Graph,
    parent: &JsString,
    node: &DesignNode,
    parent_flow: ParentFlow,
    inherited_style: &StyleMap,
    is_plain: &dyn Fn(&DesignElement) -> bool,
    is_inline: &dyn Fn(&DesignElement) -> bool,
) -> Result<Option<JsString>, String> {
    match node {
        DesignNode::Text(text) => {
            if js_trim(text).is_empty() {
                return Ok(None);
            }
            let display = if parent_flow == ParentFlow::Of(Flow::Inline) {
                "inline"
            } else {
                "block"
            };
            create_text_node(g, parent, text, inherited_style, display, parent_flow).map(Some)
        }
        DesignNode::Element(element) => create_element_node(
            g,
            parent,
            &with_field_text(element),
            parent_flow,
            is_plain,
            is_inline,
        ),
    }
}

fn fit_page_to_children(g: &mut Graph, page: &JsString) -> Result<(), String> {
    let children = g.get_children(page);
    if children.is_empty() {
        return Ok(());
    }
    let mut width = f64::NEG_INFINITY;
    let mut height = f64::NEG_INFINITY;
    for child in &children {
        let Some(node) = g.node(child) else {
            continue;
        };
        width = width.max(number(&node.x) + number(&node.width));
        height = height.max(number(&node.y) + number(&node.height));
    }
    set(
        g,
        page,
        vec![
            NodeField::Width(Slot::Value(width)),
            NodeField::Height(Slot::Value(height)),
        ],
    )
}

/// `designDocumentToSceneGraph(document, options)`: a new graph holding the document's layers.
pub fn design_document_to_scene_graph(
    document: &DesignDocument,
    options: &Options,
    ids: IdGen,
) -> Result<Graph, String> {
    let resolve = |stack: &str| {
        resolve_font_family_stack(Some(stack), options.available_families.as_ref())
            .ok()
            .flatten()
    };
    let resolved: DesignDocument = DesignDocument {
        children: document
            .children
            .iter()
            .map(|child| with_resolved_font_families(child, &|stack| resolve(stack)))
            .collect::<Result<Vec<_>, _>>()?,
    };
    let mut g = Graph::new(ids)?;
    let page = match g.get_pages(false).into_iter().next() {
        Some(page) => page,
        None => g.add_page(&JsString::from("DesignDOM"))?,
    };
    let name = options
        .page_name
        .clone()
        .unwrap_or_else(|| "DesignDOM".to_owned());
    set(
        &mut g,
        &page,
        vec![NodeField::Name(Slot::Value(JsString::from(name.as_str())))],
    )?;

    let is_plain = |element: &DesignElement| !has_box_style(&merged(element));
    let is_inline = |element: &DesignElement| {
        let style = merged(element);
        element_display(element, &style) == "inline" && !has_box_style(&style)
    };
    for child in &resolved.children {
        create_design_node(
            &mut g,
            &page,
            child,
            ParentFlow::None,
            &StyleMap::new(),
            &is_plain,
            &is_inline,
        )?;
    }
    fit_page_to_children(&mut g, &page)?;
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::text_layer_name;

    #[test]
    fn text_layer_name_trims_bom_and_keeps_nel() {
        assert_eq!(text_layer_name("\u{feff}bom"), "bom");
        assert_eq!(text_layer_name("\u{feff}"), "Text");
        assert_eq!(
            text_layer_name("\u{0085}nel\u{0085}"),
            "\u{0085}nel\u{0085}"
        );
    }
}
