//! Writing layers as a draw.io file: `io/formats/drawio/export.ts` (`sceneGraphToDrawIO`,
//! `PageWriter`) and its write-side helpers (`placement.ts` `placed`/`placedValues`/
//! `placedEndpoint`, `paint.ts` `paintOpacity`, `label.ts` `labelTextHTML`, `shapes.ts`
//! `drawioShapeValues`, `edges.ts` `keptEdge`, `warnings.ts`), and the driver's `drawioWrite`
//! operation (`rust/parity/core-engine/e9-body.ts`).
//!
//! The file crosses as JSON, the shape `writeDrawIOFile` takes; the XML writer lives in the plain
//! `drawio-write` crate. A layer draw.io has no cell for goes as an SVG image of itself
//! (`renderNodesToSVG`, `export.ts:490`), which is the renderer's export: no recorded case reaches
//! it here and such a layer is left out.

use drawio_write::{number, write_draw_io_file};
use js_json::Json;
use scene_graph::matrix::{self, Mat3};
use scene_graph::scene::Graph;
use scene_graph::scene::connectors::Piece;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::types::Slot;
use scene_graph::types::{
    CharacterStyleOverride, Color, ConnectorEndpoint, ConnectorLabelPositionSection,
    ConnectorLineType, DrawIoEdgeSource, Fill, FillType, JsString, NodePatch, NodeType, SceneNode,
    Stroke, StrokeCap, StyleRun, decode_node_patch,
};
use serde_json::{Map, Value, json};
use sg_script::read::{field, invalid, optional_text};
use sg_script::{Op, Script};

use crate::R;

const DEFAULT_FONT_FAMILY: &str = "Inter";
const ROOT_ID: &str = "0";
const LAYER_ID: &str = "1";

fn key(text: &str) -> JsString {
    JsString(text.encode_utf16().collect())
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn text_of(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn opt_text_of(value: Option<&JsString>) -> String {
    value.map_or_else(String::new, text_of)
}

/// JS `Math.round`.
fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x == x.trunc() {
        return x;
    }
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `round(value)`: a length to the hundredth (`placement.ts:13`).
fn round(value: f64) -> f64 {
    math_round(value * 100.0) / 100.0
}

fn num(value: Option<&f64>) -> f64 {
    value.copied().unwrap_or(f64::NAN)
}

fn number_json(value: f64) -> Value {
    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
}

fn color_json(color: &Color) -> Value {
    json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a })
}

fn hex(color: &Color) -> String {
    sg_color::color_to_hex(color_json(color)).unwrap_or_else(|_| String::from("#000000"))
}

fn string_value(value: &[u16]) -> Value {
    Value::String(String::from_utf16_lossy(value))
}

/// A style as draw.io writes it: names, then `key=value` pairs, in order.
fn style(names: &[&str], values: Vec<(&'static str, Option<String>)>) -> Value {
    let mut map = Map::new();
    for (name, value) in values {
        if let Some(value) = value {
            map.insert(name.to_owned(), Value::String(value));
        }
    }
    json!({
        "names": names.iter().map(|n| Value::String((*n).to_owned())).collect::<Vec<Value>>(),
        "values": Value::Object(map),
    })
}

fn empty_geometry() -> Map<String, Value> {
    let mut map = Map::new();
    map.insert(String::from("x"), json!(0.0));
    map.insert(String::from("y"), json!(0.0));
    map.insert(String::from("width"), json!(0.0));
    map.insert(String::from("height"), json!(0.0));
    map.insert(String::from("relative"), Value::Bool(false));
    map.insert(String::from("points"), json!([]));
    map.insert(String::from("sourcePoint"), Value::Null);
    map.insert(String::from("targetPoint"), Value::Null);
    map.insert(String::from("offset"), Value::Null);
    map
}

fn geometry(map: Map<String, Value>) -> Value {
    Value::Object(map)
}

fn point_json(x: f64, y: f64) -> Value {
    json!({ "x": number_json(x), "y": number_json(y) })
}

/// A layer's name in its style (`export.ts:57`); `encodeURIComponent` throws on a lone surrogate.
fn name_values(node: &SceneNode) -> R<Option<String>> {
    let Some(name) = node.name.value() else {
        return Ok(None);
    };
    Ok(Some(encode_uri_component(&text_of(name))?))
}

/// JS `encodeURIComponent`: the unreserved characters as written, everything else as its UTF-8
/// bytes in `%XX`; a lone surrogate throws `URIError: URI malformed`.
pub fn encode_uri_component(text: &str) -> Result<String, String> {
    let Ok(text) = String::from_utf16(&text.encode_utf16().collect::<Vec<u16>>()) else {
        return Err(String::from("URIError: URI malformed"));
    };
    let mut out = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || "-_.!~*'()".contains(ch) {
            out.push(ch);
        } else {
            let mut buffer = [0u8; 4];
            for byte in ch.encode_utf8(&mut buffer).bytes() {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    Ok(out)
}

fn visible_fill(node: &SceneNode) -> Option<&Fill> {
    node.fills.value()?.iter().find(|fill| fill.visible)
}

/// A layer's first visible solid fill, or the first stop of a gradient (`export.ts:62`).
fn fill_color(node: &SceneNode) -> String {
    let Some(fill) = visible_fill(node) else {
        return String::from("none");
    };
    if fill.type_ == FillType::Solid {
        return hex(&fill.color);
    }
    fill.gradient_stops
        .value()
        .and_then(|stops| stops.first())
        .map_or_else(|| String::from("none"), |stop| hex(&stop.color))
}

fn gradient_alpha(stops: Option<&Vec<scene_graph::types::GradientStop>>) -> f64 {
    stops
        .and_then(|stops| stops.first())
        .map_or(1.0, |stop| stop.color.a)
}

/// A paint's opacity times its colour's alpha, as draw.io's 0-100 value, or none when opaque
/// (`paint.ts:86`).
fn opacity_pair(opacity: f64, alpha: f64) -> Option<String> {
    let alpha = opacity * alpha;
    if alpha < 1.0 {
        Some(format!("{}", math_round(alpha * 100.0) as i64))
    } else {
        None
    }
}

fn fill_opacity(fill: Option<&Fill>) -> Option<String> {
    let fill = fill?;
    let alpha = if fill.type_ == FillType::Solid {
        fill.color.a
    } else {
        gradient_alpha(fill.gradient_stops.value())
    };
    opacity_pair(fill.opacity, alpha)
}

fn stroke_opacity(stroke: Option<&Stroke>) -> Option<String> {
    let stroke = stroke?;
    let alpha = if stroke.type_ == FillType::Solid {
        stroke.color.a
    } else {
        gradient_alpha(stroke.gradient_stops.value())
    };
    opacity_pair(stroke.opacity, alpha)
}

fn dashes(node: &SceneNode) -> Vec<f64> {
    node.dash_pattern.value().cloned().unwrap_or_default()
}

/// A layer's fill, outline, dash, and opacity as style pairs (`export.ts:75`).
fn paint_values(node: &SceneNode) -> Vec<(&'static str, Option<String>)> {
    let stroke = node
        .strokes
        .value()
        .and_then(|strokes| strokes.iter().find(|stroke| stroke.visible));
    let weight = stroke.map_or_else(|| num(node.stroke_weight.value()), |s| s.weight);
    let dash = stroke.map_or_else(
        || dashes(node),
        |s| s.dash_pattern.value().cloned().unwrap_or_default(),
    );
    let divisor = if weight == 0.0 || weight.is_nan() {
        1.0
    } else {
        weight
    };
    vec![
        ("fillColor", Some(fill_color(node))),
        ("fillOpacity", fill_opacity(visible_fill(node))),
        (
            "strokeColor",
            Some(stroke.map_or_else(|| String::from("none"), |s| hex(&s.color))),
        ),
        ("strokeOpacity", stroke_opacity(stroke)),
        (
            "strokeWidth",
            if stroke.is_some() && weight != 1.0 {
                Some(number(weight))
            } else {
                None
            },
        ),
        (
            "dashed",
            if dash.is_empty() {
                None
            } else {
                Some(String::from("1"))
            },
        ),
        (
            "dashPattern",
            if dash.is_empty() {
                None
            } else {
                Some(
                    dash.iter()
                        .map(|n| number(round(n / divisor)))
                        .collect::<Vec<String>>()
                        .join(" "),
                )
            },
        ),
        (
            "opacity",
            if num(node.opacity.value()) < 1.0 {
                Some(format!(
                    "{}",
                    math_round(num(node.opacity.value()) * 100.0) as i64
                ))
            } else {
                None
            },
        ),
    ]
}

fn align_of(node: &SceneNode) -> String {
    match node
        .text_align_horizontal
        .value()
        .map_or("LEFT", |a| a.as_str())
    {
        "CENTER" => "center",
        "RIGHT" => "right",
        _ => "left",
    }
    .to_owned()
}

fn vertical_align_of(node: &SceneNode) -> String {
    match node
        .text_align_vertical
        .value()
        .map_or("TOP", |a| a.as_str())
    {
        "CENTER" => "middle",
        "BOTTOM" => "bottom",
        _ => "top",
    }
    .to_owned()
}

fn solid_fill_color(text: &SceneNode) -> Option<String> {
    text.fills
        .value()?
        .iter()
        .find(|fill| fill.visible && fill.type_ == FillType::Solid)
        .map(|fill| hex(&fill.color))
}

/// A text layer's font and alignment as a label's style pairs (`export.ts:103`).
fn font_values(text: &SceneNode) -> Vec<(&'static str, Option<String>)> {
    let fill = solid_fill_color(text);
    let bits = (if num(text.font_weight.value()) >= 600.0 {
        1
    } else {
        0
    }) | (if text.italic.value().copied().unwrap_or(false) {
        2
    } else {
        0
    }) | (if text
        .text_decoration
        .value()
        .is_some_and(|d| d.as_str() == "UNDERLINE")
    {
        4
    } else {
        0
    });
    let family = opt_text_of(text.font_family.value());
    vec![
        ("fontSize", Some(number(num(text.font_size.value())))),
        (
            "fontFamily",
            if family == DEFAULT_FONT_FAMILY {
                None
            } else {
                Some(family)
            },
        ),
        ("fontColor", fill),
        (
            "fontStyle",
            if bits != 0 {
                Some(bits.to_string())
            } else {
                None
            },
        ),
        ("align", Some(align_of(text))),
        ("verticalAlign", Some(vertical_align_of(text))),
    ]
}

/// `escapeText` (`entities` 8.0.0): `&`, `<`, `>` and a no-break space as entities.
fn escape_text(text: &[u16]) -> Vec<u16> {
    let mut out = Vec::new();
    for unit in text {
        match unit {
            0x26 => out.extend(units("&amp;")),
            0x3C => out.extend(units("&lt;")),
            0x3E => out.extend(units("&gt;")),
            0xA0 => out.extend(units("&nbsp;")),
            other => out.push(*other),
        }
    }
    out
}

/// `escapeText(text).replaceAll('\n', '<br>')`.
fn escaped_html(text: &[u16]) -> Vec<u16> {
    let mut out = Vec::new();
    for unit in escape_text(text) {
        if unit == u16::from(b'\n') {
            out.extend(units("<br>"));
        } else {
            out.push(unit);
        }
    }
    out
}

/// `labelTextHTML(text, start, end)` (`label.ts:170`).
pub fn label_text_html(text: &[u16], start: usize, end: usize) -> Vec<u16> {
    let mut out = Vec::new();
    let mut at = start;
    let plain = |to: usize, out: &mut Vec<u16>, at: &mut usize| {
        out.extend(escaped_html(&text[*at..to]));
        *at = to;
    };
    let mut index = 0usize;
    while index < text.len() {
        if text[index] != u16::from(b' ') {
            index += 1;
            continue;
        }
        let run_start = index;
        while index < text.len() && text[index] == u16::from(b' ') {
            index += 1;
        }
        if index - run_start < 2 {
            continue;
        }
        let from = run_start.max(start);
        let to = index.min(end);
        if from >= to {
            continue;
        }
        plain(from, &mut out, &mut at);
        out.extend(units("<span style=\"white-space: pre-wrap\">"));
        out.extend_from_slice(&text[from..to]);
        out.extend(units("</span>"));
        at = to;
    }
    plain(end, &mut out, &mut at);
    out
}

fn override_css(style: &CharacterStyleOverride) -> Vec<String> {
    let mut css = Vec::new();
    if let Some(weight) = style.font_weight.value() {
        css.push(format!("font-weight: {}", number(*weight)));
    }
    if let Some(italic) = style.italic.value() {
        css.push(format!(
            "font-style: {}",
            if *italic { "italic" } else { "normal" }
        ));
    }
    if let Some(decoration) = style.text_decoration.value() {
        css.push(format!(
            "text-decoration: {}",
            if decoration.as_str() == "UNDERLINE" {
                "underline"
            } else {
                "none"
            }
        ));
    }
    if let Some(size) = style.font_size.value() {
        css.push(format!("font-size: {}px", number(*size)));
    }
    if let Some(family) = style.font_family.value() {
        css.push(format!("font-family: {}", text_of(family)));
    }
    if let Some(fill) = style
        .fills
        .value()
        .and_then(|fills| fills.iter().find(|fill| fill.type_ == FillType::Solid))
    {
        css.push(format!("color: {}", hex(&fill.color)));
    }
    css
}

/// A text layer's characters as an HTML label (`export.ts:129`).
fn label_html(text: &SceneNode) -> Vec<u16> {
    let characters = text.text.value().map_or_else(Vec::new, |t| t.0.clone());
    let mut runs: Vec<&StyleRun> = text
        .style_runs
        .value()
        .map_or_else(Vec::new, |runs| runs.iter().collect());
    runs.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut html = Vec::new();
    let mut at = 0usize;
    for run in runs {
        let start = (run.start as usize).min(characters.len());
        let end = (start + run.length as usize).min(characters.len());
        html.extend(label_text_html(&characters, at.min(start), start));
        let css = override_css(&run.style);
        let inner = label_text_html(&characters, start, end);
        if css.is_empty() {
            html.extend(inner);
        } else {
            html.extend(units("<span style=\""));
            html.extend(units(&css.join("; ")));
            html.extend(units("\">"));
            html.extend(inner);
            html.extend(units("</span>"));
        }
        at = end;
    }
    html.extend(label_text_html(&characters, at, characters.len()));
    html
}

/// A connector line's colour, width, and dash as an edge's style pairs (`export.ts:154`).
fn line_values(line: &SceneNode) -> Vec<(&'static str, Option<String>)> {
    let stroke = line
        .strokes
        .value()
        .and_then(|strokes| strokes.iter().find(|stroke| stroke.visible));
    let weight = stroke.map_or(1.0, |s| s.weight);
    let dash = stroke.map_or_else(Vec::new, |s| {
        s.dash_pattern.value().cloned().unwrap_or_default()
    });
    vec![
        (
            "strokeColor",
            Some(stroke.map_or_else(|| String::from("none"), |s| hex(&s.color))),
        ),
        (
            "strokeWidth",
            if weight != 1.0 {
                Some(number(weight))
            } else {
                None
            },
        ),
        (
            "dashed",
            if dash.is_empty() {
                None
            } else {
                Some(String::from("1"))
            },
        ),
        (
            "dashPattern",
            if dash.is_empty() {
                None
            } else {
                Some(
                    dash.iter()
                        .map(|n| number(round(n / weight)))
                        .collect::<Vec<String>>()
                        .join(" "),
                )
            },
        ),
    ]
}

/// FigJam's ends and the draw.io arrowheads that draw them (`export.ts:167`).
fn arrow(cap: StrokeCap) -> &'static str {
    match cap {
        StrokeCap::ArrowLines => "open",
        StrokeCap::ArrowEquilateral | StrokeCap::TriangleFilled => "classic",
        StrokeCap::DiamondFilled => "diamond",
        StrokeCap::CircleFilled => "oval",
        _ => "none",
    }
}

/// The draw.io style that draws each FigJam shape (`shapes.ts:126`, the other way round).
fn drawio_shape_values(shape: &str) -> Vec<(&'static str, String)> {
    let pairs: &[(&str, &str)] = match shape {
        "ROUNDED_RECTANGLE" => &[("rounded", "1")],
        "ELLIPSE" => &[("shape", "ellipse"), ("perimeter", "ellipsePerimeter")],
        "DIAMOND" => &[("shape", "rhombus"), ("perimeter", "rhombusPerimeter")],
        "TRIANGLE_UP" => &[
            ("shape", "triangle"),
            ("direction", "north"),
            ("perimeter", "trianglePerimeter"),
        ],
        "TRIANGLE_DOWN" => &[
            ("shape", "triangle"),
            ("direction", "south"),
            ("perimeter", "trianglePerimeter"),
        ],
        "PARALLELOGRAM_RIGHT" => &[
            ("shape", "parallelogram"),
            ("perimeter", "parallelogramPerimeter"),
        ],
        "PARALLELOGRAM_LEFT" => &[
            ("shape", "parallelogram"),
            ("flipH", "1"),
            ("perimeter", "parallelogramPerimeter"),
        ],
        "ENG_DATABASE" => &[("shape", "cylinder3")],
        "ENG_QUEUE" => &[("shape", "mxgraph.flowchart.direct_data")],
        "ENG_FILE" => &[("shape", "note")],
        "ENG_FOLDER" => &[("shape", "folder")],
        "TRAPEZOID" => &[("shape", "trapezoid"), ("perimeter", "trapezoidPerimeter")],
        "PREDEFINED_PROCESS" => &[("shape", "process")],
        "DOCUMENT_SINGLE" => &[("shape", "document")],
        "DOCUMENT_MULTIPLE" => &[("shape", "mxgraph.flowchart.multi-document")],
        "MANUAL_INPUT" => &[("shape", "manualInput")],
        "HEXAGON" => &[("shape", "hexagon"), ("perimeter", "hexagonPerimeter2")],
        "CHEVRON" => &[("shape", "step")],
        "PENTAGON" => &[("shape", "mxgraph.basic.pentagon")],
        "OCTAGON" => &[("shape", "mxgraph.basic.octagon2")],
        "STAR" => &[("shape", "mxgraph.basic.star")],
        "PLUS" => &[("shape", "cross")],
        "ARROW_LEFT" => &[("shape", "singleArrow"), ("direction", "west")],
        "ARROW_RIGHT" => &[("shape", "singleArrow")],
        "SUMMING_JUNCTION" => &[("shape", "sumEllipse"), ("perimeter", "ellipsePerimeter")],
        "OR" => &[("shape", "orEllipse"), ("perimeter", "ellipsePerimeter")],
        "SPEECH_BUBBLE" => &[("shape", "callout")],
        "INTERNAL_STORAGE" => &[("shape", "internalStorage")],
        _ => &[],
    };
    pairs
        .iter()
        .map(|(name, value)| (*name, (*value).to_owned()))
        .collect()
}

fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(
        node.type_.value(),
        Some(NodeType::ShapeWithText | NodeType::Sticky | NodeType::Connector)
    )
}

fn is_cell_node(node: &SceneNode) -> bool {
    matches!(
        node.type_.value(),
        Some(
            NodeType::ShapeWithText
                | NodeType::Text
                | NodeType::Sticky
                | NodeType::Section
                | NodeType::Frame
                | NodeType::Rectangle
                | NodeType::Ellipse
        )
    )
}

/// Where a layer sits, how far it turns about its centre, and how it is mirrored
/// (`placement.ts:38`).
struct Placed {
    geometry: Map<String, Value>,
    rotation: f64,
    flip_h: bool,
    flip_v: bool,
}

fn box_geometry(node: &SceneNode, origin: Option<(f64, f64)>) -> Map<String, Value> {
    let mut map = empty_geometry();
    let (ax, ay) = origin.unwrap_or((0.0, 0.0));
    map.insert(
        String::from("x"),
        number_json(round(num(node.x.value()) - ax)),
    );
    map.insert(
        String::from("y"),
        number_json(round(num(node.y.value()) - ay)),
    );
    map.insert(
        String::from("width"),
        number_json(round(num(node.width.value()))),
    );
    map.insert(
        String::from("height"),
        number_json(round(num(node.height.value()))),
    );
    map
}

fn normal_angle(degrees: f64) -> f64 {
    ((((degrees + 180.0) % 360.0) + 360.0) % 360.0) - 180.0
}

fn atan2_degrees(y: f64, x: f64) -> f64 {
    y.atan2(x) * 180.0 / std::f64::consts::PI
}

fn and(a: Option<&bool>) -> bool {
    a.copied().unwrap_or(false)
}

/// `placed(node, world, origin)` (`placement.ts:48`).
fn placed(node: &SceneNode, world: &Mat3, origin: (f64, f64)) -> Placed {
    let width = num(node.width.value());
    let height = num(node.height.value());
    let (cx, cy) = matrix::map_point(world, width / 2.0, height / 2.0);
    let [a, b, _, c, d, ..] = *world;
    let mut geometry = box_geometry(node, None);
    geometry.insert(
        String::from("x"),
        number_json(round(cx - width / 2.0 - origin.0)),
    );
    geometry.insert(
        String::from("y"),
        number_json(round(cy - height / 2.0 - origin.1)),
    );
    let turn = atan2_degrees(-b, d);
    if a * d - b * c < 0.0 {
        // A layer mirrored up and down by itself stays so; any other mirror goes left to right.
        let flip_v = and(node.flip_y.value()) && !and(node.flip_x.value());
        let rotation = if flip_v { atan2_degrees(b, -d) } else { turn };
        return Placed {
            geometry,
            rotation: normal_angle(rotation),
            flip_h: !flip_v,
            flip_v,
        };
    }
    if and(node.flip_x.value()) && and(node.flip_y.value()) {
        return Placed {
            geometry,
            rotation: normal_angle(turn - 180.0),
            flip_h: true,
            flip_v: true,
        };
    }
    Placed {
        geometry,
        rotation: normal_angle(turn),
        flip_h: false,
        flip_v: false,
    }
}

/// A placed cell's turn and mirrors as style pairs (`placement.ts:78`).
fn placed_values(rotation: f64, flip_h: bool, flip_v: bool) -> Vec<(&'static str, Option<String>)> {
    vec![
        (
            "rotation",
            if rotation.abs() < 1e-6 {
                None
            } else {
                Some(number(round(rotation)))
            },
        ),
        (
            "flipH",
            if flip_h {
                Some(String::from("1"))
            } else {
                None
            },
        ),
        (
            "flipV",
            if flip_v {
                Some(String::from("1"))
            } else {
                None
            },
        ),
    ]
}

/// `endpointPagePoint(graph, connector, node, endpoint)` (`placement.ts:124`).
fn endpoint_page_point(
    graph: &Graph,
    connector: &SceneNode,
    node: &SceneNode,
    endpoint: &ConnectorEndpoint,
) -> Option<(f64, f64)> {
    let magnet = endpoint.magnet.as_str();
    if magnet == "NONE" || magnet == "ABSOLUTE" {
        let world = graph.world_matrix_of(node);
        return Some(matrix::map_point(
            &world,
            endpoint.position.x,
            endpoint.position.y,
        ));
    }
    let (sx, sy) = match magnet {
        "TOP" => (0.5, 0.0),
        "RIGHT" => (1.0, 0.5),
        "BOTTOM" => (0.5, 1.0),
        "LEFT" => (0.0, 0.5),
        _ => return None,
    };
    let parent = connector.parent_id.value().cloned().flatten();
    let bounds = match &parent {
        Some(parent) => graph.axis_aligned_bounds_in_parent(&[node], parent),
        None => graph.axis_aligned_world_bounds(node),
    };
    let local = (bounds.x + sx * bounds.width, bounds.y + sy * bounds.height);
    let parent_world = graph.parent_world_matrix_of(parent.as_ref());
    Some(matrix::map_point(&parent_world, local.0, local.1))
}

fn bounds_endpoint(
    page: (f64, f64),
    bounds: &VisualBounds,
    prefix: &'static str,
) -> Vec<(&'static str, String)> {
    let width = bounds.max_x - bounds.min_x;
    let height = bounds.max_y - bounds.min_y;
    let fx = if width != 0.0 {
        (page.0 - bounds.min_x) / width
    } else {
        0.0
    };
    let fy = if height != 0.0 {
        (page.1 - bounds.min_y) / height
    } else {
        0.0
    };
    let (x, y) = if prefix == "exit" {
        ("exitX", "exitY")
    } else {
        ("entryX", "entryY")
    };
    vec![(x, number(round(fx))), (y, number(round(fy)))]
}

struct CellFrame {
    width: f64,
    height: f64,
    rotation: f64,
    perimeter_zero: bool,
    cell_flip_h: bool,
    cell_flip_v: bool,
}

fn endpoint_cell_frame(node: &SceneNode, placement: &Placed) -> CellFrame {
    let mirrored = placement.flip_h || placement.flip_v;
    let kind = node.type_.value().map(|t| t.as_str()).unwrap_or("");
    let shape = node.shape_with_text_type.value().map_or("", |t| t.as_str());
    let quarter = !mirrored
        && placement.rotation.abs() == 90.0
        && kind == "SHAPE_WITH_TEXT"
        && shape == "TRIANGLE_UP";
    let own_flip_h = kind == "SHAPE_WITH_TEXT" && shape == "PARALLELOGRAM_LEFT";
    let rotation = if quarter { 0.0 } else { placement.rotation };
    let layer_mirrored = (placement.flip_h && !own_flip_h) || placement.flip_v;
    let perimeter_zero = layer_mirrored || (rotation % 90.0).abs() > 1e-4;
    let apply_mirrors = perimeter_zero && !quarter;
    let width = num(node.width.value());
    let height = num(node.height.value());
    CellFrame {
        width: if quarter { height } else { width },
        height: if quarter { width } else { height },
        rotation,
        perimeter_zero,
        cell_flip_h: apply_mirrors && placement.flip_h != own_flip_h,
        cell_flip_v: apply_mirrors && placement.flip_v,
    }
}

/// `placedEndpoint(node, world, pagePoint, contentBounds, prefix)` (`placement.ts:157`).
fn placed_endpoint(
    node: &SceneNode,
    world: &Mat3,
    page: (f64, f64),
    content_bounds: Option<&VisualBounds>,
    prefix: &'static str,
) -> Vec<(&'static str, String)> {
    if !is_cell_node(node)
        && let Some(bounds) = content_bounds
    {
        return bounds_endpoint(page, bounds, prefix);
    }
    let placement = placed(node, world, (0.0, 0.0));
    let width = num(node.width.value());
    let height = num(node.height.value());
    let (cx, cy) = matrix::map_point(world, width / 2.0, height / 2.0);
    let frame = endpoint_cell_frame(node, &placement);
    let dx = page.0 - cx;
    let dy = page.1 - cy;
    let rad = -frame.rotation * std::f64::consts::PI / 180.0;
    let cos = rad.cos();
    let sin = rad.sin();
    let mut ux = dx * cos - dy * sin;
    let mut uy = dx * sin + dy * cos;
    if frame.cell_flip_h {
        ux = -ux;
    }
    if frame.cell_flip_v {
        uy = -uy;
    }
    let fx = if frame.width != 0.0 {
        0.5 + ux / frame.width
    } else {
        0.0
    };
    let fy = if frame.height != 0.0 {
        0.5 + uy / frame.height
    } else {
        0.0
    };
    let (x, y) = if prefix == "exit" {
        ("exitX", "exitY")
    } else {
        ("entryX", "entryY")
    };
    let mut pairs = vec![(x, number(round(fx))), (y, number(round(fy)))];
    if frame.perimeter_zero {
        let perimeter = if prefix == "exit" {
            "exitPerimeter"
        } else {
            "entryPerimeter"
        };
        pairs.push((perimeter, String::from("0")));
    }
    pairs
}

/// Fields the layout pass computes (`edges.ts:322`).
fn is_derived_field(field: &str) -> bool {
    field.starts_with("derived") || field == "textPicture"
}

/// A part's box, placed by its connector rather than set by hand (`edges.ts:327`).
fn is_placement_field(field: &str) -> bool {
    matches!(
        field,
        "x" | "y" | "width" | "height" | "rotation" | "flipX" | "flipY"
    )
}

/// `keptEdge(graph, connector)` (`edges.ts:291`): the edge a connector was read from, while
/// neither it nor its parts nor the layers it joins changed what they draw.
fn kept_edge(graph: &Graph, connector: &SceneNode) -> R<Option<Value>> {
    let Some(source) = connector.source.value() else {
        return Ok(None);
    };
    let Some(kept) = source.drawio.value().cloned().flatten() else {
        return Ok(None);
    };
    let Some(parts) = graph.connector_sublayers(connector) else {
        return Ok(None);
    };
    let line = graph.node(&parts.line);
    let label = graph.node(&parts.label);
    let appears_edited = |node: &SceneNode| -> bool {
        node.source.value().is_some_and(|metadata| {
            metadata.edited_fields.iter().any(|field| {
                let field = text_of(field);
                !is_derived_field(&field) && !is_placement_field(&field)
            })
        })
    };
    if appears_edited(connector)
        || line.is_some_and(appears_edited)
        || label.is_some_and(appears_edited)
    {
        return Ok(None);
    }
    let mut starts: Vec<JsString> = Vec::new();
    if let Some(parent) = connector.parent_id.value().cloned().flatten() {
        starts.push(parent.clone());
    }
    if let Some(id) = connector
        .connector_start
        .value()
        .cloned()
        .flatten()
        .and_then(|end| end.node_id)
    {
        starts.push(id);
    }
    if let Some(id) = connector
        .connector_end
        .value()
        .cloned()
        .flatten()
        .and_then(|end| end.node_id)
    {
        starts.push(id);
    }
    for start in starts {
        let edited = graph.closest(&start, &mut |_g, layer| {
            let edited = layer.source.value().is_some_and(|metadata| {
                metadata
                    .edited_fields
                    .iter()
                    .any(|field| !is_derived_field(&text_of(field)))
            });
            Ok(layer.type_.value() == Some(&NodeType::Canvas) || edited)
        })?;
        if let Some(id) = edited
            && graph
                .node(&id)
                .is_some_and(|node| node.type_.value() != Some(&NodeType::Canvas))
        {
            return Ok(None);
        }
    }
    Ok(Some(kept_json(&kept)))
}

fn kept_json(kept: &DrawIoEdgeSource) -> Value {
    let mut values = Map::new();
    for (name, value) in &kept.style_values.0 {
        if let Slot::Value(value) = value {
            values.insert(text_of(name), string_value(&value.0));
        }
    }
    json!({
        "labelX": number_json(kept.label_x),
        "points": kept.points.iter().map(|p| point_json(p.x, p.y)).collect::<Vec<Value>>(),
        "sourcePoint": kept.source_point.as_ref().map(|p| point_json(p.x, p.y)),
        "styleNames": kept.style_names.iter().map(|n| string_value(&n.0)).collect::<Vec<Value>>(),
        "styleValues": Value::Object(values),
        "targetPoint": kept.target_point.as_ref().map(|p| point_json(p.x, p.y)),
    })
}

fn kept_geometry(kept: &Value) -> Value {
    let mut map = empty_geometry();
    map.insert(String::from("relative"), Value::Bool(true));
    map.insert(
        String::from("x"),
        kept.get("labelX").cloned().unwrap_or(Value::Null),
    );
    map.insert(
        String::from("points"),
        kept.get("points").cloned().unwrap_or_else(|| json!([])),
    );
    map.insert(
        String::from("sourcePoint"),
        kept.get("sourcePoint").cloned().unwrap_or(Value::Null),
    );
    map.insert(
        String::from("targetPoint"),
        kept.get("targetPoint").cloned().unwrap_or(Value::Null),
    );
    geometry(map)
}

/// A point in draw.io's axes.
type Point = (f64, f64);

/// A planned cell: its node, parent cell, kind, value, style, geometry and ends.
struct Cell {
    node: JsString,
    parent: String,
    kind: &'static str,
    value: Vec<u16>,
    style: Value,
    geometry: Value,
    source: Option<String>,
    target: Option<String>,
}

/// `PageWriter` (`export.ts:181`): one page's layers as draw.io cells, in drawing order.
struct PageWriter<'g> {
    graph: &'g mut Graph,
    cells: Vec<Cell>,
    ids: Vec<(JsString, String)>,
    drawn_ends: Vec<(String, Point, Point)>,
    origins: Vec<(String, (f64, f64))>,
    next: i64,
}

impl<'g> PageWriter<'g> {
    fn new(graph: &'g mut Graph) -> Self {
        PageWriter {
            graph,
            cells: Vec::new(),
            ids: Vec::new(),
            drawn_ends: Vec::new(),
            origins: vec![(String::from(LAYER_ID), (0.0, 0.0))],
            next: 2,
        }
    }

    fn id_of(&mut self, node: &JsString) -> String {
        if let Some((_, id)) = self.ids.iter().find(|(candidate, _)| candidate == node) {
            return id.clone();
        }
        let id = self.next.to_string();
        self.next += 1;
        self.ids.push((node.clone(), id.clone()));
        id
    }

    fn id_if_known(&self, node: &JsString) -> Option<String> {
        self.ids
            .iter()
            .find(|(candidate, _)| candidate == node)
            .map(|(_, id)| id.clone())
    }

    fn node_id(node: &SceneNode) -> JsString {
        node.id.value().cloned().unwrap_or_default()
    }

    fn origin_of(&self, parent: &str) -> (f64, f64) {
        self.origins
            .iter()
            .find(|(id, _)| id == parent)
            .map_or((0.0, 0.0), |(_, origin)| *origin)
    }

    fn node(&self, id: &JsString) -> Option<SceneNode> {
        self.graph.node(id).cloned()
    }

    fn place(&mut self, node: &SceneNode, parent: &str) -> Placed {
        let world = self.graph.world_matrix_of(node);
        placed(node, &world, self.origin_of(parent))
    }

    /// The box a layer covers on the page (`export.ts:229`).
    fn bounds(&mut self, node: &SceneNode, parent: &str) -> Value {
        let id = Self::node_id(node);
        let bounds = self
            .graph
            .compute_descendant_visual_bounds(&[id])
            .ok()
            .flatten();
        let Some(bounds) = bounds else {
            return geometry(self.place(node, parent).geometry);
        };
        let from = self.origin_of(parent);
        let mut map = empty_geometry();
        map.insert(String::from("x"), number_json(round(bounds.min_x - from.0)));
        map.insert(String::from("y"), number_json(round(bounds.min_y - from.1)));
        map.insert(
            String::from("width"),
            number_json(round(bounds.max_x - bounds.min_x)),
        );
        map.insert(
            String::from("height"),
            number_json(round(bounds.max_y - bounds.min_y)),
        );
        geometry(map)
    }

    fn push(&mut self, node: &SceneNode, parent: &str, kind: &'static str, cell: Cell) {
        let id = self.id_of(&Self::node_id(node));
        if kind == "vertex"
            && let (Some(x), Some(y)) = (
                cell.geometry.get("x").and_then(Value::as_f64),
                cell.geometry.get("y").and_then(Value::as_f64),
            )
        {
            let from = self.origin_of(parent);
            self.origins.push((id, (from.0 + x, from.1 + y)));
        }
        self.cells.push(Cell {
            node: Self::node_id(node),
            parent: parent.to_owned(),
            kind,
            ..cell
        });
    }

    fn write(&mut self, node_ids: &[JsString]) -> R<()> {
        let chosen: Vec<JsString> = node_ids.to_vec();
        let mut roots: Vec<JsString> = Vec::new();
        for id in &chosen {
            let Some(node) = self.node(id) else {
                continue;
            };
            let inside = match node.parent_id.value().cloned().flatten() {
                Some(parent) => self
                    .graph
                    .closest(&parent.clone(), &mut |_g, node| {
                        Ok(chosen.contains(&Self::node_id(node)))
                    })
                    .ok()
                    .flatten()
                    .is_some(),
                None => false,
            };
            if !inside {
                roots.push(id.clone());
            }
        }
        self.assign(&roots);
        for id in &roots {
            if let Some(node) = self.node(id) {
                let cell_parent = String::from(LAYER_ID);
                self.layer(&node, &cell_parent)?;
            }
        }
        self.free_stranded_ends();
        Ok(())
    }

    fn assign(&mut self, ids: &[JsString]) {
        for id in ids {
            let Some(node) = self.node(id) else {
                continue;
            };
            self.id_of(id);
            if !is_generated_frame(&node) {
                let children = node.child_ids.value().cloned().unwrap_or_default();
                self.assign(&children);
            }
        }
    }

    /// An edge end joined to a layer that has no cell goes as a free point where the line last
    /// ran (`export.ts:225`).
    fn free_stranded_ends(&mut self) {
        let written: Vec<String> = self
            .cells
            .iter()
            .map(|cell| self.id_if_known(&cell.node).unwrap_or_default())
            .collect();
        for index in 0..self.cells.len() {
            let cell_id = self.id_if_known(&self.cells[index].node);
            let Some(cell_id) = cell_id else {
                continue;
            };
            let drawn = self
                .drawn_ends
                .iter()
                .find(|(id, _, _)| *id == cell_id)
                .map(|(_, start, end)| (*start, *end));
            let Some(drawn) = drawn else {
                continue;
            };
            let source = self.cells[index].source.clone();
            if source
                .as_ref()
                .is_none_or(|source| !written.contains(source))
            {
                self.cells[index].source = None;
                if let Value::Object(geometry) = &mut self.cells[index].geometry {
                    geometry.insert(
                        String::from("sourcePoint"),
                        point_json(drawn.0.0, drawn.0.1),
                    );
                }
            }
            let target = self.cells[index].target.clone();
            if target
                .as_ref()
                .is_none_or(|target| !written.contains(target))
            {
                self.cells[index].target = None;
                if let Value::Object(geometry) = &mut self.cells[index].geometry {
                    geometry.insert(
                        String::from("targetPoint"),
                        point_json(drawn.1.0, drawn.1.1),
                    );
                }
            }
        }
    }

    fn children(&mut self, ids: &[JsString], parent: &str) -> R<()> {
        for id in ids {
            if let Some(child) = self.node(id) {
                self.layer(&child, parent)?;
            }
        }
        Ok(())
    }

    fn layer(&mut self, node: &SceneNode, parent: &str) -> R<()> {
        let placement = self.place(node, parent);
        let kind = node.type_.value().map(|t| t.as_str()).unwrap_or("");
        match kind {
            "SHAPE_WITH_TEXT" => return self.shape(node, parent, &placement),
            "TEXT" => {
                let mut values = vec![
                    ("html", Some(String::from("1"))),
                    ("whiteSpace", Some(String::from("wrap"))),
                    ("pairdrawName", name_values(node)?),
                ];
                values.extend(placed_values(
                    placement.rotation,
                    placement.flip_h,
                    placement.flip_v,
                ));
                values.extend(font_values(node));
                let cell = Cell {
                    kind: "",
                    parent: String::new(),
                    node: Self::node_id(node),
                    value: label_html(node),
                    style: style(&["text"], values),
                    geometry: geometry(placement.geometry.clone()),
                    source: None,
                    target: None,
                };
                self.push(node, parent, "vertex", cell);
            }
            "STICKY" => {
                let id = Self::node_id(node);
                let body = self
                    .graph
                    .sticky_sublayers(&id)
                    .and_then(|(body, _)| self.node(&key(&text_of(&body))));
                let value = body.as_ref().map_or_else(Vec::new, label_html);
                let font_size = body
                    .as_ref()
                    .map(|body| number(num(body.font_size.value())));
                let mut values = vec![
                    ("whiteSpace", Some(String::from("wrap"))),
                    ("html", Some(String::from("1"))),
                ];
                values.extend(paint_values(node));
                values.extend([
                    ("strokeColor", Some(String::from("none"))),
                    ("align", Some(String::from("left"))),
                    ("verticalAlign", Some(String::from("top"))),
                    ("spacing", Some(String::from("20"))),
                ]);
                values.extend(placed_values(
                    placement.rotation,
                    placement.flip_h,
                    placement.flip_v,
                ));
                values.push(("fontSize", font_size));
                let cell = Cell {
                    kind: "",
                    parent: String::new(),
                    node: Self::node_id(node),
                    value,
                    style: style(&[], values),
                    geometry: geometry(placement.geometry.clone()),
                    source: None,
                    target: None,
                };
                self.push(node, parent, "vertex", cell);
            }
            "SECTION" => {
                let mut values = vec![
                    ("html", Some(String::from("1"))),
                    ("startSize", Some(String::from("30"))),
                ];
                values.extend(paint_values(node));
                values.extend(placed_values(
                    placement.rotation,
                    placement.flip_h,
                    placement.flip_v,
                ));
                let cell = Cell {
                    kind: "",
                    parent: String::new(),
                    node: Self::node_id(node),
                    value: escape_text(&node.name.value().map_or_else(Vec::new, |n| n.0.clone())),
                    style: style(&["swimlane"], values),
                    geometry: geometry(placement.geometry.clone()),
                    source: None,
                    target: None,
                };
                self.push(node, parent, "vertex", cell);
                let id = self.id_of(&Self::node_id(node));
                let children = node.child_ids.value().cloned().unwrap_or_default();
                self.children(&children, &id)?;
            }
            "GROUP" => {
                let values = vec![("pairdrawName", name_values(node)?)];
                let bounds = self.bounds(node, parent);
                let cell = Cell {
                    kind: "",
                    parent: String::new(),
                    node: Self::node_id(node),
                    value: Vec::new(),
                    style: style(&["group"], values),
                    geometry: bounds,
                    source: None,
                    target: None,
                };
                self.push(node, parent, "vertex", cell);
                let id = self.id_of(&Self::node_id(node));
                let children = node.child_ids.value().cloned().unwrap_or_default();
                self.children(&children, &id)?;
            }
            "FRAME" => {
                let mut values = vec![
                    ("container", Some(String::from("1"))),
                    ("html", Some(String::from("1"))),
                ];
                values.push(("pairdrawName", name_values(node)?));
                values.extend(paint_values(node));
                values.extend(placed_values(
                    placement.rotation,
                    placement.flip_h,
                    placement.flip_v,
                ));
                let cell = Cell {
                    kind: "",
                    parent: String::new(),
                    node: Self::node_id(node),
                    value: Vec::new(),
                    style: style(&[], values),
                    geometry: geometry(placement.geometry.clone()),
                    source: None,
                    target: None,
                };
                self.push(node, parent, "vertex", cell);
                let id = self.id_of(&Self::node_id(node));
                let children = node.child_ids.value().cloned().unwrap_or_default();
                self.children(&children, &id)?;
            }
            "RECTANGLE" | "ELLIPSE" => {
                let corner = num(node.corner_radius.value());
                let names: &[&str] = if kind == "ELLIPSE" { &["ellipse"] } else { &[] };
                let mut values = vec![
                    ("pairdrawType", Some(kind.to_owned())),
                    (
                        "rounded",
                        if corner > 0.0 {
                            Some(String::from("1"))
                        } else {
                            None
                        },
                    ),
                    (
                        "pairdrawCornerRadius",
                        if corner > 0.0 {
                            Some(number(corner))
                        } else {
                            None
                        },
                    ),
                ];
                values.push(("pairdrawName", name_values(node)?));
                values.extend(placed_values(
                    placement.rotation,
                    placement.flip_h,
                    placement.flip_v,
                ));
                values.extend(paint_values(node));
                let cell = Cell {
                    kind: "",
                    parent: String::new(),
                    node: Self::node_id(node),
                    value: Vec::new(),
                    style: style(names, values),
                    geometry: geometry(placement.geometry.clone()),
                    source: None,
                    target: None,
                };
                self.push(node, parent, "vertex", cell);
            }
            "CONNECTOR" => return self.edge(node, parent),
            _ => {
                // `picture()`: the renderer's SVG export. No recorded case reaches it.
            }
        }
        Ok(())
    }

    fn shape(&mut self, node: &SceneNode, parent: &str, placement: &Placed) -> R<()> {
        let id = Self::node_id(node);
        let label = self
            .graph
            .get_children(&id)
            .first()
            .and_then(|child| self.node(child))
            .filter(|child| child.type_.value() == Some(&NodeType::Text));
        let shape = node
            .shape_with_text_type
            .value()
            .map_or("SQUARE", |t| t.as_str());
        let own_flip_h = drawio_shape_values(shape)
            .iter()
            .any(|(name, value)| *name == "flipH" && value == "1");
        let mut values: Vec<(&'static str, Option<String>)> = drawio_shape_values(shape)
            .into_iter()
            .map(|(name, value)| (name, Some(value)))
            .collect();
        values.push(("pairdrawName", name_values(node)?));
        values.push(("whiteSpace", Some(String::from("wrap"))));
        values.push(("html", Some(String::from("1"))));
        values.extend(paint_values(node));
        if let Some(label) = &label {
            values.extend(font_values(label));
        }
        let mut box_map = placement.geometry.clone();
        let mut rotation = placement.rotation;
        let mirrored = placement.flip_h || placement.flip_v;
        let quarter = !mirrored && rotation.abs() == 90.0 && shape == "TRIANGLE_UP";
        if quarter {
            values.push((
                "direction",
                Some(if rotation == 90.0 {
                    String::from("east")
                } else {
                    String::from("west")
                }),
            ));
            let width = num(node.width.value());
            let height = num(node.height.value());
            let x = box_map.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let y = box_map.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            box_map.insert(
                String::from("x"),
                number_json(round(x + (width - height) / 2.0)),
            );
            box_map.insert(
                String::from("y"),
                number_json(round(y + (height - width) / 2.0)),
            );
            box_map.insert(String::from("width"), number_json(round(height)));
            box_map.insert(String::from("height"), number_json(round(width)));
            rotation = 0.0;
        }
        values.extend(placed_values(
            rotation,
            placement.flip_h != own_flip_h,
            placement.flip_v,
        ));
        let value = label.as_ref().map_or_else(Vec::new, label_html);
        let cell = Cell {
            kind: "",
            parent: String::new(),
            node: id,
            value,
            style: style(&[], values),
            geometry: geometry(box_map),
            source: None,
            target: None,
        };
        self.push(node, parent, "vertex", cell);
        Ok(())
    }

    fn end(
        &mut self,
        node: &SceneNode,
        endpoint: Option<&ConnectorEndpoint>,
        prefix: &'static str,
    ) -> Vec<(&'static str, String)> {
        let Some(endpoint) = endpoint else {
            return Vec::new();
        };
        let Some(node_id) = endpoint.node_id.as_ref() else {
            return Vec::new();
        };
        let Some(target) = self.node(node_id) else {
            return Vec::new();
        };
        let Some(page) = endpoint_page_point(self.graph, node, &target, endpoint) else {
            return Vec::new();
        };
        let content_bounds = if is_cell_node(&target) {
            None
        } else {
            let id = Self::node_id(&target);
            self.graph
                .compute_descendant_visual_bounds(&[id])
                .ok()
                .flatten()
        };
        let world = self.graph.world_matrix_of(&target);
        placed_endpoint(&target, &world, page, content_bounds.as_ref(), prefix)
    }

    fn edge_geometry(&mut self, node: &SceneNode, parent: &str) -> Value {
        let to_page = self
            .graph
            .parent_world_matrix_of(node.parent_id.value().cloned().flatten().as_ref());
        let from = self.origin_of(parent);
        let at_pair = |point: (f64, f64)| {
            let mapped = matrix::map_point(&to_page, point.0, point.1);
            (round(mapped.0 - from.0), round(mapped.1 - from.1))
        };
        let at = |point: (f64, f64)| {
            let (x, y) = at_pair(point);
            point_json(x, y)
        };
        let drawn = self.graph.connector_route_ends(node);
        if let Some((start, end)) = drawn {
            let id = self.id_of(&Self::node_id(node));
            self.drawn_ends
                .push((id, at_pair((start.x, start.y)), at_pair((end.x, end.y))));
        }
        let along = node
            .connector_label_position
            .value()
            .cloned()
            .flatten()
            .map_or(0.0, |position| {
                if position.section == ConnectorLabelPositionSection::MiddleToStart {
                    -position.offset
                } else {
                    position.offset
                }
            });
        let start_free = node
            .connector_start
            .value()
            .cloned()
            .flatten()
            .and_then(|endpoint| endpoint.node_id)
            .is_none();
        let end_free = node
            .connector_end
            .value()
            .cloned()
            .flatten()
            .and_then(|endpoint| endpoint.node_id)
            .is_none();
        let mut map = empty_geometry();
        map.insert(String::from("relative"), Value::Bool(true));
        map.insert(String::from("x"), number_json(round(along)));
        map.insert(
            String::from("sourcePoint"),
            if start_free {
                drawn.map_or(Value::Null, |(start, _)| at((start.x, start.y)))
            } else {
                Value::Null
            },
        );
        map.insert(
            String::from("targetPoint"),
            if end_free {
                drawn.map_or(Value::Null, |(_, end)| at((end.x, end.y)))
            } else {
                Value::Null
            },
        );
        let points: Vec<Value> = self.waypoints(node).into_iter().map(at).collect();
        map.insert(String::from("points"), Value::Array(points));
        geometry(map)
    }

    /// The points a dragged connector bends through (`export.ts:519`).
    fn waypoints(&mut self, node: &SceneNode) -> Vec<(f64, f64)> {
        let line_type = node.connector_line_type.value();
        let curved = line_type == Some(&ConnectorLineType::Curved);
        let curve_handles = node.connector_curve_handles.value().cloned().flatten();
        let control_points = node.connector_control_points.value().map_or(0, Vec::len);
        if curved && curve_handles.is_some() {
            let Some(route) = self.graph.connector_route(node).ok().flatten() else {
                return Vec::new();
            };
            return route
                .pieces
                .first()
                .map(|piece| vec![piece_point(piece)])
                .unwrap_or_default();
        }
        if line_type != Some(&ConnectorLineType::Elbowed) || control_points == 0 {
            return Vec::new();
        }
        let Some(route) = self.graph.connector_route(node).ok().flatten() else {
            return Vec::new();
        };
        route
            .pieces
            .iter()
            .take(route.pieces.len().saturating_sub(1))
            .map(|piece| (piece.to.x, piece.to.y))
            .collect()
    }

    fn edge(&mut self, node: &SceneNode, parent: &str) -> R<()> {
        let Some(parts) = self.graph.connector_sublayers(node) else {
            return Ok(());
        };
        let line = self.node(&parts.line);
        let label = self.node(&parts.label);
        let kept = kept_edge(self.graph, node).ok().flatten();
        let drawn_geometry = self.edge_geometry(node, parent);
        let start_id = node
            .connector_start
            .value()
            .cloned()
            .flatten()
            .and_then(|endpoint| endpoint.node_id)
            .and_then(|id| self.id_if_known(&id));
        let end_id = node
            .connector_end
            .value()
            .cloned()
            .flatten()
            .and_then(|endpoint| endpoint.node_id)
            .and_then(|id| self.id_if_known(&id));
        let line_node = line.unwrap_or_else(|| node.clone());
        let has_label = label.is_some();
        let label_node = label.unwrap_or_else(|| node.clone());
        let line_type = node.connector_line_type.value();
        let mut values: Vec<(&'static str, Option<String>)> = vec![
            (
                "edgeStyle",
                if line_type == Some(&ConnectorLineType::Elbowed) {
                    Some(String::from("orthogonalEdgeStyle"))
                } else {
                    None
                },
            ),
            (
                "rounded",
                if line_type == Some(&ConnectorLineType::Elbowed) {
                    Some(String::from("1"))
                } else {
                    None
                },
            ),
            (
                "curved",
                if line_type == Some(&ConnectorLineType::Curved) {
                    Some(String::from("1"))
                } else {
                    None
                },
            ),
            ("html", Some(String::from("1"))),
            (
                "startArrow",
                Some(
                    arrow(
                        node.connector_start_cap
                            .value()
                            .copied()
                            .unwrap_or(StrokeCap::None),
                    )
                    .to_owned(),
                ),
            ),
            (
                "endArrow",
                Some(
                    arrow(
                        node.connector_end_cap
                            .value()
                            .copied()
                            .unwrap_or(StrokeCap::None),
                    )
                    .to_owned(),
                ),
            ),
        ];
        values.extend(line_values(&line_node));
        let start = node.connector_start.value().cloned().flatten();
        values.extend(
            self.end(node, start.as_ref(), "exit")
                .into_iter()
                .map(|(k, v)| (k, Some(v))),
        );
        let end = node.connector_end.value().cloned().flatten();
        values.extend(
            self.end(node, end.as_ref(), "entry")
                .into_iter()
                .map(|(k, v)| (k, Some(v))),
        );
        values.extend(font_values(&label_node));
        let style = match &kept {
            Some(kept) => json!({
                "names": kept.get("styleNames").cloned().unwrap_or_else(|| json!([])),
                "values": kept.get("styleValues").cloned().unwrap_or_else(|| json!({})),
            }),
            None => style(&[], values),
        };
        let value = if has_label
            && label_node
                .text
                .value()
                .is_some_and(|text| !text.0.is_empty())
        {
            label_html(&label_node)
        } else {
            Vec::new()
        };
        let cell = Cell {
            kind: "",
            parent: String::new(),
            node: Self::node_id(node),
            value,
            style,
            geometry: kept.as_ref().map_or(drawn_geometry, kept_geometry),
            source: start_id,
            target: end_id,
        };
        self.push(node, parent, "edge", cell);
        Ok(())
    }

    fn cells_json(&mut self) -> Vec<Value> {
        let mut out = Vec::new();
        for index in 0..self.cells.len() {
            let id = self
                .id_if_known(&self.cells[index].node)
                .unwrap_or_default();
            let visible = self
                .graph
                .node(&self.cells[index].node)
                .and_then(|node| node.visible.value().copied())
                .unwrap_or(true);
            let cell = &self.cells[index];
            out.push(json!({
                "id": id,
                "parent": cell.parent,
                "kind": cell.kind,
                "value": string_value(&cell.value),
                "style": cell.style,
                "geometry": cell.geometry,
                "visible": visible,
                "source": cell.source.as_ref().map_or(Value::Null, |s| Value::String(s.clone())),
                "target": cell.target.as_ref().map_or(Value::Null, |t| Value::String(t.clone())),
                "attributes": {},
            }));
        }
        out
    }
}

/// `pointAt(piece, 0.5)` (`pieces.ts`).
fn piece_point(piece: &Piece) -> (f64, f64) {
    let a = piece.from;
    let b = piece.to;
    let c1 = (a.x + piece.handle_from.x, a.y + piece.handle_from.y);
    let c2 = (b.x + piece.handle_to.x, b.y + piece.handle_to.y);
    let t = 0.5;
    let u = 1.0 - t;
    (
        u * u * u * a.x + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * b.x,
        u * u * u * a.y + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * b.y,
    )
}

/// `pageOf(graph, pageId, nodeIds?)` (`export.ts:552`).
pub fn page_of(graph: &mut Graph, page_id: &JsString, node_ids: Option<&[JsString]>) -> R<Value> {
    let page = graph.node(page_id).cloned();
    let ids = node_ids
        .map(<[JsString]>::to_vec)
        .or_else(|| page.as_ref().and_then(|p| p.child_ids.value().cloned()))
        .unwrap_or_default();
    let mut writer = PageWriter::new(graph);
    writer.write(&ids)?;
    let cells = writer.cells_json();
    let name = page
        .as_ref()
        .and_then(|p| p.name.value().cloned())
        .unwrap_or_else(|| key("Page"));
    let mut attributes = Map::new();
    attributes.insert(String::from("grid"), Value::String(String::from("1")));
    attributes.insert(String::from("gridSize"), Value::String(String::from("10")));
    Ok(json!({
        "id": string_value(&page_id.0),
        "name": string_value(&name.0),
        "attributes": Value::Object(attributes),
        "rootId": ROOT_ID,
        "layers": [{ "id": LAYER_ID, "name": "", "visible": true, "locked": false }],
        "cells": cells,
    }))
}

/// What a draw.io export holds (`export.ts:568`).
pub enum Target {
    Pages(Vec<JsString>),
    Selection {
        page: JsString,
        nodes: Option<Vec<JsString>>,
    },
}

/// `sceneGraphToDrawIO(graph, target)` (`export.ts:580`).
pub fn scene_graph_to_draw_io(graph: &mut Graph, target: &Target) -> R<Value> {
    let pages = match target {
        Target::Pages(ids) => ids
            .iter()
            .map(|id| page_of(graph, id, None))
            .collect::<R<Vec<Value>>>()?,
        Target::Selection { page, nodes } => {
            vec![page_of(graph, page, nodes.as_deref())?]
        }
    };
    Ok(json!({ "pages": pages, "unreadable": [] }))
}

/// `drawioWriteWarnings(graph)` (`warnings.ts:31`).
pub fn write_warnings(graph: &Graph) -> Value {
    let variables = graph.live_variables();
    if variables.is_empty() {
        return json!([]);
    }
    let collections: Vec<String> = graph
        .live_collections()
        .iter()
        .filter_map(|id| graph.vars().collections().get(id))
        .map(|collection| text_of(&collection.name))
        .collect();
    let layers = graph
        .nodes()
        .filter(|node| {
            node.bound_variables
                .value()
                .is_some_and(|record| !record.0.is_empty())
        })
        .count();
    json!([{
        "kind": "unbound-variables",
        "variables": variables.len(),
        "collections": collections,
        "layers": layers,
    }])
}

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{} {}", count, if count == 1 { one } else { many })
}

/// `drawioWriteWarningText(warning)` (`warnings.ts:41`).
pub fn warning_text(warning: &Value) -> String {
    let variables = warning
        .get("variables")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let collections: Vec<String> = warning
        .get("collections")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let layers = warning.get("layers").and_then(Value::as_u64).unwrap_or(0) as usize;
    let dropped = format!(
        "draw.io has no variables: {} in {} ({}) not written",
        counted(variables, "variable", "variables"),
        counted(collections.len(), "collection", "collections"),
        collections.join(", ")
    );
    if layers == 0 {
        return dropped;
    }
    let users = if layers == 1 {
        String::from("1 layer that uses one lost the binding")
    } else {
        format!(
            "{} that use them lost the binding",
            counted(layers, "layer", "layers")
        )
    };
    format!("{dropped}, and {users}")
}

fn json_text(value: &Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(value))
}

fn json_value(value: &Json) -> Value {
    serde_json::from_str(&json_text(value)).unwrap_or(Value::Null)
}

/// A schema error as the TS driver spells it (`drawioWrite`'s typed `file`).
fn file_expected(path: &str, what: &str) -> String {
    format!("InvalidOp: {path}: expected {what}")
}

fn expect_shape(condition: bool, path: &str, what: &str) -> R<()> {
    if condition {
        Ok(())
    } else {
        Err(file_expected(path, what))
    }
}

fn expect_string(value: Option<&Value>, path: &str) -> R<()> {
    expect_shape(value.is_some_and(Value::is_string), path, "string")
}

fn string_map(value: Option<&Value>, path: &str) -> R<()> {
    let Some(Value::Object(entries)) = value else {
        return Err(file_expected(path, "object of strings"));
    };
    for (key, entry) in entries {
        expect_string(Some(entry), &format!("{path}.{key}"))?;
    }
    Ok(())
}

fn drawio_point(value: &Value, path: &str) -> R<()> {
    expect_shape(value.is_object(), path, "a point")?;
    expect_shape(
        value.get("x").is_some_and(Value::is_number),
        &format!("{path}.x"),
        "number",
    )?;
    expect_shape(
        value.get("y").is_some_and(Value::is_number),
        &format!("{path}.y"),
        "number",
    )?;
    Ok(())
}

fn optional_point(value: Option<&Value>, path: &str) -> R<()> {
    match value {
        Some(Value::Null) => Ok(()),
        Some(point) => drawio_point(point, path),
        None => Err(file_expected(path, "a point")),
    }
}

fn drawio_geometry(value: Option<&Value>, path: &str) -> R<()> {
    let Some(geometry) = value else {
        return Err(file_expected(path, "object"));
    };
    expect_shape(geometry.is_object(), path, "object")?;
    for key in ["x", "y", "width", "height"] {
        expect_shape(
            geometry.get(key).is_some_and(Value::is_number),
            &format!("{path}.{key}"),
            "number",
        )?;
    }
    expect_shape(
        geometry.get("relative").is_some_and(Value::is_boolean),
        &format!("{path}.relative"),
        "boolean",
    )?;
    let points = geometry.get("points");
    expect_shape(
        points.is_some_and(Value::is_array),
        &format!("{path}.points"),
        "array",
    )?;
    if let Some(Value::Array(items)) = points {
        for (index, point) in items.iter().enumerate() {
            drawio_point(point, &format!("{path}.points[{index}]"))?;
        }
    }
    optional_point(geometry.get("sourcePoint"), &format!("{path}.sourcePoint"))?;
    optional_point(geometry.get("targetPoint"), &format!("{path}.targetPoint"))?;
    optional_point(geometry.get("offset"), &format!("{path}.offset"))
}

fn drawio_style(value: Option<&Value>, path: &str) -> R<()> {
    let Some(style) = value else {
        return Err(file_expected(path, "object"));
    };
    expect_shape(style.is_object(), path, "object")?;
    let names = style.get("names");
    expect_shape(
        names.is_some_and(Value::is_array),
        &format!("{path}.names"),
        "array of strings",
    )?;
    if let Some(Value::Array(items)) = names {
        for (index, name) in items.iter().enumerate() {
            expect_string(Some(name), &format!("{path}.names[{index}]"))?;
        }
    }
    string_map(style.get("values"), &format!("{path}.values"))
}

fn drawio_cell(value: Option<&Value>, path: &str) -> R<()> {
    let Some(cell) = value else {
        return Err(file_expected(path, "object"));
    };
    expect_shape(cell.is_object(), path, "object")?;
    expect_string(cell.get("id"), &format!("{path}.id"))?;
    expect_string(cell.get("parent"), &format!("{path}.parent"))?;
    expect_shape(
        cell.get("kind")
            .and_then(Value::as_str)
            .is_some_and(|kind| kind == "vertex" || kind == "edge"),
        &format!("{path}.kind"),
        "\"vertex\" or \"edge\"",
    )?;
    expect_string(cell.get("value"), &format!("{path}.value"))?;
    drawio_style(cell.get("style"), &format!("{path}.style"))?;
    drawio_geometry(cell.get("geometry"), &format!("{path}.geometry"))?;
    expect_shape(
        cell.get("visible").is_some_and(Value::is_boolean),
        &format!("{path}.visible"),
        "boolean",
    )?;
    expect_shape(
        matches!(cell.get("source"), Some(Value::Null | Value::String(_))),
        &format!("{path}.source"),
        "string or null",
    )?;
    expect_shape(
        matches!(cell.get("target"), Some(Value::Null | Value::String(_))),
        &format!("{path}.target"),
        "string or null",
    )?;
    string_map(cell.get("attributes"), &format!("{path}.attributes"))
}

fn drawio_layer(value: Option<&Value>, path: &str) -> R<()> {
    let Some(layer) = value else {
        return Err(file_expected(path, "object"));
    };
    expect_shape(layer.is_object(), path, "object")?;
    expect_string(layer.get("id"), &format!("{path}.id"))?;
    expect_string(layer.get("name"), &format!("{path}.name"))?;
    expect_shape(
        layer.get("visible").is_some_and(Value::is_boolean),
        &format!("{path}.visible"),
        "boolean",
    )?;
    expect_shape(
        layer.get("locked").is_some_and(Value::is_boolean),
        &format!("{path}.locked"),
        "boolean",
    )
}

fn drawio_page(value: &Value, path: &str) -> R<()> {
    expect_shape(value.is_object(), path, "object")?;
    expect_string(value.get("id"), &format!("{path}.id"))?;
    expect_string(value.get("name"), &format!("{path}.name"))?;
    string_map(value.get("attributes"), &format!("{path}.attributes"))?;
    expect_string(value.get("rootId"), &format!("{path}.rootId"))?;
    let layers = value.get("layers");
    expect_shape(
        layers.is_some_and(Value::is_array),
        &format!("{path}.layers"),
        "array",
    )?;
    if let Some(Value::Array(items)) = layers {
        for (index, layer) in items.iter().enumerate() {
            drawio_layer(Some(layer), &format!("{path}.layers[{index}]"))?;
        }
    }
    let cells = value.get("cells");
    expect_shape(
        cells.is_some_and(Value::is_array),
        &format!("{path}.cells"),
        "array",
    )?;
    if let Some(Value::Array(items)) = cells {
        for (index, cell) in items.iter().enumerate() {
            drawio_cell(Some(cell), &format!("{path}.cells[{index}]"))?;
        }
    }
    Ok(())
}

/// The `DrawIOFile` shape `drawioWrite`'s `file` takes, with the paths the TS driver reports.
fn validate_drawio_file(value: &Value) -> R<()> {
    expect_shape(value.is_object(), "file", "object")?;
    let pages = value.get("pages");
    expect_shape(pages.is_some_and(Value::is_array), "file.pages", "array")?;
    let unreadable = value.get("unreadable");
    expect_shape(
        unreadable.is_some_and(Value::is_array),
        "file.unreadable",
        "array of strings",
    )?;
    if let Some(Value::Array(names)) = unreadable {
        for (index, name) in names.iter().enumerate() {
            expect_string(Some(name), &format!("file.unreadable[{index}]"))?;
        }
    }
    if let Some(Value::Array(items)) = pages {
        for (index, page) in items.iter().enumerate() {
            drawio_page(page, &format!("file.pages[{index}]"))?;
        }
    }
    Ok(())
}

fn js_value_of_json(value: &Value) -> js_value::JsValue {
    let units: Vec<u16> = value.to_string().encode_utf16().collect();
    match js_json::parse(&units) {
        Some(json) => js_value::from_json(&json).unwrap_or(js_value::JsValue::Undefined),
        None => js_value::JsValue::Undefined,
    }
}

/// The `ExportResult` of `drawioFormat.writeDocument(graph)` (`formats.ts:250`).
pub fn write_result(graph: &mut Graph) -> R<String> {
    let page_ids = graph.get_pages(false);
    let file = scene_graph_to_draw_io(graph, &Target::Pages(page_ids))?;
    let text = write_draw_io_file(&file).map_err(|error| format!("Error: {error}"))?;
    let details = write_warnings(graph);
    let mut out = format!(
        "{{\"format\":\"drawio\",\"mimeType\":\"application/vnd.jgraph.mxfile\",\"extension\":\"drawio\",\"data\":{},\"encoding\":\"utf8\"",
        crate::e9::enc(&js_value::JsValue::String(text))
    );
    if details
        .as_array()
        .is_some_and(|warnings| !warnings.is_empty())
    {
        let texts: Vec<js_value::JsValue> = details
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .map(|warning| js_value::JsValue::string(&warning_text(warning)))
                    .collect()
            })
            .unwrap_or_default();
        out.push_str(&format!(
            ",\"warnings\":{},\"warningDetails\":{}",
            crate::e9::enc(&js_value::JsValue::Array(texts)),
            crate::e9::enc(&js_value_of_json(&details)),
        ));
    }
    out.push('}');
    Ok(out)
}

/// `drawioFormat.writeDocument(graph)` for the CLI: the file text and the warnings it prints.
pub fn document_bytes(graph: &mut Graph) -> R<(Vec<u8>, Vec<String>)> {
    let page_ids = graph.get_pages(false);
    let file = scene_graph_to_draw_io(graph, &Target::Pages(page_ids))?;
    let text = write_draw_io_file(&file).map_err(|error| format!("Error: {error}"))?;
    let warnings = write_warnings(graph)
        .as_array()
        .map(|items| items.iter().map(warning_text).collect())
        .unwrap_or_default();
    Ok((String::from_utf16_lossy(&text).into_bytes(), warnings))
}

/// The driver's `drawioWrite` operation.
pub fn drawio_write(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    // A raw `DrawIOFile` goes to the plain writer, as `writeDrawIOFile` takes one.
    if let Some(file) = field(op, "file") {
        let file = json_value(file);
        validate_drawio_file(&file)?;
        let text = write_draw_io_file(&file).map_err(|error| format!("Error: {error}"))?;
        return Ok(format!(
            "{{\"text\":{},\"warnings\":[],\"graph\":null}}",
            crate::e9::enc(&js_value::JsValue::String(text))
        ));
    }
    if let Some(source) = optional_text(op, "data")? {
        let source = String::from_utf16_lossy(&source.0);
        let file = drawio_read::parse_draw_io_file(
            source,
            &mut json!({ "remaining": 32.0 * 1024.0 * 1024.0 }),
        )?;
        if file.is_null() {
            return Err(invalid("\"data\" is not a draw.io file"));
        }
        let unreadable = file
            .get("unreadable")
            .and_then(Value::as_array)
            .map(|names| {
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<&str>>()
                    .join(", ")
            })
            .unwrap_or_default();
        if !unreadable.is_empty() {
            return Err(format!(
                "Error: Could not read the draw.io pages {unreadable}"
            ));
        }
        let mut graph = super::drawio::drawio_to_scene_graph(&file)?;
        apply_edits(&mut graph, op)?;
        let pages = graph.get_pages(false);
        super::layout::layout_authored_nodes(&mut graph, &pages)?;
        return finish(script, &mut graph, op);
    }
    finish(script, g, op)
}

fn finish(script: &mut Script, graph: &mut Graph, op: Op<'_>) -> R<String> {
    let target = if let Some(ids) = field(op, "pageIds") {
        let Json::Arr(items) = ids else {
            return Err(invalid("\"pageIds\" must be a list of strings"));
        };
        let ids = items
            .iter()
            .map(|item| match item {
                Json::Str(units) => Ok(JsString(units.clone())),
                _ => Err(invalid("\"pageIds\" must be a list of strings")),
            })
            .collect::<R<Vec<JsString>>>()?;
        Target::Pages(ids)
    } else if let Some(page) = optional_text(op, "pageId")? {
        let nodes = match field(op, "nodeIds") {
            Some(_) => Some(string_list(op, "nodeIds")?),
            None => None,
        };
        Target::Selection { page, nodes }
    } else {
        Target::Pages(graph.get_pages(false))
    };
    let file = scene_graph_to_draw_io(graph, &target)?;
    let text = write_draw_io_file(&file).map_err(|error| format!("Error: {error}"))?;
    let warnings = write_warnings(graph);
    let warning_texts: Vec<js_value::JsValue> = warnings
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|warning| js_value::JsValue::string(&warning_text(warning)))
                .collect()
        })
        .unwrap_or_default();
    let graph_dump = if optional_bool(op, "reread")? == Some(false) {
        String::from("null")
    } else {
        let reread = drawio_read::parse_draw_io_file(
            String::from_utf16_lossy(&text),
            &mut json!({ "remaining": 32.0 * 1024.0 * 1024.0 }),
        )?;
        let mut back = super::drawio::drawio_to_scene_graph(&reread)?;
        let pages = back.get_pages(false);
        super::layout::layout_authored_nodes(&mut back, &pages)?;
        super::graph_dump(script, &mut back)?
    };
    let graph_field = if graph_dump == "null" {
        String::from("null")
    } else {
        crate::e9::enc(&js_value::JsValue::string(&graph_dump))
    };
    Ok(format!(
        "{{\"text\":{},\"warnings\":{},\"graph\":{}}}",
        crate::e9::enc(&js_value::JsValue::String(text)),
        crate::e9::enc(&js_value::JsValue::Array(warning_texts)),
        graph_field
    ))
}

fn string_list(op: Op<'_>, name: &str) -> R<Vec<JsString>> {
    match field(op, name) {
        None => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(units) => Ok(JsString(units.clone())),
                _ => Err(invalid(format!("\"{name}\" must be a list of strings"))),
            })
            .collect(),
        Some(_) => Err(invalid(format!("\"{name}\" must be a list of strings"))),
    }
}

fn optional_bool(op: Op<'_>, name: &str) -> R<Option<bool>> {
    match field(op, name) {
        None => Ok(None),
        Some(Json::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(invalid(format!("\"{name}\" must be a boolean"))),
    }
}

fn apply_edits(graph: &mut Graph, op: Op<'_>) -> R<()> {
    let edits = match field(op, "edits") {
        None => return Ok(()),
        Some(Json::Arr(edits)) => edits,
        Some(_) => return Err(invalid("\"edits\" must be a list of {op}")),
    };
    for edit in edits {
        let kind = match edit.get("op") {
            Some(Json::Str(units)) => String::from_utf16_lossy(units),
            _ => return Err(invalid("\"edits\" must be a list of {op}")),
        };
        let id = |name: &str| -> R<JsString> {
            match edit.get(name) {
                Some(Json::Str(units)) => Ok(JsString(units.clone())),
                _ => Err(invalid(format!("edit \"{kind}\" needs \"{name}\""))),
            }
        };
        match kind.as_str() {
            "update" => {
                let changes = edit
                    .get("changes")
                    .ok_or_else(|| invalid("edit \"update\" needs \"changes\""))?;
                let patch: NodePatch = decode_node_patch(&json_text(changes))?;
                graph.update_node(&id("id")?, patch)?;
            }
            "delete" => graph.delete_node(&id("id")?)?,
            "create" => {
                let type_text = match edit.get("type") {
                    Some(Json::Str(units)) => String::from_utf16_lossy(units),
                    _ => return Err(invalid("edit \"create\" needs \"type\"")),
                };

                NodeType::from_units(&type_text.encode_utf16().collect::<Vec<u16>>())
                    .ok_or_else(|| invalid("edit \"create\" needs a node type"))?;
                let fields = edit
                    .get("fields")
                    .map(|value| decode_node_patch(&json_text(value)))
                    .transpose()?
                    .unwrap_or_default();
                graph.create_node(&type_text, &id("parentId")?, &fields)?;
            }
            "addPage" => {
                let name = id("name")?;
                graph.add_page(&name)?;
            }
            _ => {
                return Err(invalid(
                    "edit \"op\" must be update, delete, create or addPage",
                ));
            }
        }
    }
    Ok(())
}
