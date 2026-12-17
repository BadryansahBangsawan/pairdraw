//! `flowchart/layers.ts`: a parsed flowchart added to the graph as FigJam layers.

use std::collections::{HashMap, HashSet};

use core_editor::e5::shapes::new_layer_defaults;
use indexmap::IndexMap;
use mermaid::{Edge, Flowchart, Label, Node, Subgraph};
use scene_graph::matrix::{IDENTITY, invert, map_point, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::connectors::{
    CONNECTOR_LABEL_PADDING, Piece, Pt, Side, elbow_control_points,
};
use scene_graph::scene::shape_with_text::{label_box, shape_kind};
use scene_graph::types::{
    Color, ConnectorEndpoint, ConnectorLineType, ConnectorMagnet, Field, JsString, LayoutAlignSelf,
    NodeField, NodePatch, SceneNode, SceneNodeTextTruncation, Slot, StrokeCap, TextAutoResize,
    Vector, decode_node_patch,
};
use serde_json::{Map, Value, json};

use crate::shapes::fig_jam_shape;
use crate::styles::{FlowStyle, declarations_for, read_style};

/// Shape widths Mermaid's labels fit between, and how wide a label runs before it wraps.
const MIN_SHAPE_WIDTH: f64 = 96.0;
const MAX_SHAPE_WIDTH: f64 = 320.0;
const LABEL_LINE_WIDTH: f64 = 200.0;
/// The height a shape starts from; a label of more lines makes it taller.
const SHAPE_HEIGHT: f64 = 56.0;

/// How much wider Mermaid draws a thick edge, `==>`, than a normal one.
const THICK: f64 = 1.5;

/// Wider than any label lays out, for measuring one on a single line.
const UNWRAPPED: f64 = 100_000.0;

/// Where an arrangement goes in its parent.
#[derive(Clone, Copy)]
pub enum Placement {
    TopLeft { x: f64, y: f64 },
    Center { x: f64, y: f64 },
}

impl Default for Placement {
    fn default() -> Placement {
        Placement::TopLeft { x: 0.0, y: 0.0 }
    }
}

/// What a flowchart became.
pub struct FlowchartLayers {
    /// The layers added to the parent, in order.
    pub ids: Vec<JsString>,
    /// The layer each node and subgraph became, by its Mermaid id.
    pub layers: IndexMap<String, JsString>,
    /// The connector each drawn edge became, by its Mermaid id.
    pub connectors: IndexMap<String, JsString>,
}

type Obj = Map<String, Value>;

fn number(value: f64) -> Value {
    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
}

fn object(value: Value) -> Option<Obj> {
    match value {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

fn decode(map: &Obj) -> Result<NodePatch, String> {
    decode_node_patch(&Value::Object(map.clone()).to_string())
}

fn defaults(kind: &str) -> Result<Obj, String> {
    match new_layer_defaults(kind)? {
        Some(json) => object(serde_json::from_str(&json).map_err(|error| error.to_string())?)
            .ok_or_else(|| "Error: new layer defaults are not an object".to_owned()),
        None => Ok(Obj::new()),
    }
}

/// A solid paint.
fn solid(color: &Color) -> Value {
    json!({
        "type": "SOLID",
        "color": {
            "r": number(color.r),
            "g": number(color.g),
            "b": number(color.b),
            "a": number(color.a),
        },
        "opacity": 1,
        "visible": true,
    })
}

fn color_value(color: &Color) -> Value {
    json!({
        "r": number(color.r),
        "g": number(color.g),
        "b": number(color.b),
        "a": number(color.a),
    })
}

/// Solid black, the base of a Mermaid stroke that names no colour.
const BLACK: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

/// Whether `c` is a line terminator, which a regular expression's `.` does not match.
fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn starts_with(chars: &[char], at: usize, opener: &[char]) -> bool {
    chars.len() >= at + opener.len() && &chars[at..at + opener.len()] == opener
}

/// JS `text.replace(/(a|b)(.+?)\1/g, '$2')`: at each position the first opener wins, the content
/// runs at least one character without a line terminator, and scanning resumes after the match.
fn strip_delimiters(text: &str, openers: &[&[char]]) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        let mut found: Option<(usize, usize, usize)> = None;
        for opener in openers {
            if !starts_with(&chars, index, opener) {
                continue;
            }
            let start = index + opener.len();
            let mut close = start + 1;
            while close <= chars.len() {
                if chars[start..close].iter().any(|c| is_line_terminator(*c)) {
                    break;
                }
                if starts_with(&chars, close, opener) {
                    found = Some((start, close, opener.len()));
                    break;
                }
                close += 1;
            }
            if found.is_some() {
                break;
            }
        }
        match found {
            Some((start, close, len)) => {
                out.extend(chars[start..close].iter());
                index = close + len;
            }
            None => {
                out.push(chars[index]);
                index += 1;
            }
        }
    }
    out
}

/// Markdown's emphasis marks taken out, which a label shows as plain text for now.
fn label_text(label: &Label) -> String {
    if label.format == "text" {
        return label.text.clone();
    }
    let bold: [&[char]; 2] = [&['*', '*'], &['_', '_']];
    let italic: [&[char]; 2] = [&['*'], &['_']];
    strip_delimiters(&strip_delimiters(&label.text, &bold), &italic)
}

fn styled_fills(layer: &Obj, style: &FlowStyle) -> Option<Value> {
    match &style.fill {
        None => layer.get("fills").cloned(),
        Some(None) => Some(json!([])),
        Some(Some(color)) => Some(json!([solid(color)])),
    }
}

/// A stroke with a Mermaid style's colour, width, and dashes over it.
fn styled_stroke(base: &Obj, style: &FlowStyle) -> Obj {
    let mut stroke = base.clone();
    if let Some(Some(color)) = &style.stroke {
        stroke.insert("color".to_owned(), color_value(color));
    }
    if let Some(width) = style.stroke_width {
        stroke.insert("weight".to_owned(), number(width));
    }
    if let Some(dashes) = &style.dash_pattern {
        stroke.insert(
            "dashPattern".to_owned(),
            Value::Array(dashes.iter().map(|dash| number(*dash)).collect()),
        );
    }
    stroke.insert("align".to_owned(), Value::String("CENTER".to_owned()));
    stroke
}

/// A layer's paint with a Mermaid style over it: fill, outline colour, width, and dashes.
fn painted(layer: Obj, style: &FlowStyle) -> Obj {
    let mut result = layer.clone();
    if let Some(fills) = styled_fills(&layer, style) {
        result.insert("fills".to_owned(), fills);
    }
    if style.stroke == Some(None) {
        result.insert("strokes".to_owned(), json!([]));
        return result;
    }
    if style.stroke.is_none() && style.stroke_width.is_none() && style.dash_pattern.is_none() {
        return result;
    }
    let base = layer
        .get("strokes")
        .and_then(Value::as_array)
        .and_then(|strokes| strokes.first())
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_else(|| {
            let mut base = object(solid(&BLACK)).unwrap_or_default();
            base.insert("weight".to_owned(), number(1.0));
            base.insert("align".to_owned(), Value::String("CENTER".to_owned()));
            base
        });
    let stroke = styled_stroke(&base, style);
    let weight = stroke.get("weight").cloned().unwrap_or_else(|| number(1.0));
    result.insert("strokes".to_owned(), json!([stroke]));
    result.insert("strokeWeight".to_owned(), weight);
    if let Some(dashes) = &style.dash_pattern {
        result.insert(
            "dashPattern".to_owned(),
            Value::Array(dashes.iter().map(|dash| number(*dash)).collect()),
        );
    }
    result
}

/// Arrowheads as FigJam ends: Mermaid's filled triangle, dot, and cross.
fn cap(arrow: &str) -> StrokeCap {
    match arrow {
        "arrow" => StrokeCap::ArrowEquilateral,
        "circle" => StrokeCap::CircleFilled,
        "cross" => StrokeCap::ArrowLines,
        _ => StrokeCap::None,
    }
}

fn free_endpoint() -> ConnectorEndpoint {
    ConnectorEndpoint {
        magnet: ConnectorMagnet::None,
        node_id: None,
        position: Vector { x: 0.0, y: 0.0 },
    }
}

struct Builder<'a> {
    graph: &'a mut Graph,
    parent_id: JsString,
    chart: &'a Flowchart,
    /// Where each node and subgraph sits: the subgraph holding it, if any.
    enclosing: HashMap<String, String>,
    by_id: HashMap<String, Subgraph>,
    layers: IndexMap<String, JsString>,
    connectors: IndexMap<String, JsString>,
}

fn parent_id(node: &SceneNode) -> Option<JsString> {
    node.parent_id.value().and_then(|parent| parent.clone())
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

impl<'a> Builder<'a> {
    fn new(graph: &'a mut Graph, parent_id: JsString, chart: &'a Flowchart) -> Builder<'a> {
        let mut enclosing = HashMap::new();
        for subgraph in &chart.subgraphs {
            for member in &subgraph.members {
                enclosing.insert(member.clone(), subgraph.id.clone());
            }
        }
        let by_id = chart
            .subgraphs
            .iter()
            .map(|subgraph| (subgraph.id.clone(), subgraph.clone()))
            .collect();
        Builder {
            graph,
            parent_id,
            chart,
            enclosing,
            by_id,
            layers: IndexMap::new(),
            connectors: IndexMap::new(),
        }
    }

    /// The layer a node or subgraph goes in: its subgraph's section, or the diagram's parent.
    fn parent_of(&self, id: &str) -> JsString {
        self.enclosing
            .get(id)
            .and_then(|subgraph| self.layers.get(subgraph))
            .cloned()
            .unwrap_or_else(|| self.parent_id.clone())
    }

    fn create_section(&mut self, id: &str) -> Result<(), String> {
        if self.layers.contains_key(id) {
            return Ok(());
        }
        let Some(subgraph) = self.by_id.get(id).cloned() else {
            return Ok(());
        };
        if let Some(outer) = self.enclosing.get(id).cloned() {
            self.create_section(&outer)?;
        }
        let style = read_style(&declarations_for(
            &self.chart.class_defs,
            &subgraph.classes,
            &subgraph.styles,
        ));
        let mut fields = painted(defaults("SECTION")?, &style);
        let name = label_text(&subgraph.title);
        let name = if name.is_empty() {
            subgraph.id.clone()
        } else {
            name
        };
        fields.insert("name".to_owned(), Value::String(name));
        let parent = self.parent_of(id);
        let section = self
            .graph
            .create_node("SECTION", &parent, &decode(&fields)?)?;
        self.layers.insert(id.to_owned(), section);
        Ok(())
    }

    fn sections(&mut self) -> Result<(), String> {
        let ids: Vec<String> = self.chart.subgraphs.iter().map(|s| s.id.clone()).collect();
        for id in ids {
            self.create_section(&id)?;
        }
        Ok(())
    }

    fn shape(&mut self, node: &Node) -> Result<(), String> {
        let kind = fig_jam_shape(node.shape);
        let style = read_style(&declarations_for(
            &self.chart.class_defs,
            &node.classes,
            &node.styles,
        ));
        let mut own = defaults("SHAPE_WITH_TEXT")?;
        // Mermaid's text block draws its label alone.
        if node.shape == "text" {
            own.insert("fills".to_owned(), json!([]));
            own.insert("strokes".to_owned(), json!([]));
        }
        let mut props = painted(own, &style);
        let text = label_text(&node.label);
        props.insert(
            "shapeWithTextType".to_owned(),
            Value::String(kind.type_.as_str().to_owned()),
        );
        props.insert("flipY".to_owned(), Value::Bool(kind.flip_y));
        props.insert("width".to_owned(), number(MIN_SHAPE_WIDTH));
        props.insert(
            "height".to_owned(),
            number(if kind.round {
                MIN_SHAPE_WIDTH
            } else {
                SHAPE_HEIGHT
            }),
        );
        props.insert("shapeTruncates".to_owned(), Value::Bool(false));
        let first = text.split('\n').next().unwrap_or_default().trim();
        props.insert(
            "name".to_owned(),
            Value::String(if first.is_empty() {
                node.id.clone()
            } else {
                first.to_owned()
            }),
        );
        let mut label = Obj::new();
        label.insert("text".to_owned(), Value::String(text.clone()));
        if let Some(color) = &style.color {
            label.insert("fills".to_owned(), json!([solid(color)]));
        }
        let parent = self.parent_of(&node.id);
        let shape =
            self.graph
                .create_shape_with_text(&parent, &decode(&props)?, &decode(&label)?)?;
        self.layers.insert(node.id.clone(), shape);
        Ok(())
    }

    /// Widens a node's shape until its label runs no wider than a line, as Mermaid sizes it.
    fn fit_width(&mut self, node: &Node) -> Result<(), String> {
        let Some(layer) = self.layers.get(&node.id).cloned() else {
            return Ok(());
        };
        let Some(shape) = self.graph.node(&layer).cloned() else {
            return Ok(());
        };
        let round = fig_jam_shape(node.shape).round;
        let width = shape_with_text_width_for(
            self.graph,
            &shape,
            MIN_SHAPE_WIDTH,
            MAX_SHAPE_WIDTH,
            LABEL_LINE_WIDTH,
            |candidate| {
                if round { candidate } else { SHAPE_HEIGHT }
            },
        )?;
        let height = if round { width } else { SHAPE_HEIGHT };
        let fields = decode_node_patch(&format!(
            "{{\"width\":{},\"height\":{},\"shapeUserHeight\":{}}}",
            serde_json::to_string(&number(width)).unwrap_or_default(),
            serde_json::to_string(&number(height)).unwrap_or_default(),
            serde_json::to_string(&number(height)).unwrap_or_default(),
        ))?;
        self.graph.update_node(&layer, fields)?;
        Ok(())
    }

    /// A connector for each drawn edge, its ends free until the layout places them.
    fn connector(&mut self, edge: &Edge) -> Result<(), String> {
        if edge.stroke == "invisible" {
            return Ok(());
        }
        let style = read_style(&edge.styles);
        let text = edge.label.as_ref().map(label_text).unwrap_or_default();
        let connector = self.graph.create_connector(
            &self.parent_id.clone(),
            free_endpoint(),
            free_endpoint(),
            Some(ConnectorLineType::Elbowed),
            Some(cap(edge.start_arrow)),
            Some(cap(edge.end_arrow)),
            Some(&JsString::from(text.as_str())),
            NodePatch::default(),
        )?;
        if let Some(parts) = self
            .graph
            .node(&connector)
            .cloned()
            .and_then(|node| self.graph.connector_sublayers(&node))
        {
            if let Some(line) = self.graph.node(&parts.line).cloned()
                && let Some(stroke) = line
                    .strokes
                    .value()
                    .and_then(|strokes| strokes.first())
                    .cloned()
            {
                let weight = if edge.stroke == "thick" {
                    stroke.weight * THICK
                } else {
                    stroke.weight
                };
                let base = stroke_fields(&stroke, weight, edge.stroke == "dotted");
                let mut styled = styled_stroke(&base, &style);
                let weight = styled
                    .get("weight")
                    .and_then(Value::as_f64)
                    .unwrap_or(weight);
                let dashes = styled.get("dashPattern").and_then(Value::as_array).cloned();
                let mut fields = Obj::new();
                fields.insert(
                    "strokes".to_owned(),
                    if style.stroke == Some(None) {
                        json!([])
                    } else {
                        json!([styled_value(&mut styled)])
                    },
                );
                fields.insert("strokeWeight".to_owned(), number(weight));
                fields.insert(
                    "dashPattern".to_owned(),
                    dashes.map_or_else(|| json!([]), Value::Array),
                );
                self.graph.update_node(&parts.line, decode(&fields)?)?;
            }
            if let Some(color) = &style.color {
                let mut fields = Obj::new();
                fields.insert("fills".to_owned(), json!([solid(color)]));
                self.graph.update_node(&parts.label, decode(&fields)?)?;
            }
        }
        self.connectors.insert(edge.id.clone(), connector);
        Ok(())
    }

    /// `connectorLabelSize`, or `None` for a connector without a label.
    fn edge_label_size(&self, edge: &Edge) -> Option<(f64, f64)> {
        let connector = self.connectors.get(&edge.id)?;
        let node = self.graph.node(connector)?;
        let parts = self.graph.connector_sublayers(node)?;
        let label = self.graph.node(&parts.label)?;
        let text = label.text.value()?;
        if text.0.is_empty() {
            return None;
        }
        Some((
            label.width.value().copied().unwrap_or(0.0) + 2.0 * CONNECTOR_LABEL_PADDING,
            label.height.value().copied().unwrap_or(0.0) + 2.0 * CONNECTOR_LABEL_PADDING,
        ))
    }

    fn arrangement_input(&self) -> Result<String, String> {
        let size = |id: &str| -> (f64, f64) {
            let node = self.layers.get(id).and_then(|layer| self.graph.node(layer));
            node.map_or((MIN_SHAPE_WIDTH, SHAPE_HEIGHT), |node| {
                (
                    node.width.value().copied().unwrap_or(MIN_SHAPE_WIDTH),
                    node.height.value().copied().unwrap_or(SHAPE_HEIGHT),
                )
            })
        };
        let boxes: Vec<Value> = self
            .chart
            .nodes
            .iter()
            .map(|node| {
                let (width, height) = size(&node.id);
                let mut boxed = json!({
                    "id": node.id,
                    "width": number(width),
                    "height": number(height),
                });
                if let Some(group) = self.enclosing.get(&node.id) {
                    boxed["group"] = Value::String(group.clone());
                }
                boxed
            })
            .collect();
        let groups: Vec<Value> = self
            .chart
            .subgraphs
            .iter()
            .map(|subgraph| {
                let mut group = json!({ "id": subgraph.id });
                if let Some(outer) = self.enclosing.get(&subgraph.id) {
                    group["group"] = Value::String(outer.clone());
                }
                group
            })
            .collect();
        let edges: Vec<Value> = self
            .chart
            .edges
            .iter()
            .map(|edge| {
                let mut routed = json!({ "id": edge.id, "from": edge.from, "to": edge.to });
                if let Some((width, height)) = self.edge_label_size(edge) {
                    routed["label"] = json!({ "width": number(width), "height": number(height) });
                }
                routed
            })
            .collect();
        let input = json!({
            "layout": "flow",
            "direction": self.chart.direction.as_str(),
            "boxes": boxes,
            "groups": groups,
            "edges": edges,
        });
        Ok(json!({ "input": input }).to_string())
    }
}

/// The JSON fields of a stroke, for a style to paint over.
fn stroke_fields(stroke: &scene_graph::types::Stroke, weight: f64, dotted: bool) -> Obj {
    let mut fields = object(solid(&color_of(stroke))).unwrap_or_default();
    fields.insert("weight".to_owned(), number(weight));
    fields.insert(
        "align".to_owned(),
        Value::String(stroke.align.as_str().to_owned()),
    );
    if let Some(cap) = stroke.cap.value() {
        fields.insert("cap".to_owned(), Value::String(cap.as_str().to_owned()));
    }
    if let Some(join) = stroke.join.value() {
        fields.insert("join".to_owned(), Value::String(join.as_str().to_owned()));
    }
    fields.insert(
        "dashPattern".to_owned(),
        if dotted {
            json!([number(weight * 2.0), number(weight * 2.0)])
        } else {
            json!([])
        },
    );
    fields
}

fn color_of(stroke: &scene_graph::types::Stroke) -> Color {
    Color {
        r: stroke.color.r,
        g: stroke.color.g,
        b: stroke.color.b,
        a: stroke.color.a,
    }
}

fn styled_value(stroke: &mut Obj) -> Value {
    Value::Object(std::mem::take(stroke))
}

/// `shapeWithTextLabel(graph, shape)`: the shape's one text sublayer.
fn shape_with_text_label(g: &Graph, shape: &SceneNode) -> Option<JsString> {
    if kind(shape) != "SHAPE_WITH_TEXT" {
        return None;
    }
    let id = shape.id.value()?;
    let children = g.get_children(id);
    let [only] = children.as_slice() else {
        return None;
    };
    (g.node(only).map(kind) == Some("TEXT")).then(|| only.clone())
}

/// The narrowest whole width, from `min` to `max`, whose label box holds the shape's label in
/// lines no wider than `line_width`, with the height `height_for` gives each width.
fn shape_with_text_width_for(
    g: &Graph,
    shape: &SceneNode,
    min: f64,
    max: f64,
    line_width: f64,
    height_for: impl Fn(f64) -> f64,
) -> Result<f64, String> {
    let Some(label) = shape_with_text_label(g, shape).and_then(|id| g.node(&id).cloned()) else {
        return Ok(min);
    };
    let has_text = label.text.value().is_some_and(|text| !text.0.is_empty());
    if !has_text {
        return Ok(min);
    }
    // `wholeText(label, UNWRAPPED)`: a label's whole text on one line, not cut short by a
    // truncation it already has, measured as the canvas lays it out.
    let mut whole = label.clone();
    whole.text_auto_resize = Field::Value(TextAutoResize::Height);
    whole.layout_align_self = Field::Value(LayoutAlignSelf::Stretch);
    whole.text_truncation = Field::Value(SceneNodeTextTruncation::Disabled);
    whole.max_lines = Field::Value(None);
    whole.width = Field::Value(UNWRAPPED);
    let natural = core_editor::e6::measured_text_size(&whole, Some(UNWRAPPED)).0;
    let needed = natural.ceil().min(line_width);
    let kind = shape_kind(shape);
    let holds = |width: f64| -> Result<bool, String> {
        Ok(label_box(kind, width, height_for(width))?.width >= needed)
    };
    if holds(min)? {
        return Ok(min);
    }
    if !holds(max)? {
        return Ok(max);
    }
    let mut low = min;
    let mut high = max;
    while high - low > 1.0 {
        let middle = ((low + high) / 2.0).floor();
        if holds(middle)? {
            high = middle;
        } else {
            low = middle;
        }
    }
    Ok(high)
}

fn side_magnet(side: Option<Side>) -> ConnectorMagnet {
    match side {
        Some(Side::Top) => ConnectorMagnet::Top,
        Some(Side::Right) => ConnectorMagnet::Right,
        Some(Side::Bottom) => ConnectorMagnet::Bottom,
        Some(Side::Left) => ConnectorMagnet::Left,
        None => ConnectorMagnet::Auto,
    }
}

fn bound(id: &JsString, magnet: ConnectorMagnet) -> ConnectorEndpoint {
    ConnectorEndpoint {
        magnet,
        node_id: Some(id.clone()),
        position: Vector { x: 0.0, y: 0.0 },
    }
}

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

struct Route {
    start_side: Option<Side>,
    end_side: Option<Side>,
    points: Vec<(f64, f64)>,
}

struct Arrangement {
    boxes: IndexMap<String, Rect>,
    groups: IndexMap<String, Rect>,
    edges: IndexMap<String, Route>,
}

fn parse_arrangement(text: &str) -> Result<Arrangement, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    let ok = value
        .get("ok")
        .ok_or_else(|| "Error: the arrangement answered nothing".to_owned())?;
    let rect = |value: &Value| -> Result<Rect, String> {
        let read = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("Error: the arrangement has no {key}"))
        };
        Ok(Rect {
            x: read("x")?,
            y: read("y")?,
            width: read("width")?,
            height: read("height")?,
        })
    };
    let list = |key: &str| -> Vec<(String, Value)> {
        ok.get(key)
            .and_then(Value::as_array)
            .map(|pairs| {
                pairs
                    .iter()
                    .filter_map(|pair| {
                        let pair = pair.as_array()?;
                        Some((pair.first()?.as_str()?.to_owned(), pair.get(1)?.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut boxes = IndexMap::new();
    for (id, value) in list("boxes") {
        boxes.insert(id, rect(&value)?);
    }
    let mut groups = IndexMap::new();
    for (id, value) in list("groups") {
        groups.insert(id, rect(&value)?);
    }
    let side = |value: &Value, key: &str| -> Option<Side> {
        Some(match value.get(key)?.as_str()? {
            "TOP" => Side::Top,
            "RIGHT" => Side::Right,
            "BOTTOM" => Side::Bottom,
            "LEFT" => Side::Left,
            _ => return None,
        })
    };
    let mut edges = IndexMap::new();
    for (id, value) in list("edges") {
        let points = value
            .get("points")
            .and_then(Value::as_array)
            .map(|points| {
                points
                    .iter()
                    .filter_map(|point| {
                        Some((point.get("x")?.as_f64()?, point.get("y")?.as_f64()?))
                    })
                    .collect()
            })
            .unwrap_or_default();
        edges.insert(
            id,
            Route {
                start_side: side(&value, "startSide"),
                end_side: side(&value, "endSide"),
                points,
            },
        );
    }
    Ok(Arrangement {
        boxes,
        groups,
        edges,
    })
}

/// `runConnectorAlong`: an elbow through right-angled route points.
fn run_connector_along(
    g: &mut Graph,
    connector_id: &JsString,
    route: &[(f64, f64)],
) -> Result<(), String> {
    g.layout_connector(connector_id, false, false)?;
    let Some(node) = g.node(connector_id).cloned() else {
        return Ok(());
    };
    let pieces: Vec<Piece> = route
        .windows(2)
        .map(|pair| Piece {
            from: Pt {
                x: pair[0].0,
                y: pair[0].1,
            },
            to: Pt {
                x: pair[1].0,
                y: pair[1].1,
            },
            handle_from: Pt { x: 0.0, y: 0.0 },
            handle_to: Pt { x: 0.0, y: 0.0 },
        })
        .collect();
    let node_x = node.x.value().copied().unwrap_or(0.0);
    let node_y = node.y.value().copied().unwrap_or(0.0);
    let controls: Vec<scene_graph::types::ConnectorControlPoint> = elbow_control_points(&pieces)
        .into_iter()
        .map(|control| scene_graph::types::ConnectorControlPoint {
            position: Vector {
                x: control.position.x - node_x,
                y: control.position.y - node_y,
            },
            ..control
        })
        .collect();
    g.update_node(
        connector_id,
        NodePatch(vec![NodeField::Connectorcontrolpoints(Slot::Value(
            controls,
        ))]),
    )?;
    g.layout_connector(connector_id, false, false)?;
    Ok(())
}

/// Joins a connector to the layers at its edge's ends by the sides the route takes.
fn join_connector(
    g: &mut Graph,
    connector_id: &JsString,
    start: &JsString,
    end: &JsString,
    route: Option<&Route>,
    place: &dyn Fn((f64, f64)) -> (f64, f64),
) -> Result<(), String> {
    let Some(connector) = g.node(connector_id).cloned() else {
        return Ok(());
    };
    if connector.connector_line_type.value() == Some(&ConnectorLineType::Straight) {
        g.layout_connector(connector_id, false, false)?;
        return Ok(());
    }
    let (start_side, end_side, points) = match route {
        Some(route) => (
            Some(route.start_side),
            Some(route.end_side),
            route.points.as_slice(),
        ),
        None => (None, None, &[][..]),
    };
    g.update_node(
        connector_id,
        NodePatch(vec![
            NodeField::Connectorstart(Slot::Value(Some(bound(
                start,
                side_magnet(start_side.flatten()),
            )))),
            NodeField::Connectorend(Slot::Value(Some(bound(
                end,
                side_magnet(end_side.flatten()),
            )))),
            NodeField::Connectorcurvehandles(Slot::Value(None)),
            NodeField::Connectorcontrolpoints(Slot::Value(Vec::new())),
        ]),
    )?;
    if connector.connector_line_type.value() == Some(&ConnectorLineType::Curved) {
        g.layout_connector(connector_id, false, false)?;
        return Ok(());
    }
    let placed: Vec<(f64, f64)> = points.iter().map(|point| place(*point)).collect();
    run_connector_along(g, connector_id, &placed)
}

fn bounds(rects: impl Iterator<Item = Rect>) -> Rect {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for rect in rects {
        min_x = min_x.min(rect.x);
        min_y = min_y.min(rect.y);
        max_x = max_x.max(rect.x + rect.width);
        max_y = max_y.max(rect.y + rect.height);
    }
    Rect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    }
}

impl<'a> Builder<'a> {
    fn apply_arrangement(
        &mut self,
        arrangement: &Arrangement,
        placement: Placement,
    ) -> Result<(), String> {
        if arrangement.boxes.is_empty() && arrangement.groups.is_empty() {
            return Ok(());
        }
        let drawing = bounds(
            arrangement
                .groups
                .values()
                .chain(arrangement.boxes.values())
                .copied(),
        );
        let origin = match placement {
            Placement::TopLeft { x, y } => (x, y),
            Placement::Center { x, y } => (x - drawing.width / 2.0, y - drawing.height / 2.0),
        };
        let shift = (origin.0 - drawing.x, origin.1 - drawing.y);
        let mut group_of: HashMap<&str, Option<&str>> = HashMap::new();
        for node in &self.chart.nodes {
            group_of.insert(
                node.id.as_str(),
                self.enclosing.get(&node.id).map(String::as_str),
            );
        }
        for subgraph in &self.chart.subgraphs {
            group_of.insert(
                subgraph.id.as_str(),
                self.enclosing.get(&subgraph.id).map(String::as_str),
            );
        }
        let top_layer = self
            .layers
            .iter()
            .find(|(id, _)| group_of.get(id.as_str()).copied().flatten().is_none())
            .map(|(_, layer)| layer.clone());
        let parent = top_layer
            .and_then(|layer| self.graph.node(&layer).cloned())
            .and_then(|node| parent_id(&node));
        let group_of_owned: HashMap<String, Option<String>> = group_of
            .iter()
            .map(|(id, group)| ((*id).to_owned(), group.map(str::to_owned)))
            .collect();
        let boxes_of: HashMap<String, Rect> = arrangement
            .boxes
            .iter()
            .chain(arrangement.groups.iter())
            .map(|(id, rect)| (id.clone(), *rect))
            .collect();
        for (id, layer) in &self.layers {
            let Some(rect) = boxes_of.get(id) else {
                continue;
            };
            let group = group_of_owned.get(id).cloned().flatten();
            let outer = group.as_ref().and_then(|group| boxes_of.get(group));
            let (x, y) = match outer {
                Some(outer) => (rect.x - outer.x, rect.y - outer.y),
                None => (rect.x + shift.0, rect.y + shift.1),
            };
            let fields = if arrangement.groups.contains_key(id) {
                decode_node_patch(&format!(
                    "{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}",
                    serde_json::to_string(&number(x)).unwrap_or_default(),
                    serde_json::to_string(&number(y)).unwrap_or_default(),
                    serde_json::to_string(&number(rect.width)).unwrap_or_default(),
                    serde_json::to_string(&number(rect.height)).unwrap_or_default(),
                ))?
            } else {
                decode_node_patch(&format!(
                    "{{\"x\":{},\"y\":{}}}",
                    serde_json::to_string(&number(x)).unwrap_or_default(),
                    serde_json::to_string(&number(y)).unwrap_or_default(),
                ))?
            };
            self.graph.update_node(layer, fields)?;
        }
        for edge in &self.chart.edges {
            let (Some(connector_id), Some(start), Some(end)) = (
                self.connectors.get(&edge.id),
                self.layers.get(&edge.from),
                self.layers.get(&edge.to),
            ) else {
                continue;
            };
            let connector_id = connector_id.clone();
            let Some(connector) = self.graph.node(&connector_id).cloned() else {
                continue;
            };
            let connector_parent = parent_id(&connector);
            let to_parent = invert(&self.graph.parent_world_matrix_of(connector_parent.as_ref()))
                .unwrap_or(IDENTITY);
            let into = multiply(
                &to_parent,
                &self.graph.parent_world_matrix_of(parent.as_ref()),
            );
            let place =
                move |point: (f64, f64)| map_point(&into, point.0 + shift.0, point.1 + shift.1);
            join_connector(
                self.graph,
                &connector_id,
                start,
                end,
                arrangement.edges.get(&edge.id),
                &place,
            )?;
        }
        Ok(())
    }
}

/// Adds a flowchart to `parent_id` as FigJam layers, where `placement` puts it: each node a
/// shape with text sized to its label, each subgraph a section, and each edge an elbowed connector
/// joined to the layers it links, all laid out along the chart's direction.
///
/// # Errors
/// The graph refuses a layer, or the arrangement answers nothing.
pub fn add_flowchart(
    graph: &mut Graph,
    parent_id: &JsString,
    chart: &Flowchart,
    placement: Placement,
) -> Result<FlowchartLayers, String> {
    let before: HashSet<JsString> = graph
        .node(parent_id)
        .map(|node| node.child_ids.value().cloned().unwrap_or_default())
        .unwrap_or_default()
        .into_iter()
        .collect();
    let added_so_far = |graph: &Graph| -> Vec<JsString> {
        graph
            .node(parent_id)
            .and_then(|node| node.child_ids.value().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|id| !before.contains(id))
            .collect()
    };
    let mut created: Option<Vec<JsString>> = None;
    let outcome = (|| -> Result<FlowchartLayers, String> {
        let mut builder = Builder::new(graph, parent_id.clone(), chart);
        builder.sections()?;
        for node in &chart.nodes {
            builder.shape(node)?;
        }
        for edge in &chart.edges {
            builder.connector(edge)?;
        }
        let added = added_so_far(builder.graph);
        created = Some(added.clone());
        // `await resolveFontReadiness(graph, added)`: the labels' faces load before the widths and
        // layout that measure them.
        if let Ok(host) = core_font_host::process_host() {
            host.borrow_mut()
                .resolve_graph_fonts(builder.graph, &added, "", false)?;
        }
        for node in &chart.nodes {
            builder.fit_width(node)?;
        }
        core_editor::e9::layout_authored_nodes(builder.graph, &added)?;
        let script = builder.arrangement_input()?;
        let answer = core_arrange::arrange_json(&script);
        let arrangement = parse_arrangement(&answer)?;
        builder.apply_arrangement(&arrangement, placement)?;
        Ok(FlowchartLayers {
            ids: added,
            layers: std::mem::take(&mut builder.layers),
            connectors: std::mem::take(&mut builder.connectors),
        })
    })();
    match outcome {
        Ok(layers) => Ok(layers),
        Err(error) => {
            let ids = created.unwrap_or_else(|| added_so_far(graph));
            for id in ids.into_iter().rev() {
                let _ = graph.delete_node(&id);
            }
            Err(error)
        }
    }
}
