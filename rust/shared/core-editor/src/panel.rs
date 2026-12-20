//! The numbers Figma's Design panel shows for a layer and the edits that make it show a typed
//! value (`packages/core/src/geometry/figma.ts`): two-decimal numbers, the turned layer's box on
//! the canvas, and its counterclockwise angle.

use ferrigura_jsmath::node::atan2;
use scene_graph::matrix::{Mat3, invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::extra::FITTED_CONTAINER_TYPES;
use scene_graph::types::SceneNode;

use crate::{kind, truthy_parent};

/// `Math.round(x)`.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `panelNumber(value)` (figma.ts:11): rounded to two decimals; `-0` reads as `0`.
pub fn panel_number(value: f64) -> f64 {
    js_round(value * 100.0) / 100.0 + 0.0
}

/// `figmaRotation(matrix)` (figma.ts:20): counterclockwise degrees in (-180, 180].
pub fn figma_rotation(m: &Mat3) -> f64 {
    let degrees = (atan2(-m[3], m[0]) * 180.0) / std::f64::consts::PI;
    let rounded = js_round(degrees * 1e6) / 1e6;
    if (degrees - rounded).abs() < 1e-9 {
        rounded + 0.0
    } else {
        degrees
    }
}

fn parent<'a>(node: &SceneNode, g: &'a Graph) -> Option<&'a SceneNode> {
    truthy_parent(node).and_then(|id| g.node(id))
}

fn fitted(node: &SceneNode) -> bool {
    FITTED_CONTAINER_TYPES
        .iter()
        .any(|t| t.as_str() == kind(node))
}

fn is_canvas(node: &SceneNode) -> bool {
    kind(node) == "CANVAS"
}

/// `containerOf(node, graph)` (figma.ts:28): the nearest ancestor that is not a group.
fn container_of<'a>(node: &SceneNode, g: &'a Graph) -> Option<&'a SceneNode> {
    let mut current = parent(node, g);
    while let Some(p) = current
        && fitted(p)
    {
        current = parent(p, g);
    }
    current
}

/// `panelPosition(node, graph)` (figma.ts:40): the top-left of the layer's box on the canvas,
/// from its container's box.
pub fn panel_position(node: &SceneNode, g: &Graph) -> (f64, f64) {
    let bounds = g.axis_aligned_world_bounds(node);
    let origin = match container_of(node, g) {
        Some(container) if !is_canvas(container) => {
            let b = g.axis_aligned_world_bounds(container);
            (b.x, b.y)
        }
        _ => (0.0, 0.0),
    };
    (bounds.x - origin.0, bounds.y - origin.1)
}

/// `panelRotation(node, graph)` (figma.ts:51): on the canvas, counterclockwise, -180 as 180.
pub fn panel_rotation(node: &SceneNode, g: &Graph) -> f64 {
    let degrees = figma_rotation(&g.world_matrix_of(node));
    if degrees == -180.0 { 180.0 } else { degrees }
}

fn num(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

/// `panelPositionChange(node, graph, axis, value)` (figma.ts:57): the `(x, y)` that makes the
/// panel show `value` on the `horizontal` (X) or vertical (Y) axis.
pub fn panel_position_change(
    node: &SceneNode,
    g: &Graph,
    horizontal: bool,
    value: f64,
) -> (f64, f64) {
    let shown = panel_position(node, g);
    let delta = value - if horizontal { shown.0 } else { shown.1 };
    let parent_world = match parent(node, g) {
        Some(p) if !is_canvas(p) => g.world_matrix_of(p),
        _ => [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };
    let linear = [
        parent_world[0],
        parent_world[1],
        0.0,
        parent_world[3],
        parent_world[4],
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    let to_parent = invert(&linear).unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    let (dx, dy) = if horizontal {
        map_point(&to_parent, delta, 0.0)
    } else {
        map_point(&to_parent, 0.0, delta)
    };
    (num(&node.x) + dx, num(&node.y) + dy)
}

/// `panelRotationChange(node, graph, degrees)` (figma.ts:78): the stored rotation that makes the
/// panel show `degrees`, the shortest way round.
pub fn panel_rotation_change(node: &SceneNode, g: &Graph, degrees: f64) -> f64 {
    let world = g.world_matrix_of(node);
    let mirrored = world[0] * world[4] - world[1] * world[3] < 0.0;
    let turn = ((((degrees - panel_rotation(node, g) + 180.0) % 360.0) + 360.0) % 360.0) - 180.0;
    num(&node.rotation) + if mirrored { turn } else { -turn }
}

/// A number field's typed text read as a value (`evaluateNumberExpression`,
/// `packages/vue/src/controls/number-expression/evaluate.ts:101`): the value and its kind
/// (`absolute`, `relative` or `percent`), or the error's name.
pub fn evaluate_number_expression(
    expression: &str,
    current: f64,
    max: f64,
    mixed: bool,
) -> Result<(f64, &'static str), &'static str> {
    let source = expression.trim_matches(js_space);
    if source.is_empty() {
        return Err("empty");
    }
    if let Some(percent) = source.strip_suffix('%') {
        if !max.is_finite() {
            return Err("percent-requires-finite-max");
        }
        let (percentage, _) = evaluate_arithmetic(percent)?;
        let value = (max * percentage) / 100.0;
        return if value.is_finite() {
            Ok((value, "percent"))
        } else {
            Err("non-finite")
        };
    }
    let relative = source.starts_with(['+', '-', '*', '/']);
    if relative && mixed {
        return Err("relative-requires-value");
    }
    if relative && !current.is_finite() {
        return Err("non-finite");
    }
    let (value, _) = if relative {
        // `${current}` writes -0 as 0.
        evaluate_arithmetic(&format!("({}){source}", current + 0.0))?
    } else {
        evaluate_arithmetic(source)?
    };
    Ok((value, if relative { "relative" } else { "absolute" }))
}

/// JavaScript's `\s` and `String.prototype.trim` whitespace.
fn js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// `evaluateArithmetic(source)` (evaluate.ts:90).
fn evaluate_arithmetic(source: &str) -> Result<(f64, &'static str), &'static str> {
    let mut parser = Arithmetic {
        source: source.chars().collect(),
        index: 0,
    };
    let value = parser.parse().ok_or("syntax")?;
    if value.is_finite() {
        Ok((value, "absolute"))
    } else {
        Err("non-finite")
    }
}

/// `ArithmeticParser` (evaluate.ts:18): `+ - * /`, unary signs and parentheses over decimals.
struct Arithmetic {
    source: Vec<char>,
    index: usize,
}

impl Arithmetic {
    fn at(&self) -> Option<char> {
        self.source.get(self.index).copied()
    }

    fn parse(&mut self) -> Option<f64> {
        let value = self.expression()?;
        self.skip_whitespace();
        (self.index == self.source.len()).then_some(value)
    }

    fn expression(&mut self) -> Option<f64> {
        let mut value = self.term()?;
        self.skip_whitespace();
        while let Some(op @ ('+' | '-')) = self.at() {
            self.index += 1;
            let right = self.term()?;
            value = if op == '+' {
                value + right
            } else {
                value - right
            };
            self.skip_whitespace();
        }
        Some(value)
    }

    fn term(&mut self) -> Option<f64> {
        let mut value = self.unary()?;
        self.skip_whitespace();
        while let Some(op @ ('*' | '/')) = self.at() {
            self.index += 1;
            let right = self.unary()?;
            value = if op == '*' {
                value * right
            } else {
                value / right
            };
            self.skip_whitespace();
        }
        Some(value)
    }

    fn unary(&mut self) -> Option<f64> {
        self.skip_whitespace();
        match self.at() {
            Some(op @ ('+' | '-')) => {
                self.index += 1;
                let value = self.unary()?;
                Some(if op == '-' { -value } else { value })
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) -> Option<f64> {
        self.skip_whitespace();
        if self.at() == Some('(') {
            self.index += 1;
            let value = self.expression()?;
            self.skip_whitespace();
            if self.at() != Some(')') {
                return None;
            }
            self.index += 1;
            return Some(value);
        }
        // `/^(?:\d+(?:\.\d*)?|\.\d+)(?:e[+-]?\d+)?/i`
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        let start = self.index;
        let mut end = start;
        let src = &self.source;
        let digits_from = |mut i: usize| {
            while digit(src.get(i).copied()) {
                i += 1;
            }
            i
        };
        if digit(src.get(end).copied()) {
            end = digits_from(end);
            if src.get(end) == Some(&'.') {
                end = digits_from(end + 1);
            }
        } else if src.get(end) == Some(&'.') && digit(src.get(end + 1).copied()) {
            end = digits_from(end + 1);
        } else {
            return None;
        }
        if matches!(src.get(end), Some('e' | 'E')) {
            let mut i = end + 1;
            if matches!(src.get(i), Some('+' | '-')) {
                i += 1;
            }
            if digit(src.get(i).copied()) {
                end = digits_from(i);
            }
        }
        let text: String = src[start..end].iter().collect();
        self.index = end;
        text.parse::<f64>().ok()
    }

    fn skip_whitespace(&mut self) {
        while self.at().is_some_and(js_space) {
            self.index += 1;
        }
    }
}

/// `clampNumberValue(value, min, max)` (evaluate.ts:125): `Math.min(max, Math.max(min, value))`.
pub fn clamp_number_value(value: f64, min: f64, max: f64) -> f64 {
    let js_max = |a: f64, b: f64| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else {
            a.max(b)
        }
    };
    let js_min = |a: f64, b: f64| {
        if a.is_nan() || b.is_nan() {
            f64::NAN
        } else {
            a.min(b)
        }
    };
    js_min(max, js_max(min, value))
}

/// `normalizeNumberValue(value)` (evaluate.ts:129): `parseFloat(value.toPrecision(14))`.
pub fn normalize_number_value(value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    if value == 0.0 {
        return 0.0;
    }
    // The exact decimal expansion of a double has at most 767 significant digits; JS rounds the
    // exact value half up.
    let exact = format!("{:.800e}", value.abs());
    let (mantissa, exponent) = exact.split_once('e').unwrap_or((&exact, "0"));
    let mut digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
    let mut exponent: i32 = exponent.parse().unwrap_or(0);
    let round_up = digits.get(14).is_some_and(|d| *d >= b'5');
    digits.truncate(14);
    if round_up {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                digits.truncate(14);
                exponent += 1;
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&digits).into_owned();
    let parsed: f64 = format!("{}.{}e{exponent}", &text[..1], &text[1..])
        .parse()
        .unwrap_or(f64::NAN);
    if value < 0.0 { -parsed } else { parsed }
}
