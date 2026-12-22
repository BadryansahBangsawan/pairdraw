//! `library/serialization.ts` at the value level: the tagged JSON a catalog stores and the
//! portable revision shape `serializeLibraryRevision` returns.

use js_value::{JsObject, JsValue, ops, units};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{enc_collection, enc_variable};
use scene_graph::types::{JsString, encode_node};

pub const MAP_TAG: &str = "pairdraw/map";
pub const OBJECT_TAG: &str = "pairdraw/object";

pub fn own(value: &JsValue, key: &str) -> Option<JsValue> {
    match value {
        JsValue::Object(object) => object.get(key).cloned(),
        _ => None,
    }
}

/// `Object.entries(value)` of an object that is not an array.
pub fn own_entries(value: &JsValue) -> Vec<(Vec<u16>, JsValue)> {
    match value {
        JsValue::Object(object) => object
            .iter()
            .map(|(k, v)| (k.to_vec(), v.clone()))
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .enumerate()
            .map(|(i, b)| (units(&i.to_string()), JsValue::Number(f64::from(*b))))
            .collect(),
        _ => Vec::new(),
    }
}

pub fn is_object(value: &JsValue) -> bool {
    !matches!(
        value,
        JsValue::Undefined
            | JsValue::Null
            | JsValue::Bool(_)
            | JsValue::Number(_)
            | JsValue::String(_)
            | JsValue::BigInt(_)
    )
}

/// js-base64's `fromUint8Array`: standard base64 with padding.
pub fn base64_text(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map_or(0, u32::from);
        let b2 = chunk.get(2).copied().map_or(0, u32::from);
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(n >> 6) as usize & 63] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[n as usize & 63] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// js-base64's `isValid`.
pub fn is_valid_base64(src: &[u16]) -> bool {
    let stripped: Vec<u16> = src
        .iter()
        .copied()
        .filter(|u| !char::from_u32(u32::from(*u)).is_some_and(ops::is_js_space))
        .collect();
    let trailing = stripped
        .iter()
        .rev()
        .take(2)
        .take_while(|u| **u == u16::from(b'='))
        .count();
    let s = &stripped[..stripped.len() - trailing];
    let alnum = |u: u16| u8::try_from(u).is_ok_and(|b| b.is_ascii_alphanumeric());
    s.iter()
        .all(|&u| alnum(u) || u == u16::from(b'+') || u == u16::from(b'/'))
        || s.iter()
            .all(|&u| alnum(u) || u == u16::from(b'-') || u == u16::from(b'_'))
}

/// js-base64's `toUint8Array`: URL-safe letters mapped, other letters dropped, loose last chunk.
pub fn base64_bytes(src: &[u16]) -> Result<Vec<u8>, String> {
    let digit = |u: u16| -> Option<u32> {
        let b = u8::try_from(u).ok()?;
        Some(u32::from(match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        }))
    };
    let digits: Vec<u32> = src.iter().filter_map(|u| digit(*u)).collect();
    if digits.len() % 4 == 1 {
        return Err("SyntaxError: The base64 input terminates with a single character, excluding padding (=).".into());
    }
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, d)| acc | (d << (18 - 6 * i)));
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    Ok(out)
}

fn map_values(value: &JsValue) -> Result<JsValue, String> {
    let mut out = JsObject::new();
    for (key, entry) in own_entries(value) {
        let decoded = decode_stored_value(&entry)?;
        if key != units("__proto__") {
            out.insert(key.as_slice(), decoded);
        }
    }
    Ok(JsValue::Object(out))
}

/// `decodeStoredLibraryValue(value)`.
pub fn decode_stored_value(value: &JsValue) -> Result<JsValue, String> {
    if let JsValue::Array(items) = value {
        return Ok(JsValue::Array(
            items
                .iter()
                .map(decode_stored_value)
                .collect::<Result<_, _>>()?,
        ));
    }
    if !is_object(value) {
        return Ok(value.clone());
    }
    if let Some(tag) = own(value, "$pairdrawType") {
        if let Some(inner) = own(value, "value")
            && tag == JsValue::string(OBJECT_TAG)
            && is_object(&inner)
            && !matches!(inner, JsValue::Array(_))
        {
            return map_values(&inner);
        }
        if tag == JsValue::string(MAP_TAG)
            && let Some(JsValue::Array(entries)) = own(value, "entries")
        {
            let mut map: Vec<(JsValue, JsValue)> = Vec::new();
            for entry in &entries {
                let JsValue::Array(pair) = entry else {
                    continue;
                };
                let [k, v] = pair.as_slice() else { continue };
                let mut key = decode_stored_value(k)?;
                if let JsValue::Number(n) = &mut key {
                    *n += 0.0;
                }
                let item = decode_stored_value(v)?;
                match map.iter_mut().find(|(e, _)| ops::same_value_zero(e, &key)) {
                    Some(slot) => slot.1 = item,
                    None => map.push((key, item)),
                }
            }
            return Ok(JsValue::Map(map));
        }
    }
    if let Some(JsValue::String(text)) = own(value, "$bytes")
        && is_valid_base64(&text)
    {
        return Ok(JsValue::Bytes(base64_bytes(&text)?));
    }
    map_values(value)
}

/// `encodeStoredValue(value)`.
pub fn encode_stored_value(value: &JsValue) -> Result<JsValue, String> {
    match value {
        JsValue::Map(entries) => {
            let entries = entries
                .iter()
                .map(|(key, item)| {
                    Ok(JsValue::Array(vec![
                        encode_stored_value(key)?,
                        encode_stored_value(item)?,
                    ]))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(JsValue::Object(JsObject::from_iter([
                ("$pairdrawType", JsValue::string(MAP_TAG)),
                ("entries", JsValue::Array(entries)),
            ])))
        }
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => Ok(JsValue::Object(JsObject::from_iter(
            [("$bytes", JsValue::string(&base64_text(bytes)))],
        ))),
        JsValue::Array(items) => Ok(JsValue::Array(
            items
                .iter()
                .map(encode_stored_value)
                .collect::<Result<_, _>>()?,
        )),
        other if is_object(other) => {
            let mut encoded = JsObject::new();
            for (key, entry) in own_entries(other) {
                encoded.insert(&key, encode_stored_value(&entry)?);
            }
            if matches!(other, JsValue::Object(object) if object.get("$pairdrawType").is_some() || object.get("$bytes").is_some())
            {
                return Ok(JsValue::Object(JsObject::from_iter([
                    ("$pairdrawType", JsValue::string(OBJECT_TAG)),
                    ("value", JsValue::Object(encoded)),
                ])));
            }
            Ok(JsValue::Object(encoded))
        }
        other => Ok(other.clone()),
    }
}

/// `new Uint8Array(value)` for the byte values a revision's images hold.
fn to_uint8(value: &JsValue) -> Vec<u8> {
    match value {
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes.clone(),
        JsValue::Array(items) => items.iter().map(to_uint8_number).collect(),
        JsValue::Number(n) if n.is_finite() && *n > 0.0 => {
            vec![0; (*n as usize).min(1 << 20)]
        }
        JsValue::String(units) => vec![0; units.len()],
        _ => Vec::new(),
    }
}

fn to_uint8_number(value: &JsValue) -> u8 {
    match value {
        JsValue::Number(n) if n.is_finite() => (n.trunc().rem_euclid(256.0)) as u8,
        JsValue::Bool(b) => u8::from(*b),
        JsValue::String(units) => units
            .first()
            .and_then(|u| char::from_u32(u32::from(*u)))
            .and_then(|c| c.to_digit(10))
            .unwrap_or(0) as u8,
        _ => 0,
    }
}

/// `serializeLibraryRevision(revision)` on a revision-shaped value: its manifest and the portable
/// graph fields, with maps as ordered entry lists so JSON keeps them.
pub fn serialize_revision(revision: &JsValue) -> Result<JsValue, String> {
    let graph = own(revision, "graph").ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'rootId')".to_owned()
    })?;
    let manifest = own(revision, "manifest").unwrap_or(JsValue::Undefined);
    let map_entries = |key: &str| -> Result<JsValue, String> {
        let message = || format!("TypeError: revision.graph.{key} is not iterable");
        match own(&graph, key) {
            Some(JsValue::Map(entries)) => Ok(JsValue::Array(
                entries
                    .iter()
                    .map(|(k, v)| JsValue::Array(vec![k.clone(), v.clone()]))
                    .collect(),
            )),
            Some(JsValue::String(units)) => Ok(JsValue::Array(
                units.iter().map(|u| JsValue::String(vec![*u])).collect(),
            )),
            _ => Err(message()),
        }
    };
    let nodes = map_entries("nodes")?;
    let images = map_entries("images")?;
    let variables = map_entries("variables")?;
    let collections = map_entries("variableCollections")?;
    let active = map_entries("activeMode")?;
    let graph_out = JsValue::Object(JsObject::from_iter([
        (
            "rootId",
            own(&graph, "rootId").unwrap_or(JsValue::Undefined),
        ),
        ("nodes", nodes),
        (
            "images",
            JsValue::Array(match images {
                JsValue::Array(items) => items
                    .into_iter()
                    .map(|item| match item {
                        JsValue::Array(mut pair) if pair.len() == 2 => {
                            pair[1] = JsValue::Bytes(to_uint8(&pair[1]));
                            JsValue::Array(pair)
                        }
                        other => other,
                    })
                    .collect(),
                _ => Vec::new(),
            }),
        ),
        ("variables", variables),
        ("variableCollections", collections),
        ("activeMode", active),
        (
            "documentColorSpace",
            own(&graph, "documentColorSpace").unwrap_or(JsValue::Undefined),
        ),
    ]));
    Ok(JsValue::Object(JsObject::from_iter([
        ("manifest", manifest),
        ("graph", graph_out),
    ])))
}

/// Key order of the objects `createDefaultNode` and its helpers build, so a stored revision reads
/// as the original's `structuredClone(node)` does: the canonical encoder sorts its keys.
const NODE_KEYS: [&str; 175] = [
    "id",
    "type",
    "name",
    "parentId",
    "childIds",
    "x",
    "y",
    "width",
    "height",
    "rotation",
    "source",
    "derivedLayout",
    "fills",
    "strokes",
    "effects",
    "layoutGrids",
    "guides",
    "fillStyleId",
    "strokeStyleId",
    "textStyleId",
    "effectStyleId",
    "gridStyleId",
    "sharedStyleType",
    "opacity",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "independentCorners",
    "cornerSmoothing",
    "visible",
    "locked",
    "clipsContent",
    "overflowDirection",
    "scrollBehavior",
    "text",
    "fontSize",
    "fontFamily",
    "fontWeight",
    "italic",
    "fontStyle",
    "textAlignHorizontal",
    "textDirection",
    "textLanguage",
    "leadingTrim",
    "lineHeight",
    "letterSpacing",
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisAlign",
    "counterAxisAlign",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "blendMode",
    "layoutPositioning",
    "layoutGrow",
    "layoutAlignSelf",
    "vectorNetwork",
    "handleMirroring",
    "fillGeometry",
    "strokeGeometry",
    "arcData",
    "textAlignVertical",
    "textAutoResize",
    "textCase",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textDecorationFills",
    "textDecorationSkipInk",
    "textUnderlineOffset",
    "maxLines",
    "textParagraphs",
    "listSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "hangingList",
    "styleRuns",
    "fontVariations",
    "opticalSizeFromFontSize",
    "fontFeatures",
    "horizontalConstraint",
    "verticalConstraint",
    "strokeCap",
    "strokeJoin",
    "dashPattern",
    "borderTopWeight",
    "borderRightWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "independentStrokeWeights",
    "strokeWeight",
    "strokeAlign",
    "strokeMiterLimit",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "targetAspectRatio",
    "connectorStart",
    "connectorEnd",
    "connectorLineType",
    "connectorStartCap",
    "connectorEndCap",
    "connectorControlPoints",
    "connectorCurveHandles",
    "connectorLabelPosition",
    "isMask",
    "maskType",
    "maskIsOutline",
    "gridTemplateColumns",
    "gridChildHorizontalAlign",
    "gridChildVerticalAlign",
    "gridTemplateRows",
    "gridColumnGap",
    "gridRowGap",
    "gridPosition",
    "counterAxisAlignContent",
    "itemReverseZIndex",
    "strokesIncludedInLayout",
    "expanded",
    "textTruncation",
    "autoRename",
    "pointCount",
    "starInnerRadius",
    "shapeWithTextType",
    "shapeUserHeight",
    "shapeTruncates",
    "componentId",
    "instanceOverrides",
    "componentPropertyDefinitions",
    "componentPropertyReferences",
    "componentPropertyAssignments",
    "componentPropertyValues",
    "componentKey",
    "sourceLibraryKey",
    "publishId",
    "overrideKey",
    "sharedSymbolVersion",
    "publishedVersion",
    "librarySource",
    "isPublishable",
    "isSymbolPublishable",
    "isExposedInstance",
    "symbolDescription",
    "symbolLinks",
    "annotations",
    "measurements",
    "variantPropSpecs",
    "boundVariables",
    "variableBindingScales",
    "variableAssignmentScales",
    "componentScale",
    "variableModes",
    "exportSettings",
    "status",
    "pluginData",
    "pluginRelaunchData",
    "prototypeReactions",
    "internalOnly",
    "flipX",
    "flipY",
    "textPicture",
    "derivedTextGlyphs",
    "derivedTextHeight",
    "textPathData",
    "textPathBox",
];

const SOURCE_KEYS: [&str; 6] = ["format", "id", "orderKey", "editedFields", "fig", "drawio"];

const FIG_KEYS: [&str; 9] = [
    "rawSize",
    "rawTransform",
    "rawNodeFields",
    "layout",
    "symbolOverrides",
    "componentPropAssignments",
    "derivedSymbolData",
    "derivedSymbolDataLayoutVersion",
    "uniformScaleFactor",
];

const LETTER_SPACING_KEYS: [&str; 2] = ["value", "unit"];

const INSTANCE_KEYS: [&str; 2] = ["self", "descendants"];

const FILL_KEYS: [&str; 4] = ["type", "color", "opacity", "visible"];

const STROKE_KEYS: [&str; 8] = [
    "type", "color", "opacity", "visible", "weight", "align", "cap", "join",
];

const COLOR_KEYS: [&str; 4] = ["r", "g", "b", "a"];

const PLUGIN_DATA_KEYS: [&str; 3] = ["pluginId", "key", "value"];

const LIBRARY_SOURCE_KEYS: [&str; 3] = ["identity", "sourceNodeId", "readOnly"];

const LIBRARY_IDENTITY_KEYS: [&str; 3] = ["libraryId", "assetKey", "revisionId"];

const TS_SHAPES: [&[&str]; 11] = [
    &NODE_KEYS,
    &SOURCE_KEYS,
    &FIG_KEYS,
    &LETTER_SPACING_KEYS,
    &INSTANCE_KEYS,
    &FILL_KEYS,
    &STROKE_KEYS,
    &COLOR_KEYS,
    &PLUGIN_DATA_KEYS,
    &LIBRARY_SOURCE_KEYS,
    &LIBRARY_IDENTITY_KEYS,
];

/// Reorders an object whose key set matches one `createDefaultNode` builds into its construction
/// order; other objects keep their order, with nested values reordered the same way. With
/// `keep_undefined`, an undefined-valued member stays (the parity marker encodes it), and the
/// node shape admits the template's trailing `booleanOperation`.
fn order_ts_shape(value: JsValue, keep_undefined: bool) -> JsValue {
    match value {
        JsValue::Array(items) => JsValue::Array(
            items
                .into_iter()
                .map(|item| order_ts_shape(item, keep_undefined))
                .collect(),
        ),
        JsValue::Object(_) => {
            // `JSON.stringify` drops an undefined object value, so the shape matches only without
            // it; the marker encoder keeps it.
            let entries = own_entries(&value);
            let mut by_key: indexmap::IndexMap<String, JsValue> = entries
                .into_iter()
                .filter(|(_, item)| keep_undefined || !matches!(item, JsValue::Undefined))
                .map(|(key, item)| (String::from_utf16_lossy(&key), item))
                .collect();
            let shape = TS_SHAPES.iter().find(|shape| {
                if shape.len() == by_key.len() && shape.iter().all(|key| by_key.contains_key(*key))
                {
                    return true;
                }
                keep_undefined
                    && shape.len() == NODE_KEYS.len()
                    && by_key.len() == shape.len() + 1
                    && by_key.contains_key("booleanOperation")
                    && shape.iter().all(|key| by_key.contains_key(*key))
            });
            let mut ordered = JsObject::new();
            if let Some(shape) = shape {
                for key in shape.iter() {
                    if let Some(item) = by_key.shift_remove(*key) {
                        ordered.insert(*key, order_ts_shape(item, keep_undefined));
                    }
                }
            }
            for (key, item) in by_key {
                ordered.insert(&key, order_ts_shape(item, keep_undefined));
            }
            JsValue::Object(ordered)
        }
        other => other,
    }
}

/// A revision with its graph nodes in `createDefaultNode` construction order, as the original
/// writes a freshly built revision to a catalog. `serializeLibraryRevision` passes each node object
/// through unchanged, so a graph built by `createNode` keeps that order while a decoded one keeps
/// its own.
pub fn nodes_in_construction_order(revision: &JsValue) -> JsValue {
    order_nodes_in_construction_order(revision, false)
}

/// [`nodes_in_construction_order`] retaining undefined-valued members, for the parity markers.
pub fn nodes_in_construction_order_keep_undefined(revision: &JsValue) -> JsValue {
    order_nodes_in_construction_order(revision, true)
}

fn order_nodes_in_construction_order(revision: &JsValue, keep_undefined: bool) -> JsValue {
    let JsValue::Object(_) = revision else {
        return revision.clone();
    };
    let mut out = JsObject::new();
    for (key, entry) in own_entries(revision) {
        let key = String::from_utf16_lossy(&key);
        if key != "graph" || !matches!(entry, JsValue::Object(_)) {
            out.insert(&key, entry);
            continue;
        }
        let mut graph = JsObject::new();
        for (graph_key, graph_entry) in own_entries(&entry) {
            let graph_key = String::from_utf16_lossy(&graph_key);
            match graph_entry {
                JsValue::Array(nodes) if graph_key == "nodes" => {
                    let nodes = nodes
                        .into_iter()
                        .map(|pair| match pair {
                            JsValue::Array(mut parts) if parts.len() == 2 => {
                                parts[1] = order_ts_shape(parts[1].clone(), keep_undefined);
                                JsValue::Array(parts)
                            }
                            other => other,
                        })
                        .collect();
                    graph.insert(&graph_key, JsValue::Array(nodes));
                }
                other => {
                    graph.insert(&graph_key, other);
                }
            }
        }
        out.insert(&key, JsValue::Object(graph));
    }
    JsValue::Object(out)
}

/// `serializeLibraryRevision({manifest, graph})` from the typed graph with the input revision's
/// raw node values, refused fields and `rootId` restored, as TS keeps the raw node objects.
pub fn serialize_typed_revision_with_raw(
    manifest: &JsValue,
    graph: &Graph,
) -> Result<JsValue, String> {
    let typed = serialize_typed_revision(manifest, graph)?;
    let ordered = nodes_in_construction_order_keep_undefined(&typed);
    let raw = crate::revision::graph_raw(graph);
    let JsValue::Object(mut revision) = ordered else {
        return Ok(ordered);
    };
    if let Some(JsValue::Object(graph_object)) = revision.get_mut("graph") {
        if let Some(root_id) = raw.root_id.clone() {
            graph_object.insert("rootId", root_id);
        }
        if let Some(JsValue::Array(nodes)) = graph_object.get_mut("nodes") {
            for pair in nodes.iter_mut() {
                let JsValue::Array(parts) = pair else {
                    continue;
                };
                if parts.len() != 2 {
                    continue;
                }
                let Some(JsValue::String(id)) = parts.first().cloned() else {
                    continue;
                };
                let typed_node = parts[1].clone();
                parts[1] = crate::revision::merge_node_with_raw(&JsString(id), &typed_node, &raw);
            }
        }
        if let Some(raw_active) = raw.active_mode.as_ref()
            && let Some(active) = filtered_active_mode(graph, raw_active, &raw.collection_ids)
        {
            graph_object.insert("activeMode", active);
        }
    }
    Ok(JsValue::Object(revision))
}

/// Rebuilds `activeMode` as TS's direct map kept it: the input pairs in their order with current
/// values, then entries an operation added, without the typed `add_collection` defaults for the
/// input collections that the input map did not hold.
fn filtered_active_mode(
    graph: &Graph,
    raw_active: &JsValue,
    raw_collections: &std::collections::HashSet<JsString>,
) -> Option<JsValue> {
    let raw_pairs: Vec<(JsValue, JsValue)> = match raw_active {
        JsValue::Array(items) => items
            .iter()
            .filter_map(|item| match item {
                JsValue::Array(pair) => {
                    let mut pair = pair.iter().cloned();
                    Some((pair.next()?, pair.next()?))
                }
                _ => None,
            })
            .collect(),
        JsValue::Map(entries) => entries.clone(),
        _ => return None,
    };
    let current = graph.vars().active_mode();
    let collections = graph.vars().collections();
    let key_text = |value: &JsValue| -> JsString {
        match value {
            JsValue::String(units) => JsString(units.clone()),
            other => JsString(
                crate::revision::text(other)
                    .encode_utf16()
                    .collect::<Vec<u16>>(),
            ),
        }
    };
    let mut out: Vec<JsValue> = Vec::new();
    let mut seen: std::collections::HashSet<JsString> = std::collections::HashSet::new();
    for (raw_key, _) in raw_pairs {
        let key = key_text(&raw_key);
        if let Some(mode) = current.get(&key)
            && seen.insert(key.clone())
        {
            out.push(JsValue::Array(vec![
                JsValue::String(key.0.clone()),
                JsValue::String(mode.0.clone()),
            ]));
        }
    }
    for (collection, mode) in current {
        if seen.contains(collection) {
            continue;
        }
        if raw_collections.contains(collection)
            && collections
                .get(collection)
                .is_some_and(|entry| entry.default_mode_id == *mode)
        {
            continue;
        }
        out.push(JsValue::Array(vec![
            JsValue::String(collection.0.clone()),
            JsValue::String(mode.0.clone()),
        ]));
    }
    Some(JsValue::Array(out))
}

/// `serializeLibraryRevision({manifest, graph})` from the typed graph: the portable revision a
/// catalog stores, with every table in the graph's own order.
pub fn serialize_typed_revision(manifest: &JsValue, graph: &Graph) -> Result<JsValue, String> {
    let mut nodes = Vec::new();
    for node in graph.nodes() {
        let id = node.id.value().cloned().unwrap_or_default();
        let encoded = encode_node(node);
        let value = js_value::from_marker_json(&encoded).map_err(|error| error.to_string())?;
        nodes.push(JsValue::Array(vec![JsValue::String(id.0), value]));
    }
    let images = graph
        .images
        .iter()
        .map(|(hash, bytes)| {
            JsValue::Array(vec![
                JsValue::String(hash.0.clone()),
                JsValue::Bytes(bytes.clone()),
            ])
        })
        .collect();
    let mut variables = Vec::new();
    for (id, variable) in graph.vars().variables() {
        let mut encoded = Vec::new();
        enc_variable(variable, &mut encoded);
        let value = js_value::from_marker_json(&String::from_utf16_lossy(&encoded))
            .map_err(|error| error.to_string())?;
        variables.push(JsValue::Array(vec![JsValue::String(id.0.clone()), value]));
    }
    let mut collections = Vec::new();
    for (id, collection) in graph.vars().collections() {
        let mut encoded = Vec::new();
        enc_collection(collection, &mut encoded);
        let value = js_value::from_marker_json(&String::from_utf16_lossy(&encoded))
            .map_err(|error| error.to_string())?;
        collections.push(JsValue::Array(vec![JsValue::String(id.0.clone()), value]));
    }
    let active = graph
        .vars()
        .active_mode()
        .iter()
        .map(|(collection, mode)| {
            JsValue::Array(vec![
                JsValue::String(collection.0.clone()),
                JsValue::String(mode.0.clone()),
            ])
        })
        .collect();
    let graph_out = JsValue::Object(JsObject::from_iter([
        ("rootId", JsValue::String(graph.root_id().0.clone())),
        ("nodes", JsValue::Array(nodes)),
        ("images", JsValue::Array(images)),
        ("variables", JsValue::Array(variables)),
        ("variableCollections", JsValue::Array(collections)),
        ("activeMode", JsValue::Array(active)),
        (
            "documentColorSpace",
            JsValue::String(graph.document_color_space.0.clone()),
        ),
    ]));
    Ok(JsValue::Object(JsObject::from_iter([
        ("manifest", manifest.clone()),
        ("graph", graph_out),
    ])))
}

/// `encodeStoredLibraryRevision(revision)`.
pub fn encode_stored_revision(revision: &JsValue) -> Result<JsValue, String> {
    encode_stored_value(&serialize_revision(revision)?)
}
