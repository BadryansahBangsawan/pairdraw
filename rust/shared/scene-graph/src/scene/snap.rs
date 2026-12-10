//! The node-reading parts of `snap.ts` (slice S2): edge snapping, selection bounds and the
//! spacing targets. `computeSpacingSnap` and `computeSpacingGuides` are gated in `sg-snap-rs`.

use indexmap::IndexSet;

use super::coordinate::{Bounds, js_max, js_min, node_world_bounds};
use crate::types::{JsString, SceneNode};

/// `DEFAULT_SNAP_THRESHOLD` (snap.ts:5).
pub const DEFAULT_SNAP_THRESHOLD: f64 = 5.0;

/// One alignment line (`SnapGuide` without marks or spacing, snap.ts:7).
#[derive(Clone, Debug, PartialEq)]
pub struct SnapGuide {
    pub axis: char,
    pub position: f64,
    pub from: f64,
    pub to: f64,
}

/// `SnapResult` (snap.ts:22).
#[derive(Debug, PartialEq)]
pub struct SnapResult {
    pub dx: f64,
    pub dy: f64,
    pub guides: Vec<SnapGuide>,
}

/// `getEdges(node)` (snap.ts:29): left, right, top, bottom, centerX, centerY.
struct Edges {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    center_x: f64,
    center_y: f64,
}

fn edges(node: &SceneNode) -> Edges {
    let b = node_world_bounds(node);
    Edges {
        left: b.x,
        right: b.x + b.width,
        top: b.y,
        bottom: b.y + b.height,
        center_x: b.x + b.width / 2.0,
        center_y: b.y + b.height / 2.0,
    }
}

fn id_of(node: &SceneNode) -> Option<&JsString> {
    node.id.value()
}

/// `computeSnap(movingIds, movingBounds, allNodes, threshold)` (snap.ts:43).
pub fn compute_snap(
    moving_ids: &IndexSet<JsString>,
    moving: &Bounds,
    all: &[&SceneNode],
    threshold: f64,
) -> SnapResult {
    let targets: Vec<&&SceneNode> = all
        .iter()
        .filter(|n| !id_of(n).is_some_and(|id| moving_ids.contains(id)))
        .collect();
    if targets.is_empty() {
        return SnapResult {
            dx: 0.0,
            dy: 0.0,
            guides: Vec::new(),
        };
    }
    let m = Edges {
        left: moving.x,
        right: moving.x + moving.width,
        center_x: moving.x + moving.width / 2.0,
        top: moving.y,
        bottom: moving.y + moving.height,
        center_y: moving.y + moving.height / 2.0,
    };
    let mut best_dx = f64::INFINITY;
    let mut best_dy = f64::INFINITY;
    let mut guides: Vec<SnapGuide> = Vec::new();
    for target in targets {
        let t = edges(target);
        let x_pairs = [
            (m.left, t.left),
            (m.left, t.right),
            (m.right, t.left),
            (m.right, t.right),
            (m.center_x, t.center_x),
        ];
        for (mv, tv) in x_pairs {
            let d = tv - mv;
            if d.abs() < threshold && d.abs() <= best_dx.abs() {
                if d.abs() < best_dx.abs() {
                    best_dx = d;
                    guides.retain(|g| g.axis != 'x');
                }
                if d == best_dx {
                    guides.push(SnapGuide {
                        axis: 'x',
                        position: tv,
                        from: js_min(m.top, t.top),
                        to: js_max(m.bottom, t.bottom),
                    });
                }
            }
        }
        let y_pairs = [
            (m.top, t.top),
            (m.top, t.bottom),
            (m.bottom, t.top),
            (m.bottom, t.bottom),
            (m.center_y, t.center_y),
        ];
        for (mv, tv) in y_pairs {
            let d = tv - mv;
            if d.abs() < threshold && d.abs() <= best_dy.abs() {
                if d.abs() < best_dy.abs() {
                    guides.retain(|g| g.axis != 'y');
                    best_dy = d;
                }
                if d == best_dy {
                    guides.push(SnapGuide {
                        axis: 'y',
                        position: tv,
                        from: js_min(m.left, t.left),
                        to: js_max(m.right, t.right),
                    });
                }
            }
        }
    }
    SnapResult {
        dx: if best_dx.abs() <= threshold {
            best_dx
        } else {
            0.0
        },
        dy: if best_dy.abs() <= threshold {
            best_dy
        } else {
            0.0
        },
        guides,
    }
}

/// `computeSelectionBounds(nodes)` (snap.ts:133).
pub fn compute_selection_bounds(nodes: &[&SceneNode]) -> Option<Bounds> {
    if nodes.is_empty() {
        return None;
    }
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for n in nodes {
        let e = edges(n);
        min_x = js_min(min_x, e.left);
        min_y = js_min(min_y, e.top);
        max_x = js_max(max_x, e.right);
        max_y = js_max(max_y, e.bottom);
    }
    Some(Bounds {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}

/// `SpacingSpan` (snap.ts:153): start, end, crossStart, crossEnd.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpacingSpan {
    pub start: f64,
    pub end: f64,
    pub cross_start: f64,
    pub cross_end: f64,
}

/// `spacingTargets(movingIds, allNodes)` (snap.ts:206): spans along x, then along y.
pub fn spacing_targets(
    moving_ids: &IndexSet<JsString>,
    all: &[&SceneNode],
) -> (Vec<SpacingSpan>, Vec<SpacingSpan>) {
    let mut x = Vec::new();
    let mut y = Vec::new();
    for node in all {
        if id_of(node).is_some_and(|id| moving_ids.contains(id)) {
            continue;
        }
        let e = edges(node);
        x.push(SpacingSpan {
            start: e.left,
            end: e.right,
            cross_start: e.top,
            cross_end: e.bottom,
        });
        y.push(SpacingSpan {
            start: e.top,
            end: e.bottom,
            cross_start: e.left,
            cross_end: e.right,
        });
    }
    let by_start = |a: &SpacingSpan, b: &SpacingSpan| {
        (a.start - b.start)
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    };
    x.sort_by(by_start);
    y.sort_by(by_start);
    (x, y)
}
