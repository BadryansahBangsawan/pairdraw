//! The script world: a fresh `scene_graph::scene::Graph` built from the script's node list, the
//! same way the parity driver builds its TS `SceneGraph` (explicit ids, `$page` for the first page).

use std::cell::RefCell;
use std::rc::Rc;

use crate::enum_check::{validate_patch_enums, validate_patch_enums_obj};
use scene_graph::scene::Graph;
use scene_graph::scene::defaults::create_default_node;
use scene_graph::types::{Field, JsString, NodeType, SceneNode, decode_node_patch};
use serde_json::{Value, json};

/// A fresh graph and its first page's id (`$page` in the script resolves to it).
pub struct World {
    pub graph: Graph,
    pub page_id: JsString,
}

impl World {
    pub fn node(&self, id: &str) -> Option<&scene_graph::types::SceneNode> {
        self.graph.node(&JsString::from(id))
    }

    pub fn page(&self) -> JsString {
        self.page_id.clone()
    }
}

const NODE_TYPES: [&str; 21] = [
    "BOOLEAN_OPERATION",
    "CANVAS",
    "COMPONENT",
    "COMPONENT_SET",
    "CONNECTOR",
    "ELLIPSE",
    "FRAME",
    "GROUP",
    "INSTANCE",
    "LINE",
    "POLYGON",
    "RECTANGLE",
    "ROUNDED_RECTANGLE",
    "SCRIPT",
    "SECTION",
    "SHAPE_WITH_TEXT",
    "SLICE",
    "STAR",
    "STICKY",
    "TEXT",
    "VECTOR",
];

fn normalize_kind(value: Option<&Value>) -> String {
    match value.and_then(Value::as_str) {
        Some(kind) if NODE_TYPES.contains(&kind) => kind.to_owned(),
        _ => "RECTANGLE".to_owned(),
    }
}

const IMAGE_BYTES: [u8; 73] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 4, 0, 0, 0, 6, 8, 2, 0,
    0, 0, 107, 91, 168, 34, 0, 0, 0, 16, 73, 68, 65, 84, 120, 156, 99, 56, 145, 98, 4, 71, 12, 148,
    114, 0, 14, 89, 32, 209, 229, 104, 52, 236, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn finite(value: Option<&Value>) -> Option<f64> {
    value.and_then(Value::as_f64).filter(|v| v.is_finite())
}

fn sanitize_color(raw: Option<&Value>) -> Option<Value> {
    let map = raw.and_then(Value::as_object)?;
    Some(json!({
        "r": finite(map.get("r"))?,
        "g": finite(map.get("g"))?,
        "b": finite(map.get("b"))?,
        "a": finite(map.get("a"))?,
    }))
}

fn sanitize_matrix(raw: Option<&Value>) -> Option<Value> {
    let map = raw.and_then(Value::as_object)?;
    Some(json!({
        "m00": finite(map.get("m00"))?,
        "m01": finite(map.get("m01"))?,
        "m02": finite(map.get("m02"))?,
        "m10": finite(map.get("m10"))?,
        "m11": finite(map.get("m11"))?,
        "m12": finite(map.get("m12"))?,
    }))
}

fn sanitize_fills(raw: Option<&Value>) -> Option<Value> {
    let items = raw.and_then(Value::as_array)?;
    let mut out = Vec::new();
    for item in items {
        let Some(src) = item.as_object() else {
            continue;
        };
        let kind = match src.get("type").and_then(Value::as_str) {
            Some(t)
                if matches!(
                    t,
                    "SOLID"
                        | "IMAGE"
                        | "GRADIENT_LINEAR"
                        | "GRADIENT_RADIAL"
                        | "GRADIENT_ANGULAR"
                        | "GRADIENT_DIAMOND"
                ) =>
            {
                t
            }
            _ => "SOLID",
        };
        let color = sanitize_color(src.get("color")).unwrap_or(json!({"r":0,"g":0,"b":0,"a":1}));
        let opacity = finite(src.get("opacity")).unwrap_or(1.0);
        let visible = src.get("visible").and_then(Value::as_bool).unwrap_or(true);
        let mut fill = serde_json::Map::new();
        fill.insert("type".to_owned(), json!(kind));
        fill.insert("color".to_owned(), color);
        fill.insert("opacity".to_owned(), json!(opacity));
        fill.insert("visible".to_owned(), json!(visible));
        if let Some(stops_raw) = src.get("gradientStops").and_then(Value::as_array) {
            let mut stops = Vec::new();
            for entry in stops_raw {
                let Some(stop) = entry.as_object() else {
                    continue;
                };
                let Some(stop_color) = sanitize_color(stop.get("color")) else {
                    continue;
                };
                let Some(position) = finite(stop.get("position")) else {
                    continue;
                };
                stops.push(json!({ "color": stop_color, "position": position }));
            }
            fill.insert("gradientStops".to_owned(), Value::Array(stops));
        }
        if let Some(t) = sanitize_matrix(src.get("gradientTransform")) {
            fill.insert("gradientTransform".to_owned(), t);
        }
        if let Some(hash) = src.get("imageHash").and_then(Value::as_str) {
            fill.insert("imageHash".to_owned(), json!(hash));
        }
        if let Some(mode) = src.get("imageScaleMode").and_then(Value::as_str)
            && matches!(mode, "FILL" | "FIT" | "CROP" | "TILE")
        {
            fill.insert("imageScaleMode".to_owned(), json!(mode));
        }
        if let Some(t) = sanitize_matrix(src.get("imageTransform")) {
            fill.insert("imageTransform".to_owned(), t);
        }
        if let Some(rot) = finite(src.get("imageRotation")) {
            fill.insert("imageRotation".to_owned(), json!(rot));
        }
        if let Some(scale) = finite(src.get("scale")) {
            fill.insert("scale".to_owned(), json!(scale));
        }
        out.push(Value::Object(fill));
    }
    Some(Value::Array(out))
}

fn sanitize_endpoint(raw: Option<&Value>) -> Option<Value> {
    let src = raw?.as_object()?;
    let magnet = match src.get("magnet").and_then(Value::as_str) {
        Some(m)
            if matches!(
                m,
                "NONE"
                    | "AUTO"
                    | "AUTO_HORIZONTAL"
                    | "TOP"
                    | "RIGHT"
                    | "BOTTOM"
                    | "LEFT"
                    | "CENTER"
                    | "EDGE"
                    | "ABSOLUTE"
            ) =>
        {
            m
        }
        _ => "AUTO",
    };
    let pos = src.get("position").and_then(Value::as_object);
    let position = match pos {
        Some(p) if finite(p.get("x")).is_some() && finite(p.get("y")).is_some() => {
            json!({"x": finite(p.get("x")).unwrap_or(0.0), "y": finite(p.get("y")).unwrap_or(0.0)})
        }
        _ => json!({"x": 0.0, "y": 0.0}),
    };
    let node_id = match src.get("nodeId").and_then(Value::as_str) {
        Some(id) => json!(id),
        None => Value::Null,
    };
    Some(json!({ "magnet": magnet, "nodeId": node_id, "position": position }))
}

/// The prop fields the parity scripts may set, normalised the same way the TS driver does before
/// it builds its `SceneGraph`: known numeric/boolean/enum fields with a valid value survive,
/// everything else is dropped.
pub fn sanitize_props(props: Option<&Value>) -> Value {
    const NUMBERS: [&str; 23] = [
        "x",
        "y",
        "width",
        "height",
        "rotation",
        "cornerRadius",
        "topLeftRadius",
        "topRightRadius",
        "bottomRightRadius",
        "bottomLeftRadius",
        "pointCount",
        "starInnerRadius",
        "itemSpacing",
        "counterAxisSpacing",
        "paddingTop",
        "paddingRight",
        "paddingBottom",
        "paddingLeft",
        "cornerSmoothing",
        "minWidth",
        "minHeight",
        "maxWidth",
        "maxHeight",
    ];
    const BOOLEANS: [&str; 8] = [
        "independentCorners",
        "visible",
        "locked",
        "flipX",
        "flipY",
        "clipsContent",
        "autoRename",
        "hangingList",
    ];
    let Some(map) = props.and_then(Value::as_object) else {
        return Value::Object(serde_json::Map::new());
    };
    let mut out = serde_json::Map::new();
    for key in NUMBERS {
        if let Some(value) = map
            .get(key)
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
        {
            out.insert(key.to_owned(), Value::from(value));
        }
    }
    for key in BOOLEANS {
        if let Some(value) = map.get(key).and_then(Value::as_bool) {
            out.insert(key.to_owned(), Value::Bool(value));
        }
    }
    let enum_field = |key: &str, allowed: &[&str], out: &mut serde_json::Map<String, Value>| {
        if let Some(value) = map.get(key).and_then(Value::as_str)
            && allowed.contains(&value)
        {
            out.insert(key.to_owned(), Value::String(value.to_owned()));
        }
    };
    enum_field("layoutMode", &["HORIZONTAL", "VERTICAL", "NONE"], &mut out);
    enum_field("layoutWrap", &["NO_WRAP", "WRAP"], &mut out);
    enum_field(
        "primaryAxisAlign",
        &["MIN", "CENTER", "MAX", "SPACE_BETWEEN"],
        &mut out,
    );
    enum_field(
        "counterAxisAlign",
        &["MIN", "CENTER", "MAX", "BASELINE"],
        &mut out,
    );
    enum_field("layoutPositioning", &["AUTO", "ABSOLUTE"], &mut out);
    enum_field("layoutDirection", &["AUTO", "LTR", "RTL"], &mut out);
    if let Some(name) = map.get("name").and_then(Value::as_str) {
        out.insert("name".to_owned(), Value::String(name.to_owned()));
    }
    if let Some(text) = map.get("text").and_then(Value::as_str) {
        out.insert("text".to_owned(), Value::String(text.to_owned()));
    }
    if let Some(network) = map.get("vectorNetwork").and_then(sanitize_vector_network) {
        out.insert("vectorNetwork".to_owned(), network);
    }
    if let Some(guides) = map.get("guides").and_then(Value::as_array) {
        let mut out_guides = Vec::new();
        for item in guides {
            let Some(guide) = item.as_object() else {
                continue;
            };
            let axis = match guide.get("axis").and_then(Value::as_str) {
                Some("x") => "x",
                Some("y") => "y",
                _ => continue,
            };
            let position = match guide.get("position").and_then(Value::as_f64) {
                Some(position) if position.is_finite() => position,
                _ => continue,
            };
            let id = match guide.get("id").and_then(Value::as_str) {
                Some(id) => id.to_owned(),
                None => String::new(),
            };
            out_guides.push(serde_json::json!({
                "axis": axis,
                "id": id,
                "position": position,
            }));
        }
        out.insert("guides".to_owned(), Value::Array(out_guides));
    }
    if let Some(arc) = map.get("arcData").and_then(Value::as_object) {
        let num = |key: &str| {
            arc.get(key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
        };
        if let (Some(start), Some(end), Some(inner)) =
            (num("startingAngle"), num("endingAngle"), num("innerRadius"))
        {
            out.insert(
                "arcData".to_owned(),
                serde_json::json!({
                    "startingAngle": start,
                    "endingAngle": end,
                    "innerRadius": inner,
                }),
            );
        }
    }
    if let Some(fills) = sanitize_fills(map.get("fills")) {
        out.insert("fills".to_owned(), fills);
    }
    if let Some(start) = sanitize_endpoint(map.get("connectorStart")) {
        out.insert("connectorStart".to_owned(), start);
    }
    if let Some(end) = sanitize_endpoint(map.get("connectorEnd")) {
        out.insert("connectorEnd".to_owned(), end);
    }
    if let Some(kind) = map.get("connectorLineType").and_then(Value::as_str)
        && matches!(kind, "ELBOWED" | "STRAIGHT" | "CURVED")
    {
        out.insert("connectorLineType".to_owned(), json!(kind));
    }
    for key in ["connectorStartCap", "connectorEndCap"] {
        if let Some(cap) = map.get(key).and_then(Value::as_str)
            && matches!(
                cap,
                "NONE"
                    | "ROUND"
                    | "SQUARE"
                    | "ARROW_LINES"
                    | "ARROW_EQUILATERAL"
                    | "TRIANGLE_FILLED"
                    | "DIAMOND_FILLED"
                    | "CIRCLE_FILLED"
            )
        {
            out.insert(key.to_owned(), json!(cap));
        }
    }
    Value::Object(out)
}

fn build_connector_sublayers(graph: &mut Graph, connector: &JsString) -> Result<(), String> {
    let grey = 117.0 / 255.0;
    let line = format!(
        "{{\"name\":\"Line\",\"vectorNetwork\":{{\"vertices\":[],\"segments\":[],\"regions\":[]}},\"fills\":[],\"strokes\":[{{\"type\":\"SOLID\",\"color\":{{\"r\":{grey},\"g\":{grey},\"b\":{grey},\"a\":1}},\"opacity\":1,\"visible\":true,\"weight\":4,\"align\":\"CENTER\",\"cap\":\"ROUND\",\"join\":\"ROUND\"}}],\"strokeWeight\":4,\"cornerRadius\":24}}"
    );
    let background = "{\"name\":\"Label background\",\"fills\":[{\"type\":\"SOLID\",\"color\":{\"r\":1,\"g\":1,\"b\":1,\"a\":1},\"opacity\":1,\"visible\":true}],\"cornerRadius\":3,\"visible\":false}";
    let label = "{\"name\":\"Label\",\"text\":\"\",\"fontFamily\":\"Inter\",\"fontWeight\":500,\"fontSize\":16,\"lineHeight\":{\"value\":24,\"unit\":\"PIXELS\"},\"textAlignHorizontal\":\"CENTER\",\"textAutoResize\":\"WIDTH_AND_HEIGHT\",\"fills\":[{\"type\":\"SOLID\",\"color\":{\"r\":0,\"g\":0,\"b\":0,\"a\":1},\"opacity\":1,\"visible\":true}],\"visible\":false}";
    graph.create_node("VECTOR", connector, &decode_node_patch(&line)?)?;
    graph.create_node("RECTANGLE", connector, &decode_node_patch(background)?)?;
    graph.create_node("TEXT", connector, &decode_node_patch(label)?)?;
    Ok(())
}

/// Builds the graph from `nodes`: `[{id, type, parentId, props}]`. Missing `type` is
/// `RECTANGLE`, missing or non-string `parentId` is `$page`, missing `props` is `{}`.
pub fn build_world(nodes: Option<&Value>) -> Result<World, String> {
    let counter = Rc::new(RefCell::new(0u64));
    let generator = {
        let counter = Rc::clone(&counter);
        move |_graph: &Graph| {
            let mut n = counter.borrow_mut();
            *n += 1;
            format!("__gen_{n}")
        }
    };
    let mut graph = Graph::new(Rc::new(RefCell::new(generator))).map_err(|e| e.to_string())?;
    let page_id = graph
        .get_pages(false)
        .first()
        .cloned()
        .ok_or_else(|| "no page".to_owned())?;
    if let Some(items) = nodes.and_then(Value::as_array) {
        for item in items {
            let spec = item
                .as_object()
                .ok_or_else(|| "node must be an object".to_owned())?;
            let id = spec
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            validate_patch_enums_obj(spec, "node")?;
            let kind = normalize_kind(spec.get("type"));
            let parent = match spec.get("parentId").and_then(Value::as_str) {
                Some("$page") => page_id.clone(),
                Some(parent) => JsString::from(parent),
                None => page_id.clone(),
            };
            if let Some(props) = spec.get("props") {
                validate_patch_enums(props, "props")?;
            }
            let props = sanitize_props(spec.get("props"));
            let patch_text = serde_json::to_string(&props).map_err(|e| e.to_string())?;
            let patch = decode_node_patch(&patch_text)?;
            graph
                .create_node_with_id(&JsString::from(id.as_str()), &kind, Some(&parent), &patch)
                .map_err(|e| e.to_string())?;
            let node = graph.node(&JsString::from(id.as_str())).cloned();
            if let Some(node) = node {
                if let Some(fills) = node.fills.value() {
                    for fill in fills {
                        if fill.type_.as_str() == "IMAGE"
                            && let Some(hash) = fill.image_hash.value().filter(|h| !h.0.is_empty())
                            && !graph.images.contains_key(hash)
                        {
                            graph.images.insert(hash.clone(), IMAGE_BYTES.to_vec());
                        }
                    }
                }
                if kind == "CONNECTOR" && node.child_ids.value().is_none_or(|ids| ids.is_empty()) {
                    build_connector_sublayers(&mut graph, &JsString::from(id.as_str()))
                        .map_err(|e| e.to_string())?;
                    graph
                        .layout_connector(&JsString::from(id.as_str()), false, false)
                        .map_err(|e| e.to_string())?;
                }
            }
        }
    }
    Ok(World { graph, page_id })
}

/// Refuses enum fields in a node description that are outside the generated types.
pub fn validate_node_enums(value: &Value) -> Result<(), String> {
    validate_patch_enums(value, "node")
}

/// Builds a `SceneNode` directly from a props object, with the defaults `createDefaultNode` gives.
pub fn node_from_props(id: &str, kind: &str, props: Option<&Value>) -> Result<SceneNode, String> {
    if let Some(props) = props {
        validate_patch_enums(props, "props")?;
    }
    let sanitized = sanitize_props(props);
    let patch = decode_node_patch(&serde_json::to_string(&sanitized).map_err(|e| e.to_string())?)?;
    let normalized = normalize_kind(Some(&Value::String(kind.to_owned())));
    create_default_node(JsString::from(id), &normalized, &patch)
}

pub fn f64_field(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

pub fn bool_field(field: &Field<bool>, fallback: bool) -> bool {
    field.value().copied().unwrap_or(fallback)
}

pub fn text_field(field: &Field<JsString>) -> String {
    field
        .value()
        .map(|text| String::from_utf16_lossy(&text.0))
        .unwrap_or_default()
}

pub fn kind_of(node: &scene_graph::types::SceneNode) -> &'static str {
    node.type_
        .value()
        .map(|t| t.as_str())
        .unwrap_or("RECTANGLE")
}

pub fn node_type(node: &scene_graph::types::SceneNode) -> NodeType {
    node.type_.value().copied().unwrap_or(NodeType::Rectangle)
}

pub fn layout_mode(node: &scene_graph::types::SceneNode) -> &'static str {
    node.layout_mode
        .value()
        .map(|m| m.as_str())
        .unwrap_or("NONE")
}

pub fn layout_wrap(node: &scene_graph::types::SceneNode) -> &'static str {
    node.layout_wrap
        .value()
        .map(|w| w.as_str())
        .unwrap_or("NO_WRAP")
}

pub fn layout_positioning(node: &scene_graph::types::SceneNode) -> &'static str {
    node.layout_positioning
        .value()
        .map(|p| p.as_str())
        .unwrap_or("AUTO")
}

pub fn visible(node: &scene_graph::types::SceneNode) -> bool {
    bool_field(&node.visible, true)
}

pub fn is_generated_frame(node: &scene_graph::types::SceneNode) -> bool {
    matches!(
        node.type_.value(),
        Some(NodeType::ShapeWithText | NodeType::Sticky | NodeType::Connector)
    )
}

pub fn node_name(node: &scene_graph::types::SceneNode) -> String {
    text_field(&node.name)
}

pub fn js_string(text: &str) -> JsString {
    JsString::from(text)
}

fn sanitize_vector_network(value: &Value) -> Option<Value> {
    let network = value.as_object()?;
    let empty = Vec::new();
    let vertices_raw = network
        .get("vertices")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let segments_raw = network
        .get("segments")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let regions_raw = network
        .get("regions")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let mut vertices = Vec::new();
    for item in vertices_raw {
        let v = item.as_object()?;
        let x = v
            .get("x")
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite())?;
        let y = v
            .get("y")
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite())?;
        let mut kept = serde_json::Map::new();
        kept.insert("x".to_owned(), json!(x));
        kept.insert("y".to_owned(), json!(y));
        if let Some(cap) = v.get("strokeCap").and_then(Value::as_str) {
            kept.insert("strokeCap".to_owned(), json!(cap));
        }
        if let Some(join) = v.get("strokeJoin").and_then(Value::as_str) {
            kept.insert("strokeJoin".to_owned(), json!(join));
        }
        if let Some(radius) = v
            .get("cornerRadius")
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite())
        {
            kept.insert("cornerRadius".to_owned(), json!(radius));
        }
        if let Some(mirroring) = v.get("handleMirroring").and_then(Value::as_str)
            && matches!(mirroring, "NONE" | "ANGLE" | "ANGLE_AND_LENGTH")
        {
            kept.insert("handleMirroring".to_owned(), json!(mirroring));
        }
        vertices.push(Value::Object(kept));
    }
    let count = vertices.len() as f64;
    let in_range = |n: Option<&Value>| -> Option<f64> {
        let n = n?.as_f64()?;
        if n.fract() == 0.0 && n >= 0.0 && n < count {
            Some(n)
        } else {
            None
        }
    };
    let mut segments = Vec::new();
    for item in segments_raw {
        let seg = item.as_object()?;
        let start = in_range(seg.get("start"))?;
        let end = in_range(seg.get("end"))?;
        let vector = |key: &str| -> Option<Value> {
            let v = seg.get(key)?.as_object()?;
            let x = v
                .get("x")
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite())?;
            let y = v
                .get("y")
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite())?;
            Some(json!({ "x": x, "y": y }))
        };
        let ts = vector("tangentStart")?;
        let te = vector("tangentEnd")?;
        segments.push(json!({ "start": start, "end": end, "tangentStart": ts, "tangentEnd": te }));
    }
    let segment_count = segments.len() as f64;
    let seg_in_range = |n: Option<&Value>| -> Option<f64> {
        let n = n?.as_f64()?;
        if n.fract() == 0.0 && n >= 0.0 && n < segment_count {
            Some(n)
        } else {
            None
        }
    };
    let mut regions = Vec::new();
    for item in regions_raw {
        let r = item.as_object()?;
        let rule = r.get("windingRule").and_then(Value::as_str)?;
        if rule != "NONZERO" && rule != "EVENODD" {
            return None;
        }
        let loops_raw = r.get("loops").and_then(Value::as_array)?;
        let mut loops = Vec::new();
        for loop_raw in loops_raw {
            let loop_items = loop_raw.as_array()?;
            let mut loop_indices = Vec::new();
            for idx in loop_items {
                loop_indices.push(seg_in_range(Some(idx))?);
            }
            loops.push(Value::Array(
                loop_indices.iter().map(|n| json!(n)).collect(),
            ));
        }
        regions.push(json!({ "windingRule": rule, "loops": loops }));
    }
    Some(json!({ "vertices": vertices, "segments": segments, "regions": regions }))
}
