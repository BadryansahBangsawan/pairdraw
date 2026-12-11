//! The vector tools: `create_vector` (`tools/create/vector.ts`), `path_get`, `path_set`,
//! `path_scale`, `path_flip` and `path_move` (`tools/vector/path.ts`), and `parseVectorNetworkJSON`
//! (`tools/vector/network.ts`).

use js_value::{JsObject, JsValue, units as js_units};
use scene_graph::types::JsString;
use serde_json::{Value, json};
use valibot::{Item, Schema};

use super::args;
use super::host::Host;
use super::json::{node_summary, not_found};
use crate::R;
use crate::e8::value::{self, V, obj, s};

/// A number as the marker JSON writes it.
fn marked(x: f64) -> Value {
    if x == 0.0 && x.is_sign_negative() {
        json!({ "$num": "-0" })
    } else if x.is_finite() {
        json!(x)
    } else if x.is_nan() {
        json!({ "$num": "NaN" })
    } else if x > 0.0 {
        json!({ "$num": "Infinity" })
    } else {
        json!({ "$num": "-Infinity" })
    }
}

/// A value as marker JSON, for the shared vector crates.
pub(super) fn to_serde(v: &V) -> R<Value> {
    serde_json::from_str(&value::marker_json(v)).map_err(|e| format!("TypeError: {e}"))
}

/// What the shared vector crates answered, as a tool value.
pub(super) fn from_serde(v: &Value) -> V {
    match js_json::parse(&js_value::units(&v.to_string())) {
        Some(json) => value::decode(&json, true),
        None => V::Undef,
    }
}

fn js_to_v(v: &JsValue) -> V {
    value::decode(&js_value::to_json(v), true)
}

fn js_to_serde(v: &JsValue) -> R<Value> {
    serde_json::from_str(&js_value::to_marker_json(v)).map_err(|e| format!("TypeError: {e}"))
}

fn error(message: &str) -> V {
    obj(vec![("error", s(message))])
}

fn text_of(v: &Value, key: &str) -> f64 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::Object(o)) => match o.get("$num").and_then(Value::as_str) {
            Some("Infinity") => f64::INFINITY,
            Some("-Infinity") => f64::NEG_INFINITY,
            Some("-0") => -0.0,
            _ => f64::NAN,
        },
        _ => f64::NAN,
    }
}

// --- parseVectorNetworkJSON (tools/vector/network.ts) ------------------------------------------

fn finite_number() -> Schema {
    valibot::pipe(valibot::number(), [Item::from(valibot::finite())])
}

fn whole_number() -> Schema {
    valibot::pipe(valibot::number(), [Item::from(valibot::integer())])
}

fn zero_point() -> JsValue {
    let mut o = JsObject::new();
    o.insert(&js_units("x"), JsValue::Number(0.0));
    o.insert(&js_units("y"), JsValue::Number(0.0));
    JsValue::Object(o)
}

/// `vectorNetworkJSONSchema`.
fn network_json_schema() -> Schema {
    let point = valibot::object([("x", finite_number()), ("y", finite_number())]);
    let vertex = valibot::object([
        ("x", finite_number()),
        ("y", finite_number()),
        ("strokeCap", valibot::optional(valibot::string())),
        ("strokeJoin", valibot::optional(valibot::string())),
        ("cornerRadius", valibot::optional(finite_number())),
        (
            "handleMirroring",
            valibot::optional(valibot::picklist_str(["NONE", "ANGLE", "ANGLE_AND_LENGTH"])),
        ),
    ]);
    let segment = valibot::object([
        ("start", whole_number()),
        ("end", whole_number()),
        (
            "tangentStart",
            valibot::optional_with(point.clone(), zero_point()),
        ),
        ("tangentEnd", valibot::optional_with(point, zero_point())),
    ]);
    let region = valibot::object([
        ("windingRule", valibot::picklist_str(["NONZERO", "EVENODD"])),
        ("loops", valibot::array(valibot::array(whole_number()))),
    ]);
    let network = valibot::object([
        ("vertices", valibot::array(vertex)),
        ("segments", valibot::array(segment)),
        (
            "regions",
            valibot::optional_with(valibot::array(region), JsValue::Array(Vec::new())),
        ),
    ]);
    let checked = valibot::raw_check(|dataset| {
        if !dataset.typed {
            return Vec::new();
        }
        let Ok(value) = js_to_serde(&dataset.value) else {
            return Vec::new();
        };
        sg_vector_network::validate_vector_network(value)
            .unwrap_or_default()
            .into_iter()
            .map(|message| valibot::IssueInfo {
                message: Some(message),
                ..valibot::IssueInfo::default()
            })
            .collect()
    });
    valibot::pipe(
        valibot::string(),
        [
            Item::from(valibot::parse_json()),
            Item::from(checked),
            Item::from(network),
        ],
    )
}

/// `parseVectorNetworkJSON(text)`: the network, or the tool's error text.
fn parse_network_json(text: &[u16]) -> Result<Value, String> {
    let result = valibot::safe_parse(&network_json_schema(), JsValue::String(text.to_vec()));
    if result.success {
        return js_to_serde(&result.output);
    }
    let issues = result.issues.unwrap_or_default();
    if issues.iter().any(|issue| issue.type_ == "parse_json") {
        return Err("Invalid VectorNetwork JSON".to_owned());
    }
    Err(format!(
        "Invalid VectorNetwork: {}",
        issues
            .iter()
            .map(|issue| issue.message.clone())
            .collect::<Vec<_>>()
            .join("; ")
    ))
}

// --- create_vector -----------------------------------------------------------------------------

struct ParsedPath {
    network: Value,
    size: Option<(f64, f64)>,
}

fn parse_svg_vector_path(path: &str) -> R<Result<ParsedPath, String>> {
    let network = sg_parse_path::parse_svg_path(
        path.to_owned(),
        json!({ "$undefined": true }),
        json!({ "$undefined": true }),
    )?;
    let empty = network
        .get("segments")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty);
    if empty {
        return Ok(Err(
            "SVG path data must contain at least one drawable segment".to_owned(),
        ));
    }
    let bounds = core_vector::compute_accurate_bounds(network.clone())?;
    let (x, y) = (text_of(&bounds, "x"), text_of(&bounds, "y"));
    let (width, height) = (text_of(&bounds, "width"), text_of(&bounds, "height"));
    // Figma's vectors cannot be 0x0, so a path that never leaves its start is not one.
    if width == 0.0 && height == 0.0 {
        return Ok(Err(
            "SVG path data must span some width or height".to_owned()
        ));
    }
    let moved = sg_vector_network::transform_vector_network(
        vec![1.0, 0.0, -x, 0.0, 1.0, -y, 0.0, 0.0, 1.0],
        network,
    )?;
    Ok(Ok(ParsedPath {
        network: moved,
        size: Some((width, height)),
    }))
}

fn parse_vector_path(path: &[u16]) -> R<Result<ParsedPath, String>> {
    let text = String::from_utf16_lossy(path);
    let trimmed = text.trim_matches(js_value::ops::is_js_space);
    if trimmed.starts_with(['M', 'm']) {
        return parse_svg_vector_path(trimmed);
    }
    let units: Vec<u16> = trimmed.encode_utf16().collect();
    Ok(parse_network_json(&units).map(|network| ParsedPath {
        network,
        size: None,
    }))
}

/// `parseOptionalToolColor(value, profile)`: the colour, no colour, or the refusal.
fn optional_color(host: &Host<'_>, input: &JsValue, key: &str) -> R<Result<Option<V>, V>> {
    let Some(text) = args::text(input, key) else {
        return Ok(Ok(None));
    };
    let profile = String::from_utf16_lossy(&host.g.document_color_space.0);
    let parsed = core_tool_color::tool_color(&JsValue::String(text), Some(profile))?;
    if matches!(&parsed, JsValue::Object(o) if o.contains_key("error")) {
        return Ok(Err(js_to_v(&parsed)));
    }
    Ok(Ok(Some(js_to_v(&parsed))))
}

pub fn create_vector(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let mut parsed_path = None;
    if let Some(path) = args::text(input, "path") {
        match parse_vector_path(&path)? {
            Ok(parsed) => parsed_path = Some(parsed),
            Err(message) => return Ok(error(&message)),
        }
    }
    // Both colours are read before the node exists, so a bad one creates nothing.
    let fill = match optional_color(host, input, "fill")? {
        Ok(color) => color,
        Err(refusal) => return Ok(refusal),
    };
    let stroke = match optional_color(host, input, "stroke")? {
        Ok(color) => color,
        Err(refusal) => return Ok(refusal),
    };
    let parent = match args::text(input, "parent_id").filter(|id| !id.is_empty()) {
        Some(id) => host.node_by_id(&JsString(id))?,
        None => None,
    };
    if let Some(parent) = &parent {
        host.fresh()?;
        host.g.assert_child_placement(parent, "create_vector")?;
    }
    let V::Node(node) = host.api_call("createVector", &[])? else {
        return Err("TypeError: createVector did not make a layer".to_owned());
    };
    for key in ["x", "y"] {
        host.set(
            &node,
            key,
            &V::Num(args::num(input, key).unwrap_or_default()),
        )?;
    }
    if let Some(name) = args::text(input, "name").filter(|name| !name.is_empty()) {
        host.set(&node, "name", &V::Str(name))?;
    }
    if let Some(parsed) = &parsed_path {
        if let Some((width, height)) = parsed.size {
            host.call(&node, "resize", &[V::Num(width), V::Num(height)])?;
        }
        host.fresh()?;
        let changes = obj(vec![("vectorNetwork", from_serde(&parsed.network))]);
        host.g.update_node(&node, value::to_patch(&changes)?)?;
    }
    if let Some(color) = fill {
        let paint = obj(vec![("type", s("SOLID")), ("color", color)]);
        host.set(&node, "fills", &V::Arr(vec![paint]))?;
    }
    if let Some(color) = stroke {
        host.fresh()?;
        let weight = args::num(input, "stroke_weight").unwrap_or(1.0);
        let paint = obj(vec![
            ("type", s("SOLID")),
            ("color", color),
            ("weight", V::Num(weight)),
            ("opacity", V::Num(1.0)),
            ("visible", V::Bool(true)),
            ("align", s("CENTER")),
        ]);
        let changes = obj(vec![("strokes", V::Arr(vec![paint]))]);
        host.g.update_node(&node, value::to_patch(&changes)?)?;
    }
    if let Some(parent) = &parent {
        host.call(parent, "appendChild", &[V::Node(node.clone())])?;
    }
    node_summary(host, &node)
}

// --- path tools --------------------------------------------------------------------------------

fn id_arg(input: &JsValue) -> JsString {
    JsString(args::text(input, "id").unwrap_or_default())
}

/// The layer in the graph, with its vector network (a clone when `clone`).
fn vector_node(
    host: &mut Host<'_>,
    id: &JsString,
) -> R<Result<(scene_graph::types::SceneNode, V), V>> {
    host.fresh()?;
    let Some(node) = host.g.node(id).cloned() else {
        return Ok(Err(not_found(id)));
    };
    let network = value::node_field(&node, "vectorNetwork");
    if !network.truthy() {
        let mut text = js_units("Node \"");
        text.extend(&id.0);
        text.extend(js_units("\" has no vector data"));
        return Ok(Err(obj(vec![("error", V::Str(text))])));
    }
    Ok(Ok((node, network)))
}

pub fn path_get(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    match vector_node(host, &id)? {
        Ok((_, network)) => Ok(obj(vec![
            ("id", V::Str(id.0.clone())),
            ("vectorNetwork", network),
        ])),
        Err(refusal) => Ok(refusal),
    }
}

/// `writePath(figma, node, network)`.
fn write_path(host: &mut Host<'_>, node: &scene_graph::types::SceneNode, network: Value) -> R<()> {
    let rebased =
        core_vector::rebase_vector_network(network.clone(), json!({ "$undefined": true }))?;
    let field = |key: &str| to_serde(&value::node_field(node, key));
    let (x, y) = (
        num_of(&value::node_field(node, "x")) + text_of(&rebased, "x"),
        num_of(&value::node_field(node, "y")) + text_of(&rebased, "y"),
    );
    let fill_geometry = core_vector::regenerate_fill_geometry(
        rebased.get("vectorNetwork").cloned().unwrap_or(Value::Null),
        field("fillGeometry")?,
        field("cornerRadius")?,
    )?;
    let changes = obj(vec![
        ("x", V::Num(x)),
        ("y", V::Num(y)),
        (
            "width",
            from_serde(rebased.get("width").unwrap_or(&Value::Null)),
        ),
        (
            "height",
            from_serde(rebased.get("height").unwrap_or(&Value::Null)),
        ),
        (
            "vectorNetwork",
            from_serde(rebased.get("vectorNetwork").unwrap_or(&Value::Null)),
        ),
        ("fillGeometry", from_serde(&fill_geometry)),
        ("strokeGeometry", V::Arr(Vec::new())),
    ]);
    host.fresh()?;
    let id = node.id.value().cloned().unwrap_or_default();
    host.g.update_node(&id, value::to_patch(&changes)?)?;
    Ok(())
}

fn num_of(v: &V) -> f64 {
    match v {
        V::Num(n) => *n,
        _ => f64::NAN,
    }
}

pub fn path_set(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    host.fresh()?;
    let Some(node) = host.g.node(&id).cloned() else {
        return Ok(not_found(&id));
    };
    let path = args::text(input, "path").unwrap_or_default();
    let network = match parse_network_json(&path) {
        Ok(network) => network,
        Err(message) => return Ok(error(&message)),
    };
    write_path(host, &node, network)?;
    Ok(obj(vec![("id", V::Str(id.0.clone()))]))
}

/// A vertex or tangent point as `{x, y}` marker JSON in place.
fn point_set(point: &mut Value, key: &str, x: f64) {
    if let Some(map) = point.as_object_mut() {
        map.insert(key.to_owned(), marked(x));
    }
}

/// Every vertex, then every segment, of a network as arrays to edit.
fn each<'a>(network: &'a mut Value, key: &str) -> Vec<&'a mut Value> {
    network
        .get_mut(key)
        .and_then(Value::as_array_mut)
        .map(|items| items.iter_mut().collect())
        .unwrap_or_default()
}

pub fn path_scale(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    let factor = args::num(input, "factor").unwrap_or_default();
    let (node, network) = match vector_node(host, &id)? {
        Ok(found) => found,
        Err(refusal) => return Ok(refusal),
    };
    let mut network = sg_vector_network::clone_vector_network(to_serde(&network)?)?;
    let center_x = num_of(&value::node_field(&node, "width")) / 2.0;
    let center_y = num_of(&value::node_field(&node, "height")) / 2.0;
    for vertex in each(&mut network, "vertices") {
        let (x, y) = (text_of(vertex, "x"), text_of(vertex, "y"));
        point_set(vertex, "x", center_x + (x - center_x) * factor);
        point_set(vertex, "y", center_y + (y - center_y) * factor);
    }
    for segment in each(&mut network, "segments") {
        for tangent in ["tangentStart", "tangentEnd"] {
            if let Some(point) = segment.get_mut(tangent) {
                let (x, y) = (text_of(point, "x"), text_of(point, "y"));
                point_set(point, "x", x * factor);
                point_set(point, "y", y * factor);
            }
        }
    }
    write_path(host, &node, network)?;
    Ok(obj(vec![
        ("id", V::Str(id.0.clone())),
        ("factor", V::Num(factor)),
    ]))
}

pub fn path_flip(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    let axis = args::text(input, "axis").unwrap_or_default();
    let (node, network) = match vector_node(host, &id)? {
        Ok(found) => found,
        Err(refusal) => return Ok(refusal),
    };
    let mut network = sg_vector_network::clone_vector_network(to_serde(&network)?)?;
    let horizontal = axis == js_units("horizontal");
    let width = num_of(&value::node_field(&node, "width"));
    let height = num_of(&value::node_field(&node, "height"));
    let key = if horizontal { "x" } else { "y" };
    for vertex in each(&mut network, "vertices") {
        let at = text_of(vertex, key);
        point_set(
            vertex,
            key,
            if horizontal { width - at } else { height - at },
        );
    }
    for segment in each(&mut network, "segments") {
        for tangent in ["tangentStart", "tangentEnd"] {
            if let Some(point) = segment.get_mut(tangent) {
                let at = text_of(point, key);
                point_set(point, key, -at);
            }
        }
    }
    write_path(host, &node, network)?;
    Ok(obj(vec![
        ("id", V::Str(id.0.clone())),
        ("axis", V::Str(axis)),
    ]))
}

pub fn path_move(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    let dx = args::num(input, "dx").unwrap_or_default();
    let dy = args::num(input, "dy").unwrap_or_default();
    let (node, network) = match vector_node(host, &id)? {
        Ok(found) => found,
        Err(refusal) => return Ok(refusal),
    };
    let mut network = sg_vector_network::clone_vector_network(to_serde(&network)?)?;
    for vertex in each(&mut network, "vertices") {
        let (x, y) = (text_of(vertex, "x"), text_of(vertex, "y"));
        point_set(vertex, "x", x + dx);
        point_set(vertex, "y", y + dy);
    }
    write_path(host, &node, network)?;
    Ok(obj(vec![
        ("id", V::Str(id.0.clone())),
        ("dx", V::Num(dx)),
        ("dy", V::Num(dy)),
    ]))
}
