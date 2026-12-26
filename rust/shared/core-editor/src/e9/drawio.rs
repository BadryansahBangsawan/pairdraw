//! Reading a draw.io file into layers: `io/formats/drawio/` (`drawioToSceneGraph`, `PageBuilder`,
//! `edges.ts`, `label.ts`, `paint.ts`, `shapes.ts`) on the Rust graph, and the driver's
//! `drawioRead` operation (`rust/parity/core-engine/e9.ts`).
//!
//! The file crosses as JSON, the shape `drawio-read`'s `parse_draw_io_file` returns.

use std::collections::{HashMap, HashSet};

use core_drawio_style::{dash_of, is_known_shape, label_format, line_color};
use emit::js;
use html_dom::Node;
use js_json::Json;
use scene_graph::matrix::{self, Mat3};
use scene_graph::scene::Graph;
use scene_graph::scene::connectors::{Pt, place_connector_label};
use scene_graph::scene::coordinate::{Bounds, Placement};
use scene_graph::types::{
    ConnectorEndpoint, ConnectorLabelPosition, ConnectorLabelPositionOffAxis,
    ConnectorLabelPositionSection, ConnectorLineType, ConnectorMagnet, DrawIoEdgeSource, Field,
    JsString, NodePatch, Record, SceneNode, Slot, StrokeCap, Vector, decode_node_patch,
};
use serde_json::{Map, Value, json};
use sg_script::read::{field, invalid, text};
use sg_script::{Op, Script};

use crate::R;

const DEFAULT_FONT_FAMILY: &str = "Inter";
const DEFAULT_FONT_SIZE: f64 = 12.0;

fn json_patch(value: &Value) -> R<NodePatch> {
    decode_node_patch(&value.to_string())
}

fn object(entries: Vec<(&str, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in entries {
        map.insert(key.to_owned(), value);
    }
    Value::Object(map)
}

fn key(id: &str) -> JsString {
    JsString(id.encode_utf16().collect())
}

fn id_text(id: &JsString) -> String {
    String::from_utf16_lossy(&id.0)
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key)
}

fn text_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    get(value, key).and_then(Value::as_str)
}

fn number_of(value: &Value, key: &str) -> f64 {
    get(value, key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn style_values(style: &Value) -> Option<&Map<String, Value>> {
    get(style, "values")?.as_object()
}

fn style_value<'a>(style: &'a Value, key: &str) -> Option<&'a str> {
    style_values(style)?.get(key)?.as_str()
}

fn style_flag(style: &Value, key: &str) -> bool {
    style_value(style, key) == Some("1")
}

/// `Number(text)`, for a style value.
fn js_number(text: Option<&str>) -> f64 {
    let Some(text) = text else {
        return 0.0;
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    match trimmed {
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => trimmed.parse::<f64>().unwrap_or(f64::NAN),
    }
}

/// `Number.parseFloat(style.values[key] ?? '')`: NaN for anything that does not start a number.
fn style_float(style: &Value, key: &str) -> f64 {
    let Some(value) = style_value(style, key) else {
        return f64::NAN;
    };
    drawio_read::parse_float(&units(value))
}

/// `styleNumber(style, key, fallback)` (`packages/drawio/src/style.ts:25`).
fn style_number(style: &Value, key: &str, fallback: f64) -> f64 {
    let value = style_float(style, key);
    if value.is_finite() { value } else { fallback }
}

fn black() -> Value {
    json!({ "r": 0.0, "g": 0.0, "b": 0.0, "a": 1.0 })
}

fn white() -> Value {
    json!({ "r": 1.0, "g": 1.0, "b": 1.0, "a": 1.0 })
}

/// `styleColor(style, key, fallback)` (`paint.ts:19`).
fn style_color(style: &Value, key: &str, fallback: Option<Value>) -> R<Option<Value>> {
    let Some(value) = style_value(style, key) else {
        return Ok(fallback);
    };
    if value == "default" {
        return Ok(fallback);
    }
    if value == "none" {
        return Ok(None);
    }
    let parsed = sg_color::try_parse_color(value.to_owned(), None)?;
    Ok(Some(
        parsed.unwrap_or_else(|| fallback.unwrap_or_else(black)),
    ))
}

fn opacity(style: &Value, key: &str) -> f64 {
    (style_number(style, key, 100.0) / 100.0).clamp(0.0, 1.0)
}

fn solid(color: &Value, alpha: f64) -> Value {
    json!({
        "type": "SOLID",
        "color": color,
        "opacity": alpha,
        "visible": true,
    })
}

fn shape_paint(style: &Value) -> R<Value> {
    let fill = style_color(style, "fillColor", Some(white()))?;
    let stroke = style_color(style, "strokeColor", Some(black()))?;
    let weight = style_number(style, "strokeWidth", 1.0);
    let dash = dash_of(style.clone(), weight)?;
    let strokes = match &stroke {
        Some(color) => {
            let mut paint = solid(color, opacity(style, "strokeOpacity"));
            paint["weight"] = json!(weight);
            paint["align"] = json!("CENTER");
            paint["dashPattern"] = dash.clone();
            Value::Array(vec![paint])
        }
        None => Value::Array(Vec::new()),
    };
    Ok(json!({
        "fills": match &fill {
            Some(color) => Value::Array(vec![solid(color, opacity(style, "fillOpacity"))]),
            None => Value::Array(Vec::new()),
        },
        "strokes": strokes,
        "strokeWeight": weight,
        "strokeAlign": "CENTER",
        "dashPattern": dash,
        "opacity": opacity(style, "opacity"),
    }))
}

/// How a stretch of a label looks (`LabelFormat` in `label.ts:10`).
#[derive(Clone, Debug)]
struct LabelFormat {
    bold: bool,
    italic: bool,
    underline: bool,
    size: f64,
    color: Value,
    family: String,
}

fn label_format_of(style: &Value) -> R<LabelFormat> {
    let value = label_format(style.clone())?;
    let color = get(&value, "color").cloned().unwrap_or_else(black);
    Ok(LabelFormat {
        bold: get(&value, "bold")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        italic: get(&value, "italic")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        underline: get(&value, "underline")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        size: get(&value, "size")
            .and_then(Value::as_f64)
            .unwrap_or(DEFAULT_FONT_SIZE),
        color,
        family: text_of(&value, "family")
            .unwrap_or(DEFAULT_FONT_FAMILY)
            .to_owned(),
    })
}

fn horizontal(value: Option<&str>) -> &'static str {
    match value {
        Some("left") => "LEFT",
        Some("right") => "RIGHT",
        _ => "CENTER",
    }
}

fn vertical(value: Option<&str>) -> &'static str {
    match value {
        Some("top") => "TOP",
        Some("bottom") => "BOTTOM",
        _ => "CENTER",
    }
}

/// `labelFields(style, format)` (`paint.ts:113`).
fn label_fields(style: &Value, format: &LabelFormat) -> Value {
    json!({
        "fontFamily": format.family,
        "fontWeight": if format.bold { 700.0 } else { 400.0 },
        "italic": format.italic,
        "fontSize": format.size,
        "textDecoration": if format.underline { "UNDERLINE" } else { "NONE" },
        "fills": [solid(&format.color, 1.0)],
        "textAlignHorizontal": horizontal(style_value(style, "align")),
        "textAlignVertical": vertical(style_value(style, "verticalAlign")),
    })
}

// --- label.ts ----------------------------------------------------------------------------------

const BLOCK_TAGS: [&str; 10] = ["div", "p", "li", "tr", "h1", "h2", "h3", "h4", "h5", "h6"];
const SPACE_KEEPING: [&str; 3] = ["pre", "pre-wrap", "break-spaces"];

fn attribute<'a>(element: &'a html_dom::Element, name: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

/// The CSS declarations of an inline `style`, by property.
fn declarations(css: &str) -> Map<String, Value> {
    let mut result = Map::new();
    for part in css.split(';') {
        if let Some(colon) = part.find(':')
            && colon > 0
        {
            result.insert(
                part[..colon].trim().to_lowercase(),
                Value::String(part[colon + 1..].trim().to_owned()),
            );
        }
    }
    result
}

fn declaration<'a>(css: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    css.get(key).and_then(Value::as_str)
}

/// `Number.parseInt(text, 10)`.
fn parse_int(text: &str) -> f64 {
    let trimmed = text.trim_start();
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    let negative = bytes.first() == Some(&b'-');
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        i = 1;
    }
    let digits = bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return f64::NAN;
    }
    let value: f64 = trimmed[i..i + digits].parse().unwrap_or(f64::NAN);
    if negative { -value } else { value }
}

fn tag_format(element: &html_dom::Element, format: &LabelFormat) -> LabelFormat {
    let mut next = format.clone();
    let tag = element.tag.as_str();
    if tag == "b" || tag == "strong" {
        next.bold = true;
    }
    if tag == "i" || tag == "em" {
        next.italic = true;
    }
    if tag == "u" {
        next.underline = true;
    }
    if tag == "font" {
        if let Some(parsed) =
            sg_color::try_parse_color(attribute(element, "color").unwrap_or("").to_owned(), None)
                .ok()
                .flatten()
        {
            next.color = parsed;
        }
        if let Some(family) =
            sg_css::parse_css_font_family(attribute(element, "face").map(str::to_owned))
                .ok()
                .flatten()
        {
            next.family = family;
        }
    }
    next
}

fn css_format(css: &Map<String, Value>, format: &LabelFormat) -> LabelFormat {
    let mut next = format.clone();
    let size = declaration(css, "font-size").unwrap_or("");
    if let Some(px) = size.strip_suffix("px") {
        let value = drawio_read::parse_float(&units(px));
        if value.is_finite() {
            next.size = value;
        }
    }
    if let Ok(Some(parsed)) =
        sg_color::try_parse_color(declaration(css, "color").unwrap_or("").to_owned(), None)
    {
        next.color = parsed;
    }
    if let Some(weight) = declaration(css, "font-weight") {
        next.bold = weight == "bold" || parse_int(weight) >= 600.0;
    }
    if let Some(style) = declaration(css, "font-style") {
        next.italic = style == "italic";
    }
    if let Some(decoration) =
        declaration(css, "text-decoration").or_else(|| declaration(css, "text-decoration-line"))
    {
        next.underline = decoration.contains("underline");
    }
    if let Ok(Some(family)) =
        sg_css::parse_css_font_family(declaration(css, "font-family").map(str::to_owned))
    {
        next.family = family;
    }
    next
}

fn format_of(element: &html_dom::Element, format: &LabelFormat) -> LabelFormat {
    let css = declarations(attribute(element, "style").unwrap_or(""));
    css_format(&css, &tag_format(element, format))
}

fn color_field(color: &Value, key: &str) -> f64 {
    get(color, key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// `override(format, base)`: what a stretch's format changes from the cell's.
fn override_style(format: &LabelFormat, base: &LabelFormat) -> Option<Value> {
    let mut style = Map::new();
    if format.bold != base.bold {
        style.insert(
            "fontWeight".into(),
            json!(if format.bold { 700.0 } else { 400.0 }),
        );
    }
    if format.italic != base.italic {
        style.insert("italic".into(), json!(format.italic));
    }
    if format.underline != base.underline {
        style.insert(
            "textDecoration".into(),
            json!(if format.underline {
                "UNDERLINE"
            } else {
                "NONE"
            }),
        );
    }
    if format.size != base.size {
        style.insert("fontSize".into(), json!(format.size));
    }
    if format.family != base.family {
        style.insert("fontFamily".into(), json!(format.family));
    }
    let (r, g, b, a) = (
        color_field(&format.color, "r"),
        color_field(&format.color, "g"),
        color_field(&format.color, "b"),
        color_field(&format.color, "a"),
    );
    let (cr, cg, cb, ca) = (
        color_field(&base.color, "r"),
        color_field(&base.color, "g"),
        color_field(&base.color, "b"),
        color_field(&base.color, "a"),
    );
    if r != cr || g != cg || b != cb || a != ca {
        style.insert(
            "fills".into(),
            Value::Array(vec![solid(&format.color, 1.0)]),
        );
    }
    (!style.is_empty()).then_some(Value::Object(style))
}

fn keeps_spaces(element: &html_dom::Element, inherited: bool) -> bool {
    let css = declarations(attribute(element, "style").unwrap_or(""));
    match declaration(&css, "white-space") {
        Some(value) => SPACE_KEEPING.contains(&value),
        None => inherited,
    }
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// A cell's label as text and style runs (`readLabel`, `label.ts:150`).
struct Label {
    /// Lone surrogates, which no Rust `String` holds, stand here as private-use characters.
    text: String,
    runs: Vec<Value>,
    /// Where the private-use characters standing for the surrogates from U+D800 start.
    stand_ins: Option<u16>,
}

impl Label {
    /// `text`, or a name made from it, as the JS string it is.
    fn json(&self, text: &str) -> Value {
        let Some(base) = self.stand_ins else {
            return json!(text);
        };
        let units: Vec<u16> = text
            .encode_utf16()
            .map(|u| match u.checked_sub(base) {
                Some(at) if at < SURROGATES => 0xD800 + at,
                _ => u,
            })
            .collect();
        js::utf16_string(&units)
    }
}

/// How many surrogates there are.
const SURROGATES: u16 = 0x800;

/// A label's value with its lone surrogates as private-use characters, one code unit each as
/// before, from a block the value itself does not use.
fn label_value(value: &Value) -> (String, Option<u16>) {
    let units = js::string_units(value).unwrap_or_default();
    if let Ok(text) = String::from_utf16(&units) {
        return (text, None);
    }
    let base = [0xE000, 0xE800, 0xF000]
        .into_iter()
        .find(|&base| !units.iter().any(|u| (base..base + SURROGATES).contains(u)))
        .unwrap_or(0xE000);
    let text = char::decode_utf16(units)
        .map(|c| {
            c.unwrap_or_else(|lone| {
                let unit = lone.unpaired_surrogate() - 0xD800 + base;
                char::from_u32(unit.into()).unwrap_or(char::REPLACEMENT_CHARACTER)
            })
        })
        .collect();
    (text, Some(base))
}

fn read_label(value: &str, html: bool, base: &LabelFormat) -> Label {
    if !html {
        return Label {
            text: value.to_owned(),
            runs: Vec::new(),
            stand_ins: None,
        };
    }
    let mut text: Vec<u16> = Vec::new();
    let mut runs: Vec<(usize, usize, Value)> = Vec::new();
    fn line_break(text: &mut Vec<u16>) {
        if !text.is_empty() && text.last() != Some(&('\n' as u16)) {
            text.push('\n' as u16);
        }
    }
    fn visit(
        node: &Node,
        format: &LabelFormat,
        pre: bool,
        base: &LabelFormat,
        text: &mut Vec<u16>,
        runs: &mut Vec<(usize, usize, Value)>,
    ) {
        match node {
            Node::Text(value) => {
                let piece: String = if pre {
                    value.clone()
                } else {
                    let mut out = String::new();
                    let mut in_space = false;
                    for c in value.chars() {
                        if is_space(c) {
                            if !in_space {
                                out.push(' ');
                                in_space = true;
                            }
                        } else {
                            out.push(c);
                            in_space = false;
                        }
                    }
                    out
                };
                let start = text.len();
                let trimmed = !pre
                    && (start == 0
                        || text.last() == Some(&('\n' as u16))
                        || text.last() == Some(&(' ' as u16)));
                let piece = if trimmed {
                    piece.strip_prefix(' ').unwrap_or(&piece).to_owned()
                } else {
                    piece
                };
                if piece.is_empty() {
                    return;
                }
                let style = override_style(format, base);
                let encoded: Vec<u16> = piece.encode_utf16().collect();
                let length = encoded.len();
                if let Some(style) = style {
                    runs.push((start, length, style));
                }
                text.extend(encoded);
            }
            Node::Element(element) => {
                if element.tag == "br" {
                    text.push('\n' as u16);
                    return;
                }
                let block = BLOCK_TAGS.contains(&element.tag.as_str());
                if block {
                    line_break(text);
                }
                let inner = format_of(element, format);
                let keeps = keeps_spaces(element, pre);
                for child in &element.children {
                    visit(child, &inner, keeps, base, text, runs);
                }
                if block {
                    line_break(text);
                }
            }
            _ => {}
        }
    }
    for node in html_dom::parse_fragment_nodes(value) {
        visit(&node, base, false, base, &mut text, &mut runs);
    }
    while text
        .last()
        .is_some_and(|&u| u == ' ' as u16 || u == '\n' as u16)
    {
        text.pop();
    }
    let total = text.len();
    let runs = runs
        .into_iter()
        .filter_map(|(start, length, style)| {
            let clipped = std::cmp::min(length, total.saturating_sub(start));
            (clipped > 0).then(|| json!({ "start": start, "length": clipped, "style": style }))
        })
        .collect();
    Label {
        text: String::from_utf16_lossy(&text),
        runs,
        stand_ins: None,
    }
}

// --- shapes.ts ---------------------------------------------------------------------------------

enum VertexKind {
    Shape {
        shape: String,
        rotation: f64,
        stencil: bool,
    },
    Text,
    Frame,
    Section,
    Rectangle,
    Ellipse,
    Group,
}

fn shape_name_of(style: &Value) -> String {
    let value =
        core_drawio_style::shape_name(style.clone()).unwrap_or(Value::String("rectangle".into()));
    value.as_str().unwrap_or("rectangle").to_owned()
}

fn direction_turn(direction: &str) -> f64 {
    match direction {
        "north" => 90.0,
        "west" => 180.0,
        "south" => -90.0,
        _ => 0.0,
    }
}

fn vertex_kind(style: &Value, has_children: bool) -> VertexKind {
    let name = shape_name_of(style);
    if name == "text" {
        return VertexKind::Text;
    }
    match style_value(style, "pairdrawType") {
        Some("RECTANGLE") => return VertexKind::Rectangle,
        Some("ELLIPSE") => return VertexKind::Ellipse,
        _ => {}
    }
    if name == "swimlane" {
        return VertexKind::Section;
    }
    if name == "group" {
        return VertexKind::Group;
    }
    if style_flag(style, "container") {
        return VertexKind::Frame;
    }
    if has_children && !is_known_shape(&name) {
        return VertexKind::Group;
    }
    let shape = core_drawio_style::shape_with_text_type(&name).unwrap_or("SQUARE");
    let direction = style_value(style, "direction").unwrap_or("east");
    let mut rotation = 0.0;
    let mut shape = shape.to_owned();
    if shape == "TRIANGLE_UP" && name == "triangle" {
        rotation = 90.0 - direction_turn(direction);
        if rotation == 180.0 {
            shape = "TRIANGLE_DOWN".to_owned();
            rotation = 0.0;
        }
    } else if shape == "ARROW_RIGHT" && direction == "west" {
        shape = "ARROW_LEFT".to_owned();
    } else if shape == "PARALLELOGRAM_RIGHT" && style_value(style, "flipH") == Some("1") {
        shape = "PARALLELOGRAM_LEFT".to_owned();
    } else if shape == "SQUARE" && style_flag(style, "rounded") {
        shape = "ROUNDED_RECTANGLE".to_owned();
    }
    VertexKind::Shape {
        shape,
        rotation,
        stencil: !is_known_shape(&name),
    }
}

// --- index.ts ----------------------------------------------------------------------------------

fn placement_of(style: &Value, own_flip_h: bool) -> (bool, bool, f64) {
    let flip_x = style_flag(style, "flipH") && !own_flip_h;
    let flip_y = style_flag(style, "flipV");
    let turn = js_number(style_value(style, "rotation"));
    let turn = if turn == 0.0 || turn.is_nan() {
        0.0
    } else {
        turn
    };
    (
        flip_x,
        flip_y,
        if flip_x == flip_y || turn == 0.0 {
            turn
        } else {
            -turn
        },
    )
}

fn placement_matrix(
    width: f64,
    height: f64,
    rotation: f64,
    flip_x: bool,
    flip_y: bool,
    x: f64,
    y: f64,
) -> Mat3 {
    Placement {
        rotation,
        flip_x,
        flip_y,
        width,
        height,
        line: false,
    }
    .local_matrix(x, y)
}

fn local_placement(
    parent_world: &Mat3,
    parent_origin: (f64, f64),
    kind: &str,
    r#box: Bounds,
    own: (bool, bool, f64),
) -> Value {
    let (flip_x, flip_y, rotation) = own;
    let plain = || {
        object(vec![
            ("x", json!(r#box.x)),
            ("y", json!(r#box.y)),
            ("rotation", json!(rotation)),
            ("flipX", json!(flip_x)),
            ("flipY", json!(flip_y)),
        ])
    };
    let _ = kind;
    if matrix::is_translation_only(parent_world) {
        return plain();
    }
    let page_x = parent_origin.0 + r#box.x;
    let page_y = parent_origin.1 + r#box.y;
    let world = placement_matrix(
        r#box.width,
        r#box.height,
        rotation,
        flip_x,
        flip_y,
        page_x,
        page_y,
    );
    let Some(parent_inverse) = matrix::invert(parent_world) else {
        return plain();
    };
    let local = matrix::multiply(&parent_inverse, &world);
    let (a, b, c, d) = (local[0], local[1], local[3], local[4]);
    let det = a * d - b * c;
    let parent_det = parent_world[0] * parent_world[4] - parent_world[1] * parent_world[3];
    let (mut flip_x_out, mut flip_y_out) = (false, false);
    if det < 0.0 {
        if flip_y && !flip_x && parent_det > 0.0 {
            flip_y_out = true;
        } else {
            flip_x_out = true;
        }
    } else if flip_x && flip_y && parent_det > 0.0 {
        flip_x_out = true;
        flip_y_out = true;
    }
    let sx = if flip_x_out { -1.0 } else { 1.0 };
    let sy = if flip_y_out { -1.0 } else { 1.0 };
    let mut rotation_out = (sy * c).atan2(sx * a) * 180.0 / std::f64::consts::PI;
    if rotation_out.abs() < 1e-9 {
        rotation_out = 0.0;
    }
    let origin = placement_matrix(
        r#box.width,
        r#box.height,
        rotation_out,
        flip_x_out,
        flip_y_out,
        0.0,
        0.0,
    );
    object(vec![
        ("x", json!(local[2] - origin[2])),
        ("y", json!(local[5] - origin[5])),
        ("rotation", json!(rotation_out)),
        ("flipX", json!(flip_x_out)),
        ("flipY", json!(flip_y_out)),
    ])
}

fn name_of(text: &str, fallback: &str) -> String {
    let first = text.split('\n').next().unwrap_or("").trim();
    if first.is_empty() {
        fallback.to_owned()
    } else {
        first.to_owned()
    }
}

fn has_bad_percent(value: &str) -> bool {
    let bytes = value.as_bytes();
    for (i, c) in value.char_indices() {
        if c == '%' {
            let hex = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_hexdigit);
            if !(hex(i + 1) && hex(i + 2)) {
                return true;
            }
        }
    }
    false
}

fn written_name(style: &Value) -> Option<String> {
    let value = style_value(style, "pairdrawName")?;
    if has_bad_percent(value) {
        return None;
    }
    Some(drawio_read::percent_decoded(value))
}

fn layer_name(style: &Value, text: &str, fallback: &str) -> String {
    written_name(style).unwrap_or_else(|| name_of(text, fallback))
}

fn point_json(point: Pt) -> Value {
    json!({ "x": point.x, "y": point.y })
}

/// A corner radius a style sets.
fn corner_radius(style: &Value) -> Option<f64> {
    let value = style_float(style, "pairdrawCornerRadius");
    (value > 0.0).then_some(value)
}

struct PendingEdge {
    connector: JsString,
    edge: Value,
    labels: Vec<Value>,
    origin: (f64, f64),
}

/// `createEdge` (`edges.ts:107`).
fn create_edge(
    graph: &mut Graph,
    parent: &JsString,
    edge: &Value,
    labels: Vec<Value>,
    origin: (f64, f64),
) -> R<PendingEdge> {
    let style = get(edge, "style").unwrap_or(&Value::Null);
    let line_type = line_type_of(edge);
    let visible = get(edge, "visible")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let connector = graph.create_connector(
        parent,
        free_endpoint(0.0, 0.0),
        free_endpoint(0.0, 0.0),
        Some(line_type),
        Some(cap_of(style, "startArrow")),
        Some(cap_of(style, "endArrow")),
        None,
        json_patch(&object(vec![("visible", json!(visible))]))?,
    )?;
    let parts = graph
        .node(&connector)
        .cloned()
        .and_then(|node| graph.connector_sublayers(&node));
    if let Some(parts) = parts
        && let Some(line) = graph.node(&parts.line).cloned()
    {
        let color = line_color(style.clone())?;
        let stroke = line.strokes.value().and_then(|s| s.first().cloned());
        if let Some(stroke) = stroke {
            let weight = style_float(style, "strokeWidth");
            let weight = if weight == 0.0 || weight.is_nan() {
                1.0
            } else {
                weight
            };
            let dash = dash_of(style.clone(), weight)?;
            let strokes = match color {
                Some(color) => {
                    let color = decode_color(&color);
                    json!([{
                        "type": "SOLID",
                        "color": { "r": color.r, "g": color.g, "b": color.b, "a": color.a },
                        "opacity": stroke.opacity,
                        "visible": stroke.visible,
                        "weight": weight,
                        "align": stroke.align.as_str(),
                        "dashPattern": dash,
                    }])
                }
                None => Value::Array(Vec::new()),
            };
            let patch = object(vec![
                ("strokes", strokes),
                ("strokeWeight", json!(weight)),
                ("dashPattern", dash),
            ]);
            graph.update_node(&parts.line, json_patch(&patch)?)?;
        }
    }
    Ok(PendingEdge {
        connector,
        edge: edge.clone(),
        labels,
        origin,
    })
}

fn decode_color(color: &Value) -> scene_graph::types::Color {
    // The color JSON is `{r, g, b, a}`, as the node types expect.
    scene_graph::types::Color {
        r: color_field(color, "r"),
        g: color_field(color, "g"),
        b: color_field(color, "b"),
        a: color_field(color, "a"),
    }
}

const ELBOW_STYLES: [&str; 5] = [
    "orthogonalEdgeStyle",
    "elbowEdgeStyle",
    "entityRelationEdgeStyle",
    "segmentEdgeStyle",
    "isometricEdgeStyle",
];

fn line_type_of(edge: &Value) -> ConnectorLineType {
    let style = get(edge, "style").unwrap_or(&Value::Null);
    if style_value(style, "curved") == Some("1") {
        return ConnectorLineType::Curved;
    }
    let points = get(edge, "geometry")
        .and_then(|g| get(g, "points"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    if style_value(style, "edgeStyle").is_some_and(|s| ELBOW_STYLES.contains(&s)) || points > 0 {
        return ConnectorLineType::Elbowed;
    }
    ConnectorLineType::Straight
}

fn cap_of(style: &Value, key: &str) -> StrokeCap {
    let arrow =
        style_value(style, key).unwrap_or(if key == "endArrow" { "classic" } else { "none" });
    let fill = style_value(
        style,
        if key == "endArrow" {
            "endFill"
        } else {
            "startFill"
        },
    );
    let cap = match arrow {
        "none" => StrokeCap::None,
        "classic" | "classicThin" | "block" | "blockThin" => StrokeCap::ArrowEquilateral,
        "open" | "openThin" | "openAsync" | "async" => StrokeCap::ArrowLines,
        "oval" => StrokeCap::CircleFilled,
        "diamond" | "diamondThin" => StrokeCap::DiamondFilled,
        _ => StrokeCap::ArrowLines,
    };
    if fill == Some("0") && cap == StrokeCap::ArrowEquilateral {
        StrokeCap::ArrowLines
    } else {
        cap
    }
}

fn free_endpoint(x: f64, y: f64) -> ConnectorEndpoint {
    ConnectorEndpoint {
        magnet: ConnectorMagnet::None,
        node_id: None,
        position: Vector { x, y },
    }
}

fn bound_endpoint(id: &JsString, magnet: ConnectorMagnet) -> ConnectorEndpoint {
    ConnectorEndpoint {
        magnet,
        node_id: Some(id.clone()),
        position: Vector { x: 0.0, y: 0.0 },
    }
}

/// `labelPositionOf` (`edges.ts:83`).
fn label_position(x: f64) -> Option<ConnectorLabelPosition> {
    if x == 0.0 {
        return None;
    }
    Some(ConnectorLabelPosition {
        section: if x < 0.0 {
            ConnectorLabelPositionSection::MiddleToStart
        } else {
            ConnectorLabelPositionSection::MiddleToEnd
        },
        offset: if x.is_nan() { x } else { x.abs().min(1.0) },
        off_axis: ConnectorLabelPositionOffAxis::None,
    })
}

fn side_facing(r#box: &Bounds, toward: Pt, curved: bool) -> Option<ConnectorMagnet> {
    let over = toward.x >= r#box.x
        && toward.x <= r#box.x + r#box.width
        && toward.y >= r#box.y
        && toward.y <= r#box.y + r#box.height;
    if curved && !over {
        let dx = toward.x - (r#box.x + r#box.width / 2.0);
        let dy = toward.y - (r#box.y + r#box.height / 2.0);
        if dx.abs() * r#box.height >= dy.abs() * r#box.width {
            return Some(if dx > 0.0 {
                ConnectorMagnet::Right
            } else {
                ConnectorMagnet::Left
            });
        }
        return Some(if dy > 0.0 {
            ConnectorMagnet::Bottom
        } else {
            ConnectorMagnet::Top
        });
    }
    if toward.x > r#box.x + r#box.width {
        return Some(ConnectorMagnet::Right);
    }
    if toward.x < r#box.x {
        return Some(ConnectorMagnet::Left);
    }
    if toward.y < r#box.y {
        return Some(ConnectorMagnet::Top);
    }
    if toward.y > r#box.y + r#box.height {
        return Some(ConnectorMagnet::Bottom);
    }
    None
}

fn translated(tx: f64, ty: f64) -> Mat3 {
    [1.0, 0.0, tx, 0.0, 1.0, ty, 0.0, 0.0, 1.0]
}

fn to_local_matrix(graph: &Graph, connector: &SceneNode, origin: (f64, f64)) -> Option<Mat3> {
    let parent = connector.parent_id.value().cloned().flatten();
    let parent_world = graph.parent_world_matrix_of(parent.as_ref());
    if matrix::is_translation_only(&parent_world) {
        return None;
    }
    let parent_inverse = matrix::invert(&parent_world)?;
    Some(matrix::multiply(
        &parent_inverse,
        &translated(origin.0, origin.1),
    ))
}

fn map_to_local(matrix: Option<&Mat3>, point: Pt) -> Pt {
    match matrix {
        None => point,
        Some(matrix) => {
            let (x, y) = matrix::map_point(matrix, point.x, point.y);
            Pt { x, y }
        }
    }
}

fn cell_box(node: &SceneNode) -> Bounds {
    Bounds {
        x: node.x.value().copied().unwrap_or(f64::NAN),
        y: node.y.value().copied().unwrap_or(f64::NAN),
        width: node.width.value().copied().unwrap_or(f64::NAN),
        height: node.height.value().copied().unwrap_or(f64::NAN),
    }
}

fn endpoint_of(
    graph: &Graph,
    layer_of: &HashMap<String, String>,
    edge: &Value,
    end: &str,
    line_type: ConnectorLineType,
    points: &[Pt],
    to_local: Option<&Mat3>,
) -> R<ConnectorEndpoint> {
    let cell_id = text_of(edge, end).map(str::to_owned);
    let node = cell_id
        .as_deref()
        .and_then(|id| layer_of.get(id))
        .and_then(|id| graph.node(&key(id)));
    let node = match node {
        Some(node) => node.clone(),
        None => {
            let point = get(edge, "geometry").and_then(|g| {
                get(
                    g,
                    if end == "source" {
                        "sourcePoint"
                    } else {
                        "targetPoint"
                    },
                )
            });
            let point = point.filter(|p| !p.is_null()).map(|p| {
                map_to_local(
                    to_local,
                    Pt {
                        x: number_of(p, "x"),
                        y: number_of(p, "y"),
                    },
                )
            });
            return Ok(match point {
                Some(point) => free_endpoint(point.x, point.y),
                None => free_endpoint(0.0, 0.0),
            });
        }
    };
    let style = get(edge, "style").unwrap_or(&Value::Null);
    let prefix = if end == "source" { "exit" } else { "entry" };
    let x = style_float(style, &format!("{prefix}X"));
    let y = style_float(style, &format!("{prefix}Y"));
    if x.is_finite() && y.is_finite() {
        return Ok(ConnectorEndpoint {
            magnet: ConnectorMagnet::None,
            node_id: Some(node.id.value().cloned().unwrap_or_default()),
            position: Vector {
                x: x * node.width.value().copied().unwrap_or(f64::NAN),
                y: y * node.height.value().copied().unwrap_or(f64::NAN),
            },
        });
    }
    let toward = if end == "source" {
        points.first().copied()
    } else {
        points.last().copied()
    };
    let edge_parent = text_of(edge, "parent")
        .and_then(|id| layer_of.get(id))
        .cloned();
    let node_parent = node
        .parent_id
        .value()
        .cloned()
        .flatten()
        .map(|id| id_text(&id));
    let rotated = node.rotation.value().copied().unwrap_or(0.0) != 0.0
        || node.flip_x.value().copied().unwrap_or(false)
        || node.flip_y.value().copied().unwrap_or(false);
    let r#box = match &edge_parent {
        Some(parent) if node_parent.as_deref() != Some(parent.as_str()) || rotated => {
            graph.axis_aligned_bounds_in_parent(&[&node], &key(parent))
        }
        _ => cell_box(&node),
    };
    let facing =
        toward.and_then(|p| side_facing(&r#box, p, line_type == ConnectorLineType::Curved));
    Ok(bound_endpoint(
        &node.id.value().cloned().unwrap_or_default(),
        if line_type == ConnectorLineType::Straight {
            ConnectorMagnet::Center
        } else {
            facing.unwrap_or(ConnectorMagnet::Auto)
        },
    ))
}

fn remember_edge(graph: &mut Graph, connector: &JsString, edge: &Value) {
    let style = get(edge, "style").unwrap_or(&Value::Null);
    let geometry = get(edge, "geometry").unwrap_or(&Value::Null);
    let names = get(style, "names")
        .and_then(Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                .map(|name| JsString(name.encode_utf16().collect()))
                .collect()
        })
        .unwrap_or_default();
    let values = style_values(style)
        .map(|values| {
            Record(
                values
                    .iter()
                    .filter_map(|(k, v)| {
                        v.as_str().map(|v| {
                            (
                                JsString(k.encode_utf16().collect()),
                                Slot::Value(JsString(v.encode_utf16().collect())),
                            )
                        })
                    })
                    .collect(),
            )
        })
        .unwrap_or_default();
    let point = |value: Option<&Value>| {
        value.filter(|p| !p.is_null()).map(|p| Vector {
            x: number_of(p, "x"),
            y: number_of(p, "y"),
        })
    };
    let source = DrawIoEdgeSource {
        label_x: number_of(geometry, "x"),
        points: get(geometry, "points")
            .and_then(Value::as_array)
            .map(|points| {
                points
                    .iter()
                    .map(|p| Vector {
                        x: number_of(p, "x"),
                        y: number_of(p, "y"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        source_point: point(get(geometry, "sourcePoint")),
        target_point: point(get(geometry, "targetPoint")),
        style_names: names,
        style_values: values,
    };
    if let Some(node) = graph.node_mut(connector)
        && let Some(mut metadata) = node.source.value().cloned()
    {
        metadata.drawio = Field::Value(Some(source));
        node.source = Field::Value(metadata);
    }
}

fn read_label_of(cell: &Value) -> Label {
    let style = get(cell, "style").unwrap_or(&Value::Null);
    let format = label_format_of(style).unwrap_or(LabelFormat {
        bold: false,
        italic: false,
        underline: false,
        size: DEFAULT_FONT_SIZE,
        color: black(),
        family: DEFAULT_FONT_FAMILY.to_owned(),
    });
    let (value, stand_ins) = label_value(get(cell, "value").unwrap_or(&Value::Null));
    Label {
        stand_ins,
        ..read_label(&value, style_value(style, "html") == Some("1"), &format)
    }
}

fn label_of(cell: &Value) -> (Label, Value) {
    let style = get(cell, "style").unwrap_or(&Value::Null);
    let label = read_label_of(cell);
    let format = label_format_of(style).unwrap_or(LabelFormat {
        bold: false,
        italic: false,
        underline: false,
        size: DEFAULT_FONT_SIZE,
        color: black(),
        family: DEFAULT_FONT_FAMILY.to_owned(),
    });
    (label, label_fields(style, &format))
}

fn bind_edge(
    graph: &mut Graph,
    pending: &PendingEdge,
    layer_of: &HashMap<String, String>,
) -> R<Vec<Value>> {
    let Some(connector) = graph.node(&pending.connector).cloned() else {
        return Ok(Vec::new());
    };
    let line_type = connector
        .connector_line_type
        .value()
        .copied()
        .unwrap_or(ConnectorLineType::Elbowed);
    let to_local = to_local_matrix(graph, &connector, pending.origin);
    let points: Vec<Pt> = get(&pending.edge, "geometry")
        .and_then(|g| get(g, "points"))
        .and_then(Value::as_array)
        .map(|points| {
            points
                .iter()
                .map(|p| {
                    map_to_local(
                        to_local.as_ref(),
                        Pt {
                            x: number_of(p, "x"),
                            y: number_of(p, "y"),
                        },
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let start = endpoint_of(
        graph,
        layer_of,
        &pending.edge,
        "source",
        line_type,
        &points,
        to_local.as_ref(),
    )?;
    let end = endpoint_of(
        graph,
        layer_of,
        &pending.edge,
        "target",
        line_type,
        &points,
        to_local.as_ref(),
    )?;
    let patch = object(vec![
        ("connectorStart", endpoint_json(&start)),
        ("connectorEnd", endpoint_json(&end)),
    ]);
    graph.update_node(&pending.connector, json_patch(&patch)?)?;
    let own: Vec<&Value> =
        if get(&pending.edge, "value").is_some_and(|v| !label_value(v).0.is_empty()) {
            vec![&pending.edge]
        } else {
            Vec::new()
        };
    let all: Vec<&Value> = own.iter().copied().chain(pending.labels.iter()).collect();
    let style = get(&pending.edge, "style").unwrap_or(&Value::Null);
    let parts = graph.connector_sublayers(&connector);
    if let Some(parts) = &parts {
        let fields = label_fields(style, &label_format_of(style)?);
        graph.update_node(&parts.label, json_patch(&fields)?)?;
    }
    if let (Some(label), Some(parts)) = (all.first(), &parts) {
        let (read, fields) = label_of(label);
        let mut patch = fields;
        patch["text"] = read.json(&read.text);
        patch["styleRuns"] = Value::Array(read.runs.clone());
        graph.update_node(&parts.label, json_patch(&patch)?)?;
        let at = if get(label, "id") == get(&pending.edge, "id") {
            number_of(get(&pending.edge, "geometry").unwrap_or(&Value::Null), "x")
        } else {
            number_of(get(label, "geometry").unwrap_or(&Value::Null), "x")
        };
        let position = label_position(at);
        graph.update_node(
            &pending.connector,
            json_patch(&object(vec![(
                "connectorLabelPosition",
                position_json(position.as_ref()),
            )]))?,
        )?;
    }
    graph.layout_connector(&pending.connector, false, false)?;
    let Some(live) = graph.node(&pending.connector).cloned() else {
        return Ok(Vec::new());
    };
    let vectors: Vec<Vector> = points.iter().map(|point| point.vector()).collect();
    crate::e5::route::bend_connector_through(graph, &live, &vectors)?;
    remember_edge(graph, &pending.connector, &pending.edge);
    Ok(all.into_iter().skip(1).cloned().collect())
}

fn endpoint_json(endpoint: &ConnectorEndpoint) -> Value {
    object(vec![
        ("magnet", json!(endpoint.magnet.as_str())),
        (
            "nodeId",
            endpoint
                .node_id
                .as_ref()
                .map_or(Value::Null, |id| json!(id_text(id))),
        ),
        ("position", point_json(Pt::of(&endpoint.position))),
    ])
}

fn position_json(position: Option<&ConnectorLabelPosition>) -> Value {
    match position {
        None => Value::Null,
        Some(position) => object(vec![
            ("section", json!(position.section.as_str())),
            ("offset", json!(position.offset)),
            ("offAxis", json!(position.off_axis.as_str())),
        ]),
    }
}

struct PageBuilder<'a, 'g> {
    graph: &'g mut Graph,
    page: &'a Value,
    page_id: JsString,
    layers: HashMap<String, String>,
    origins: HashMap<String, (f64, f64)>,
    edges: Vec<PendingEdge>,
    groups: Vec<JsString>,
    placing: HashSet<String>,
}

impl<'a, 'g> PageBuilder<'a, 'g> {
    fn new(graph: &'g mut Graph, page: &'a Value, page_id: JsString) -> Self {
        PageBuilder {
            graph,
            page,
            page_id,
            layers: HashMap::new(),
            origins: HashMap::new(),
            edges: Vec::new(),
            groups: Vec::new(),
            placing: HashSet::new(),
        }
    }

    fn build(mut self) -> R<()> {
        let root_id = text_of(self.page, "rootId").unwrap_or("").to_owned();
        self.origins.insert(root_id, (0.0, 0.0));
        let layers = get(self.page, "layers")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (index, layer) in layers.iter().enumerate() {
            let layer_id = text_of(layer, "id").unwrap_or("").to_owned();
            self.origins.insert(layer_id.clone(), (0.0, 0.0));
            let visible = get(layer, "visible")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let locked = get(layer, "locked")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if layers.len() == 1 && visible && !locked {
                self.layers.insert(layer_id, id_text(&self.page_id));
                continue;
            }
            let name = text_of(layer, "name")
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Layer {}", index + 1));
            let group = self.graph.create_node(
                "GROUP",
                &self.page_id,
                &json_patch(&object(vec![
                    ("name", json!(name)),
                    ("visible", json!(visible)),
                    ("locked", json!(locked)),
                ]))?,
            )?;
            self.layers.insert(layer_id, id_text(&group));
            self.groups.push(group);
        }
        let cells = get(self.page, "cells")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let edge_ids: HashSet<&str> = cells
            .iter()
            .filter(|cell| text_of(cell, "kind") == Some("edge"))
            .filter_map(|cell| text_of(cell, "id"))
            .collect();
        let mut labels_of: HashMap<String, Vec<Value>> = HashMap::new();
        for cell in &cells {
            if let Some(parent) = text_of(cell, "parent")
                && edge_ids.contains(parent)
            {
                labels_of
                    .entry(parent.to_owned())
                    .or_default()
                    .push(cell.clone());
            }
        }
        let by_id: HashMap<&str, &Value> = cells
            .iter()
            .filter_map(|cell| Some((text_of(cell, "id")?, cell)))
            .collect();
        let has_children: HashSet<&str> = cells
            .iter()
            .filter_map(|cell| text_of(cell, "parent"))
            .collect();
        for cell in &cells {
            self.place(cell, &by_id, &edge_ids, &labels_of, &has_children)?;
        }
        for pending in std::mem::take(&mut self.edges) {
            let extra = {
                let layers = &self.layers;
                bind_edge(self.graph, &pending, layers)?
            };
            for cell in extra {
                self.edge_text(&pending, &cell)?;
            }
        }
        let groups = self.groups.clone();
        let mut fits = 0.0;
        self.graph.fit_enclosing_groups(&groups, &mut fits)?;
        Ok(())
    }

    fn place(
        &mut self,
        cell: &Value,
        by_id: &HashMap<&str, &Value>,
        edge_ids: &HashSet<&str>,
        labels_of: &HashMap<String, Vec<Value>>,
        has_children: &HashSet<&str>,
    ) -> R<()> {
        let id = text_of(cell, "id").unwrap_or("").to_owned();
        if self.placing.contains(&id) {
            return Ok(());
        }
        let parent = text_of(cell, "parent").unwrap_or("").to_owned();
        if edge_ids.contains(parent.as_str()) || self.layers.contains_key(&id) {
            return Ok(());
        }
        self.placing.insert(id.clone());
        // A cell listed before its parent, as draw.io's format allows, waits for the parent.
        if let Some(parent_cell) = by_id.get(parent.as_str()) {
            self.place(parent_cell, by_id, edge_ids, labels_of, has_children)?;
        }
        let parent_id = self
            .layers
            .get(&parent)
            .map(|id| key(id))
            .unwrap_or_else(|| self.page_id.clone());
        let parent_origin = self.origins.get(&parent).copied().unwrap_or((0.0, 0.0));
        if text_of(cell, "kind") == Some("edge") {
            let labels = labels_of.get(id.as_str()).cloned().unwrap_or_default();
            let pending = create_edge(self.graph, &parent_id, cell, labels, parent_origin)?;
            self.layers.insert(id.clone(), id_text(&pending.connector));
            self.edges.push(pending);
            return Ok(());
        }
        let geometry = get(cell, "geometry").unwrap_or(&Value::Null);
        self.origins.insert(
            id.clone(),
            (
                parent_origin.0 + number_of(geometry, "x"),
                parent_origin.1 + number_of(geometry, "y"),
            ),
        );
        let has = has_children.contains(id.as_str());
        let node = self.vertex(cell, &parent_id, has, parent_origin)?;
        self.layers.insert(id, id_text(&node));
        Ok(())
    }

    fn place_as(
        &self,
        parent_id: &JsString,
        parent_origin: (f64, f64),
        kind: &str,
        area: Bounds,
        own: (bool, bool, f64),
        visible: bool,
    ) -> Value {
        let parent_world = self.graph.parent_world_matrix_of(Some(parent_id));
        let mut placed = local_placement(&parent_world, parent_origin, kind, area, own);
        if let Value::Object(map) = &mut placed {
            map.insert("width".into(), json!(area.width));
            map.insert("height".into(), json!(area.height));
            map.insert("visible".into(), json!(visible));
        }
        placed
    }

    fn vertex(
        &mut self,
        cell: &Value,
        parent_id: &JsString,
        has_children: bool,
        parent_origin: (f64, f64),
    ) -> R<JsString> {
        let style = get(cell, "style").unwrap_or(&Value::Null);
        let geometry = get(cell, "geometry").unwrap_or(&Value::Null);
        let r#box = Bounds {
            x: number_of(geometry, "x"),
            y: number_of(geometry, "y"),
            width: number_of(geometry, "width"),
            height: number_of(geometry, "height"),
        };
        let (label, fields) = label_of(cell);
        let visible = get(cell, "visible")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let kind = vertex_kind(style, has_children);
        let node = match &kind {
            VertexKind::Text => {
                let mut patch = self.place_as(
                    parent_id,
                    parent_origin,
                    "TEXT",
                    r#box,
                    placement_of(style, false),
                    visible,
                );
                merge(&mut patch, fields);
                patch["name"] = label.json(&layer_name(style, &label.text, "Text"));
                patch["text"] = label.json(&label.text);
                patch["styleRuns"] = Value::Array(label.runs);
                patch["textAutoResize"] = json!("NONE");
                self.graph
                    .create_node("TEXT", parent_id, &json_patch(&patch)?)?
            }
            VertexKind::Frame => {
                let mut patch = self.place_as(
                    parent_id,
                    parent_origin,
                    "FRAME",
                    r#box,
                    placement_of(style, false),
                    visible,
                );
                merge(&mut patch, shape_paint(style)?);
                patch["name"] = label.json(&layer_name(style, &label.text, "Frame"));
                self.graph
                    .create_node("FRAME", parent_id, &json_patch(&patch)?)?
            }
            VertexKind::Rectangle => {
                let mut patch = self.place_as(
                    parent_id,
                    parent_origin,
                    "RECTANGLE",
                    r#box,
                    placement_of(style, false),
                    visible,
                );
                merge(&mut patch, shape_paint(style)?);
                if let Some(radius) = corner_radius(style) {
                    patch["cornerRadius"] = json!(radius);
                }
                patch["name"] = label.json(&layer_name(style, &label.text, "Rectangle"));
                self.graph
                    .create_node("RECTANGLE", parent_id, &json_patch(&patch)?)?
            }
            VertexKind::Ellipse => {
                let mut patch = self.place_as(
                    parent_id,
                    parent_origin,
                    "ELLIPSE",
                    r#box,
                    placement_of(style, false),
                    visible,
                );
                merge(&mut patch, shape_paint(style)?);
                patch["name"] = label.json(&layer_name(style, &label.text, "Ellipse"));
                self.graph
                    .create_node("ELLIPSE", parent_id, &json_patch(&patch)?)?
            }
            VertexKind::Section => {
                let mut patch = self.place_as(
                    parent_id,
                    parent_origin,
                    "SECTION",
                    r#box,
                    placement_of(style, false),
                    visible,
                );
                merge(&mut patch, shape_paint(style)?);
                patch["name"] = label.json(&name_of(&label.text, "Section"));
                self.graph
                    .create_node("SECTION", parent_id, &json_patch(&patch)?)?
            }
            VertexKind::Group => {
                let mut patch = self.place_as(
                    parent_id,
                    parent_origin,
                    "GROUP",
                    r#box,
                    placement_of(style, false),
                    visible,
                );
                patch["name"] = label.json(&layer_name(style, &label.text, "Group"));
                let group = self
                    .graph
                    .create_node("GROUP", parent_id, &json_patch(&patch)?)?;
                self.groups.push(group.clone());
                group
            }
            VertexKind::Shape {
                shape,
                rotation,
                stencil,
            } => {
                let quarter = rotation.abs() == 90.0;
                let area = if quarter {
                    Bounds {
                        x: r#box.x + (r#box.width - r#box.height) / 2.0,
                        y: r#box.y + (r#box.height - r#box.width) / 2.0,
                        width: r#box.height,
                        height: r#box.width,
                    }
                } else {
                    r#box
                };
                let own = placement_of(style, shape == "PARALLELOGRAM_LEFT");
                let mut patch = self.place_as(
                    parent_id,
                    parent_origin,
                    "SHAPE_WITH_TEXT",
                    area,
                    (own.0, own.1, own.2 + rotation),
                    visible,
                );
                patch["shapeWithTextType"] = json!(shape);
                patch["shapeTruncates"] = json!(true);
                merge(&mut patch, shape_paint(style)?);
                patch["name"] = label.json(&if *stencil {
                    shape_name_of(style)
                } else {
                    layer_name(style, &label.text, "Shape with text")
                });
                let mut label_patch = fields;
                label_patch["text"] = label.json(&label.text);
                label_patch["styleRuns"] = Value::Array(label.runs);
                self.graph.create_shape_with_text(
                    parent_id,
                    &json_patch(&patch)?,
                    &json_patch(&label_patch)?,
                )?
            }
        };
        Ok(node)
    }

    /// A label beyond an edge's first, as text where draw.io placed it along the edge.
    fn edge_text(&mut self, pending: &PendingEdge, cell: &Value) -> R<()> {
        let Some(node) = self.graph.node(&pending.connector).cloned() else {
            return Ok(());
        };
        let Some(route) = self.graph.connector_route(&node)? else {
            return Ok(());
        };
        let Some(parent_id) = node.parent_id.value().cloned().flatten() else {
            return Ok(());
        };
        let (label, mut fields) = label_of(cell);
        let geometry = get(cell, "geometry").unwrap_or(&Value::Null);
        let size = (number_of(geometry, "width"), number_of(geometry, "height"));
        let position = label_position(number_of(geometry, "x"));
        let Some(laid) = place_connector_label(&route.pieces, size, position.as_ref()) else {
            return Ok(());
        };
        let offset = get(geometry, "offset").filter(|o| !o.is_null());
        let (dx, dy) = offset.map_or((0.0, 0.0), |o| (number_of(o, "x"), number_of(o, "y")));
        fields["x"] = json!(laid.plate.x + dx);
        fields["y"] = json!(laid.plate.y + dy);
        fields["visible"] = json!(
            get(cell, "visible")
                .and_then(Value::as_bool)
                .unwrap_or(true)
        );
        fields["name"] = label.json(&name_of(&label.text, "Text"));
        fields["text"] = label.json(&label.text);
        fields["styleRuns"] = Value::Array(label.runs);
        fields["textAutoResize"] = json!("WIDTH_AND_HEIGHT");
        self.graph
            .create_node("TEXT", &parent_id, &json_patch(&fields)?)?;
        Ok(())
    }
}

fn merge(target: &mut Value, source: Value) {
    if let (Value::Object(target), Value::Object(source)) = (target, source) {
        for (k, v) in source {
            target.insert(k, v);
        }
    }
}

/// Port of `drawioToSceneGraph` (`index.ts:306`).
pub fn drawio_to_scene_graph(file: &Value) -> R<Graph> {
    let ids: scene_graph::scene::IdGen = std::rc::Rc::new(std::cell::RefCell::new(|_: &Graph| {
        pen::read::ids::generate_id()
    }));
    let mut graph = Graph::new(ids)?;
    let pages = graph.get_pages(false);
    let first = pages.first().cloned();
    let page_list = get(file, "pages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for (index, page) in page_list.iter().enumerate() {
        let name = text_of(page, "name").unwrap_or("").to_owned();
        let page_id = match (index, &first) {
            (0, Some(first)) => {
                graph.update_node(first, json_patch(&object(vec![("name", json!(name))]))?)?;
                first.clone()
            }
            _ => graph.add_page(&key(&name))?,
        };
        PageBuilder::new(&mut graph, page, page_id).build()?;
    }
    let ids: Vec<JsString> = graph
        .nodes()
        .filter_map(|node| node.id.value().cloned())
        .collect();
    for id in ids {
        if let Some(node) = graph.node_mut(&id)
            && let Some(mut metadata) = node.source.value().cloned()
        {
            metadata.edited_fields = Vec::new();
            node.source = Field::Value(metadata);
        }
    }
    Ok(graph)
}

fn unreadable_names(file: &Value) -> Vec<String> {
    get(file, "unreadable")
        .and_then(Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// `readDocument`'s check of the parsed file: a page it could not read fails the whole read
/// (`packages/core/src/io/formats.ts:273`).
pub(super) fn check_pages(file: &Value) -> R<()> {
    let unreadable = unreadable_names(file);
    if unreadable.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Error: Could not read the draw.io pages {}",
        unreadable.join(", ")
    ))
}

/// The driver's `drawioRead` operation (`data`: the draw.io file's text). TS parses the file and
/// checks it before `deferHtml`; only the graph build and its ids are deferred.
pub fn drawio_read(_script: &mut Script, op: Op<'_>) -> R<String> {
    let file = parse_draw_io_op(op)?;
    Ok(super::defer_task(move |script: &mut Script| {
        let mut graph = drawio_to_scene_graph(&file)?;
        let pages: Vec<JsString> = graph.get_pages(false);
        super::layout::layout_authored_nodes(&mut graph, &pages)?;
        super::graph_dump(script, &mut graph)
    }))
}

/// The parsed file `drawioRead` reads, with the sync errors TS throws before deferring.
fn parse_draw_io_op(op: Op<'_>) -> R<Value> {
    let file = match field(op, "bytes") {
        None => {
            let data = text(op, "data")?;
            let source = String::from_utf16_lossy(&data.0);
            let mut budget = json!({ "remaining": 32.0 * 1024.0 * 1024.0 });
            drawio_read::parse_draw_io_file(source, &mut budget)?
        }
        Some(Json::Str(encoded)) => {
            let encoded = String::from_utf16_lossy(encoded);
            let Some(bytes) = drawio_read::to_uint8_array(&encoded) else {
                return Err(invalid("\"bytes\" must be a string"));
            };
            drawio_read::embedded::read_draw_io_bytes(&bytes)
                .map_err(|error| format!("Error: {error}"))?
        }
        Some(_) => return Err(invalid("\"bytes\" must be a string")),
    };
    if file.is_null() {
        return Err(invalid("\"data\" is not a draw.io file"));
    }
    check_pages(&file)?;
    Ok(file)
}
