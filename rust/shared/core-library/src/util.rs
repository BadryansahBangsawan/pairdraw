//! Shared helpers for the graph-taking `packages/core/src/library/` ports.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::rc::Rc;

use indexmap::IndexMap;
use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::defaults::create_default_node;
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{
    Field, JsString, LibraryAssetIdentity, LibraryAssetSource, NodeField, NodePatch, NodeType,
    SceneNode, Slot,
};

use crate::stored::own;

pub type R<T> = Result<T, String>;

pub fn str_eq(value: &JsString, text: &str) -> bool {
    value.0.iter().copied().eq(text.encode_utf16())
}

pub fn string_of(value: &JsValue) -> Option<JsString> {
    match value {
        JsValue::String(units) => Some(JsString(units.clone())),
        _ => None,
    }
}

/// `value.key`, `undefined` when the object lacks it.
pub fn prop(value: &JsValue, key: &str) -> JsValue {
    own(value, key).unwrap_or(JsValue::Undefined)
}

pub fn object(entries: Vec<(&str, JsValue)>) -> JsValue {
    JsValue::Object(JsObject::from_iter(entries))
}

pub fn string_value(text: &JsString) -> JsValue {
    JsValue::String(text.0.clone())
}

pub fn display(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => "undefined".to_owned(),
        JsValue::Null => "null".to_owned(),
        JsValue::Bool(flag) => flag.to_string(),
        JsValue::Number(number) => js_json::number_to_string(*number),
        JsValue::String(units) => String::from_utf16_lossy(units),
        JsValue::BigInt(text) => text.clone(),
        JsValue::Array(items) => items
            .iter()
            .map(|item| match item {
                JsValue::Undefined | JsValue::Null => String::new(),
                other => display(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|byte| byte.to_string())
            .collect::<Vec<_>>()
            .join(","),
        JsValue::Object(_) => "[object Object]".to_owned(),
        JsValue::Map(_) => "[object Map]".to_owned(),
        JsValue::Set(_) => "[object Set]".to_owned(),
        JsValue::Date(text) => text.clone(),
    }
}

pub fn manifest_of(revision: &JsValue) -> JsValue {
    prop(revision, "manifest")
}

pub fn assets_of(manifest: &JsValue) -> R<Vec<JsValue>> {
    match own(manifest, "assets") {
        Some(JsValue::Array(items)) => Ok(items),
        Some(JsValue::Null) => {
            Err("TypeError: Cannot read properties of null (reading 'map')".into())
        }
        Some(JsValue::Undefined) | None => {
            Err("TypeError: Cannot read properties of undefined (reading 'map')".into())
        }
        Some(_) => Err("TypeError: manifest.assets.map is not a function".into()),
    }
}

pub fn asset_key(asset: &JsValue) -> JsValue {
    prop(asset, "key")
}

pub fn find_assets_last(assets: &[JsValue], key: &JsValue) -> Option<JsValue> {
    assets
        .iter()
        .rev()
        .find(|asset| ops::strict_equals(&asset_key(asset), key))
        .cloned()
}

pub fn node_id(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

pub fn node_kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("FRAME", |kind| kind.as_str())
}

pub fn is_component(node: &SceneNode) -> bool {
    matches!(node.type_.value(), Some(NodeType::Component))
}

pub fn is_component_set(node: &SceneNode) -> bool {
    matches!(node.type_.value(), Some(NodeType::ComponentSet))
}

pub fn is_instance(node: &SceneNode) -> bool {
    matches!(node.type_.value(), Some(NodeType::Instance))
}

/// `Object.entries(left).length === Object.keys(right).length` and each left value strictly
/// equals the right value under the same name.
pub fn same_record(
    left: &scene_graph::types::Record<JsString>,
    right: &scene_graph::types::Record<JsString>,
) -> bool {
    if left.0.len() != right.0.len() {
        return false;
    }
    left.0.iter().all(|(name, value)| {
        right
            .0
            .iter()
            .find(|(key, _)| key == name)
            .is_some_and(|(_, other)| other == value)
    })
}

/// A truthy string id field (`node.componentId`, `node.parentId`).
pub fn truthy_id(field: &Field<Option<JsString>>) -> Option<&JsString> {
    match field {
        Field::Value(Some(id)) if !id.0.is_empty() => Some(id),
        _ => None,
    }
}

pub fn opt_str(field: &Field<Option<JsString>>) -> Option<&JsString> {
    match field {
        Field::Value(Some(id)) => Some(id),
        _ => None,
    }
}

/// `cloneNodeProps(src, src.componentId)` (`copy.ts:288`): the deep clone, with an instance's
/// own component id keeping the default source metadata and status (as TS does when the id is
/// not null).
pub fn clone_node_props(src: &SceneNode) -> R<NodePatch> {
    let mut patch = scene_graph::scene::transfer::clone_node_props_for_transfer(src)?;
    if let Field::Value(Some(component_id)) = &src.component_id {
        patch.put(NodeField::Componentid(Slot::Value(Some(
            component_id.clone(),
        ))));
        let fallback =
            create_default_node(JsString::default(), "RECTANGLE", &NodePatch::default())?;
        patch.put(NodeField::Source(match fallback.source {
            Field::Value(source) => Slot::Value(source),
            Field::Absent | Field::Undefined => Slot::Undefined,
        }));
        patch.put(NodeField::Status(Slot::Value(None)));
    }
    Ok(patch)
}

/// `localeCompare` ordering for names (`update.ts` topLeft).
pub fn compare_names(left: &JsString, right: &JsString) -> Ordering {
    let value = scene_graph::scene::components::locale_compare(&left.0, &right.0);
    if value.is_nan() || value == 0.0 {
        Ordering::Equal
    } else if value < 0.0 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// `a - b || 0`: a NaN or zero difference is falsy in JS and falls through to the next key.
pub fn compare_difference(a: Option<f64>, b: Option<f64>) -> Ordering {
    let diff = match (a, b) {
        (Some(a), Some(b)) => a - b,
        _ => f64::NAN,
    };
    if diff.is_nan() || diff == 0.0 {
        Ordering::Equal
    } else if diff < 0.0 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

pub fn number(field: &Field<f64>) -> Option<f64> {
    field.value().copied()
}

/// A node's `librarySource` as the TS identity or `None`.
pub fn library_source(node: &SceneNode) -> Option<&LibraryAssetSource> {
    node.library_source
        .value()
        .and_then(|source| source.as_deref())
}

pub fn library_source_obj(
    library_id: &JsString,
    asset_key: &JsString,
    revision_id: &JsString,
    source_node_id: &JsString,
) -> LibraryAssetSource {
    LibraryAssetSource {
        identity: LibraryAssetIdentity {
            asset_key: asset_key.clone(),
            library_id: library_id.clone(),
            revision_id: revision_id.clone(),
        },
        read_only: true,
        source_node_id: Some(source_node_id.clone()),
    }
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// An ISO timestamp for milliseconds since the Unix epoch, as `Date.prototype.toISOString`.
pub fn iso_from_millis(ms: i64) -> String {
    let day_ms = 86_400_000i64;
    let millis = ms.rem_euclid(day_ms);
    let days = ms.div_euclid(day_ms);
    let (year, month, day) = civil_from_days(days);
    let hour = millis / 3_600_000;
    let minute = (millis % 3_600_000) / 60_000;
    let second = (millis % 60_000) / 1_000;
    let fraction = millis % 1_000;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{fraction:03}Z")
}

/// The current UTC time as `new Date().toISOString()`, the clock a publish uses by default.
pub fn now_iso() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as i64);
    iso_from_millis(ms)
}

/// A graph's id generator: `<prefix><n>` from `start` on, skipping ids in `avoid`.
/// TS's `new SceneGraph()` mints every id from one process-wide `generateId()`, so a graph built
/// from copied nodes never reuses a source id (`snapshot.ts:102`).
pub fn fresh_ids(prefix: &'static str, start: u64, avoid: &HashSet<JsString>) -> IdGen {
    let taken: HashSet<Vec<u16>> = avoid.iter().map(|id| id.0.clone()).collect();
    let mut next = start - 1;
    Rc::new(RefCell::new(move |_: &Graph| {
        loop {
            next += 1;
            let id = format!("{prefix}{next}");
            if !taken.contains(&id.encode_utf16().collect::<Vec<u16>>()) {
                return id;
            }
        }
    }))
}

/// Every node id in graph order, as `JsString`s.
pub fn graph_ids(graph: &Graph) -> Vec<JsString> {
    graph.nodes().map(node_id).collect()
}

pub fn id_map(graph: &Graph) -> IndexMap<JsString, JsString> {
    let mut mapped = IndexMap::new();
    for (index, id) in graph_ids(graph).into_iter().enumerate() {
        mapped.insert(id, JsString::from(format!("n{index}").as_str()));
    }
    mapped
}
