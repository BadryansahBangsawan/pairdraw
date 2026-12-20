//! `document-colors.ts` and `selection/colors.ts`: the solid colours a page or a selection uses.

use std::cmp::Ordering;

use indexmap::IndexMap;
use js_json::{Json, number_to_string};
use scene_graph::scene::Graph;
use scene_graph::scene::components::locale_compare;
use scene_graph::types::{
    Color, Field, Fill, FillType, JsString, NodeField, NodePatch, SceneNode, Slot, Stroke,
    encode_node_patch,
};
use sg_script::Op;
use sg_script::encode::{enc_js, enc_num};
use sg_script::read::{field, invalid};

use crate::{R, child_ids, kind};

/// `DOCUMENT_COLOR_LIMIT`.
const DOCUMENT_COLOR_LIMIT: usize = 48;

fn color_text(color: &Color) -> String {
    format!(
        r#"{{"r":{},"g":{},"b":{},"a":{}}}"#,
        enc_num(color.r),
        enc_num(color.g),
        enc_num(color.b),
        enc_num(color.a)
    )
}

/// `colorKey(color)` of `document-colors.ts`.
fn rgba_key(color: &Color) -> String {
    format!(
        "{},{},{},{}",
        number_to_string(color.r),
        number_to_string(color.g),
        number_to_string(color.b),
        number_to_string(color.a)
    )
}

fn unit_ordering(a: &str, b: &str) -> Ordering {
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    locale_compare(&a, &b)
        .partial_cmp(&0.0)
        .unwrap_or(Ordering::Equal)
}

fn bound_own(node: &SceneNode, path: &str) -> bool {
    node.bound_variables
        .value()
        .is_some_and(|b| b.0.iter().any(|(k, _)| k == path))
}

fn truthy_style(id: &Field<Option<JsString>>) -> bool {
    matches!(id, Field::Value(Some(s)) if !s.0.is_empty())
}

/// `documentColors(graph, pageId)` as the driver writes it.
pub(super) fn document_colors_text(g: &Graph, page: &JsString) -> String {
    let items: Vec<String> = document_colors(g, page)
        .iter()
        .map(|(c, n)| {
            format!(
                r#"{{"color":{{"r":{},"g":{},"b":{},"a":{}}},"count":{}}}"#,
                enc_num(c.r),
                enc_num(c.g),
                enc_num(c.b),
                enc_num(c.a),
                enc_num(*n)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// `documentColors(graph, pageId)` (`document-colors.ts`): the solid colours the page uses, most
/// used first, with how often each is used.
pub fn document_colors(g: &Graph, page: &JsString) -> Vec<(Color, f64)> {
    let mut colors: IndexMap<String, (Color, f64)> = IndexMap::new();
    fn walk(g: &Graph, node: &SceneNode, colors: &mut IndexMap<String, (Color, f64)>) {
        if !node.visible.value().copied().unwrap_or(false) {
            return;
        }
        let mut count = |color: &Color| {
            let entry = colors
                .entry(rgba_key(color))
                .or_insert_with(|| (color.clone(), 0.0));
            entry.1 += 1.0;
        };
        if !truthy_style(&node.fill_style_id) {
            for (index, fill) in node.fills.value().into_iter().flatten().enumerate() {
                if fill.visible
                    && fill.type_ == FillType::Solid
                    && !bound_own(node, &format!("fills/{index}/color"))
                {
                    count(&fill.color);
                }
            }
        }
        if !truthy_style(&node.stroke_style_id) {
            for (index, stroke) in node.strokes.value().into_iter().flatten().enumerate() {
                if stroke.visible
                    && stroke.type_ == FillType::Solid
                    && !bound_own(node, &format!("strokes/{index}/color"))
                {
                    count(&stroke.color);
                }
            }
        }
        for child in child_ids(node) {
            if let Some(c) = g.node(child) {
                walk(g, c, colors);
            }
        }
    }
    if let Some(node) = g.node(page) {
        walk(g, node, &mut colors);
    }
    let mut list: Vec<(String, Color, f64)> =
        colors.into_iter().map(|(k, (c, n))| (k, c, n)).collect();
    list.sort_by(|a, b| {
        let d = b.2 - a.2;
        if d < 0.0 {
            Ordering::Less
        } else if d > 0.0 {
            Ordering::Greater
        } else {
            unit_ordering(&a.0, &b.0)
        }
    });
    list.into_iter()
        .take(DOCUMENT_COLOR_LIMIT)
        .map(|(_, c, n)| (c, n))
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fills,
    Strokes,
}

/// A paint of either kind: only the members the colour lists read.
struct Paint<'a> {
    color: &'a Color,
    opacity: f64,
    solid: bool,
    ty: &'static str,
    visible: bool,
}

fn paints(node: &SceneNode, kind: Kind) -> Vec<Paint<'_>> {
    match kind {
        Kind::Fills => node
            .fills
            .value()
            .into_iter()
            .flatten()
            .map(|p: &Fill| Paint {
                color: &p.color,
                opacity: p.opacity,
                solid: p.type_ == FillType::Solid,
                ty: p.type_.as_str(),
                visible: p.visible,
            })
            .collect(),
        Kind::Strokes => node
            .strokes
            .value()
            .into_iter()
            .flatten()
            .map(|p: &Stroke| Paint {
                color: &p.color,
                opacity: p.opacity,
                solid: p.type_ == FillType::Solid,
                ty: p.type_.as_str(),
                visible: p.visible,
            })
            .collect(),
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Fills => "fills",
        Kind::Strokes => "strokes",
    }
}

/// `colorKey(color, opacity)` of `selection/colors.ts`: integer channels and a rounded opacity.
/// The TS shifts 32-bit integers, so the key is an exact integer.
fn int_key(color: &Color, opacity: f64) -> f64 {
    let channel = |v: f64| js_round(v * 255.0);
    let packed = (to_int32(channel(color.r)) << 16)
        | (to_int32(channel(color.g)) << 8)
        | to_int32(channel(color.b));
    f64::from(packed) * 101.0 + js_round(opacity * 100.0)
}

/// `Math.round`.
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// `ToInt32` of a channel the key shifts.
fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    let m = v.trunc().rem_euclid(4_294_967_296.0);
    if m >= 2_147_483_648.0 {
        (m - 4_294_967_296.0) as i32
    } else {
        m as i32
    }
}

fn listed(node: &SceneNode, kind: Kind, index: usize, paint: &Paint<'_>) -> bool {
    let path = format!("{}/{index}/color", kind_name(kind));
    let bound = node
        .bound_variables
        .value()
        .and_then(|b| b.get(&path))
        .is_some_and(|v| !v.0.is_empty());
    paint.solid && paint.visible && !bound
}

fn each_node(g: &Graph, ids: &[JsString], visit: &mut dyn FnMut(&SceneNode)) {
    let mut seen: Vec<JsString> = Vec::new();
    fn walk(g: &Graph, id: &JsString, seen: &mut Vec<JsString>, visit: &mut dyn FnMut(&SceneNode)) {
        if seen.contains(id) {
            return;
        }
        seen.push(id.clone());
        let Some(node) = g.node(id) else { return };
        visit(node);
        let author = if kind(node) == "STICKY" {
            g.sticky_sublayers(id).map(|(_, author)| author)
        } else {
            None
        };
        for child in child_ids(node) {
            if Some(child) != author.as_ref() {
                walk(g, child, seen, visit);
            }
        }
    }
    for id in ids {
        walk(g, id, &mut seen, visit);
    }
}

/// `selectionColors(graph, ids)` as the driver writes it.
pub(super) fn selection_colors_text(g: &Graph, ids: &[JsString]) -> String {
    // key -> (color, opacity, count), in first-use order.
    let mut colors: IndexMap<u64, (f64, Color, f64, f64)> = IndexMap::new();
    each_node(g, ids, &mut |node| {
        for kind in [Kind::Fills, Kind::Strokes] {
            for (index, paint) in paints(node, kind).iter().enumerate() {
                if !listed(node, kind, index, paint) {
                    continue;
                }
                let opacity = paint.opacity * paint.color.a;
                let key = int_key(paint.color, opacity);
                let entry = colors.entry(key.to_bits()).or_insert_with(|| {
                    let mut color = paint.color.clone();
                    color.a = 1.0;
                    (key, color, opacity, 0.0)
                });
                entry.3 += 1.0;
            }
        }
    });
    let mut list: Vec<(f64, Color, f64, f64)> = colors.into_values().collect();
    list.sort_by(|a, b| {
        let d = b.3 - a.3;
        let d = if d == 0.0 { a.0 - b.0 } else { d };
        d.partial_cmp(&0.0).unwrap_or(Ordering::Equal)
    });
    let items: Vec<String> = list
        .iter()
        .map(|(_, c, o, n)| {
            format!(
                r#"{{"color":{},"opacity":{},"count":{}}}"#,
                color_text(c),
                enc_num(*o),
                enc_num(*n)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn read_color(value: Option<&Json>, what: &str) -> R<(Color, f64)> {
    let bad = || invalid(format!("\"{what}\" must be a colour with an opacity"));
    let Some(obj) = value else { return Err(bad()) };
    let n = |v: Option<&Json>| match v {
        Some(Json::Num(x)) => Ok(*x),
        _ => Err(bad()),
    };
    let color = obj.get("color").ok_or_else(bad)?;
    Ok((
        Color {
            r: n(color.get("r"))?,
            g: n(color.get("g"))?,
            b: n(color.get("b"))?,
            a: n(color.get("a"))?,
        },
        n(obj.get("opacity"))?,
    ))
}

/// `replaceSelectionColor(graph, ids, from, to)` as the driver writes it.
pub(super) fn replace_selection_color_text(g: &Graph, op: Op<'_>) -> R<String> {
    let ids = super::id_list(op, "ids")?;
    let (from, from_opacity) = read_color(field(op, "from"), "from")?;
    let (to, to_opacity) = read_color(field(op, "to"), "to")?;
    let key = int_key(&from, from_opacity);
    let mut updates: Vec<(JsString, NodePatch)> = Vec::new();
    each_node(g, &ids, &mut |node| {
        let mut fields: Vec<NodeField> = Vec::new();
        for kind in [Kind::Fills, Kind::Strokes] {
            let list = paints(node, kind);
            let mut changed = false;
            let mut hit = vec![false; list.len()];
            for (index, paint) in list.iter().enumerate() {
                if listed(node, kind, index, paint)
                    && int_key(paint.color, paint.opacity * paint.color.a) == key
                {
                    hit[index] = true;
                    changed = true;
                }
            }
            if !changed {
                continue;
            }
            let recolor = |color: &mut Color, opacity: &mut f64| {
                *color = Color {
                    a: 1.0,
                    ..to.clone()
                };
                *opacity = to_opacity;
            };
            match kind {
                Kind::Fills => {
                    let mut next: Vec<Fill> = node.fills.value().cloned().unwrap_or_default();
                    for (i, fill) in next.iter_mut().enumerate() {
                        if hit[i] {
                            recolor(&mut fill.color, &mut fill.opacity);
                        }
                    }
                    fields.push(NodeField::Fills(Slot::Value(next)));
                }
                Kind::Strokes => {
                    let mut next: Vec<Stroke> = node.strokes.value().cloned().unwrap_or_default();
                    for (i, stroke) in next.iter_mut().enumerate() {
                        if hit[i] {
                            recolor(&mut stroke.color, &mut stroke.opacity);
                        }
                    }
                    fields.push(NodeField::Strokes(Slot::Value(next)));
                }
            }
        }
        if !fields.is_empty() {
            updates.push((crate::node_id(node), NodePatch(fields)));
        }
    });
    let items: Vec<String> = updates
        .iter()
        .map(|(id, p)| {
            format!(
                r#"{{"id":{},"changes":{}}}"#,
                enc_js(id),
                encode_node_patch(p)
            )
        })
        .collect();
    Ok(format!("[{}]", items.join(",")))
}

/// `selectionColorsShown(graph, ids)`.
pub(super) fn selection_colors_shown(g: &Graph, ids: &[JsString]) -> bool {
    let nodes: Vec<&SceneNode> = ids.iter().filter_map(|id| g.node(id)).collect();
    if nodes.iter().any(|n| !child_ids(n).is_empty()) {
        return true;
    }
    if nodes.len() < 2 {
        return false;
    }
    let signature = |node: &SceneNode, kind: Kind| -> String {
        paints(node, kind)
            .iter()
            .map(|p| {
                if p.solid {
                    number_to_string(int_key(p.color, p.opacity * p.color.a))
                } else {
                    p.ty.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("|")
    };
    let mut fills: Vec<String> = Vec::new();
    for n in &nodes {
        let s = signature(n, Kind::Fills);
        if !fills.contains(&s) {
            fills.push(s);
        }
    }
    let mut strokes: Vec<String> = Vec::new();
    for n in nodes
        .iter()
        .filter(|n| !paints(n, Kind::Strokes).is_empty())
    {
        let s = signature(n, Kind::Strokes);
        if !strokes.contains(&s) {
            strokes.push(s);
        }
    }
    fills.len() > 1 || strokes.len() > 1
}
