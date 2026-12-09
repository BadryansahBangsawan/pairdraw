//! `parseSVGPath` (`packages/scene-graph/src/parse-path.ts`) on top of the parts of `svgpath`
//! 2.6.0 it uses: the parser, `abs()`, `unshort()` and `unarc()`. Trigonometry goes through the
//! `trig` module, which reproduces V8's `Math` bit for bit, so arcs land on the same bits.

use std::collections::HashMap;
use std::f64::consts::TAU;

use crate::js;

/// One path command and its numbers, as `svgpath` keeps it.
struct Seg {
    cmd: u8,
    p: Vec<f64>,
}

fn param_count(cmd: u8) -> Option<usize> {
    Some(match cmd | 0x20 {
        b'a' => 7,
        b'c' => 6,
        b'h' | b'v' => 1,
        b'l' | b'm' | b't' => 2,
        b'r' | b'q' | b's' => 4,
        b'z' => 0,
        _ => return None,
    })
}

fn is_space(ch: u16) -> bool {
    matches!(
        ch,
        0x0A | 0x0D | 0x2028 | 0x2029 | 0x20 | 0x09 | 0x0B | 0x0C | 0xA0
    ) || matches!(
        ch,
        0x1680 | 0x180E | 0x2000..=0x200A | 0x202F | 0x205F | 0x3000 | 0xFEFF
    )
}

fn is_digit(ch: u16) -> bool {
    (0x30..=0x39).contains(&ch)
}

struct Scanner<'a> {
    path: &'a [u16],
    index: usize,
}

impl Scanner<'_> {
    fn at(&self, i: usize) -> u16 {
        self.path.get(i).copied().unwrap_or(0)
    }

    fn skip_spaces(&mut self) {
        while self.index < self.path.len() && is_space(self.path[self.index]) {
            self.index += 1;
        }
    }

    fn flag(&mut self) -> Option<f64> {
        let flag = match self.at(self.index) {
            0x30 => 0.0,
            0x31 => 1.0,
            _ => return None,
        };
        self.index += 1;
        Some(flag)
    }

    fn param(&mut self) -> Option<f64> {
        let (start, max) = (self.index, self.path.len());
        let mut index = start;
        if index >= max {
            return None;
        }
        if matches!(self.at(index), 0x2B | 0x2D) {
            index += 1;
        }
        let mut ch = self.at(index);
        if !is_digit(ch) && ch != 0x2E {
            return None;
        }
        let (mut has_ceiling, mut has_decimal, mut has_dot) = (false, false, false);
        if ch != 0x2E {
            let zero_first = ch == 0x30;
            index += 1;
            if zero_first && index < max && is_digit(self.at(index)) {
                return None;
            }
            while index < max && is_digit(self.at(index)) {
                index += 1;
                has_ceiling = true;
            }
            ch = self.at(index);
        }
        if ch == 0x2E {
            has_dot = true;
            index += 1;
            while is_digit(self.at(index)) {
                index += 1;
                has_decimal = true;
            }
            ch = self.at(index);
        }
        if ch == 0x65 || ch == 0x45 {
            if has_dot && !has_ceiling && !has_decimal {
                return None;
            }
            index += 1;
            if matches!(self.at(index), 0x2B | 0x2D) {
                index += 1;
            }
            if !(index < max && is_digit(self.at(index))) {
                return None;
            }
            while index < max && is_digit(self.at(index)) {
                index += 1;
            }
        }
        self.index = index;
        let text = String::from_utf16_lossy(&self.path[start..index]);
        // `+ 0.0` turns -0 into 0, as svgpath does.
        Some(text.parse::<f64>().unwrap_or(f64::NAN) + 0.0)
    }

    /// One command and every repeat of its numbers; `None` on a parse error.
    fn segment(&mut self, out: &mut Vec<Seg>) -> Option<()> {
        let mut cmd = u8::try_from(self.at(self.index)).ok()?;
        let need = param_count(cmd)?;
        let is_arc = cmd | 0x20 == b'a';
        self.index += 1;
        self.skip_spaces();
        let mut data = Vec::new();
        if need > 0 {
            loop {
                let mut comma = false;
                for i in (1..=need).rev() {
                    let value = if is_arc && (i == 3 || i == 4) {
                        self.flag()
                    } else {
                        self.param()
                    };
                    data.push(value?);
                    self.skip_spaces();
                    comma = false;
                    if self.index < self.path.len() && self.path[self.index] == 0x2C {
                        self.index += 1;
                        self.skip_spaces();
                        comma = true;
                    }
                }
                if comma {
                    continue;
                }
                let next = self.at(self.index);
                if self.index >= self.path.len()
                    || !(is_digit(next) || matches!(next, 0x2B | 0x2D | 0x2E))
                {
                    break;
                }
            }
        }
        let mut lower = cmd | 0x20;
        let mut params = &data[..];
        if lower == b'm' && params.len() > 2 {
            out.push(Seg {
                cmd,
                p: params[..2].to_vec(),
            });
            params = &params[2..];
            lower = b'l';
            cmd = if cmd == b'm' { b'l' } else { b'L' };
        }
        if lower == b'r' {
            out.push(Seg {
                cmd,
                p: params.to_vec(),
            });
            return Some(());
        }
        let count = param_count(lower)?;
        while params.len() >= count {
            out.push(Seg {
                cmd,
                p: params[..count].to_vec(),
            });
            params = &params[count..];
            if count == 0 {
                break;
            }
        }
        Some(())
    }
}

fn parse(path: &[u16]) -> Option<Vec<Seg>> {
    let mut scanner = Scanner { path, index: 0 };
    let mut out = Vec::new();
    scanner.skip_spaces();
    while scanner.index < path.len() {
        scanner.segment(&mut out)?;
    }
    if let Some(first) = out.first_mut() {
        if first.cmd | 0x20 != b'm' {
            return None;
        }
        first.cmd = b'M';
    }
    Some(out)
}

/// `svgpath`'s `iterate`: `f` sees each segment with the point before it, and the point moves by
/// the segment as `f` left it.
fn iterate(segs: &mut [Seg], mut f: impl FnMut(&mut [Seg], usize, f64, f64)) {
    let (mut x, mut y, mut start_x, mut start_y) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..segs.len() {
        f(segs, i, x, y);
        let s = &segs[i];
        let relative = s.cmd.is_ascii_lowercase();
        let (rx, ry) = if relative { (x, y) } else { (0.0, 0.0) };
        let n = s.p.len();
        match s.cmd | 0x20 {
            b'm' => {
                (x, y) = (s.p[0] + rx, s.p[1] + ry);
                (start_x, start_y) = (x, y);
            }
            b'h' => x = s.p[0] + rx,
            b'v' => y = s.p[0] + ry,
            b'z' => (x, y) = (start_x, start_y),
            _ if n >= 2 => (x, y) = (s.p[n - 2] + rx, s.p[n - 1] + ry),
            _ => (x, y) = (f64::NAN, f64::NAN),
        }
    }
}

fn abs(segs: &mut [Seg]) {
    iterate(segs, |segs, i, x, y| {
        let s = &mut segs[i];
        if !s.cmd.is_ascii_lowercase() {
            return;
        }
        let name = s.cmd;
        s.cmd = name.to_ascii_uppercase();
        match name {
            b'v' => s.p[0] += y,
            b'a' => {
                s.p[5] += x;
                s.p[6] += y;
            }
            _ => {
                for (k, value) in s.p.iter_mut().enumerate() {
                    *value += if k % 2 == 0 { x } else { y };
                }
            }
        }
    });
}

fn unshort(segs: &mut [Seg]) {
    iterate(segs, |segs, i, x, y| {
        if i == 0 {
            return;
        }
        let (cmd, control) = match segs[i].cmd {
            b'T' => (b'Q', segs[i - 1].cmd == b'Q'),
            b'S' => (b'C', segs[i - 1].cmd == b'C'),
            _ => return,
        };
        let prev = &segs[i - 1].p;
        let k = if cmd == b'Q' { 0 } else { 2 };
        let (px, py) = if control {
            (prev[k] - x, prev[k + 1] - y)
        } else {
            (0.0, 0.0)
        };
        let mut p = vec![-px + x, -py + y];
        p.extend_from_slice(&segs[i].p);
        segs[i] = Seg { cmd, p };
    });
}

fn unit_vector_angle(ux: f64, uy: f64, vx: f64, vy: f64) -> f64 {
    let sign = if ux * vy - uy * vx < 0.0 { -1.0 } else { 1.0 };
    let dot = (ux * vx + uy * vy).clamp(-1.0, 1.0);
    // `clamp` keeps NaN, as the two `if`s do.
    sign * super::trig::acos(dot)
}

/// `a2c`: an arc as cubic curves, each `[x1, y1, c1x, c1y, c2x, c2y, x2, y2]`.
fn a2c(
    from: (f64, f64),
    to: (f64, f64),
    fa: f64,
    fs: f64,
    radii: (f64, f64),
    phi: f64,
) -> Vec<[f64; 8]> {
    let ((x1, y1), (x2, y2), (mut rx, mut ry)) = (from, to, radii);
    let sin_phi = super::trig::sin(phi * TAU / 360.0);
    let cos_phi = super::trig::cos(phi * TAU / 360.0);
    let x1p = cos_phi * (x1 - x2) / 2.0 + sin_phi * (y1 - y2) / 2.0;
    let y1p = -sin_phi * (x1 - x2) / 2.0 + cos_phi * (y1 - y2) / 2.0;
    if (x1p == 0.0 && y1p == 0.0) || rx == 0.0 || ry == 0.0 {
        return Vec::new();
    }
    rx = rx.abs();
    ry = ry.abs();
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    // get_arc_center
    let (rx_sq, ry_sq, x1p_sq, y1p_sq) = (rx * rx, ry * ry, x1p * x1p, y1p * y1p);
    let mut radicant = (rx_sq * ry_sq) - (rx_sq * y1p_sq) - (ry_sq * x1p_sq);
    if radicant < 0.0 {
        radicant = 0.0;
    }
    radicant /= (rx_sq * y1p_sq) + (ry_sq * x1p_sq);
    radicant = radicant.sqrt() * if fa == fs { -1.0 } else { 1.0 };
    let cxp = radicant * rx / ry * y1p;
    let cyp = radicant * -ry / rx * x1p;
    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) / 2.0;
    let v1x = (x1p - cxp) / rx;
    let v1y = (y1p - cyp) / ry;
    let v2x = (-x1p - cxp) / rx;
    let v2y = (-y1p - cyp) / ry;
    let mut theta1 = unit_vector_angle(1.0, 0.0, v1x, v1y);
    let mut delta = unit_vector_angle(v1x, v1y, v2x, v2y);
    if fs == 0.0 && delta > 0.0 {
        delta -= TAU;
    }
    if fs == 1.0 && delta < 0.0 {
        delta += TAU;
    }
    // `Math.max(NaN, 1)` is NaN, and no curve comes out of `i < NaN`.
    let count = (delta.abs() / (TAU / 4.0)).ceil();
    if count.is_nan() {
        return Vec::new();
    }
    let count = count.max(1.0);
    delta /= count;
    let mut result = Vec::new();
    let mut i = 0.0;
    while i < count {
        let alpha = 4.0 / 3.0 * super::trig::tan(delta / 4.0);
        let (ux1, uy1) = (super::trig::cos(theta1), super::trig::sin(theta1));
        let (ux2, uy2) = (
            super::trig::cos(theta1 + delta),
            super::trig::sin(theta1 + delta),
        );
        let mut curve = [
            ux1,
            uy1,
            ux1 - uy1 * alpha,
            uy1 + ux1 * alpha,
            ux2 + uy2 * alpha,
            uy2 - ux2 * alpha,
            ux2,
            uy2,
        ];
        for point in curve.as_chunks_mut::<2>().0 {
            let (x, y) = (point[0] * rx, point[1] * ry);
            point[0] = cos_phi * x - sin_phi * y + cx;
            point[1] = sin_phi * x + cos_phi * y + cy;
        }
        result.push(curve);
        theta1 += delta;
        i += 1.0;
    }
    result
}

fn unarc(segs: Vec<Seg>) -> Vec<Seg> {
    let mut segs = segs;
    let mut replaced: Vec<Option<Vec<Seg>>> = (0..segs.len()).map(|_| None).collect();
    iterate(&mut segs, |segs, i, x, y| {
        let s = &segs[i];
        if s.cmd != b'A' {
            return;
        }
        let p = &s.p;
        let curves = a2c((x, y), (p[5], p[6]), p[3], p[4], (p[0], p[1]), p[2]);
        replaced[i] = Some(if curves.is_empty() {
            vec![Seg {
                cmd: b'L',
                p: vec![p[5], p[6]],
            }]
        } else {
            curves
                .iter()
                .map(|c| Seg {
                    cmd: b'C',
                    p: c[2..].to_vec(),
                })
                .collect()
        });
    });
    segs.into_iter()
        .zip(replaced)
        .flat_map(|(s, r)| r.unwrap_or_else(|| vec![s]))
        .collect()
}

/// A segment's `start`, `end`, `tangentStart` and `tangentEnd`.
pub type Segment = (usize, usize, (f64, f64), (f64, f64));

/// A vector network as `parseSVGPath` builds it.
pub struct Network {
    pub vertices: Vec<(f64, f64)>,
    /// `start`, `end`, `tangentStart`, `tangentEnd`.
    pub segments: Vec<Segment>,
    /// Each closed subpath's segment indices, when the path has any.
    pub loops: Vec<Vec<usize>>,
}

struct SubPath {
    start: usize,
    segments: Vec<usize>,
    closed: bool,
}

const CLOSING_ROUNDING: f64 = 1e-6;

fn key(x: f64, y: f64) -> (String, String) {
    (js::number_to_string(x), js::number_to_string(y))
}

/// The network under construction, with each vertex's key and how many segment ends use it.
struct Builder {
    net: Network,
    uses: Vec<u32>,
    map: HashMap<(String, String), usize>,
    subs: Vec<SubPath>,
}

impl Builder {
    fn vertex(&mut self, x: f64, y: f64) -> usize {
        let (net, uses) = (&mut self.net, &mut self.uses);
        *self.map.entry(key(x, y)).or_insert_with(|| {
            net.vertices.push((x, y));
            uses.push(0);
            net.vertices.len() - 1
        })
    }

    /// A segment from `x1, y1` to `x2, y2` with control points `tx1, ty1` and `tx2, ty2`.
    fn add(&mut self, p: [f64; 8]) {
        let [x1, y1, x2, y2, tx1, ty1, tx2, ty2] = p;
        let start = self.vertex(x1, y1);
        let end = self.vertex(x2, y2);
        self.uses[start] += 1;
        self.uses[end] += 1;
        self.net
            .segments
            .push((start, end, (tx1 - x1, ty1 - y1), (tx2 - x2, ty2 - y2)));
        let index = self.net.segments.len() - 1;
        if let Some(sub) = self.subs.last_mut() {
            sub.segments.push(index);
        }
    }

    /// A subpath ending a hair off its start ends on the start; its stray end point goes when
    /// nothing else uses it and it is the newest vertex.
    fn close_on_start(&mut self) {
        let Some((start, Some(last))) = self
            .subs
            .last()
            .map(|s| (s.start, s.segments.last().copied()))
        else {
            return;
        };
        let stray = self.net.segments[last].1;
        if stray == start {
            return;
        }
        self.net.segments[last].1 = start;
        self.uses[start] += 1;
        self.uses[stray] -= 1;
        if self.uses[stray] > 0 || stray != self.net.vertices.len() - 1 {
            return;
        }
        if let Some((x, y)) = self.net.vertices.pop() {
            self.uses.pop();
            self.map.remove(&key(x, y));
        }
    }
}

/// Port of `parseSVGPath(d, windingRule)`: an empty network when `d` does not parse. `Err` where
/// the original reads a vertex it removed.
pub fn parse_svg_path(d: &[u16]) -> Result<Network, String> {
    let empty = Network {
        vertices: Vec::new(),
        segments: Vec::new(),
        loops: Vec::new(),
    };
    let Some(mut segs) = parse(d) else {
        return Ok(empty);
    };
    abs(&mut segs);
    unshort(&mut segs);
    let segs = unarc(segs);

    let mut b = Builder {
        net: empty,
        uses: Vec::new(),
        map: HashMap::new(),
        subs: Vec::new(),
    };
    let (mut cx, mut cy) = (0.0, 0.0);
    for s in &segs {
        let p = &s.p;
        match s.cmd {
            b'M' => {
                (cx, cy) = (p[0], p[1]);
                let start = b.vertex(cx, cy);
                b.subs.push(SubPath {
                    start,
                    segments: Vec::new(),
                    closed: false,
                });
            }
            b'L' | b'H' | b'V' => {
                let (x, y) = match s.cmd {
                    b'L' => (p[0], p[1]),
                    b'H' => (p[0], cy),
                    _ => (cx, p[0]),
                };
                b.add([cx, cy, x, y, cx, cy, x, y]);
                (cx, cy) = (x, y);
            }
            b'C' => {
                b.add([cx, cy, p[4], p[5], p[0], p[1], p[2], p[3]]);
                (cx, cy) = (p[4], p[5]);
            }
            b'Q' => {
                let (qx, qy, ex, ey) = (p[0], p[1], p[2], p[3]);
                let c1 = (cx + (2.0 / 3.0) * (qx - cx), cy + (2.0 / 3.0) * (qy - cy));
                let c2 = (ex + (2.0 / 3.0) * (qx - ex), ey + (2.0 / 3.0) * (qy - ey));
                b.add([cx, cy, ex, ey, c1.0, c1.1, c2.0, c2.1]);
                (cx, cy) = (ex, ey);
            }
            b'Z' if !b.subs.is_empty() => {
                let start = b.subs.last().map_or(0, |sub| sub.start);
                let Some(&(sx, sy)) = b.net.vertices.get(start) else {
                    return Err(
                        "TypeError: Cannot read properties of undefined (reading 'x')".into(),
                    );
                };
                if (cx - sx).abs() <= CLOSING_ROUNDING && (cy - sy).abs() <= CLOSING_ROUNDING {
                    b.close_on_start();
                } else {
                    b.add([cx, cy, sx, sy, cx, cy, sx, sy]);
                }
                if let Some(sub) = b.subs.last_mut() {
                    sub.closed = true;
                }
                (cx, cy) = (sx, sy);
            }
            _ => {}
        }
    }
    let mut net = b.net;
    net.loops = b
        .subs
        .into_iter()
        .filter(|s| s.closed && !s.segments.is_empty())
        .map(|s| s.segments)
        .collect();
    Ok(net)
}
