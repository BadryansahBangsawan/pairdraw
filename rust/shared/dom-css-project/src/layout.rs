//! `styleFromSceneNode` and the layout helpers around it (`export/projection.ts`, `css.ts`,
//! `position.ts`, `grid.ts`): the CSS a layout-and-paint layer projects to.

use dom_css_graph::border::border_widths;
use dom_css_graph::grid::{add_grid_container, add_grid_placement};
use dom_css_graph::num;
use dom_css_graph::position::{add_positioning, constraint_sizes, placement};
use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::layout::layout_sizing_in_parent;
use scene_graph::types::{
    AxisSizingMode, BlendMode, LayoutAlign, LayoutAlignSelf, LayoutCounterAlign, LayoutDirection,
    LayoutMode, LayoutWrap, NodeType, SceneNode, SceneNodeStrokeAlign, Stroke, TextAutoResize,
};

use crate::css::{
    css_color, effects_to_css, fill_to_css, gradient_fills_to_css, plain_px as px,
    stroke_color_to_css,
};

pub type Style = IndexMap<String, String>;

fn number(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

fn set(style: &mut Style, key: &str, value: impl Into<String>) {
    style.insert(key.to_owned(), value.into());
}

fn has(style: &Style, key: &str) -> bool {
    style.contains_key(key)
}

fn to_js(style: &Style) -> JsObject {
    let mut object = JsObject::new();
    for (key, value) in style {
        object.insert(key.as_str(), JsValue::string(value));
    }
    object
}

fn from_js(object: &JsObject) -> Style {
    let mut style = Style::new();
    for (key, value) in object.iter() {
        let JsValue::String(text) = value else {
            continue;
        };
        style.insert(
            String::from_utf16_lossy(key),
            String::from_utf16_lossy(text),
        );
    }
    style
}

fn justify_content_to_css(value: Option<&LayoutAlign>) -> Option<&'static str> {
    Some(match value? {
        LayoutAlign::Center => "center",
        LayoutAlign::Max => "flex-end",
        LayoutAlign::SpaceBetween => "space-between",
        LayoutAlign::SpaceAround => "space-around",
        _ => return None,
    })
}

fn align_to_css(value: Option<&LayoutAlignSelf>) -> Option<&'static str> {
    Some(match value? {
        LayoutAlignSelf::Min => "flex-start",
        LayoutAlignSelf::Center => "center",
        LayoutAlignSelf::Max => "flex-end",
        LayoutAlignSelf::Stretch => "stretch",
        LayoutAlignSelf::Baseline => "baseline",
        _ => return None,
    })
}

fn counter_align_to_css(value: Option<&LayoutCounterAlign>) -> Option<&'static str> {
    Some(match value? {
        LayoutCounterAlign::Min => "flex-start",
        LayoutCounterAlign::Center => "center",
        LayoutCounterAlign::Max => "flex-end",
        LayoutCounterAlign::Stretch => "stretch",
        LayoutCounterAlign::Baseline => "baseline",
    })
}

/// Whether a layer sizes itself to its content along an axis.
fn hugs(node: &SceneNode, axis: &str) -> bool {
    if node.type_.value() == Some(&NodeType::Text) {
        let resize = node.text_auto_resize.value();
        return resize == Some(&TextAutoResize::WidthAndHeight)
            || (axis == "height" && resize == Some(&TextAutoResize::Height));
    }
    let mode = node.layout_mode.value();
    if mode != Some(&LayoutMode::Horizontal) && mode != Some(&LayoutMode::Vertical) {
        return false;
    }
    let primary = (mode == Some(&LayoutMode::Horizontal)) == (axis == "width");
    let sizing = if primary {
        node.primary_axis_sizing.value()
    } else {
        node.counter_axis_sizing.value()
    };
    sizing == Some(&AxisSizingMode::Hug)
}

/// Whether a layer fills an axis by stretching.
fn stretches(node: &SceneNode, parent: Option<&SceneNode>, axis: &str) -> bool {
    let sizing = layout_sizing_in_parent(
        parent,
        node,
        if axis == "width" {
            "HORIZONTAL"
        } else {
            "VERTICAL"
        },
    );
    if sizing != "FILL" || parent.is_none() {
        return false;
    }
    let Some(parent) = parent else {
        return false;
    };
    if parent.layout_mode.value() == Some(&LayoutMode::Grid) {
        return true;
    }
    let main_axis = if parent.layout_mode.value() == Some(&LayoutMode::Horizontal) {
        "width"
    } else {
        "height"
    };
    axis != main_axis
}

fn add_size(
    style: &mut Style,
    node: &SceneNode,
    parent: Option<&SceneNode>,
    css: &dyn Fn(&str, String) -> String,
) -> Result<(), String> {
    let placed = placement(node, parent);
    for axis in ["width", "height"] {
        let size = number(if axis == "width" {
            &node.width
        } else {
            &node.height
        });
        if !(size > 0.0 && !hugs(node, axis) && !stretches(node, parent, axis)) {
            continue;
        }
        let width_axis = axis == "width";
        if let Some(Some(frame)) = placed
            && constraint_sizes(
                node,
                Some(frame),
                if width_axis {
                    dom_css_graph::position::Axis::Width
                } else {
                    dom_css_graph::position::Axis::Height
                },
            )?
        {
            continue;
        }
        set(style, axis, css(axis, px(size)));
    }
    Ok(())
}

fn add_size_constraints(style: &mut Style, node: &SceneNode, css: &dyn Fn(&str, String) -> String) {
    let fields = [
        (
            "min-width",
            "minWidth",
            node.min_width.value().copied().flatten(),
        ),
        (
            "max-width",
            "maxWidth",
            node.max_width.value().copied().flatten(),
        ),
        (
            "min-height",
            "minHeight",
            node.min_height.value().copied().flatten(),
        ),
        (
            "max-height",
            "maxHeight",
            node.max_height.value().copied().flatten(),
        ),
    ];
    for (property, field, value) in fields {
        if let Some(value) = value {
            set(style, property, css(field, px(value)));
        }
    }
}

fn add_corner_radii(style: &mut Style, node: &SceneNode, css: &dyn Fn(&str, String) -> String) {
    if node.type_.value() == Some(&NodeType::Ellipse) {
        set(style, "border-radius", "50%");
        return;
    }
    if node.independent_corners.value() == Some(&true) {
        let corners = [
            (
                "border-top-left-radius",
                "topLeftRadius",
                number(&node.top_left_radius),
            ),
            (
                "border-top-right-radius",
                "topRightRadius",
                number(&node.top_right_radius),
            ),
            (
                "border-bottom-right-radius",
                "bottomRightRadius",
                number(&node.bottom_right_radius),
            ),
            (
                "border-bottom-left-radius",
                "bottomLeftRadius",
                number(&node.bottom_left_radius),
            ),
        ];
        for (property, field, radius) in corners {
            if radius > 0.0 {
                set(style, property, css(field, px(radius)));
            }
        }
        return;
    }
    let radius = number(&node.corner_radius);
    if radius > 0.0 {
        set(style, "border-radius", css("cornerRadius", px(radius)));
    }
}

fn add_stroke(
    style: &mut Style,
    node: &SceneNode,
    css: &dyn Fn(&str, String) -> String,
) -> Result<(), String> {
    let strokes = node.strokes.value().map(Vec::as_slice).unwrap_or_default();
    let stroke = strokes.iter().find(|stroke| stroke.visible);
    let Some(literal) = stroke_color_to_css(stroke)? else {
        return Ok(());
    };
    let Some(stroke) = stroke else {
        return Ok(());
    };
    let color = css("strokes/0/color", literal);
    let dashed = node
        .dash_pattern
        .value()
        .is_some_and(|pattern| !pattern.is_empty());
    let border_style = if dashed { "dashed" } else { "solid" };
    if node.independent_stroke_weights.value() != Some(&true) {
        set(
            style,
            "border",
            format!("{} solid {color}", css("strokeWeight", px(stroke.weight))),
        );
        if border_style != "solid" {
            set(style, "border-style", border_style);
        }
        return Ok(());
    }
    set(style, "border-style", border_style);
    set(style, "border-color", color);
    for (property, field, value) in [
        (
            "border-top-width",
            "borderTopWeight",
            &node.border_top_weight,
        ),
        (
            "border-right-width",
            "borderRightWeight",
            &node.border_right_weight,
        ),
        (
            "border-bottom-width",
            "borderBottomWeight",
            &node.border_bottom_weight,
        ),
        (
            "border-left-width",
            "borderLeftWeight",
            &node.border_left_weight,
        ),
    ] {
        set(style, property, css(field, px(number(value))));
    }
    Ok(())
}

/// CSS gives an element one border; the visible strokes after the first become rings in
/// `box-shadow`, in layer order.
fn extra_stroke_shadows(strokes: &[Stroke], first: &Stroke) -> Result<Vec<String>, String> {
    let mut outer = Vec::new();
    let mut inner = Vec::new();
    let mut outside = 0.0;
    let mut inside = first.weight;
    for stroke in strokes {
        if !stroke.visible {
            continue;
        }
        let Some(color) = stroke_color_to_css(Some(stroke))? else {
            continue;
        };
        if stroke.align != SceneNodeStrokeAlign::Outside {
            inside += if stroke.align == SceneNodeStrokeAlign::Center {
                stroke.weight / 2.0
            } else {
                stroke.weight
            };
            inner.push(format!("inset 0 0 0 {} {color}", px(inside)));
        }
        if stroke.align != SceneNodeStrokeAlign::Inside {
            outside += if stroke.align == SceneNodeStrokeAlign::Center {
                stroke.weight / 2.0
            } else {
                stroke.weight
            };
            outer.push(format!("0 0 0 {} {color}", px(outside)));
        }
    }
    Ok([outer, inner].concat())
}

fn add_padding(style: &mut Style, node: &SceneNode, css: &dyn Fn(&str, String) -> String) {
    let values = [
        ("paddingTop", number(&node.padding_top)),
        ("paddingRight", number(&node.padding_right)),
        ("paddingBottom", number(&node.padding_bottom)),
        ("paddingLeft", number(&node.padding_left)),
    ];
    let [top, right, bottom, left] = values.map(|(field, value)| css(field, px(value)));
    let zero = px(0.0);
    if top == right && right == bottom && bottom == left {
        if top != zero {
            set(style, "padding", top);
        }
        return;
    }
    if top == bottom && right == left {
        if top != zero {
            set(style, "padding-block", top);
        }
        if right != zero {
            set(style, "padding-inline", right);
        }
        return;
    }
    if top != zero {
        set(style, "padding-top", top);
    }
    if right != zero {
        set(style, "padding-right", right);
    }
    if bottom != zero {
        set(style, "padding-bottom", bottom);
    }
    if left != zero {
        set(style, "padding-left", left);
    }
}

fn add_flex_gap(style: &mut Style, node: &SceneNode, css: &dyn Fn(&str, String) -> String) {
    let item_spacing = number(&node.item_spacing);
    let counter_spacing = number(&node.counter_axis_spacing);
    if item_spacing <= 0.0 && counter_spacing <= 0.0 {
        return;
    }
    let item = css("itemSpacing", px(item_spacing));
    if counter_spacing <= 0.0 {
        set(style, "gap", item);
        return;
    }
    let counter = css("counterAxisSpacing", px(counter_spacing));
    if node.layout_mode.value() == Some(&LayoutMode::Horizontal) {
        if item_spacing > 0.0 {
            set(style, "column-gap", item);
        }
        set(style, "row-gap", counter);
        return;
    }
    if item_spacing > 0.0 {
        set(style, "row-gap", item);
    }
    set(style, "column-gap", counter);
}

fn add_layout_child(style: &mut Style, node: &SceneNode, parent: Option<&SceneNode>) {
    if parent.is_some_and(|parent| parent.layout_mode.value() == Some(&LayoutMode::Grid)) {
        add_grid_placement_op(style, node);
    } else if parent.is_some_and(|parent| parent.layout_mode.value() != Some(&LayoutMode::None))
        && number(&node.layout_grow) > 0.0
    {
        set(style, "flex-grow", "1");
    }
    let rotation = number(&node.rotation);
    if rotation != 0.0 {
        set(
            style,
            "transform",
            format!("rotate({}deg)", num::text(rotation)),
        );
    }
}

fn add_grid_placement_op(style: &mut Style, node: &SceneNode) {
    let mut js = to_js(style);
    add_grid_placement(&mut js, node);
    *style = from_js(&js);
}

fn add_grid_container_op(
    style: &mut Style,
    node: &SceneNode,
    css: &dyn Fn(&str, String) -> String,
) {
    let mut js = to_js(style);
    add_grid_container(&mut js, node, &|field: &str, literal: &str| {
        css(field, literal.to_owned())
    });
    *style = from_js(&js);
}

fn add_box_sizing(style: &mut Style) {
    let sized = [
        "width",
        "height",
        "min-width",
        "max-width",
        "min-height",
        "max-height",
    ]
    .iter()
    .any(|property| has(style, property));
    let boxed = style.keys().any(|property| {
        property.starts_with("padding")
            || (property.starts_with("border") && !property.ends_with("radius"))
    });
    if sized && boxed {
        set(style, "box-sizing", "border-box");
    }
}

fn blend_mode_css(mode: Option<&BlendMode>) -> Option<&'static str> {
    Some(match mode? {
        BlendMode::Darken => "darken",
        BlendMode::Multiply => "multiply",
        BlendMode::ColorBurn => "color-burn",
        BlendMode::Lighten => "lighten",
        BlendMode::Screen => "screen",
        BlendMode::LinearDodge => "plus-lighter",
        BlendMode::ColorDodge => "color-dodge",
        BlendMode::Overlay => "overlay",
        BlendMode::SoftLight => "soft-light",
        BlendMode::HardLight => "hard-light",
        BlendMode::Difference => "difference",
        BlendMode::Exclusion => "exclusion",
        BlendMode::Hue => "hue",
        BlendMode::Saturation => "saturation",
        BlendMode::Color => "color",
        BlendMode::Luminosity => "luminosity",
        _ => return None,
    })
}

/// `styleFromSceneNode`: the layer's box, paint and layout.
pub fn style_from_scene_node(
    node: &SceneNode,
    parent: Option<&SceneNode>,
    css: &dyn Fn(&str, String) -> String,
    placement: Option<&IndexMap<String, String>>,
) -> Result<Style, String> {
    let mut style = Style::new();
    add_size(&mut style, node, parent, css)?;
    {
        let mut js = to_js(&style);
        add_positioning(&mut js, node, parent)?;
        style = from_js(&js);
    }
    add_size_constraints(&mut style, node, css);
    if let Some(placement) = placement {
        for (property, value) in placement {
            set(&mut style, property, value.clone());
        }
    }
    let fills = node.fills.value().map(Vec::as_slice).unwrap_or_default();
    if let Some(fill) = fill_to_css(fills.first())? {
        set(&mut style, "background-color", css("fills/0/color", fill));
    }
    if let Some(gradients) =
        gradient_fills_to_css(fills, number(&node.width), number(&node.height))?
    {
        set(&mut style, "background-image", gradients);
    }
    crate::image::add_image_style(&mut style, node, placement.is_some());
    add_stroke(&mut style, node, css)?;
    for (property, value) in
        effects_to_css(node.effects.value().map(Vec::as_slice).unwrap_or_default())?
    {
        set(&mut style, &property, value);
    }
    let visible_strokes: Vec<Stroke> = node
        .strokes
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|stroke| stroke.visible)
        .cloned()
        .collect();
    if visible_strokes.len() > 1 {
        let rings = extra_stroke_shadows(&visible_strokes[1..], &visible_strokes[0])?;
        if !rings.is_empty() {
            let joined = match style.get("box-shadow") {
                Some(existing) => format!("{}, {existing}", rings.join(", ")),
                None => rings.join(", "),
            };
            set(&mut style, "box-shadow", joined);
        }
    }
    let opacity = node.opacity.value().copied().unwrap_or(1.0);
    if opacity < 1.0 {
        set(&mut style, "opacity", css("opacity", num::text(opacity)));
    }
    if let Some(blend) = blend_mode_css(node.blend_mode.value()) {
        set(&mut style, "mix-blend-mode", blend);
    }
    add_corner_radii(&mut style, node, css);
    if node.clips_content.value() == Some(&true) {
        set(&mut style, "overflow", "hidden");
    }
    if let Some(align) = align_to_css(node.layout_align_self.value()) {
        set(&mut style, "align-self", align);
    }
    add_layout_child(&mut style, node, parent);
    if node.layout_direction.value() == Some(&LayoutDirection::Rtl) {
        set(&mut style, "direction", "rtl");
    }
    match node.layout_mode.value() {
        Some(LayoutMode::Grid) => {
            add_grid_container_op(&mut style, node, css);
            add_padding(&mut style, node, css);
        }
        Some(LayoutMode::None) | None => {}
        Some(_) => {
            set(&mut style, "display", "flex");
            if node.layout_mode.value() == Some(&LayoutMode::Vertical) {
                set(&mut style, "flex-direction", "column");
            }
            if let Some(justify) = justify_content_to_css(node.primary_axis_align.value()) {
                set(&mut style, "justify-content", justify);
            }
            if let Some(align) = counter_align_to_css(node.counter_axis_align.value()) {
                set(&mut style, "align-items", align);
            }
            if node.layout_wrap.value() == Some(&LayoutWrap::Wrap) {
                set(&mut style, "flex-wrap", "wrap");
            }
            add_flex_gap(&mut style, node, css);
            add_padding(&mut style, node, css);
        }
    }
    add_box_sizing(&mut style);
    let _ = (css_color, border_widths);
    Ok(style)
}

/// The layout part of `styleFromTextNode`: its box and placement, without paint or type.
pub fn style_from_text_node(
    style: &mut Style,
    node: &SceneNode,
    parent: Option<&SceneNode>,
    css: &dyn Fn(&str, String) -> String,
) -> Result<(), String> {
    add_size(style, node, parent, css)?;
    {
        let mut js = to_js(style);
        add_positioning(&mut js, node, parent)?;
        *style = from_js(&js);
    }
    add_layout_child(style, node, parent);
    Ok(())
}
