//! The elements that draw a layer of their own: `renderStickyNode` (`stickies.ts`). A sticky
//! note's schema (`stickyPropsSchema`) is read the way `readElementProps` does: a value that fits
//! the field is kept, one that does not is left out, and a string a transform cannot read is an
//! error. `renderShapeNode` and `renderConnectorNode` are listed, not faked: this module does not
//! draw them yet.

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::figjam::{fig_jam_text_size_fields, fig_jam_typeface_fields};
use scene_graph::scene::sticky::{StickyContent, sticky_color};
use scene_graph::types::{Color, Field, JsString, NodeField, NodePatch, SceneNode, Slot};

use crate::renderer::{TreeChild, TreeNode, js_trim};

/// The palette names `stickyColorSchema` accepts, in `STICKY_COLORS`' order.
const PALETTE: [&str; 10] = [
    "white", "gray", "red", "orange", "yellow", "green", "teal", "blue", "violet", "pink",
];

/// The FigJam text sizes and typefaces `enumProp` reads, by lowercase spelling.
const TEXT_SIZES: [&str; 5] = ["small", "medium", "large", "extraLarge", "huge"];
const TYPEFACES: [&str; 4] = ["simple", "bookish", "technical", "scribbled"];

fn object_of(value: &JsValue) -> Option<&JsObject> {
    match value {
        JsValue::Object(object) => Some(object),
        _ => None,
    }
}

fn text_of(value: Option<&JsValue>) -> Option<JsString> {
    match value {
        Some(JsValue::String(units)) => Some(JsString(units.clone())),
        _ => None,
    }
}

fn number_of(value: Option<&JsValue>) -> Option<f64> {
    match value {
        Some(JsValue::Number(number)) => Some(*number),
        _ => None,
    }
}

fn bool_of(value: Option<&JsValue>) -> Option<bool> {
    match value {
        Some(JsValue::Bool(flag)) => Some(*flag),
        _ => None,
    }
}

fn color_object(color: &Color) -> JsValue {
    let mut object = JsObject::new();
    object.insert("r", JsValue::Number(color.r));
    object.insert("g", JsValue::Number(color.g));
    object.insert("b", JsValue::Number(color.b));
    object.insert("a", JsValue::Number(color.a));
    JsValue::Object(object)
}

/// `stickyColorSchema`: a palette name, or a colour string `tryParseColor` reads; a string it
/// cannot read fails `v.is`, so `readElementProps` drops it instead of raising.
fn sticky_color_value(text: &str) -> Option<Color> {
    if PALETTE.contains(&text)
        && let Some([r, g, b, a]) = sticky_color(text)
    {
        return Some(Color { r, g, b, a });
    }
    let parsed = sg_color::try_parse_color(text.to_owned(), None).ok()??;
    let channel = |key: &str| {
        parsed
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(f64::NAN)
    };
    Some(Color {
        r: channel("r"),
        g: channel("g"),
        b: channel("b"),
        a: channel("a"),
    })
}

fn enum_text(source: &JsObject, key: &str, allowed: &[&str]) -> Option<JsString> {
    let JsValue::String(units) = source.get(key)? else {
        return None;
    };
    let text = String::from_utf16_lossy(units).to_lowercase();
    allowed
        .iter()
        .find(|candidate| candidate.to_lowercase() == text)
        .map(|candidate| JsString(candidate.encode_utf16().collect()))
}

/// `readElementProps(stickyPropsSchema, props)`: the sticky props that fit, parsed.
pub fn read_sticky_props(props: &JsValue) -> JsObject {
    let source = object_of(props).cloned().unwrap_or_default();
    let mut out = JsObject::new();
    if let Some(name) = text_of(source.get("name")) {
        out.insert("name", JsValue::String(name.0));
    }
    if let Some(value) = source
        .get("key")
        .filter(|value| !matches!(value, JsValue::Undefined))
    {
        out.insert("key", value.clone());
    }
    if let Some(visible) = bool_of(source.get("visible")) {
        out.insert("visible", JsValue::Bool(visible));
    }
    if let Some(opacity) = number_of(source.get("opacity")) {
        out.insert("opacity", JsValue::Number(opacity));
    }
    if let Some(x) = number_of(source.get("x")) {
        out.insert("x", JsValue::Number(x));
    }
    if let Some(y) = number_of(source.get("y")) {
        out.insert("y", JsValue::Number(y));
    }
    if let Some(JsValue::String(units)) = source.get("position")
        && String::from_utf16_lossy(units) == "absolute"
    {
        out.insert("position", JsValue::String(units.clone()));
    }
    if let Some(JsValue::String(units)) = source.get("color")
        && let Some(color) = sticky_color_value(&String::from_utf16_lossy(units))
    {
        out.insert("color", color_object(&color));
    }
    if let Some(author) = text_of(source.get("author")) {
        out.insert("author", JsValue::String(author.0));
    }
    if let Some(visible) = bool_of(source.get("authorVisible")) {
        out.insert("authorVisible", JsValue::Bool(visible));
    }
    if let Some(wide) = bool_of(source.get("wide")) {
        out.insert("wide", JsValue::Bool(wide));
    }
    if let Some(size) = enum_text(&source, "textSize", &TEXT_SIZES) {
        out.insert("textSize", JsValue::String(size.0));
    }
    if let Some(typeface) = enum_text(&source, "typeface", &TYPEFACES) {
        out.insert("typeface", JsValue::String(typeface.0));
    }
    if let Some(scale) = number_of(source.get("scale"))
        && scale > 0.0
    {
        out.insert("scale", JsValue::Number(scale));
    }
    out
}

/// `plainTextOf(tree)`: the tree's string children, joined.
#[must_use]
pub fn plain_text_of(tree: &TreeNode) -> String {
    let mut text = String::new();
    for child in &tree.children {
        if let TreeChild::Text(part) = child {
            text.push_str(part);
        }
    }
    text
}

/// `figJamTextFields`: the fields a note body or shape label takes from `textSize` and `typeface`.
///
/// # Errors
/// The FigJam field helpers' errors.
pub fn fig_jam_text_fields(
    text: &SceneNode,
    text_size: Option<&str>,
    typeface: Option<&str>,
) -> Result<Option<NodePatch>, String> {
    let sized = match text_size {
        Some(size) => Some(fig_jam_text_size_fields(
            size,
            typeface.unwrap_or("simple"),
        )?),
        None => None,
    };
    let Some(typeface) = typeface else {
        return Ok(sized);
    };
    let size = sized
        .as_ref()
        .and_then(|patch| match patch.field("fontSize") {
            Some(NodeField::Fontsize(Slot::Value(value))) => Some(*value),
            _ => None,
        })
        .or_else(|| text.font_size.value().copied())
        .unwrap_or(f64::NAN);
    let mut probe = text.clone();
    probe.font_size = Field::Value(size);
    Ok(Some(fig_jam_typeface_fields(typeface, &probe)?))
}

/// `renderStickyNode(graph, tree, parentId, layer)`.
///
/// # Errors
/// The prop reader's, or a graph write's error.
pub fn render_sticky_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    layer: &JsObject,
) -> Result<JsString, String> {
    let props = read_sticky_props(&tree.props);
    let text = plain_text_of(tree);
    let author = props
        .get("author")
        .and_then(|value| match value {
            JsValue::String(units) => Some(String::from_utf16_lossy(units)),
            _ => None,
        })
        .unwrap_or_default();
    let author_visible =
        !matches!(props.get("authorVisible"), Some(JsValue::Bool(false))) && !author.is_empty();
    let color = props.get("color").and_then(|value| {
        let object = object_of(value)?;
        let channel = |key: &str| match object.get(key) {
            Some(JsValue::Number(number)) => Some(*number),
            _ => None,
        };
        Some([channel("r")?, channel("g")?, channel("b")?, channel("a")?])
    });
    let wide = props.get("wide") == Some(&JsValue::Bool(true));
    let scale = props.get("scale").and_then(|value| match value {
        JsValue::Number(number) => Some(*number),
        _ => None,
    });
    let mut fields = layer.clone();
    let named = fields.get("name").and_then(|value| match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    });
    let (name, auto_rename) = match named {
        Some(name) => (name, false),
        None => {
            let trimmed = js_trim(&text).to_owned();
            if trimmed.is_empty() {
                ("Sticky".to_owned(), true)
            } else {
                (trimmed, true)
            }
        }
    };
    fields.insert("name", JsValue::String(name.encode_utf16().collect()));
    fields.insert("autoRename", JsValue::Bool(auto_rename));
    let sticky = graph.create_sticky(
        parent_id,
        StickyContent {
            author_visible: Some(author_visible),
            color,
            wide,
            scale,
        },
        &JsValue::Object(fields),
    )?;
    if let Some((body, author_layer)) = graph.sticky_sublayers(&sticky) {
        graph.update_node(
            &author_layer,
            NodePatch(vec![NodeField::Text(Slot::Value(JsString(
                author.encode_utf16().collect(),
            )))]),
        )?;
        let mut patch = NodePatch(vec![NodeField::Text(Slot::Value(JsString(
            text.encode_utf16().collect(),
        )))]);
        if let Some(body_node) = graph.node(&body).cloned() {
            let text_size = props.get("textSize").and_then(|value| match value {
                JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            });
            let typeface = props.get("typeface").and_then(|value| match value {
                JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            });
            if let Some(fields) =
                fig_jam_text_fields(&body_node, text_size.as_deref(), typeface.as_deref())?
            {
                patch.0.extend(fields.0);
            }
        }
        graph.update_node(&body, patch)?;
        // `createSticky` writes both texts as it makes the sublayers, so neither is an edit;
        // the renderer's follow-up write is, and its marks stay.
        clear_edited_field(graph, &body, "text");
        clear_edited_field(graph, &author_layer, "text");
    }
    Ok(sticky)
}

/// Takes back the edit mark a post-creation text write left, as a field the node was made with.
fn clear_edited_field(graph: &mut Graph, id: &JsString, name: &str) {
    if let Some(node) = graph.node_mut(id)
        && let Field::Value(source) = &mut node.source
    {
        let field = JsString::from(name);
        source.edited_fields.retain(|known| *known != field);
    }
}

/// FigJam's shape-with-text kinds, as Figma names them (`SHAPE_WITH_TEXT_TYPES`).
const SHAPE_KINDS: [&str; 30] = [
    "SQUARE",
    "ELLIPSE",
    "DIAMOND",
    "TRIANGLE_UP",
    "TRIANGLE_DOWN",
    "ROUNDED_RECTANGLE",
    "PARALLELOGRAM_RIGHT",
    "PARALLELOGRAM_LEFT",
    "ENG_DATABASE",
    "ENG_QUEUE",
    "ENG_FILE",
    "ENG_FOLDER",
    "TRAPEZOID",
    "PREDEFINED_PROCESS",
    "SHIELD",
    "DOCUMENT_SINGLE",
    "DOCUMENT_MULTIPLE",
    "MANUAL_INPUT",
    "HEXAGON",
    "CHEVRON",
    "PENTAGON",
    "OCTAGON",
    "STAR",
    "PLUS",
    "ARROW_LEFT",
    "ARROW_RIGHT",
    "SUMMING_JUNCTION",
    "OR",
    "SPEECH_BUBBLE",
    "INTERNAL_STORAGE",
];

/// `STROKE_CAP`, `STROKE_JOIN` and `STROKE_ALIGN`, by value.
const STROKE_CAPS: [&str; 8] = [
    "NONE",
    "ROUND",
    "SQUARE",
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
];
const STROKE_JOINS: [&str; 3] = ["MITER", "BEVEL", "ROUND"];
const STROKE_ALIGNS: [&str; 3] = ["INSIDE", "CENTER", "OUTSIDE"];

/// `enumProp(values)`: the value a spelling names, read case-insensitively.
fn enum_upper(value: Option<&JsValue>, values: &[&str]) -> Option<JsString> {
    let JsValue::String(units) = value? else {
        return None;
    };
    let text = String::from_utf16_lossy(units).to_lowercase();
    values
        .iter()
        .find(|candidate| candidate.to_lowercase() == text)
        .map(|candidate| JsString(candidate.encode_utf16().collect()))
}

/// `dashSchema`: a list of numbers, or none when any item is not one.
fn numbers_array(value: Option<&JsValue>) -> Option<JsValue> {
    let JsValue::Array(items) = value? else {
        return None;
    };
    items
        .iter()
        .all(|item| matches!(item, JsValue::Number(_)))
        .then(|| JsValue::Array(items.clone()))
}

/// `colorPropSchema`: a colour string, or an already-parsed colour.
fn color_prop(value: Option<&JsValue>) -> Option<JsValue> {
    match value? {
        JsValue::String(units) => {
            let parsed =
                sg_color::try_parse_color(String::from_utf16_lossy(units), None).ok()??;
            let channel = |key: &str| {
                parsed
                    .get(key)
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(f64::NAN)
            };
            Some(color_object(&Color {
                r: channel("r"),
                g: channel("g"),
                b: channel("b"),
                a: channel("a"),
            }))
        }
        color if crate::overrides_fills::is_color(color) => Some(color.clone()),
        _ => None,
    }
}

/// `readElementProps(shapePropsSchema, props)`: the shape props that fit, parsed.
pub fn read_shape_props(props: &JsValue) -> JsObject {
    let source = object_of(props).cloned().unwrap_or_default();
    let mut out = JsObject::new();
    if let Some(name) = text_of(source.get("name")) {
        out.insert("name", JsValue::String(name.0));
    }
    if let Some(value) = source
        .get("key")
        .filter(|value| !matches!(value, JsValue::Undefined))
    {
        out.insert("key", value.clone());
    }
    if let Some(visible) = bool_of(source.get("visible")) {
        out.insert("visible", JsValue::Bool(visible));
    }
    if let Some(opacity) = number_of(source.get("opacity")) {
        out.insert("opacity", JsValue::Number(opacity));
    }
    if let Some(x) = number_of(source.get("x")) {
        out.insert("x", JsValue::Number(x));
    }
    if let Some(y) = number_of(source.get("y")) {
        out.insert("y", JsValue::Number(y));
    }
    if let Some(JsValue::String(units)) = source.get("position")
        && String::from_utf16_lossy(units) == "absolute"
    {
        out.insert("position", JsValue::String(units.clone()));
    }
    if let Some(kind) = enum_upper(source.get("kind"), &SHAPE_KINDS) {
        out.insert("kind", JsValue::String(kind.0));
    }
    if let Some(truncate) = bool_of(source.get("truncate")) {
        out.insert("truncate", JsValue::Bool(truncate));
    }
    if let Some(size) = enum_text(&source, "textSize", &TEXT_SIZES) {
        out.insert("textSize", JsValue::String(size.0));
    }
    if let Some(typeface) = enum_text(&source, "typeface", &TYPEFACES) {
        out.insert("typeface", JsValue::String(typeface.0));
    }
    if let Some(w) = number_of(source.get("w")).filter(|value| *value > 0.0) {
        out.insert("w", JsValue::Number(w));
    }
    if let Some(h) = number_of(source.get("h")).filter(|value| *value > 0.0) {
        out.insert("h", JsValue::Number(h));
    }
    if let Some(rotate) = number_of(source.get("rotate")) {
        out.insert("rotate", JsValue::Number(rotate));
    }
    if let Some(rounded) = number_of(source.get("rounded")).filter(|value| *value >= 0.0) {
        out.insert("rounded", JsValue::Number(rounded));
    }
    if let Some(bg) = source
        .get("bg")
        .filter(|value| crate::overrides_fills::is_fill_value(value))
    {
        out.insert("bg", bg.clone());
    }
    if let Some(JsValue::Array(items)) = source.get("fills")
        && items.iter().all(crate::overrides_fills::is_fill_value)
    {
        out.insert("fills", JsValue::Array(items.clone()));
    }
    if let Some(stroke) = color_prop(source.get("stroke")) {
        out.insert("stroke", stroke);
    }
    if let Some(width) = number_of(source.get("strokeWidth")).filter(|value| *value > 0.0) {
        out.insert("strokeWidth", JsValue::Number(width));
    }
    if let Some(align) = enum_upper(source.get("strokeAlign"), &STROKE_ALIGNS) {
        out.insert("strokeAlign", JsValue::String(align.0));
    }
    if let Some(dash) = numbers_array(source.get("strokeDash")) {
        out.insert("strokeDash", dash);
    }
    if let Some(JsValue::Array(items)) = source.get("strokes")
        && items.iter().all(crate::overrides::is_stroke_value)
    {
        out.insert("strokes", JsValue::Array(items.clone()));
    }
    if let Some(cap) = enum_upper(source.get("strokeCap"), &STROKE_CAPS) {
        out.insert("strokeCap", JsValue::String(cap.0));
    }
    if let Some(join) = enum_upper(source.get("strokeJoin"), &STROKE_JOINS) {
        out.insert("strokeJoin", JsValue::String(join.0));
    }
    if let Some(dash) = numbers_array(source.get("dashPattern")) {
        out.insert("dashPattern", dash);
    }
    out
}

fn patch_of(fields: &JsObject) -> Result<NodePatch, String> {
    let text = String::from_utf16_lossy(&js_json::stringify(&js_value::to_json(&JsValue::Object(
        fields.clone(),
    ))));
    scene_graph::types::decode_node_patch(&text)
}

fn text_patch(text: &str) -> Result<NodePatch, String> {
    let mut fields = JsObject::new();
    fields.insert("text", JsValue::String(text.encode_utf16().collect()));
    patch_of(&fields)
}

fn text_prop(props: &JsObject, key: &str) -> Option<String> {
    match props.get(key) {
        Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// `renderShapeNode(graph, tree, parentId, layer)`.
///
/// # Errors
/// A graph write's error.
pub fn render_shape_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    layer: &JsObject,
) -> Result<JsString, String> {
    let props = read_shape_props(&tree.props);
    let text = plain_text_of(tree);
    let kind = text_prop(&props, "kind").unwrap_or_else(|| "SQUARE".to_owned());
    let truncate = props.get("truncate") == Some(&JsValue::Bool(true));
    let mut fields = layer.clone();
    let named = fields.get("name").and_then(|value| match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    });
    let (name, auto_rename) = match named {
        Some(name) => (name, false),
        None => {
            let trimmed = js_trim(&text).to_owned();
            if trimmed.is_empty() {
                ("Shape with text".to_owned(), true)
            } else {
                (trimmed, true)
            }
        }
    };
    fields.insert("name", JsValue::String(name.encode_utf16().collect()));
    fields.insert("autoRename", JsValue::Bool(auto_rename));
    fields.insert(
        "shapeWithTextType",
        JsValue::String(kind.encode_utf16().collect()),
    );
    fields.insert("shapeTruncates", JsValue::Bool(truncate));
    let shape =
        graph.create_shape_with_text(parent_id, &patch_of(&fields)?, &text_patch(&text)?)?;
    let label_id = graph
        .node(&shape)
        .and_then(|shape| crate::shapes::label(graph, shape))
        .and_then(|label| label.id.value().cloned());
    if let Some(label_id) = label_id
        && let Some(label) = graph.node(&label_id).cloned()
    {
        let text_size = text_prop(&props, "textSize");
        let typeface = text_prop(&props, "typeface");
        if let Some(fields) =
            fig_jam_text_fields(&label, text_size.as_deref(), typeface.as_deref())?
            && !fields.0.is_empty()
        {
            graph.update_node(&label_id, fields)?;
        }
    }
    Ok(shape)
}

/// `CONNECTOR_SIDE`, `CONNECTOR_LINE` and `STROKE_CAP` for a connector's props.
const CONNECTOR_SIDES: [&str; 6] = ["AUTO", "TOP", "RIGHT", "BOTTOM", "LEFT", "CENTER"];
const CONNECTOR_LINES: [&str; 3] = ["ELBOWED", "STRAIGHT", "CURVED"];
const CONNECTOR_CAPS: [&str; 8] = [
    "NONE",
    "ROUND",
    "SQUARE",
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
];

/// A connector end: a layer name, a `ref()` handle, or a point in the parent.
fn connector_end(value: Option<&JsValue>) -> Option<JsValue> {
    let value = value?;
    match value {
        JsValue::String(_) => Some(value.clone()),
        object if crate::refs::layer_ref_of(object).is_some() => Some(object.clone()),
        JsValue::Object(object) => {
            let x = number_of(object.get("x"))?;
            let y = number_of(object.get("y"))?;
            let mut end = JsObject::new();
            end.insert("x", JsValue::Number(x));
            end.insert("y", JsValue::Number(y));
            Some(JsValue::Object(end))
        }
        _ => None,
    }
}

/// `readElementProps(ownLayerPropsSchema, props)`: the layer props every element shares.
pub fn read_own_layer_props(props: &JsValue) -> JsObject {
    let source = object_of(props).cloned().unwrap_or_default();
    let mut out = JsObject::new();
    if let Some(name) = text_of(source.get("name")) {
        out.insert("name", JsValue::String(name.0));
    }
    if let Some(value) = source
        .get("key")
        .filter(|value| !matches!(value, JsValue::Undefined))
    {
        out.insert("key", value.clone());
    }
    if let Some(visible) = bool_of(source.get("visible")) {
        out.insert("visible", JsValue::Bool(visible));
    }
    if let Some(opacity) = number_of(source.get("opacity")) {
        out.insert("opacity", JsValue::Number(opacity));
    }
    out
}

/// `readElementProps(connectorPropsSchema, props)`: the connector props that fit, parsed.
pub fn read_connector_props(props: &JsValue) -> JsObject {
    let source = object_of(props).cloned().unwrap_or_default();
    let mut out = JsObject::new();
    if let Some(name) = text_of(source.get("name")) {
        out.insert("name", JsValue::String(name.0));
    }
    if let Some(value) = source
        .get("key")
        .filter(|value| !matches!(value, JsValue::Undefined))
    {
        out.insert("key", value.clone());
    }
    if let Some(visible) = bool_of(source.get("visible")) {
        out.insert("visible", JsValue::Bool(visible));
    }
    if let Some(opacity) = number_of(source.get("opacity")) {
        out.insert("opacity", JsValue::Number(opacity));
    }
    if let Some(x) = number_of(source.get("x")) {
        out.insert("x", JsValue::Number(x));
    }
    if let Some(y) = number_of(source.get("y")) {
        out.insert("y", JsValue::Number(y));
    }
    if let Some(JsValue::String(units)) = source.get("position")
        && String::from_utf16_lossy(units) == "absolute"
    {
        out.insert("position", JsValue::String(units.clone()));
    }
    if let Some(from) = connector_end(source.get("from")) {
        out.insert("from", from);
    }
    if let Some(to) = connector_end(source.get("to")) {
        out.insert("to", to);
    }
    if let Some(side) = enum_upper(source.get("fromSide"), &CONNECTOR_SIDES) {
        out.insert("fromSide", JsValue::String(side.0));
    }
    if let Some(side) = enum_upper(source.get("toSide"), &CONNECTOR_SIDES) {
        out.insert("toSide", JsValue::String(side.0));
    }
    if let Some(line) = enum_upper(source.get("line"), &CONNECTOR_LINES) {
        out.insert("line", JsValue::String(line.0));
    }
    if let Some(cap) = enum_upper(source.get("startCap"), &CONNECTOR_CAPS) {
        out.insert("startCap", JsValue::String(cap.0));
    }
    if let Some(cap) = enum_upper(source.get("endCap"), &CONNECTOR_CAPS) {
        out.insert("endCap", JsValue::String(cap.0));
    }
    if let Some(stroke) = color_prop(source.get("stroke")) {
        out.insert("stroke", stroke);
    }
    if let Some(width) = number_of(source.get("strokeWidth")).filter(|value| *value > 0.0) {
        out.insert("strokeWidth", JsValue::Number(width));
    }
    if let Some(dash) = numbers_array(source.get("dashPattern")) {
        out.insert("dashPattern", dash);
    }
    out
}

fn text_prop_of(props: &JsObject, key: &str) -> Option<String> {
    text_prop(props, key)
}

fn color_values(value: &JsValue) -> Option<[f64; 4]> {
    let object = object_of(value)?;
    let channel = |key: &str| match object.get(key) {
        Some(JsValue::Number(number)) => Some(*number),
        _ => None,
    };
    Some([channel("r")?, channel("g")?, channel("b")?, channel("a")?])
}

/// `connectorStroke()`'s own values, kept in one place: FigJam's grey line at weight 4.
const CONNECTOR_STROKE_WEIGHT: f64 = 4.0;
const CONNECTOR_GREY: f64 = 117.0 / 255.0;

/// `renderConnectorNode(graph, tree, parentId, layer)`.
///
/// # Errors
/// A graph write's error.
pub fn render_connector_node(
    graph: &mut Graph,
    tree: &TreeNode,
    parent_id: &JsString,
    layer: &JsObject,
) -> Result<JsString, String> {
    let props = read_connector_props(&tree.props);
    let parent_layout = graph
        .node(parent_id)
        .and_then(|node| node.layout_mode.value().copied())
        .map_or_else(
            || JsString::from("NONE"),
            |mode| JsString::from(mode.as_str()),
        );
    let mut fields = layer.clone();
    if parent_layout.0 != "NONE".encode_utf16().collect::<Vec<u16>>() {
        fields.insert(
            "layoutPositioning",
            JsValue::String("ABSOLUTE".encode_utf16().collect()),
        );
    }
    let line_type = text_prop_of(&props, "line").and_then(|line| {
        scene_graph::types::ConnectorLineType::from_units(
            &line.encode_utf16().collect::<Vec<u16>>(),
        )
    });
    let start_cap = Some(
        text_prop_of(&props, "startCap")
            .and_then(|cap| {
                scene_graph::types::StrokeCap::from_units(&cap.encode_utf16().collect::<Vec<u16>>())
            })
            .unwrap_or(scene_graph::types::StrokeCap::None),
    );
    let end_cap = Some(
        text_prop_of(&props, "endCap")
            .and_then(|cap| {
                scene_graph::types::StrokeCap::from_units(&cap.encode_utf16().collect::<Vec<u16>>())
            })
            .unwrap_or(scene_graph::types::StrokeCap::ArrowLines),
    );
    let text = plain_text_of(tree);
    let endpoint = || scene_graph::types::ConnectorEndpoint {
        magnet: scene_graph::types::ConnectorMagnet::None,
        node_id: None,
        position: scene_graph::types::Vector { x: 0.0, y: 0.0 },
    };
    let connector = graph.create_connector(
        parent_id,
        endpoint(),
        endpoint(),
        line_type,
        start_cap,
        end_cap,
        Some(&JsString(text.encode_utf16().collect())),
        patch_of(&fields)?,
    )?;
    let sublayers = graph
        .node(&connector)
        .and_then(|node| graph.connector_sublayers(node));
    if let Some(sublayers) = sublayers
        && let Some(line) = graph.node(&sublayers.line).cloned()
    {
        let existing = line
            .strokes
            .value()
            .and_then(|strokes| strokes.first())
            .cloned();
        let default_color = Color {
            r: CONNECTOR_GREY,
            g: CONNECTOR_GREY,
            b: CONNECTOR_GREY,
            a: 1.0,
        };
        let color = props
            .get("stroke")
            .and_then(color_values)
            .or_else(|| {
                existing.as_ref().map(|stroke| {
                    let color = &stroke.color;
                    [color.r, color.g, color.b, color.a]
                })
            })
            .unwrap_or([
                default_color.r,
                default_color.g,
                default_color.b,
                default_color.a,
            ]);
        let weight = number_of(props.get("strokeWidth"))
            .or_else(|| existing.as_ref().map(|stroke| stroke.weight))
            .unwrap_or(CONNECTOR_STROKE_WEIGHT);
        let dash = props
            .get("dashPattern")
            .and_then(|value| match value {
                JsValue::Array(items) => Some(items.clone()),
                _ => None,
            })
            .or_else(|| {
                line.dash_pattern.value().cloned().map(|pattern| {
                    pattern
                        .into_iter()
                        .map(JsValue::Number)
                        .collect::<Vec<JsValue>>()
                })
            })
            .unwrap_or_default();
        let mut stroke = JsObject::new();
        stroke.insert("type", JsValue::String("SOLID".encode_utf16().collect()));
        stroke.insert(
            "color",
            color_object(&Color {
                r: color[0],
                g: color[1],
                b: color[2],
                a: color[3],
            }),
        );
        stroke.insert("opacity", JsValue::Number(1.0));
        stroke.insert("visible", JsValue::Bool(true));
        stroke.insert("weight", JsValue::Number(weight));
        stroke.insert("align", JsValue::String("CENTER".encode_utf16().collect()));
        stroke.insert("cap", JsValue::String("ROUND".encode_utf16().collect()));
        stroke.insert("join", JsValue::String("ROUND".encode_utf16().collect()));
        stroke.insert("dashPattern", JsValue::Array(dash.clone()));
        let mut patch_fields = JsObject::new();
        patch_fields.insert("strokes", JsValue::Array(vec![JsValue::Object(stroke)]));
        patch_fields.insert("strokeWeight", JsValue::Number(weight));
        patch_fields.insert("dashPattern", JsValue::Array(dash));
        graph.update_node(&sublayers.line, patch_of(&patch_fields)?)?;
    }
    Ok(connector)
}

/// `layersUnder(graph, rootIds)`: each root and its descendants, skipping a generated frame's
/// children.
fn layers_under(graph: &Graph, root_ids: &[JsString], out: &mut Vec<JsString>) {
    for id in root_ids {
        collect_layers(graph, id, out);
    }
}

fn collect_layers(graph: &Graph, id: &JsString, out: &mut Vec<JsString>) {
    let Some(node) = graph.node(id) else {
        return;
    };
    out.push(id.clone());
    let generated = matches!(
        node.type_.value().map(|kind| kind.as_str()),
        Some("SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR")
    );
    if generated {
        return;
    }
    for child in node.child_ids.value().cloned().unwrap_or_default() {
        collect_layers(graph, &child, out);
    }
}

fn endpoint_source(prop: &str, value: &JsValue) -> String {
    if crate::refs::layer_ref_of(value).is_some() {
        return format!("{prop}={{ref}}");
    }
    let text = js_value::ops::to_js_string(value).unwrap_or_default();
    format!("{prop}=\"{}\"", String::from_utf16_lossy(&text))
}

fn magnet_for(props: &JsObject, key: &str, straight: bool) -> scene_graph::types::ConnectorMagnet {
    let name = if straight {
        Some("CENTER".to_owned())
    } else {
        text_prop_of(props, key)
    };
    name.and_then(|name| {
        scene_graph::types::ConnectorMagnet::from_units(&name.encode_utf16().collect::<Vec<u16>>())
    })
    .unwrap_or(scene_graph::types::ConnectorMagnet::Auto)
}

/// `resolveConnectorEnds(graph, rootIds, connectors, refs)`: binds each connector's ends and
/// returns the warnings.
pub fn resolve_connector_ends(
    graph: &mut Graph,
    root_ids: &[JsString],
    connectors: &[(JsString, TreeNode)],
    refs: &crate::refs::LayerRefs,
) -> Result<Vec<String>, String> {
    if connectors.is_empty() {
        return Ok(Vec::new());
    }
    let mut layer_ids: Vec<JsString> = Vec::new();
    layers_under(graph, root_ids, &mut layer_ids);
    let mut named: Vec<(String, Vec<JsString>)> = Vec::new();
    for id in &layer_ids {
        let Some(layer) = graph.node(id) else {
            continue;
        };
        if layer.type_.value().map(|kind| kind.as_str()) == Some("CONNECTOR") {
            continue;
        }
        let name = layer
            .name
            .value()
            .map_or_else(String::new, |name| String::from_utf16_lossy(&name.0));
        match named.iter_mut().find(|(known, _)| *known == name) {
            Some((_, ids)) => ids.push(id.clone()),
            None => named.push((name, vec![id.clone()])),
        }
    }
    let mut warnings = Vec::new();
    for (node_id, tree) in connectors {
        let Some(node) = graph.node(node_id).cloned() else {
            continue;
        };
        let props = read_connector_props(&tree.props);
        let straight = node
            .connector_line_type
            .value()
            .is_some_and(|kind| kind.as_str() == "STRAIGHT");
        let mut patch: Vec<NodeField> = Vec::new();
        for (prop, side_key, field) in [("from", "fromSide", true), ("to", "toSide", false)] {
            // An end the schema could not read (an unknown object, a missing prop) is
            // `undefined` in the original, and it still reports that it names no layer.
            let value = props.get(prop).cloned().unwrap_or(JsValue::Undefined);
            let mut id: Option<JsString> = None;
            if crate::refs::layer_ref_of(&value).is_some() {
                id = refs.layer_of(&value);
            } else if let JsValue::Object(object) = &value {
                let x = number_of(object.get("x")).unwrap_or(0.0);
                let y = number_of(object.get("y")).unwrap_or(0.0);
                let endpoint = scene_graph::types::ConnectorEndpoint {
                    magnet: scene_graph::types::ConnectorMagnet::None,
                    node_id: None,
                    position: scene_graph::types::Vector { x, y },
                };
                patch.push(if field {
                    NodeField::Connectorstart(Slot::Value(Some(endpoint)))
                } else {
                    NodeField::Connectorend(Slot::Value(Some(endpoint)))
                });
                continue;
            } else if let JsValue::String(units) = &value {
                let name = String::from_utf16_lossy(units);
                let ids = named
                    .iter()
                    .find(|(known, _)| *known == name)
                    .map(|(_, ids)| ids.clone())
                    .unwrap_or_default();
                if ids.len() > 1 {
                    warnings.push(format!(
                        "<Connector> {} names {} layers and joins the first; mark the one to join with ref().",
                        endpoint_source(prop, &value),
                        ids.len()
                    ));
                }
                id = ids.first().cloned();
            }
            let Some(id) = id else {
                let written = object_of(&tree.props)
                    .and_then(|props| props.get(prop))
                    .cloned()
                    .unwrap_or(JsValue::Undefined);
                let missing = if crate::refs::layer_ref_of(&written).is_some() {
                    "refers to no layer"
                } else {
                    "names no layer"
                };
                warnings.push(format!(
                    "<Connector> {} {missing}.",
                    endpoint_source(prop, &written)
                ));
                continue;
            };
            let endpoint = scene_graph::types::ConnectorEndpoint {
                magnet: magnet_for(&props, side_key, straight),
                node_id: Some(id),
                position: scene_graph::types::Vector { x: 0.0, y: 0.0 },
            };
            patch.push(if field {
                NodeField::Connectorstart(Slot::Value(Some(endpoint)))
            } else {
                NodeField::Connectorend(Slot::Value(Some(endpoint)))
            });
        }
        if !patch.is_empty() {
            graph.update_node(node_id, NodePatch(patch))?;
        }
    }
    Ok(warnings)
}
