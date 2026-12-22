//! `vector/vectorize/beside.ts` and `placement.ts`, and the editor action that records the result
//! (`editor/vectorize.ts` `addVectorFrameBeside`), given the `SVGVectorizeResult` the vectorizer
//! service returned.
//!
//! The service itself, `vectorizeImage` -> `preprocessForVectorize`
//! (`packages/core/src/vector/vectorize/preprocess.ts`), decodes and re-encodes the raster through
//! CanvasKit (`MakeImageFromEncoded`, `MakeRasterDirectSurface`, `Image.encodeToBytes(PNG)`) and
//! then traces it, so it is milestone 3; everything after the service answered is here.

use std::cell::RefCell;
use std::rc::Rc;

use js_json::Json;
use js_value::JsObject;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodePatch, SceneNode};
use sg_script::read::invalid;

use super::Act;
use crate::e4::{Subtree, restore_subtree, snapshot_subtree};
use crate::{Editor, R, child_ids, kind};

/// `VECTORIZE_RESULT_GAP`: room kept between the image and the vectors made from it.
pub const VECTORIZE_RESULT_GAP: f64 = 40.0;

/// `SVGVectorizeResult`: the paths to draw and the tight bounds of their geometry.
pub struct Vectorized {
    pub paths: Vec<Json>,
    pub content: Rect,
}

/// A `{x, y, width, height}` rectangle.
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// `overlaps(rect, other, gap)`.
    fn overlaps(&self, other: &Rect, gap: f64) -> bool {
        self.x < other.x + other.width + gap
            && self.x + self.width + gap > other.x
            && self.y < other.y + other.height + gap
            && self.y + self.height + gap > other.y
    }
}

fn number(value: Option<&Json>) -> Option<f64> {
    match value {
        Some(Json::Num(number)) => Some(*number),
        _ => None,
    }
}

fn field_of<'a>(value: Option<&'a Json>, key: &str) -> Option<&'a Json> {
    value?.get(key)
}

fn is_number(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Num(_)))
}

fn is_integer(value: Option<&Json>) -> Option<f64> {
    match value {
        Some(Json::Num(number)) if number.is_finite() && number.fract() == 0.0 => Some(*number),
        _ => None,
    }
}

fn is_string(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Str(_)))
}

fn is_string_or_null(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Str(_) | Json::Null))
}

fn is_bool(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Bool(_)))
}

fn is_text(value: Option<&Json>, expected: &str) -> bool {
    matches!(
        value,
        Some(Json::Str(units)) if units.iter().copied().eq(expected.encode_utf16())
    )
}

fn has_keys(value: &Json, required: &[&str], optional: &[&str]) -> bool {
    let Json::Obj(entries) = value else {
        return false;
    };
    for (name, _) in entries {
        let name = String::from_utf16_lossy(name);
        if !required.contains(&name.as_str()) && !optional.contains(&name.as_str()) {
            return false;
        }
    }
    required.iter().all(|key| value.get(key).is_some())
}

fn valid_rect(value: &Json) -> bool {
    has_keys(value, &["x", "y", "width", "height"], &[])
        && ["x", "y", "width", "height"]
            .iter()
            .all(|key| is_number(value.get(key)))
}

fn valid_vector(value: &Json) -> bool {
    has_keys(value, &["x", "y"], &[]) && is_number(value.get("x")) && is_number(value.get("y"))
}

fn table_field_valid(key: &str, value: &Json) -> bool {
    let mut object = JsObject::new();
    object.insert(key, crate::e10::json_to_js(value));
    scene_graph::types::decode_node_patch(&js_value::to_marker_json(&JsValue::Object(object)))
        .is_ok()
}

fn valid_paints(fills: &Json, strokes: &Json) -> bool {
    if !matches!(fills, Json::Arr(_)) || !matches!(strokes, Json::Arr(_)) {
        return false;
    }
    let mut object = JsObject::new();
    object.insert("fills", crate::e10::json_to_js(fills));
    object.insert("strokes", crate::e10::json_to_js(strokes));
    scene_graph::types::decode_node_patch(&js_value::to_marker_json(&JsValue::Object(object)))
        .is_ok()
}

fn valid_fills(fills: &Json) -> bool {
    if !matches!(fills, Json::Arr(_)) {
        return false;
    }
    let mut object = JsObject::new();
    object.insert("fills", crate::e10::json_to_js(fills));
    scene_graph::types::decode_node_patch(&js_value::to_marker_json(&JsValue::Object(object)))
        .is_ok()
}

fn valid_network(value: &Json) -> bool {
    if !table_field_valid("vectorNetwork", value) {
        return false;
    }
    let Some(Json::Arr(vertices)) = value.get("vertices") else {
        return false;
    };
    let Some(Json::Arr(segments)) = value.get("segments") else {
        return false;
    };
    let Some(Json::Arr(regions)) = value.get("regions") else {
        return false;
    };
    for segment in segments {
        if !matches!(segment, Json::Obj(_)) {
            return false;
        }
        let Some(start) = is_integer(segment.get("start")) else {
            return false;
        };
        let Some(end) = is_integer(segment.get("end")) else {
            return false;
        };
        if start < 0.0
            || end < 0.0
            || start >= vertices.len() as f64
            || end >= vertices.len() as f64
        {
            return false;
        }
        let (Some(tangent_start), Some(tangent_end)) =
            (segment.get("tangentStart"), segment.get("tangentEnd"))
        else {
            return false;
        };
        if !valid_vector(tangent_start) || !valid_vector(tangent_end) {
            return false;
        }
    }
    for region in regions {
        let Some(Json::Arr(loops)) = region.get("loops") else {
            return false;
        };
        for loop_ in loops {
            let Json::Arr(indices) = loop_ else {
                return false;
            };
            for index in indices {
                let Some(index) = is_integer(Some(index)) else {
                    return false;
                };
                if index < 0.0 || index >= segments.len() as f64 {
                    return false;
                }
            }
        }
    }
    true
}

fn valid_element(value: &Json) -> bool {
    if !has_keys(
        value,
        &[],
        &["key", "kind", "name", "opacity", "visible", "clip"],
    ) {
        return false;
    }
    if value.get("key").is_some() && !is_number(value.get("key")) {
        return false;
    }
    if value.get("kind").is_some()
        && !is_text(value.get("kind"), "group")
        && !is_text(value.get("kind"), "shape")
    {
        return false;
    }
    if value.get("name").is_some() && !is_string_or_null(value.get("name")) {
        return false;
    }
    if value.get("opacity").is_some() && !is_number(value.get("opacity")) {
        return false;
    }
    if value.get("visible").is_some() && !is_bool(value.get("visible")) {
        return false;
    }
    if value.get("clip").is_some()
        && value.get("clip") != Some(&Json::Null)
        && !is_number(value.get("clip"))
    {
        return false;
    }
    true
}

fn valid_elements(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Arr(items)) if items.iter().all(valid_element))
}

fn valid_clips(value: &Json) -> bool {
    let Json::Arr(clips) = value else {
        return false;
    };
    clips.iter().all(|clip| {
        has_keys(clip, &["id", "visible", "shapes"], &[])
            && is_string(clip.get("id"))
            && is_bool(clip.get("visible"))
            && matches!(
                clip.get("shapes"),
                Some(Json::Arr(shapes)) if shapes.iter().all(|shape| {
                    has_keys(shape, &["network", "visible"], &[])
                        && is_bool(shape.get("visible"))
                        && shape.get("network").is_some_and(valid_network)
                })
            )
    })
}

fn valid_path(value: &Json) -> bool {
    if !has_keys(
        value,
        &["vectorNetwork", "fills", "strokes", "elements"],
        &["clips"],
    ) {
        return false;
    }
    let Some(network) = value.get("vectorNetwork") else {
        return false;
    };
    let (Some(fills), Some(strokes)) = (value.get("fills"), value.get("strokes")) else {
        return false;
    };
    if !valid_network(network) || !valid_paints(fills, strokes) {
        return false;
    }
    if !valid_elements(value.get("elements")) {
        return false;
    }
    if let Some(clips) = value.get("clips")
        && !valid_clips(clips)
    {
        return false;
    }
    true
}

fn valid_text_run(value: &Json) -> bool {
    has_keys(
        value,
        &[
            "text",
            "fill",
            "fillOpacity",
            "fontFamily",
            "fontSize",
            "fontWeight",
            "italic",
            "letterSpacing",
            "textDecoration",
            "fills",
        ],
        &[],
    ) && is_string(value.get("text"))
        && is_string_or_null(value.get("fill"))
        && is_number(value.get("fillOpacity"))
        && is_string_or_null(value.get("fontFamily"))
        && is_number(value.get("fontSize"))
        && is_number(value.get("fontWeight"))
        && is_bool(value.get("italic"))
        && is_number(value.get("letterSpacing"))
        && (is_text(value.get("textDecoration"), "NONE")
            || is_text(value.get("textDecoration"), "UNDERLINE")
            || is_text(value.get("textDecoration"), "STRIKETHROUGH"))
        && value.get("fills").is_some_and(valid_fills)
}

fn valid_text(value: &Json) -> bool {
    if !has_keys(
        value,
        &["pieces", "matrix", "elements", "pathIndex"],
        &["clips"],
    ) {
        return false;
    }
    let Some(Json::Arr(pieces)) = value.get("pieces") else {
        return false;
    };
    if !pieces.iter().all(|piece| {
        has_keys(piece, &["x", "y", "anchor", "runs"], &[])
            && is_number(piece.get("x"))
            && is_number(piece.get("y"))
            && (is_text(piece.get("anchor"), "start")
                || is_text(piece.get("anchor"), "middle")
                || is_text(piece.get("anchor"), "end"))
            && matches!(
                piece.get("runs"),
                Some(Json::Arr(runs)) if runs.iter().all(valid_text_run)
            )
    }) {
        return false;
    }
    if !matches!(
        value.get("matrix"),
        Some(Json::Arr(items)) if items.iter().all(|item| is_number(Some(item)))
    ) {
        return false;
    }
    if !valid_elements(value.get("elements")) || !is_number(value.get("pathIndex")) {
        return false;
    }
    if let Some(clips) = value.get("clips")
        && !valid_clips(clips)
    {
        return false;
    }
    true
}

fn valid_vectorized(value: &Json) -> bool {
    has_keys(value, &["paths", "texts", "contentBounds"], &[])
        && matches!(
            value.get("paths"),
            Some(Json::Arr(paths)) if paths.iter().all(valid_path)
        )
        && matches!(
            value.get("texts"),
            Some(Json::Arr(texts)) if texts.iter().all(valid_text)
        )
        && value.get("contentBounds").is_some_and(valid_rect)
}

/// One entry of `vectorized` after the strict schema check; malformed input is refused before
/// the action runs, with no change to the graph.
pub fn parse_vectorized(value: Option<&Json>) -> R<Vectorized> {
    let Some(value) = value else {
        return Err(invalid("\"vectorized\" is malformed"));
    };
    if !valid_vectorized(value) {
        return Err(invalid("\"vectorized\" is malformed"));
    }
    let paths = match value.get("paths") {
        Some(Json::Arr(items)) => items.clone(),
        _ => Vec::new(),
    };
    let content = match value.get("contentBounds") {
        Some(content) => content,
        _ => return Err(invalid("\"vectorized\" is malformed")),
    };
    let rect = |key: &str| number(content.get(key)).unwrap_or(f64::NAN);
    Ok(Vectorized {
        paths,
        content: Rect {
            x: rect("x"),
            y: rect("y"),
            width: rect("width"),
            height: rect("height"),
        },
    })
}

// ---------------------------------------------------------------- node properties

/// `appearanceProps(node)`: how the image draws, which the vectors keep.
const APPEARANCE: [&str; 18] = [
    "name",
    "opacity",
    "visible",
    "blendMode",
    "effects",
    "strokes",
    "strokeStyleId",
    "strokeCap",
    "strokeJoin",
    "strokeMiterLimit",
    "dashPattern",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "independentCorners",
    "cornerSmoothing",
];

/// `siblingProps(node)`: how a sibling sits in its parent.
const SIBLING: [&str; 12] = [
    "rotation",
    "flipX",
    "flipY",
    "horizontalConstraint",
    "verticalConstraint",
    "layoutPositioning",
    "layoutGrow",
    "layoutAlignSelf",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
];

/// The node as its driver JSON, so a copied property keeps its typed shape.
fn node_json(node: &SceneNode) -> Json {
    let text = scene_graph::types::encode_node(node);
    js_json::parse(&text.encode_utf16().collect::<Vec<u16>>()).unwrap_or(Json::Null)
}

fn copied(json: &Json, keys: &[&'static str]) -> Vec<(&'static str, JsValue)> {
    keys.iter()
        .filter_map(|key| {
            json.get(key)
                .map(|value| (*key, crate::e10::json_to_js(value)))
        })
        .collect()
}

/// `hasRoundedCorners(node)`.
fn has_rounded_corners(json: &Json) -> bool {
    if matches!(json.get("independentCorners"), Some(Json::Bool(true))) {
        return [
            "topLeftRadius",
            "topRightRadius",
            "bottomRightRadius",
            "bottomLeftRadius",
        ]
        .iter()
        .any(|key| number(json.get(key)).is_some_and(|radius| radius > 0.0));
    }
    number(json.get("cornerRadius")).is_some_and(|radius| radius > 0.0)
}

fn appearance_props(node: &SceneNode) -> Vec<(&'static str, JsValue)> {
    let json = node_json(node);
    let mut props = copied(&json, &APPEARANCE);
    let clips =
        matches!(json.get("clipsContent"), Some(Json::Bool(true))) || has_rounded_corners(&json);
    props.push(("clipsContent", JsValue::Bool(clips)));
    props
}

fn sibling_props(node: &SceneNode) -> Vec<(&'static str, JsValue)> {
    copied(&node_json(node), &SIBLING)
}

fn num_of(node: &Json, key: &str) -> f64 {
    number(node.get(key)).unwrap_or(0.0)
}

// ---------------------------------------------------------------- geometry

fn patch(entries: Vec<(&str, JsValue)>) -> R<NodePatch> {
    let mut object = JsObject::new();
    for (key, value) in entries {
        object.insert(key, value);
    }
    scene_graph::types::decode_node_patch(&js_value::to_marker_json(&JsValue::Object(object)))
}

fn key(id: &str) -> JsString {
    JsString(id.encode_utf16().collect())
}

fn serde_number(number: f64) -> serde_json::Value {
    if number.is_nan() {
        serde_json::json!({ "$num": "NaN" })
    } else if number == f64::INFINITY {
        serde_json::json!({ "$num": "Infinity" })
    } else if number == f64::NEG_INFINITY {
        serde_json::json!({ "$num": "-Infinity" })
    } else {
        serde_json::Number::from_f64(number)
            .map_or(serde_json::Value::Null, serde_json::Value::Number)
    }
}

fn serde(value: &Json) -> serde_json::Value {
    match value {
        Json::Null => serde_json::Value::Null,
        Json::Bool(flag) => serde_json::Value::Bool(*flag),
        Json::Num(number) => serde_number(*number),
        Json::Str(units) => serde_json::Value::String(String::from_utf16_lossy(units)),
        Json::Arr(items) => serde_json::Value::Array(items.iter().map(serde).collect()),
        Json::Obj(entries) => serde_json::Value::Object(
            entries
                .iter()
                .map(|(name, value)| (String::from_utf16_lossy(name), serde(value)))
                .collect(),
        ),
    }
}

fn decode_number(value: &serde_json::Value) -> Option<f64> {
    value.as_f64().or_else(|| {
        Some(match value.get("$num")?.as_str()? {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            _ => return None,
        })
    })
}

fn bounds_of(value: &serde_json::Value, key: &str) -> f64 {
    value.get(key).and_then(decode_number).unwrap_or(f64::NAN)
}

/// `resolveVectorFramePlacement(node, content)`.
fn resolve_placement(node: &Json, content: Rect) -> (Rect, f64, f64) {
    let width = num_of(node, "width");
    let height = num_of(node, "height");
    let tighten = num_of(node, "rotation") == 0.0
        && content.width > 0.0
        && content.height > 0.0
        && (content.x > 0.0
            || content.y > 0.0
            || content.width < width - 0.5
            || content.height < height - 0.5);
    let offset_x = if tighten { content.x } else { 0.0 };
    let offset_y = if tighten { content.y } else { 0.0 };
    (
        Rect {
            x: num_of(node, "x") + offset_x,
            y: num_of(node, "y") + offset_y,
            width: if tighten { content.width } else { width },
            height: if tighten { content.height } else { height },
        },
        offset_x,
        offset_y,
    )
}

/// `normalizeVectorToNodeBounds(network)`: the network shifted into its own bounds.
fn normalize_network(network: &Json) -> R<Option<(Rect, Json)>> {
    let Some(Json::Arr(vertices)) = network.get("vertices") else {
        return Ok(None);
    };
    if vertices.is_empty() {
        return Ok(None);
    }
    let bounds = core_vector::compute_accurate_bounds(serde(network))?;
    let rect = Rect {
        x: bounds_of(&bounds, "x"),
        y: bounds_of(&bounds, "y"),
        width: bounds_of(&bounds, "width"),
        height: bounds_of(&bounds, "height"),
    };
    let moved: Vec<Json> = vertices
        .iter()
        .map(|vertex| {
            let mut vertex = vertex.clone();
            if let Json::Obj(fields) = &mut vertex {
                for (name, value) in fields.iter_mut() {
                    let name = String::from_utf16_lossy(name);
                    if let Json::Num(number) = value {
                        if name == "x" {
                            *number -= rect.x;
                        } else if name == "y" {
                            *number -= rect.y;
                        }
                    }
                }
            }
            vertex
        })
        .collect();
    let mut normalized = network.clone();
    if let Json::Obj(fields) = &mut normalized
        && let Some(index) = fields
            .iter()
            .position(|(name, _)| String::from_utf16_lossy(name) == "vertices")
    {
        fields[index].1 = Json::Arr(moved);
    }
    Ok(Some((rect, normalized)))
}

/// `createPlacedVector(graph, parentId, network, props)`: the layer, or None for an empty network.
fn create_placed_vector(
    g: &mut Graph,
    parent: &JsString,
    network: &Json,
    props: Vec<(&str, JsValue)>,
) -> R<Option<JsString>> {
    let Some((rect, normalized)) = normalize_network(network)? else {
        return Ok(None);
    };
    let mut entries = vec![
        ("x", JsValue::Number(rect.x)),
        ("y", JsValue::Number(rect.y)),
        ("width", JsValue::Number(rect.width)),
        ("height", JsValue::Number(rect.height)),
        ("vectorNetwork", crate::e10::json_to_js(&normalized)),
    ];
    entries.extend(props);
    let id = g.create_node("VECTOR", parent, &patch(entries)?)?;
    Ok(Some(id))
}

/// `isSVGPathShown(path)`: every element of the path is visible.
fn path_shown(path: &Json) -> bool {
    match path.get("elements") {
        Some(Json::Arr(items)) => items
            .iter()
            .all(|element| !matches!(element.get("visible"), Some(Json::Bool(false)))),
        _ => true,
    }
}

/// `vectorizedPathPaints(path)`.
fn path_paints(path: &Json) -> Vec<(&'static str, JsValue)> {
    let list = |name: &str| match path.get(name) {
        Some(Json::Arr(items)) => items.clone(),
        _ => Vec::new(),
    };
    let fills = list("fills");
    let strokes = list("strokes");
    let mut paints = vec![
        ("fillGeometry", JsValue::Array(Vec::new())),
        (
            "fills",
            JsValue::Array(fills.iter().map(crate::e10::json_to_js).collect()),
        ),
        (
            "strokes",
            JsValue::Array(strokes.iter().map(crate::e10::json_to_js).collect()),
        ),
    ];
    if let Some(stroke) = strokes.first() {
        let text_of = |key: &str| match stroke.get(key) {
            Some(Json::Str(units)) => Some(String::from_utf16_lossy(units)),
            _ => None,
        };
        let cap = text_of("cap").unwrap_or_else(|| "NONE".to_owned());
        let join = text_of("join").unwrap_or_else(|| "MITER".to_owned());
        paints.push(("strokeCap", JsValue::String(cap.encode_utf16().collect())));
        paints.push(("strokeJoin", JsValue::String(join.encode_utf16().collect())));
    }
    paints
}

/// `createVectorFrameChildren(graph, frameId, vectorized, placement)`.
/// `offsetVectorNetwork(network, offsetX, offsetY)`: the frame's placement carried into the paths.
fn offset_network(network: &Json, offset_x: f64, offset_y: f64) -> Json {
    if offset_x == 0.0 && offset_y == 0.0 {
        return network.clone();
    }
    let mut shifted = network.clone();
    if let Json::Obj(fields) = &mut shifted
        && let Some(index) = fields
            .iter()
            .position(|(name, _)| String::from_utf16_lossy(name) == "vertices")
        && let Json::Arr(vertices) = &mut fields[index].1
    {
        for vertex in vertices.iter_mut() {
            if let Json::Obj(entries) = vertex {
                for (name, value) in entries.iter_mut() {
                    let name = String::from_utf16_lossy(name);
                    if let Json::Num(number) = value {
                        if name == "x" {
                            *number -= offset_x;
                        } else if name == "y" {
                            *number -= offset_y;
                        }
                    }
                }
            }
        }
    }
    shifted
}

fn create_vector_frame_children(
    g: &mut Graph,
    frame: &JsString,
    v: &Vectorized,
    offset: (f64, f64),
) -> R<()> {
    let mut index = 0;
    for path in v.paths.iter().filter(|path| path_shown(path)) {
        let Some(network) = field_of(Some(path), "vectorNetwork") else {
            continue;
        };
        let network = offset_network(network, offset.0, offset.1);
        let mut props = vec![(
            "name",
            JsValue::String(format!("path {}", index + 1).encode_utf16().collect()),
        )];
        props.extend(path_paints(path));
        create_placed_vector(g, frame, &network, props)?;
        index += 1;
    }
    Ok(())
}

// ---------------------------------------------------------------- placement

/// `getAxisAlignedBoundsInParent([node], parentId)`.
fn bounds_in_parent(g: &Graph, node: &SceneNode, parent: &JsString) -> Rect {
    let bounds = g.axis_aligned_bounds_in_parent(&[node], parent);
    Rect {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width,
        height: bounds.height,
    }
}

/// `childBoxes(graph, parentId)`.
fn child_boxes(g: &Graph, parent: &JsString) -> Vec<Rect> {
    let Some(parent_node) = g.node(parent) else {
        return Vec::new();
    };
    let mut boxes = Vec::new();
    for child in child_ids(parent_node) {
        if let Some(node) = g.node(child) {
            boxes.push(bounds_in_parent(g, node, parent));
        }
    }
    boxes
}

/// `clearToTheRight(rect, obstacles, gap)`.
fn clear_to_the_right(rect: Rect, obstacles: &[Rect], gap: f64) -> Rect {
    let mut placed = rect;
    for _ in 0..=obstacles.len() {
        let blocking: Vec<&Rect> = obstacles
            .iter()
            .filter(|obstacle| placed.overlaps(obstacle, gap))
            .collect();
        if blocking.is_empty() {
            return placed;
        }
        let right = blocking
            .iter()
            .map(|obstacle| obstacle.x + obstacle.width)
            .fold(f64::NEG_INFINITY, f64::max);
        placed = Rect {
            x: right + gap,
            ..placed
        };
    }
    placed
}

/// `isComponentContent(node)`: layers a new free-standing layer would join and change.
fn is_component_content(node: &SceneNode) -> bool {
    matches!(kind(node), "INSTANCE" | "COMPONENT" | "COMPONENT_SET")
}

/// `takesFreeLayer(graph, parent)`.
fn takes_free_layer(g: &Graph, parent: &SceneNode) -> R<bool> {
    if kind(parent) == "CANVAS" {
        return Ok(true);
    }
    if matches!(kind(parent), "GROUP" | "BOOLEAN_OPERATION") {
        return Ok(false);
    }
    let layout = match parent.layout_mode.value() {
        Some(mode) => mode.as_str().to_owned(),
        None => "NONE".to_owned(),
    };
    if layout != "NONE" || matches!(parent.clips_content.value(), Some(true)) {
        return Ok(false);
    }
    let Some(id) = parent.id.value() else {
        return Ok(false);
    };
    Ok(
        g.closest(id, &mut |_, node| Ok(is_component_content(node)))?
            .is_none(),
    )
}

/// `frameIndex(graph, parent, anchor)`.
fn frame_index(g: &Graph, parent: &SceneNode, anchor: &SceneNode) -> f64 {
    let children = child_ids(parent);
    let Some(anchor_id) = anchor.id.value() else {
        return children.len() as f64;
    };
    let Some(anchor_index) = children.iter().position(|id| id == anchor_id) else {
        return children.len() as f64;
    };
    let lowest_mask = children.iter().take(anchor_index + 1).position(|id| {
        g.node(id)
            .is_some_and(|node| matches!(node.is_mask.value(), Some(true)))
    });
    match lowest_mask {
        Some(index) => index as f64,
        None => (anchor_index + 1) as f64,
    }
}

/// The parent the frame goes in, and the layer in it (the image or one holding it) beside which.
fn find_frame_host(g: &Graph, node: &SceneNode) -> R<Option<(SceneNode, SceneNode)>> {
    let mut anchor = node.clone();
    for _ in 0..g.nodes().count() {
        let Some(parent_id) = anchor.parent_id.value().cloned().flatten() else {
            return Ok(None);
        };
        let Some(parent) = g.node(&parent_id).cloned() else {
            return Ok(None);
        };
        let Some(anchor_id) = anchor.id.value() else {
            return Ok(None);
        };
        if !child_ids(&parent).iter().any(|child| child == anchor_id) {
            return Ok(None);
        }
        if takes_free_layer(g, &parent)? {
            return Ok(Some((parent, anchor)));
        }
        anchor = parent;
    }
    Ok(None)
}

/// The properties a frame or vector is created with, as patch entries.
type Props = Vec<(&'static str, JsValue)>;

/// Where the frame goes, and how its paths sit in it.
struct Spot {
    parent: JsString,
    index: f64,
    props: Props,
    offset: (f64, f64),
}

/// `siblingSpot(graph, node, parent, content)`: beside the image in its own parent.
fn sibling_spot(
    g: &Graph,
    node: &SceneNode,
    parent: &JsString,
    content: Rect,
) -> R<(Props, (f64, f64))> {
    let (placement, offset_x, offset_y) = resolve_placement(&node_json(node), content);
    if g.node(parent).is_none() {
        return Ok((Vec::new(), (offset_x, offset_y)));
    }
    let box_ = bounds_in_parent(g, node, parent);
    let beside = clear_to_the_right(
        Rect {
            x: box_.x + box_.width + VECTORIZE_RESULT_GAP,
            ..box_
        },
        &child_boxes(g, parent),
        VECTORIZE_RESULT_GAP,
    );
    let shift_x = beside.x - box_.x;
    let shift_y = beside.y - box_.y;
    let mut props = sibling_props(node);
    props.push(("x", JsValue::Number(placement.x + shift_x)));
    props.push(("y", JsValue::Number(placement.y + shift_y)));
    props.push(("width", JsValue::Number(placement.width)));
    props.push(("height", JsValue::Number(placement.height)));
    Ok((props, (offset_x, offset_y)))
}

/// `besideHolderSpot(graph, node, {parent, anchor}, content)`: upright beside the holder.
fn beside_holder_spot(
    g: &Graph,
    node: &SceneNode,
    parent: &JsString,
    anchor: &SceneNode,
    content: Rect,
) -> (Props, (f64, f64)) {
    let node_plain = node_json(node);
    let wide = Rect {
        x: 0.0,
        y: 0.0,
        width: num_of(&node_plain, "width"),
        height: num_of(&node_plain, "height"),
    };
    let (placement, offset_x, offset_y) = resolve_placement(
        &Json::Obj(vec![
            ("x".encode_utf16().collect(), Json::Num(0.0)),
            ("y".encode_utf16().collect(), Json::Num(0.0)),
            ("width".encode_utf16().collect(), Json::Num(wide.width)),
            ("height".encode_utf16().collect(), Json::Num(wide.height)),
            ("rotation".encode_utf16().collect(), Json::Num(0.0)),
        ]),
        content,
    );
    let box_ = bounds_in_parent(g, node, parent);
    let holder = bounds_in_parent(g, anchor, parent);
    let beside = clear_to_the_right(
        Rect {
            x: holder.x + holder.width + VECTORIZE_RESULT_GAP,
            y: box_.y,
            width: wide.width,
            height: wide.height,
        },
        &child_boxes(g, parent),
        VECTORIZE_RESULT_GAP,
    );
    (
        vec![
            ("x", JsValue::Number(beside.x + offset_x)),
            ("y", JsValue::Number(beside.y + offset_y)),
            ("width", JsValue::Number(placement.width)),
            ("height", JsValue::Number(placement.height)),
        ],
        (offset_x, offset_y),
    )
}

fn frame_spot(g: &Graph, node: &SceneNode, content: Rect) -> R<Option<Spot>> {
    let Some((parent, anchor)) = find_frame_host(g, node)? else {
        return Ok(None);
    };
    let Some(parent_id) = parent.id.value().cloned() else {
        return Ok(None);
    };
    let (props, offset) = if anchor.id == node.id {
        sibling_spot(g, node, &parent_id, content)?
    } else {
        beside_holder_spot(g, node, &parent_id, &anchor, content)
    };
    Ok(Some(Spot {
        index: frame_index(g, &parent, &anchor),
        parent: parent_id,
        props,
        offset,
    }))
}

/// `createVectorFrameBeside(graph, nodeId, vectorized)`: the frame's id, or None when there is
/// nowhere to put it or no path to draw. It records no undo step.
pub fn create_vector_frame_beside(
    g: &mut Graph,
    node_id: &JsString,
    v: &Vectorized,
) -> R<Option<JsString>> {
    let Some(node) = g.node(node_id).cloned() else {
        return Ok(None);
    };
    let Some(spot) = frame_spot(g, &node, v.content)? else {
        return Ok(None);
    };
    let mut entries = appearance_props(&node);
    entries.extend(spot.props);
    entries.push(("fills", JsValue::Array(Vec::new())));
    let frame = g.create_node("FRAME", &spot.parent, &patch(entries)?)?;
    g.insert_child_at(&frame, &spot.parent, spot.index)?;
    create_vector_frame_children(g, &frame, v, spot.offset)?;
    if g.node(&frame)
        .is_none_or(|frame| child_ids(frame).is_empty())
    {
        g.delete_node(&frame)?;
        return Ok(None);
    }
    Ok(Some(frame))
}

/// `addVectorFrameBeside(nodeId, vectorized)` (`editor/vectorize.ts:10`): adds the frame, selects
/// it and records one undo step, returning the frame's id or null.
pub fn add_vector_frame_beside(
    editor: &mut Editor,
    g: &mut Graph,
    node_id: &JsString,
    v: &Vectorized,
) -> R<Option<JsString>> {
    let previous = editor.state.selected_ids.clone();
    let Some(frame) = create_vector_frame_beside(g, node_id, v)? else {
        return Ok(None);
    };
    let parent_value: Option<JsString> = g
        .node(&frame)
        .and_then(|node| node.parent_id.value().cloned().flatten());
    let Some(parent) = parent_value else {
        return Ok(None);
    };
    if g.node(&parent).is_none() {
        return Ok(None);
    }
    let index = g
        .node(&parent)
        .and_then(|parent| child_ids(parent).iter().position(|child| child == &frame))
        .map_or(0.0, |position| position as f64);
    let subtree = snapshot_subtree(g, &frame);
    let snapshot = subtree.0.get(&frame).cloned();
    editor.set_selected_ids(vec![frame.clone()]);
    let step = Rc::new(RefCell::new(VectorizeStep {
        frame: frame.clone(),
        parent,
        index,
        root: snapshot,
        subtree,
        previous,
    }));
    let forward = Program::Run(crate::Act::E5(Act::Vectorize(step.clone(), true)));
    let inverse = Program::Run(crate::Act::E5(Act::Vectorize(step, false)));
    editor.push_own_step(g, &key("Vectorize image"), forward, inverse);
    editor.request_render();
    Ok(Some(frame))
}

/// The captured data of `addVectorFrameBeside`'s undo step (`editor/vectorize.ts:19`).
#[derive(Debug)]
pub struct VectorizeStep {
    pub frame: JsString,
    pub parent: JsString,
    pub index: f64,
    pub root: Option<SceneNode>,
    pub subtree: Subtree,
    pub previous: Vec<JsString>,
}

impl VectorizeStep {
    /// The step's forward (`true`) or inverse (`false`) closures.
    pub fn apply(&self, editor: &mut Editor, g: &mut Graph, forward: bool) -> R<()> {
        if forward {
            if let (Some(root), None) = (&self.root, g.node(&self.frame)) {
                restore_subtree(g, root, &self.parent, &self.subtree)?;
                g.insert_child_at(&self.frame, &self.parent, self.index)?;
            }
            editor.set_selected_ids(vec![self.frame.clone()]);
        } else {
            if g.node(&self.frame).is_some() {
                g.delete_node(&self.frame)?;
            }
            editor.set_selected_ids(self.previous.clone());
        }
        editor.request_render();
        Ok(())
    }
}
