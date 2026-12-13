//! Icons placed as frames: `icons/model.ts` and `icons/glyph.ts` (slice S5).

use std::cmp::Ordering;

use js_json::Json;
use js_value::JsValue;

use super::coordinate::{js_max, js_min};
use super::defaults::CONTAINER_TYPES;
use super::plugin_data::schema::{self, Obj, member};
use super::plugin_data::{fields, read_plugin_data, with_plugin_data};
use super::polygon::js_round;
use super::{Graph, GraphResult, kind_of};
use crate::types::{
    Field, JsString, NodeField, NodePatch, PluginDataEntry, SceneNode, Slot, VectorNetwork,
    encode_node_patch,
};

fn is_word(unit: u16) -> bool {
    matches!(unit, 0x61..=0x7a | 0x30..=0x39)
}

/// `[a-z0-9]+` runs joined by single separators from `seps`.
fn is_joined(part: &[u16], seps: &[u8]) -> bool {
    let mut previous_word = false;
    for unit in part {
        if is_word(*unit) {
            previous_word = true;
        } else if seps.iter().any(|s| u16::from(*s) == *unit) && previous_word {
            previous_word = false;
        } else {
            return false;
        }
    }
    previous_word
}

/// `ICON_NAME` (schema.ts:7): `prefix:name`.
fn is_icon_name(name: &[u16]) -> bool {
    let Some(colon) = name.iter().position(|u| *u == u16::from(b':')) else {
        return false;
    };
    is_joined(&name[..colon], b"-") && is_joined(&name[colon + 1..], b"-_.")
}

fn option_value(value: &JsValue) -> Option<JsValue> {
    schema::any_number(value).or_else(|| schema::any_string(value))
}

/// `iconSchema` (schema.ts:17).
pub fn icon_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("name", |v| {
            schema::string(v)
                .filter(|s| is_icon_name(s))
                .map(|_| v.clone())
        })?
        .opt("glyph", schema::any_string)?
        .opt("options", |v| schema::record(v, option_value))?
        .end()
}

/// `iconTintSchema` (schema.ts:34).
pub fn icon_tint_schema(value: &JsValue) -> Option<JsValue> {
    schema::array(value, 1, usize::MAX, |v| {
        schema::picklist(v, &["fill", "stroke"])
    })
}

fn entries(node: &SceneNode) -> Option<&[PluginDataEntry]> {
    node.plugin_data.value().map(Vec::as_slice)
}

/// `readIcon(node)` (model.ts:8).
pub fn read_icon(node: &SceneNode) -> Option<JsValue> {
    read_plugin_data(entries(node), &fields::ICON)
}

/// `acceptsContent(node)` (model.ts:17).
pub fn accepts_content(node: &SceneNode) -> bool {
    let kind = kind_of(node);
    kind != "CANVAS" && CONTAINER_TYPES.contains(&kind) && read_icon(node).is_none()
}

/// `withIcon(node, icon)` (model.ts:22); `None` or `null` removes it.
pub fn with_icon(node: &SceneNode, icon: Option<&JsValue>) -> GraphResult<Vec<PluginDataEntry>> {
    let icon = icon.filter(|i| !matches!(i, JsValue::Null | JsValue::Undefined));
    with_plugin_data(entries(node), &fields::ICON, icon)
}

/// `iconNames(nodes)` (model.ts:49): each name once, in first-met order.
pub fn icon_names<'n>(nodes: impl IntoIterator<Item = &'n SceneNode>) -> Vec<JsValue> {
    let mut names: Vec<JsValue> = Vec::new();
    for node in nodes {
        if let Some(name) = read_icon(node).as_ref().and_then(|i| member(i, "name"))
            && !names.contains(name)
        {
            names.push(name.clone());
        }
    }
    names
}

/// `detachIcon(graph, frameId)` (`icons/render.ts:148`): the frame forgets its icon and its
/// tinted paths their tint, so it is plain artwork; the paths stay as drawn.
pub fn detach_icon(g: &mut Graph, frame_id: &JsString) -> GraphResult<()> {
    let Some(frame) = g.node(frame_id) else {
        return Ok(());
    };
    if read_icon(frame).is_none() {
        return Ok(());
    }
    let entries = with_icon(frame, None)?;
    g.update_node(
        frame_id,
        crate::types::NodePatch(vec![crate::types::NodeField::Plugindata(
            crate::types::Slot::Value(entries),
        )]),
    )?;
    for id in g.get_children(frame_id) {
        let Some(path) = g.node(&id) else { continue };
        let tint = read_icon_tint(path);
        let has_tint = matches!(&tint, JsValue::Array(items) if !items.is_empty());
        if !has_tint {
            continue;
        }
        let entries = with_icon_tint(path, &[])?;
        g.update_node(
            &id,
            crate::types::NodePatch(vec![crate::types::NodeField::Plugindata(
                crate::types::Slot::Value(entries),
            )]),
        )?;
    }
    Ok(())
}

/// `readIconTint(node)` (model.ts:59).
pub fn read_icon_tint(node: &SceneNode) -> JsValue {
    read_plugin_data(entries(node), &fields::ICON_TINT).unwrap_or(JsValue::Array(Vec::new()))
}

/// `withIconTint(node, paints)` (model.ts:64): no paints removes it.
pub fn with_icon_tint(node: &SceneNode, paints: &[JsValue]) -> GraphResult<Vec<PluginDataEntry>> {
    let tint = JsValue::Array(paints.to_vec());
    with_plugin_data(
        entries(node),
        &fields::ICON_TINT,
        (!paints.is_empty()).then_some(&tint),
    )
}

// --- Glyphs (`icons/glyph.ts`) --------------------------------------------------------------------

/// `round(value)` (glyph.ts:15): to `PRECISION` (1000) digits.
fn round(value: f64) -> f64 {
    js_round(value * 1000.0) / 1000.0
}

/// `Math.fround`.
fn fround(value: f64) -> f64 {
    #[expect(clippy::cast_possible_truncation, reason = "Math.fround rounds to f32")]
    let single = value as f32;
    f64::from(single)
}

fn key(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}

fn text_or_null(field: &Field<JsString>) -> Json {
    match field {
        Field::Value(s) => Json::Str(s.0.clone()),
        _ => Json::Null,
    }
}

/// `shape(network)` (glyph.ts:22).
fn shape(network: Option<&VectorNetwork>) -> Json {
    let Some(network) = network else {
        return Json::Null;
    };
    let xs: Vec<f64> = network.vertices.iter().map(|v| fround(v.x)).collect();
    let ys: Vec<f64> = network.vertices.iter().map(|v| fround(v.y)).collect();
    let min = |values: &[f64]| values.iter().fold(f64::INFINITY, |a, b| js_min(a, *b));
    let max = |values: &[f64]| values.iter().fold(f64::NEG_INFINITY, |a, b| js_max(a, *b));
    let (min_x, min_y) = (min(&xs), min(&ys));
    let or1 = |span: f64| {
        if span == 0.0 || span.is_nan() {
            1.0
        } else {
            span
        }
    };
    let sx = 1.0 / or1(max(&xs) - min_x);
    let sy = 1.0 / or1(max(&ys) - min_y);
    let vertices = network
        .vertices
        .iter()
        .map(|v| {
            Json::Arr(vec![
                Json::Num(round((fround(v.x) - min_x) * sx)),
                Json::Num(round((fround(v.y) - min_y) * sy)),
                text_or_null(&v.stroke_cap),
                text_or_null(&v.stroke_join),
            ])
        })
        .collect();
    let segments = network
        .segments
        .iter()
        .map(|s| {
            Json::Arr(vec![
                Json::Num(s.start),
                Json::Num(s.end),
                Json::Num(round(fround(s.tangent_start.x) * sx)),
                Json::Num(round(fround(s.tangent_start.y) * sy)),
                Json::Num(round(fround(s.tangent_end.x) * sx)),
                Json::Num(round(fround(s.tangent_end.y) * sy)),
            ])
        })
        .collect();
    // `JSON.stringify` writes a region's keys in the order they were stored (ADR-029, update
    // 2026-12-10); a key it never saw follows in canonical order.
    let regions = network
        .regions
        .iter()
        .map(|r| {
            let loops = || {
                Json::Arr(
                    r.loops
                        .iter()
                        .map(|l| Json::Arr(l.iter().map(|n| Json::Num(*n)).collect()))
                        .collect(),
                )
            };
            let mut names: Vec<&str> = r.key_order.0.clone();
            for name in ["loops", "windingRule"] {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            Json::Obj(
                names
                    .into_iter()
                    .map(|name| match name {
                        "loops" => (key("loops"), loops()),
                        _ => (key("windingRule"), Json::Str(key(r.winding_rule.as_str()))),
                    })
                    .collect(),
            )
        })
        .collect();
    Json::Obj(vec![
        (key("vertices"), Json::Arr(vertices)),
        (key("segments"), Json::Arr(segments)),
        (key("regions"), Json::Arr(regions)),
    ])
}

/// A canonical-marker value read back as the JavaScript value it stands for; `None` is
/// `undefined`.
fn unmark(value: &Json) -> Option<Json> {
    match value {
        Json::Obj(entries) => {
            if let [(k, v)] = entries.as_slice() {
                let name = String::from_utf16_lossy(k);
                match (name.as_str(), v) {
                    ("$undefined", _) => return None,
                    ("$num", Json::Str(n)) => {
                        return Some(Json::Num(match String::from_utf16_lossy(n).as_str() {
                            "NaN" => f64::NAN,
                            "Infinity" => f64::INFINITY,
                            "-Infinity" => f64::NEG_INFINITY,
                            _ => -0.0,
                        }));
                    }
                    ("$utf16", Json::Arr(units)) => {
                        #[expect(
                            clippy::cast_possible_truncation,
                            clippy::cast_sign_loss,
                            reason = "code units"
                        )]
                        let units = units
                            .iter()
                            .map(|u| match u {
                                Json::Num(n) => *n as u16,
                                _ => 0,
                            })
                            .collect();
                        return Some(Json::Str(units));
                    }
                    ("$object", inner) => return unmark(inner),
                    _ => {}
                }
            }
            Some(Json::Obj(
                entries
                    .iter()
                    .filter_map(|(k, v)| unmark(v).map(|v| (k.clone(), v)))
                    .collect(),
            ))
        }
        Json::Arr(items) => Some(Json::Arr(
            items
                .iter()
                .map(|v| unmark(v).unwrap_or(Json::Null))
                .collect(),
        )),
        other => Some(other.clone()),
    }
}

/// `canonical(value)` (glyph.ts:62), with `undefined` members already gone.
fn canonical(value: &Json, compare: &mut dyn FnMut(&[u16], &[u16]) -> Ordering) -> Json {
    match value {
        Json::Num(n) => Json::Num(round(fround(*n))),
        Json::Arr(items) => Json::Arr(items.iter().map(|v| canonical(v, compare)).collect()),
        Json::Obj(entries) => {
            let normal = key("NORMAL");
            let blend = key("blendMode");
            let mut kept: Vec<&(Vec<u16>, Json)> = entries
                .iter()
                .filter(|(k, item)| {
                    !(*k == blend && *item == Json::Str(normal.clone()))
                        && !matches!(item, Json::Arr(a) if a.is_empty())
                })
                .collect();
            kept.sort_by(|(a, _), (b, _)| compare(a, b));
            Json::Obj(
                kept.into_iter()
                    .map(|(k, item)| (k.clone(), canonical(item, compare)))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

/// A patch's one field value as its JavaScript value, members that are `undefined` left out.
fn field_json(field: NodeField) -> Json {
    let text = encode_node_patch(&NodePatch(vec![field]));
    let units: Vec<u16> = text.encode_utf16().collect();
    match js_json::parse(&units).as_ref().and_then(unmark) {
        Some(Json::Obj(ref entries)) if entries.len() == 1 => entries[0].1.clone(),
        _ => Json::Null,
    }
}

/// `paint(fill, tinted)` (glyph.ts:84) for each paint of a list.
fn paints(
    list: &Json,
    stroke: bool,
    tinted: bool,
    compare: &mut dyn FnMut(&[u16], &[u16]) -> Ordering,
) -> Json {
    let Json::Arr(items) = list else {
        return Json::Arr(Vec::new());
    };
    let drop = [key("weight"), key("color")];
    Json::Arr(
        items
            .iter()
            .map(|item| match item {
                Json::Obj(entries) => {
                    let rest: Vec<(Vec<u16>, Json)> = entries
                        .iter()
                        .filter(|(k, _)| !(stroke && *k == drop[0]) && !(tinted && *k == drop[1]))
                        .cloned()
                        .collect();
                    canonical(&Json::Obj(rest), compare)
                }
                other => canonical(other, compare),
            })
            .collect(),
    )
}

fn includes(tint: &JsValue, name: &str) -> bool {
    matches!(tint, JsValue::Array(items) if items.contains(&JsValue::string(name)))
}

const NO_MAP: &str = "TypeError: Cannot read properties of undefined (reading 'map')";

/// FNV-1a over UTF-16 code units (glyph.ts:90), as eight hex digits.
fn hash(text: &[u16]) -> String {
    let mut value: u32 = 0x811c_9dc5;
    for unit in text {
        value ^= u32::from(*unit);
        value = value.wrapping_mul(0x0100_0193);
    }
    format!("{value:08x}")
}

impl super::Graph {
    /// `iconGlyph(graph, frame)` (glyph.ts:107); `compare` is `String.prototype.localeCompare`.
    pub fn icon_glyph(
        &self,
        frame: &SceneNode,
        compare: &mut dyn FnMut(&[u16], &[u16]) -> Ordering,
    ) -> GraphResult<String> {
        let id = frame.id.value().cloned().unwrap_or_default();
        let mut description = Vec::new();
        for child in self.get_children(&id) {
            let Some(path) = self.nodes.get(&child) else {
                continue;
            };
            let tint = read_icon_tint(path);
            let mut entries = Vec::new();
            if let Field::Value(kind) = &path.type_ {
                entries.push((key("type"), Json::Str(key(kind.as_str()))));
            }
            let network = match &path.vector_network {
                Field::Value(Some(n)) => Some(n),
                _ => None,
            };
            entries.push((key("shape"), shape(network)));
            let fills = match &path.fills {
                Field::Value(f) => NodeField::Fills(Slot::Value(f.clone())),
                _ => return Err(NO_MAP.into()),
            };
            let strokes = match &path.strokes {
                Field::Value(s) => NodeField::Strokes(Slot::Value(s.clone())),
                _ => return Err(NO_MAP.into()),
            };
            let fills = paints(&field_json(fills), false, includes(&tint, "fill"), compare);
            let strokes = paints(
                &field_json(strokes),
                true,
                includes(&tint, "stroke"),
                compare,
            );
            entries.push((key("fills"), fills));
            entries.push((key("strokes"), strokes));
            let cap = match &path.stroke_cap {
                Field::Value(c) => Json::Str(key(c.as_str())),
                _ => Json::Null,
            };
            let join = match &path.stroke_join {
                Field::Value(j) => Json::Str(key(j.as_str())),
                _ => Json::Null,
            };
            entries.push((key("ends"), Json::Arr(vec![cap, join])));
            let number = |f: &Field<f64>| f.value().copied().unwrap_or(f64::NAN);
            entries.push((key("rotation"), Json::Num(round(number(&path.rotation)))));
            entries.push((key("opacity"), Json::Num(round(number(&path.opacity)))));
            if let Field::Value(visible) = &path.visible {
                entries.push((key("visible"), Json::Bool(*visible)));
            }
            description.push(Json::Obj(entries));
        }
        Ok(hash(&js_json::stringify(&Json::Arr(description))))
    }

    /// `isIconModified(graph, frame)` (glyph.ts:132).
    pub fn is_icon_modified(
        &self,
        frame: &SceneNode,
        compare: &mut dyn FnMut(&[u16], &[u16]) -> Ordering,
    ) -> GraphResult<bool> {
        let glyph = match read_icon(frame).as_ref().and_then(|i| member(i, "glyph")) {
            None | Some(JsValue::Undefined) => return Ok(false),
            Some(glyph) => glyph.clone(),
        };
        Ok(JsValue::String(key(&self.icon_glyph(frame, compare)?)) != glyph)
    }
}
