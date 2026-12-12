//! `computeOverlaps(graph, args)` (`packages/core/src/tools/analyze/overlaps/index.ts` with its
//! `helpers.ts` and `params.ts`) on the Rust scene graph: sibling overlaps, parent overflows and
//! overlays on one page, most severe first. The result is a [`V`] tree, written either as the
//! parity drivers' codec ([`V::codec`]) or as `JSON.stringify` writes it ([`V::json`]).

#![forbid(unsafe_code)]

use std::collections::HashMap;

use js_value::ops::is_js_space;
use scene_graph::matrix::{Mat3, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::scene::geometry::visual::{
    effect_overflow, geometry_blob_bounds, intersect_visual_bounds, stroke_overflow,
    union_visual_bounds,
};
use scene_graph::types::{Field, JsString, SceneNode};

type R<T> = Result<T, String>;

// --- result values -------------------------------------------------------------------------

pub use js_out::V;

fn s(text: &str) -> V {
    V::Str(text.encode_utf16().collect())
}

fn u(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

// --- arguments -----------------------------------------------------------------------------

/// `AnalyzeOverlapsArgs`, each member as the caller gave it (`None` for absent).
#[derive(Clone, Debug, Default)]
pub struct OverlapArgs {
    pub scope: Option<JsString>,
    pub category: Option<JsString>,
    pub severity: Option<JsString>,
    pub min_area: Option<f64>,
    pub min_ratio: Option<f64>,
    pub include_hidden: Option<bool>,
    pub include_locked: Option<bool>,
    pub include_absolute: Option<bool>,
    pub limit: Option<f64>,
    pub page: Option<JsString>,
    pub page_id: Option<JsString>,
    pub type_: Option<JsString>,
}

const SCOPES: [&str; 5] = [
    "all",
    "same-parent",
    "cross-parent",
    "top-level",
    "inside-parent",
];
const CATEGORIES: [&str; 3] = ["sibling-overlap", "parent-overflow", "overlay"];
const SEVERITIES: [&str; 4] = ["critical", "major", "minor", "info"];

/// `s.trim()` with JavaScript's whitespace set, on UTF-16 units.
fn js_trim(text: &[u16]) -> &[u16] {
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(is_js_space);
    let start = text.iter().position(|c| !space(c)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|c| !space(c))
        .map_or(start, |e| e + 1);
    &text[start..end]
}

fn lower(text: &[u16]) -> String {
    String::from_utf16_lossy(text).to_lowercase()
}

/// `parseOverlapScope` / `parseOverlapSeverity`: the listed value the trimmed, lowered text is.
fn parse_one(raw: Option<&JsString>, valid: &[&'static str]) -> Option<&'static str> {
    let raw = raw.filter(|r| !r.0.is_empty())?;
    let normalized = lower(js_trim(&raw.0));
    valid.iter().copied().find(|v| *v == normalized)
}

/// `parseOverlapCategories(raw)`.
fn parse_categories(raw: Option<&JsString>) -> Option<Vec<&'static str>> {
    let raw = raw.filter(|r| !r.0.is_empty())?;
    let values: Vec<String> = raw
        .0
        .split(|c| *c == u16::from(b','))
        .map(|v| lower(js_trim(v)))
        .filter(|v| !v.is_empty())
        .collect();
    if values.is_empty() {
        return None;
    }
    let found: Vec<&'static str> = values
        .iter()
        .filter_map(|v| CATEGORIES.iter().copied().find(|c| c == v))
        .collect();
    (!found.is_empty()).then_some(found)
}

/// `parseNodeTypes(raw)`.
fn parse_node_types(raw: Option<&JsString>) -> Option<Vec<String>> {
    let raw = raw.filter(|r| !r.0.is_empty())?;
    let types: Vec<String> = raw
        .0
        .split(|c| *c == u16::from(b','))
        .map(|v| String::from_utf16_lossy(js_trim(v)).to_uppercase())
        .filter(|v| !v.is_empty())
        .collect();
    (!types.is_empty()).then_some(types)
}

fn severity_rank(severity: &str) -> f64 {
    match severity {
        "critical" => 4.0,
        "major" => 3.0,
        "minor" => 2.0,
        _ => 1.0,
    }
}

/// `Number(x)` of an optional number: `undefined` is NaN.
fn number(x: Option<f64>) -> f64 {
    x.unwrap_or(f64::NAN)
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else {
        a.max(b)
    }
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// `Math.round(x)`.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let floor = x.floor();
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

// --- node readers --------------------------------------------------------------------------

fn num(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn flag(field: &Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn name(node: &SceneNode) -> Vec<u16> {
    node.name.value().map(|n| n.0.clone()).unwrap_or_default()
}

/// `node.parentId` as JS reads it for truth: a non-empty id.
fn parent_id(node: &SceneNode) -> Option<&JsString> {
    node.parent_id.value().and_then(Option::as_ref)
}

fn truthy_parent(node: &SceneNode) -> Option<&JsString> {
    parent_id(node).filter(|p| !p.0.is_empty())
}

fn parent_value(node: &SceneNode) -> V {
    match node.parent_id.value() {
        Some(Some(p)) => V::Str(p.0.clone()),
        _ => V::Null,
    }
}

// --- helpers.ts ----------------------------------------------------------------------------

fn area(b: &VisualBounds) -> f64 {
    let width = b.max_x - b.min_x;
    let height = b.max_y - b.min_y;
    if width > 0.0 && height > 0.0 {
        width * height
    } else {
        0.0
    }
}

const EMPTY: VisualBounds = VisualBounds {
    min_x: 0.0,
    min_y: 0.0,
    max_x: 0.0,
    max_y: 0.0,
};

/// `toNodeSummary(node)`.
fn summary(node: &SceneNode) -> V {
    V::Obj(vec![
        ("id", V::Str(id_of(node).0)),
        ("name", V::Str(name(node))),
        ("type", s(kind(node))),
        ("parentId", parent_value(node)),
        ("x", V::Num(js_round(num(&node.x)))),
        ("y", V::Num(js_round(num(&node.y)))),
        ("width", V::Num(js_round(num(&node.width)))),
        ("height", V::Num(js_round(num(&node.height)))),
        ("rotation", V::Num(js_round(num(&node.rotation)))),
        ("opacity", V::Num(num(&node.opacity))),
        ("visible", V::Bool(flag(&node.visible))),
        ("locked", V::Bool(flag(&node.locked))),
    ])
}

fn up<'g>(g: &'g Graph, node: &SceneNode) -> Option<&'g SceneNode> {
    truthy_parent(node).and_then(|p| g.node(p))
}

/// `isEffectivelyHidden` / `isEffectivelyLocked`.
fn effectively(g: &Graph, node: &SceneNode, test: fn(&SceneNode) -> bool) -> bool {
    if test(node) {
        return true;
    }
    let mut current = up(g, node);
    while let Some(n) = current {
        if test(n) {
            return true;
        }
        current = up(g, n);
    }
    false
}

/// `findPageId(graph, node)`.
fn find_page_id(g: &Graph, node: &SceneNode) -> Option<JsString> {
    let mut current = Some(node);
    while let Some(n) = current {
        if kind(n) == "CANVAS" {
            return Some(id_of(n));
        }
        let parent = match n.parent_id.value() {
            Some(Some(p)) => p,
            // `null`; `undefined` reads no node either.
            _ => return None,
        };
        current = g.node(parent);
    }
    None
}

struct Relationship {
    same_parent: bool,
    top_level: bool,
    inside_parent: bool,
    neither: bool,
}

/// `pairRelationship(nodeA, nodeB, graph)`.
fn pair_relationship(a: &SceneNode, b: &SceneNode, g: &Graph) -> Relationship {
    // `a.parentId === b.parentId && a.parentId !== null`: two absent parents are the same.
    let same_parent =
        a.parent_id.value() == b.parent_id.value() && !matches!(a.parent_id.value(), Some(None));
    let parent_a = up(g, a);
    let parent_b = up(g, b);
    let canvas = |p: Option<&SceneNode>| p.is_some_and(|p| kind(p) == "CANVAS");
    let top_level = canvas(parent_a) && canvas(parent_b);
    let inside_parent = same_parent && !canvas(parent_a);
    let (ia, ib) = (id_of(a), id_of(b));
    let neither = ia == ib || (!g.is_descendant(&ib, &ia) && !g.is_descendant(&ia, &ib));
    Relationship {
        same_parent,
        top_level,
        inside_parent,
        neither,
    }
}

fn matches_scope(rel: &Relationship, scope: &str) -> bool {
    match scope {
        "same-parent" => rel.same_parent,
        "cross-parent" => !rel.same_parent,
        "top-level" => rel.top_level,
        "inside-parent" => rel.inside_parent,
        _ => true,
    }
}

fn corners(m: &Mat3, rect: [f64; 4]) -> Vec<(f64, f64)> {
    let [x0, y0, x1, y1] = rect;
    vec![
        map_point(m, x0, y0),
        map_point(m, x1, y0),
        map_point(m, x1, y1),
        map_point(m, x0, y1),
    ]
}

fn aabb(points: &[(f64, f64)]) -> VisualBounds {
    let mut b = VisualBounds {
        min_x: f64::INFINITY,
        min_y: f64::INFINITY,
        max_x: f64::NEG_INFINITY,
        max_y: f64::NEG_INFINITY,
    };
    for &(x, y) in points {
        if x < b.min_x {
            b.min_x = x;
        }
        if y < b.min_y {
            b.min_y = y;
        }
        if x > b.max_x {
            b.max_x = x;
        }
        if y > b.max_y {
            b.max_y = y;
        }
    }
    b
}

/// `computeNodeVisualBounds(node, graph)`.
fn visual_bounds(node: &SceneNode, g: &Graph, jsc: bool) -> R<VisualBounds> {
    let m = g.world_matrix_of(node);
    let stroke = if jsc {
        scene_graph::scene::geometry::visual::stroke_overflow_for_cli(node)
    } else {
        stroke_overflow(node)
    }
    .map_err(|e| format!("{e:?}"))?;
    let (w, h) = (num(&node.width), num(&node.height));
    let mut bounds = aabb(&corners(&m, [-stroke, -stroke, w + stroke, h + stroke]));
    let effects = effect_overflow(node.effects.value().map_or(&[], Vec::as_slice));
    bounds.min_x -= effects[0];
    bounds.min_y -= effects[2];
    bounds.max_x += effects[1];
    bounds.max_y += effects[3];
    let strokes = node.strokes.value().map_or(&[][..], Vec::as_slice);
    let non_inside = strokes
        .iter()
        .any(|s| s.visible && s.align.as_str() != "INSIDE");
    let mut paths: Vec<_> = node
        .fill_geometry
        .value()
        .map_or(Vec::new(), |p| p.iter().collect());
    if non_inside {
        paths.extend(node.stroke_geometry.value().into_iter().flatten());
    }
    if let Some(local) = geometry_blob_bounds(&paths) {
        let geom = aabb(&corners(
            &m,
            [
                local.x,
                local.y,
                local.x + local.width,
                local.y + local.height,
            ],
        ));
        bounds = union_visual_bounds(bounds, geom);
    }
    let decoration = node.text_decoration.value().map(|d| d.as_str());
    if kind(node) == "TEXT" && decoration != Some("NONE") {
        let font_size = num(&node.font_size);
        let offset = node
            .text_underline_offset
            .value()
            .copied()
            .flatten()
            .unwrap_or(font_size * 0.18);
        let thickness = node
            .text_decoration_thickness
            .value()
            .copied()
            .flatten()
            .unwrap_or_else(|| js_max(1.0, font_size / 16.0));
        bounds.max_y += offset + thickness + font_size * 0.35;
    }
    Ok(bounds)
}

/// `collectClipChain(graph, node)`.
fn clip_chain(g: &Graph, node: &SceneNode) -> Vec<Vec<(f64, f64)>> {
    let mut clips = Vec::new();
    let mut current = truthy_parent(node).cloned();
    while let Some(id) = current {
        let Some(n) = g.node(&id) else { break };
        if kind(n) == "CANVAS" {
            break;
        }
        if flag(&n.clips_content) && matches!(kind(n), "FRAME" | "COMPONENT" | "INSTANCE") {
            let m = g.world_matrix_of(n);
            clips.push(corners(&m, [0.0, 0.0, num(&n.width), num(&n.height)]));
        }
        current = truthy_parent(n).cloned();
    }
    clips
}

fn cross(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

fn segment_cross(p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), p4: (f64, f64)) -> (f64, f64) {
    let (dx1, dy1) = (p2.0 - p1.0, p2.1 - p1.1);
    let (dx2, dy2) = (p4.0 - p3.0, p4.1 - p3.1);
    let denom = dx1 * dy2 - dy1 * dx2;
    if denom == 0.0 {
        return p1;
    }
    let t = ((p3.0 - p1.0) * dy2 - (p3.1 - p1.1) * dx2) / denom;
    (p1.0 + t * dx1, p1.1 + t * dy1)
}

/// `clipPolygon(subject, clipCorners)` (scene-graph `clipping.ts`).
fn clip_polygon(subject: Vec<(f64, f64)>, clip: &[(f64, f64)]) -> Option<Vec<(f64, f64)>> {
    if clip.len() < 3 {
        return Some(subject);
    }
    let count = clip.len() as f64;
    let cx = clip.iter().map(|c| c.0).sum::<f64>() / count;
    let cy = clip.iter().map(|c| c.1).sum::<f64>() / count;
    let mut polygon = subject;
    for i in 0..clip.len() {
        if polygon.is_empty() {
            return None;
        }
        let (a, b) = (clip[i], clip[(i + 1) % clip.len()]);
        let positive = cross(a, b, (cx, cy)) >= 0.0;
        let inside = |p| {
            let c = cross(a, b, p);
            if positive { c >= 0.0 } else { c <= 0.0 }
        };
        let mut out = Vec::new();
        for at in 0..polygon.len() {
            let curr = polygon[at];
            let prev = polygon[if at == 0 { polygon.len() - 1 } else { at - 1 }];
            match (inside(curr), inside(prev)) {
                (true, true) => out.push(curr),
                (true, false) => {
                    out.push(segment_cross(prev, curr, a, b));
                    out.push(curr);
                }
                (false, true) => out.push(segment_cross(prev, curr, a, b)),
                (false, false) => {}
            }
        }
        polygon = out;
    }
    (!polygon.is_empty()).then_some(polygon)
}

/// `computeNodeBounds(node, graph)`: the bounds and their area.
fn node_bounds(node: &SceneNode, g: &Graph, jsc: bool) -> R<(VisualBounds, f64)> {
    let visual = visual_bounds(node, g, jsc)?;
    let clips = clip_chain(g, node);
    if clips.is_empty() {
        return Ok((visual, area(&visual)));
    }
    let mut polygon = vec![
        (visual.min_x, visual.min_y),
        (visual.max_x, visual.min_y),
        (visual.max_x, visual.max_y),
        (visual.min_x, visual.max_y),
    ];
    for clip in &clips {
        match clip_polygon(polygon, clip) {
            Some(next) => polygon = next,
            None => return Ok((EMPTY, 0.0)),
        }
    }
    let bounds = aabb(&polygon);
    Ok((bounds, area(&bounds)))
}

struct Item {
    category: &'static str,
    severity: &'static str,
    area: f64,
    ratio: f64,
    value: V,
}

#[expect(
    clippy::too_many_arguments,
    reason = "makeOverlapItem's own parameters"
)]
fn make_item(
    category: &'static str,
    severity: &'static str,
    a: &SceneNode,
    bounds_a: &VisualBounds,
    b: &SceneNode,
    bounds_b: &VisualBounds,
    intersection: &VisualBounds,
    message: Vec<u16>,
    suggestion: Vec<u16>,
    overflow: bool,
) -> Item {
    let raw_area = if overflow {
        area(bounds_a) - area(intersection)
    } else {
        area(intersection)
    };
    let ratio = if overflow {
        raw_area / js_max(1.0, area(bounds_a))
    } else {
        raw_area / js_max(1.0, js_min(area(bounds_a), area(bounds_b)))
    };
    let area_value = js_round(raw_area);
    let ratio_value = js_round(ratio * 1000.0) / 1000.0;
    let value = V::Obj(vec![
        ("category", s(category)),
        ("severity", s(severity)),
        ("message", V::Str(message)),
        ("suggestion", V::Str(suggestion)),
        ("area", V::Num(area_value)),
        ("ratio", V::Num(ratio_value)),
        ("nodeA", summary(a)),
        ("nodeB", summary(b)),
        (
            "intersection",
            V::Obj(vec![
                ("x", V::Num(intersection.min_x)),
                ("y", V::Num(intersection.min_y)),
                ("width", V::Num(intersection.max_x - intersection.min_x)),
                ("height", V::Num(intersection.max_y - intersection.min_y)),
                ("area", V::Num(js_round(area(intersection)))),
            ]),
        ),
    ]);
    Item {
        category,
        severity,
        area: area_value,
        ratio: ratio_value,
        value,
    }
}

fn number_text(n: f64) -> Vec<u16> {
    let text = if n.is_nan() {
        "NaN".to_owned()
    } else {
        js_json::number_to_string(n)
    };
    u(&text)
}

/// `buildParentOverflowResult(child, childBounds, parent, parentBounds)`.
fn parent_overflow(
    child: &SceneNode,
    child_bounds: &VisualBounds,
    parent: &SceneNode,
    parent_bounds: &VisualBounds,
) -> Option<Item> {
    if flag(&parent.clips_content) {
        return None;
    }
    let child_area = area(child_bounds);
    if child_area <= 0.0 {
        return None;
    }
    let intersection = intersect_visual_bounds(*child_bounds, *parent_bounds);
    let out_area = intersection.map_or(child_area, |i| child_area - area(&i));
    if out_area <= 0.0 {
        return None;
    }
    let out_ratio = out_area / child_area;
    let severity = if out_ratio > 0.25 {
        "critical"
    } else if out_ratio > 0.05 {
        "major"
    } else {
        "minor"
    };
    let distance = js_round(
        [
            parent_bounds.min_x - child_bounds.min_x,
            child_bounds.max_x - parent_bounds.max_x,
            parent_bounds.min_y - child_bounds.min_y,
            child_bounds.max_y - parent_bounds.max_y,
        ]
        .into_iter()
        .fold(0.0, js_max),
    );
    let text = kind(child) == "TEXT";
    let parent_name = name(parent);
    let message = [
        &u(if text { "Text \"" } else { "Node \"" })[..],
        &name(child),
        &u("\" extends "),
        &number_text(distance),
        &u("px outside parent \""),
        &parent_name,
        &u("\""),
    ]
    .concat();
    let suggestion = if text {
        u("Set the parent to clip content or constrain text sizing (textAutoResize, maxLines).")
    } else {
        [
            &u("Reposition inside \"")[..],
            &parent_name,
            &u("\" or enable clip content on the parent."),
        ]
        .concat()
    };
    Some(make_item(
        "parent-overflow",
        severity,
        child,
        child_bounds,
        parent,
        parent_bounds,
        &intersection.unwrap_or(EMPTY),
        message,
        suggestion,
        true,
    ))
}

/// `isNodeAbove(graph, above, below)`.
fn is_above(g: &Graph, above: &SceneNode, below: &SceneNode) -> bool {
    let Some(parent) = parent_id(above) else {
        return false;
    };
    if above.parent_id.value() != below.parent_id.value() {
        return false;
    }
    let Some(parent) = g.node(parent) else {
        return false;
    };
    let children = parent.child_ids.value().map_or(&[][..], Vec::as_slice);
    let index = |id: &JsString| {
        children
            .iter()
            .position(|c| c == id)
            .map_or(-1, |i| i as i64)
    };
    index(&id_of(above)) > index(&id_of(below))
}

/// `buildSiblingOverlapResult(nodeA, boundsA, nodeB, boundsB, graph)` with `detectSiblingOverlay`.
fn sibling_overlap(
    a: &SceneNode,
    bounds_a: &VisualBounds,
    b: &SceneNode,
    bounds_b: &VisualBounds,
    g: &Graph,
) -> Option<Item> {
    let intersection = intersect_visual_bounds(*bounds_a, *bounds_b)?;
    let (area_a, area_b) = (area(bounds_a), area(bounds_b));
    let smaller_area = js_min(area_a, area_b);
    let larger_area = js_max(area_a, area_b);
    let a_larger = area_a >= area_b;
    let (larger, smaller) = if a_larger { (a, b) } else { (b, a) };
    let overlap_area = area(&intersection);
    let category = if smaller_area <= 0.0 {
        "sibling-overlap"
    } else {
        let covers_small = overlap_area / smaller_area > 0.85;
        let size_ratio = larger_area / js_max(1.0, smaller_area);
        if size_ratio < 5.0 || !covers_small || !is_above(g, larger, smaller) {
            "sibling-overlap"
        } else {
            "overlay"
        }
    };
    let severity = if category == "overlay" {
        if smaller_area > 0.0 && overlap_area / smaller_area > 0.98 {
            "info"
        } else {
            "minor"
        }
    } else if smaller_area <= 0.0 {
        "info"
    } else {
        let ratio = overlap_area / smaller_area;
        if ratio > 0.5 {
            "major"
        } else if ratio > 0.08 {
            "minor"
        } else {
            "info"
        }
    };
    let (message, suggestion) = if category == "overlay" {
        (
            [
                &u("\"")[..],
                &name(larger),
                &u("\" appears to be an overlay covering \""),
                &name(smaller),
                &u("\""),
            ]
            .concat(),
            u(
                "If intentional (modal/backdrop/dropdown), no action needed. Otherwise reposition or adjust z-order.",
            ),
        )
    } else {
        (
            [
                &u("\"")[..],
                &name(a),
                &u("\" overlaps \""),
                &name(b),
                &u("\""),
            ]
            .concat(),
            u("Review stacking and spacing — this overlap is likely unintended."),
        )
    };
    Some(make_item(
        category,
        severity,
        a,
        bounds_a,
        b,
        bounds_b,
        &intersection,
        message,
        suggestion,
        false,
    ))
}

struct Filters {
    min_area: f64,
    min_ratio: f64,
    categories: Option<Vec<&'static str>>,
    severity: Option<&'static str>,
}

/// `passesThresholds(item, minArea, minRatio, categoryFilter, severityFilter)`.
fn passes(item: &Item, f: &Filters) -> bool {
    if item.area < f.min_area || item.ratio < f.min_ratio {
        return false;
    }
    if f.categories
        .as_ref()
        .is_some_and(|c| !c.contains(&item.category))
    {
        return false;
    }
    !f.severity
        .is_some_and(|s| severity_rank(item.severity) < severity_rank(s))
}

fn by_category(items: &[&Item]) -> V {
    V::Obj(
        CATEGORIES
            .iter()
            .map(|c| {
                let n = items.iter().filter(|i| i.category == *c).count();
                (*c, V::Num(n as f64))
            })
            .collect(),
    )
}

fn by_severity(items: &[&Item]) -> V {
    V::Obj(
        SEVERITIES
            .iter()
            .map(|c| {
                let n = items.iter().filter(|i| i.severity == *c).count();
                (*c, V::Num(n as f64))
            })
            .collect(),
    )
}

fn result(overlaps: Vec<V>, total: usize, analyzed: usize, sorted: &[&Item]) -> V {
    V::Obj(vec![
        ("overlaps", V::Arr(overlaps)),
        (
            "summary",
            V::Obj(vec![
                ("totalNodes", V::Num(total as f64)),
                ("analyzedNodes", V::Num(analyzed as f64)),
                ("overlapCount", V::Num(sorted.len() as f64)),
                ("byCategory", by_category(sorted)),
                ("bySeverity", by_severity(sorted)),
            ]),
        ),
    ])
}

/// What one reply may carry, in serialized characters (`RESULT_CHAR_BUDGET`).
const RESULT_CHAR_BUDGET: usize = 64_000;

/// `fitToBudget(items)`.
fn fit_to_budget(items: &[&Item]) -> Vec<V> {
    let mut size = 2;
    let mut kept = Vec::new();
    for item in items {
        let item_size = item.value.json().encode_utf16().count() + 1;
        if !kept.is_empty() && size + item_size > RESULT_CHAR_BUDGET {
            break;
        }
        kept.push(item.value.clone());
        size += item_size;
    }
    kept
}

/// `computeOverlaps(graph, args)`.
pub fn compute_overlaps(g: &Graph, args: &OverlapArgs) -> R<V> {
    compute_overlaps_with(g, args, false)
}

/// `computeOverlaps` with the platform math JavaScriptCore uses: the CLI recording runs under
/// Bun, whose `hypot`/`acos`/`sin` are the libm's where V8's fdlibm port differs in the last bit.
pub fn compute_overlaps_for_cli(g: &Graph, args: &OverlapArgs) -> R<V> {
    compute_overlaps_with(g, args, true)
}

fn compute_overlaps_with(g: &Graph, args: &OverlapArgs, jsc: bool) -> R<V> {
    let scope = parse_one(args.scope.as_ref(), &SCOPES).unwrap_or("all");
    let filters = Filters {
        categories: parse_categories(args.category.as_ref()),
        severity: parse_one(args.severity.as_ref(), &SEVERITIES),
        min_area: js_max(0.0, {
            let n = number(args.min_area);
            if n.is_finite() { n } else { 0.0 }
        }),
        min_ratio: js_max(
            0.0,
            js_min(1.0, {
                let n = number(args.min_ratio);
                if n.is_finite() { n } else { 0.0 }
            }),
        ),
    };
    let explicit_id = args.page_id.as_ref().map(|p| js_trim(&p.0).to_vec());
    let explicit_name = args.page.as_ref().map(|p| js_trim(&p.0).to_vec());
    let page_id: Option<JsString> = match (&explicit_id, &explicit_name) {
        (Some(id), _) if !id.is_empty() => Some(JsString(id.clone())),
        (_, Some(n)) if !n.is_empty() => g
            .get_pages(false)
            .into_iter()
            .find(|p| g.node(p).is_some_and(|page| name(page) == *n)),
        _ => g.get_pages(false).into_iter().next(),
    };
    let Some(page_id) = page_id else {
        return Ok(result(Vec::new(), 0, 0, &[]));
    };
    // `filterNodes(graph, { ...args, page_id })`.
    let page_filter = JsString(js_trim(&page_id.0).to_vec());
    let page_filter = (!page_filter.0.is_empty()).then_some(page_filter);
    let types = parse_node_types(args.type_.as_ref());
    let mut candidates: Vec<&SceneNode> = Vec::new();
    let mut total = 0usize;
    for node in g.nodes() {
        if kind(node) == "CANVAS" {
            continue;
        }
        if let Some(page) = &page_filter
            && find_page_id(g, node).as_ref() != Some(page)
        {
            continue;
        }
        total += 1;
        if args.include_hidden != Some(true) && effectively(g, node, |n| !flag(&n.visible)) {
            continue;
        }
        if args.include_locked != Some(true) && effectively(g, node, |n| flag(&n.locked)) {
            continue;
        }
        let absolute = node
            .layout_positioning
            .value()
            .is_some_and(|p| p.as_str() == "ABSOLUTE");
        if args.include_absolute != Some(true) && absolute {
            continue;
        }
        if types
            .as_ref()
            .is_some_and(|t| !t.iter().any(|t| t == kind(node)))
        {
            continue;
        }
        candidates.push(node);
    }
    // `buildBoundsCache`.
    let mut cache: HashMap<JsString, (VisualBounds, f64)> = HashMap::new();
    let mut entries: Vec<(&SceneNode, VisualBounds, f64)> = Vec::new();
    for node in &candidates {
        let id = id_of(node);
        if let Some(&(b, a)) = cache.get(&id) {
            entries.push((node, b, a));
            continue;
        }
        let (b, a) = node_bounds(node, g, jsc)?;
        if a.is_nan() || a <= 0.0 {
            continue;
        }
        cache.insert(id, (b, a));
        entries.push((node, b, a));
    }
    let mut items: Vec<Item> = Vec::new();
    // `collectParentOverflows`.
    for child in &candidates {
        let Some(parent) = up(g, child) else { continue };
        if kind(parent) == "CANVAS" {
            continue;
        }
        let Some(&(child_bounds, child_area)) = cache.get(&id_of(child)) else {
            continue;
        };
        if child_area.is_nan() || child_area <= 0.0 {
            continue;
        }
        let parent_id = id_of(parent);
        let parent_bounds = match cache.get(&parent_id) {
            Some(&(b, _)) => b,
            None => {
                let (b, a) = node_bounds(parent, g, jsc)?;
                if a.is_nan() || a <= 0.0 {
                    continue;
                }
                cache.insert(parent_id, (b, a));
                b
            }
        };
        if let Some(item) = parent_overflow(child, &child_bounds, parent, &parent_bounds)
            && (scope == "all" || scope == "inside-parent")
            && passes(&item, &filters)
        {
            items.push(item);
        }
    }
    // `collectSiblingOverlaps`.
    entries.sort_by(|a, b| {
        (a.1.min_x - b.1.min_x)
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for i in 0..entries.len() {
        let (node_a, bounds_a, area_a) = entries[i];
        if area_a.is_nan() || area_a <= 0.0 {
            continue;
        }
        for &(node_b, bounds_b, _) in &entries[i + 1..] {
            if bounds_b.min_x > bounds_a.max_x {
                break;
            }
            if bounds_b.max_y <= bounds_a.min_y || bounds_b.min_y >= bounds_a.max_y {
                continue;
            }
            let rel = pair_relationship(node_a, node_b, g);
            if !rel.neither || !matches_scope(&rel, scope) {
                continue;
            }
            if let Some(item) = sibling_overlap(node_a, &bounds_a, node_b, &bounds_b, g)
                && passes(&item, &filters)
            {
                items.push(item);
            }
        }
    }
    // `orderBy(overlaps, [severity, area], ['desc', 'desc'])`.
    let mut sorted: Vec<&Item> = items.iter().collect();
    sorted.sort_by(|a, b| {
        let rank = severity_rank(b.severity).partial_cmp(&severity_rank(a.severity));
        match rank {
            Some(std::cmp::Ordering::Equal) | None => b
                .area
                .partial_cmp(&a.area)
                .unwrap_or(std::cmp::Ordering::Equal),
            Some(order) => order,
        }
    });
    let limit = js_max(0.0, {
        let n = number(args.limit);
        if n.is_finite() { n } else { 100.0 }
    });
    // `slice(0, limit)` truncates the end.
    let take = if limit >= sorted.len() as f64 {
        sorted.len()
    } else {
        limit.trunc() as usize
    };
    let trimmed = fit_to_budget(&sorted[..take]);
    Ok(result(trimmed, total, candidates.len(), &sorted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_as_js() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert!(js_round(-0.4).is_sign_negative());
        assert_eq!(js_round(0.499_999_999_999_999_94), 0.0);
    }

    #[test]
    fn clips_a_square() {
        let clip = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let out = clip_polygon(
            vec![(5.0, 5.0), (20.0, 5.0), (20.0, 20.0), (5.0, 20.0)],
            &clip,
        );
        let b = aabb(&out.unwrap_or_default());
        assert_eq!((b.min_x, b.max_x, b.max_y), (5.0, 10.0, 10.0));
    }
}
