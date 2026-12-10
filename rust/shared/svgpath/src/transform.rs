// svgpath 2.6.0 (https://github.com/fontello/svgpath), mirrored in Rust: `lib/matrix.js`,
// `lib/transform_parse.js`, `lib/ellipse.js` and the transform methods and `toString` of
// `lib/svgpath.js`. MIT License, Copyright (C) 2013-2015 by Vitaly Puzrin; the full text is in
// `lib.rs` and `LICENSE`.
//
// One known difference no caller reaches: an arc's sweep flag flipped by a mirroring matrix
// becomes the string `'0'` or `'1'` in svgpath, and a number here. Both print the same in
// `toString`; they differ only if `unarc` later reads that flag (`'0' === 0` is false in JS).

use std::sync::OnceLock;

use ferrigura_jsmath::node;
use regex::Regex;

use crate::{Seg, Step, abs, iterate, parse_state};

/// `combine(m1, m2)`.
fn combine(m1: [f64; 6], m2: [f64; 6]) -> [f64; 6] {
    [
        m1[0] * m2[0] + m1[2] * m2[1],
        m1[1] * m2[0] + m1[3] * m2[1],
        m1[0] * m2[2] + m1[2] * m2[3],
        m1[1] * m2[2] + m1[3] * m2[3],
        m1[0] * m2[4] + m1[2] * m2[5] + m1[4],
        m1[1] * m2[4] + m1[3] * m2[5] + m1[5],
    ]
}

/// `Matrix`: a queue of matrices `[a, b, c, d, e, f]` to apply, combined when first used.
#[derive(Clone, Debug, Default)]
pub struct Matrix {
    queue: Vec<[f64; 6]>,
}

impl Matrix {
    /// `new Matrix()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `matrix(m)`: the identity is skipped.
    pub fn matrix(&mut self, m: [f64; 6]) -> &mut Self {
        if m == [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] {
            return self;
        }
        self.queue.push(m);
        self
    }

    /// `translate(tx, ty)`.
    pub fn translate(&mut self, tx: f64, ty: f64) -> &mut Self {
        if tx != 0.0 || ty != 0.0 {
            self.queue.push([1.0, 0.0, 0.0, 1.0, tx, ty]);
        }
        self
    }

    /// `scale(sx, sy)`.
    pub fn scale(&mut self, sx: f64, sy: f64) -> &mut Self {
        if sx != 1.0 || sy != 1.0 {
            self.queue.push([sx, 0.0, 0.0, sy, 0.0, 0.0]);
        }
        self
    }

    /// `rotate(angle, rx, ry)`, in degrees around `(rx, ry)`.
    pub fn rotate(&mut self, angle: f64, rx: f64, ry: f64) -> &mut Self {
        if angle != 0.0 {
            self.translate(rx, ry);
            let rad = angle * std::f64::consts::PI / 180.0;
            let (cos, sin) = (node::cos(rad), node::sin(rad));
            self.queue.push([cos, sin, -sin, cos, 0.0, 0.0]);
            self.translate(-rx, -ry);
        }
        self
    }

    /// `skewX(angle)`, in degrees.
    pub fn skew_x(&mut self, angle: f64) -> &mut Self {
        if angle != 0.0 {
            let t = node::tan(angle * std::f64::consts::PI / 180.0);
            self.queue.push([1.0, 0.0, t, 1.0, 0.0, 0.0]);
        }
        self
    }

    /// `skewY(angle)`, in degrees.
    pub fn skew_y(&mut self, angle: f64) -> &mut Self {
        if angle != 0.0 {
            let t = node::tan(angle * std::f64::consts::PI / 180.0);
            self.queue.push([1.0, t, 0.0, 1.0, 0.0, 0.0]);
        }
        self
    }

    /// Whether nothing is queued.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// `toArray()`: the queue flattened into one matrix.
    pub fn to_array(&self) -> [f64; 6] {
        let Some((first, rest)) = self.queue.split_first() else {
            return [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        };
        rest.iter().fold(*first, |acc, m| combine(acc, *m))
    }

    /// `calc(x, y, isRelative)`: a point through the matrix, without its translation when
    /// relative (svgpath still adds `0`, which turns `-0` into `0`).
    pub fn calc(&self, x: f64, y: f64, is_relative: bool) -> (f64, f64) {
        if self.queue.is_empty() {
            return (x, y);
        }
        let m = self.to_array();
        let (e, f) = if is_relative {
            (0.0, 0.0)
        } else {
            (m[4], m[5])
        };
        (x * m[0] + y * m[2] + e, x * m[1] + y * m[3] + f)
    }
}

/// JavaScript's `\s`.
const JS_SPACE: &str =
    r"\t\n\x0B\x0C\r \xA0\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";

/// `CMD_SPLIT_RE`, with JavaScript's `\s` and `.` spelled out.
fn cmd_split_re() -> &'static Option<Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(&format!(
            r"[{JS_SPACE}]*(matrix|translate|scale|rotate|skewX|skewY)[{JS_SPACE}]*\([{JS_SPACE}]*([^\n\r\x{{2028}}\x{{2029}}]+?)[{JS_SPACE}]*\)[{JS_SPACE},]*"
        ))
        .ok()
    })
}

/// `PARAMS_SPLIT_RE`.
fn params_split_re() -> &'static Option<Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| Regex::new(&format!("[{JS_SPACE},]+")).ok())
}

/// `string.split(CMD_SPLIT_RE)`: the text between matches, with both capture groups.
fn split_commands(text: &str) -> Vec<&str> {
    let Some(re) = cmd_split_re() else {
        return vec![text];
    };
    let mut out = Vec::new();
    let mut last = 0;
    for caps in re.captures_iter(text) {
        let (Some(whole), Some(cmd), Some(params)) = (caps.get(0), caps.get(1), caps.get(2)) else {
            continue;
        };
        out.push(&text[last..whole.start()]);
        out.push(cmd.as_str());
        out.push(params.as_str());
        last = whole.end();
    }
    out.push(&text[last..]);
    out
}

/// `+i || 0`.
fn param(text: &str) -> f64 {
    let units: Vec<u16> = text.encode_utf16().collect();
    let n = js_value::ops::string_to_number(&units);
    if n.is_nan() || n == 0.0 { 0.0 } else { n }
}

/// `transformParse(transformString)`: the matrix of an SVG `transform` attribute. Commands with
/// the wrong number of parameters are ignored.
pub fn transform_parse(transform: &str) -> Matrix {
    let mut matrix = Matrix::new();
    let mut cmd: Option<&str> = None;
    for item in split_commands(transform) {
        if item.is_empty() {
            continue;
        }
        // `typeof operations[item] !== 'undefined'`: the operations object inherits
        // `Object.prototype`'s names too.
        if matches!(
            item,
            "matrix" | "scale" | "rotate" | "translate" | "skewX" | "skewY"
        ) || js_object::is_object_prototype_key(item)
        {
            cmd = Some(item);
            continue;
        }
        let params: Vec<f64> = match params_split_re() {
            Some(re) => re.split(item).map(param).collect(),
            None => vec![param(item)],
        };
        match (cmd, params.as_slice()) {
            (Some("matrix"), &[a, b, c, d, e, f]) => {
                matrix.matrix([a, b, c, d, e, f]);
            }
            (Some("scale"), &[s]) => {
                matrix.scale(s, s);
            }
            (Some("scale"), &[sx, sy]) => {
                matrix.scale(sx, sy);
            }
            (Some("rotate"), &[a]) => {
                matrix.rotate(a, 0.0, 0.0);
            }
            (Some("rotate"), &[a, rx, ry]) => {
                matrix.rotate(a, rx, ry);
            }
            (Some("translate"), &[tx]) => {
                matrix.translate(tx, 0.0);
            }
            (Some("translate"), &[tx, ty]) => {
                matrix.translate(tx, ty);
            }
            (Some("skewX"), &[a]) => {
                matrix.skew_x(a);
            }
            (Some("skewY"), &[a]) => {
                matrix.skew_y(a);
            }
            _ => {}
        }
    }
    matrix
}

/// The precision used to consider an ellipse as a circle.
const EPSILON: f64 = 0.000_000_000_1;

/// `Ellipse`: centred at 0, radii `rx`, `ry`, x-axis angle `ax` in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse {
    pub rx: f64,
    pub ry: f64,
    pub ax: f64,
}

impl Ellipse {
    /// `transform(m)`: the image of the ellipse under the linear part of `m`.
    pub fn transform(&mut self, m: [f64; 6]) -> &mut Self {
        let torad = std::f64::consts::PI / 180.0;
        let (c, s) = (node::cos(self.ax * torad), node::sin(self.ax * torad));
        let ma = [
            self.rx * (m[0] * c + m[2] * s),
            self.rx * (m[1] * c + m[3] * s),
            self.ry * (-m[0] * s + m[2] * c),
            self.ry * (-m[1] * s + m[3] * c),
        ];
        let j = ma[0] * ma[0] + ma[2] * ma[2];
        let k = ma[1] * ma[1] + ma[3] * ma[3];
        let mut d = ((ma[0] - ma[3]) * (ma[0] - ma[3]) + (ma[2] + ma[1]) * (ma[2] + ma[1]))
            * ((ma[0] + ma[3]) * (ma[0] + ma[3]) + (ma[2] - ma[1]) * (ma[2] - ma[1]));
        let jk = (j + k) / 2.0;
        if d < EPSILON * jk {
            self.rx = jk.sqrt();
            self.ry = self.rx;
            self.ax = 0.0;
            return self;
        }
        let l = ma[0] * ma[1] + ma[2] * ma[3];
        d = d.sqrt();
        let l1 = jk + d / 2.0;
        let l2 = jk - d / 2.0;
        self.ax = if l.abs() < EPSILON && (l1 - k).abs() < EPSILON {
            90.0
        } else {
            node::atan(if l.abs() > (l1 - k).abs() {
                (l1 - j) / l
            } else {
                l / (l1 - k)
            }) * 180.0
                / std::f64::consts::PI
        };
        if self.ax >= 0.0 {
            self.rx = l1.sqrt();
            self.ry = l2.sqrt();
        } else {
            self.ax += 90.0;
            self.rx = l2.sqrt();
            self.ry = l1.sqrt();
        }
        self
    }

    /// `isDegenerate()`: `rx` or `ry` is (almost) 0.
    pub fn is_degenerate(&self) -> bool {
        self.rx < EPSILON * self.ry || self.ry < EPSILON * self.rx
    }
}

/// `SvgPath`: parsed segments, the parse error, and the lazy transform stack.
#[derive(Clone, Debug)]
pub struct SvgPath {
    pub segments: Vec<Seg>,
    pub err: Vec<u16>,
    stack: Vec<Matrix>,
}

/// `x || 0`.
fn or_zero(x: Option<f64>) -> f64 {
    x.filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(0.0)
}

impl SvgPath {
    /// `new SvgPath(path)`.
    pub fn new(path: &[u16]) -> Self {
        let (segments, err) = parse_state(path);
        Self {
            segments,
            err,
            stack: Vec::new(),
        }
    }

    /// `translate(x [, y])`.
    pub fn translate(&mut self, x: f64, y: Option<f64>) -> &mut Self {
        let mut m = Matrix::new();
        m.translate(x, or_zero(y));
        self.stack.push(m);
        self
    }

    /// `scale(sx [, sy])`: `sy` is `sx` when missing or NaN.
    pub fn scale(&mut self, sx: f64, sy: Option<f64>) -> &mut Self {
        let sy = match sy {
            Some(sy) if !sy.is_nan() => sy,
            _ => sx,
        };
        let mut m = Matrix::new();
        m.scale(sx, sy);
        self.stack.push(m);
        self
    }

    /// `rotate(angle [, rx, ry])`.
    pub fn rotate(&mut self, angle: f64, rx: Option<f64>, ry: Option<f64>) -> &mut Self {
        let mut m = Matrix::new();
        m.rotate(angle, or_zero(rx), or_zero(ry));
        self.stack.push(m);
        self
    }

    /// `skewX(degrees)`.
    pub fn skew_x(&mut self, degrees: f64) -> &mut Self {
        let mut m = Matrix::new();
        m.skew_x(degrees);
        self.stack.push(m);
        self
    }

    /// `skewY(degrees)`.
    pub fn skew_y(&mut self, degrees: f64) -> &mut Self {
        let mut m = Matrix::new();
        m.skew_y(degrees);
        self.stack.push(m);
        self
    }

    /// `matrix(m)`.
    pub fn matrix(&mut self, m: [f64; 6]) -> &mut Self {
        let mut matrix = Matrix::new();
        matrix.matrix(m);
        self.stack.push(matrix);
        self
    }

    /// `transform(transformString)`: an SVG `transform` attribute; blank ones do nothing.
    pub fn transform(&mut self, transform: &str) -> &mut Self {
        if transform
            .trim_matches(js_value::ops::is_js_space)
            .is_empty()
        {
            return self;
        }
        self.stack.push(transform_parse(transform));
        self
    }

    /// `abs()`.
    pub fn abs(&mut self) -> &mut Self {
        self.evaluate_stack();
        abs(&mut self.segments);
        self
    }

    /// `round(d)`: `d || 0` places, so callers pass 0 for a missing `d`.
    pub fn round(&mut self, d: usize) -> &mut Self {
        self.evaluate_stack();
        crate::round(&mut self.segments, d);
        self
    }

    /// `__evaluateStack()`: applies the stacked transforms, the last pushed first.
    pub fn evaluate_stack(&mut self) {
        let stack = std::mem::take(&mut self.stack);
        if let [only] = stack.as_slice() {
            apply_matrix(&mut self.segments, only);
            return;
        }
        if stack.is_empty() {
            return;
        }
        let mut m = Matrix::new();
        for each in stack.iter().rev() {
            m.matrix(each.to_array());
        }
        apply_matrix(&mut self.segments, &m);
    }

    /// `toString()`.
    pub fn to_js_string(&mut self) -> String {
        self.evaluate_stack();
        let mut result = String::new();
        let mut prev: Option<u8> = None;
        for segment in &self.segments {
            let cmd = segment.cmd;
            let skipped = if Some(cmd) != prev || cmd == b'm' || cmd == b'M' {
                if cmd == b'm' && prev == Some(b'z') {
                    result.push(' ');
                }
                result.push(char::from(cmd));
                false
            } else {
                true
            };
            for (pos, &val) in segment.params.iter().enumerate() {
                if (pos > 0 || skipped) && val >= 0.0 {
                    result.push(' ');
                }
                result.push_str(&js_json::number_to_string(val));
            }
            prev = Some(cmd);
        }
        result
    }
}

/// `__matrix(m)`: the segments through one matrix.
fn apply_matrix(segments: &mut Vec<Seg>, m: &Matrix) {
    if m.is_empty() {
        return;
    }
    let seg = |cmd: u8, params: Vec<f64>| Seg { cmd, params };
    iterate(segments, |s, _, index, x, y| {
        let at = |i: usize| s.params.get(i.wrapping_sub(1)).copied().unwrap_or(f64::NAN);
        let result = match s.cmd {
            b'v' => {
                let p = m.calc(0.0, at(1), true);
                if p.0 == 0.0 {
                    seg(b'v', vec![p.1])
                } else {
                    seg(b'l', vec![p.0, p.1])
                }
            }
            b'V' => {
                let p = m.calc(x, at(1), false);
                if p.0 == m.calc(x, y, false).0 {
                    seg(b'V', vec![p.1])
                } else {
                    seg(b'L', vec![p.0, p.1])
                }
            }
            b'h' => {
                let p = m.calc(at(1), 0.0, true);
                if p.1 == 0.0 {
                    seg(b'h', vec![p.0])
                } else {
                    seg(b'l', vec![p.0, p.1])
                }
            }
            b'H' => {
                let p = m.calc(at(1), y, false);
                if p.1 == m.calc(x, y, false).1 {
                    seg(b'H', vec![p.0])
                } else {
                    seg(b'L', vec![p.0, p.1])
                }
            }
            b'a' | b'A' => {
                let ma = m.to_array();
                let mut e = Ellipse {
                    rx: at(1),
                    ry: at(2),
                    ax: at(3),
                };
                e.transform(ma);
                let mut sweep = at(5);
                if ma[0] * ma[3] - ma[1] * ma[2] < 0.0 {
                    // `s[5] = s[5] ? '0' : '1'`
                    sweep = if sweep != 0.0 && !sweep.is_nan() {
                        0.0
                    } else {
                        1.0
                    };
                }
                let relative = s.cmd == b'a';
                let p = m.calc(at(6), at(7), relative);
                let line = if relative { b'l' } else { b'L' };
                let empty = if relative {
                    at(6) == 0.0 && at(7) == 0.0
                } else {
                    at(6) == x && at(7) == y
                };
                if empty || e.is_degenerate() {
                    seg(line, vec![p.0, p.1])
                } else {
                    seg(s.cmd, vec![e.rx, e.ry, e.ax, at(4), sweep, p.0, p.1])
                }
            }
            b'm' => {
                let p = m.calc(at(1), at(2), index > 0);
                seg(b'm', vec![p.0, p.1])
            }
            name => {
                let relative = name.is_ascii_lowercase();
                let mut params = Vec::with_capacity(s.params.len());
                let mut i = 1;
                while i <= s.params.len() {
                    let p = m.calc(at(i), at(i + 1), relative);
                    params.extend([p.0, p.1]);
                    i += 2;
                }
                seg(name, params)
            }
        };
        Step::Assign(result)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(d: &str, f: impl FnOnce(&mut SvgPath)) -> String {
        let units: Vec<u16> = d.encode_utf16().collect();
        let mut path = SvgPath::new(&units);
        f(&mut path);
        path.to_js_string()
    }

    // Expected values below are what svgpath 2.6.0 returns under Node for the same input.

    #[test]
    fn translates_and_scales() {
        assert_eq!(
            run("M10 10 L20 20 h5 v-5 z", |p| {
                p.translate(-10.0, Some(-10.0))
                    .scale(2.0, None)
                    .translate(1.0, None);
            }),
            "M1 0L21 20h10v-10z"
        );
        assert_eq!(
            run("M0 0L1 1", |p| {
                p.scale(-1.0, Some(1.0));
            }),
            "M0 0L-1 1"
        );
        assert_eq!(
            run("M1 1 2 2", |p| {
                p.translate(0.0, Some(f64::NAN))
                    .scale(1.0, Some(f64::NAN))
                    .rotate(90.0, None, None);
            }),
            "M-0.9999999999999999 1L-1.9999999999999998 2"
        );
    }

    #[test]
    fn applies_transform_attributes() {
        assert_eq!(
            run("M0 0 A10 5 30 0 1 20 10 a3 3 0 1 0 5 5 L3 3", |p| {
                p.transform("rotate(30 5 5) scale(1,-2) skewX(10)");
            }),
            "M3.169872981077806-1.8301270189221928A6.673723329967921 14.984139296119228 \
             61.63825312795876 0 0 32.01741750342797-8.269000191068642a2.9846261818357123 \
             6.030906017492947 36.68186370581151 1 1 10.09364524225289-5.719436586073224\
             L9.22606012642954-5.261788970566127"
        );
        assert_eq!(
            run("M0 0 A10 5 30 0 1 20 10", |p| {
                p.transform("matrix(1 0 0 1 0 0) translate(3) scale(constructor)");
            }),
            "M3 0A10 5.000000000000001 29.999999999999996 0 1 23 10"
        );
        assert_eq!(
            run(
                "M1.5 2 c1 2 3 4 5 6 s1 1 2 2 q 1 1 2 2 t 3 3 m 1 1 z m 2 2 V 3 H 4",
                |p| {
                    p.transform(" translate( 1e1 , .5) , skewY(-20)  scale(0x10)");
                }
            ),
            "M34 23.764714377611142c16 26.176476251740763 48 46.529428755222284 80 \
             66.88238125870382s16 10.176476251740763 32 20.352952503481525q16 \
             10.176476251740763 32 20.352952503481525t48 30.529428755222288m16 \
             10.176476251740763z m32 20.352952503481525V-47.58814184627742L74 25.20590500696305"
        );
    }

    #[test]
    fn keeps_segments_read_before_an_error() {
        assert_eq!(run("M1 1 L 2 2 Q", |_| {}), "M1 1L2 2");
        assert_eq!(run("L1 1", |_| {}), "");
    }
}
