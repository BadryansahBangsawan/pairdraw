//! The visual bounds of `geometry.ts`: the canvas box a layer draws itself in, with its strokes,
//! arrow heads, shadows, blurs, geometry and overflowing text lines, through its own turn and its
//! ancestors'.

use std::collections::{HashMap, HashSet};

use ferrigura_jsmath::node::{acos, cos, hypot, sin};

use super::super::coordinate::{Bounds, js_max, js_min};
use super::super::values::{bool_truthy, num};
use super::super::{Graph, GraphResult, kind_of};
use super::Accumulator;
use super::ancestor_turn::{
    AncestorTurn, TurnedBox, UNTURNED, VisualBounds, ancestor_turn_of, deg_to_rad,
};
use super::arrow_caps::arrow_cap_overflow;
use super::text_overflow::text_lines_reach;
use crate::types::{
    Effect, Field, GeometryPath, JsString, SceneNode, ShadowEffect, Stroke, StrokeCap, StrokeJoin,
    VectorNetwork,
};

const STACK_OVERFLOW: &str = "RangeError: Maximum call stack size exceeded";

fn undefined_read(key: &str) -> String {
    format!("TypeError: Cannot read properties of undefined (reading '{key}')")
}

/// `rotatedCorners(cx, cy, hw, hh, rotationDeg)` (geometry.ts:27).
pub fn rotated_corners(cx: f64, cy: f64, hw: f64, hh: f64, rotation_deg: f64) -> [(f64, f64); 4] {
    let rad = deg_to_rad(rotation_deg);
    let (c, s) = (cos(rad), sin(rad));
    [
        (cx + -hw * c - -hh * s, cy + -hw * s + -hh * c),
        (cx + hw * c - -hh * s, cy + hw * s + -hh * c),
        (cx + hw * c - hh * s, cy + hw * s + hh * c),
        (cx + -hw * c - hh * s, cy + -hw * s + hh * c),
    ]
}

/// `rotatedBBox(x, y, w, h, rotationDeg)` (geometry.ts:45): left, right, top and bottom.
pub fn rotated_b_box(x: f64, y: f64, w: f64, h: f64, rotation_deg: f64) -> [f64; 4] {
    if rotation_deg == 0.0 {
        return [x, x + w, y, y + h];
    }
    let corners = rotated_corners(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, rotation_deg);
    let mut b = [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for (cx, cy) in corners {
        b = [
            js_min(b[0], cx),
            js_max(b[1], cx),
            js_min(b[2], cy),
            js_max(b[3], cy),
        ];
    }
    b
}

/// A shadow or blur that casts past the layer: a visible drop shadow, layer blur or foreground
/// blur.
fn casting(effect: &Effect) -> Option<&ShadowEffect> {
    match effect {
        Effect::ShadowEffect(e)
            if e.visible
                && matches!(
                    e.type_.as_str(),
                    "DROP_SHADOW" | "LAYER_BLUR" | "FOREGROUND_BLUR"
                ) =>
        {
            Some(e)
        }
        _ => None,
    }
}

/// `BLUR_SIGMA_PER_RADIUS` (`geometry.ts:216`): the Gaussian sigma a Figma blur radius draws.
const BLUR_SIGMA_PER_RADIUS: f64 = 0.43;

/// `blurSigma(radius)` (`geometry.ts:223`): layer blur, both shadows and background blur fall off
/// as a Gaussian of 0.43 x radius, measured on Figma 126.
pub fn blur_sigma(radius: f64) -> f64 {
    js_max(0.0, radius) * BLUR_SIGMA_PER_RADIUS
}

/// `blurRadiusForSigma(sigma)` (`geometry.ts:227`): the Figma blur radius that draws `sigma`.
pub fn blur_radius_for_sigma(sigma: f64) -> f64 {
    js_max(0.0, sigma) / BLUR_SIGMA_PER_RADIUS
}

/// `effectOverflow(effects)` (geometry.ts:232): left, right, top and bottom.
pub fn effect_overflow(effects: &[Effect]) -> [f64; 4] {
    let mut out = [0.0; 4];
    for effect in effects.iter().filter_map(casting) {
        let blur_spread = effect.radius + effect.spread;
        let (ox, oy) = (effect.offset.x, effect.offset.y);
        out = [
            js_max(out[0], blur_spread + js_max(0.0, -ox)),
            js_max(out[1], blur_spread + js_max(0.0, ox)),
            js_max(out[2], blur_spread + js_max(0.0, -oy)),
            js_max(out[3], blur_spread + js_max(0.0, oy)),
        ];
    }
    out
}

/// A list field's items, `[]` when absent (`list ?? []`).
fn items<T>(field: &Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], Vec::as_slice)
}

/// The node's vector network, `None` for `null` or absent.
fn network_of(node: &SceneNode) -> Option<&VectorNetwork> {
    node.vector_network.value().and_then(Option::as_ref)
}

/// `network.vertices[index]` of a numeric index.
fn vertex_index(network: &VectorNetwork, index: f64) -> Option<usize> {
    let valid = index >= 0.0 && index.fract() == 0.0 && index < network.vertices.len() as f64;
    valid.then(|| whole(index))
}

/// A whole, non-negative number below the list's length as an index.
fn whole(index: f64) -> usize {
    index as usize
}

/// `leaving(network, index, vertex)` (geometry.ts:179).
fn leaving(network: &VectorNetwork, index: usize, vertex: f64) -> GraphResult<(f64, f64)> {
    let segment = &network.segments[index];
    let at_start = segment.start == vertex;
    let handle = if at_start {
        &segment.tangent_start
    } else {
        &segment.tangent_end
    };
    if handle.x != 0.0 || handle.y != 0.0 {
        return Ok((handle.x, handle.y));
    }
    let point = |i: f64| {
        vertex_index(network, i)
            .map(|i| &network.vertices[i])
            .ok_or_else(|| undefined_read("x"))
    };
    let from = point(vertex)?;
    let to = point(if at_start { segment.end } else { segment.start })?;
    Ok((to.x - from.x, to.y - from.y))
}

/// A `Map` key with `SameValueZero`: `-0` is `0` and every NaN is one key.
fn same_value_zero_key(n: f64) -> u64 {
    if n.is_nan() {
        f64::NAN.to_bits()
    } else if n == 0.0 {
        0
    } else {
        n.to_bits()
    }
}

/// `miterRatio(network, join, limit)` (geometry.ts:194) with the platform libm's
/// `hypot`/`acos`/`sin`, which is what JavaScriptCore (the runtime the CLI recording runs under)
/// calls; V8's fdlibm port differs in the last bit.
fn miter_ratio_platform(
    network: &VectorNetwork,
    join: Option<StrokeJoin>,
    limit: f64,
) -> GraphResult<f64> {
    miter_ratio_with(network, join, limit, false)
}

/// `miterRatio(network, join, limit)` (geometry.ts:194) as V8 (Node) computes it.
fn miter_ratio(network: &VectorNetwork, join: Option<StrokeJoin>, limit: f64) -> GraphResult<f64> {
    miter_ratio_with(network, join, limit, true)
}

fn miter_ratio_with(
    network: &VectorNetwork,
    join: Option<StrokeJoin>,
    limit: f64,
    v8: bool,
) -> GraphResult<f64> {
    let mut meeting: Vec<(f64, Vec<usize>)> = Vec::new();
    let mut at: HashMap<u64, usize> = HashMap::new();
    for (index, segment) in network.segments.iter().enumerate() {
        let ends = if same_value_zero_key(segment.start) == same_value_zero_key(segment.end) {
            vec![segment.start]
        } else {
            vec![segment.start, segment.end]
        };
        for vertex in ends {
            let key = same_value_zero_key(vertex);
            match at.get(&key) {
                Some(&slot) => meeting[slot].1.push(index),
                None => {
                    at.insert(key, meeting.len());
                    meeting.push((vertex, vec![index]));
                }
            }
        }
    }
    let mut ratio = 1.0;
    for (vertex, indices) in &meeting {
        if indices.len() != 2 {
            continue;
        }
        let corner = vertex_index(network, *vertex)
            .map(|i| &network.vertices[i])
            .ok_or_else(|| undefined_read("strokeJoin"))?;
        let mitered = match corner.stroke_join.value() {
            Some(own) => *own == *"MITER",
            None => join.is_none_or(|j| j.as_str() == "MITER"),
        };
        if !mitered {
            continue;
        }
        let a = leaving(network, indices[0], *vertex)?;
        let b = leaving(network, indices[1], *vertex)?;
        // JavaScriptCore (the runtime the CLI recording runs under) takes these from the platform
        // libm, which is also what `f64::hypot`/`f64::acos`/`f64::sin` call: V8's fdlibm port
        // differs in the last bit and would not match the CLI's recorded bounds.
        let lengths = if v8 {
            hypot(a.0, a.1) * hypot(b.0, b.1)
        } else {
            a.0.hypot(a.1) * b.0.hypot(b.1)
        };
        if lengths == 0.0 {
            continue;
        }
        let cos = js_max(-1.0, js_min(1.0, (a.0 * b.0 + a.1 * b.1) / lengths));
        let angle = if v8 { acos(cos) } else { cos.acos() };
        let miter = if v8 {
            1.0 / sin(angle / 2.0)
        } else {
            1.0 / (angle / 2.0).sin()
        };
        if miter <= limit {
            ratio = js_max(ratio, miter);
        }
    }
    Ok(ratio)
}

/// `strokeOverflow(node.strokes, node.strokeCap, node.vectorNetwork, node)` (geometry.ts:149).
pub fn stroke_overflow(node: &SceneNode) -> GraphResult<f64> {
    stroke_overflow_with(
        items(&node.strokes),
        &node.stroke_cap,
        network_of(node),
        node,
    )
}

/// `strokeOverflow(strokes, fallbackCap, network, shape)` (geometry.ts:149); `shape` gives the
/// type, join and miter limit.
pub fn stroke_overflow_with(
    strokes: &[Stroke],
    fallback_cap: &Field<StrokeCap>,
    network: Option<&VectorNetwork>,
    shape: &SceneNode,
) -> GraphResult<f64> {
    stroke_overflow_with_math(strokes, fallback_cap, network, shape, true)
}

/// `strokeOverflow` with the libm math JavaScriptCore uses, for the CLI recording's runtime.
pub fn stroke_overflow_for_cli(node: &SceneNode) -> GraphResult<f64> {
    stroke_overflow_with_math(
        items(&node.strokes),
        &node.stroke_cap,
        network_of(node),
        node,
        false,
    )
}

fn stroke_overflow_with_math(
    strokes: &[Stroke],
    fallback_cap: &Field<StrokeCap>,
    network: Option<&VectorNetwork>,
    shape: &SceneNode,
    v8: bool,
) -> GraphResult<f64> {
    let line = kind_of(shape) == "LINE";
    let enclosed: HashSet<u64> = network
        .map(|n| {
            n.regions
                .iter()
                .flat_map(|r| r.loops.iter().flatten())
                .map(|v| same_value_zero_key(*v))
                .collect()
        })
        .unwrap_or_default();
    let open = network.is_some_and(|n| {
        (0..n.segments.len()).any(|i| !enclosed.contains(&same_value_zero_key(i as f64)))
    });
    let sided = network.is_none_or(|n| !n.regions.is_empty());
    let limit = shape.stroke_miter_limit.value().copied().unwrap_or(4.0);
    let mut overflow = 0.0;
    for stroke in strokes {
        if !stroke.visible {
            continue;
        }
        let align = if sided {
            stroke.align.as_str()
        } else {
            "CENTER"
        };
        let mut extra = if open { stroke.weight / 2.0 } else { 0.0 };
        if line || align == "OUTSIDE" {
            extra = stroke.weight;
        } else if align == "CENTER" {
            extra = stroke.weight / 2.0;
        }
        let miter = match network {
            Some(n) => {
                let join = stroke.join.value().or(shape.stroke_join.value()).copied();
                if v8 {
                    miter_ratio(n, join, limit)?
                } else {
                    miter_ratio_platform(n, join, limit)?
                }
            }
            None => 1.0,
        };
        overflow = js_max(overflow, extra * miter);
    }
    let heads = arrow_cap_overflow(strokes, fallback_cap, network);
    Ok(js_max(
        overflow,
        if heads > 0.0 && line {
            heads + overflow / 2.0
        } else {
            heads
        },
    ))
}

/// `geometryBlobBounds(paths)` (geometry.ts:356).
pub fn geometry_blob_bounds(paths: &[&GeometryPath]) -> Option<Bounds> {
    let mut acc = Accumulator::default();
    for path in paths {
        let blob = &path.commands_blob;
        let mut offset = 0;
        while offset < blob.len() {
            let command = blob[offset];
            offset += 1;
            let Some(coords) = super::coord_count(command) else {
                break;
            };
            for _ in 0..coords {
                let Some((x, y)) = super::read_point(blob, &mut offset) else {
                    break;
                };
                acc.point(x, y);
            }
        }
    }
    (acc.min_x != f64::INFINITY).then(|| acc.to_rect())
}

/// `unionVisualBounds(a, b)` (geometry.ts:321) of two boxes.
pub fn union_visual_bounds(a: VisualBounds, b: VisualBounds) -> VisualBounds {
    VisualBounds {
        min_x: js_min(a.min_x, b.min_x),
        min_y: js_min(a.min_y, b.min_y),
        max_x: js_max(a.max_x, b.max_x),
        max_y: js_max(a.max_y, b.max_y),
    }
}

fn union_opt(a: Option<VisualBounds>, b: Option<VisualBounds>) -> Option<VisualBounds> {
    match (a, b) {
        (None, b) => b,
        (a, None) => a,
        (Some(a), Some(b)) => Some(union_visual_bounds(a, b)),
    }
}

/// `intersectVisualBounds(a, b)` (geometry.ts:335).
pub fn intersect_visual_bounds(a: VisualBounds, b: VisualBounds) -> Option<VisualBounds> {
    let min_x = js_max(a.min_x, b.min_x);
    let min_y = js_max(a.min_y, b.min_y);
    let max_x = js_min(a.max_x, b.max_x);
    let max_y = js_min(a.max_y, b.max_y);
    (min_x < max_x && min_y < max_y).then_some(VisualBounds {
        min_x,
        min_y,
        max_x,
        max_y,
    })
}

fn grown(b: VisualBounds, by: f64) -> VisualBounds {
    VisualBounds {
        min_x: b.min_x - by,
        min_y: b.min_y - by,
        max_x: b.max_x + by,
        max_y: b.max_y + by,
    }
}

/// `turnedVisualBox(node, abs, ancestors)` (geometry.ts:508).
fn turned_visual_box(
    node: &SceneNode,
    abs: (f64, f64),
    ancestors: AncestorTurn,
) -> GraphResult<VisualBounds> {
    let stroke = stroke_overflow(node)?;
    let turned = TurnedBox::of(node);
    let effects = items(&node.effects);
    let (w, h) = (num(&node.width), num(&node.height));
    let casts = effects.iter().any(|e| casting(e).is_some());
    if ancestors == UNTURNED && (!turned.is_turned() || (kind_of(node) != "LINE" && !casts)) {
        let rotation = node.rotation.value().copied().unwrap_or(0.0);
        let [left, right, top, bottom] = rotated_b_box(abs.0, abs.1, w, h, rotation);
        let [el, er, et, eb] = effect_overflow(effects);
        return Ok(VisualBounds {
            min_x: left - stroke - el,
            min_y: top - stroke - et,
            max_x: right + stroke + er,
            max_y: bottom + stroke + eb,
        });
    }
    let mut bounds = grown(
        turned.transformed_local_bounds((0.0, 0.0, w, h), abs, ancestors),
        stroke,
    );
    for effect in effects.iter().filter_map(casting) {
        let spread = js_max(0.0, effect.spread);
        let reach = stroke + effect.radius + js_min(0.0, effect.spread);
        for (ox, oy) in [(0.0, 0.0), (effect.offset.x, effect.offset.y)] {
            let cast = (ox - spread, oy - spread, w + spread * 2.0, h + spread * 2.0);
            let drawn = grown(turned.transformed_local_bounds(cast, abs, ancestors), reach);
            bounds = union_visual_bounds(bounds, drawn);
        }
    }
    Ok(bounds)
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

/// `computeVisualBounds(nodes, getAbsolutePosition)` (geometry.ts:267).
pub fn compute_visual_bounds(
    nodes: &[&SceneNode],
    abs_of: &mut impl FnMut(&JsString) -> (f64, f64),
) -> GraphResult<Bounds> {
    let mut acc = Accumulator::default();
    for node in nodes {
        let origin = abs_of(&id_of(node));
        let abs = TurnedBox::of(node).unturned_top_left(origin);
        let drawn = turned_visual_box(node, abs, UNTURNED)?;
        acc.point(drawn.min_x, drawn.min_y);
        acc.point(drawn.max_x, drawn.max_y);
    }
    Ok(acc.to_rect())
}

/// `textDecorationOverflow(node)` (geometry.ts:607).
pub fn text_decoration_overflow(node: &SceneNode) -> f64 {
    let decorated = node
        .text_decoration
        .value()
        .is_some_and(|d| d.as_str() != "NONE");
    if kind_of(node) != "TEXT" || !decorated {
        return 0.0;
    }
    let font_size = node.font_size.value().copied().unwrap_or(14.0);
    let given = |field: &Field<Option<f64>>| match field {
        Field::Value(Some(n)) => Some(*n),
        _ => None,
    };
    let underline_offset = given(&node.text_underline_offset).unwrap_or(font_size * 0.18);
    let thickness =
        given(&node.text_decoration_thickness).unwrap_or_else(|| js_max(1.0, font_size / 16.0));
    underline_offset + thickness + font_size * 0.35
}

/// `nodeVisualBounds(node, getAbsolutePosition, ancestors)` (geometry.ts:564).
pub fn node_visual_bounds(
    node: &SceneNode,
    abs_of: &mut impl FnMut(&JsString) -> (f64, f64),
    ancestors: AncestorTurn,
) -> GraphResult<VisualBounds> {
    let turned = TurnedBox::of(node);
    let abs = turned.unturned_top_left(abs_of(&id_of(node)));
    let mut bounds = if ancestors == UNTURNED {
        let base = compute_visual_bounds(&[node], abs_of)?;
        VisualBounds {
            min_x: base.x,
            min_y: base.y,
            max_x: base.x + base.width,
            max_y: base.y + base.height,
        }
    } else {
        turned_visual_box(node, abs, ancestors)?
    };
    let non_inside_stroke = items(&node.strokes)
        .iter()
        .any(|s| s.visible && s.align.as_str() != "INSIDE");
    let mut paths: Vec<&GeometryPath> = items(&node.fill_geometry).iter().collect();
    if non_inside_stroke {
        paths.extend(items(&node.stroke_geometry));
    }
    if let Some(g) = geometry_blob_bounds(&paths) {
        let local = turned.transformed_local_bounds((g.x, g.y, g.width, g.height), abs, ancestors);
        bounds = union_visual_bounds(bounds, local);
    }
    let (w, h) = (num(&node.width), num(&node.height));
    let (reach_top, reach_bottom) = text_lines_reach(node);
    let above = js_min(reach_top, 0.0);
    let below = js_max(reach_bottom, h) + text_decoration_overflow(node);
    if above < 0.0 || below > h {
        let lines = (0.0, above, w, below - above);
        bounds = union_visual_bounds(
            bounds,
            turned.transformed_local_bounds(lines, abs, ancestors),
        );
    }
    Ok(bounds)
}

/// The walk of `collectDescendantVisualBounds` (geometry.ts:615).
struct Descend<'g, 'f, G, A> {
    get_node: &'f G,
    abs_of: &'f mut A,
    /// The layers whose children are being walked, to stop a `childIds` cycle where JavaScript
    /// would overflow its stack.
    walking: Vec<&'g JsString>,
}

impl<'g, G, A> Descend<'g, '_, G, A>
where
    G: Fn(&JsString) -> Option<&'g SceneNode>,
    A: FnMut(&JsString) -> (f64, f64),
{
    fn collect(
        &mut self,
        node_id: &JsString,
        clip: Option<VisualBounds>,
        is_root: bool,
        ancestors: AncestorTurn,
    ) -> GraphResult<Option<VisualBounds>> {
        let Some(node) = (self.get_node)(node_id) else {
            return Ok(None);
        };
        if !bool_truthy(&node.visible) || (!is_root && kind_of(node) == "SLICE") {
            return Ok(None);
        }
        let own = node_visual_bounds(node, self.abs_of, ancestors)?;
        let mut bounds = match clip {
            Some(c) => intersect_visual_bounds(own, c),
            None => Some(own),
        };
        let turned = TurnedBox::of(node);
        let mut child_clip = clip;
        let clippable = matches!(kind_of(node), "FRAME" | "COMPONENT" | "INSTANCE");
        if clippable && bool_truthy(&node.clips_content) {
            let abs = turned.unturned_top_left((self.abs_of)(&id_of(node)));
            let (w, h) = (num(&node.width), num(&node.height));
            let node_clip = turned.transformed_local_bounds((0.0, 0.0, w, h), abs, ancestors);
            child_clip = match child_clip {
                Some(c) => intersect_visual_bounds(c, node_clip),
                None => Some(node_clip),
            };
            if child_clip.is_none() {
                return Ok(bounds);
            }
        }
        let children = items(&node.child_ids);
        if children.is_empty() {
            return Ok(bounds);
        }
        let Some(key) = node.id.value() else {
            return Ok(bounds);
        };
        if self.walking.contains(&key) {
            return Err(STACK_OVERFLOW.into());
        }
        self.walking.push(key);
        let turn = turned.children_turn(ancestors);
        for child in children {
            let found = self.collect(child, child_clip, false, turn)?;
            bounds = union_opt(bounds, found);
        }
        self.walking.pop();
        Ok(bounds)
    }
}

/// `computeDescendantVisualBounds(nodeIds, getNode, getAbsolutePosition)` (geometry.ts:659).
pub fn compute_descendant_visual_bounds<'g>(
    node_ids: &[JsString],
    get_node: &impl Fn(&JsString) -> Option<&'g SceneNode>,
    abs_of: &mut impl FnMut(&JsString) -> (f64, f64),
) -> GraphResult<Option<VisualBounds>> {
    let mut bounds = None;
    let mut turns = HashMap::new();
    let mut walk = Descend {
        get_node,
        abs_of,
        walking: Vec::new(),
    };
    for id in node_ids {
        let turn = ancestor_turn_of(id, get_node, &mut turns);
        let found = walk.collect(id, None, true, turn)?;
        bounds = union_opt(bounds, found);
    }
    Ok(bounds)
}

impl Graph {
    /// `computeVisualBounds(nodes, (id) => graph.getAbsolutePosition(id))` of the nodes found.
    pub fn compute_visual_bounds(&mut self, ids: &[JsString]) -> GraphResult<Bounds> {
        let mut spatial = self.spatial();
        let nodes: Vec<&SceneNode> = ids.iter().filter_map(|id| spatial.node(id)).collect();
        compute_visual_bounds(&nodes, &mut |id| spatial.absolute_position(id))
    }

    /// `nodeVisualBounds(node, (id) => graph.getAbsolutePosition(id), ancestors)`; `None` when
    /// the node is missing.
    pub fn node_visual_bounds(
        &mut self,
        id: &JsString,
        ancestors: AncestorTurn,
    ) -> GraphResult<Option<VisualBounds>> {
        let mut spatial = self.spatial();
        let Some(node) = spatial.node(id) else {
            return Ok(None);
        };
        node_visual_bounds(node, &mut |id| spatial.absolute_position(id), ancestors).map(Some)
    }

    /// `computeDescendantVisualBounds(ids, graph.getNode, graph.getAbsolutePosition)`.
    pub fn compute_descendant_visual_bounds(
        &mut self,
        ids: &[JsString],
    ) -> GraphResult<Option<VisualBounds>> {
        let mut spatial = self.spatial();
        let nodes = spatial.nodes;
        compute_descendant_visual_bounds(ids, &|id| nodes.get(id), &mut |id| {
            spatial.absolute_position(id)
        })
    }
}
