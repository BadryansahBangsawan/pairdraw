//! Hit testing (`hit-test.ts` and `hit-test/`, slice S2): which layer a click, a marquee or a
//! drop lands on. Walks read the absolute-position cache and fill it, as the TS walks do through
//! `graph.getAbsolutePosition`, so they take `&mut Graph`.

use std::collections::HashMap;

use ferrigura_jsmath::node::hypot;
use indexmap::IndexSet;

use super::coordinate::{Bounds, Spatial, axis_aligned_bounds_at, js_max, js_min};
use super::draw_order::drawn_child_ids;
use super::geometry::{compute_bounds, geometry_blob_polylines, polygon_vertices};
use super::values::{bool_truthy, num};
use super::{Graph, GraphResult, kind_of, truthy_id};
use crate::matrix::{Mat3, invert, map_point, multiply};
use crate::types::{Color, Field, GradientStop, JsString, SceneNode, Vector};

use super::coordinate::node_local_matrix;

type TransformCache = HashMap<JsString, bool>;

const CONTAINER_TYPES: [&str; 7] = [
    "CANVAS",
    "FRAME",
    "GROUP",
    "SECTION",
    "COMPONENT",
    "COMPONENT_SET",
    "INSTANCE",
];
/// `DEGENERATE_AXIS_SLOP` (hit-test/geometry.ts:13).
const DEGENERATE_AXIS_SLOP: f64 = 4.0;
/// `CONNECTOR_HIT_SLOP` and `CURVE_SAMPLES` (connectors/hit.ts:10).
const CONNECTOR_HIT_SLOP: f64 = 4.0;
const CURVE_SAMPLES: u32 = 24;
const STACK_OVERFLOW: &str = "RangeError: Maximum call stack size exceeded";
const UNDEFINED_X: &str = "TypeError: Cannot read properties of undefined (reading 'x')";

fn is_container(node: &SceneNode) -> bool {
    CONTAINER_TYPES.contains(&kind_of(node))
}

fn key(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn child_ids(node: &SceneNode) -> &[JsString] {
    node.child_ids.value().map_or(&[], Vec::as_slice)
}

fn is_none_layout(node: &SceneNode) -> bool {
    node.layout_mode
        .value()
        .is_some_and(|m| m.as_str() == "NONE")
}

/// What a paint shows (`isHitPaint`, hit-test/paint.ts:9), for fills and strokes alike.
fn is_hit_paint(
    visible: bool,
    opacity: f64,
    kind: &str,
    color: &Color,
    stops: &Field<Vec<GradientStop>>,
) -> bool {
    if !visible || opacity.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return false;
    }
    match kind {
        "SOLID" => color.a > 0.0,
        "GRADIENT_LINEAR" | "GRADIENT_RADIAL" | "GRADIENT_ANGULAR" | "GRADIENT_DIAMOND" => stops
            .value()
            .is_some_and(|s| s.iter().any(|stop| stop.color.a > 0.0)),
        _ => true,
    }
}

/// `showsPaint(node)` (hit-test/paint.ts:22).
pub fn shows_paint(node: &SceneNode) -> bool {
    let fills = node.fills.value().map_or(&[][..], Vec::as_slice);
    let strokes = node.strokes.value().map_or(&[][..], Vec::as_slice);
    fills.iter().any(|f| {
        is_hit_paint(
            f.visible,
            f.opacity,
            f.type_.as_str(),
            &f.color,
            &f.gradient_stops,
        )
    }) || strokes.iter().any(|s| {
        is_hit_paint(
            s.visible,
            s.opacity,
            s.type_.as_str(),
            &s.color,
            &s.gradient_stops,
        )
    })
}

fn is_visible_mask(node: Option<&SceneNode>) -> bool {
    node.is_some_and(|n| bool_truthy(&n.visible) && bool_truthy(&n.is_mask))
}

/// `clippingMasks(graph, childIds)` (hit-test/masks.ts:15), as mask ids per child.
fn clipping_masks_in(s: &Spatial<'_>, ids: &[JsString]) -> Vec<Vec<JsString>> {
    let children: Vec<Option<&SceneNode>> = ids.iter().map(|id| s.node(id)).collect();
    if !children.iter().any(|c| is_visible_mask(*c)) {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut run: Vec<JsString> = Vec::new();
    let mut previous_was_mask = false;
    for child in children {
        if let Some(mask) = child.filter(|c| is_visible_mask(Some(c))) {
            if !previous_was_mask {
                run.clear();
            }
            run.push(key(mask));
            previous_was_mask = true;
            result.push(Vec::new());
            continue;
        }
        previous_was_mask = false;
        result.push(run.clone());
    }
    result
}

/// The walk's options: `deep`, `pad`, `locked` and `instanceBodies` of `hitTestChildren`.
#[derive(Clone, Copy)]
struct Opts {
    deep: bool,
    pad: f64,
    locked: bool,
    instance_bodies: bool,
}

fn rotation_not_zero(node: &SceneNode) -> bool {
    match node.rotation.value() {
        Some(r) => *r != 0.0,
        None => true,
    }
}

fn mask_corner_radii(mask: &SceneNode) -> [f64; 4] {
    if bool_truthy(&mask.independent_corners) {
        return [
            js_max(0.0, num(&mask.top_left_radius)),
            js_max(0.0, num(&mask.top_right_radius)),
            js_max(0.0, num(&mask.bottom_right_radius)),
            js_max(0.0, num(&mask.bottom_left_radius)),
        ];
    }
    let r = js_max(0.0, num(&mask.corner_radius));
    [r, r, r, r]
}

fn has_corner_radius(mask: &SceneNode) -> bool {
    if bool_truthy(&mask.independent_corners) {
        return num(&mask.top_left_radius) > 0.0
            || num(&mask.top_right_radius) > 0.0
            || num(&mask.bottom_right_radius) > 0.0
            || num(&mask.bottom_left_radius) > 0.0;
    }
    num(&mask.corner_radius) > 0.0
}

/// `scaleCornerRadii` (hit-test/geometry.ts:96).
fn scale_corner_radii(width: f64, height: f64, radii: [f64; 4]) -> [f64; 4] {
    let [tl, tr, br, bl] = radii;
    let fit = |sum: f64, side: f64| if sum > side { side / sum } else { 1.0 };
    let scale = [
        fit(tl + tr, width),
        fit(bl + br, width),
        fit(tl + bl, height),
        fit(tr + br, height),
    ]
    .into_iter()
    .fold(1.0, js_min);
    [tl * scale, tr * scale, br * scale, bl * scale]
}

/// `roundedRectContains` (hit-test/geometry.ts:114).
fn rounded_rect_contains(p: (f64, f64), width: f64, height: f64, radii: [f64; 4]) -> bool {
    let (x, y) = p;
    if x < 0.0 || y < 0.0 || x > width || y > height {
        return false;
    }
    let [tl, tr, br, bl] = scale_corner_radii(width, height, radii);
    if tl > 0.0 && x < tl && y < tl {
        return hypot(x - tl, y - tl) <= tl;
    }
    if tr > 0.0 && x > width - tr && y < tr {
        return hypot(x - (width - tr), y - tr) <= tr;
    }
    if br > 0.0 && x > width - br && y > height - br {
        return hypot(x - (width - br), y - (height - br)) <= br;
    }
    if bl > 0.0 && x < bl && y > height - bl {
        return hypot(x - bl, y - (height - bl)) <= bl;
    }
    true
}

/// `insidePolyline` (hit-test/geometry.ts:136), even-odd.
fn inside_polyline(polyline: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut inside = false;
    let n = polyline.len();
    for i in 0..n {
        let a = polyline[i];
        let b = polyline[if i == 0 { n - 1 } else { i - 1 }];
        if (a.1 > y) == (b.1 > y) {
            continue;
        }
        if x < ((b.0 - a.0) * (y - a.1)) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

fn distance_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared == 0.0 {
        0.0
    } else {
        js_max(
            0.0,
            js_min(1.0, ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_squared),
        )
    };
    hypot(p.0 - (a.0 + t * dx), p.1 - (a.1 + t * dy))
}

/// `pointAt(piece, t)` of a curved piece (connectors/pieces.ts:46).
fn curve_point(a: (f64, f64), b: (f64, f64), h0: &Vector, h1: &Vector, t: f64) -> (f64, f64) {
    let (c1, c2) = ((a.0 + h0.x, a.1 + h0.y), (b.0 + h1.x, b.1 + h1.y));
    let u = 1.0 - t;
    (
        u * u * u * a.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * b.0,
        u * u * u * a.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * b.1,
    )
}

/// `rectsTouch` and `rectOverlap` (hit-test.ts:406).
fn rects_touch(a: &Bounds, b: &Bounds) -> bool {
    a.x + a.width > b.x && a.x < b.x + b.width && a.y + a.height > b.y && a.y < b.y + b.height
}

fn rect_overlap(a: &Bounds, b: &Bounds) -> Option<Bounds> {
    if !rects_touch(a, b) {
        return None;
    }
    let x = js_max(a.x, b.x);
    let y = js_max(a.y, b.y);
    Some(Bounds {
        x,
        y,
        width: js_min(a.x + a.width, b.x + b.width) - x,
        height: js_min(a.y + a.height, b.y + b.height) - y,
    })
}

/// Which layers take a drop (`DropRules`, hit-test/drop.ts:8).
struct DropRules<'r> {
    component_sets: Option<&'r IndexSet<JsString>>,
}

impl DropRules<'_> {
    fn takes(&self, node: &SceneNode) -> bool {
        let kind = kind_of(node);
        match self.component_sets {
            None => matches!(kind, "FRAME" | "SECTION" | "COMPONENT" | "INSTANCE"),
            Some(sets) => {
                matches!(kind, "FRAME" | "SECTION" | "INSTANCE")
                    || (kind == "COMPONENT_SET" && sets.contains(&key(node)))
            }
        }
    }

    fn passes_through(&self, node: &SceneNode) -> bool {
        let kind = kind_of(node);
        kind == "GROUP" || (self.component_sets.is_none() && kind == "COMPONENT_SET")
    }
}

impl<'a> Spatial<'a> {
    /// `hasTransformedAncestor` (hit-test/geometry.ts:15); a parent cycle with nothing turned on
    /// it recurses until the stack runs out, as in TS.
    fn has_transformed_ancestor(
        &self,
        node: &SceneNode,
        cache: &mut TransformCache,
    ) -> GraphResult<bool> {
        let mut chain: Vec<&SceneNode> = Vec::new();
        let mut current = Some(node);
        let mut result = false;
        while let Some(n) = current {
            if let Some(cached) = cache.get(&key(n)) {
                result = *cached;
                break;
            }
            if rotation_not_zero(n) || bool_truthy(&n.flip_x) || bool_truthy(&n.flip_y) {
                cache.insert(key(n), true);
                result = true;
                break;
            }
            if chain.iter().any(|c: &&SceneNode| std::ptr::eq(*c, n)) {
                return Err(STACK_OVERFLOW.into());
            }
            chain.push(n);
            current = truthy_id(&n.parent_id).and_then(|id| self.node(id));
        }
        for n in chain.iter().rev() {
            cache.insert(key(n), result);
        }
        Ok(result)
    }

    /// `localPoint` (hit-test/geometry.ts:36).
    fn local_point(
        &mut self,
        px: f64,
        py: f64,
        node: &SceneNode,
        cache: &mut TransformCache,
    ) -> GraphResult<Option<(f64, f64)>> {
        if !self.has_transformed_ancestor(node, cache)? {
            let (x, y) = self.absolute_position(&key(node));
            return Ok(Some((px - x, py - y)));
        }
        Ok(invert(&self.world_matrix(node)).map(|inv| map_point(&inv, px, py)))
    }

    /// `containsPoint` (hit-test/geometry.ts:54).
    fn contains_point(
        &mut self,
        px: f64,
        py: f64,
        node: &SceneNode,
        cache: &mut TransformCache,
        pad: f64,
    ) -> GraphResult<bool> {
        let Some((x, y)) = self.local_point(px, py, node, cache)? else {
            return Ok(false);
        };
        let (w, h) = (num(&node.width), num(&node.height));
        let pad_x = if w > 0.0 {
            pad
        } else {
            js_max(pad, DEGENERATE_AXIS_SLOP)
        };
        let pad_y = if h > 0.0 {
            pad
        } else {
            js_max(pad, DEGENERATE_AXIS_SLOP)
        };
        Ok(x >= -pad_x && x <= w + pad_x && y >= -pad_y && y <= h + pad_y)
    }

    /// `maskContainsPoint` (hit-test/geometry.ts:151).
    fn mask_contains_point(
        &mut self,
        px: f64,
        py: f64,
        mask: &SceneNode,
        cache: &mut TransformCache,
    ) -> GraphResult<bool> {
        let kind = kind_of(mask);
        let (w, h) = (num(&mask.width), num(&mask.height));
        let sized = w > 0.0 && h > 0.0;
        let rounded =
            matches!(kind, "RECTANGLE" | "ROUNDED_RECTANGLE") && sized && has_corner_radius(mask);
        let polygon = matches!(kind, "POLYGON" | "STAR") && sized;
        let geometry = mask.fill_geometry.value().map_or(&[][..], Vec::as_slice);
        let outlined = (kind == "ELLIPSE" && sized)
            || rounded
            || polygon
            || (kind == "VECTOR" && !geometry.is_empty());
        if !outlined {
            return self.contains_point(px, py, mask, cache, 0.0);
        }
        let Some(local) = self.local_point(px, py, mask, cache)? else {
            return Ok(false);
        };
        if kind == "ELLIPSE" {
            let (rx, ry) = (w / 2.0, h / 2.0);
            let dx = (local.0 - rx) / rx;
            let dy = (local.1 - ry) / ry;
            return Ok(dx * dx + dy * dy <= 1.0);
        }
        if rounded {
            return Ok(rounded_rect_contains(local, w, h, mask_corner_radii(mask)));
        }
        if polygon {
            return Ok(inside_polyline(&polygon_vertices(mask), local.0, local.1));
        }
        Ok(geometry_blob_polylines(geometry)
            .iter()
            .any(|points| inside_polyline(points, local.0, local.1)))
    }

    /// `isMaskedOut` (hit-test/masks.ts:35).
    fn is_masked_out(
        &mut self,
        px: f64,
        py: f64,
        masks: Option<&[JsString]>,
        cache: &mut TransformCache,
    ) -> GraphResult<bool> {
        let Some(masks) = masks else {
            return Ok(false);
        };
        if masks.is_empty() {
            return Ok(false);
        }
        for id in masks {
            if let Some(mask) = self.node(id)
                && self.mask_contains_point(px, py, mask, cache)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `hitsConnectorLine` (connectors/hit.ts:31).
    fn hits_connector_line(
        &self,
        connector: &SceneNode,
        px: f64,
        py: f64,
        pad: f64,
    ) -> GraphResult<bool> {
        let children: Vec<&SceneNode> = child_ids(connector)
            .iter()
            .filter_map(|id| self.node(id))
            .collect();
        let [line, _, label] = children[..] else {
            return Ok(false);
        };
        if kind_of(line) != "VECTOR" || kind_of(label) != "TEXT" {
            return Ok(false);
        }
        let Some(Some(network)) = line.vector_network.value() else {
            return Ok(false);
        };
        let Some(inverse) = invert(&self.world_matrix(line)) else {
            return Ok(false);
        };
        let point = map_point(&inverse, px, py);
        let weight = match line.strokes.value().and_then(|s| s.first()) {
            Some(stroke) => stroke.weight,
            None => num(&line.stroke_weight),
        };
        let reach = weight / 2.0 + CONNECTOR_HIT_SLOP + pad;
        let vertex = |index: f64| -> GraphResult<(f64, f64)> {
            if index >= 0.0 && index.fract() == 0.0 {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a whole non-negative index"
                )]
                if let Some(v) = network.vertices.get(index as usize) {
                    return Ok((v.x, v.y));
                }
            }
            Err(UNDEFINED_X.into())
        };
        for segment in &network.segments {
            let (h0, h1) = (&segment.tangent_start, &segment.tangent_end);
            let straight = h0.x == 0.0 && h0.y == 0.0 && h1.x == 0.0 && h1.y == 0.0;
            let to = vertex(segment.end);
            let from = vertex(segment.start);
            let (from, to) = (from?, to?);
            if straight {
                if distance_to_segment(point, from, to) <= reach {
                    return Ok(true);
                }
                continue;
            }
            let mut previous = from;
            for step in 1..=CURVE_SAMPLES {
                let current =
                    curve_point(from, to, h0, h1, f64::from(step) / f64::from(CURVE_SAMPLES));
                if distance_to_segment(point, previous, current) <= reach {
                    return Ok(true);
                }
                previous = current;
            }
        }
        Ok(false)
    }

    fn is_top_level(&self, node: &SceneNode) -> bool {
        truthy_id(&node.parent_id)
            .and_then(|id| self.node(id))
            .is_some_and(|p| matches!(kind_of(p), "CANVAS" | "SECTION"))
    }

    /// `ownsItsEmptyArea` (hit-test.ts:52).
    fn owns_its_empty_area(&self, node: &SceneNode) -> bool {
        kind_of(node) == "FRAME" && !is_none_layout(node) && self.is_top_level(node)
    }

    /// `takesEmptyArea` (hit-test.ts:31).
    fn takes_empty_area(&self, node: &SceneNode, instance_bodies: bool) -> bool {
        let kind = kind_of(node);
        if kind == "COMPONENT"
            || kind == "SLICE"
            || shows_paint(node)
            || self.owns_its_empty_area(node)
        {
            return true;
        }
        instance_bodies && kind == "INSTANCE"
    }

    /// `opensByItself` (hit-test.ts:258).
    fn opens_by_itself(&self, node: &SceneNode) -> bool {
        let kind = kind_of(node);
        if kind == "COMPONENT_SET" {
            return true;
        }
        if child_ids(node).is_empty() {
            return false;
        }
        if kind == "SECTION" {
            return true;
        }
        kind == "FRAME" && self.is_top_level(node)
    }

    /// `takesClick` (hit-test.ts:139).
    fn takes_click(
        &mut self,
        px: f64,
        py: f64,
        child: Option<&SceneNode>,
        mask: Option<&[JsString]>,
        locked: bool,
        cache: &mut TransformCache,
    ) -> GraphResult<bool> {
        let Some(child) = child else {
            return Ok(false);
        };
        if bool_truthy(&child.internal_only)
            || !bool_truthy(&child.visible)
            || (bool_truthy(&child.locked) && !locked)
        {
            return Ok(false);
        }
        Ok(!self.is_masked_out(px, py, mask, cache)?)
    }

    /// `standIn` (hit-test.ts:125).
    fn stand_in(container: &SceneNode, hit: JsString, deep: bool) -> JsString {
        if bool_truthy(&container.locked) || !deep {
            key(container)
        } else {
            hit
        }
    }

    /// `hitTestContainer` (hit-test.ts:62).
    fn container(
        &mut self,
        px: f64,
        py: f64,
        child: &'a SceneNode,
        o: Opts,
        cache: &mut TransformCache,
        opaque: bool,
    ) -> GraphResult<Option<JsString>> {
        let id = key(child);
        if opaque {
            if !self.contains_point(px, py, child, cache, 0.0)? {
                return Ok(None);
            }
            if self.children(px, py, &id, o, cache)?.is_some() {
                return Ok(Some(id));
            }
            return Ok(self
                .takes_empty_area(child, o.instance_bodies)
                .then_some(id));
        }
        if kind_of(child) == "GROUP" {
            if !self.contains_point(px, py, child, cache, o.pad)? {
                return Ok(None);
            }
            if let Some(hit) = self.children(px, py, &id, o, cache)? {
                return Ok(Some(Self::stand_in(child, hit, o.deep)));
            }
            return Ok(self
                .contains_point(px, py, child, cache, 0.0)?
                .then_some(id));
        }
        if let Some(hit) = self.children(px, py, &id, o, cache)? {
            return Ok(Some(Self::stand_in(child, hit, true)));
        }
        if self.contains_point(px, py, child, cache, 0.0)?
            && self.takes_empty_area(child, o.instance_bodies)
        {
            return Ok(Some(id));
        }
        Ok(None)
    }

    /// `hitTestChildren` (hit-test.ts:151).
    fn children(
        &mut self,
        px: f64,
        py: f64,
        parent_id: &JsString,
        o: Opts,
        cache: &mut TransformCache,
    ) -> GraphResult<Option<JsString>> {
        let Some(parent) = self.node(parent_id) else {
            return Ok(None);
        };
        if bool_truthy(&parent.clips_content) && !self.contains_point(px, py, parent, cache, 0.0)? {
            return Ok(None);
        }
        let drawn = drawn_child_ids(parent);
        let masks = clipping_masks_in(self, &drawn);
        for (i, child_id) in drawn.iter().enumerate().rev() {
            let child = self.node(child_id);
            let mask = masks.get(i).map(Vec::as_slice);
            if !self.takes_click(px, py, child, mask, o.locked, cache)? {
                continue;
            }
            let Some(child) = child else { continue };
            let kind = kind_of(child);
            if is_container(child) {
                let opaque = matches!(kind, "COMPONENT" | "INSTANCE") && !o.deep;
                if let Some(hit) = self.container(px, py, child, o, cache, opaque)? {
                    return Ok(Some(hit));
                }
                continue;
            }
            if kind == "CONNECTOR" {
                if self.hits_connector_line(child, px, py, o.pad)? {
                    return Ok(Some(key(child)));
                }
                continue;
            }
            if self.contains_point(px, py, child, cache, o.pad)? {
                return Ok(Some(key(child)));
            }
        }
        Ok(None)
    }

    /// `frameChildAt` (hit-test.ts:272).
    fn frame_child_at(
        &mut self,
        container: &SceneNode,
        px: f64,
        py: f64,
        locked: bool,
    ) -> GraphResult<Option<JsString>> {
        let mut cache = TransformCache::new();
        let drawn = drawn_child_ids(container);
        let masks = clipping_masks_in(self, &drawn);
        for (i, child_id) in drawn.iter().enumerate().rev() {
            let Some(child) = self.node(child_id).filter(|c| kind_of(c) == "FRAME") else {
                continue;
            };
            let mask = masks.get(i).map(Vec::as_slice);
            if !self.takes_click(px, py, Some(child), mask, locked, &mut cache)? {
                continue;
            }
            if self.opens_by_itself(child) && !self.owns_its_empty_area(child) {
                continue;
            }
            if self.contains_point(px, py, child, &mut cache, 0.0)? {
                return Ok(Some(key(child)));
            }
        }
        Ok(None)
    }

    /// `openedBySelection` (hit-test.ts:299).
    fn opened_by_selection(&self, selected: &[JsString], scope: &JsString) -> IndexSet<JsString> {
        let mut ancestors = IndexSet::new();
        for id in selected {
            let node = self.node(id);
            if let Some(n) = node
                && !child_ids(n).is_empty()
                && !matches!(kind_of(n), "GROUP" | "BOOLEAN_OPERATION")
            {
                ancestors.insert(id.clone());
            }
            let mut parent = node.and_then(|n| truthy_id(&n.parent_id)).cloned();
            while let Some(p) = parent {
                if &p == scope || ancestors.contains(&p) {
                    break;
                }
                parent = self.node(&p).and_then(|n| truthy_id(&n.parent_id)).cloned();
                ancestors.insert(p);
            }
        }
        ancestors
    }

    /// The chain from below `scope` down to `deepest` (hit-test.ts:342).
    fn chain_to(&self, deepest: &JsString, scope: &JsString) -> Vec<&'a SceneNode> {
        let mut chain: Vec<&'a SceneNode> = Vec::new();
        let mut node = self.node(deepest);
        while let Some(n) = node {
            if n.id.value() == Some(scope) || chain.iter().any(|c: &&SceneNode| std::ptr::eq(*c, n))
            {
                break;
            }
            chain.push(n);
            node = truthy_id(&n.parent_id).and_then(|id| self.node(id));
        }
        chain.reverse();
        chain
    }

    /// `selectsByOwnArea` (hit-test.ts:428).
    fn selects_by_own_area(&self, node: &SceneNode) -> bool {
        if kind_of(node) == "GROUP" || self.owns_its_empty_area(node) {
            return true;
        }
        shows_paint(node) && !self.opens_by_itself(node)
    }

    /// `collectDeepestInRect` (hit-test.ts:458).
    fn collect_deepest_in_rect(
        &self,
        parent: &SceneNode,
        parent_world: &Mat3,
        rect: &Bounds,
        hits: &mut Vec<JsString>,
    ) {
        let area = if bool_truthy(&parent.clips_content) && kind_of(parent) != "CANVAS" {
            rect_overlap(rect, &axis_aligned_bounds_at(parent, parent_world))
        } else {
            Some(*rect)
        };
        let Some(area) = area else { return };
        let drawn = drawn_child_ids(parent);
        let masks = clipping_masks_in(self, &drawn);
        let mut mask_bounds: HashMap<JsString, Bounds> = HashMap::new();
        for (i, child_id) in drawn.iter().enumerate() {
            let Some(child) = self.node(child_id) else {
                continue;
            };
            if bool_truthy(&child.internal_only)
                || !bool_truthy(&child.visible)
                || bool_truthy(&child.locked)
            {
                continue;
            }
            let child_area = match masks.get(i).filter(|m| !m.is_empty()) {
                None => Some(area),
                Some(run) => {
                    let mut overlaps = Vec::new();
                    for mask_id in run {
                        let Some(mask) = self.node(mask_id) else {
                            continue;
                        };
                        let bounds = *mask_bounds.entry(key(mask)).or_insert_with(|| {
                            let world = multiply(parent_world, &node_local_matrix(mask));
                            axis_aligned_bounds_at(mask, &world)
                        });
                        if let Some(overlap) = rect_overlap(&area, &bounds) {
                            overlaps.push(overlap);
                        }
                    }
                    (!overlaps.is_empty()).then(|| compute_bounds(&overlaps))
                }
            };
            let Some(child_area) = child_area else {
                continue;
            };
            let world = multiply(parent_world, &node_local_matrix(child));
            let touches = rects_touch(&child_area, &axis_aligned_bounds_at(child, &world));
            if !is_container(child) || child_ids(child).is_empty() {
                if touches {
                    hits.push(key(child));
                }
                continue;
            }
            let before = hits.len();
            self.collect_deepest_in_rect(child, &world, &child_area, hits);
            if hits.len() == before && touches && self.selects_by_own_area(child) {
                hits.push(key(child));
            }
        }
    }

    /// `dropTargetIn` (hit-test/drop.ts:34).
    fn drop_target_in(
        &mut self,
        px: f64,
        py: f64,
        parent: &'a SceneNode,
        exclude: &IndexSet<JsString>,
        rules: &DropRules<'_>,
        cache: &mut TransformCache,
    ) -> GraphResult<Option<JsString>> {
        if kind_of(parent) != "CANVAS"
            && bool_truthy(&parent.clips_content)
            && !self.contains_point(px, py, parent, cache, 0.0)?
        {
            return Ok(None);
        }
        for child_id in child_ids(parent).iter().rev() {
            if exclude.contains(child_id) {
                continue;
            }
            let Some(child) = self.node(child_id) else {
                continue;
            };
            if bool_truthy(&child.internal_only)
                || !bool_truthy(&child.visible)
                || bool_truthy(&child.locked)
            {
                continue;
            }
            let target = rules.takes(child);
            if !target && !rules.passes_through(child) {
                continue;
            }
            if let Some(deeper) = self.drop_target_in(px, py, child, exclude, rules, cache)? {
                return Ok(Some(deeper));
            }
            if target && self.contains_point(px, py, child, cache, 0.0)? {
                return Ok(Some(key(child)));
            }
        }
        Ok(None)
    }
}

impl Graph {
    /// `clippingMasks(graph, childIds)` (hit-test/masks.ts:15), as mask ids per child.
    pub fn clipping_masks(&mut self, ids: &[JsString]) -> Vec<Vec<JsString>> {
        clipping_masks_in(&self.spatial(), ids)
    }

    /// `isPointMaskedOut(graph, masks, px, py)` (hit-test/masks.ts:50); masks the graph lacks are
    /// the caller's to refuse.
    pub fn is_point_masked_out(
        &mut self,
        masks: Option<&[JsString]>,
        px: f64,
        py: f64,
    ) -> GraphResult<bool> {
        self.spatial()
            .is_masked_out(px, py, masks, &mut TransformCache::new())
    }

    /// `hitTest(graph, px, py, scopeId)` (hit-test.ts:229).
    pub fn hit_test(
        &mut self,
        px: f64,
        py: f64,
        scope: Option<&JsString>,
    ) -> GraphResult<Option<JsString>> {
        let scope = scope.cloned().unwrap_or_else(|| self.root_id.clone());
        let o = Opts {
            deep: false,
            pad: 0.0,
            locked: false,
            instance_bodies: true,
        };
        self.spatial()
            .children(px, py, &scope, o, &mut TransformCache::new())
    }

    /// `hitTestDeep(graph, px, py, scopeId, pad)` (hit-test.ts:239).
    pub fn hit_test_deep(
        &mut self,
        px: f64,
        py: f64,
        scope: Option<&JsString>,
        pad: f64,
    ) -> GraphResult<Option<JsString>> {
        let scope = scope.cloned().unwrap_or_else(|| self.root_id.clone());
        let o = Opts {
            deep: true,
            pad,
            locked: false,
            instance_bodies: false,
        };
        self.spatial()
            .children(px, py, &scope, o, &mut TransformCache::new())
    }

    /// `hitTestSelectable(graph, px, py, scopeId, selectedIds, pad, locked)` (hit-test.ts:324).
    pub fn hit_test_selectable(
        &mut self,
        px: f64,
        py: f64,
        scope: &JsString,
        selected: &[JsString],
        pad: f64,
        locked: bool,
    ) -> GraphResult<Option<JsString>> {
        let mut s = self.spatial();
        let o = Opts {
            deep: true,
            pad,
            locked,
            instance_bodies: true,
        };
        let Some(deepest) = s.children(px, py, scope, o, &mut TransformCache::new())? else {
            return match s.node(scope) {
                Some(scope_node) => s.frame_child_at(scope_node, px, py, locked),
                None => Ok(None),
            };
        };
        let chain = s.chain_to(&deepest, scope);
        let opened = s.opened_by_selection(selected, scope);
        for node in &chain {
            if bool_truthy(&node.locked) {
                return Ok(Some(key(node)));
            }
            if !opened.contains(&key(node)) && !s.opens_by_itself(node) {
                return Ok(Some(key(node)));
            }
        }
        let Some(last) = chain.last() else {
            return Ok(None);
        };
        if let Some(frame) = s.frame_child_at(last, px, py, locked)? {
            return Ok(Some(frame));
        }
        if s.owns_its_empty_area(last) {
            return Ok(Some(key(last)));
        }
        Ok((opened.contains(&key(last)) && !s.opens_by_itself(last)).then(|| key(last)))
    }

    /// `isOpenContainer(graph, nodeId)` (hit-test.ts:362).
    pub fn is_open_container(&mut self, id: &JsString) -> bool {
        let s = self.spatial();
        s.node(id).is_some_and(|n| s.opens_by_itself(n))
    }

    /// `hitTestOpenContainer(graph, px, py, scopeId)` (hit-test.ts:371).
    pub fn hit_test_open_container(
        &mut self,
        px: f64,
        py: f64,
        scope: &JsString,
    ) -> GraphResult<Option<JsString>> {
        let mut s = self.spatial();
        let o = Opts {
            deep: true,
            pad: 0.0,
            locked: false,
            instance_bodies: false,
        };
        let deepest = s.children(px, py, scope, o, &mut TransformCache::new())?;
        let mut node = deepest.as_ref().and_then(|id| s.node(id));
        let mut seen: Vec<&SceneNode> = Vec::new();
        while let Some(n) = node {
            if n.id.value() == Some(scope) || seen.iter().any(|c| std::ptr::eq(*c, n)) {
                break;
            }
            if !s.opens_by_itself(n) || s.owns_its_empty_area(n) {
                return Ok(None);
            }
            seen.push(n);
            node = truthy_id(&n.parent_id).and_then(|id| s.node(id));
        }
        Ok(deepest)
    }

    /// `hitTestDeepInRect(graph, rect, scopeId)` (hit-test.ts:476).
    pub fn hit_test_deep_in_rect(&mut self, rect: &Bounds, scope: &JsString) -> Vec<JsString> {
        let s = self.spatial();
        let Some(scope) = s.node(scope) else {
            return Vec::new();
        };
        let mut hits = Vec::new();
        s.collect_deepest_in_rect(scope, &s.world_matrix(scope), rect, &mut hits);
        hits
    }

    /// `isPointInNode(graph, nodeId, px, py)` (hit-test.ts:485).
    pub fn is_point_in_node(&mut self, id: &JsString, px: f64, py: f64) -> GraphResult<bool> {
        let mut s = self.spatial();
        match s.node(id) {
            Some(node) => s.contains_point(px, py, node, &mut TransformCache::new(), 0.0),
            None => Ok(false),
        }
    }

    /// `hitTestDropTarget(graph, px, py, excludeIds, scopeId, { componentSetIds })`
    /// (hit-test/drop.ts:79).
    pub fn hit_test_drop_target(
        &mut self,
        px: f64,
        py: f64,
        exclude: &IndexSet<JsString>,
        scope: Option<&JsString>,
        component_sets: Option<&IndexSet<JsString>>,
    ) -> GraphResult<Option<JsString>> {
        let scope = scope.cloned().unwrap_or_else(|| self.root_id.clone());
        let mut s = self.spatial();
        let Some(scope) = s.node(&scope) else {
            return Ok(None);
        };
        let rules = DropRules { component_sets };
        s.drop_target_in(px, py, scope, exclude, &rules, &mut TransformCache::new())
    }
}
