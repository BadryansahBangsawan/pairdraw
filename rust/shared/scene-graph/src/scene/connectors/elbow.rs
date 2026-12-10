//! `connectors/elbow.ts`: elbows routed on a grid of candidate lines around both layers.

use std::cmp::Ordering;
use std::collections::HashMap;

use super::pieces::Pt;
use super::pieces::{EPSILON, Piece, along, straight_pieces, v};
use super::sides::{RouteEnd, SIDES, Side, attachment};
use crate::scene::coordinate::{Bounds, js_max, js_min};

/// `ELBOW_STUB` (elbow.ts:13).
pub const ELBOW_STUB: f64 = 48.0;
const BEND_COST: f64 = 1.0;
const OFF_MIDLINE_COST: f64 = 0.01;

fn gap_towards(b: &Bounds, other: &Bounds, side: Side) -> f64 {
    let o = side.outward();
    if o.x > 0.0 {
        other.x - (b.x + b.width)
    } else if o.x < 0.0 {
        b.x - (other.x + other.width)
    } else if o.y > 0.0 {
        other.y - (b.y + b.height)
    } else {
        b.y - (other.y + other.height)
    }
}

fn stub_length(b: &Bounds, other: &Bounds, side: Side) -> f64 {
    let gap = gap_towards(b, other, side);
    if gap > 0.0 {
        js_min(ELBOW_STUB, gap / 2.0)
    } else {
        ELBOW_STUB
    }
}

fn midline(a0: f64, a1: f64, b0: f64, b1: f64) -> Option<f64> {
    if a1 < b0 {
        return Some((a1 + b0) / 2.0);
    }
    if b1 < a0 {
        return Some((b1 + a0) / 2.0);
    }
    None
}

fn crosses_box(from: Pt, to: Pt, b: Option<&Bounds>) -> bool {
    let Some(b) = b else {
        return false;
    };
    let x0 = js_min(from.x, to.x);
    let x1 = js_max(from.x, to.x);
    let y0 = js_min(from.y, to.y);
    let y1 = js_max(from.y, to.y);
    x1 > b.x && x0 < b.x + b.width && y1 > b.y && y0 < b.y + b.height
}

fn as_box(end: &RouteEnd) -> Bounds {
    end.r#box.unwrap_or(Bounds {
        x: end.point.x,
        y: end.point.y,
        width: 0.0,
        height: 0.0,
    })
}

struct Grid {
    xs: Vec<f64>,
    ys: Vec<f64>,
    mid_x: Option<f64>,
    mid_y: Option<f64>,
    from: Pt,
    to: Pt,
    obstacles: [Option<Bounds>; 2],
}

/// A `Set` of numbers (SameValueZero) in insertion order.
fn add(set: &mut Vec<f64>, value: f64) {
    let same = |a: f64| a == value || (a.is_nan() && value.is_nan());
    if !set.iter().any(|a| same(*a)) {
        set.push(value);
    }
}

fn sorted(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(|p, q| (p - q).partial_cmp(&0.0).unwrap_or(Ordering::Equal));
    values
}

fn elbow_grid(start: &RouteEnd, end: &RouteEnd, start_side: Side, end_side: Side) -> Grid {
    let a = as_box(start);
    let b = as_box(end);
    let start_stub = if start.r#box.is_some() {
        stub_length(&a, &b, start_side)
    } else {
        0.0
    };
    let end_stub = if end.r#box.is_some() {
        stub_length(&b, &a, end_side)
    } else {
        0.0
    };
    let from = along(
        attachment(start, start_side),
        start_side.outward(),
        start_stub,
    );
    let to = along(attachment(end, end_side), end_side.outward(), end_stub);
    let mid_x = midline(a.x, a.x + a.width, b.x, b.x + b.width);
    let mid_y = midline(a.y, a.y + a.height, b.y, b.y + b.height);
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    add(&mut xs, from.x);
    add(&mut xs, to.x);
    add(&mut ys, from.y);
    add(&mut ys, to.y);
    for b in [&start.r#box, &end.r#box].into_iter().flatten() {
        add(&mut xs, b.x - ELBOW_STUB);
        add(&mut xs, b.x + b.width + ELBOW_STUB);
        add(&mut xs, b.x + b.width / 2.0);
        add(&mut ys, b.y - ELBOW_STUB);
        add(&mut ys, b.y + b.height + ELBOW_STUB);
        add(&mut ys, b.y + b.height / 2.0);
    }
    if let Some(m) = mid_x {
        add(&mut xs, m);
    }
    if let Some(m) = mid_y {
        add(&mut ys, m);
    }
    Grid {
        xs: sorted(xs),
        ys: sorted(ys),
        mid_x,
        mid_y,
        from,
        to,
        obstacles: [start.r#box, end.r#box],
    }
}

#[derive(Clone, Copy)]
struct State {
    cost: f64,
    tie: f64,
    i: usize,
    j: usize,
    direction: usize,
    previous: Option<usize>,
}

fn cheaper(a: &State, b: &State) -> bool {
    a.cost < b.cost - EPSILON || ((a.cost - b.cost).abs() <= EPSILON && a.tie < b.tie)
}

fn sign(x: f64) -> isize {
    if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }
}

fn steps_from(grid: &Grid, state: &State, at: usize) -> Vec<State> {
    let mut steps = Vec::new();
    for (direction, side) in SIDES.iter().enumerate() {
        if direction == (state.direction + 2) % 4 {
            continue;
        }
        let step = side.outward();
        let i = state.i.checked_add_signed(sign(step.x));
        let j = state.j.checked_add_signed(sign(step.y));
        let (Some(i), Some(j)) = (i, j) else {
            continue;
        };
        if i >= grid.xs.len() || j >= grid.ys.len() {
            continue;
        }
        let p = v(grid.xs[state.i], grid.ys[state.j]);
        let q = v(grid.xs[i], grid.ys[j]);
        if grid.obstacles.iter().any(|b| crosses_box(p, q, b.as_ref())) {
            continue;
        }
        let length = (q.x - p.x).abs() + (q.y - p.y).abs();
        let on_midline = if step.x == 0.0 {
            Some(q.x) == grid.mid_x
        } else {
            Some(q.y) == grid.mid_y
        };
        let turn = if direction == state.direction {
            0.0
        } else {
            BEND_COST
        };
        steps.push(State {
            cost: state.cost + length + turn + if on_midline { 0.0 } else { OFF_MIDLINE_COST },
            tie: state.tie - (if step.x == 0.0 { q.x } else { q.y }) * length,
            i,
            j,
            direction,
            previous: Some(at),
        });
    }
    steps
}

fn index_of(values: &[f64], value: f64) -> Option<usize> {
    values.iter().position(|x| *x == value)
}

/// `cheapestWalk(grid, startSide, endSide)`: the arena and the index of the arrived state.
fn cheapest_walk(grid: &Grid, start_side: Side, end_side: Side) -> Option<(Vec<State>, State)> {
    let target = (index_of(&grid.xs, grid.to.x), index_of(&grid.ys, grid.to.y));
    let arrival = end_side.opposite().index();
    let rows = grid.ys.len();
    let key = |s: &State| (s.i * rows + s.j) * 4 + s.direction;
    let mut arena: Vec<State> = Vec::new();
    let mut best: HashMap<usize, usize> = HashMap::new();
    let mut open: Vec<usize> = Vec::new();
    let offer = |arena: &mut Vec<State>,
                 best: &mut HashMap<usize, usize>,
                 open: &mut Vec<usize>,
                 state: State| {
        if let Some(known) = best.get(&key(&state))
            && !cheaper(&state, &arena[*known])
        {
            return;
        }
        arena.push(state);
        let at = arena.len() - 1;
        best.insert(key(&state), at);
        open.push(at);
    };
    // `indexOf` gives -1 for a stub end missing from the grid, which no state reaches.
    let (Some(fi), Some(fj)) = (
        index_of(&grid.xs, grid.from.x),
        index_of(&grid.ys, grid.from.y),
    ) else {
        return None;
    };
    offer(
        &mut arena,
        &mut best,
        &mut open,
        State {
            cost: 0.0,
            tie: 0.0,
            i: fi,
            j: fj,
            direction: start_side.index(),
            previous: None,
        },
    );
    let mut done: Option<State> = None;
    while !open.is_empty() {
        let mut index = 0;
        for n in 1..open.len() {
            if cheaper(&arena[open[n]], &arena[open[index]]) {
                index = n;
            }
        }
        let at = open.remove(index);
        let state = arena[at];
        if best.get(&key(&state)) != Some(&at) {
            continue;
        }
        if let Some(d) = &done
            && state.cost > d.cost + EPSILON
        {
            break;
        }
        if Some(state.i) == target.0 && Some(state.j) == target.1 {
            let arrived = State {
                cost: state.cost
                    + if state.direction == arrival {
                        0.0
                    } else {
                        BEND_COST
                    },
                ..state
            };
            if done.as_ref().is_none_or(|d| cheaper(&arrived, d)) {
                done = Some(arrived);
            }
            continue;
        }
        for next in steps_from(grid, &state, at) {
            offer(&mut arena, &mut best, &mut open, next);
        }
    }
    done.map(|d| (arena, d))
}

/// `simplify(points)`.
pub fn simplify(points: &[Pt]) -> Vec<Pt> {
    let mut result: Vec<Pt> = Vec::new();
    let same = |a: f64, b: f64| (a - b).abs() < EPSILON;
    for point in points {
        if let Some(last) = result.last()
            && same(last.x, point.x)
            && same(last.y, point.y)
        {
            continue;
        }
        let n = result.len();
        if n >= 2 {
            let (before, last) = (result[n - 2], result[n - 1]);
            if (same(before.x, last.x) && same(last.x, point.x))
                || (same(before.y, last.y) && same(last.y, point.y))
            {
                result.pop();
            }
        }
        result.push(*point);
    }
    result
}

/// `elbowRoute(start, end, sides, gaps)`.
pub fn elbow_route(
    start: &RouteEnd,
    end: &RouteEnd,
    (start_side, end_side): (Side, Side),
    gaps: (f64, f64),
) -> Option<Vec<Piece>> {
    let grid = elbow_grid(start, end, start_side, end_side);
    let (arena, walk) = cheapest_walk(&grid, start_side, end_side)?;
    let mut turns = Vec::new();
    let mut state = Some(walk);
    while let Some(s) = state {
        turns.push(v(grid.xs[s.i], grid.ys[s.j]));
        state = s.previous.map(|p| arena[p]);
    }
    turns.reverse();
    let from = along(attachment(start, start_side), start_side.outward(), gaps.0);
    let to = along(attachment(end, end_side), end_side.outward(), gaps.1);
    let mut points = vec![from];
    points.extend(turns);
    points.push(to);
    Some(straight_pieces(&simplify(&points)))
}
