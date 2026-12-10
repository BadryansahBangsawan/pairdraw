//! `ancestor-turn.ts`: the turn and flips a layer and its ancestors apply to local points, on
//! plain numbers. `rust/ancestor-turn-rs` reads JavaScript values into these and gates them.

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

use ferrigura_jsmath::node::{cos, sin};

use super::super::coordinate::{js_max, js_min};
use super::super::truthy_id;
use super::super::values::{bool_truthy, num};
use crate::types::{JsString, SceneNode};

/// `VisualBounds` (ancestor-turn.ts:4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisualBounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// A turn without moves: (x, y) goes to (a·x + b·y, c·x + d·y).
pub type Turn = [f64; 4];

/// `AncestorTurn` (ancestor-turn.ts:24): `None` is the `UNTURNED` reference itself, which callers
/// compare by identity; `Some([1, 0, 0, 1])` is an equal array that is not it.
pub type AncestorTurn = Option<Turn>;

/// `UNTURNED` (ancestor-turn.ts:26).
pub const UNTURNED: AncestorTurn = None;
const IDENTITY: Turn = [1.0, 0.0, 0.0, 1.0];

/// `degToRad` (ancestor-turn.ts:28).
pub fn deg_to_rad(degrees: f64) -> f64 {
    (degrees * PI) / 180.0
}

/// `rotatePoint` (ancestor-turn.ts:32), with V8's sine and cosine.
pub fn rotate_point(px: f64, py: f64, cx: f64, cy: f64, rad: f64) -> (f64, f64) {
    let (c, s) = (cos(rad), sin(rad));
    (
        cx + (px - cx) * c - (py - cy) * s,
        cy + (px - cx) * s + (py - cy) * c,
    )
}

/// `Math.min(a, b, c, d)`.
pub fn min4(v: [f64; 4]) -> f64 {
    js_min(js_min(js_min(v[0], v[1]), v[2]), v[3])
}

/// `Math.max(a, b, c, d)`.
pub fn max4(v: [f64; 4]) -> f64 {
    js_max(js_max(js_max(v[0], v[1]), v[2]), v[3])
}

/// `applyTurn` (ancestor-turn.ts:76).
pub fn apply_turn(turn: &Turn, x: f64, y: f64) -> (f64, f64) {
    (turn[0] * x + turn[1] * y, turn[2] * x + turn[3] * y)
}

/// `TurnedBox` (ancestor-turn.ts:11) as the numbers the functions read.
#[derive(Clone, Copy, Debug)]
pub struct TurnedBox {
    /// `type === 'LINE'`: the rotation pivots on (0, 0).
    pub line: bool,
    pub width: f64,
    pub height: f64,
    /// The rotation when `(rotation ?? 0) !== 0`, else `None`.
    pub rotation: Option<f64>,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl TurnedBox {
    pub fn of(node: &SceneNode) -> Self {
        TurnedBox {
            line: node.type_.value().is_some_and(|t| t.as_str() == "LINE"),
            width: num(&node.width),
            height: num(&node.height),
            rotation: node.rotation.value().copied().filter(|r| *r != 0.0),
            flip_x: bool_truthy(&node.flip_x),
            flip_y: bool_truthy(&node.flip_y),
        }
    }

    /// `isTurned` (ancestor-turn.ts:41).
    pub fn is_turned(&self) -> bool {
        self.rotation.is_some() || self.flip_x || self.flip_y
    }

    /// `transformLocalPoint` (ancestor-turn.ts:50).
    pub fn transform_local_point(&self, x: f64, y: f64) -> (f64, f64) {
        let (mut x, mut y) = (x, y);
        if let Some(rotation) = self.rotation {
            let (cx, cy) = if self.line {
                (0.0, 0.0)
            } else {
                (self.width / 2.0, self.height / 2.0)
            };
            (x, y) = rotate_point(x, y, cx, cy, deg_to_rad(rotation));
        }
        if self.flip_x {
            x = self.width - x;
        }
        if self.flip_y {
            y = self.height - y;
        }
        (x, y)
    }

    /// `unturnedTopLeft(node, origin)` (ancestor-turn.ts:68).
    pub fn unturned_top_left(&self, origin: (f64, f64)) -> (f64, f64) {
        let (ox, oy) = self.transform_local_point(0.0, 0.0);
        (origin.0 - ox, origin.1 - oy)
    }

    /// `childrenTurn(node, ancestors)` (ancestor-turn.ts:83).
    pub fn children_turn(&self, ancestors: AncestorTurn) -> AncestorTurn {
        if !self.is_turned() {
            return ancestors;
        }
        let turn = ancestors.unwrap_or(IDENTITY);
        let (ox, oy) = self.transform_local_point(0.0, 0.0);
        let (ax, ay) = self.transform_local_point(1.0, 0.0);
        let (bx, by) = self.transform_local_point(0.0, 1.0);
        let x = apply_turn(&turn, ax - ox, ay - oy);
        let y = apply_turn(&turn, bx - ox, by - oy);
        Some([x.0, y.0, x.1, y.1])
    }

    /// `turnedLocalPoint(node, point, ancestors)` (ancestor-turn.ts:141).
    pub fn turned_local_point(&self, x: f64, y: f64, ancestors: AncestorTurn) -> (f64, f64) {
        let turned = self.transform_local_point(x, y);
        let Some(turn) = ancestors else {
            return turned;
        };
        let (ox, oy) = self.transform_local_point(0.0, 0.0);
        let (mx, my) = apply_turn(&turn, turned.0 - ox, turned.1 - oy);
        (ox + mx, oy + my)
    }

    /// `transformedLocalBounds(node, local, abs, ancestors)` (ancestor-turn.ts:153); `local` is
    /// `(x, y, width, height)`.
    pub fn transformed_local_bounds(
        &self,
        local: (f64, f64, f64, f64),
        abs: (f64, f64),
        ancestors: AncestorTurn,
    ) -> VisualBounds {
        let (x, y, w, h) = local;
        let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .map(|(px, py)| self.turned_local_point(px, py, ancestors));
        let xs = corners.map(|p| p.0);
        let ys = corners.map(|p| p.1);
        VisualBounds {
            min_x: abs.0 + min4(xs),
            min_y: abs.1 + min4(ys),
            max_x: abs.0 + max4(xs),
            max_y: abs.1 + max4(ys),
        }
    }
}

/// `ancestorTurnOf(nodeId, getNode, cache)` (ancestor-turn.ts:100) over the graph's nodes.
pub fn ancestor_turn_of<'g>(
    node_id: &JsString,
    get_node: &impl Fn(&JsString) -> Option<&'g SceneNode>,
    cache: &mut HashMap<JsString, AncestorTurn>,
) -> AncestorTurn {
    let Some(mut parent_id) = get_node(node_id).and_then(|n| truthy_id(&n.parent_id)) else {
        return UNTURNED;
    };
    if let Some(cached) = cache.get(parent_id) {
        return *cached;
    }
    let mut chain: Vec<(&SceneNode, &JsString)> = Vec::new();
    let mut visited: HashSet<&JsString> = HashSet::from([node_id]);
    let mut turn = UNTURNED;
    let mut hit_cycle = false;
    loop {
        if visited.contains(&parent_id) {
            hit_cycle = true;
            break;
        }
        if let Some(cached) = cache.get(parent_id) {
            turn = *cached;
            break;
        }
        visited.insert(parent_id);
        let Some(parent) = get_node(parent_id) else {
            break;
        };
        chain.push((parent, parent_id));
        match truthy_id(&parent.parent_id) {
            Some(next) => parent_id = next,
            None => break,
        }
    }
    for (parent, id) in chain.iter().rev() {
        turn = TurnedBox::of(parent).children_turn(turn);
        if !hit_cycle {
            cache.insert((*id).clone(), turn);
        }
    }
    turn
}
