//! `elbow.ts`, `controls.ts` and `route.ts`: routing a connector between its ends.

use std::collections::HashMap;

use super::geo::{
    EPSILON, OUTWARD, P, along, attachment, connector_end_gap, connector_sides, exit_point, jp,
    opposite, outward_or_fail, outward_read, piece, side_index, side_midpoint, sides_for,
    straight_pieces, xy, zero,
};
use super::jsv::{J, R, hypot, max, min, obj, pt, s, sign, slice};

const ELBOW_STUB: f64 = 48.0;
const BEND_COST: f64 = 1.0;
const OFF_MIDLINE_COST: f64 = 0.01;
const CURVE_HANDLE_RATIO: f64 = 0.42667;

/// `a === b` for values read from the arguments: objects read from different places differ.
fn strict_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Undef, J::Undef) | (J::Null, J::Null) => true,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Num(x), J::Num(y)) => x == y,
        (J::Str(x), J::Str(y)) => x == y,
        _ => false,
    }
}

fn gap_towards(b: &J, other: &J, side: &J) -> R<f64> {
    let (x, y) = outward_read(side)?;
    Ok(if x > 0.0 {
        other.x()? - (b.x()? + b.n("width")?)
    } else if x < 0.0 {
        b.x()? - (other.x()? + other.n("width")?)
    } else if y > 0.0 {
        other.y()? - (b.y()? + b.n("height")?)
    } else {
        b.y()? - (other.y()? + other.n("height")?)
    })
}

fn stub_length(b: &J, other: &J, side: &J) -> R<f64> {
    let gap = gap_towards(b, other, side)?;
    Ok(if gap > 0.0 {
        min(ELBOW_STUB, gap / 2.0)
    } else {
        ELBOW_STUB
    })
}

fn midline(a0: f64, a1: f64, b0: f64, b1: f64) -> Option<f64> {
    if a1 < b0 {
        Some((a1 + b0) / 2.0)
    } else if b1 < a0 {
        Some((b1 + a0) / 2.0)
    } else {
        None
    }
}

fn crosses_box(from: P, to: P, b: &J) -> R<bool> {
    if !b.truthy() {
        return Ok(false);
    }
    let x0 = min(from.0, to.0);
    let x1 = max(from.0, to.0);
    let y0 = min(from.1, to.1);
    let y1 = max(from.1, to.1);
    Ok(x1 > b.x()? && x0 < b.x()? + b.n("width")? && y1 > b.y()? && y0 < b.y()? + b.n("height")?)
}

fn as_box(end: &J) -> R<J> {
    let b = end.get("box")?;
    if !b.nullish() {
        return Ok(b);
    }
    let point = end.get("point")?;
    Ok(obj(vec![
        ("x", point.get("x")?),
        ("y", point.get("y")?),
        ("width", J::Num(0.0)),
        ("height", J::Num(0.0)),
    ]))
}

struct Grid {
    xs: Vec<f64>,
    ys: Vec<f64>,
    mid_x: Option<f64>,
    mid_y: Option<f64>,
    from: P,
    to: P,
    obstacles: [J; 2],
}

/// `set.add(n)`: numbers compare as SameValueZero.
fn add(set: &mut Vec<f64>, n: f64) {
    // `Set.prototype.add` stores -0 as 0.
    let n = if n == 0.0 { 0.0 } else { n };
    if !set.iter().any(|m| *m == n || (m.is_nan() && n.is_nan())) {
        set.push(n);
    }
}

fn elbow_grid(start: &J, end: &J, start_side: &J, end_side: &J) -> R<Grid> {
    let a = as_box(start)?;
    let b = as_box(end)?;
    let start_box = start.get("box")?;
    let end_box = end.get("box")?;
    let start_stub = if start_box.truthy() {
        stub_length(&a, &b, start_side)?
    } else {
        0.0
    };
    let end_stub = if end_box.truthy() {
        stub_length(&b, &a, end_side)?
    } else {
        0.0
    };
    let from_at = attachment(start, start_side)?;
    let from = along(&from_at, outward_or_fail(start_side)?, start_stub)?;
    let to_at = attachment(end, end_side)?;
    let to = along(&to_at, outward_or_fail(end_side)?, end_stub)?;
    let mid_x = midline(
        a.x()?,
        a.x()? + a.n("width")?,
        b.x()?,
        b.x()? + b.n("width")?,
    );
    let mid_y = midline(
        a.y()?,
        a.y()? + a.n("height")?,
        b.y()?,
        b.y()? + b.n("height")?,
    );
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for n in [from.0, to.0] {
        add(&mut xs, n);
    }
    for n in [from.1, to.1] {
        add(&mut ys, n);
    }
    for b in [&start_box, &end_box] {
        if !b.truthy() {
            continue;
        }
        let (x, y, w, h) = (b.x()?, b.y()?, b.n("width")?, b.n("height")?);
        add(&mut xs, x - ELBOW_STUB);
        add(&mut xs, x + w + ELBOW_STUB);
        add(&mut xs, x + w / 2.0);
        add(&mut ys, y - ELBOW_STUB);
        add(&mut ys, y + h + ELBOW_STUB);
        add(&mut ys, y + h / 2.0);
    }
    if let Some(m) = mid_x {
        add(&mut xs, m);
    }
    if let Some(m) = mid_y {
        add(&mut ys, m);
    }
    crate::js::sort(&mut xs, |p, q| p - q);
    crate::js::sort(&mut ys, |p, q| p - q);
    Ok(Grid {
        xs,
        ys,
        mid_x,
        mid_y,
        from,
        to,
        obstacles: [start_box, end_box],
    })
}

#[derive(Clone, Copy)]
struct State {
    cost: f64,
    tie: f64,
    i: i64,
    j: i64,
    direction: i64,
    previous: Option<usize>,
}

fn cheaper(a: &State, b: &State) -> bool {
    a.cost < b.cost - EPSILON || ((a.cost - b.cost).abs() <= EPSILON && a.tie < b.tie)
}

/// `list.indexOf(n)`: strict equality, so NaN is never found.
fn index_of(list: &[f64], n: f64) -> i64 {
    list.iter().position(|m| *m == n).map_or(-1, |i| i as i64)
}

/// `list[i]`, NaN where JavaScript reads `undefined` and does arithmetic with it.
fn coord(list: &[f64], i: i64) -> f64 {
    usize::try_from(i)
        .ok()
        .and_then(|i| list.get(i))
        .copied()
        .unwrap_or(f64::NAN)
}

fn steps_from(grid: &Grid, state: &State, id: usize) -> R<Vec<State>> {
    let mut steps = Vec::new();
    for direction in 0..4i64 {
        if direction == (state.direction + 2) % 4 {
            continue;
        }
        let step = OUTWARD[direction as usize];
        let i = state.i + sign(step.0) as i64;
        let j = state.j + sign(step.1) as i64;
        if i < 0 || j < 0 || i >= grid.xs.len() as i64 || j >= grid.ys.len() as i64 {
            continue;
        }
        let p = (coord(&grid.xs, state.i), coord(&grid.ys, state.j));
        let q = (coord(&grid.xs, i), coord(&grid.ys, j));
        let mut crosses = false;
        for b in &grid.obstacles {
            if crosses_box(p, q, b)? {
                crosses = true;
                break;
            }
        }
        if crosses {
            continue;
        }
        let length = (q.0 - p.0).abs() + (q.1 - p.1).abs();
        let on_midline = if step.0 == 0.0 {
            grid.mid_x == Some(q.0)
        } else {
            grid.mid_y == Some(q.1)
        };
        let turn = if direction == state.direction {
            0.0
        } else {
            BEND_COST
        };
        steps.push(State {
            cost: state.cost + length + turn + if on_midline { 0.0 } else { OFF_MIDLINE_COST },
            tie: state.tie - (if step.0 == 0.0 { q.0 } else { q.1 }) * length,
            i,
            j,
            direction,
            previous: Some(id),
        });
    }
    Ok(steps)
}

fn cheapest_walk(grid: &Grid, start_side: &J, end_side: &J) -> R<Option<(State, Vec<State>)>> {
    let target = (index_of(&grid.xs, grid.to.0), index_of(&grid.ys, grid.to.1));
    let arrival = side_index(&s(opposite(end_side)));
    let ylen = grid.ys.len() as i64;
    let key = |st: &State| (st.i * ylen + st.j) * 4 + st.direction;
    let mut arena: Vec<State> = Vec::new();
    let mut best: HashMap<i64, usize> = HashMap::new();
    let mut open: Vec<usize> = Vec::new();
    let offer = |arena: &mut Vec<State>,
                 open: &mut Vec<usize>,
                 best: &mut HashMap<i64, usize>,
                 st: State| {
        if let Some(&known) = best.get(&key(&st))
            && !cheaper(&st, &arena[known])
        {
            return;
        }
        arena.push(st);
        best.insert(key(&st), arena.len() - 1);
        open.push(arena.len() - 1);
    };
    offer(
        &mut arena,
        &mut open,
        &mut best,
        State {
            cost: 0.0,
            tie: 0.0,
            i: index_of(&grid.xs, grid.from.0),
            j: index_of(&grid.ys, grid.from.1),
            direction: side_index(start_side),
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
        let id = open.remove(index);
        let state = arena[id];
        if best.get(&key(&state)) != Some(&id) {
            continue;
        }
        if let Some(d) = &done
            && state.cost > d.cost + EPSILON
        {
            break;
        }
        if state.i == target.0 && state.j == target.1 {
            let extra = if state.direction == arrival {
                0.0
            } else {
                BEND_COST
            };
            let arrived = State {
                cost: state.cost + extra,
                ..state
            };
            if done.as_ref().is_none_or(|d| cheaper(&arrived, d)) {
                done = Some(arrived);
            }
            continue;
        }
        for next in steps_from(grid, &state, id)? {
            offer(&mut arena, &mut open, &mut best, next);
        }
    }
    Ok(done.map(|d| (d, arena)))
}

/// Drops repeated points and points in the middle of a straight run.
pub fn simplify(points: Vec<J>) -> R<Vec<J>> {
    let same = |a: &J, b: &J| (a.num() - b.num()).abs() < EPSILON;
    let mut result: Vec<J> = Vec::new();
    for point in points {
        let n = result.len();
        let last = result.last().cloned().unwrap_or(J::Undef);
        if last.truthy()
            && same(&last.get("x")?, &point.get("x")?)
            && same(&last.get("y")?, &point.get("y")?)
        {
            continue;
        }
        let before = if n >= 2 {
            result[n - 2].clone()
        } else {
            J::Undef
        };
        if before.truthy()
            && last.truthy()
            && ((same(&before.get("x")?, &last.get("x")?)
                && same(&last.get("x")?, &point.get("x")?))
                || (same(&before.get("y")?, &last.get("y")?)
                    && same(&last.get("y")?, &point.get("y")?)))
        {
            result.pop();
        }
        result.push(point);
    }
    Ok(result)
}

pub fn elbow_route(start: &J, end: &J, sides: &J, gaps: &J) -> R<J> {
    let (start_side, end_side) = sides.pair_named("sides")?;
    if !matches!(start, J::Obj(_)) && !matches!(start, J::Null) {
        return Err("TypeError: Cannot read properties of undefined (reading 'x')".into());
    }
    // The ends are read before the grid, as the original reads them, so a bad side fails on
    // the same line.
    // The end's joint is read first and destructures a bad side; the start's outward
    // direction is read, so an unboxed end reports the `x` read.
    route_side(end, &end_side)?;
    if matches!(end, J::Obj(_)) && start.get("box")?.truthy() {
        outward_or_fail(&start_side)?;
    }
    let end_outward = if end.get("box")?.truthy() {
        outward_or_fail(&end_side)?
    } else {
        outward_read(&end_side)?
    };
    let from = along(
        &attachment(start, &start_side)?,
        outward_read(&start_side)?,
        gaps.at(0)?.num(),
    )?;
    let to = along(&attachment(end, &end_side)?, end_outward, gaps.at(1)?.num())?;
    let grid = elbow_grid(start, end, &start_side, &end_side)?;
    let Some((walk, arena)) = cheapest_walk(&grid, &start_side, &end_side)? else {
        return Ok(J::Null);
    };
    let read = |list: &[f64], i: i64| {
        usize::try_from(i)
            .ok()
            .and_then(|i| list.get(i))
            .map_or(J::Undef, |n| J::Num(*n))
    };
    let mut turns = Vec::new();
    let mut state = Some(walk);
    while let Some(st) = state {
        turns.push(obj(vec![
            ("x", read(&grid.xs, st.i)),
            ("y", read(&grid.ys, st.j)),
        ]));
        state = st.previous.map(|id| arena[id]);
    }
    turns.reverse();
    let mut points = vec![jp(from)];
    points.extend(turns);
    points.push(jp(to));
    Ok(straight_pieces(&simplify(points)?))
}

struct RouteSide {
    at: J,
    direction: &'static str,
    joint: J,
}

fn route_side(end: &J, side: &J) -> R<RouteSide> {
    let at = attachment(end, side)?;
    let direction = if side.is("LEFT") || side.is("RIGHT") {
        "HORIZONTAL"
    } else {
        "VERTICAL"
    };
    let joint = if end.get("box")?.truthy() {
        jp(along(&at, outward_or_fail(side)?, ELBOW_STUB)?)
    } else {
        at.clone()
    };
    Ok(RouteSide {
        at,
        direction,
        joint,
    })
}

fn line_of(control: &J) -> R<J> {
    let position = |key| control.get("position")?.get(key);
    if control.get("direction")?.is("VERTICAL") {
        position("x")
    } else {
        position("y")
    }
}

fn meet(from: &J, direction: &J, to: J) -> R<J> {
    Ok(if direction.is("HORIZONTAL") {
        obj(vec![("x", to), ("y", from.get("y")?)])
    } else {
        obj(vec![("x", from.get("x")?), ("y", to)])
    })
}

/// `point` moved `distance` towards `toward`.
fn towards(point: &J, toward: &J, distance: f64) -> R<J> {
    let (tx, ty) = xy(toward)?;
    let (px, py) = xy(point)?;
    let length = hypot(tx - px, ty - py);
    if length < EPSILON {
        return Ok(point.clone());
    }
    Ok(jp(along(
        point,
        ((tx - px) / length, (ty - py) / length),
        distance,
    )?))
}

fn inset(point: &J, toward: &J, gap: f64) -> R<J> {
    let length = hypot(toward.x()? - point.x()?, toward.y()? - point.y()?);
    if length <= gap {
        Ok(point.clone())
    } else {
        towards(point, toward, gap)
    }
}

struct Walker {
    points: Vec<J>,
    at: J,
    direction: J,
    joint: J,
}

impl Walker {
    fn turn_onto(&mut self, line: J, line_direction: J) -> R<()> {
        if strict_eq(&line_direction, &self.direction) {
            let horizontal = self.direction.is("HORIZONTAL");
            let to = self.joint.get(if horizontal { "x" } else { "y" })?;
            let across = meet(&self.at, &self.direction, to)?;
            self.points.push(across.clone());
            self.at = across;
            self.direction = s(if horizontal { "VERTICAL" } else { "HORIZONTAL" });
        }
        self.at = meet(&self.at, &self.direction, line)?;
        self.points.push(self.at.clone());
        self.direction = line_direction;
        Ok(())
    }
}

pub fn controlled_elbow_route(start: &J, end: &J, sides: &J, gaps: &J, controls: &J) -> R<J> {
    let (start_side, end_side) = sides.pair()?;
    let (start_gap, end_gap) = gaps.pair()?;
    let from = route_side(start, &start_side)?;
    let to = route_side(end, &end_side)?;
    let mut walk = Walker {
        points: vec![from.at.clone()],
        at: from.at.clone(),
        direction: s(from.direction),
        joint: from.joint.clone(),
    };
    let items = controls.each_list("controls")?;
    for (index, control) in items.iter().enumerate() {
        let next = items.get(index + 1).cloned().unwrap_or(J::Undef);
        walk.turn_onto(line_of(control)?, control.get("direction")?)?;
        walk.joint =
            if next.truthy() && strict_eq(&next.get("direction")?, &control.get("direction")?) {
                let a = control.get("position")?;
                let b = next.get("position")?;
                pt((a.x()? + b.x()?) / 2.0, (a.y()? + b.y()?) / 2.0)
            } else {
                to.joint.clone()
            };
    }
    let line = to.at.get(if to.direction == "HORIZONTAL" {
        "y"
    } else {
        "x"
    })?;
    walk.turn_onto(line, s(to.direction))?;
    walk.points.push(to.at.clone());
    let mut route = simplify(walk.points)?;
    if route.len() < 2 {
        return Ok(straight_pieces(&[from.at.clone(), from.at]));
    }
    route[0] = inset(&route[0], &route[1], start_gap.num())?;
    let n = route.len();
    let last = route[n - 1].clone().or(to.at);
    let before = route[n - 2].clone().or(from.at);
    route[n - 1] = inset(&last, &before, end_gap.num())?;
    Ok(straight_pieces(&route))
}

pub fn controlled_curve_route(start: &J, end: &J, sides: &J, gaps: &J, handles: &J) -> R<J> {
    let (start_side, end_side) = sides.pair()?;
    let (start_gap, end_gap) = gaps.pair()?;
    let (start_handle, end_handle) = handles.pair()?;
    let from = towards(
        &attachment(start, &start_side)?,
        &start_handle,
        start_gap.num(),
    )?;
    let to = towards(&attachment(end, &end_side)?, &end_handle, end_gap.num())?;
    let handle_from = pt(start_handle.x()? - from.x()?, start_handle.y()? - from.y()?);
    let handle_to = pt(end_handle.x()? - to.x()?, end_handle.y()? - to.y()?);
    Ok(J::Arr(vec![piece(from, to, handle_from, handle_to)]))
}

fn control_points(pieces: &[J]) -> R<Vec<J>> {
    let mut out = Vec::new();
    for p in slice(pieces, 1.0, Some(-1.0)) {
        let from = p.get("from")?;
        let to = p.get("to")?;
        let vertical = (from.x()? - to.x()?).abs() < EPSILON;
        if vertical && (from.y()? - to.y()?).abs() < EPSILON {
            continue;
        }
        out.push(obj(vec![
            (
                "position",
                pt((from.x()? + to.x()?) / 2.0, (from.y()? + to.y()?) / 2.0),
            ),
            (
                "direction",
                s(if vertical { "VERTICAL" } else { "HORIZONTAL" }),
            ),
        ]));
    }
    Ok(out)
}

pub fn elbow_control_points(pieces: &J) -> R<J> {
    match pieces {
        J::Arr(items) => Ok(J::Arr(control_points(items)?)),
        // `pieces.slice(...)` of a string returns a string, which then has no `flatMap`.
        J::Str(_) => Err("TypeError: pieces.slice(...).flatMap is not a function".into()),
        J::Null => Err("TypeError: Cannot read properties of null (reading 'slice')".into()),
        J::Undef => Err("TypeError: Cannot read properties of undefined (reading 'slice')".into()),
        _ => Err("TypeError: pieces.slice is not a function".into()),
    }
}

pub fn elbow_joints(start: &J, end: &J, sides: &J) -> R<J> {
    let (start_side, end_side) = sides.pair()?;
    let a = route_side(start, &start_side)?.joint;
    let b = route_side(end, &end_side)?.joint;
    Ok(J::Arr(vec![a, b]))
}

/// `index + 1`, a string index concatenating as JavaScript's `+` does.
fn plus_one(index: &J) -> f64 {
    match index {
        J::Str(_) | J::Arr(_) | J::Obj(_) => {
            let mut text = index.to_string16();
            text.push(u16::from(b'1'));
            J::Str(text).num()
        }
        _ => index.num() + 1.0,
    }
}

pub fn drag_elbow_segment(pieces: &J, joints: &J, index: &J, offset: &J) -> R<J> {
    let (start_joint, end_joint) = joints.pair()?;
    let items = pieces.at_list("pieces")?;
    let len = items.len();
    let at = super::jsv::relative(index.num(), len);
    let p = if at >= 0.0 && at < len as f64 {
        items[at as usize].clone()
    } else {
        J::Undef
    };
    if !p.truthy() || index.num() < 0.0 {
        if matches!(pieces, J::Str(_)) {
            return Err("TypeError: pieces.slice(...).flatMap is not a function".into());
        }
        return Ok(J::Arr(control_points(&items)?));
    }
    let from = p.get("from")?;
    let to = p.get("to")?;
    let vertical = (from.x()? - to.x()?).abs() < EPSILON;
    let (direction, across) = if vertical {
        ("VERTICAL", "HORIZONTAL")
    } else {
        ("HORIZONTAL", "VERTICAL")
    };
    let x = (from.x()? + to.x()?) / 2.0;
    let y = (from.y()? + to.y()?) / 2.0;
    let position = if vertical {
        obj(vec![("x", offset.clone()), ("y", J::Num(y))])
    } else {
        obj(vec![("x", J::Num(x)), ("y", offset.clone())])
    };
    if matches!(pieces, J::Str(_)) {
        return Err("TypeError: pieces.slice(...).flatMap is not a function".into());
    }
    let moved = obj(vec![("position", position), ("direction", s(direction))]);
    let joint = |position: J| obj(vec![("position", position), ("direction", s(across))]);
    let mut out = if strict_eq(index, &J::Num(0.0)) {
        vec![joint(start_joint)]
    } else {
        control_points(&slice(&items, 0.0, Some(plus_one(index))))?
    };
    out.push(moved);
    if strict_eq(index, &J::Num(len as f64 - 1.0)) {
        out.push(joint(end_joint));
    } else {
        out.extend(control_points(&slice(&items, index.num(), None))?);
    }
    Ok(J::Arr(out))
}

fn touches(a: &J, b: &J) -> R<bool> {
    let (ax, ay, aw, ah) = (a.x()?, a.y()?, a.n("width")?, a.n("height")?);
    let (bx, by, bw, bh) = (b.x()?, b.y()?, b.n("width")?, b.n("height")?);
    let meet_x = ax <= bx + bw && bx <= ax + aw;
    let meet_y = ay <= by + bh && by <= ay + ah;
    let overlap_x = ax < bx + bw && bx < ax + aw;
    let overlap_y = ay < by + bh && by < ay + ah;
    Ok((overlap_x && meet_y) || (meet_x && overlap_y))
}

fn unit(from: P, to: P) -> P {
    let length = hypot(to.0 - from.0, to.1 - from.1);
    if length == 0.0 {
        (0.0, 0.0)
    } else {
        ((to.0 - from.0) / length, (to.1 - from.1) / length)
    }
}

fn straight_anchor(end: &J) -> R<J> {
    let b = end.get("box")?;
    if !b.truthy() {
        return end.get("point");
    }
    let sides = sides_for(&end.get("magnet")?);
    if sides.len() == 1 {
        return Ok(jp(side_midpoint(&b, &s(sides[0]))?));
    }
    Ok(pt(
        b.x()? + b.n("width")? / 2.0,
        b.y()? + b.n("height")? / 2.0,
    ))
}

fn straight_route(start: &J, end: &J, (start_gap, end_gap): P) -> R<J> {
    let from = straight_anchor(start)?;
    let to = straight_anchor(end)?;
    let start_box = start.get("box")?;
    let exit = if start_box.truthy() {
        jp(exit_point(&start_box, xy(&from)?, xy(&to)?)?)
    } else {
        from.clone()
    };
    let end_box = end.get("box")?;
    let entry = if end_box.truthy() {
        jp(exit_point(&end_box, xy(&to)?, xy(&from)?)?)
    } else {
        to
    };
    let direction = unit(xy(&exit)?, xy(&entry)?);
    Ok(straight_pieces(&[
        jp(along(&exit, direction, start_gap)?),
        jp(along(&entry, direction, -end_gap)?),
    ]))
}

fn curved_route(start: &J, end: &J, start_side: &J, end_side: &J, (sg, eg): P) -> R<J> {
    let edge_from = attachment(start, start_side)?;
    let edge_to = attachment(end, end_side)?;
    let start_out = outward_or_fail(start_side)?;
    let end_out = outward_or_fail(end_side)?;
    let from = along(&edge_from, start_out, sg)?;
    let to = along(&edge_to, end_out, eg)?;
    let vertical = start_side.is("TOP") || start_side.is("BOTTOM");
    let offset = if vertical {
        from.0 - to.0
    } else {
        from.1 - to.1
    };
    if offset.abs() < EPSILON && end_side.is(opposite(start_side)) {
        return Ok(straight_pieces(&[jp(from), jp(to)]));
    }
    let handle =
        CURVE_HANDLE_RATIO * hypot(edge_to.x()? - edge_from.x()?, edge_to.y()? - edge_from.y()?);
    let out = |(x, y): P, length: f64| pt(0.0 + x * length, 0.0 + y * length);
    Ok(J::Arr(vec![piece(
        jp(from),
        jp(to),
        out(start_out, max(0.0, handle - sg)),
        out(end_out, max(0.0, handle - eg)),
    )]))
}

pub fn route_connector(
    line_type: &J,
    start: &J,
    end: &J,
    stroke_weight: &J,
    controls: Option<J>,
) -> R<J> {
    let controls = match controls {
        None | Some(J::Undef) => obj(vec![("points", J::Arr(Vec::new())), ("curve", J::Null)]),
        Some(c) => c,
    };
    let weight = stroke_weight.num();
    let start_gap = if start.get("magnet")?.is("NONE") {
        0.0
    } else {
        connector_end_gap(start, weight, &s("start"))?
    };
    let end_gap = if end.get("magnet")?.is("NONE") {
        0.0
    } else {
        connector_end_gap(end, weight, &s("end"))?
    };
    let gaps = (start_gap, end_gap);
    if line_type.is("STRAIGHT") {
        return straight_route(start, end, gaps);
    }
    let (start_side, end_side) = connector_sides(start, end)?;
    let start_box = start.get("box")?;
    if start_box.truthy() {
        let end_box = end.get("box")?;
        if end_box.truthy() && touches(&start_box, &end_box)? {
            let at = jp(side_midpoint(&start_box, &s(start_side))?);
            return Ok(J::Arr(vec![piece(at.clone(), at, zero(), zero())]));
        }
    }
    let sides = J::Arr(vec![s(start_side), s(end_side)]);
    let gap_list = J::Arr(vec![J::Num(start_gap), J::Num(end_gap)]);
    if line_type.is("CURVED") {
        let curve = controls.get("curve")?;
        if curve.truthy() {
            return controlled_curve_route(start, end, &sides, &gap_list, &curve);
        }
        let curve_end_side = if end.get("box")?.truthy() || !start.get("box")?.truthy() {
            end_side
        } else {
            opposite(&s(start_side))
        };
        return curved_route(start, end, &s(start_side), &s(curve_end_side), gaps);
    }
    let points = controls.get("points")?;
    if points.get("length")?.num() > 0.0 {
        return controlled_elbow_route(start, end, &sides, &gap_list, &points);
    }
    let route = elbow_route(start, end, &sides, &gap_list)?;
    Ok(route.or(J::Arr(Vec::new())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simplify_drops_runs() {
        let points = vec![pt(0.0, 0.0), pt(5.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)];
        assert_eq!(simplify(points).map(|p| p.len()), Ok(3));
    }

    #[test]
    fn plus_one_concatenates_strings() {
        assert_eq!(plus_one(&s("1")), 11.0);
        assert_eq!(plus_one(&J::Num(1.0)), 2.0);
    }

    #[test]
    fn sides_list_is_ordered() {
        assert_eq!(
            super::super::geo::SIDES[side_index(&s("LEFT")) as usize],
            "LEFT"
        );
    }
}
