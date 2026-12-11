//! `export/props.ts`: a layer's props in the order they are printed.

use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::defaults::create_default_node;
use scene_graph::types::{JsString, NodePatch, SceneNode};

use super::bindings::is_equal;
use super::decoration::collect_decoration_props;
use super::font::collect_font_setting_props;
use super::helpers::{collect_corner_radii, collect_padding, format_tracks, get_node_context};
use super::paint::{collect_effect_props, collect_fill_props, collect_stroke_props};
use super::state::collect_state_props;
use super::variables::VariableExport;
use crate::enums::{
    BLEND_MODE, TEXT_ALIGN, TEXT_ALIGN_VERTICAL, TEXT_CASE, TEXT_DECORATION, print_lowercase,
};
use crate::text_direction::detect_text_direction;
use crate::values::{eq, get, items, js_round, n, ne, node_value, prop, s};

/// A field of a node value, `undefined` when it has none.
fn field(node: &JsValue, key: &str) -> JsValue {
    get(node, key).unwrap_or(JsValue::Undefined)
}

/// A field as a number: NaN for anything else, so a comparison with it is false as in JS.
fn num(node: &JsValue, key: &str) -> f64 {
    match field(node, key) {
        JsValue::Number(x) => x,
        _ => f64::NAN,
    }
}

fn truthy(node: &JsValue, key: &str) -> bool {
    ops::truthy(&field(node, key))
}

fn flag(context: &JsValue, key: &str) -> bool {
    matches!(field(context, key), JsValue::Bool(true))
}

fn is(node: &JsValue, key: &str, want: &str) -> bool {
    eq(&field(node, key), &s(want))
}

/// `Math.round(x * 100) / 100`.
fn two_places(x: f64) -> f64 {
    js_round(x * 100.0) / 100.0
}

/// `fontWeightValue(weight)`: a weight as `weight` writes it, by name for the weights that have one.
#[must_use]
pub fn font_weight_value(weight: &JsValue) -> JsValue {
    if eq(weight, &n(700.0)) {
        s("bold")
    } else if eq(weight, &n(500.0)) {
        s("medium")
    } else {
        weight.clone()
    }
}

/// `collectGridSizingProps(node, props)`.
fn collect_grid_sizing_props(node: &JsValue, props: &mut Vec<JsValue>) -> Result<(), String> {
    props.push(prop("grid", JsValue::Bool(true)));
    let columns = field(node, "gridTemplateColumns");
    let rows = field(node, "gridTemplateRows");
    if num(&columns, "length") > 0.0 {
        props.push(prop("columns", s(&format_tracks(items(&columns))?)));
    }
    if num(&rows, "length") > 0.0 {
        props.push(prop("rows", s(&format_tracks(items(&rows))?)));
    }
    if num(node, "width") > 0.0 {
        props.push(prop("w", field(node, "width")));
    }
    if num(&rows, "length") > 0.0 && num(node, "height") > 0.0 {
        props.push(prop("h", field(node, "height")));
    }
    if num(node, "gridColumnGap") > 0.0 {
        props.push(prop("columnGap", field(node, "gridColumnGap")));
    }
    if num(node, "gridRowGap") > 0.0 {
        props.push(prop("rowGap", field(node, "gridRowGap")));
    }
    Ok(())
}

/// `collectFlexSizingProps(node, props)`.
fn collect_flex_sizing_props(node: &JsValue, props: &mut Vec<JsValue>) {
    let horizontal = is(node, "layoutMode", "HORIZONTAL");
    props.push(prop("flex", s(if horizontal { "row" } else { "col" })));
    if is(node, "layoutDirection", "RTL") {
        props.push(prop("dir", s("rtl")));
    }
    let (primary, cross) = if horizontal {
        ("width", "height")
    } else {
        ("height", "width")
    };
    let name = |axis: &str| if axis == "width" { "w" } else { "h" };
    if ne(&field(node, "primaryAxisSizing"), &s("HUG")) {
        props.push(prop(name(primary), field(node, primary)));
    }
    if ne(&field(node, "counterAxisSizing"), &s("HUG")) {
        props.push(prop(name(cross), field(node, cross)));
    }
}

/// `collectGridPositionProps(node, props)`.
fn collect_grid_position_props(node: &JsValue, props: &mut Vec<JsValue>) {
    let position = field(node, "gridPosition");
    if !ops::truthy(&position) {
        return;
    }
    if num(&position, "column") > 0.0 {
        props.push(prop("colStart", field(&position, "column")));
    }
    if num(&position, "row") > 0.0 {
        props.push(prop("rowStart", field(&position, "row")));
    }
    if num(&position, "columnSpan") > 1.0 {
        props.push(prop("colSpan", field(&position, "columnSpan")));
    }
    if num(&position, "rowSpan") > 1.0 {
        props.push(prop("rowSpan", field(&position, "rowSpan")));
    }
}

/// `collectFlexAlignmentProps(node, props)`.
fn collect_flex_alignment_props(node: &JsValue, props: &mut Vec<JsValue>) {
    if num(node, "itemSpacing") > 0.0 {
        props.push(prop("gap", field(node, "itemSpacing")));
    }
    if is(node, "layoutWrap", "WRAP") {
        props.push(prop("wrap", JsValue::Bool(true)));
        if num(node, "counterAxisSpacing") > 0.0 {
            props.push(prop("rowGap", field(node, "counterAxisSpacing")));
        }
    }
    for (value, name) in [
        ("CENTER", "center"),
        ("MAX", "end"),
        ("SPACE_BETWEEN", "between"),
        ("SPACE_AROUND", "around"),
    ] {
        if is(node, "primaryAxisAlign", value) {
            props.push(prop("justify", s(name)));
            break;
        }
    }
    for (value, name) in [
        ("CENTER", "center"),
        ("MAX", "end"),
        ("STRETCH", "stretch"),
        ("BASELINE", "baseline"),
    ] {
        if is(node, "counterAxisAlign", value) {
            props.push(prop("items", s(name)));
            break;
        }
    }
}

/// `collectAutoLayoutPaddingProps(node, props)`.
fn collect_auto_layout_padding_props(node: &SceneNode, props: &mut Vec<JsValue>) {
    let pad = collect_padding(node);
    if !ops::truthy(&pad) {
        return;
    }
    let edge = |key: &str| field(&pad, key);
    let (top, right, bottom, left) = (edge("pt"), edge("pr"), edge("pb"), edge("pl"));
    if eq(&top, &right) && eq(&right, &bottom) && eq(&bottom, &left) {
        props.push(prop("p", top));
    } else if eq(&top, &bottom) && eq(&left, &right) {
        props.push(prop("py", top));
        props.push(prop("px", left));
    } else {
        for (name, value) in [("pt", top), ("pr", right), ("pb", bottom), ("pl", left)] {
            if matches!(value, JsValue::Number(x) if x > 0.0) {
                props.push(prop(name, value));
            }
        }
    }
}

/// `collectCornerRadiiProps(node, props)`.
fn collect_corner_radii_props(node: &SceneNode, props: &mut Vec<JsValue>) {
    let corners = collect_corner_radii(node);
    if !ops::truthy(&corners) {
        return;
    }
    let corner = |key: &str| field(&corners, key);
    let (tl, tr, br, bl) = (corner("tl"), corner("tr"), corner("br"), corner("bl"));
    if eq(&tl, &tr) && eq(&tr, &br) && eq(&br, &bl) {
        props.push(prop("rounded", tl));
        return;
    }
    for (name, value) in [
        ("roundedTL", tl),
        ("roundedTR", tr),
        ("roundedBR", br),
        ("roundedBL", bl),
    ] {
        if matches!(value, JsValue::Number(x) if x > 0.0) {
            props.push(prop(name, value));
        }
    }
}

/// `collectAppearanceProps(node, props, profile)`.
fn collect_appearance_props(
    node: &SceneNode,
    value: &JsValue,
    props: &mut Vec<JsValue>,
    profile: &str,
) -> Result<(), String> {
    collect_fill_props(node, props, profile)?;
    collect_stroke_props(node, props, profile)?;
    collect_corner_radii_props(node, props);
    if num(value, "cornerSmoothing") > 0.0 {
        props.push(prop("cornerSmoothing", field(value, "cornerSmoothing")));
    }
    if num(value, "opacity") < 1.0 {
        props.push(prop("opacity", n(two_places(num(value, "opacity")))));
    }
    if ne(&field(value, "rotation"), &n(0.0)) {
        props.push(prop("rotate", n(two_places(num(value, "rotation")))));
    }
    if truthy(value, "flipX") {
        props.push(prop("flipX", JsValue::Bool(true)));
    }
    if truthy(value, "flipY") {
        props.push(prop("flipY", JsValue::Bool(true)));
    }
    let blend = field(value, "blendMode");
    if ne(&blend, &s("PASS_THROUGH")) && ne(&blend, &s("NORMAL")) {
        props.push(prop("blendMode", print_lowercase(BLEND_MODE, &blend)));
    }
    if truthy(value, "clipsContent") {
        props.push(prop("overflow", s("hidden")));
    }
    collect_effect_props(node, props, profile)
}

/// `collectPositionProps(node, ctx, props)`.
fn collect_position_props(node: &JsValue, context: &JsValue, props: &mut Vec<JsValue>) {
    if flag(context, "parentIsAutoLayout") || flag(context, "parentIsGrid") {
        // Absolute children of a layout keep their position; the rest are placed by it.
        if ne(&field(node, "layoutPositioning"), &s("ABSOLUTE")) {
            return;
        }
        props.push(prop("position", s("absolute")));
        props.push(prop("x", field(node, "x")));
        props.push(prop("y", field(node, "y")));
        return;
    }
    if ne(&field(node, "x"), &n(0.0)) {
        props.push(prop("x", field(node, "x")));
    }
    if ne(&field(node, "y"), &n(0.0)) {
        props.push(prop("y", field(node, "y")));
    }
}

/// `presenceProps(node)`: a layer's opacity and whether it is hidden.
///
/// # Errors
/// The node's canonical text is not marker JSON.
pub fn presence_props(node: &SceneNode) -> Result<Vec<JsValue>, String> {
    let node = node_value(node)?;
    let mut props = Vec::new();
    if num(&node, "opacity") < 1.0 {
        props.push(prop("opacity", n(two_places(num(&node, "opacity")))));
    }
    if !truthy(&node, "visible") {
        props.push(prop("visible", JsValue::Bool(false)));
    }
    Ok(props)
}

/// `positionProps(node, graph)`: where a layer sits in its parent.
///
/// # Errors
/// The node's canonical text is not marker JSON.
pub fn position_props(node: &SceneNode, graph: &Graph) -> Result<Vec<JsValue>, String> {
    let value = node_value(node)?;
    let mut props = Vec::new();
    collect_position_props(&value, &get_node_context(graph, node), &mut props);
    Ok(props)
}

/// The parent node's value, `undefined` for none: `node.parentId ? graph.getNode(node.parentId) : ...`.
fn parent_value(graph: &Graph, node: &SceneNode) -> Result<JsValue, String> {
    let parent = node
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .filter(|id| !id.0.is_empty())
        .and_then(|id| graph.node(id));
    match parent {
        Some(parent) => node_value(parent),
        None => Ok(JsValue::Undefined),
    }
}

/// `collectTextSizingProps(node, graph, props)`.
fn collect_text_sizing_props(node: &JsValue, parent: &JsValue, props: &mut Vec<JsValue>) {
    let resize = field(node, "textAutoResize");
    let emit_h = eq(&resize, &s("NONE")) || eq(&resize, &s("TRUNCATE"));
    let fill_width = is(node, "layoutAlignSelf", "STRETCH") && is(parent, "layoutMode", "VERTICAL");
    let grow_width = num(node, "layoutGrow") > 0.0 && is(parent, "layoutMode", "HORIZONTAL");
    let emit_w = ne(&resize, &s("WIDTH_AND_HEIGHT")) && !fill_width && !grow_width;
    if emit_w && num(node, "width") > 0.0 {
        props.push(prop("w", field(node, "width")));
    }
    if emit_h && num(node, "height") > 0.0 {
        props.push(prop("h", field(node, "height")));
    }
}

/// `collectSizingProps(node, ctx, graph, props)`.
fn collect_sizing_props(
    graph: &Graph,
    node: &SceneNode,
    value: &JsValue,
    context: &JsValue,
    props: &mut Vec<JsValue>,
) -> Result<(), String> {
    let parent = parent_value(graph, node)?;
    if flag(context, "isGrid") {
        collect_grid_sizing_props(value, props)?;
    } else if flag(context, "isFlex") {
        collect_flex_sizing_props(value, props);
    } else if is(value, "type", "TEXT") {
        collect_text_sizing_props(value, &parent, props);
    } else {
        if num(value, "width") > 0.0 {
            props.push(prop("w", field(value, "width")));
        }
        if num(value, "height") > 0.0 {
            props.push(prop("h", field(value, "height")));
        }
    }
    if !flag(context, "parentIsAutoLayout") {
        return Ok(());
    }
    // A flex child's main-axis fill keeps its grow factor; every other fill is `"fill"`.
    let grow_axis = if is(&parent, "layoutMode", "VERTICAL") {
        "VERTICAL"
    } else {
        "HORIZONTAL"
    };
    let keeps_grow =
        ne(&field(&parent, "layoutMode"), &s("GRID")) && num(value, "layoutGrow") > 0.0;
    if keeps_grow {
        props.push(prop("grow", field(value, "layoutGrow")));
    }
    for (axis, key) in [("HORIZONTAL", "w"), ("VERTICAL", "h")] {
        if keeps_grow && axis == grow_axis {
            continue;
        }
        if graph.layout_sizing(node, axis) != "FILL" {
            continue;
        }
        // Stretch inherited from the parent's alignment is written on the parent.
        if axis != grow_axis && ne(&field(value, "layoutAlignSelf"), &s("STRETCH")) {
            continue;
        }
        // Fill replaces the size the node had before it filled.
        let index = props.iter().position(|entry| match entry {
            JsValue::Array(parts) => parts.first().is_some_and(|name| eq(name, &s(key))),
            _ => false,
        });
        match index {
            Some(at) => props[at] = prop(key, s("fill")),
            None => props.push(prop(key, s("fill"))),
        }
    }
    Ok(())
}

const DECORATION_FIELDS: [&str; 5] = [
    "textDecorationStyle",
    "textDecorationFills",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textDecorationSkipInk",
];

const FONT_SETTING_FIELDS: [&str; 3] = ["fontFeatures", "fontVariations", "textLanguage"];

/// `ownTextFields(node, fields)`: the fields of `node` that differ from a new text's.
fn own_text_fields(node: &JsValue, defaults: &JsValue, fields: &[&str]) -> JsValue {
    let mut out = JsObject::new();
    if let JsValue::Object(own) = node {
        for key in fields {
            let Some(value) = own.get(*key) else { continue };
            if !is_equal(value, &field(defaults, key)) {
                out.insert(*key, value.clone());
            }
        }
    }
    JsValue::Object(out)
}

/// A new text node's values.
fn text_defaults() -> Result<JsValue, String> {
    let node = create_default_node(JsString::default(), "TEXT", &NodePatch::default())?;
    node_value(&node)
}

/// `textLengthJSX(length)`: a pixel length as its number, a percent as `"<n>%"`.
fn text_length_jsx(length: &JsValue) -> Result<JsValue, String> {
    let value = get(length, "value")?;
    if eq(&get(length, "unit")?, &s("PIXELS")) {
        return Ok(value);
    }
    let mut text = ops::to_js_string(&value)?;
    text.push(u16::from(b'%'));
    Ok(JsValue::String(text))
}

/// Whether `resolveNodeTextDirection(node)` is `RTL`.
fn reads_right_to_left(node: &JsValue) -> bool {
    let direction = field(node, "textDirection");
    if !ops::truthy(&direction) || eq(&direction, &s("AUTO")) {
        let text = match field(node, "text") {
            JsValue::String(units) => units,
            _ => Vec::new(),
        };
        return detect_text_direction(&text) == "RTL";
    }
    eq(&direction, &s("RTL"))
}

/// `collectTextNodeProps(node, props, profile)`.
fn collect_text_node_props(
    node: &SceneNode,
    value: &JsValue,
    props: &mut Vec<JsValue>,
    profile: &str,
) -> Result<(), String> {
    let defaults = text_defaults()?;
    if ne(&field(value, "fontSize"), &n(14.0)) {
        props.push(prop("size", field(value, "fontSize")));
    }
    if truthy(value, "fontFamily") && ne(&field(value, "fontFamily"), &s("Inter")) {
        props.push(prop("font", field(value, "fontFamily")));
    }
    if ne(&field(value, "fontWeight"), &n(400.0)) {
        props.push(prop(
            "weight",
            font_weight_value(&field(value, "fontWeight")),
        ));
    }
    if reads_right_to_left(value) {
        props.push(prop("dir", s("rtl")));
    }
    if truthy(value, "italic") {
        props.push(prop("italic", JsValue::Bool(true)));
    }
    if ne(&field(value, "textAlignHorizontal"), &s("LEFT")) {
        props.push(prop(
            "textAlign",
            print_lowercase(TEXT_ALIGN, &field(value, "textAlignHorizontal")),
        ));
    }
    if ne(&field(value, "textAlignVertical"), &s("TOP")) {
        props.push(prop(
            "textAlignVertical",
            print_lowercase(TEXT_ALIGN_VERTICAL, &field(value, "textAlignVertical")),
        ));
    }
    if !ops::nullish(&field(value, "lineHeight")) {
        props.push(prop(
            "lineHeight",
            text_length_jsx(&field(value, "lineHeight"))?,
        ));
    }
    let spacing = field(value, "letterSpacing");
    if ne(&get(&spacing, "value")?, &n(0.0)) {
        props.push(prop("letterSpacing", text_length_jsx(&spacing)?));
    }
    if ne(&field(value, "textDecoration"), &s("NONE")) {
        props.push(prop(
            "textDecoration",
            print_lowercase(TEXT_DECORATION, &field(value, "textDecoration")),
        ));
    }
    let decoration = own_text_fields(value, &defaults, &DECORATION_FIELDS);
    collect_decoration_props(&decoration, node, props, profile)?;
    let settings = own_text_fields(value, &defaults, &FONT_SETTING_FIELDS);
    collect_font_setting_props(&settings, props)?;
    if !truthy(value, "opticalSizeFromFontSize") {
        props.push(prop("fontOpticalSizing", s("none")));
    }
    if ne(&field(value, "textCase"), &s("ORIGINAL")) {
        props.push(prop(
            "textCase",
            print_lowercase(TEXT_CASE, &field(value, "textCase")),
        ));
    }
    if !ops::nullish(&field(value, "maxLines")) {
        props.push(prop("maxLines", field(value, "maxLines")));
    }
    if is(value, "textTruncation", "ENDING") && ops::nullish(&field(value, "maxLines")) {
        props.push(prop("truncate", JsValue::Bool(true)));
    }
    for name in ["paragraphSpacing", "listSpacing", "paragraphIndent"] {
        if ne(&field(value, name), &n(0.0)) {
            props.push(prop(name, field(value, name)));
        }
    }
    if truthy(value, "hangingList") {
        props.push(prop("hangingList", JsValue::Bool(true)));
    }
    Ok(())
}

/// `TEXT_AUTO_RESIZE[value]`.
fn auto_resize_name(value: &JsValue) -> JsValue {
    match value {
        JsValue::String(units) => match String::from_utf16_lossy(units).as_str() {
            "NONE" => s("none"),
            "WIDTH_AND_HEIGHT" => s("width"),
            "HEIGHT" => s("height"),
            "TRUNCATE" => s("truncate"),
            _ => JsValue::Undefined,
        },
        _ => JsValue::Undefined,
    }
}

/// `collectTextAutoResizeProp(node, ctx, props)`: said only when the renderer would not infer it.
fn collect_text_auto_resize_prop(node: &JsValue, context: &JsValue, props: &mut Vec<JsValue>) {
    let has_width = props.iter().any(|entry| match entry {
        JsValue::Array(parts) => parts.first().is_some_and(|name| eq(name, &s("w"))),
        _ => false,
    });
    let grows = flag(context, "parentIsAutoLayout") && num(node, "layoutGrow") > 0.0;
    let inferred = if has_width || grows {
        "HEIGHT"
    } else {
        "WIDTH_AND_HEIGHT"
    };
    if ne(&field(node, "textAutoResize"), &s(inferred)) {
        props.push(prop(
            "textAutoResize",
            auto_resize_name(&field(node, "textAutoResize")),
        ));
    }
}

/// `roundDegrees(radians)`.
fn round_degrees(radians: f64) -> f64 {
    js_round(((radians * 180.0) / std::f64::consts::PI) * 10_000.0) / 10_000.0
}

/// `collectArcProps(arc, props)`: an ellipse's arc, written only where it is not a whole ellipse.
fn collect_arc_props(arc: &JsValue, props: &mut Vec<JsValue>) {
    if !ops::truthy(arc) {
        return;
    }
    let start = round_degrees(num(arc, "startingAngle"));
    let end = round_degrees(num(arc, "endingAngle"));
    if start != 0.0 {
        props.push(prop("startAngle", n(start)));
    }
    // A whole turn from the start is the default end.
    if (end - (start + 360.0)).abs() > 1e-6 {
        props.push(prop("endAngle", n(end)));
    }
    if ne(&field(arc, "innerRadius"), &n(0.0)) {
        props.push(prop("innerRadius", field(arc, "innerRadius")));
    }
}

/// `collectShapeNodeProps(node, props)`.
fn collect_shape_node_props(value: &JsValue, props: &mut Vec<JsValue>) -> Result<(), String> {
    if is(value, "type", "ELLIPSE") {
        collect_arc_props(&field(value, "arcData"), props);
    }
    if is(value, "type", "STAR") {
        if ne(&field(value, "pointCount"), &n(5.0)) {
            props.push(prop("points", field(value, "pointCount")));
        }
        if ne(&field(value, "starInnerRadius"), &n(0.382)) {
            props.push(prop("innerRadius", field(value, "starInnerRadius")));
        }
    }
    if is(value, "type", "POLYGON") && ne(&field(value, "pointCount"), &n(3.0)) {
        props.push(prop("points", field(value, "pointCount")));
    }
    let vector = is(value, "type", "VECTOR") || is(value, "type", "BOOLEAN_OPERATION");
    let network = field(value, "vectorNetwork");
    if vector && ops::truthy(&network) {
        // Figma's own form of a vector's geometry, which <Vector> reads back as written.
        let input = serde_json::from_str(&js_value::to_marker_json(&network))
            .map_err(|_| "TypeError: not a plain value".to_owned())?;
        let paths = sg_vector_network::vector_network_paths(input)?;
        if !paths.is_empty() {
            let mut listed = Vec::new();
            for path in &paths {
                listed.push(js_value::from_marker_json(&path.to_string())?);
            }
            props.push(prop("paths", JsValue::Array(listed)));
        }
    }
    Ok(())
}

/// `collectProps(node, graph, variables)`: the props of `node`, in the order they are printed.
///
/// # Errors
/// A read of a missing member, or a helper's error.
pub fn collect_props(
    node: &SceneNode,
    graph: &Graph,
    variables: &VariableExport,
) -> Result<Vec<JsValue>, String> {
    let value = node_value(node)?;
    let context = get_node_context(graph, node);
    let profile = String::from_utf16_lossy(&graph.document_color_space.0);
    let mut props = Vec::new();
    if truthy(&value, "name") && ne(&field(&value, "name"), &field(&value, "type")) {
        props.push(prop("name", field(&value, "name")));
    }
    collect_position_props(&value, &context, &mut props);
    collect_sizing_props(graph, node, &value, &context, &mut props)?;
    if flag(&context, "parentIsGrid") {
        collect_grid_position_props(&value, &mut props);
    }
    if flag(&context, "isFlex") {
        collect_flex_alignment_props(&value, &mut props);
    }
    if flag(&context, "isAutoLayout") {
        collect_auto_layout_padding_props(node, &mut props);
    }
    collect_appearance_props(node, &value, &mut props, &profile)?;
    if is(&value, "type", "TEXT") {
        collect_text_node_props(node, &value, &mut props, &profile)?;
        collect_text_auto_resize_prop(&value, &context, &mut props);
    }
    collect_shape_node_props(&value, &mut props)?;
    collect_state_props(graph, &value, &context, &mut props, variables)?;
    Ok(props)
}
