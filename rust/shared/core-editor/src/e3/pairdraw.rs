//! Pairdraw's own clipboard payload (`packages/core/src/clipboard/pairdraw.ts`): the
//! `<!--(pairdraw)…(/pairdraw)-->` HTML's deflate-or-raw bytes, its `pairdraw/v1` JSON schema,
//! `restoreNodeData` (legacy strokes and instance overrides, geometry blobs, text pictures,
//! images), and the paste `pasteFromHTML` gives it (`pastePairdrawNodes` over raw nodes with
//! `clipboardPlacement` read on the target graph).
//!
//! `parsePairdrawClipboard` never throws: every failure logs a warning and reads as no payload, so
//! the Figma parse is tried next. Only a node `createNode` would refuse reaches the driver as an
//! error; that text is the typed decoder's, not V8's.

use js_value::JsValue;
use scene_graph::matrix::{IDENTITY, Mat3, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::node_local_matrix;
use scene_graph::scene::fields::{self, FIELD_NAMES, PatchExt};
use scene_graph::types::{JsMap, JsString, Unknown};
use serde_json::{Map, Value, json};

use super::clipboard::{PasteOptions, Source, Tree};
use super::fig_paste::{decode_base64, valid_base64};
use crate::R;

/// `NODE_TYPES` (`pairdraw.ts:31`): every record type a clipboard node may name.
const NODE_TYPES: [&str; 21] = [
    "CANVAS",
    "FRAME",
    "RECTANGLE",
    "ROUNDED_RECTANGLE",
    "ELLIPSE",
    "TEXT",
    "LINE",
    "STAR",
    "POLYGON",
    "VECTOR",
    "BOOLEAN_OPERATION",
    "GROUP",
    "SECTION",
    "COMPONENT",
    "COMPONENT_SET",
    "INSTANCE",
    "CONNECTOR",
    "SHAPE_WITH_TEXT",
    "STICKY",
    "SLICE",
    "SCRIPT",
];

const FILL_TYPES: [&str; 11] = [
    "SOLID",
    "GRADIENT_LINEAR",
    "GRADIENT_RADIAL",
    "GRADIENT_ANGULAR",
    "GRADIENT_DIAMOND",
    "MESH",
    "IMAGE",
    "VIDEO",
    "PATTERN",
    "NOISE",
    "CUSTOM",
];

/// `/<!--\(pairdraw\)(.*?)\(\/pairdraw\)-->/s`, the first capture.
fn pairdraw_payload(html: &[u16]) -> Option<Vec<u16>> {
    let open: Vec<u16> = "<!--(pairdraw)".encode_utf16().collect();
    let close: Vec<u16> = "(/pairdraw)-->".encode_utf16().collect();
    let start = html
        .windows(open.len())
        .position(|window| window == open.as_slice())?;
    let body = start + open.len();
    let end = html
        .get(body..)?
        .windows(close.len())
        .position(|window| window == close.as_slice())?;
    Some(html[body..body + end].to_vec())
}

/// `clipboardBytes`: js-base64's validity first, then its byte decode.
fn clipboard_bytes(text: &[u16]) -> Option<Vec<u8>> {
    if !valid_base64(text) {
        return None;
    }
    decode_base64(text).ok()
}

fn marker_bytes(bytes: Vec<u8>) -> Value {
    json!({ "$bytes": bytes })
}

/// JS truthiness, for `if (instanceOverrides)`.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(_)) => true,
    }
}

fn finite_number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|number| number.is_finite())
}

/// `Object.values` order: the array-index keys ascending, then the other own keys in insertion
/// order.
fn js_values(object: &Map<String, Value>) -> Vec<Value> {
    fn index(key: &str) -> Option<u32> {
        if key.is_empty() || key.len() > 10 || !key.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if key != "0" && key.starts_with('0') {
            return None;
        }
        key.parse::<u32>().ok().filter(|number| *number < u32::MAX)
    }
    let mut indices: Vec<(u32, &Value)> = Vec::new();
    let mut rest: Vec<&Value> = Vec::new();
    for (key, value) in object {
        match index(key) {
            Some(number) => indices.push((number, value)),
            None => rest.push(value),
        }
    }
    indices.sort_by_key(|(number, _)| *number);
    indices
        .into_iter()
        .map(|(_, value)| value.clone())
        .chain(rest.into_iter().cloned())
        .collect()
}

fn bytes_of(values: &[Value]) -> Option<Vec<u8>> {
    values
        .iter()
        .map(|value| {
            let number = value.as_f64()?;
            (number.fract() == 0.0 && (0.0..=255.0).contains(&number)).then_some(number as u8)
        })
        .collect()
}

/// `colorSchema`: `{r, g, b, a}` finite numbers.
fn valid_color(value: &Value) -> bool {
    let Some(entries) = value.as_object() else {
        return false;
    };
    ["r", "g", "b", "a"].iter().all(|key| {
        entries
            .get(*key)
            .is_some_and(|v| finite_number(v).is_some())
    })
}

fn valid_vector(value: &Value) -> bool {
    let Some(entries) = value.as_object() else {
        return false;
    };
    ["x", "y"].iter().all(|key| {
        entries
            .get(*key)
            .is_some_and(|v| finite_number(v).is_some())
    })
}

fn valid_matrix(value: &Value) -> bool {
    let Some(entries) = value.as_object() else {
        return false;
    };
    ["m00", "m01", "m02", "m10", "m11", "m12"]
        .iter()
        .all(|key| {
            entries
                .get(*key)
                .is_some_and(|v| finite_number(v).is_some())
        })
}

fn valid_gradient_stop(value: &Value) -> bool {
    let Some(entries) = value.as_object() else {
        return false;
    };
    entries
        .get("position")
        .is_some_and(|v| finite_number(v).is_some())
        && entries.get("color").is_some_and(valid_color)
}

fn valid_mesh_point(value: &Value) -> bool {
    let Some(entries) = value.as_object() else {
        return false;
    };
    entries.get("position").is_some_and(valid_vector)
        && entries.get("color").is_some_and(valid_color)
}

/// `fillSchema` (`packages/scene-graph/src/paints/schema.ts:59`).
fn valid_fill(value: &Value) -> bool {
    let Some(entries) = value.as_object() else {
        return false;
    };
    let Some(kind) = entries.get("type").and_then(Value::as_str) else {
        return false;
    };
    if !FILL_TYPES.contains(&kind) {
        return false;
    }
    if !entries.get("color").is_some_and(valid_color)
        || !entries
            .get("opacity")
            .is_some_and(|v| finite_number(v).is_some())
        || !entries.get("visible").is_some_and(Value::is_boolean)
    {
        return false;
    }
    let optional = |key: &str| entries.get(key);
    if let Some(stops) = optional("gradientStops")
        && !matches!(stops, Value::Array(items) if items.iter().all(valid_gradient_stop))
    {
        return false;
    }
    if let Some(transform) = optional("gradientTransform")
        && !valid_matrix(transform)
    {
        return false;
    }
    for key in ["meshColumns", "meshRows"] {
        if let Some(number) = optional(key)
            && number.as_f64().is_none()
        {
            return false;
        }
    }
    if let Some(points) = optional("meshPoints")
        && !matches!(points, Value::Array(items) if items.iter().all(valid_mesh_point))
    {
        return false;
    }
    if let Some(transform) = optional("imageTransform")
        && !valid_matrix(transform)
    {
        return false;
    }
    for key in ["patternSpacing", "noiseSize"] {
        if let Some(vector) = optional(key)
            && !valid_vector(vector)
        {
            return false;
        }
    }
    true
}

fn valid_paints(value: &Value) -> bool {
    matches!(value, Value::Array(items) if items.iter().all(valid_fill))
}

fn valid_source_metadata(value: &Value) -> bool {
    let Some(entries) = value.as_object() else {
        return false;
    };
    let nullable_string =
        |key: &str| matches!(entries.get(key), Some(Value::Null) | Some(Value::String(_)));
    let format_ok = match entries.get("format") {
        Some(Value::Null) => true,
        Some(Value::String(text)) => text == "fig",
        _ => false,
    };
    format_ok
        && nullable_string("id")
        && nullable_string("orderKey")
        && matches!(entries.get("editedFields"), Some(Value::Array(items)) if items.iter().all(Value::is_string))
        && entries.get("fig").is_some_and(Value::is_object)
}

/// A `commandsBlob` record of bytes: `v.record(v.string(), byteSchema)`.
fn valid_commands_blob(value: &Value) -> bool {
    value.as_object().is_some_and(|entries| {
        entries
            .values()
            .all(|byte| bytes_of(std::slice::from_ref(byte)).is_some())
    })
}

fn valid_geometry_path(value: &Value) -> bool {
    let Some(entries) = value.as_object() else {
        return false;
    };
    matches!(
        entries.get("windingRule").and_then(Value::as_str),
        Some("NONZERO" | "EVENODD")
    ) && entries.get("commandsBlob").is_some_and(valid_commands_blob)
}

fn valid_geometry(value: &Value) -> bool {
    matches!(value, Value::Array(items) if items.iter().all(valid_geometry_path))
}

/// `serializedClipboardNodeSchema`: the node fields paste dereferences, validated.
fn valid_node(node: &Value) -> bool {
    let Some(entries) = node.as_object() else {
        return false;
    };
    let Some(id) = entries.get("id") else {
        return false;
    };
    if !id.is_string() {
        return false;
    }
    let Some(kind) = entries.get("type").and_then(Value::as_str) else {
        return false;
    };
    if !NODE_TYPES.contains(&kind) {
        return false;
    }
    for key in ["x", "y"] {
        if let Some(number) = entries.get(key)
            && finite_number(number).is_none()
        {
            return false;
        }
    }
    if let Some(overrides) = entries.get("overrides")
        && !overrides.is_object()
    {
        return false;
    }
    if let Some(picture) = entries.get("textPicture")
        && !(picture.is_null() || picture.is_string())
    {
        return false;
    }
    for key in ["fillGeometry", "strokeGeometry"] {
        if let Some(geometry) = entries.get(key)
            && !valid_geometry(geometry)
        {
            return false;
        }
    }
    match entries.get("children") {
        None => true,
        Some(Value::Array(children)) => children.iter().all(valid_node),
        Some(_) => false,
    }
}

/// `pairdrawClipboardSchema`'s top level, with `nodes` already checked.
fn valid_payload(value: &Value) -> Option<&Map<String, Value>> {
    let entries = value.as_object()?;
    if entries.get("format").and_then(Value::as_str) != Some("pairdraw/v1") {
        return None;
    }
    let Some(Value::Array(nodes)) = entries.get("nodes") else {
        return None;
    };
    if !nodes.iter().all(valid_node) {
        return None;
    }
    match entries.get("images") {
        None => {}
        Some(Value::Object(_)) => {}
        Some(_) => return None,
    }
    Some(entries)
}

fn js_value_of(value: &Value) -> JsValue {
    match value {
        Value::Null => JsValue::Null,
        Value::Bool(flag) => JsValue::Bool(*flag),
        Value::Number(number) => JsValue::Number(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => JsValue::String(text.encode_utf16().collect()),
        Value::Array(items) => JsValue::Array(items.iter().map(js_value_of).collect()),
        Value::Object(entries) => {
            let mut object = js_value::JsObject::new();
            for (key, value) in entries {
                object.insert(key.as_str(), js_value_of(value));
            }
            JsValue::Object(object)
        }
    }
}

fn unknown_marker(entries: &JsMap<JsString, Unknown>) -> Value {
    let pairs: Vec<Value> = entries
        .iter()
        .map(|(field, value)| {
            let text = js_value::to_marker_json(value);
            json!([
                field.spelled(),
                serde_json::from_str::<Value>(&text).unwrap_or(Value::Null)
            ])
        })
        .collect();
    json!({ "$map": pairs })
}

/// `deserializeOverrideValue`: `undefined` for `{defined: false}`, otherwise its `value`.
fn override_value(value: &Value) -> Option<Unknown> {
    let entries = value.as_object()?;
    let defined = entries.get("defined")?.as_bool()?;
    if defined {
        Some(js_value_of(entries.get("value")?))
    } else {
        Some(JsValue::Undefined)
    }
}

fn deserialize_entries(value: Option<&Value>) -> JsMap<JsString, Unknown> {
    let Some(Value::Array(entries)) = value else {
        return Vec::new();
    };
    let mut fields = Vec::new();
    for entry in entries {
        let Value::Array(pair) = entry else {
            continue;
        };
        let [field, raw] = pair.as_slice() else {
            continue;
        };
        let Some(field) = field.as_str() else {
            continue;
        };
        if let Some(decoded) = override_value(raw) {
            fields.push((JsString::from(field), decoded));
        }
    }
    fields
}

/// `deserializeInstanceOverrideState` (`instances/overrides.ts:178`).
fn deserialize_state(state: &Value) -> Value {
    let entries = state.as_object();
    let self_ = deserialize_entries(entries.and_then(|entries| entries.get("self")));
    let mut descendants: JsMap<JsString, JsMap<JsString, Unknown>> = Vec::new();
    if let Some(Value::Array(list)) = entries.and_then(|entries| entries.get("descendants")) {
        for entry in list {
            let Value::Array(pair) = entry else {
                continue;
            };
            let [id, fields] = pair.as_slice() else {
                continue;
            };
            let Some(id) = id.as_str() else {
                continue;
            };
            descendants.push((JsString::from(id), deserialize_entries(Some(fields))));
        }
    }
    let descendants: Vec<Value> = descendants
        .iter()
        .map(|(id, fields)| json!([id.spelled(), unknown_marker(fields)]))
        .collect();
    json!({ "self": unknown_marker(&self_), "descendants": { "$map": descendants } })
}

/// `legacyInstanceOverrides`: `target:field` keys, and a bare key as the instance's own field.
fn legacy_state(instance: &str, overrides: Option<&Value>) -> Value {
    let instance = JsString::from(instance);
    let mut self_: JsMap<JsString, Unknown> = Vec::new();
    let mut descendants: JsMap<JsString, JsMap<JsString, Unknown>> = Vec::new();
    if let Some(Value::Object(entries)) = overrides {
        for (key, value) in entries {
            let units: Vec<u16> = key.encode_utf16().collect();
            let separator = units.iter().rposition(|unit| *unit == u16::from(b':'));
            let target = match separator {
                None => (instance.spelled(), key.clone()),
                Some(at) => (
                    String::from_utf16_lossy(&units[..at]),
                    String::from_utf16_lossy(&units[at + 1..]),
                ),
            };
            let field = JsString::from(target.1.as_str());
            let value = js_value_of(value);
            if target.0 == instance.spelled() {
                self_.push((field, value));
            } else {
                let id = JsString::from(target.0.as_str());
                match descendants.iter_mut().find(|(key, _)| *key == id) {
                    Some((_, fields)) => fields.push((field, value)),
                    None => descendants.push((id, vec![(field, value)])),
                }
            }
        }
    }
    let descendants: Vec<Value> = descendants
        .iter()
        .map(|(id, fields)| json!([id.spelled(), unknown_marker(fields)]))
        .collect();
    json!({ "self": unknown_marker(&self_), "descendants": { "$map": descendants } })
}

/// `withStrokeTypes`: a stroke written before paint types existed is solid.
fn with_stroke_types(fields: &mut Map<String, Value>) {
    let Some(Value::Array(strokes)) = fields.get_mut("strokes") else {
        return;
    };
    for stroke in strokes {
        if let Value::Object(entries) = stroke
            && !entries.contains_key("type")
        {
            entries.insert("type".to_owned(), json!("SOLID"));
        }
    }
}

/// `malformedFields`: the checked fields `v.is` refuses are dropped, the rest of the layer kept.
fn drop_malformed(fields: &mut Map<String, Value>) {
    for key in ["fills", "strokes"] {
        if let Some(value) = fields.get(key)
            && !valid_paints(value)
        {
            fields.remove(key);
        }
    }
    if let Some(effects) = fields.get("effects")
        && !effects.is_array()
    {
        fields.remove("effects");
    }
    if let Some(source) = fields.get("source")
        && !valid_source_metadata(source)
    {
        fields.remove("source");
    }
}

/// `restoreGeometry`: `commandsBlob` back to bytes, `fills` kept only when they validate.
fn restore_geometry(paths: Option<&Value>) -> Value {
    let Some(Value::Array(items)) = paths else {
        return json!([]);
    };
    Value::Array(
        items
            .iter()
            .map(|path| {
                let mut out = path.as_object().cloned().unwrap_or_default();
                out.remove("fills");
                if let Some(fills) = path.get("fills")
                    && valid_paints(fills)
                {
                    out.insert("fills".to_owned(), fills.clone());
                }
                let bytes = path
                    .get("commandsBlob")
                    .and_then(Value::as_object)
                    .map(js_values)
                    .and_then(|values| bytes_of(&values))
                    .unwrap_or_default();
                out.insert("commandsBlob".to_owned(), marker_bytes(bytes));
                Value::Object(out)
            })
            .collect(),
    )
}

/// Marks the member at `path` (`strokes[0].align`) undefined, the way a canonical node spells a
/// member the app kept as `undefined`. False when the path does not lead into the value.
fn fill_undefined(value: &mut Value, path: &str) -> bool {
    let segments: Vec<String> = path
        .split('.')
        .flat_map(|part| {
            let mut out = Vec::new();
            let (name, mut rest) = match part.find('[') {
                None => (part, ""),
                Some(at) => (&part[..at], &part[at..]),
            };
            out.push(name.to_owned());
            while let Some(inner) = rest.strip_prefix('[') {
                let Some(end) = inner.find(']') else {
                    break;
                };
                out.push(inner[..end].to_owned());
                rest = &inner[end + 1..];
            }
            out
        })
        .filter(|segment| !segment.is_empty())
        .collect();
    let Some((last, parents)) = segments.split_last() else {
        return false;
    };
    let mut current = value;
    for segment in parents {
        current = match segment.parse::<usize>() {
            Ok(index) => match current {
                Value::Array(items) => match items.get_mut(index) {
                    Some(item) => item,
                    None => return false,
                },
                _ => return false,
            },
            Err(_) => match current {
                Value::Object(entries) => match entries.get_mut(segment.as_str()) {
                    Some(item) => item,
                    None => return false,
                },
                _ => return false,
            },
        };
    }
    if let Ok(index) = last.parse::<usize>() {
        matches!(current, Value::Array(items) if items.get(index).is_some())
    } else if let Value::Object(entries) = current {
        entries
            .insert(last.clone(), json!({"$undefined": true}))
            .is_none()
    } else {
        false
    }
}

/// `restoreNodeData`: one serialized node with the fields the graph reads, its children restored.
/// The node is made in a scratch graph so `createNode`'s defaults apply exactly as in TS. With
/// `sparse`, only the members the payload carries stay present (TS's sparse restored object,
/// which a properties paste reads before any graph fills defaults).
fn restore_node(scratch: &mut Graph, page: &JsString, node: &Value, sparse: bool) -> Option<Tree> {
    let entries = node.as_object()?;
    let id = entries.get("id")?.as_str()?;
    let kind = entries.get("type")?.as_str()?;
    let mut fields = entries.clone();
    fields.remove("children");
    fields.remove("instanceOverrides");
    fields.remove("overrides");
    fields.remove("textPicture");
    with_stroke_types(&mut fields);
    drop_malformed(&mut fields);
    let mut present: std::collections::HashSet<String> = fields.keys().cloned().collect();
    if entries.contains_key("x") {
        present.insert("x".to_owned());
    }
    if entries.contains_key("y") {
        present.insert("y".to_owned());
    }
    let x = entries.get("x").and_then(finite_number).unwrap_or(0.0);
    let y = entries.get("y").and_then(finite_number).unwrap_or(0.0);
    fields.insert("x".to_owned(), json!(x));
    fields.insert("y".to_owned(), json!(y));
    fields.insert("id".to_owned(), json!(id));
    fields.insert("type".to_owned(), json!(kind));
    let state = if truthy(entries.get("instanceOverrides")) {
        deserialize_state(entries.get("instanceOverrides")?)
    } else {
        legacy_state(id, entries.get("overrides"))
    };
    fields.insert("instanceOverrides".to_owned(), state);
    fields.insert(
        "fillGeometry".to_owned(),
        restore_geometry(entries.get("fillGeometry")),
    );
    fields.insert(
        "strokeGeometry".to_owned(),
        restore_geometry(entries.get("strokeGeometry")),
    );
    match entries.get("textPicture") {
        Some(Value::String(picture)) => {
            let bytes = clipboard_bytes(&picture.encode_utf16().collect::<Vec<_>>())?;
            fields.insert("textPicture".to_owned(), marker_bytes(bytes));
        }
        Some(Value::Null) => {
            fields.insert("textPicture".to_owned(), Value::Null);
        }
        // The app sets the member whatever the node is; absent here it was `undefined`.
        _ => {
            fields.insert("textPicture".to_owned(), json!({ "$undefined": true }));
        }
    }
    // A node the app spread keeps only the members it had; the typed decoder wants every
    // member of a canonical node. Each `missing` it reports is a member that was undefined, so
    // it is filled with the `$undefined` marker a canonical node carries for one.
    let mut value = Value::Object(fields);
    let mut props = loop {
        match scene_graph::types::decode_node_patch(&serde_json::to_string(&value).ok()?) {
            Ok(props) => break props,
            Err(error) => {
                let path = error
                    .strip_prefix("InvalidField: ")
                    .and_then(|rest| rest.strip_suffix(": missing"))?;
                if !fill_undefined(&mut value, path) {
                    return None;
                }
            }
        }
    };
    props.drop_key("id");
    props.drop_key("parentId");
    props.drop_key("childIds");
    let made = scratch.create_node(kind, page, &props).ok()?;
    let children: Vec<Tree> = match entries.get("children") {
        None => Vec::new(),
        Some(Value::Array(children)) => children
            .iter()
            .map(|child| restore_node(scratch, &made, child, sparse))
            .collect::<Option<Vec<_>>>()?,
        Some(_) => return None,
    };
    let mut restored = scratch.node(&made).cloned()?;
    restored.id = scene_graph::types::Field::Value(JsString::from(id));
    // The paste hands over the source node's `pluginData` whatever it is; absent in the payload
    // it was `undefined`, which the created node must carry rather than a default list.
    if !entries.contains_key("pluginData") {
        restored.plugin_data = scene_graph::types::Field::Undefined;
    }
    if sparse {
        for name in [
            "id",
            "type",
            "instanceOverrides",
            "fillGeometry",
            "strokeGeometry",
            "textPicture",
        ] {
            present.insert(name.to_owned());
        }
        for name in FIELD_NAMES {
            if !present.contains(*name) {
                fields::remove(&mut restored, name);
            }
        }
    }
    Some(Tree::new(restored, children))
}

thread_local! {
    /// An unknown node key a pasted clipboard record carried: TS keeps it on the node and throws
    /// when its output encodes the graph, so the driver throws after the script (ADR-029).
    static CANONICAL_UNKNOWN_KEY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the script pasted a record the canonical node check refuses; clears the flag.
pub(crate) fn take_canonical_unknown_key() -> bool {
    CANONICAL_UNKNOWN_KEY.with(std::cell::Cell::take)
}

/// Clears the flag before a script runs.
pub(crate) fn reset_canonical_unknown_key() {
    CANONICAL_UNKNOWN_KEY.with(|flag| flag.set(false));
}

/// `children` and `overrides` are the clipboard record's own nested/legacy keys
/// (`restoreNodeData` removes them); every other key must name a node field.
fn check_pairdraw_node_keys(node: &Value) {
    let Some(entries) = node.as_object() else {
        return;
    };
    for key in entries.keys() {
        if key != "children" && key != "overrides" && !FIELD_NAMES.contains(&key.as_str()) {
            CANONICAL_UNKNOWN_KEY.with(|flag| flag.set(true));
            return;
        }
    }
    if let Some(Value::Array(children)) = entries.get("children") {
        for child in children {
            check_pairdraw_node_keys(child);
        }
    }
}

/// The node keys TS's canonical check refuses in a Pairdraw clipboard payload. The typed Rust
/// graph drops an unknown key, while TS keeps it on the created node and throws when its output
/// encodes the graph; the E3 driver records the flag and throws after the script.
pub(crate) fn check_pairdraw_payload_keys(html: &[u16]) {
    let Some(raw) = pairdraw_payload(html) else {
        return;
    };
    let Some(bytes) = clipboard_bytes(&raw) else {
        return;
    };
    let bytes = fig_kiwi::container::inflate_chunk(&bytes, &fig_kiwi::container::FIG_DATA_LIMITS)
        .unwrap_or(bytes);
    let text = String::from_utf8_lossy(&bytes);
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return;
    };
    let Some(entries) = valid_payload(&value) else {
        return;
    };
    let Some(Value::Array(nodes)) = entries.get("nodes") else {
        return;
    };
    for node in nodes {
        check_pairdraw_node_keys(node);
    }
}

/// `sourceFromHTML`'s Pairdraw half:
/// - `None`: no valid Pairdraw payload, so the Figma parse is tried;
/// - `Some(None)`: a valid payload with not exactly one root (TS returns `null` without
///   trying Figma);
/// - `Some(Some((node, images)))`: the one copied layer and its image bytes.
#[expect(
    clippy::type_complexity,
    reason = "the parse result and its copied layer and image bytes"
)]
pub(super) fn source_from_pairdraw_html(
    html: &[u16],
) -> Option<Option<(scene_graph::types::SceneNode, Vec<(JsString, Vec<u8>)>)>> {
    let (trees, images) = parse_pairdraw_clipboard(html, true)?;
    if trees.len() != 1 {
        return Some(None);
    }
    Some(Some((trees[0].node.clone(), images)))
}

/// The payload's nodes and images, or `None` for anything `parsePairdrawClipboard` refuses.
#[expect(
    clippy::type_complexity,
    reason = "the payload's two parts, as the parse returns them"
)]
fn parse_pairdraw_clipboard(
    html: &[u16],
    sparse: bool,
) -> Option<(Vec<Tree>, Vec<(JsString, Vec<u8>)>)> {
    let raw = pairdraw_payload(html)?;
    let mut next = 0u64;
    let ids: scene_graph::scene::IdGen =
        std::rc::Rc::new(std::cell::RefCell::new(move |_: &Graph| {
            next += 1;
            format!("pairdraw-scratch:{next}")
        }));
    let mut scratch = Graph::new(ids).ok()?;
    let page = scratch.get_pages(false).into_iter().next()?;
    let bytes = clipboard_bytes(&raw)?;
    let bytes = fig_kiwi::container::inflate_chunk(&bytes, &fig_kiwi::container::FIG_DATA_LIMITS)
        .unwrap_or(bytes);
    let text = String::from_utf8_lossy(&bytes);
    let value: Value = serde_json::from_str(&text).ok()?;
    let entries = valid_payload(&value)?;
    let Value::Array(nodes) = entries.get("nodes")? else {
        return None;
    };
    let trees = nodes
        .iter()
        .map(|node| restore_node(&mut scratch, &page, node, sparse))
        .collect::<Option<Vec<_>>>()?;
    let mut images = Vec::new();
    if let Some(Value::Object(pictures)) = entries.get("images") {
        for (hash, picture) in pictures {
            let Some(picture) = picture.as_str() else {
                continue;
            };
            let bytes = clipboard_bytes(&picture.encode_utf16().collect::<Vec<_>>())?;
            images.push((JsString::from(hash.as_str()), bytes));
        }
    }
    Some((trees, images))
}

/// `clipboardPlacement(graph, roots)` (`placement.ts:141`) read on the target graph: the frame
/// each root was copied out of, when this document has it, and the canvas transform it had.
fn clipboard_placement(g: &Graph, roots: &[Tree]) -> (Vec<Mat3>, Vec<Option<Source>>) {
    let root_id = g.root_id();
    let mut transforms = Vec::with_capacity(roots.len());
    let mut sources = Vec::with_capacity(roots.len());
    for tree in roots {
        let node = tree.node();
        let parent = node
            .parent_id
            .value()
            .cloned()
            .flatten()
            .and_then(|id| g.node(&id));
        let parent_world = match parent {
            None => IDENTITY,
            Some(parent) if parent.id.value() == Some(root_id) => IDENTITY,
            Some(parent) => g.world_matrix_of(parent),
        };
        transforms.push(multiply(&parent_world, &node_local_matrix(node)));
        sources.push(parent.and_then(|parent| {
            let kind = crate::kind(parent);
            let id = parent.id.value().cloned().unwrap_or_default();
            (kind != "CANVAS" && id != *root_id).then(|| (id, g.axis_aligned_world_bounds(parent)))
        }));
    }
    (transforms, sources)
}

impl crate::Editor {
    /// `pasteFromHTML`'s Pairdraw half: one undoable paste of the payload's layers. `None` when
    /// the HTML carries no Pairdraw payload, so the Figma parse is tried.
    pub fn paste_pairdraw_html(
        &mut self,
        g: &mut Graph,
        html: &[u16],
        cursor: Option<(f64, f64)>,
        options: PasteOptions,
    ) -> R<Option<Vec<JsString>>> {
        let Some((trees, images)) = parse_pairdraw_clipboard(html, false) else {
            return Ok(None);
        };
        let (transforms, sources) = clipboard_placement(g, &trees);
        let created = self.run_batch(g, &JsString::from("Paste"), |editor, g| {
            editor.paste_raw_clipboard(g, &trees, &images, &transforms, &sources, cursor, options)
        })?;
        Ok(Some(created))
    }
}
