// svgpath 2.6.0 (https://github.com/fontello/svgpath), mirrored in Rust. Its license:
//
// (The MIT License)
//
// Copyright (C) 2013-2015 by Vitaly Puzrin
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.

//! svgpath 2.6.0, ported line for line, lax behaviour included, so segments, strings and error
//! messages match it: `lib/path_parse.js`, `lib/a2c.js`, `lib/matrix.js`,
//! `lib/transform_parse.js`, `lib/ellipse.js`, and from `lib/svgpath.js` the lazy transform stack
//! with `translate`, `scale`, `rotate`, `skewX`, `skewY`, `matrix`, `transform` and `toString`
//! ([`SvgPath`]), plus `abs`, `unshort`, `unarc`, `round` (with `Number.prototype.toFixed`) and
//! `iterate`. Error messages are UTF-16 code
//! units, as JS has them.

#![forbid(unsafe_code)]

use ferrigura_jsmath::node;

mod round;
mod transform;

pub use round::{round, to_fixed};
pub use transform::{Ellipse, Matrix, SvgPath, transform_parse};

/// One segment: the command letter and its parameters.
#[derive(Clone, Debug)]
pub struct Seg {
    pub cmd: u8,
    pub params: Vec<f64>,
}

impl Seg {
    fn at(&self, i: usize) -> f64 {
        self.params
            .get(i.wrapping_sub(1))
            .copied()
            .unwrap_or(f64::NAN)
    }
}

fn param_count(lc: u8) -> usize {
    match lc {
        b'a' => 7,
        b'c' => 6,
        b'h' | b'v' => 1,
        b'l' | b'm' | b't' => 2,
        b'r' | b'q' | b's' => 4,
        _ => 0,
    }
}

const SPECIAL_SPACES: [u16; 17] = [
    0x1680, 0x180E, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006, 0x2007, 0x2008, 0x2009,
    0x200A, 0x202F, 0x205F, 0x3000, 0xFEFF,
];

fn is_space(ch: u16) -> bool {
    matches!(
        ch,
        0x0A | 0x0D | 0x2028 | 0x2029 | 0x20 | 0x09 | 0x0B | 0x0C | 0xA0
    ) || (ch >= 0x1680 && SPECIAL_SPACES.contains(&ch))
}

fn is_command(code: u16) -> bool {
    matches!(
        code | 0x20,
        0x6D | 0x7A | 0x6C | 0x68 | 0x76 | 0x63 | 0x73 | 0x71 | 0x74 | 0x61 | 0x72
    )
}

fn is_digit(code: u16) -> bool {
    (48..=57).contains(&code)
}

fn is_digit_start(code: u16) -> bool {
    is_digit(code) || code == 0x2B || code == 0x2D || code == 0x2E
}

struct State<'a> {
    index: usize,
    path: &'a [u16],
    result: Vec<Seg>,
    param: f64,
    err: Vec<u16>,
    segment_start: usize,
    data: Vec<f64>,
}

fn text(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

impl State<'_> {
    fn code(&self, i: usize) -> u16 {
        // `charCodeAt` past the end is NaN; 0xFFFF_u16 is never a digit, space or command here,
        // but the callers that read `0` past the end use `code_or_zero`.
        self.path.get(i).copied().unwrap_or(u16::MAX)
    }

    fn code_or_zero(&self, i: usize) -> u16 {
        self.path.get(i).copied().unwrap_or(0)
    }

    fn fail(&mut self, msg: &str, pos: usize) {
        self.err = text(&format!("SvgPath: {msg} (at pos {pos})"));
    }

    fn skip_spaces(&mut self) {
        while self.index < self.path.len() && is_space(self.path[self.index]) {
            self.index += 1;
        }
    }

    fn scan_flag(&mut self) {
        match self.path.get(self.index) {
            Some(0x30) => {
                self.param = 0.0;
                self.index += 1;
            }
            Some(0x31) => {
                self.param = 1.0;
                self.index += 1;
            }
            _ => self.fail("arc flag can be 0 or 1 only", self.index),
        }
    }

    fn scan_param(&mut self) {
        let start = self.index;
        let mut index = start;
        let max = self.path.len();
        let (mut has_ceiling, mut has_decimal, mut has_dot) = (false, false, false);
        if index >= max {
            self.fail("missed param", index);
            return;
        }
        let mut ch = self.path[index];
        if ch == 0x2B || ch == 0x2D {
            index += 1;
            ch = self.code_or_zero(index);
        }
        if !is_digit(ch) && ch != 0x2E {
            self.fail("param should start with 0..9 or `.`", index);
            return;
        }
        if ch != 0x2E {
            let zero_first = ch == 0x30;
            index += 1;
            ch = self.code_or_zero(index);
            if zero_first && index < max && ch != 0 && is_digit(ch) {
                self.fail("numbers started with `0` such as `09` are illegal", start);
                return;
            }
            while index < max && is_digit(self.path[index]) {
                index += 1;
                has_ceiling = true;
            }
            ch = self.code_or_zero(index);
        }
        if ch == 0x2E {
            has_dot = true;
            index += 1;
            while is_digit(self.code(index)) {
                index += 1;
                has_decimal = true;
            }
            ch = self.code_or_zero(index);
        }
        if ch == 0x65 || ch == 0x45 {
            if has_dot && !has_ceiling && !has_decimal {
                self.fail("invalid float exponent", index);
                return;
            }
            index += 1;
            ch = self.code_or_zero(index);
            if ch == 0x2B || ch == 0x2D {
                index += 1;
            }
            if index < max && is_digit(self.path[index]) {
                while index < max && is_digit(self.path[index]) {
                    index += 1;
                }
            } else {
                self.fail("invalid float exponent", index);
                return;
            }
        }
        self.index = index;
        // The slice is ASCII: a sign, digits, a dot and an exponent. `parseFloat(".")` is NaN.
        let literal = String::from_utf16_lossy(&self.path[start..index]);
        self.param = literal.parse::<f64>().unwrap_or(f64::NAN) + 0.0;
    }

    fn finalize_segment(&mut self) {
        let mut cmd = self.path[self.segment_start] as u8;
        let mut lc = cmd.to_ascii_lowercase();
        let mut params = std::mem::take(&mut self.data);
        if lc == b'm' && params.len() > 2 {
            self.result.push(Seg {
                cmd,
                params: params[..2].to_vec(),
            });
            params.drain(..2);
            lc = b'l';
            cmd = if cmd == b'm' { b'l' } else { b'L' };
        }
        if lc == b'r' {
            self.result.push(Seg { cmd, params });
        } else {
            let count = param_count(lc);
            while params.len() >= count {
                self.result.push(Seg {
                    cmd,
                    params: params.drain(..count).collect(),
                });
                if count == 0 {
                    break;
                }
            }
        }
    }

    fn scan_segment(&mut self) {
        let max = self.path.len();
        self.segment_start = self.index;
        let cmd_code = self.path[self.index];
        let is_arc = (cmd_code | 0x20) == 0x61;
        if !is_command(cmd_code) {
            let mut msg = text("SvgPath: bad command ");
            msg.push(cmd_code);
            msg.extend(text(&format!(" (at pos {})", self.index)));
            self.err = msg;
            return;
        }
        let need = param_count((cmd_code as u8).to_ascii_lowercase());
        self.index += 1;
        self.skip_spaces();
        self.data = Vec::new();
        if need == 0 {
            self.finalize_segment();
            return;
        }
        loop {
            let mut comma_found = false;
            for i in (1..=need).rev() {
                if is_arc && (i == 3 || i == 4) {
                    self.scan_flag();
                } else {
                    self.scan_param();
                }
                if !self.err.is_empty() {
                    self.finalize_segment();
                    return;
                }
                self.data.push(self.param);
                self.skip_spaces();
                comma_found = false;
                if self.index < max && self.path[self.index] == 0x2C {
                    self.index += 1;
                    self.skip_spaces();
                    comma_found = true;
                }
            }
            if comma_found {
                continue;
            }
            if self.index >= max || !is_digit_start(self.path[self.index]) {
                break;
            }
        }
        self.finalize_segment();
    }
}

/// `pathParse`: the segments, or the error message as UTF-16 code units.
pub fn path_parse(path: &[u16]) -> Result<Vec<Seg>, Vec<u16>> {
    let (segments, err) = parse_state(path);
    if err.is_empty() {
        Ok(segments)
    } else {
        Err(err)
    }
}

/// `pathParse` as it returns: `{ segments, err }`. After an error inside the path, the segments
/// read before it stay; a path that does not start with `M` or `m` has none.
pub fn parse_state(path: &[u16]) -> (Vec<Seg>, Vec<u16>) {
    let mut state = State {
        index: 0,
        path,
        result: Vec::new(),
        param: 0.0,
        err: Vec::new(),
        segment_start: 0,
        data: Vec::new(),
    };
    state.skip_spaces();
    while state.index < path.len() && state.err.is_empty() {
        state.scan_segment();
    }
    if let Some(first) = state.result.first_mut() {
        if first.cmd == b'm' || first.cmd == b'M' {
            first.cmd = b'M';
        } else {
            state.err = text("SvgPath: string should start with `M` or `m`");
            state.result = Vec::new();
        }
    }
    (state.result, state.err)
}

/// What an `iterate` callback does with its segment.
pub(crate) enum Step {
    /// Leave the array alone (in-place edits of the segment are kept).
    Keep,
    /// `segments[idx] = seg`: the array changes, the segment the iteration tracks does not.
    Assign(Seg),
    /// Return an array: the segment is replaced by these once the iteration ends.
    Replace(Vec<Seg>),
}

/// `SvgPath.prototype.iterate`, with `f(s, segments, index, lastX, lastY)`.
pub(crate) fn iterate(
    segments: &mut Vec<Seg>,
    mut f: impl FnMut(&mut Seg, &[Seg], usize, f64, f64) -> Step,
) {
    let (mut last_x, mut last_y, mut start_x, mut start_y) = (0.0, 0.0, 0.0, 0.0);
    let mut replacements: Vec<Option<Vec<Seg>>> = vec![None; segments.len()];
    for index in 0..segments.len() {
        let mut s = segments[index].clone();
        match f(&mut s, segments, index, last_x, last_y) {
            Step::Keep => segments[index] = s.clone(),
            Step::Assign(seg) => segments[index] = seg,
            Step::Replace(list) => {
                segments[index] = s.clone();
                replacements[index] = Some(list);
            }
        }
        let rel = s.cmd.is_ascii_lowercase();
        let (bx, by) = if rel { (last_x, last_y) } else { (0.0, 0.0) };
        match s.cmd.to_ascii_lowercase() {
            b'm' => {
                last_x = s.at(1) + bx;
                last_y = s.at(2) + by;
                start_x = last_x;
                start_y = last_y;
            }
            b'h' => last_x = s.at(1) + bx,
            b'v' => last_y = s.at(1) + by,
            b'z' => {
                last_x = start_x;
                last_y = start_y;
            }
            _ => {
                let n = s.params.len();
                last_x = s.at(n.wrapping_sub(1)) + bx;
                last_y = s.at(n) + by;
            }
        }
    }
    if replacements.iter().all(Option::is_none) {
        return;
    }
    let old = std::mem::take(segments);
    for (seg, rep) in old.into_iter().zip(replacements) {
        match rep {
            Some(list) => segments.extend(list),
            None => segments.push(seg),
        }
    }
}

/// `abs()`.
pub fn abs(segments: &mut Vec<Seg>) {
    iterate(segments, |s, _, _, x, y| {
        let name = s.cmd;
        if !name.is_ascii_lowercase() {
            return Step::Keep;
        }
        s.cmd = name.to_ascii_uppercase();
        match name {
            b'v' => s.params[0] += y,
            b'a' => {
                s.params[5] += x;
                s.params[6] += y;
            }
            _ => {
                for (i, p) in s.params.iter_mut().enumerate() {
                    *p += if i % 2 == 0 { x } else { y };
                }
            }
        }
        Step::Keep
    });
}

/// `unshort()`, on segments `abs` already made absolute.
pub fn unshort(segments: &mut Vec<Seg>) {
    iterate(segments, |s, segs, idx, x, y| {
        if idx == 0 {
            return Step::Keep;
        }
        let (curve, smooth, ci, rel) = match s.cmd {
            b'T' | b't' => (b'Q', b'q', 1, s.cmd == b't'),
            b'S' | b's' => (b'C', b'c', 3, s.cmd == b's'),
            _ => return Step::Keep,
        };
        let prev = &segs[idx - 1];
        let (px, py) = if prev.cmd == curve {
            (prev.at(ci) - x, prev.at(ci + 1) - y)
        } else if prev.cmd == smooth {
            (
                prev.at(ci) - prev.at(ci + 2),
                prev.at(ci + 1) - prev.at(ci + 3),
            )
        } else {
            (0.0, 0.0)
        };
        let (mut cx, mut cy) = (-px, -py);
        if !rel {
            cx += x;
            cy += y;
        }
        let mut params = vec![cx, cy];
        params.extend_from_slice(&s.params);
        Step::Assign(Seg {
            cmd: if rel { smooth } else { curve },
            params,
        })
    });
}

/// `unarc()`, on segments `abs` already made absolute.
pub fn unarc(segments: &mut Vec<Seg>) {
    iterate(segments, |s, _, _, x, y| {
        if s.cmd != b'A' && s.cmd != b'a' {
            return Step::Keep;
        }
        let (next_x, next_y) = if s.cmd == b'a' {
            (x + s.at(6), y + s.at(7))
        } else {
            (s.at(6), s.at(7))
        };
        let curves = a2c(
            [x, y, next_x, next_y],
            s.at(4),
            s.at(5),
            s.at(1),
            s.at(2),
            s.at(3),
        );
        if curves.is_empty() {
            let cmd = if s.cmd == b'a' { b'l' } else { b'L' };
            return Step::Replace(vec![Seg {
                cmd,
                params: vec![s.at(6), s.at(7)],
            }]);
        }
        Step::Replace(
            curves
                .into_iter()
                .map(|c| Seg {
                    cmd: b'C',
                    params: c[2..].to_vec(),
                })
                .collect(),
        )
    });
}

const TAU: f64 = std::f64::consts::PI * 2.0;

fn unit_vector_angle(ux: f64, uy: f64, vx: f64, vy: f64) -> f64 {
    let sign = if ux * vy - uy * vx < 0.0 { -1.0 } else { 1.0 };
    // Clamped as a2c.js does; NaN stays NaN.
    let dot = (ux * vx + uy * vy).clamp(-1.0, 1.0);
    sign * node::acos(dot)
}

fn approximate_unit_arc(theta1: f64, delta_theta: f64) -> [f64; 8] {
    let alpha = 4.0 / 3.0 * node::tan(delta_theta / 4.0);
    let x1 = node::cos(theta1);
    let y1 = node::sin(theta1);
    let x2 = node::cos(theta1 + delta_theta);
    let y2 = node::sin(theta1 + delta_theta);
    [
        x1,
        y1,
        x1 - y1 * alpha,
        y1 + x1 * alpha,
        x2 + y2 * alpha,
        y2 - x2 * alpha,
        x2,
        y2,
    ]
}

/// `a2c(x1, y1, x2, y2, fa, fs, rx, ry, phi)`, with `get_arc_center` inlined: its `x1p` and
/// `y1p` are the same expressions as here.
fn a2c([x1, y1, x2, y2]: [f64; 4], fa: f64, fs: f64, rx: f64, ry: f64, phi: f64) -> Vec<[f64; 8]> {
    let sin_phi = node::sin(phi * TAU / 360.0);
    let cos_phi = node::cos(phi * TAU / 360.0);
    let x1p = cos_phi * (x1 - x2) / 2.0 + sin_phi * (y1 - y2) / 2.0;
    let y1p = -sin_phi * (x1 - x2) / 2.0 + cos_phi * (y1 - y2) / 2.0;
    if (x1p == 0.0 && y1p == 0.0) || rx == 0.0 || ry == 0.0 {
        return Vec::new();
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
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
    let (v1x, v1y) = ((x1p - cxp) / rx, (y1p - cyp) / ry);
    let (v2x, v2y) = ((-x1p - cxp) / rx, (-y1p - cyp) / ry);
    let mut theta1 = unit_vector_angle(1.0, 0.0, v1x, v1y);
    let mut delta_theta = unit_vector_angle(v1x, v1y, v2x, v2y);
    if fs == 0.0 && delta_theta > 0.0 {
        delta_theta -= TAU;
    }
    if fs == 1.0 && delta_theta < 0.0 {
        delta_theta += TAU;
    }
    // `Math.max(NaN, 1)` is NaN, and a NaN count draws no segment.
    let ceil = (delta_theta.abs() / (TAU / 4.0)).ceil();
    let segments = if ceil.is_nan() {
        f64::NAN
    } else {
        ceil.max(1.0)
    };
    delta_theta /= segments;
    let mut result = Vec::new();
    let mut i = 0.0;
    while i < segments {
        let mut curve = approximate_unit_arc(theta1, delta_theta);
        for k in (0..8).step_by(2) {
            let (x, y) = (curve[k] * rx, curve[k + 1] * ry);
            curve[k] = (cos_phi * x - sin_phi * y) + cx;
            curve[k + 1] = (sin_phi * x + cos_phi * y) + cy;
        }
        result.push(curve);
        theta1 += delta_theta;
        i += 1.0;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SvgPath(d).abs().unshort().unarc().segments`, or the error message.
    fn run(d: &str) -> Result<Vec<(char, Vec<f64>)>, String> {
        let units: Vec<u16> = d.encode_utf16().collect();
        let mut segs = path_parse(&units).map_err(|e| String::from_utf16_lossy(&e))?;
        abs(&mut segs);
        unshort(&mut segs);
        unarc(&mut segs);
        Ok(segs
            .into_iter()
            .map(|s| (s.cmd as char, s.params))
            .collect())
    }

    // Expected values below are what svgpath 2.6.0 returns under Node for the same input.

    #[test]
    fn makes_segments_absolute() {
        assert_eq!(
            run("m1 2 3 4z"),
            Ok(vec![
                ('M', vec![1.0, 2.0]),
                ('L', vec![4.0, 6.0]),
                ('Z', vec![])
            ])
        );
        assert_eq!(
            run("M0 0 h10 v5 l-1-1"),
            Ok(vec![
                ('M', vec![0.0, 0.0]),
                ('H', vec![10.0]),
                ('V', vec![5.0]),
                ('L', vec![9.0, 4.0]),
            ])
        );
    }

    #[test]
    fn expands_smooth_curves() {
        assert_eq!(
            run("M0 0Q5 5 10 0T20 0"),
            Ok(vec![
                ('M', vec![0.0, 0.0]),
                ('Q', vec![5.0, 5.0, 10.0, 0.0]),
                ('Q', vec![15.0, -5.0, 20.0, 0.0]),
            ])
        );
        assert_eq!(
            run("M0 0C1 1 2 2 3 3S5 5 6 6"),
            Ok(vec![
                ('M', vec![0.0, 0.0]),
                ('C', vec![1.0, 1.0, 2.0, 2.0, 3.0, 3.0]),
                ('C', vec![4.0, 4.0, 5.0, 5.0, 6.0, 6.0]),
            ])
        );
    }

    #[test]
    fn turns_arcs_into_curves_bit_for_bit() {
        assert_eq!(
            run("M0 0A5 5 0 0 1 10 0"),
            Ok(vec![
                ('M', vec![0.0, 0.0]),
                (
                    'C',
                    vec![
                        0.0,
                        -2.761423749153966,
                        2.238576250846032,
                        -4.999999999999999,
                        4.999999999999999,
                        -5.0,
                    ]
                ),
                (
                    'C',
                    vec![
                        7.761423749153966,
                        -5.0,
                        10.0,
                        -2.761423749153968,
                        10.0,
                        -1.2246467991473533e-15,
                    ]
                ),
            ])
        );
        assert_eq!(
            run("M0 0A0 5 0 0 1 10 0"),
            Ok(vec![('M', vec![0.0, 0.0]), ('L', vec![10.0, 0.0])])
        );
    }

    #[test]
    fn reports_errors_as_svgpath_does() {
        for (d, err) in [
            (
                "M09 1",
                "SvgPath: numbers started with `0` such as `09` are illegal (at pos 1)",
            ),
            ("L1 1", "SvgPath: string should start with `M` or `m`"),
            ("M1e 2", "SvgPath: invalid float exponent (at pos 3)"),
            (
                "M0 0A5 5 0 2 1 10 0",
                "SvgPath: arc flag can be 0 or 1 only (at pos 11)",
            ),
            ("M0 0 X", "SvgPath: bad command X (at pos 5)"),
        ] {
            assert_eq!(run(d), Err(err.to_string()), "{d}");
        }
    }
}
