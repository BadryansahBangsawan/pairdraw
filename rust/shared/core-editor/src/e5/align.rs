//! `alignment.ts`, `alignment/flip-rotate.ts`, `alignment/tidy.ts`: align, distribute, spacing,
//! tidy, pack, flip and rotate, each with its undo step.
//! (`alignment/arrange.ts`'s ELK arrangement is in `arrange.rs`, on `core-arrange`.)

use std::cmp::Ordering;
use std::rc::Rc;

use indexmap::IndexMap;
use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::components::locale_compare;
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodeField, Slot};
use sg_script::encode::{enc_num, enc_str};

use crate::layout::{flag, num};
use crate::{Act, Editor, R, patch};

type Positions = IndexMap<JsString, (f64, f64)>;

fn run(act: Act) -> Program<Act> {
    Program::Run(act)
}

/// `computeAlignTarget(min, max, size, align)` (alignment.ts:20).
fn align_target(min: f64, max: f64, size: f64, align: &str) -> f64 {
    match align {
        "min" => min,
        "center" => (min + max) / 2.0 - size / 2.0,
        _ => max - size,
    }
}

/// `Math.max(a, b)`: NaN wins and `0` beats `-0`.
pub(super) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b || (a == b && b.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)`: NaN wins and `-0` beats `0`.
pub(super) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b || (a == b && a.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// `Array.prototype.sort(compare)` as V8 runs it. A comparator that returns NaN (a box with a
/// non-finite bound) makes the order depend on the algorithm, so under 64 items this repeats V8's
/// TimSort (one run, then binary insertion); longer lists use the stable sort.
fn js_sort<T>(items: &mut [T], mut compare: impl FnMut(&T, &T) -> f64) {
    let n = items.len();
    if n < 2 {
        return;
    }
    if n >= 64 {
        items.sort_by(|a, b| compare(a, b).partial_cmp(&0.0).unwrap_or(Ordering::Equal));
        return;
    }
    let mut run = 2;
    let descending = compare(&items[1], &items[0]) < 0.0;
    while run < n {
        let order = compare(&items[run], &items[run - 1]);
        if (descending && order >= 0.0) || (!descending && order < 0.0) {
            break;
        }
        run += 1;
    }
    if descending {
        items[..run].reverse();
    }
    for start in run..n {
        let (mut left, mut right) = (0, start);
        while left < right {
            let mid = left + ((right - left) >> 1);
            if compare(&items[start], &items[mid]) < 0.0 {
                right = mid;
            } else {
                left = mid + 1;
            }
        }
        items[left..=start].rotate_right(1);
    }
}

/// `localeCompare` of two ids as a sort order.
fn by_id(a: &JsString, b: &JsString) -> Ordering {
    locale_compare(&a.0, &b.0)
        .partial_cmp(&0.0)
        .unwrap_or(Ordering::Equal)
}

/// `delta || a.id.localeCompare(b.id)` as a comparator.
fn delta_then_id(delta: f64, a: &JsString, b: &JsString) -> Ordering {
    if delta == 0.0 || delta.is_nan() {
        by_id(a, b)
    } else if delta < 0.0 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// A layer's box on the page, by its id (`PlacedBox`).
#[derive(Clone, Debug)]
pub(super) struct PlacedBox {
    id: JsString,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    Horizontal,
    Vertical,
}

impl PlacedBox {
    fn start(&self, axis: Axis) -> f64 {
        if axis == Axis::Horizontal {
            self.x
        } else {
            self.y
        }
    }
    fn size(&self, axis: Axis) -> f64 {
        if axis == Axis::Horizontal {
            self.width
        } else {
            self.height
        }
    }
}

/// `roundHalfUp(value)` (tidy.ts:25).
fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `bands(boxes, axis)` (tidy.ts:34).
fn bands(boxes: &[PlacedBox], axis: Axis) -> Vec<Vec<PlacedBox>> {
    struct Band {
        boxes: Vec<PlacedBox>,
        min: f64,
        max: f64,
    }
    let middle = |b: &PlacedBox| b.start(axis) + b.size(axis) / 2.0;
    let mut sorted: Vec<&PlacedBox> = boxes.iter().collect();
    js_sort(&mut sorted, |a, b| middle(a) - middle(b));
    let mut result: Vec<Band> = Vec::new();
    for b in sorted {
        let m = middle(b);
        let at = result.iter().position(|c| m >= c.min && m <= c.max);
        let min = b.start(axis);
        let max = min + b.size(axis);
        match at {
            Some(i) => {
                let band = &mut result[i];
                band.boxes.push(b.clone());
                band.min = js_min(band.min, min);
                band.max = js_max(band.max, max);
            }
            None => result.push(Band {
                boxes: vec![b.clone()],
                min,
                max,
            }),
        }
    }
    result.into_iter().map(|b| b.boxes).collect()
}

/// `evenStarts(starts, sizes)` (tidy.ts:62).
fn even_starts(starts: &[f64], sizes: &[f64]) -> Vec<f64> {
    let last_index = starts.len() - 1;
    let first = starts[0];
    let last = starts[last_index];
    if last_index < 2 {
        return starts.to_vec();
    }
    let mut total = 0.0;
    for s in &sizes[..last_index] {
        total += s;
    }
    let gap = round_half_up((last - first - total) / last_index as f64);
    let mut cursor = first;
    sizes
        .iter()
        .map(|size| {
            let placed = cursor;
            cursor += size + gap;
            placed
        })
        .collect()
}

/// `gapsEven(starts, sizes)` (tidy.ts:75).
fn gaps_even(starts: &[f64], sizes: &[f64]) -> bool {
    let gaps: Vec<f64> = starts
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, v)| v - starts[i - 1] - sizes[i - 1])
        .collect();
    if gaps.len() < 2 {
        return true;
    }
    let max = gaps.iter().copied().fold(f64::NEG_INFINITY, js_max);
    let min = gaps.iter().copied().fold(f64::INFINITY, js_min);
    max - min <= 2.0
}

fn move_along(placed: &mut Positions, b: &PlacedBox, axis: Axis, value: f64) {
    let at = placed.get(&b.id).copied().unwrap_or((b.x, b.y));
    let next = if axis == Axis::Horizontal {
        (value, at.1)
    } else {
        (at.0, value)
    };
    placed.insert(b.id.clone(), next);
}

fn sorted_by_start(boxes: &[PlacedBox], axis: Axis) -> Vec<PlacedBox> {
    let mut line = boxes.to_vec();
    js_sort(&mut line, |a, b| a.start(axis) - b.start(axis));
    line
}

/// `spreadLine(boxes, axis, placed)` (tidy.ts:96).
fn spread_line(boxes: &[PlacedBox], axis: Axis, placed: &mut Positions) {
    let line = sorted_by_start(boxes, axis);
    let starts: Vec<f64> = line.iter().map(|b| b.start(axis)).collect();
    let sizes: Vec<f64> = line.iter().map(|b| b.size(axis)).collect();
    let spaced = even_starts(&starts, &sizes);
    for (i, b) in line.iter().enumerate() {
        move_along(
            placed,
            b,
            axis,
            spaced.get(i).copied().unwrap_or(b.start(axis)),
        );
    }
}

/// `alignBands(groups, axis, placed)` (tidy.ts:108).
fn align_bands(groups: &[Vec<PlacedBox>], axis: Axis, placed: &mut Positions) {
    let midranges: Vec<Option<f64>> = groups
        .iter()
        .map(|group| {
            let values: Vec<f64> = group.iter().map(|b| b.start(axis)).collect();
            let min = values.iter().copied().fold(f64::INFINITY, js_min);
            let max = values.iter().copied().fold(f64::NEG_INFINITY, js_max);
            if max - min <= 1.0 {
                None
            } else {
                Some(round_half_up((min + max) / 2.0))
            }
        })
        .collect();
    let starts: Vec<f64> = groups
        .iter()
        .enumerate()
        .map(|(i, group)| midranges[i].unwrap_or_else(|| group[0].start(axis)))
        .collect();
    let sizes: Vec<f64> = groups
        .iter()
        .map(|group| {
            group
                .iter()
                .map(|b| b.size(axis))
                .fold(f64::NEG_INFINITY, js_max)
        })
        .collect();
    let respaced = !gaps_even(&starts, &sizes);
    let targets = if respaced {
        even_starts(&starts, &sizes)
    } else {
        starts
    };
    for (i, group) in groups.iter().enumerate() {
        let target = targets[i];
        if midranges[i].is_none() && !respaced {
            continue;
        }
        for b in group {
            move_along(placed, b, axis, target);
        }
    }
}

/// `tidyPositions(boxes)` (tidy.ts:134).
fn tidy_positions(boxes: &[PlacedBox]) -> Positions {
    let mut placed: Positions = boxes.iter().map(|b| (b.id.clone(), (b.x, b.y))).collect();
    if boxes.len() < 2 {
        return placed;
    }
    let rows = bands(boxes, Axis::Vertical);
    let columns = bands(boxes, Axis::Horizontal);
    if rows.len() == 1 {
        spread_line(boxes, Axis::Horizontal, &mut placed);
    } else if columns.len() == 1 {
        spread_line(boxes, Axis::Vertical, &mut placed);
    } else {
        align_bands(&columns, Axis::Horizontal, &mut placed);
        align_bands(&rows, Axis::Vertical, &mut placed);
    }
    placed
}

/// `packPositions(boxes, axis)` (tidy.ts:155).
fn pack_positions(boxes: &[PlacedBox], axis: Axis) -> Positions {
    let line = sorted_by_start(boxes, axis);
    let mut placed = Positions::new();
    let mut cursor = line.first().map_or(0.0, |b| b.start(axis));
    for b in &line {
        let at = if axis == Axis::Horizontal {
            (cursor, b.y)
        } else {
            (b.x, cursor)
        };
        placed.insert(b.id.clone(), at);
        cursor += b.size(axis);
    }
    placed
}

/// One layer of a row or column: its span along the axis and across it (`axisSpans`).
struct Span {
    id: JsString,
    min: f64,
    max: f64,
    cross_min: f64,
    cross_max: f64,
}

impl Editor {
    /// The layers among `ids` that exist, with repeats, in order (`ids.map(getNode).filter`).
    fn existing(g: &Graph, ids: &[JsString]) -> Vec<JsString> {
        ids.iter()
            .filter(|id| g.node(id).is_some())
            .cloned()
            .collect()
    }

    /// `canPositionNode(ctx, node)` (alignment.ts:84).
    fn can_position_node(g: &Graph, id: &JsString) -> bool {
        let Some(node) = g.node(id) else { return true };
        let parent = node
            .parent_id
            .value()
            .cloned()
            .flatten()
            .filter(|p| !p.0.is_empty())
            .and_then(|p| g.node(&p));
        match parent {
            None => true,
            Some(p) => {
                p.layout_mode.value().map(|m| m.as_str()) == Some("NONE")
                    || node.layout_positioning.value().map(|m| m.as_str()) == Some("ABSOLUTE")
            }
        }
    }

    /// `parentLocalDelta(ctx, node, worldDelta)` (alignment.ts:89): `None` for a parent that
    /// cannot be inverted.
    fn parent_local_delta(g: &Graph, id: &JsString, world: (f64, f64)) -> Option<(f64, f64)> {
        let node = g.node(id)?;
        let parent = node
            .parent_id
            .value()
            .cloned()
            .flatten()
            .filter(|p| !p.0.is_empty())
            .and_then(|p| g.node(&p));
        let Some(parent) = parent else {
            return Some(world);
        };
        let inverse = invert(&g.world_matrix_of(parent))?;
        let origin = map_point(&inverse, 0.0, 0.0);
        let target = map_point(&inverse, world.0, world.1);
        Some((target.0 - origin.0, target.1 - origin.1))
    }

    /// `ctx.graph.updateNode(id, { x: node.x + dx, y: node.y + dy })`, the node read live.
    fn shift(g: &mut Graph, id: &JsString, delta: (f64, f64)) -> R<()> {
        let (x, y) = match g.node(id) {
            Some(n) => (num(&n.x), num(&n.y)),
            None => return Ok(()),
        };
        g.update_node(
            id,
            patch(vec![
                NodeField::X(Slot::Value(x + delta.0)),
                NodeField::Y(Slot::Value(y + delta.1)),
            ]),
        )
    }

    /// `collectNodePositions(ctx, ids)`.
    fn collect_positions(g: &Graph, ids: &[JsString]) -> Positions {
        let mut out = Positions::new();
        for id in ids {
            if let Some(n) = g.node(id) {
                out.insert(id.clone(), (num(&n.x), num(&n.y)));
            }
        }
        out
    }

    /// `commitPositionChange(ctx, label, originals)` (history/position.ts:32).
    fn commit_position_change(
        &mut self,
        g: &mut Graph,
        label: &str,
        originals: Positions,
    ) -> R<()> {
        for id in originals.keys() {
            self.run_layout_for_node(g, id)?;
        }
        let ids: Vec<JsString> = originals.keys().cloned().collect();
        let finals = Self::collect_positions(g, &ids);
        let moved = finals.iter().any(|(id, place)| match originals.get(id) {
            None => true,
            Some(before) => before.0 != place.0 || before.1 != place.1,
        });
        if moved {
            let finals: Vec<_> = finals.into_iter().map(|(id, (x, y))| (id, x, y)).collect();
            let originals: Vec<_> = originals
                .into_iter()
                .map(|(id, (x, y))| (id, x, y))
                .collect();
            self.push(
                g,
                &JsString::from(label),
                run(Act::Positions(Rc::new(finals))),
                run(Act::Positions(Rc::new(originals))),
            );
        }
        Ok(())
    }

    /// `alignNodes(nodeIds, axis, align)`.
    pub fn align_nodes(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        horizontal: bool,
        align: &str,
    ) -> R<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let nodes = Self::existing(g, ids);
        if nodes.is_empty() {
            return Ok(());
        }
        let originals = Self::collect_positions(g, &nodes);
        if nodes.len() == 1 {
            Self::align_single(g, &nodes[0], horizontal, align)?;
        } else {
            Self::align_multiple(g, &nodes, horizontal, align)?;
        }
        self.commit_position_change(g, "Align", originals)?;
        self.request_render();
        Ok(())
    }

    /// `alignSingleNode` (alignment.ts:30).
    fn align_single(g: &mut Graph, id: &JsString, horizontal: bool, align: &str) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let parent = node
            .parent_id
            .value()
            .cloned()
            .flatten()
            .filter(|p| !p.0.is_empty())
            .and_then(|p| g.node(&p));
        let target = match parent {
            Some(p) => g.axis_aligned_world_bounds(p),
            None => scene_graph::scene::coordinate::Bounds {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
        };
        let b = g.axis_aligned_world_bounds(node);
        let world = if horizontal {
            (
                align_target(target.x, target.x + target.width, b.width, align) - b.x,
                0.0,
            )
        } else {
            (
                0.0,
                align_target(target.y, target.y + target.height, b.height, align) - b.y,
            )
        };
        if let Some(local) = Self::parent_local_delta(g, id, world) {
            Self::shift(g, id, local)?;
        }
        Ok(())
    }

    /// `alignMultipleNodes` (alignment.ts:56).
    fn align_multiple(g: &mut Graph, ids: &[JsString], horizontal: bool, align: &str) -> R<()> {
        let mut boxes: IndexMap<JsString, scene_graph::scene::coordinate::Bounds> = IndexMap::new();
        for id in ids {
            if let Some(n) = g.node(id) {
                boxes.insert(id.clone(), g.axis_aligned_world_bounds(n));
            }
        }
        let refs: Vec<&scene_graph::types::SceneNode> =
            ids.iter().filter_map(|id| g.node(id)).collect();
        let b = g.compute_absolute_bounds(&refs);
        for id in ids {
            let Some(bx) = boxes.get(id).copied() else {
                continue;
            };
            let world = if horizontal {
                (
                    align_target(b.x, b.x + b.width, bx.width, align) - bx.x,
                    0.0,
                )
            } else {
                (
                    0.0,
                    align_target(b.y, b.y + b.height, bx.height, align) - bx.y,
                )
            };
            if let Some(local) = Self::parent_local_delta(g, id, world) {
                Self::shift(g, id, local)?;
            }
        }
        Ok(())
    }

    /// `canDistributeNodes(nodeIds)`.
    pub fn can_distribute_nodes(&self, g: &Graph, ids: &[JsString]) -> bool {
        let nodes = Self::existing(g, ids);
        nodes.len() >= 3 && nodes.iter().all(|id| Self::can_position_node(g, id))
    }

    /// `distributeNodes(nodeIds, axis)`.
    pub fn distribute_nodes(&mut self, g: &mut Graph, ids: &[JsString], horizontal: bool) -> R<()> {
        let nodes = Self::existing(g, ids);
        if !self.can_distribute_nodes(g, ids) {
            return Ok(());
        }
        let originals = Self::collect_positions(g, &nodes);
        Self::distribute_multiple(g, &nodes, horizontal)?;
        self.commit_position_change(g, "Distribute", originals)?;
        self.request_render();
        Ok(())
    }

    /// `distributeMultipleNodes` (alignment.ts:104).
    fn distribute_multiple(g: &mut Graph, ids: &[JsString], horizontal: bool) -> R<()> {
        let mut bounds = IndexMap::new();
        for id in ids {
            if let Some(n) = g.node(id) {
                bounds.insert(id.clone(), g.absolute_position_full(n));
            }
        }
        let coord = |id: &JsString| {
            bounds
                .get(id)
                .map_or(0.0, |b| if horizontal { b.bound_x } else { b.bound_y })
        };
        let size = |id: &JsString| {
            bounds
                .get(id)
                .map_or(0.0, |b| if horizontal { b.width } else { b.height })
        };
        let mut sorted = ids.to_vec();
        sorted.sort_by(|a, b| delta_then_id(coord(a) - coord(b), a, b));
        let (Some(first), Some(last)) = (sorted.first().cloned(), sorted.last().cloned()) else {
            return Ok(());
        };
        let start = coord(&first);
        let end = coord(&last) + size(&last);
        let mut total = 0.0;
        for id in &sorted {
            total += size(id);
        }
        let gap = (end - start - total) / (sorted.len() as f64 - 1.0);
        let mut cursor = start;
        for id in &sorted {
            if !bounds.contains_key(id) {
                continue;
            }
            let distance = cursor - coord(id);
            let world = if horizontal {
                (distance, 0.0)
            } else {
                (0.0, distance)
            };
            let Some(local) = Self::parent_local_delta(g, id, world) else {
                continue;
            };
            Self::shift(g, id, local)?;
            cursor += size(id) + gap;
        }
        Ok(())
    }

    /// `positionableNodes(nodeIds)` (alignment.ts:157): two or more that can move freely.
    fn positionable(g: &Graph, ids: &[JsString]) -> Option<Vec<JsString>> {
        let nodes = Self::existing(g, ids);
        (nodes.len() >= 2 && nodes.iter().all(|id| Self::can_position_node(g, id))).then_some(nodes)
    }

    /// `canArrangeNodes(nodeIds)`.
    pub fn can_arrange_nodes(&self, g: &Graph, ids: &[JsString]) -> bool {
        Self::positionable(g, ids).is_some()
    }

    /// `axisSpans(ctx, nodes, axis)` (alignment.ts:134).
    fn axis_spans(g: &Graph, ids: &[JsString], horizontal: bool) -> Vec<Span> {
        let mut spans: Vec<Span> = ids
            .iter()
            .filter_map(|id| {
                let b = g.absolute_position_full(g.node(id)?);
                let (start, cross, size, cross_size) = if horizontal {
                    (b.bound_x, b.bound_y, b.width, b.height)
                } else {
                    (b.bound_y, b.bound_x, b.height, b.width)
                };
                Some(Span {
                    id: id.clone(),
                    min: start,
                    max: start + size,
                    cross_min: cross,
                    cross_max: cross + cross_size,
                })
            })
            .collect();
        spans.sort_by(|a, b| delta_then_id(a.min - b.min, &a.id, &b.id));
        spans
    }

    /// `rowAlong(ctx, nodes, axis)` (alignment.ts:153).
    fn row_along(g: &Graph, ids: &[JsString], horizontal: bool) -> Option<Vec<Span>> {
        let spans = Self::axis_spans(g, ids, horizontal);
        for index in 1..spans.len() {
            let previous = &spans[index - 1];
            let current = &spans[index];
            if current.min < previous.max {
                return None;
            }
            if current.cross_min > previous.cross_max || current.cross_max < previous.cross_min {
                return None;
            }
        }
        Some(spans)
    }

    /// `selectionSpacing(nodeIds)`: `(horizontal, gaps)`.
    fn selection_spacing(g: &Graph, ids: &[JsString]) -> Option<(bool, Vec<f64>)> {
        let nodes = Self::positionable(g, ids)?;
        for horizontal in [true, false] {
            if let Some(spans) = Self::row_along(g, &nodes, horizontal) {
                let gaps = spans
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(i, s)| s.min - spans[i - 1].max)
                    .collect();
                return Some((horizontal, gaps));
            }
        }
        None
    }

    /// `selectionSpacing(nodeIds)` as the driver writes it.
    pub fn selection_spacing_text(&self, g: &Graph, ids: &[JsString]) -> String {
        match Self::selection_spacing(g, ids) {
            None => "null".to_owned(),
            Some((horizontal, gaps)) => {
                let axis = enc_str(if horizontal { "horizontal" } else { "vertical" });
                let gaps: Vec<String> = gaps.iter().map(|g| enc_num(*g)).collect();
                format!(r#"{{"axis":{axis},"gaps":[{}]}}"#, gaps.join(","))
            }
        }
    }

    /// `setSelectionSpacing(nodeIds, gap)`.
    pub fn set_selection_spacing(&mut self, g: &mut Graph, ids: &[JsString], gap: f64) -> R<()> {
        let Some((horizontal, _)) = Self::selection_spacing(g, ids) else {
            return Ok(());
        };
        let Some(nodes) = Self::positionable(g, ids) else {
            return Ok(());
        };
        let Some(spans) = Self::row_along(g, &nodes, horizontal) else {
            return Ok(());
        };
        let originals = Self::collect_positions(g, &nodes);
        let mut cursor = spans[0].max + gap;
        for span in spans.iter().skip(1) {
            let distance = cursor - span.min;
            let world = if horizontal {
                (distance, 0.0)
            } else {
                (0.0, distance)
            };
            if let Some(delta) = Self::parent_local_delta(g, &span.id, world) {
                Self::shift(g, &span.id, delta)?;
            }
            cursor += span.max - span.min + gap;
        }
        self.commit_position_change(g, "Change spacing", originals)?;
        self.request_render();
        Ok(())
    }

    /// `placeBoxes(nodeIds, label, plan)` (alignment.ts:226).
    fn place_boxes(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        label: &str,
        plan: impl FnOnce(&[PlacedBox]) -> Positions,
    ) -> R<()> {
        let Some(chosen) = Self::positionable(g, ids) else {
            return Ok(());
        };
        let nodes: Vec<JsString> = chosen
            .iter()
            .filter(|id| {
                let parent = g
                    .node(id)
                    .and_then(|n| n.parent_id.value().cloned().flatten())
                    .filter(|p| !p.0.is_empty());
                match parent {
                    None => true,
                    Some(p) => !matches!(
                        g.closest(&p, &mut |_, a| Ok(chosen.contains(&crate::node_id(a)))),
                        Ok(Some(_))
                    ),
                }
            })
            .cloned()
            .collect();
        let boxes: Vec<PlacedBox> = nodes
            .iter()
            .filter_map(|id| {
                let b = g.absolute_position_full(g.node(id)?);
                Some(PlacedBox {
                    id: id.clone(),
                    x: b.bound_x,
                    y: b.bound_y,
                    width: b.width,
                    height: b.height,
                })
            })
            .collect();
        let targets = plan(&boxes);
        let originals = Self::collect_positions(g, &nodes);
        for (index, id) in nodes.iter().enumerate() {
            let Some(b) = boxes.get(index) else { continue };
            let Some(target) = targets.get(id) else {
                continue;
            };
            if let Some(delta) = Self::parent_local_delta(g, id, (target.0 - b.x, target.1 - b.y)) {
                Self::shift(g, id, delta)?;
            }
        }
        self.commit_position_change(g, label, originals)?;
        self.request_render();
        Ok(())
    }

    /// `tidyNodes(nodeIds)`.
    pub fn tidy_nodes(&mut self, g: &mut Graph, ids: &[JsString]) -> R<()> {
        self.place_boxes(g, ids, "Tidy up", tidy_positions)
    }

    /// `packNodes(nodeIds, axis)`.
    pub fn pack_nodes(&mut self, g: &mut Graph, ids: &[JsString], horizontal: bool) -> R<()> {
        let axis = if horizontal {
            Axis::Horizontal
        } else {
            Axis::Vertical
        };
        self.place_boxes(g, ids, "Pack", |boxes| pack_positions(boxes, axis))
    }

    /// `flipNodes(nodeIds, axis)` (flip-rotate.ts:4).
    pub fn flip_nodes(&mut self, g: &mut Graph, ids: &[JsString], horizontal: bool) -> R<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let mut originals: IndexMap<JsString, (bool, bool)> = IndexMap::new();
        for id in ids {
            let Some(node) = g.node(id) else { continue };
            let (fx, fy) = (flag(&node.flip_x), flag(&node.flip_y));
            originals.insert(id.clone(), (fx, fy));
            let field = if horizontal {
                NodeField::Flipx(Slot::Value(!fx))
            } else {
                NodeField::Flipy(Slot::Value(!fy))
            };
            g.update_node(id, patch(vec![field]))?;
        }
        let finals: Vec<(JsString, (bool, bool))> = originals
            .keys()
            .filter_map(|id| {
                g.node(id)
                    .map(|n| (id.clone(), (flag(&n.flip_x), flag(&n.flip_y))))
            })
            .collect();
        let writes = |list: Vec<(JsString, (bool, bool))>| {
            Program::Seq(
                list.into_iter()
                    .map(|(id, (fx, fy))| {
                        run(Act::Update(
                            id,
                            patch(vec![
                                NodeField::Flipx(Slot::Value(fx)),
                                NodeField::Flipy(Slot::Value(fy)),
                            ]),
                        ))
                    })
                    .collect(),
            )
        };
        let inverse = writes(originals.into_iter().collect());
        self.push(g, &JsString::from("Flip"), writes(finals), inverse);
        self.request_render();
        Ok(())
    }

    /// `rotateNodes(nodeIds, degrees)` (flip-rotate.ts:37).
    pub fn rotate_nodes(&mut self, g: &mut Graph, ids: &[JsString], degrees: f64) -> R<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let mut originals: IndexMap<JsString, f64> = IndexMap::new();
        for id in ids {
            let Some(node) = g.node(id) else { continue };
            let rotation = num(&node.rotation);
            originals.insert(id.clone(), rotation);
            g.update_node(
                id,
                patch(vec![NodeField::Rotation(Slot::Value(
                    (((rotation + degrees) % 360.0) + 360.0) % 360.0,
                ))]),
            )?;
        }
        let finals: Vec<(JsString, f64)> = originals
            .keys()
            .filter_map(|id| g.node(id).map(|n| (id.clone(), num(&n.rotation))))
            .collect();
        let writes = |list: Vec<(JsString, f64)>| {
            Program::Seq(
                list.into_iter()
                    .map(|(id, r)| {
                        run(Act::Update(
                            id,
                            patch(vec![NodeField::Rotation(Slot::Value(r))]),
                        ))
                    })
                    .collect(),
            )
        };
        let inverse = writes(originals.into_iter().collect());
        self.push(g, &JsString::from("Rotate"), writes(finals), inverse);
        self.request_render();
        Ok(())
    }
}
