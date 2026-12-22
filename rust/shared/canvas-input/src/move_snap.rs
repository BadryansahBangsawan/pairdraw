//! The moving snap (`packages/vue/src/shared/input/move/snap.ts` and the spacing snap of
//! `packages/scene-graph/src/snap.ts`) over a `core_editor::Editor` and a `Graph`.

use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::snap::{SnapGuide as AlignGuide, compute_snap, spacing_targets};
use scene_graph::types::{Field, JsString, SceneNode};

use crate::snap::{js_round, snap_grid_step};

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |k| k.as_str())
}

/// A snap guide as the editor state carries it (`SnapGuide`): optional marks and spacing.
#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    pub axis: &'static str,
    pub position: f64,
    pub from: f64,
    pub to: f64,
    pub marks: Option<Vec<f64>>,
    pub spacing: bool,
}

impl Guide {
    pub(crate) fn line(axis: &'static str, position: f64, from: f64, to: f64) -> Self {
        Guide {
            axis,
            position,
            from,
            to,
            marks: None,
            spacing: false,
        }
    }

    fn spacing(axis: &'static str, position: f64, from: f64, to: f64) -> Self {
        Guide {
            axis,
            position,
            from,
            to,
            marks: None,
            spacing: true,
        }
    }
}

fn from_align(guide: &AlignGuide) -> Guide {
    Guide::line(
        if guide.axis == 'x' { "x" } else { "y" },
        guide.position,
        guide.from,
        guide.to,
    )
}

/// The world bounds of `node` drawn at its current place (`getAxisAlignedWorldBounds`).
fn world_bounds(g: &Graph, node: &SceneNode) -> Bounds {
    g.axis_aligned_world_bounds(node)
}

/// `worldBoundsNode(node, editor)` (snap.ts:78): a rotation-less synthetic node at its world
/// bounds.
pub(crate) fn world_bounds_node(g: &Graph, node: &SceneNode) -> SceneNode {
    let b = world_bounds(g, node);
    let mut out = node.clone();
    out.x = Field::Value(b.x);
    out.y = Field::Value(b.y);
    out.width = Field::Value(b.width);
    out.height = Field::Value(b.height);
    out.rotation = Field::Value(0.0);
    out.flip_x = Field::Value(false);
    out.flip_y = Field::Value(false);
    out
}

fn parent_of(node: &SceneNode) -> Option<JsString> {
    node.parent_id.value().and_then(|p| p.clone())
}

fn is_top_level(g: &Graph, parent_id: &JsString) -> bool {
    g.node(parent_id).is_none_or(|node| kind(node) == "CANVAS")
}

fn visible(node: &SceneNode) -> bool {
    node.visible.value().copied() != Some(false)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    start: f64,
    end: f64,
    cross_start: f64,
    cross_end: f64,
}

fn bounds_span(bounds: &Bounds, axis: char) -> Span {
    if axis == 'x' {
        Span {
            start: bounds.x,
            end: bounds.x + bounds.width,
            cross_start: bounds.y,
            cross_end: bounds.y + bounds.height,
        }
    } else {
        Span {
            start: bounds.y,
            end: bounds.y + bounds.height,
            cross_start: bounds.x,
            cross_end: bounds.x + bounds.width,
        }
    }
}

fn cross_overlaps(a: &Span, b: &Span) -> bool {
    a.cross_start < b.cross_end && a.cross_end > b.cross_start
}

fn row_of(moving: &Span, sorted: &[Span]) -> Vec<Span> {
    sorted
        .iter()
        .filter(|span| cross_overlaps(span, moving))
        .cloned()
        .collect()
}

struct Pair {
    before: Span,
    after: Span,
    gap: f64,
}

fn neighbour_pairs(row: &[Span], moving: &Span) -> Vec<Pair> {
    let mut pairs = Vec::new();
    let mut frontier: Option<Span> = None;
    for span in row {
        if let Some(front) = &frontier
            && span.start >= front.end
            && cross_overlaps(span, front)
            && !(moving.start < span.start && moving.end > front.end)
        {
            pairs.push(Pair {
                before: *front,
                after: *span,
                gap: span.start - front.end,
            });
        }
        if frontier.as_ref().is_none_or(|f| span.end > f.end) {
            frontier = Some(*span);
        }
    }
    pairs
}

fn neighbours_of(row: &[Span], moving: &Span, slack: f64) -> (Option<Span>, Option<Span>) {
    let mut before: Option<Span> = None;
    let mut after: Option<Span> = None;
    for span in row {
        if span.start < moving.start
            && span.end <= moving.start + slack
            && before.as_ref().is_none_or(|b| span.end > b.end)
        {
            before = Some(*span);
        }
        if span.end > moving.end
            && span.start >= moving.end - slack
            && after.as_ref().is_none_or(|a| span.start < a.start)
        {
            after = Some(*span);
        }
    }
    (before, after)
}

fn spacing_delta(moving: &Span, sorted: &[Span], threshold: f64) -> Option<f64> {
    let row = row_of(moving, sorted);
    let (before, after) = neighbours_of(&row, moving, threshold);
    if before.is_none() && after.is_none() {
        return None;
    }
    let size = moving.end - moving.start;
    let mut starts: Vec<f64> = Vec::new();
    if let (Some(before), Some(after)) = (&before, &after)
        && after.start - before.end - size >= 0.0
    {
        starts.push((before.end + after.start - size) / 2.0);
    }
    for pair in neighbour_pairs(&row, moving) {
        if let Some(before) = &before {
            starts.push(before.end + pair.gap);
        }
        if let Some(after) = &after {
            starts.push(after.start - pair.gap - size);
        }
    }
    let mut best: Option<f64> = None;
    for start in starts {
        let delta = start - moving.start;
        if delta.abs() >= threshold {
            continue;
        }
        if best.is_none_or(|b| delta.abs() < b.abs()) {
            best = Some(delta);
        }
    }
    best
}

struct SpacingTargets {
    x: Vec<Span>,
    y: Vec<Span>,
}

fn spacing_targets_for(
    moving_ids: &[JsString],
    targets: &[SceneNode],
    g: &mut Graph,
) -> SpacingTargets {
    let js_moving: indexmap::IndexSet<JsString> = moving_ids.iter().cloned().collect();
    let refs: Vec<&SceneNode> = targets.iter().collect();
    let (xs, ys) = spacing_targets(&js_moving, &refs);
    let _ = g;
    let conv = |s: &scene_graph::scene::snap::SpacingSpan| Span {
        start: s.start,
        end: s.end,
        cross_start: s.cross_start,
        cross_end: s.cross_end,
    };
    SpacingTargets {
        x: xs.iter().map(conv).collect(),
        y: ys.iter().map(conv).collect(),
    }
}

fn compute_spacing_snap(
    targets: &SpacingTargets,
    bounds: &Bounds,
    threshold: f64,
) -> (Option<f64>, Option<f64>) {
    (
        spacing_delta(&bounds_span(bounds, 'x'), &targets.x, threshold),
        spacing_delta(&bounds_span(bounds, 'y'), &targets.y, threshold),
    )
}

fn gap_guide(before: &Span, after: &Span, axis: char) -> Guide {
    let position =
        (before.cross_start.max(after.cross_start) + before.cross_end.min(after.cross_end)) / 2.0;
    Guide::spacing(
        if axis == 'x' { "y" } else { "x" },
        position,
        before.end,
        after.start,
    )
}

const SPACING_MATCH_TOLERANCE: f64 = 0.01;

fn same_gap(a: f64, b: f64) -> bool {
    (a - b).abs() < SPACING_MATCH_TOLERANCE
}

fn axis_spacing_guides(bounds: &Bounds, sorted: &[Span], axis: char) -> Vec<Guide> {
    let moving = bounds_span(bounds, axis);
    let row = row_of(&moving, sorted);
    let (before, after) = neighbours_of(&row, &moving, SPACING_MATCH_TOLERANCE);
    let pairs = neighbour_pairs(&row, &moving);
    let mut sides: Vec<(Span, Span, f64)> = Vec::new();
    if let Some(before) = &before {
        sides.push((*before, moving, moving.start - before.end));
    }
    if let Some(after) = &after {
        sides.push((moving, *after, after.start - moving.end));
    }
    let matched: Vec<&(Span, Span, f64)> = sides
        .iter()
        .filter(|side| {
            side.2 > SPACING_MATCH_TOLERANCE
                && (sides
                    .iter()
                    .any(|other| !std::ptr::eq(other, *side) && same_gap(other.2, side.2))
                    || pairs.iter().any(|pair| same_gap(pair.gap, side.2)))
        })
        .collect();
    let gaps: Vec<f64> = matched.iter().map(|side| side.2).collect();
    let mut out: Vec<Guide> = matched
        .iter()
        .map(|side| gap_guide(&side.0, &side.1, axis))
        .collect();
    for pair in &pairs {
        if gaps.iter().any(|gap| same_gap(pair.gap, *gap)) {
            out.push(gap_guide(&pair.before, &pair.after, axis));
        }
    }
    out
}

fn compute_spacing_guides(targets: &SpacingTargets, bounds: &Bounds) -> Vec<Guide> {
    let mut out = axis_spacing_guides(bounds, &targets.x, 'x');
    out.extend(axis_spacing_guides(bounds, &targets.y, 'y'));
    out
}

fn deduplicate_guides(guides: Vec<Guide>) -> Vec<Guide> {
    let mut merged: Vec<Guide> = Vec::new();
    for guide in guides {
        let key = if guide.spacing {
            format!(
                "spacing:{}:{}:{}:{}",
                guide.axis, guide.position, guide.from, guide.to
            )
        } else {
            format!("{}:{}", guide.axis, guide.position)
        };
        let existing = merged.iter_mut().find(|current| {
            let current_key = if current.spacing {
                format!(
                    "spacing:{}:{}:{}:{}",
                    current.axis, current.position, current.from, current.to
                )
            } else {
                format!("{}:{}", current.axis, current.position)
            };
            current_key == key
        });
        match existing {
            Some(current) => {
                current.from = current.from.min(guide.from);
                current.to = current.to.max(guide.to);
            }
            None => merged.push(guide),
        }
    }
    merged
}

type AxisSnap = Option<(f64, Guide)>;

fn nearest_per_axis(
    targets: &[Guide],
    x_anchors: &[f64],
    y_anchors: &[f64],
    threshold: f64,
) -> (AxisSnap, AxisSnap) {
    let mut x: AxisSnap = None;
    let mut y: AxisSnap = None;
    for target in targets {
        let anchors = if target.axis == "x" {
            x_anchors
        } else {
            y_anchors
        };
        for anchor in anchors {
            let delta = target.position - anchor;
            if delta.abs() >= threshold {
                continue;
            }
            let current = if target.axis == "x" { &x } else { &y };
            if current.as_ref().is_some_and(|c| delta.abs() >= c.0.abs()) {
                continue;
            }
            if target.axis == "x" {
                x = Some((delta, target.clone()));
            } else {
                y = Some((delta, target.clone()));
            }
        }
    }
    (x, y)
}

/// The snapping preferences of the gesture (`state.snappingPreferences`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SnapPrefs {
    pub objects: bool,
    pub pixel_grid: bool,
    pub half_pixel: bool,
}

/// `resolveObjectPixelSnap` (snap.ts:207) for a move: returns the correction and guides.
#[expect(
    clippy::too_many_arguments,
    reason = "snap inputs mirror the TS signature"
)]
pub fn resolve_object_pixel_snap(
    moving_ids: &[JsString],
    moving_bounds: &Bounds,
    targets: &[SceneNode],
    g: &mut Graph,
    geometry_targets: &[Guide],
    explicit_targets: &[Guide],
    prefs: SnapPrefs,
    zoom: f64,
    snap_grid: f64,
    spacing_opt: bool,
) -> (f64, f64, Vec<Guide>) {
    let threshold = 5.0 / zoom.max(f64::EPSILON);
    let x_anchors = [
        moving_bounds.x,
        moving_bounds.x + moving_bounds.width / 2.0,
        moving_bounds.x + moving_bounds.width,
    ];
    let y_anchors = [
        moving_bounds.y,
        moving_bounds.y + moving_bounds.height / 2.0,
        moving_bounds.y + moving_bounds.height,
    ];
    let (geometry_x, geometry_y) =
        nearest_per_axis(geometry_targets, &x_anchors, &y_anchors, threshold);
    let (explicit_x, explicit_y) =
        nearest_per_axis(explicit_targets, &x_anchors, &y_anchors, threshold);
    let objects = prefs.objects;
    let spacing = if spacing_opt && objects {
        Some(spacing_targets_for(moving_ids, targets, g))
    } else {
        None
    };
    let js_moving: indexmap::IndexSet<JsString> = moving_ids.iter().cloned().collect();
    let refs: Vec<&SceneNode> = targets.iter().collect();
    let align: AlignGuideResult = if objects {
        let result = compute_snap(&js_moving, moving_bounds, &refs, threshold);
        AlignGuideResult {
            dx: result.dx,
            dy: result.dy,
            guides: result.guides.iter().map(from_align).collect(),
        }
    } else {
        AlignGuideResult {
            dx: 0.0,
            dy: 0.0,
            guides: Vec::new(),
        }
    };
    let (spaced_dx, spaced_dy) = match &spacing {
        Some(targets) => compute_spacing_snap(targets, moving_bounds, threshold),
        None => (None, None),
    };
    let axis_snap = |aligned: bool, align_delta: f64, spacing: Option<f64>| -> (bool, f64, bool) {
        if let Some(spacing) = spacing
            && (!aligned || spacing.abs() < align_delta.abs())
        {
            return (true, spacing, true);
        }
        (aligned, align_delta, false)
    };
    let x_aligned = align.guides.iter().any(|guide| guide.axis == "x");
    let y_aligned = align.guides.iter().any(|guide| guide.axis == "y");
    let (x_matched, x_delta, x_spaced) = axis_snap(x_aligned, align.dx, spaced_dx);
    let (y_matched, y_delta, y_spaced) = axis_snap(y_aligned, align.dy, spaced_dy);
    let object_guides: Vec<Guide> = align
        .guides
        .into_iter()
        .filter(|guide| {
            !(if guide.axis == "x" {
                x_spaced
            } else {
                y_spaced
            })
        })
        .collect();
    let step = snap_grid_step(snap_grid, prefs.half_pixel);
    let (pixel_dx, pixel_dy) = if prefs.pixel_grid {
        let round = |value: f64| js_round(value / step) * step;
        (
            round(moving_bounds.x) - moving_bounds.x,
            round(moving_bounds.y) - moving_bounds.y,
        )
    } else {
        (0.0, 0.0)
    };
    let winning = |geometry: &Option<(f64, Guide)>,
                   explicit: &Option<(f64, Guide)>,
                   matched: bool,
                   delta: f64,
                   pixel: f64|
     -> f64 {
        if let Some((geometry_delta, _)) = geometry {
            *geometry_delta
        } else if let Some((explicit_delta, _)) = explicit {
            *explicit_delta
        } else if matched {
            delta
        } else {
            pixel
        }
    };
    let correction_x = winning(&geometry_x, &explicit_x, x_matched, x_delta, pixel_dx);
    let correction_y = winning(&geometry_y, &explicit_y, y_matched, y_delta, pixel_dy);
    let geometry_guides: Vec<Guide> = [geometry_x.as_ref(), geometry_y.as_ref()]
        .into_iter()
        .flatten()
        .map(|(_, guide)| guide.clone())
        .collect();
    let explicit_guides: Vec<Guide> = [explicit_x.as_ref(), explicit_y.as_ref()]
        .into_iter()
        .flatten()
        .map(|(_, guide)| guide.clone())
        .collect();
    let x_blocked = geometry_x.is_some();
    let y_blocked = geometry_y.is_some();
    let spacing_guides = match &spacing {
        Some(targets) => {
            let moved_bounds = Bounds {
                x: moving_bounds.x + correction_x,
                y: moving_bounds.y + correction_y,
                ..*moving_bounds
            };
            compute_spacing_guides(targets, &moved_bounds)
        }
        None => Vec::new(),
    };
    let mut all: Vec<Guide> = Vec::new();
    all.extend(geometry_guides);
    all.extend(
        explicit_guides
            .iter()
            .filter(|guide| {
                if guide.axis == "x" {
                    !x_blocked
                } else {
                    !y_blocked
                }
            })
            .cloned(),
    );
    all.extend(object_guides.into_iter().filter(|guide| {
        if guide.axis == "x" {
            !x_blocked && explicit_x.is_none()
        } else {
            !y_blocked && explicit_y.is_none()
        }
    }));
    all.extend(spacing_guides);
    (correction_x, correction_y, deduplicate_guides(all))
}

struct AlignGuideResult {
    dx: f64,
    dy: f64,
    guides: Vec<Guide>,
}

/// The original place of one moved layer for a snap.
pub struct MoveOriginal {
    pub id: JsString,
    pub x: f64,
    pub y: f64,
}

/// `applyMoveSnap(drag, dx, dy, editor, disableSnapping)` (move/snap.ts:44).
#[expect(
    clippy::too_many_arguments,
    reason = "snap inputs mirror the TS signature"
)]
pub fn apply_move_snap(
    g: &mut Graph,
    originals: &[MoveOriginal],
    selected_ids: &[JsString],
    current_page_id: &JsString,
    dx: f64,
    dy: f64,
    disable_snapping: bool,
    prefs: SnapPrefs,
    zoom: f64,
    snap_grid: f64,
) -> (f64, f64, Vec<Guide>) {
    let parent_id = originals
        .first()
        .and_then(|orig| g.node(&orig.id))
        .and_then(parent_of)
        .unwrap_or_else(|| current_page_id.clone());
    let local_delta = if is_top_level(g, &parent_id) {
        (dx, dy)
    } else {
        match g
            .node(&parent_id)
            .and_then(|parent| invert(&g.world_matrix_of(parent)))
        {
            Some(inverse) => {
                let origin = map_point(&inverse, 0.0, 0.0);
                let endpoint = map_point(&inverse, dx, dy);
                (endpoint.0 - origin.0, endpoint.1 - origin.1)
            }
            None => (dx, dy),
        }
    };
    let mut moving_nodes: Vec<SceneNode> = Vec::new();
    for orig in originals {
        let Some(node) = g.node(&orig.id).cloned() else {
            continue;
        };
        let mut placed = node.clone();
        placed.x = Field::Value(orig.x);
        placed.y = Field::Value(orig.y);
        let bounds = world_bounds(g, &placed);
        let mut synthetic = node;
        synthetic.x = Field::Value(bounds.x + dx);
        synthetic.y = Field::Value(bounds.y + dy);
        synthetic.width = Field::Value(bounds.width);
        synthetic.height = Field::Value(bounds.height);
        synthetic.rotation = Field::Value(0.0);
        synthetic.flip_x = Field::Value(false);
        synthetic.flip_y = Field::Value(false);
        moving_nodes.push(synthetic);
    }
    let selection_bounds = compute_selection_bounds(&moving_nodes);
    let Some(selection_bounds) = selection_bounds else {
        return (local_delta.0, local_delta.1, Vec::new());
    };
    if disable_snapping {
        return (local_delta.0, local_delta.1, Vec::new());
    }
    let targets: Vec<SceneNode> = g
        .get_children(&parent_id)
        .iter()
        .filter_map(|id| g.node(id).cloned())
        .filter(visible)
        .map(|node| world_bounds_node(g, &node))
        .collect();
    let mut explicit: Vec<Guide> = Vec::new();
    if let Some(page) = g.node(current_page_id).cloned()
        && let Some(guides) = page.guides.value()
    {
        for guide in guides {
            let axis = match guide.axis.as_str() {
                "X" => "x",
                _ => "y",
            };
            explicit.push(Guide::line(axis, guide.position, -1_000_000.0, 1_000_000.0));
        }
    }
    let (correction_x, correction_y, guides) = resolve_object_pixel_snap(
        selected_ids,
        &selection_bounds,
        &targets,
        g,
        &[],
        &explicit,
        prefs,
        zoom,
        snap_grid,
        true,
    );
    let local_correction = if is_top_level(g, &parent_id) {
        (correction_x, correction_y)
    } else {
        match g
            .node(&parent_id)
            .and_then(|parent| invert(&g.world_matrix_of(parent)))
        {
            Some(inverse) => {
                let origin = map_point(&inverse, 0.0, 0.0);
                let endpoint = map_point(&inverse, correction_x, correction_y);
                (endpoint.0 - origin.0, endpoint.1 - origin.1)
            }
            None => (correction_x, correction_y),
        }
    };
    (
        local_delta.0 + local_correction.0,
        local_delta.1 + local_correction.1,
        guides,
    )
}

fn compute_selection_bounds(nodes: &[SceneNode]) -> Option<Bounds> {
    if nodes.is_empty() {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for node in nodes {
        let b = scene_graph::scene::coordinate::node_world_bounds(node);
        min_x = min_x.min(b.x);
        min_y = min_y.min(b.y);
        max_x = max_x.max(b.x + b.width);
        max_y = max_y.max(b.y + b.height);
    }
    Some(Bounds {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}
