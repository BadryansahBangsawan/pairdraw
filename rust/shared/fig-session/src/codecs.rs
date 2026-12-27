//! `generatedFrameCodec(type).read` and `.link` of `packages/fig/src/node-change/generated/`: the
//! sublayers of FigJam shapes with text, sticky notes and connectors.
//!
//! Sticky notes, shapes with text and connectors are read. The layout
//! numbers come from `packages/scene-graph/src/generated/{sticky,shape-with-text}.ts` and
//! `shape-with-text/fit.ts`, which the Graph crate keeps private, so they are repeated here.

use std::collections::HashMap;

use fig_graph::materialize::patch_of;
use fig_import::blobs::Blobs;
use fig_import::convert::node_change_to_props;
use fig_import::rec::{get, n, thrown, truthy};
use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::{Map, Value, json};

use crate::R;

/// The one session id the sublayers' paths use (`GENERATED_SESSION_ID` of `records.ts`).
const GENERATED_SESSION_ID: f64 = 40_000_000.0;

type Props = Map<String, Value>;

/// `bySlot(list)`: the entries of `list.overrides` addressed by one virtual GUID, by slot; a later
/// entry for the same slot replaces an earlier one.
fn by_slot(list: Option<&Value>) -> HashMap<u64, &Value> {
    let mut entries = HashMap::new();
    let overrides = list.and_then(|l| get(l, "overrides"));
    for entry in fig_import::rec::list(overrides) {
        let Some(guids) = get(entry, "guidPath")
            .and_then(|p| get(p, "guids"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        let [guid] = guids.as_slice() else { continue };
        let session = get(guid, "sessionID").and_then(fig_import::js::as_number);
        let local = get(guid, "localID").and_then(fig_import::js::as_number);
        if let (Some(session), Some(local)) = (session, local)
            && session == GENERATED_SESSION_ID
        {
            entries.insert(local.to_bits(), entry);
        }
    }
    entries
}

fn slot(map: &HashMap<u64, &Value>, slot: f64) -> Option<Value> {
    map.get(&slot.to_bits()).map(|v| (*v).clone())
}

/// `sublayerRecord(type, entry, derived)`.
fn sublayer_record(kind: &str, entry: Option<&Value>, derived: Option<&Value>) -> Value {
    let mut record = match entry {
        Some(Value::Object(fields)) => fields.clone(),
        _ => Map::new(),
    };
    record.shift_remove("guidPath");
    record.insert("type".into(), json!(kind));
    if let Some(derived) = derived {
        for key in ["size", "transform", "vectorData", "derivedTextData"] {
            if let Some(value) = get(derived, key).filter(|v| truthy(v)) {
                record.insert(key.into(), value.clone());
            }
        }
    }
    Value::Object(record)
}

/// A text sublayer's props as the record gives them, without its type and name.
fn text_props(entry: Option<&Value>, derived: Option<&Value>, blobs: &Blobs) -> R<Props> {
    let record = sublayer_record("TEXT", entry, derived);
    let mut props = blobs
        .with(&record, |blobs| {
            node_change_to_props(&record, blobs, "occurrence", None)
        })
        .map_err(thrown)?;
    props.shift_remove("nodeType");
    props.shift_remove("name");
    Ok(props)
}

fn text_layout(props: &mut Props) {
    props.insert("textAutoResize".into(), json!("HEIGHT"));
    props.insert("layoutAlignSelf".into(), json!("STRETCH"));
}

fn percent(value: f64) -> Value {
    json!({ "value": n(value), "unit": "PERCENT" })
}

fn pixels(value: f64) -> Value {
    json!({ "value": n(value), "unit": "PIXELS" })
}

fn solid_black(opacity: f64) -> Value {
    json!([{ "type": "SOLID", "color": { "r": 0, "g": 0, "b": 0, "a": 1 }, "opacity": n(opacity), "visible": true }])
}

fn number_of(node_value: Option<f64>) -> f64 {
    node_value.unwrap_or(f64::NAN)
}

// ---- sticky -------------------------------------------------------------------------------

const STICKY_SIZE: f64 = 240.0;
const STICKY_PADDING: f64 = 20.0;
const STICKY_GAP: f64 = 16.0;
const STICKY_AUTHOR_FONT_SIZE: f64 = 12.0;
const STICKY_BODY_FONT_SIZE: f64 = 16.0;

/// `stickyFrameFields(scale)`.
fn sticky_frame_fields(scale: f64) -> Props {
    let padding = STICKY_PADDING * scale;
    let mut fields = Props::new();
    for (key, value) in [
        ("layoutMode", json!("VERTICAL")),
        ("primaryAxisAlign", json!("SPACE_BETWEEN")),
        ("counterAxisAlign", json!("MIN")),
        ("primaryAxisSizing", json!("HUG")),
        ("counterAxisSizing", json!("FIXED")),
        ("itemSpacing", n(STICKY_GAP * scale)),
        ("paddingTop", n(padding)),
        ("paddingRight", n(padding)),
        ("paddingBottom", n(padding)),
        ("paddingLeft", n(padding)),
        ("minHeight", n(STICKY_SIZE * scale)),
        ("cornerRadius", n(0.0)),
        ("clipsContent", json!(false)),
    ] {
        fields.insert(key.into(), value);
    }
    fields
}

/// `stickyTextFields(role, scale)`.
fn sticky_text_fields(body: bool, scale: f64) -> Props {
    let font_size = if body {
        STICKY_BODY_FONT_SIZE * scale
    } else {
        STICKY_AUTHOR_FONT_SIZE * scale
    };
    let mut fields = Props::new();
    for (key, value) in [
        ("name", json!(if body { "Text" } else { "Author" })),
        ("fontFamily", json!("Inter")),
        ("fontWeight", n(500.0)),
        ("fontSize", n(font_size)),
        (
            "lineHeight",
            if body {
                percent(150.0)
            } else {
                pixels(16.0 * scale)
            },
        ),
        ("letterSpacing", percent(-1.1)),
        ("textAlignHorizontal", json!("LEFT")),
        ("textAlignVertical", json!("TOP")),
    ] {
        fields.insert(key.into(), value);
    }
    text_layout(&mut fields);
    fields.insert(
        "fills".into(),
        solid_black(if body { 0.8 } else { 128.0 / 255.0 }),
    );
    fields
}

fn sticky_sublayer_props(
    entry: Option<&Value>,
    derived: Option<&Value>,
    blobs: &Blobs,
) -> R<Props> {
    let mut props = text_props(entry, derived, blobs)?;
    text_layout(&mut props);
    Ok(props)
}

/// `buildStickySublayers(graph, sticky, { scale }, { body, author })`.
fn build_sticky_sublayers(
    graph: &mut Graph,
    sticky: &JsString,
    scale: f64,
    body: Props,
    author: Props,
) -> R<()> {
    let width = number_of(
        graph
            .node(sticky)
            .and_then(|node| node.width.value().copied()),
    );
    let inner = width - 2.0 * STICKY_PADDING * scale;
    for (is_body, overrides) in [(true, body), (false, author)] {
        let mut props = sticky_text_fields(is_body, scale);
        let font_size = STICKY_BODY_FONT_SIZE * scale;
        let height = if is_body {
            (150.0 / 100.0) * font_size
        } else {
            16.0 * scale
        };
        props.insert("width".into(), n(inner));
        props.insert("height".into(), n(height));
        props.insert("text".into(), json!(""));
        if !is_body {
            props.insert("visible".into(), json!(true));
        }
        for (key, value) in overrides {
            props.insert(key, value);
        }
        graph.create_node("TEXT", sticky, &patch_of(&props)?)?;
    }
    Ok(())
}

/// `readSticky(graph, sticky, record, blobs)`.
fn read_sticky(graph: &mut Graph, sticky: &JsString, record: &Value, blobs: &Blobs) -> R<()> {
    let overrides = by_slot(get(record, "nodeGenerationData"));
    let derived = by_slot(get(record, "derivedImmutableFrameData"));
    let (background, body, author) = (0.0, 1.0, 2.0);
    let body_props = sticky_sublayer_props(
        slot(&overrides, body).as_ref(),
        slot(&derived, body).as_ref(),
        blobs,
    )?;
    let author_props = sticky_sublayer_props(
        slot(&overrides, author).as_ref(),
        slot(&derived, author).as_ref(),
        blobs,
    )?;
    let scale = if overrides.contains_key(&author.to_bits()) {
        let size = author_props
            .get("fontSize")
            .and_then(fig_import::js::as_number)
            .unwrap_or(0.0);
        size / STICKY_AUTHOR_FONT_SIZE
    } else {
        1.0
    };
    let paints = slot(&overrides, background)
        .and_then(|entry| get(&entry, "fillPaints").cloned())
        .unwrap_or(Value::Null);
    let mut fields = Props::new();
    fields.insert(
        "fills".into(),
        Value::Array(fig_paint::convert_fills_with(paints, Value::Null)?),
    );
    for (key, value) in sticky_frame_fields(scale) {
        fields.insert(key, value);
    }
    graph.update_node(sticky, patch_of(&fields)?)?;
    build_sticky_sublayers(graph, sticky, scale, body_props, author_props)
}

// ---- shape with text ----------------------------------------------------------------------

/// `labelPadding(width, height)`.
fn label_padding(width: f64, height: f64) -> f64 {
    if width.min(height) < 100.0 { 8.0 } else { 16.0 }
}

fn database_cap(w: f64, h: f64) -> f64 {
    24f64.min(h * 0.25).min(w * 0.25)
}

fn ellipse_insets(width: f64, height: f64) -> [f64; 4] {
    let label = (width / std::f64::consts::SQRT_2).round();
    let x = (width - label) / 2.0;
    let y = (height - height * (1.0 - (label / width).powi(2)).sqrt()) / 2.0;
    [x, y, x, y]
}

fn triangle_insets(width: f64, height: f64) -> (f64, f64) {
    let lean = (4.0 * height) / width;
    (height / 2.0 + lean, 8.0 + lean)
}

/// `LABEL_INSETS[type](w, h, p)`: left, top, right, bottom.
fn label_insets(kind: &str, w: f64, h: f64, p: f64) -> R<[f64; 4]> {
    let wide = w >= 300.0;
    Ok(match kind {
        "SQUARE" => [p, p, p, p],
        "ROUNDED_RECTANGLE" => {
            let inset = if wide { p * 2.0 } else { p };
            [inset, inset, inset, inset]
        }
        "ELLIPSE" | "SUMMING_JUNCTION" | "OR" => ellipse_insets(w, h),
        "DIAMOND" => [w / 4.0 + 4.0, h / 4.0 + 4.0, w / 4.0 + 4.0, h / 4.0 + 4.0],
        "TRIANGLE_UP" => {
            let (apex, base) = triangle_insets(w, h);
            [w / 4.0, apex, w / 4.0, base]
        }
        "TRIANGLE_DOWN" => {
            let (apex, base) = triangle_insets(w, h);
            [w / 4.0, base, w / 4.0, apex]
        }
        "PARALLELOGRAM_RIGHT" | "PARALLELOGRAM_LEFT" => {
            [(13.0 * w) / 62.0 + 6.0, p, (13.0 * w) / 62.0 + 6.0, p]
        }
        "ENG_DATABASE" => [p, database_cap(w, h) * 2.0 + p, p, database_cap(w, h)],
        "ENG_QUEUE" => [24.0, p, 64.0, p],
        "ENG_FILE" => [p, 64.0, p, 64.0],
        "ENG_FOLDER" => [p, 60.0, p, p],
        "TRAPEZOID" => [(16.0 * w) / 121.0, p, (16.0 * w) / 121.0, p],
        "HEXAGON" => [(8.0 * w) / 121.0, p, (8.0 * w) / 121.0, p],
        "PREDEFINED_PROCESS" => {
            if wide {
                [48.0, 24.0, 48.0, 24.0]
            } else {
                [32.0, 16.0, 32.0, 16.0]
            }
        }
        "INTERNAL_STORAGE" => {
            if wide {
                [40.0, 40.0, 24.0, 24.0]
            } else {
                [24.0, 24.0, 16.0, 16.0]
            }
        }
        "SHIELD" => [p, h * 0.075, p, h * 0.1977],
        "DOCUMENT_SINGLE" => [p, p, p, 28.0],
        "DOCUMENT_MULTIPLE" => [32.0, p, p, 28.0],
        "MANUAL_INPUT" => [p, 24.0, p, p],
        "CHEVRON" => [43.0, p, 43.0, p],
        "PENTAGON" => [w * 0.115, h * 0.27403, w * 0.115, h * 0.08454],
        "OCTAGON" => [w * 0.11466, h * 0.1193, w * 0.11466, h * 0.1193],
        "STAR" => [w * 0.19531, h * 0.3028, w * 0.19531, h * 0.109],
        "PLUS" => [p, (h * 5.0) / 18.0, p, (h * 5.0) / 18.0],
        "ARROW_LEFT" => [54.0, h * 0.25465, p, h * 0.25465],
        "ARROW_RIGHT" => [p, h * 0.25465, 54.0, h * 0.25465],
        "SPEECH_BUBBLE" => [p, p, p, p + 32f64.min(w.min(h) / 8.0)],
        other => {
            return Err(format!(
                "TypeError: LABEL_INSETS[type] is not a function ({other})"
            ));
        }
    })
}

struct LabelBox {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    right: f64,
    bottom: f64,
}

fn inset_within(before: f64, after: f64, size: f64) -> f64 {
    if before + after <= size {
        before
    } else {
        (size * before) / (before + after)
    }
}

/// `shapeWithTextLabelBox(type, width, height)`.
fn label_box(kind: &str, width: f64, height: f64) -> R<LabelBox> {
    let [left, top, right, bottom] =
        label_insets(kind, width, height, label_padding(width, height))?;
    let x = inset_within(left, right, width);
    let y = inset_within(top, bottom, height);
    Ok(LabelBox {
        x,
        y,
        width: (width - x - right).max(0.0),
        height: (height - y - bottom).max(0.0),
        right,
        bottom,
    })
}

/// `shapeWithTextFrameFields(kind, width, height)`.
fn shape_frame_fields(kind: &str, width: f64, height: f64) -> R<Props> {
    let boxed = label_box(kind, width, height)?;
    let mut fields = Props::new();
    for (key, value) in [
        ("layoutMode", json!("VERTICAL")),
        ("primaryAxisAlign", json!("CENTER")),
        ("counterAxisAlign", json!("CENTER")),
        ("primaryAxisSizing", json!("FIXED")),
        ("counterAxisSizing", json!("FIXED")),
        ("itemSpacing", n(0.0)),
        ("paddingTop", n(boxed.y)),
        ("paddingRight", n((width - boxed.x - boxed.width).max(0.0))),
        (
            "paddingBottom",
            n((height - boxed.y - boxed.height).max(0.0)),
        ),
        ("paddingLeft", n(boxed.x)),
        ("clipsContent", json!(false)),
    ] {
        fields.insert(key.into(), value);
    }
    if kind == "ROUNDED_RECTANGLE" {
        fields.insert("cornerRadius".into(), n(0.4 * width.min(height)));
    }
    let _ = (boxed.right, boxed.bottom);
    Ok(fields)
}

/// `backgroundProps(entry, blobs)`.
fn background_props(entry: Option<&Value>, blobs: &Blobs) -> R<Props> {
    let Some(entry) = entry else {
        return Ok(Props::new());
    };
    let record = sublayer_record("RECTANGLE", Some(entry), None);
    let props = blobs
        .with(&record, |blobs| {
            node_change_to_props(&record, blobs, "occurrence", None)
        })
        .map_err(thrown)?;
    let mut kept = Props::new();
    for key in [
        "fills",
        "strokes",
        "strokeWeight",
        "strokeAlign",
        "strokeCap",
        "strokeJoin",
        "dashPattern",
        "cornerRadius",
        "effects",
        "fillStyleId",
        "strokeStyleId",
        "effectStyleId",
    ] {
        if let Some(value) = props.get(key) {
            kept.insert(key.into(), value.clone());
        }
    }
    Ok(kept)
}

/// `readShapeWithText(graph, shape, record, blobs)`.
fn read_shape_with_text(
    graph: &mut Graph,
    shape: &JsString,
    record: &Value,
    blobs: &Blobs,
) -> R<()> {
    let overrides = by_slot(get(record, "nodeGenerationData"));
    let (background, label) = (0.0, 1.0);
    let mut fields = background_props(slot(&overrides, background).as_ref(), blobs)?;
    let (kind, width, height, user_height) = {
        let node = graph
            .node(shape)
            .ok_or_else(|| "Error: missing shape".to_owned())?;
        (
            node.shape_with_text_type
                .value()
                .map(|kind| kind.as_str().to_owned())
                .unwrap_or_default(),
            number_of(node.width.value().copied()),
            number_of(node.height.value().copied()),
            number_of(node.shape_user_height.value().copied()),
        )
    };
    fields.insert(
        "shapeUserHeight".into(),
        n(if user_height > 0.0 {
            user_height
        } else {
            height
        }),
    );
    for (key, value) in shape_frame_fields(&kind, width, height)? {
        fields.insert(key, value);
    }
    graph.update_node(shape, patch_of(&fields)?)?;
    let derived = by_slot(get(record, "derivedImmutableFrameData"));
    let mut props = Props::new();
    if let Some(entry) = slot(&overrides, label) {
        props = text_props(Some(&entry), slot(&derived, label).as_ref(), blobs)?;
        text_layout(&mut props);
    }
    build_shape_with_text_label(graph, shape, props)
}

/// `buildShapeWithTextLabel(graph, shape, props)`.
fn build_shape_with_text_label(graph: &mut Graph, shape: &JsString, overrides: Props) -> R<()> {
    let (kind, width, height) = {
        let node = graph
            .node(shape)
            .ok_or_else(|| "Error: missing shape".to_owned())?;
        (
            node.shape_with_text_type
                .value()
                .map(|kind| kind.as_str().to_owned())
                .unwrap_or_default(),
            number_of(node.width.value().copied()),
            number_of(node.height.value().copied()),
        )
    };
    let boxed = label_box(&kind, width, height)?;
    let mut props = Props::new();
    for (key, value) in [
        ("name", json!("Text")),
        ("fontFamily", json!("Inter")),
        ("fontWeight", n(500.0)),
        ("fontSize", n(16.0)),
        ("lineHeight", percent(150.0)),
        ("letterSpacing", percent(-1.1)),
        ("textAlignHorizontal", json!("CENTER")),
        ("textAlignVertical", json!("TOP")),
        ("fills", solid_black(0.8)),
        ("textAutoResize", json!("HEIGHT")),
        ("layoutAlignSelf", json!("STRETCH")),
        ("x", n(boxed.x)),
        ("y", n(boxed.y)),
        ("width", n(boxed.width)),
        ("height", n((150.0 / 100.0) * 16.0)),
        ("text", json!("")),
    ] {
        props.insert(key.into(), value);
    }
    for (key, value) in overrides {
        props.insert(key, value);
    }
    graph.create_node("TEXT", shape, &patch_of(&props)?)?;
    Ok(())
}

// ---- connector ----------------------------------------------------------------------------

const MAGNETS: [&str; 10] = [
    "NONE",
    "AUTO",
    "AUTO_HORIZONTAL",
    "TOP",
    "RIGHT",
    "BOTTOM",
    "LEFT",
    "CENTER",
    "EDGE",
    "ABSOLUTE",
];
const CAPS: [&str; 8] = [
    "NONE",
    "ROUND",
    "SQUARE",
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
];
const LINE_TYPES: [&str; 3] = ["ELBOWED", "STRAIGHT", "CURVED"];
const LABEL_SECTIONS: [&str; 2] = ["MIDDLE_TO_START", "MIDDLE_TO_END"];
const LABEL_OFF_AXES: [&str; 3] = ["NONE", "ABOVE", "BELOW"];

/// `value ?? 0` of a numeric member.
fn number_or_zero(value: Option<&Value>) -> f64 {
    value
        .filter(|v| !v.is_null())
        .and_then(fig_import::js::as_number)
        .unwrap_or(0.0)
}

fn member_of(value: Option<&Value>, allowed: &[&str]) -> Option<String> {
    match value {
        Some(Value::String(text)) if allowed.contains(&text.as_str()) => Some(text.clone()),
        _ => None,
    }
}

/// `controlPointsOf(value, origin)`.
fn control_points_of(value: Option<&Value>, origin: (f64, f64)) -> Vec<(f64, f64, bool)> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .map(|item| {
            let position = get(item, "position");
            let axis_x = get(item, "axis").and_then(|a| get(a, "x"));
            (
                number_or_zero(position.and_then(|p| get(p, "x"))) - origin.0,
                number_or_zero(position.and_then(|p| get(p, "y"))) - origin.1,
                axis_x.is_some_and(truthy),
            )
        })
        .collect()
}

/// An endpoint record: the source id of its layer, its magnet and its position.
struct EndpointRecord {
    source_id: Option<String>,
    magnet: String,
    position: (f64, f64),
}

/// `endpointOf(value)`.
fn endpoint_of(value: Option<&Value>) -> EndpointRecord {
    let guid = value
        .filter(|v| !v.is_null())
        .and_then(|v| get(v, "endpointNodeID"))
        .filter(|g| truthy(g));
    let source_id = guid.and_then(|g| {
        let (session, local) = (
            get(g, "sessionID").and_then(fig_import::js::as_number),
            get(g, "localID").and_then(fig_import::js::as_number),
        );
        let unset = session == Some(4_294_967_295.0) && local == Some(4_294_967_295.0);
        (!unset).then(|| fig_graph::interpret::val::guid_string(g))
    });
    let position = value.and_then(|v| get(v, "position"));
    EndpointRecord {
        source_id,
        magnet: member_of(value.and_then(|v| get(v, "magnet")), &MAGNETS)
            .unwrap_or_else(|| "NONE".to_owned()),
        position: (
            number_or_zero(position.and_then(|p| get(p, "x"))),
            number_or_zero(position.and_then(|p| get(p, "y"))),
        ),
    }
}

/// `linkConnector(graph, connector, record, layerOf)`.
fn link_connector(
    graph: &mut Graph,
    connector: &JsString,
    record: &Value,
    sources: &IndexMap<JsString, JsString>,
) -> R<()> {
    let drawn = route_ends(graph, connector);
    let mut fields = Props::new();
    for (field, key, drawn_end) in [
        ("connectorStart", "connectorStart", drawn.map(|d| d.0)),
        ("connectorEnd", "connectorEnd", drawn.map(|d| d.1)),
    ] {
        let endpoint = endpoint_of(get(record, key));
        let node_id = endpoint
            .source_id
            .as_ref()
            .and_then(|id| sources.get(&JsString::from(id.as_str())));
        let bound = if node_id.is_some() || endpoint.source_id.is_none() {
            json!({
                "nodeId": node_id.map_or(Value::Null, |id| json!(id.to_string())),
                "magnet": endpoint.magnet,
                "position": { "x": n(endpoint.position.0), "y": n(endpoint.position.1) },
            })
        } else {
            let position = drawn_end.unwrap_or(endpoint.position);
            json!({
                "nodeId": null,
                "magnet": "NONE",
                "position": { "x": n(position.0), "y": n(position.1) },
            })
        };
        fields.insert(field.into(), bound);
    }
    graph.update_node(connector, patch_of(&fields)?)?;
    Ok(())
}

/// `connectorRouteEnds(graph, connector)`: where the line starts and ends in the parent's axes.
fn route_ends(graph: &Graph, connector: &JsString) -> Option<((f64, f64), (f64, f64))> {
    let node = graph.node(connector)?;
    let parts = graph.connector_sublayers(node)?;
    let line = graph.node(&parts.line)?;
    let scene_graph::types::Field::Value(Some(network)) = &line.vector_network else {
        return None;
    };
    let (first, last) = (network.vertices.first()?, network.vertices.last()?);
    let origin = (
        number_of(node.x.value().copied()) + number_of(line.x.value().copied()),
        number_of(node.y.value().copied()) + number_of(line.y.value().copied()),
    );
    Some((
        (origin.0 + first.x, origin.1 + first.y),
        (origin.0 + last.x, origin.1 + last.y),
    ))
}

fn connector_stroke() -> Value {
    let grey = n(117.0 / 255.0);
    json!({
        "type": "SOLID",
        "color": { "r": grey, "g": grey, "b": grey, "a": 1 },
        "opacity": 1,
        "visible": true,
        "weight": 4,
        "align": "CENTER",
        "cap": "ROUND",
        "join": "ROUND",
    })
}

fn white_fill() -> Value {
    json!([{ "type": "SOLID", "color": { "r": 1, "g": 1, "b": 1, "a": 1 }, "opacity": 1, "visible": true }])
}

fn with_overrides(mut props: Props, overrides: Props) -> Props {
    for (key, value) in overrides {
        props.insert(key, value);
    }
    props
}

/// `buildConnectorSublayers(graph, connector, { line, labelBackground, label })`.
fn build_connector_sublayers(
    graph: &mut Graph,
    connector: &JsString,
    line: Props,
    background: Props,
    label: Props,
) -> R<()> {
    let mut defaults = Props::new();
    for (key, value) in [
        ("name", json!("Line")),
        (
            "vectorNetwork",
            json!({ "vertices": [], "segments": [], "regions": [] }),
        ),
        ("fills", json!([])),
        ("strokes", json!([connector_stroke()])),
        ("strokeWeight", n(4.0)),
        ("cornerRadius", n(24.0)),
    ] {
        defaults.insert(key.into(), value);
    }
    graph.create_node(
        "VECTOR",
        connector,
        &patch_of(&with_overrides(defaults, line))?,
    )?;
    let mut defaults = Props::new();
    for (key, value) in [
        ("name", json!("Label background")),
        ("fills", white_fill()),
        ("cornerRadius", n(3.0)),
        ("visible", json!(false)),
    ] {
        defaults.insert(key.into(), value);
    }
    graph.create_node(
        "RECTANGLE",
        connector,
        &patch_of(&with_overrides(defaults, background))?,
    )?;
    let mut defaults = Props::new();
    for (key, value) in [
        ("name", json!("Label")),
        ("text", json!("")),
        ("fontFamily", json!("Inter")),
        ("fontWeight", n(500.0)),
        ("fontSize", n(16.0)),
        ("lineHeight", pixels(24.0)),
        ("textAlignHorizontal", json!("CENTER")),
        ("textAutoResize", json!("WIDTH_AND_HEIGHT")),
        ("fills", solid_black(1.0)),
        ("visible", json!(false)),
    ] {
        defaults.insert(key.into(), value);
    }
    graph.create_node(
        "TEXT",
        connector,
        &patch_of(&with_overrides(defaults, label))?,
    )?;
    Ok(())
}

/// `sublayerProps(type, entry, derived, blobs)`.
fn sublayer_props(
    kind: &str,
    entry: Option<&Value>,
    derived: Option<&Value>,
    blobs: &Blobs,
) -> R<Props> {
    let record = sublayer_record(kind, entry, derived);
    let mut props = blobs
        .with(&record, |blobs| {
            node_change_to_props(&record, blobs, "occurrence", None)
        })
        .map_err(thrown)?;
    props.shift_remove("nodeType");
    props.shift_remove("name");
    Ok(props)
}

/// `readConnector(graph, connector, record, blobs)`.
fn read_connector(graph: &mut Graph, connector: &JsString, record: &Value, blobs: &Blobs) -> R<()> {
    let overrides = by_slot(get(record, "nodeGenerationData"));
    let derived = by_slot(get(record, "derivedImmutableFrameData"));
    let (line, label, background) = (0.0, 1.0, 2.0);
    let origin = {
        let node = graph
            .node(connector)
            .ok_or_else(|| "Error: missing connector".to_owned())?;
        (
            number_of(node.x.value().copied()),
            number_of(node.y.value().copied()),
        )
    };
    let points = control_points_of(get(record, "connectorControlPoints"), origin);
    let handles = control_points_of(get(record, "connectorBezierControlPoints"), origin);
    let vector = |x: f64, y: f64| json!({ "x": n(x), "y": n(y) });
    let mut fields = Props::new();
    fields.insert("fills".into(), json!([]));
    fields.insert("strokes".into(), json!([]));
    fields.insert(
        "connectorLineType".into(),
        json!(
            member_of(get(record, "connectorLineStyle"), &LINE_TYPES)
                .unwrap_or_else(|| "ELBOWED".to_owned())
        ),
    );
    fields.insert(
        "connectorStartCap".into(),
        json!(
            member_of(get(record, "connectorStartCap"), &CAPS)
                .unwrap_or_else(|| "ROUND".to_owned())
        ),
    );
    fields.insert(
        "connectorEndCap".into(),
        json!(
            member_of(get(record, "connectorEndCap"), &CAPS)
                .unwrap_or_else(|| "ARROW_LINES".to_owned())
        ),
    );
    fields.insert(
        "connectorControlPoints".into(),
        Value::Array(
            points
                .iter()
                .map(|(x, y, horizontal)| {
                    json!({
                        "position": vector(*x, *y),
                        "direction": if *horizontal { "HORIZONTAL" } else { "VERTICAL" },
                    })
                })
                .collect(),
        ),
    );
    fields.insert(
        "connectorCurveHandles".into(),
        match handles.as_slice() {
            [first, second, ..] => json!([vector(first.0, first.1), vector(second.0, second.1)]),
            _ => Value::Null,
        },
    );
    let midpoint = get(record, "connectorTextMidpoint").filter(|v| truthy(v));
    let position = midpoint.and_then(|value| {
        let section = member_of(get(value, "section"), &LABEL_SECTIONS)?;
        let offset = get(value, "offset").and_then(fig_import::js::as_number)?;
        let off_axis = member_of(get(value, "offAxisOffset"), &LABEL_OFF_AXES)
            .unwrap_or_else(|| "NONE".to_owned());
        Some(json!({ "section": section, "offset": n(offset), "offAxis": off_axis }))
    });
    fields.insert(
        "connectorLabelPosition".into(),
        position.unwrap_or(Value::Null),
    );
    graph.update_node(connector, patch_of(&fields)?)?;
    let text = slot(&overrides, label).and_then(|entry| {
        get(&entry, "textData")
            .and_then(|d| get(d, "characters"))
            .cloned()
    });
    let has_text = match text {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    };
    let plate = sublayer_props(
        "RECTANGLE",
        slot(&overrides, background).as_ref(),
        slot(&derived, background).as_ref(),
        blobs,
    )?;
    let label_props = sublayer_props(
        "TEXT",
        slot(&overrides, label).as_ref(),
        slot(&derived, label).as_ref(),
        blobs,
    )?;
    let line_props = sublayer_props(
        "VECTOR",
        slot(&overrides, line).as_ref(),
        slot(&derived, line).as_ref(),
        blobs,
    )?;
    let mut plate_props = plate.clone();
    plate_props.insert("visible".into(), json!(has_text));
    let mut label_out = label_props.clone();
    for key in ["x", "y"] {
        label_out.insert(
            key.into(),
            n(number_or_zero(label_props.get(key)) + number_or_zero(plate.get(key))),
        );
    }
    label_out.insert("visible".into(), json!(has_text));
    build_connector_sublayers(graph, connector, line_props, plate_props, label_out)
}

// ---- entry points -------------------------------------------------------------------------

/// `codec.read(graph, node, record, blobs)`.
pub(crate) fn read(
    graph: &mut Graph,
    node: &JsString,
    node_type: &str,
    record: &Value,
    blobs: &Blobs,
) -> R<()> {
    match node_type {
        "STICKY" => read_sticky(graph, node, record, blobs),
        "SHAPE_WITH_TEXT" => read_shape_with_text(graph, node, record, blobs),
        "CONNECTOR" => read_connector(graph, node, record, blobs),
        // A type without a codec has nothing to read: `generatedFrameCodec` (`codecs.ts:15`)
        // returns undefined for it and `materialize.ts:589` skips the read, as the caller here
        // (`assemble.rs`, the three codec types) does.
        _ => Ok(()),
    }
}

/// `codec.link(graph, node, record, layerOf)`.
pub(crate) fn link(
    graph: &mut Graph,
    node: &JsString,
    record: &Value,
    sources: &IndexMap<JsString, JsString>,
) -> R<()> {
    link_connector(graph, node, record, sources)
}
