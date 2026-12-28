// culori 4.0.2 (https://github.com/Evercoder/culori), mirrored in Rust. Its license:
//
// MIT License
//
// Copyright (c) 2018 Dan Burzo
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! The parts of culori 4.0.2 Pairdraw uses: `parse`, the converters to `rgb`, `lrgb`, `p3`,
//! `oklch`, `hsl`, `hwb`, `lab`, `lch` and `oklab`, `inGamut`, `clampGamut`, `toGamut(dest, 'oklch')`, `formatHex`, `formatHex8`,
//! `formatRgb`, `formatCss` for `rgb` and `p3`, `wcagContrast` and `differenceEuclidean('rgb')`,
//! with JavaScript's arithmetic (V8's `Math` through `ferrigura-jsmath`, fdlibm `cbrt` here).
//! Of the `color(--x …)` profiles culori registers for its non-CSS spaces, `--jzazbz` and
//! `--jzczhz` are ported; the others parse to an error, as their converters are not.

#![forbid(unsafe_code)]

mod format;
mod named;
mod okhsl;
mod profiles;
mod regexes;
mod spaces;

pub use format::{
    difference_euclidean_rgb, format_css, format_hex, format_hex8, format_rgb, js_round, luminance,
    number_to_string, rgb_bytes, two_decimals, wcag_contrast,
};

pub use spaces::{rgb_to_xyz50, to_hsl, to_hwb, to_lab, to_lch, to_oklab};

use ferrigura_jsmath::node::{atan2, cos, pow, sin};
use named::NAMED;
use std::f64::consts::PI;

/// `color(--x …)` profiles culori registers for its non-CSS spaces whose converters are not
/// ported: none left.
pub const CUSTOM_PROFILES: &[&str] = &[];

/// JavaScript's `String.prototype.trim` whitespace and line terminators.
fn js_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(js_ws)
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Rgb,
    Hsl,
    Hwb,
    Lab,
    Lch,
    Oklab,
    Oklch,
    Lrgb,
    P3,
    A98,
    Prophoto,
    Rec2020,
    Xyz50,
    Xyz65,
    /// `jab`, which `color(--jzazbz …)` reads.
    Jab,
    /// `jch`, which `color(--jzczhz …)` reads.
    Jch,
    /// The `color(--x …)` profiles culori registers for its non-CSS spaces.
    Yiq,
    Hsv,
    Hsi,
    Cubehelix,
    Xyb,
    Itp,
    Lab65,
    Lch65,
    Luv,
    Lchuv,
    Dlab,
    Dlch,
    /// `okhsl`, from Ottosson's palette helpers.
    Okhsl,
    /// `okhsv`.
    Okhsv,
}

/// A culori color: its three channels in the mode's order, each `None` when left out (`none`).
#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub mode: Mode,
    pub c: [Option<f64>; 3],
    pub alpha: Option<f64>,
}

fn color(mode: Mode, a: f64, b: f64, c: f64, alpha: Option<f64>) -> Color {
    Color {
        mode,
        c: [Some(a), Some(b), Some(c)],
        alpha,
    }
}

pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.sign(v)`.
fn sign(v: f64) -> f64 {
    if v.is_nan() || v == 0.0 {
        v
    } else {
        v.signum()
    }
}

/// `Math.sign(v) || 1`.
fn sign_or_one(v: f64) -> f64 {
    if v.is_nan() || v == 0.0 {
        1.0
    } else {
        v.signum()
    }
}

/// V8's `Math.exp`: fdlibm's `e_exp.c` as V8's `base/ieee754.cc` carries it, step for step.
pub(crate) fn js_exp(x: f64) -> f64 {
    const LN2_HI: f64 = 6.931_471_803_691_238e-1;
    const LN2_LO: f64 = 1.908_214_929_270_587_7e-10;
    const INV_LN2: f64 = std::f64::consts::LOG2_E;
    const HALF: [f64; 2] = [0.5, -0.5];
    const P1: f64 = 1.666_666_666_666_660_2e-1;
    const P2: f64 = -2.777_777_777_701_699e-3;
    const P3: f64 = 6.613_756_436_243_062e-5;
    const P4: f64 = -1.653_390_560_978_954_3e-6;
    const P5: f64 = 4.138_136_598_963_361e-8;
    let mut x = x;
    let mut hi = 0.0;
    let mut lo = 0.0;
    let mut k = 0_i32;
    let high = (x.to_bits() >> 32) as u32;
    let xsb = (high >> 31) & 1;
    let hx = high & 0x7fff_ffff;
    if hx >= 0x4086_2E42 {
        if hx >= 0x7ff0_0000 {
            return if x.is_nan() {
                x + x
            } else if x > 0.0 {
                x
            } else {
                0.0
            };
        }
        if x > 709.782_712_893_384 {
            return f64::INFINITY;
        }
        if x < -745.133_219_101_941_1 {
            return 0.0;
        }
    }
    if hx > 0x3fd6_2e42 {
        let sign = if xsb != 0 { -1.0 } else { 1.0 };
        if hx < 0x3FF0_A2B2 {
            hi = x - LN2_HI;
            lo = if xsb != 0 { -LN2_LO } else { LN2_LO };
            k = 1 - (xsb as i32) - (xsb as i32);
        } else {
            k = (INV_LN2 * x + HALF[xsb as usize]) as i32;
            let t = k as f64;
            hi = x - sign * t * LN2_HI;
            lo = t * LN2_LO; // the sign of k is folded into t already
        }
        x = hi - lo;
    } else if hx < 0x3e30_0000 {
        if x < -745.133_219_101_941_1 {
            return 0.0;
        }
        return 1.0 + x;
    }
    let t = x * x;
    let c = x - t * (P1 + t * (P2 + t * (P3 + t * (P4 + t * P5))));
    if k == 0 {
        return 1.0 - ((x * c) / (c - 2.0) - x);
    }
    let y = 1.0 - ((lo - (x * c) / (2.0 - c)) - hi);
    if k >= -1021 {
        y * f64::from_bits(((k as i64 + 1023) as u64) << 52)
    } else {
        y * f64::from_bits((((k as i64 + 1023) + 52) as u64) << 52)
            * f64::from_bits(((1023 - 52) as u64) << 52)
    }
}

/// V8's `Math.cbrt`: fdlibm's `s_cbrt.c`, which `ieee754::cbrt` ports.
pub fn cbrt(x: f64) -> f64 {
    const B1: u32 = 715_094_163;
    const B2: u32 = 696_219_795;
    const P0: f64 = f64::from_bits(0x3ffe_03e6_0f61_e692);
    const P1: f64 = f64::from_bits(0xbffe_28e0_92f0_2420);
    const P2: f64 = f64::from_bits(0x3ff9_f160_4a49_d6c2);
    const P3: f64 = f64::from_bits(0xbfe8_44cb_bee7_51d9);
    const P4: f64 = f64::from_bits(0x3fc2_b000_d4e4_edd7);
    let bits = x.to_bits();
    let mut hx = (bits >> 32) as u32;
    let low = bits as u32;
    let sign = hx & 0x8000_0000;
    hx ^= sign;
    if hx >= 0x7ff0_0000 {
        return x + x;
    }
    let mut t: f64;
    if hx < 0x0010_0000 {
        if (hx | low) == 0 {
            return x;
        }
        t = f64::from_bits(0x4350_0000u64 << 32) * x;
        let high = (t.to_bits() >> 32) as u32;
        t = f64::from_bits(u64::from(sign | ((high & 0x7fff_ffff) / 3 + B2)) << 32);
    } else {
        t = f64::from_bits(u64::from(sign | (hx / 3 + B1)) << 32);
    }
    let mut r = (t * t) * (t / x);
    t *= (P0 + r * (P1 + r * P2)) + ((r * r) * r) * (P3 + r * P4);
    t = f64::from_bits(t.to_bits().wrapping_add(0x8000_0000) & 0xffff_ffff_c000_0000);
    let s = t * t;
    r = x / s;
    let w = t + t;
    r = (r - t) / (w + r);
    t + t * r
}

// ---------------------------------------------------------------------------------------------
// Parsing

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    Function(usize),
    Ident(usize),
    Number(f64),
    Percentage(f64),
    ParenClose,
    None,
    Hue(f64),
    /// An alpha after `/`: a number, percentage or `none`.
    Alpha(AlphaTok),
    /// `num()` returned `undefined` (a number followed by an identifier that is no angle unit).
    Undefined,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum AlphaTok {
    Number(f64),
    Percentage(f64),
    None,
}

const TYPE_ERROR: &str = "TypeError: Cannot read properties of undefined (reading 'type')";

fn is_digit(c: Option<u16>) -> bool {
    matches!(c, Some(c) if (48..=57).contains(&c))
}

fn ident_start(c: Option<u16>) -> bool {
    matches!(c, Some(c) if c > 0x7f || (c < 128 && ((c as u8).is_ascii_alphabetic() || c == 95)))
}

fn ident_char(c: Option<u16>) -> bool {
    matches!(c, Some(c) if c > 0x7f || (c < 128 && ((c as u8).is_ascii_alphanumeric() || c == 95 || c == 45)))
}

struct Lexer<'a> {
    chars: &'a [u16],
    i: usize,
    idents: Vec<Vec<u16>>,
}

impl Lexer<'_> {
    fn at(&self, k: usize) -> Option<u16> {
        self.chars.get(self.i + k).copied()
    }

    fn is_num(&self) -> bool {
        let ch = self.at(0);
        let ch1 = self.at(1);
        if ch == Some(45) || ch == Some(43) {
            return is_digit(ch1) || (ch1 == Some(46) && is_digit(self.at(2)));
        }
        if ch == Some(46) {
            return is_digit(ch1);
        }
        is_digit(ch)
    }

    fn is_ident(&self) -> bool {
        if self.i >= self.chars.len() {
            return false;
        }
        let ch = self.at(0);
        if ident_start(ch) {
            return true;
        }
        if ch == Some(45) {
            if self.chars.len() - self.i < 2 {
                return false;
            }
            let ch1 = self.at(1);
            return ch1 == Some(45) || ident_start(ch1);
        }
        false
    }

    fn digits(&mut self, out: &mut String) {
        while is_digit(self.at(0)) {
            out.push(char::from(self.chars[self.i] as u8));
            self.i += 1;
        }
    }

    fn ident(&mut self) -> Vec<u16> {
        let start = self.i;
        while self.i < self.chars.len() && ident_char(self.at(0)) {
            self.i += 1;
        }
        self.chars[start..self.i].to_vec()
    }

    fn num(&mut self) -> Tok {
        let mut value = String::new();
        if self.at(0) == Some(45) || self.at(0) == Some(43) {
            value.push(char::from(self.chars[self.i] as u8));
            self.i += 1;
        }
        self.digits(&mut value);
        if self.at(0) == Some(46) && is_digit(self.at(1)) {
            value.push('.');
            self.i += 1;
            self.digits(&mut value);
        }
        if self.at(0) == Some(101) || self.at(0) == Some(69) {
            if (self.at(1) == Some(45) || self.at(1) == Some(43)) && is_digit(self.at(2)) {
                value.push('e');
                value.push(char::from(self.chars[self.i + 1] as u8));
                self.i += 2;
                self.digits(&mut value);
            } else if is_digit(self.at(1)) {
                value.push('e');
                self.i += 1;
                self.digits(&mut value);
            }
        }
        let number = value.parse::<f64>().unwrap_or(f64::NAN);
        if self.is_ident() {
            let id = String::from_utf16_lossy(&self.ident());
            return match id.as_str() {
                "deg" => Tok::Hue(number),
                "rad" => Tok::Hue(number * (180.0 / PI)),
                "grad" => Tok::Hue(number * (9.0 / 10.0)),
                "turn" => Tok::Hue(number * 360.0),
                _ => Tok::Undefined,
            };
        }
        if self.at(0) == Some(37) {
            self.i += 1;
            return Tok::Percentage(number);
        }
        Tok::Number(number)
    }

    fn skip_ws(&mut self) {
        while self.i < self.chars.len() && matches!(self.at(0), Some(10 | 9 | 32)) {
            self.i += 1;
        }
    }
}

/// `tokenize`: `Ok(None)` where culori returns undefined, `Err` where it throws.
/// Tokens, with the identifier texts they index.
type Tokens = (Vec<Tok>, Vec<Vec<u16>>);

fn tokenize(chars: &[u16]) -> Result<Option<Tokens>, String> {
    let mut lx = Lexer {
        chars,
        i: 0,
        idents: Vec::new(),
    };
    let mut tokens = Vec::new();
    while lx.i < chars.len() {
        let ch = chars[lx.i];
        lx.i += 1;
        match ch {
            10 | 9 | 32 => lx.skip_ws(),
            44 => return Ok(None),
            41 => tokens.push(Tok::ParenClose),
            43 | 46 => {
                lx.i -= 1;
                if !lx.is_num() {
                    return Ok(None);
                }
                tokens.push(lx.num());
            }
            45 => {
                lx.i -= 1;
                if lx.is_num() {
                    tokens.push(lx.num());
                } else if lx.is_ident() {
                    let id = lx.ident();
                    lx.idents.push(id);
                    tokens.push(Tok::Ident(lx.idents.len() - 1));
                } else {
                    return Ok(None);
                }
            }
            47 => {
                lx.skip_ws();
                if lx.is_num() {
                    match lx.num() {
                        Tok::Undefined => return Err(TYPE_ERROR.into()),
                        Tok::Number(n) => {
                            tokens.push(Tok::Alpha(AlphaTok::Number(n)));
                            continue;
                        }
                        Tok::Percentage(n) => {
                            tokens.push(Tok::Alpha(AlphaTok::Percentage(n)));
                            continue;
                        }
                        _ => {}
                    }
                }
                if lx.is_ident() && lx.ident() == utf16("none") {
                    tokens.push(Tok::Alpha(AlphaTok::None));
                    continue;
                }
                return Ok(None);
            }
            _ if is_digit(Some(ch)) => {
                lx.i -= 1;
                tokens.push(lx.num());
            }
            _ if ident_start(Some(ch)) => {
                lx.i -= 1;
                let id = lx.ident();
                if lx.at(0) == Some(40) {
                    lx.i += 1;
                    lx.idents.push(id);
                    tokens.push(Tok::Function(lx.idents.len() - 1));
                } else if id == utf16("none") {
                    tokens.push(Tok::None);
                } else {
                    lx.idents.push(id);
                    tokens.push(Tok::Ident(lx.idents.len() - 1));
                }
            }
            _ => return Ok(None),
        }
    }
    Ok(Some((tokens, lx.idents)))
}

/// `consumeCoords` from `tokens[from..]`: three coordinates and an alpha (`Tok::None` when
/// absent), or `None`.
fn consume_coords(
    tokens: &[Tok],
    from: usize,
    include_hue: bool,
) -> Result<Option<[Tok; 4]>, String> {
    let mut coords: Vec<Tok> = Vec::new();
    let mut i = from;
    while i < tokens.len() {
        let token = tokens[i];
        i += 1;
        match token {
            Tok::Undefined => return Err(TYPE_ERROR.into()),
            Tok::None | Tok::Number(_) | Tok::Alpha(_) | Tok::Percentage(_) => coords.push(token),
            Tok::Hue(_) if include_hue => coords.push(token),
            Tok::ParenClose => {
                if i < tokens.len() {
                    return Ok(None);
                }
            }
            _ => return Ok(None),
        }
    }
    if coords.len() < 3 || coords.len() > 4 {
        return Ok(None);
    }
    if coords.len() == 4 {
        coords[3] = match coords[3] {
            Tok::Alpha(AlphaTok::Number(n)) => Tok::Number(n),
            Tok::Alpha(AlphaTok::Percentage(n)) => Tok::Percentage(n),
            Tok::Alpha(AlphaTok::None) => Tok::None,
            _ => return Ok(None),
        };
    } else {
        coords.push(Tok::None);
    }
    if coords.iter().any(|c| matches!(c, Tok::Alpha(_))) {
        return Ok(None);
    }
    Ok(Some([coords[0], coords[1], coords[2], coords[3]]))
}

fn alpha_of(t: Tok) -> Option<f64> {
    match t {
        Tok::Number(n) => Some(js_min(1.0, js_max(0.0, n))),
        Tok::Percentage(n) => Some(js_min(1.0, js_max(0.0, n / 100.0))),
        _ => None,
    }
}

fn hue(t: Tok) -> Option<Option<f64>> {
    match t {
        Tok::None => Some(None),
        Tok::Percentage(_) => None,
        Tok::Number(v) | Tok::Hue(v) => Some(Some(v)),
        _ => None,
    }
}

fn val(t: Tok) -> f64 {
    match t {
        Tok::Number(v) | Tok::Percentage(v) | Tok::Hue(v) => v,
        _ => f64::NAN,
    }
}

/// The modern-syntax function parsers, in culori's registration order.
fn parse_modern(name: &str, co: [Tok; 4]) -> Option<Color> {
    let [x, y, z, a] = co;
    let alpha = alpha_of(a);
    let is_hue = |t: Tok| matches!(t, Tok::Hue(_));
    let is_none = |t: Tok| t == Tok::None;
    let opt = |t: Tok, f: &dyn Fn(Tok) -> f64| if is_none(t) { None } else { Some(f(t)) };
    match name {
        "hsl" | "hsla" | "hwb" => {
            let h = hue(x)?;
            if is_hue(y) || is_hue(z) {
                return None;
            }
            let mode = if name == "hwb" { Mode::Hwb } else { Mode::Hsl };
            let pct = |t: Tok| val(t) / 100.0;
            Some(Color {
                mode,
                c: [h, opt(y, &pct), opt(z, &pct)],
                alpha,
            })
        }
        "lab" | "oklab" => {
            if is_hue(x) || is_hue(y) || is_hue(z) {
                return None;
            }
            let ok = name == "oklab";
            let l = |t: Tok| {
                if ok {
                    js_min(
                        js_max(
                            0.0,
                            if matches!(t, Tok::Number(_)) {
                                val(t)
                            } else {
                                val(t) / 100.0
                            },
                        ),
                        1.0,
                    )
                } else {
                    js_min(js_max(0.0, val(t)), 100.0)
                }
            };
            let ab = |t: Tok| {
                if matches!(t, Tok::Number(_)) {
                    val(t)
                } else if ok {
                    (val(t) * 0.4) / 100.0
                } else {
                    (val(t) * 125.0) / 100.0
                }
            };
            let mode = if ok { Mode::Oklab } else { Mode::Lab };
            Some(Color {
                mode,
                c: [opt(x, &l), opt(y, &ab), opt(z, &ab)],
                alpha,
            })
        }
        "lch" | "oklch" => {
            if is_hue(x) {
                return None;
            }
            let ok = name == "oklch";
            let l = |t: Tok| {
                if ok {
                    js_min(
                        js_max(
                            0.0,
                            if matches!(t, Tok::Number(_)) {
                                val(t)
                            } else {
                                val(t) / 100.0
                            },
                        ),
                        1.0,
                    )
                } else {
                    js_min(js_max(0.0, val(t)), 100.0)
                }
            };
            let c = |t: Tok| {
                js_max(
                    0.0,
                    if matches!(t, Tok::Number(_)) {
                        val(t)
                    } else if ok {
                        (val(t) * 0.4) / 100.0
                    } else {
                        (val(t) * 150.0) / 100.0
                    },
                )
            };
            let lv = opt(x, &l);
            let cv = opt(y, &c);
            let h = hue(z)?;
            let mode = if ok { Mode::Oklch } else { Mode::Lch };
            Some(Color {
                mode,
                c: [lv, cv, h],
                alpha,
            })
        }
        "rgb" | "rgba" => {
            if is_hue(x) || is_hue(y) || is_hue(z) {
                return None;
            }
            let ch = |t: Tok| {
                if matches!(t, Tok::Number(_)) {
                    val(t) / 255.0
                } else {
                    val(t) / 100.0
                }
            };
            Some(Color {
                mode: Mode::Rgb,
                c: [opt(x, &ch), opt(y, &ch), opt(z, &ch)],
                alpha,
            })
        }
        _ => None,
    }
}

fn hex_number(n: u32, len: usize) -> Option<Color> {
    let f = |v: u32| f64::from(v) / 255.0;
    match len {
        3 => Some(color(
            Mode::Rgb,
            f(((n >> 8) & 0xf) | ((n >> 4) & 0xf0)),
            f(((n >> 4) & 0xf) | (n & 0xf0)),
            f((n & 0xf) | ((n << 4) & 0xf0)),
            None,
        )),
        4 => Some(color(
            Mode::Rgb,
            f(((n >> 12) & 0xf) | ((n >> 8) & 0xf0)),
            f(((n >> 8) & 0xf) | ((n >> 4) & 0xf0)),
            f(((n >> 4) & 0xf) | (n & 0xf0)),
            Some(f((n & 0xf) | ((n << 4) & 0xf0))),
        )),
        6 => Some(color(
            Mode::Rgb,
            f((n >> 16) & 0xff),
            f((n >> 8) & 0xff),
            f(n & 0xff),
            None,
        )),
        8 => Some(color(
            Mode::Rgb,
            f((n >> 24) & 0xff),
            f((n >> 16) & 0xff),
            f((n >> 8) & 0xff),
            Some(f(n & 0xff)),
        )),
        _ => None,
    }
}

fn js_number(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(f64::NAN)
}

fn hue_to_deg(v: f64, unit: &str) -> f64 {
    match unit {
        "deg" => v,
        "rad" => (v / PI) * 180.0,
        "grad" => (v / 10.0) * 9.0,
        _ => v * 360.0,
    }
}

/// The legacy (comma) `rgb()` and `hsl()` parsers, the hex parser, names and `transparent`.
fn parse_legacy_hsl(s: &str) -> Option<Color> {
    let m = regexes::captures(&regexes::HSL_OLD, s)?;
    let g = |i: usize| m.get(i).map(|x| js_number(x.as_str()));
    let h = if let Some(v) = g(3) {
        Some(v)
    } else if let (Some(v), Some(u)) = (g(1), m.get(2)) {
        Some(hue_to_deg(v, u.as_str()))
    } else {
        None
    };
    let pct = |v: f64| js_min(js_max(0.0, v / 100.0), 1.0);
    let alpha = if let Some(v) = g(6) {
        Some(js_max(0.0, js_min(1.0, v / 100.0)))
    } else {
        g(7).map(|v| js_max(0.0, js_min(1.0, v)))
    };
    Some(Color {
        mode: Mode::Hsl,
        c: [h, g(4).map(pct), g(5).map(pct)],
        alpha,
    })
}

fn parse_legacy_rgb(s: &str) -> Option<Color> {
    let (m, div) = if let Some(m) = regexes::captures(&regexes::RGB_NUM_OLD, s) {
        (m, 255.0)
    } else {
        (regexes::captures(&regexes::RGB_PER_OLD, s)?, 100.0)
    };
    let g = |i: usize| m.get(i).map(|x| js_number(x.as_str()));
    let alpha = if let Some(v) = g(4) {
        Some(js_max(0.0, js_min(1.0, v / 100.0)))
    } else {
        g(5).map(|v| js_max(0.0, js_min(1.0, v)))
    };
    Some(Color {
        mode: Mode::Rgb,
        c: [
            g(1).map(|v| v / div),
            g(2).map(|v| v / div),
            g(3).map(|v| v / div),
        ],
        alpha,
    })
}

fn profile_mode(name: &str) -> Option<Mode> {
    Some(match name {
        "a98-rgb" => Mode::A98,
        "display-p3" => Mode::P3,
        "prophoto-rgb" => Mode::Prophoto,
        "rec2020" => Mode::Rec2020,
        "srgb-linear" => Mode::Lrgb,
        "srgb" => Mode::Rgb,
        "xyz-d50" => Mode::Xyz50,
        "xyz" | "xyz-d65" => Mode::Xyz65,
        "--jzazbz" => Mode::Jab,
        "--jzczhz" => Mode::Jch,
        "--yiq" => Mode::Yiq,
        "--hsv" => Mode::Hsv,
        "--hsi" => Mode::Hsi,
        "--cubehelix" => Mode::Cubehelix,
        "--xyb" => Mode::Xyb,
        "--ictcp" => Mode::Itp,
        "--lab-d65" => Mode::Lab65,
        "--lch-d65" => Mode::Lch65,
        "--luv" => Mode::Luv,
        "--lchuv" => Mode::Lchuv,
        "--din99o-lab" => Mode::Dlab,
        "--din99o-lch" => Mode::Dlch,
        "--okhsl" => Mode::Okhsl,
        "--okhsv" => Mode::Okhsv,
        _ => return None,
    })
}

/// culori's `parse`: `Ok(None)` for no color, `Err` where culori throws.
pub fn parse(input: &str) -> Result<Option<Color>, String> {
    let units: Vec<u16> = js_trim(input).encode_utf16().collect();
    let tokens = tokenize(&units)?;
    let mut modern: Option<(String, [Tok; 4])> = None;
    if let Some((toks, idents)) = &tokens
        && let Some(Tok::Function(f)) = toks.first()
        && let Some(co) = consume_coords(toks, 1, true)?
    {
        modern = Some((String::from_utf16_lossy(&idents[*f]), co));
    }
    if let Some((name, co)) = &modern {
        // hsl, hwb, lab, lch, oklab, oklch and rgb come before the hex and named parsers, and
        // only one of them accepts a given function name.
        if let Some(c) = parse_modern(name, *co) {
            return Ok(Some(c));
        }
    }
    if let Some(c) = parse_legacy_hsl(input) {
        return Ok(Some(c));
    }
    if let Some(m) = regexes::captures(&regexes::HEX, input) {
        let digits = m.get(1).map_or("", |x| x.as_str());
        let n = u32::from_str_radix(digits, 16).unwrap_or(0);
        return Ok(hex_number(n, digits.len()));
    }
    if let Some(c) = parse_legacy_rgb(input) {
        return Ok(Some(c));
    }
    let lower = input.to_lowercase();
    if let Some((_, n)) = NAMED.iter().find(|(name, _)| *name == lower) {
        return Ok(hex_number(*n, 6));
    }
    if input == "transparent" {
        return Ok(Some(color(Mode::Rgb, 0.0, 0.0, 0.0, Some(0.0))));
    }
    let Some((toks, idents)) = tokens else {
        return Ok(None);
    };
    // parseColorSyntax
    match toks.first() {
        Some(Tok::Function(f)) if idents[*f] == utf16("color") => {}
        _ => return Ok(None),
    }
    let profile = match toks.get(1) {
        None | Some(Tok::Undefined) => return Err(TYPE_ERROR.into()),
        Some(Tok::Ident(i)) => String::from_utf16_lossy(&idents[*i]),
        Some(_) => return Ok(None),
    };
    let mode = profile_mode(&profile);
    let custom = profile.starts_with("--") && CUSTOM_PROFILES.contains(&profile.as_str());
    if mode.is_none() && !custom && !js_object::is_object_prototype_key(&profile) {
        return Ok(None);
    }
    let Some(co) = consume_coords(&toks, 2, false)? else {
        return Ok(None);
    };
    let Some(mode) = mode else {
        if custom {
            return Err(format!("Error: color({profile} …) is not ported to Rust"));
        }
        return Err("TypeError: Cannot read properties of undefined (reading 'channels')".into());
    };
    let ch = |t: Tok| match t {
        Tok::None => None,
        Tok::Number(v) => Some(v),
        t => Some(val(t) / 100.0),
    };
    Ok(Some(Color {
        mode,
        c: [ch(co[0]), ch(co[1]), ch(co[2])],
        alpha: alpha_of(co[3]),
    }))
}

// ---------------------------------------------------------------------------------------------
// Converters

fn z(x: Option<f64>) -> f64 {
    x.unwrap_or(0.0)
}

fn srgb_to_linear(c: f64) -> f64 {
    let abs = c.abs();
    if abs <= 0.04045 {
        return c / 12.92;
    }
    sign_or_one(c) * pow((abs + 0.055) / 1.055, 2.4)
}

fn linear_to_srgb(c: f64) -> f64 {
    let abs = c.abs();
    if abs > 0.0031308 {
        return sign_or_one(c) * (1.055 * pow(abs, 1.0 / 2.4) - 0.055);
    }
    c * 12.92
}

fn lin3(c: &Color) -> [f64; 3] {
    [
        srgb_to_linear(z(c.c[0])),
        srgb_to_linear(z(c.c[1])),
        srgb_to_linear(z(c.c[2])),
    ]
}

fn from_linear(mode: Mode, r: f64, g: f64, b: f64, alpha: Option<f64>) -> Color {
    color(
        mode,
        linear_to_srgb(r),
        linear_to_srgb(g),
        linear_to_srgb(b),
        alpha,
    )
}

fn xyz(c: &Color) -> [f64; 3] {
    [z(c.c[0]), z(c.c[1]), z(c.c[2])]
}

fn xyz65_to_rgb(c: &Color) -> Color {
    let [x, y, zz] = xyz(c);
    from_linear(
        Mode::Rgb,
        x * 3.240_969_941_904_522_6 - y * 1.537_383_177_570_094 - 0.498_610_760_293_003_4 * zz,
        x * -0.969_243_636_280_879_6 + y * 1.875_967_501_507_720_4 + 0.041_555_057_407_175_6 * zz,
        x * 0.055_630_079_696_993_6 - y * 0.203_976_958_888_976_5 + 1.056_971_514_242_878_4 * zz,
        c.alpha,
    )
}

fn xyz50_to_rgb(c: &Color) -> Color {
    let [x, y, zz] = xyz(c);
    from_linear(
        Mode::Rgb,
        x * 3.134_135_956_995_870_7 - y * 1.617_386_332_161_253_8 - 0.490_661_946_008_353_2 * zz,
        x * -0.978_795_502_912_089 + y * 1.916_254_567_259_524 + 0.033_442_731_161_319_49 * zz,
        x * 0.071_955_379_884_116_77 - y * 0.228_976_826_415_832_2 + 1.405_386_058_324_125 * zz,
        c.alpha,
    )
}

fn rgb_to_xyz65(c: &Color) -> Color {
    let [r, g, b] = lin3(c);
    color(
        Mode::Xyz65,
        0.412_390_799_265_959_3 * r + 0.357_584_339_383_878 * g + 0.180_480_788_401_834_3 * b,
        0.212_639_005_871_510_2 * r + 0.715_168_678_767_756 * g + 0.072_192_315_360_733_7 * b,
        0.019_330_818_715_591_8 * r + 0.119_194_779_794_626 * g + 0.950_532_152_249_660_7 * b,
        c.alpha,
    )
}

fn xyz65_to_p3(c: &Color) -> Color {
    let [x, y, zz] = xyz(c);
    from_linear(
        Mode::P3,
        x * 2.493_496_911_941_426_3 - y * 0.931_383_617_919_124_2 - 0.402_710_784_450_717 * zz,
        x * -0.829_488_969_561_574_9 + y * 1.762_664_060_318_346_5 + 0.023_624_685_841_943_6 * zz,
        x * 0.035_845_830_243_784_5 - y * 0.076_172_389_268_041_8 + 0.956_884_524_007_687_1 * zz,
        c.alpha,
    )
}

fn p3_to_xyz65(c: &Color) -> Color {
    let [r, g, b] = lin3(c);
    color(
        Mode::Xyz65,
        0.486_570_948_648_216 * r + 0.265_667_693_169_093 * g + 0.198_217_285_234_362_5 * b,
        0.228_974_564_069_748_7 * r + 0.691_738_521_836_506_2 * g + 0.079_286_914_093_745 * b,
        0.0 * r + 0.045_113_381_858_902_6 * g + 1.043_944_368_900_976 * b,
        c.alpha,
    )
}

fn a98_to_xyz65(c: &Color) -> Color {
    let lin = |v: f64| pow(v.abs(), 563.0 / 256.0) * sign(v);
    let (r, g, b) = (lin(z(c.c[0])), lin(z(c.c[1])), lin(z(c.c[2])));
    color(
        Mode::Xyz65,
        0.576_669_042_910_130_5 * r + 0.185_558_237_906_546_3 * g + 0.188_228_646_234_994_7 * b,
        0.297_344_975_250_536 * r + 0.627_363_566_255_466_1 * g + 0.075_291_458_493_997_9 * b,
        0.027_031_361_386_412_3 * r + 0.070_688_852_535_827_2 * g + 0.991_337_536_837_638_6 * b,
        c.alpha,
    )
}

fn prophoto_to_xyz50(c: &Color) -> Color {
    let lin = |v: f64| {
        let abs = v.abs();
        if abs >= 16.0 / 512.0 {
            sign(v) * pow(abs, 1.8)
        } else {
            v / 16.0
        }
    };
    let (r, g, b) = (lin(z(c.c[0])), lin(z(c.c[1])), lin(z(c.c[2])));
    color(
        Mode::Xyz50,
        0.797_766_644_900_642_3 * r + 0.135_181_297_400_533_1 * g + 0.031_347_734_128_392_2 * b,
        0.288_074_828_819_401_3 * r + 0.711_835_234_241_873_1 * g + 0.000_089_936_938_725_6 * b,
        0.0 * r + 0.0 * g + 0.825_104_602_510_460_2 * b,
        c.alpha,
    )
}

fn rec2020_to_xyz65(c: &Color) -> Color {
    const ALPHA: f64 = 1.099_296_826_809_44;
    const BETA: f64 = 0.018_053_968_510_807;
    let lin = |v: f64| {
        let abs = v.abs();
        if abs < BETA * 4.5 {
            return v / 4.5;
        }
        sign_or_one(v) * pow((abs + ALPHA - 1.0) / ALPHA, 1.0 / 0.45)
    };
    let (r, g, b) = (lin(z(c.c[0])), lin(z(c.c[1])), lin(z(c.c[2])));
    color(
        Mode::Xyz65,
        0.636_958_048_301_291_1 * r + 0.144_616_903_586_208_3 * g + 0.168_880_975_164_172_1 * b,
        0.262_700_212_011_267 * r + 0.677_998_071_518_870_8 * g + 0.059_301_716_469_862 * b,
        0.0 * r + 0.028_072_693_049_087_4 * g + 1.060_985_057_710_790_9 * b,
        c.alpha,
    )
}

fn lab_to_xyz50(c: &Color) -> Color {
    let k = pow(29.0, 3.0) / pow(3.0, 3.0);
    let e = pow(6.0, 3.0) / pow(29.0, 3.0);
    let f = |v: f64| {
        if pow(v, 3.0) > e {
            pow(v, 3.0)
        } else {
            (116.0 * v - 16.0) / k
        }
    };
    let [l, a, b] = xyz(c);
    let fy = (l + 16.0) / 116.0;
    let fx = a / 500.0 + fy;
    let fz = fy - b / 200.0;
    color(
        Mode::Xyz50,
        f(fx) * (0.3457 / 0.3585),
        f(fy) * 1.0,
        f(fz) * ((1.0 - 0.3457 - 0.3585) / 0.3585),
        c.alpha,
    )
}

fn lch_to_lab(c: &Color, mode: Mode) -> Color {
    let h = z(c.c[2]);
    let ch = c.c[1].filter(|v| *v != 0.0 && !v.is_nan());
    Color {
        mode,
        c: [
            c.c[0],
            Some(ch.map_or(0.0, |v| v * cos((h / 180.0) * PI))),
            Some(ch.map_or(0.0, |v| v * sin((h / 180.0) * PI))),
        ],
        alpha: c.alpha,
    }
}

fn normalize_hue(h: f64) -> f64 {
    let h = h % 360.0;
    if h < 0.0 { h + 360.0 } else { h }
}

fn lab_to_lch(c: &Color, mode: Mode) -> Color {
    let a = z(c.c[1]);
    let b = z(c.c[2]);
    let ch = (a * a + b * b).sqrt();
    let h = if ch != 0.0 && !ch.is_nan() {
        Some(normalize_hue((atan2(b, a) * 180.0) / PI))
    } else {
        None
    };
    Color {
        mode,
        c: [c.c[0], Some(ch), h],
        alpha: c.alpha,
    }
}

/// `convertOklabToLrgb`'s channels, before the sRGB transfer.
pub(crate) fn oklab_to_lrgb_channels(l: f64, a: f64, b: f64) -> [f64; 3] {
    let ll = pow(
        l + 0.396_337_777_376_174_9 * a + 0.215_803_757_309_913_6 * b,
        3.0,
    );
    let m = pow(
        l - 0.105_561_345_815_658_6 * a - 0.063_854_172_825_813_3 * b,
        3.0,
    );
    let s = pow(
        l - 0.089_484_177_529_811_9 * a - 1.291_485_548_019_409_2 * b,
        3.0,
    );
    [
        4.076_741_636_075_957 * ll - 3.307_711_539_258_061_6 * m + 0.230_969_903_182_104_4 * s,
        -1.268_437_973_285_031_7 * ll + 2.609_757_349_287_688_7 * m - 0.341_319_376_002_657_3 * s,
        -0.004_196_076_138_675_6 * ll - 0.703_418_617_935_936_2 * m + 1.707_614_694_074_611_7 * s,
    ]
}

fn oklab_to_rgb(c: &Color) -> Color {
    let [l, a, b] = xyz(c);
    let ll = pow(
        l + 0.396_337_777_376_174_9 * a + 0.215_803_757_309_913_6 * b,
        3.0,
    );
    let m = pow(
        l - 0.105_561_345_815_658_6 * a - 0.063_854_172_825_813_3 * b,
        3.0,
    );
    let s = pow(
        l - 0.089_484_177_529_811_9 * a - 1.291_485_548_019_409_2 * b,
        3.0,
    );
    from_linear(
        Mode::Rgb,
        4.076_741_636_075_957 * ll - 3.307_711_539_258_061_6 * m + 0.230_969_903_182_104_4 * s,
        -1.268_437_973_285_031_7 * ll + 2.609_757_349_287_688_7 * m - 0.341_319_376_002_657_3 * s,
        -0.004_196_076_138_675_6 * ll - 0.703_418_617_935_936_2 * m + 1.707_614_694_074_611_7 * s,
        c.alpha,
    )
}

/// `convertLrgbToOklab`.
fn lrgb_to_oklab(c: &Color) -> Color {
    let [r, g, b] = xyz(c);
    let l =
        cbrt(0.412_221_469_470_763 * r + 0.536_332_537_261_734_8 * g + 0.051_445_993_267_502_2 * b);
    let m = cbrt(
        0.211_903_495_817_825_2 * r + 0.680_699_550_645_234_4 * g + 0.107_396_953_536_940_6 * b,
    );
    let s = cbrt(
        0.088_302_459_190_056_4 * r + 0.281_718_839_136_121_5 * g + 0.629_978_701_673_822_2 * b,
    );
    color(
        Mode::Oklab,
        0.210_454_268_309_314 * l + 0.793_617_774_702_305_4 * m - 0.004_072_043_011_619_3 * s,
        1.977_998_532_431_168_4 * l - 2.428_592_242_048_58 * m + 0.450_593_709_617_411 * s,
        0.025_904_042_465_547_8 * l + 0.782_771_712_457_529_6 * m - 0.808_675_754_923_077_4 * s,
        c.alpha,
    )
}

/// `convertRgbToOklab`: through linear sRGB, with no chroma for achromatic colors.
fn rgb_to_oklab(c: &Color) -> Color {
    let [r, g, b] = lin3(c);
    let mut out = lrgb_to_oklab(&color(Mode::Lrgb, r, g, b, c.alpha));
    if c.c[0] == c.c[2] && c.c[2] == c.c[1] {
        out.c[1] = Some(0.0);
        out.c[2] = Some(0.0);
    }
    out
}

fn hsv_to_rgb(h: Option<f64>, s: f64, v: f64, alpha: Option<f64>) -> Color {
    let h = normalize_hue(z(h));
    let f = (((h / 60.0) % 2.0) - 1.0).abs();
    let sector = (h / 60.0).floor();
    let (r, g, b) = if sector == 0.0 {
        (v, v * (1.0 - s * f), v * (1.0 - s))
    } else if sector == 1.0 {
        (v * (1.0 - s * f), v, v * (1.0 - s))
    } else if sector == 2.0 {
        (v * (1.0 - s), v, v * (1.0 - s * f))
    } else if sector == 3.0 {
        (v * (1.0 - s), v * (1.0 - s * f), v)
    } else if sector == 4.0 {
        (v * (1.0 - s * f), v * (1.0 - s), v)
    } else if sector == 5.0 {
        (v, v * (1.0 - s), v * (1.0 - s * f))
    } else {
        (v * (1.0 - s), v * (1.0 - s), v * (1.0 - s))
    };
    color(Mode::Rgb, r, g, b, alpha)
}

fn hsl_to_rgb(c: &Color) -> Color {
    let h = normalize_hue(z(c.c[0]));
    let s = z(c.c[1]);
    let l = z(c.c[2]);
    let m1 = l + s * (if l < 0.5 { l } else { 1.0 - l });
    let m2 = m1 - (m1 - l) * 2.0 * (((h / 60.0) % 2.0) - 1.0).abs();
    let o = 2.0 * l - m1;
    let sector = (h / 60.0).floor();
    let (r, g, b) = if sector == 0.0 {
        (m1, m2, o)
    } else if sector == 1.0 {
        (m2, m1, o)
    } else if sector == 2.0 {
        (o, m1, m2)
    } else if sector == 3.0 {
        (o, m2, m1)
    } else if sector == 4.0 {
        (m2, o, m1)
    } else if sector == 5.0 {
        (m1, o, m2)
    } else {
        (o, o, o)
    };
    color(Mode::Rgb, r, g, b, c.alpha)
}

fn hwb_to_rgb(c: &Color) -> Color {
    let mut w = z(c.c[1]);
    let mut b = z(c.c[2]);
    if w + b > 1.0 {
        let s = w + b;
        w /= s;
        b /= s;
    }
    hsv_to_rgb(
        c.c[0],
        if b == 1.0 { 1.0 } else { 1.0 - w / (1.0 - b) },
        1.0 - b,
        c.alpha,
    )
}

/// `convertJabToXyz65`: Jzazbz through the inverse of its Perceptual Quantizer.
fn jab_to_xyz65(c: &Color) -> Color {
    const N: f64 = 0.159_301_757_812_5;
    const C1: f64 = 0.835_937_5;
    const C2: f64 = 18.851_562_5;
    const C3: f64 = 18.687_5;
    const P: f64 = 134.034_374_999_999_98;
    const D0: f64 = 1.629_549_953_282_156_6e-11;
    let decode = |v: f64| {
        if v < 0.0 {
            return 0.0;
        }
        let vp = pow(v, 1.0 / P);
        10000.0 * pow((C1 - vp) / (C3 * vp - C2), 1.0 / N)
    };
    let [j, a, b] = xyz(c);
    let i = (j + D0) / (0.44 + 0.56 * (j + D0));
    let l = decode(i + 0.138_605_04 * a + 0.058_047_316 * b);
    let m = decode(i - 0.138_605_04 * a - 0.058_047_316 * b);
    let s = decode(i - 0.096_019_242 * a - 0.811_891_9 * b);
    let rel = |v: f64| v / 203.0;
    color(
        Mode::Xyz65,
        rel(1.661_373_024_652_174 * l - 0.914_523_081_304_348 * m + 0.231_362_081_739_130_45 * s),
        rel(-0.325_075_861_184_453_3 * l + 1.571_847_026_732_543 * m - 0.218_253_834_532_279_28 * s),
        rel(-0.090_982_811 * l - 0.312_728_29 * m + 1.522_766_6 * s),
        c.alpha,
    )
}

/// `converter('rgb')`.
pub fn to_rgb(c: &Color) -> Color {
    match c.mode {
        Mode::Rgb => *c,
        Mode::Hsl => hsl_to_rgb(c),
        Mode::Hwb => hwb_to_rgb(c),
        Mode::Lab => xyz50_to_rgb(&lab_to_xyz50(c)),
        Mode::Lch => xyz50_to_rgb(&lab_to_xyz50(&lch_to_lab(c, Mode::Lab))),
        Mode::Oklab => oklab_to_rgb(c),
        Mode::Oklch => oklab_to_rgb(&lch_to_lab(c, Mode::Oklab)),
        Mode::Lrgb => from_linear(Mode::Rgb, z(c.c[0]), z(c.c[1]), z(c.c[2]), c.alpha),
        Mode::P3 => xyz65_to_rgb(&p3_to_xyz65(c)),
        Mode::A98 => xyz65_to_rgb(&a98_to_xyz65(c)),
        Mode::Prophoto => xyz50_to_rgb(&prophoto_to_xyz50(c)),
        Mode::Rec2020 => xyz65_to_rgb(&rec2020_to_xyz65(c)),
        Mode::Xyz50 => xyz50_to_rgb(c),
        Mode::Xyz65 => xyz65_to_rgb(c),
        Mode::Jab => xyz65_to_rgb(&jab_to_xyz65(c)),
        Mode::Jch => xyz65_to_rgb(&jab_to_xyz65(&lch_to_lab(c, Mode::Jab))),
        Mode::Yiq => profiles::yiq_to_rgb(c),
        Mode::Hsv => profiles::hsv_to_rgb(c),
        Mode::Hsi => profiles::hsi_to_rgb(c),
        Mode::Cubehelix => profiles::cubehelix_to_rgb(c),
        Mode::Xyb => profiles::xyb_to_rgb(c),
        Mode::Itp => xyz65_to_rgb(&profiles::itp_to_xyz65(c)),
        Mode::Lab65 => xyz65_to_rgb(&profiles::lab65_to_xyz65(c)),
        Mode::Lch65 => xyz65_to_rgb(&profiles::lab65_to_xyz65(&profiles::lch65_to_lab65(c))),
        Mode::Luv => xyz50_to_rgb(&profiles::luv_to_xyz50(c)),
        Mode::Lchuv => xyz50_to_rgb(&profiles::luv_to_xyz50(&profiles::lchuv_to_luv(c))),
        Mode::Dlab => xyz65_to_rgb(&profiles::lab65_to_xyz65(&profiles::dlab_to_lab65(c))),
        Mode::Dlch => xyz65_to_rgb(&profiles::lab65_to_xyz65(&profiles::dlch_to_lab65(c))),
        Mode::Okhsl => oklab_to_rgb(&okhsl::okhsl_to_oklab(c)),
        Mode::Okhsv => oklab_to_rgb(&okhsl::okhsv_to_oklab(c)),
    }
}

/// `converter('p3')`.
pub fn to_p3(c: &Color) -> Color {
    match c.mode {
        Mode::P3 => *c,
        Mode::Xyz65 => xyz65_to_p3(c),
        _ => xyz65_to_p3(&rgb_to_xyz65(&to_rgb(c))),
    }
}

/// `converter('lrgb')`.
pub fn to_lrgb(c: &Color) -> Color {
    match c.mode {
        Mode::Lrgb => *c,
        _ => {
            let rgb = to_rgb(c);
            let [r, g, b] = lin3(&rgb);
            color(Mode::Lrgb, r, g, b, rgb.alpha)
        }
    }
}

/// `converter('oklch')`.
pub fn to_oklch(c: &Color) -> Color {
    match c.mode {
        Mode::Oklch => *c,
        Mode::Oklab => lab_to_lch(c, Mode::Oklch),
        _ => lab_to_lch(&rgb_to_oklab(&to_rgb(c)), Mode::Oklch),
    }
}

fn to_dest(c: &Color, dest: Mode) -> Color {
    if dest == Mode::P3 {
        to_p3(c)
    } else {
        to_rgb(c)
    }
}

fn in_range(c: &Color) -> bool {
    c.c.iter()
        .all(|v| v.is_none_or(|v| (0.0..=1.0).contains(&v)))
}

/// `inGamut('rgb')` and `inGamut('p3')`.
pub fn in_gamut(c: &Color, dest: Mode) -> bool {
    in_range(&to_dest(c, dest))
}

fn fixup(c: &Color) -> Color {
    let f = |v: Option<f64>| Some(js_max(0.0, js_min(z(v), 1.0)));
    Color {
        mode: c.mode,
        c: [f(c.c[0]), f(c.c[1]), f(c.c[2])],
        alpha: c.alpha,
    }
}

/// `clampGamut(dest)` for a color in `dest` itself or in oklch.
pub fn clamp_gamut(c: &Color, dest: Mode) -> Color {
    let converted = to_dest(c, dest);
    if in_gamut(&converted, dest) {
        return *c;
    }
    let clamped = fixup(&converted);
    if c.mode == clamped.mode {
        clamped
    } else {
        to_oklch(&clamped)
    }
}

fn delta_eok(std: &Color, smp: &Color) -> f64 {
    let sq = |d: f64| pow(if d.is_nan() { 0.0 } else { d }, 2.0);
    let dl = sq(z(std.c[0]) - z(smp.c[0]));
    let dc = sq(std.c[1].unwrap_or(f64::NAN) - smp.c[1].unwrap_or(f64::NAN));
    let dh = match (std.c[2], smp.c[2], std.c[1], smp.c[1]) {
        (Some(sh), Some(ph), Some(sc), Some(pc))
            if sc != 0.0 && !sc.is_nan() && pc != 0.0 && !pc.is_nan() =>
        {
            let d = sin((((normalize_hue(ph) - normalize_hue(sh) + 360.0) / 2.0) * PI) / 180.0);
            2.0 * (sc * pc).sqrt() * d
        }
        _ => 0.0,
    };
    (0.0 + dl + dc + sq(dh)).sqrt()
}

/// `toGamut(dest, 'oklch')` with CSS Color 4's defaults.
pub fn to_gamut(c: &Color, dest: Mode) -> Color {
    let mut candidate = to_oklch(c);
    let l = *candidate.c[0].get_or_insert(0.0);
    let ch = *candidate.c[1].get_or_insert(0.0);
    if l >= 1.0 {
        return Color {
            mode: dest,
            c: [Some(1.0); 3],
            alpha: c.alpha,
        };
    }
    if l <= 0.0 {
        return Color {
            mode: dest,
            c: [Some(0.0); 3],
            alpha: c.alpha,
        };
    }
    if in_gamut(&candidate, dest) {
        return to_dest(&candidate, dest);
    }
    let mut start = 0.0;
    let mut end = ch;
    let epsilon = (0.4 - 0.0) / 4000.0;
    let mut clipped = clamp_gamut(&candidate, dest);
    while end - start > epsilon {
        let mid = (start + end) * 0.5;
        candidate.c[1] = Some(mid);
        clipped = clamp_gamut(&candidate, dest);
        if in_gamut(&candidate, dest) || delta_eok(&candidate, &clipped) <= 0.02 {
            start = mid;
        } else {
            end = mid;
        }
    }
    let last = if in_gamut(&candidate, dest) {
        candidate
    } else {
        clipped
    };
    to_dest(&last, dest)
}

/// Whether every number the parsed color holds is finite.
pub fn all_finite(c: &Color) -> bool {
    c.c.iter()
        .chain(std::iter::once(&c.alpha))
        .all(|v| v.is_none_or(f64::is_finite))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cbrt_matches_known_values() {
        assert_eq!(cbrt(27.0), 3.0);
        assert_eq!(cbrt(-8.0), -2.0);
        assert_eq!(cbrt(0.0).to_bits(), 0.0f64.to_bits());
    }

    #[test]
    fn parses_css_colors() {
        let red = parse("RED").ok().flatten().map(|c| (c.mode, c.c, c.alpha));
        assert_eq!(
            red,
            Some((Mode::Rgb, [Some(1.0), Some(0.0), Some(0.0)], None))
        );
        assert!(matches!(parse("not a color"), Ok(None)));
        // Every `color(--x …)` profile culori registers parses now.
        assert!(parse("color(--xyb 0.1 0 0)").unwrap().is_some());
        assert!(parse("color(--okhsl 120 0.5 0.6)").unwrap().is_some());
        // culori 4.0.2 under Node: parse('color(--jzazbz 0.1 0 0)') as rgb.
        let jz = parse("color(--jzazbz 0.1 0 0)")
            .ok()
            .flatten()
            .map(|c| to_rgb(&c).c);
        assert!(
            jz.is_some_and(|c| c[0].is_some_and(|r| (r - 0.420_052_726_068_506_6).abs() < 1e-12))
        );
        let p3 = parse("color(display-p3 1 0 0)").ok().flatten();
        assert!(p3.is_some_and(|c| !in_gamut(&c, Mode::Rgb) && in_gamut(&c, Mode::P3)));
    }

    #[test]
    fn to_gamut_lands_inside() {
        let Ok(Some(p3)) = parse("color(display-p3 1 0 0)") else {
            panic!("display-p3 red parses");
        };
        let mapped = clamp_gamut(&to_gamut(&p3, Mode::Rgb), Mode::Rgb);
        assert!(in_gamut(&mapped, Mode::Rgb));
        assert_eq!(to_lrgb(&mapped).mode, Mode::Lrgb);
    }

    #[test]
    fn js_min_max_follow_js() {
        assert!(js_max(0.0, f64::NAN).is_nan());
        assert!(js_max(-0.0, 0.0).is_sign_positive());
        assert!(js_min(0.0, -0.0).is_sign_negative());
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    /// Every value culori 4.0.2 under Node gives for the twelve ported profiles
    /// (`color(--x …)`, `converter('rgb')`, `formatHex`).
    #[test]
    fn profiles_match_culori() {
        let cases = [
            (
                "color(--yiq 0.5 0.1 -0.2)",
                0.471430745,
                0.602583516,
                0.048938024,
            ),
            ("color(--hsv 120 0.5 0.8)", 0.4, 0.8, 0.4),
            ("color(--hsi 120 0.5 0.4)", 0.2, 0.8, 0.2),
            (
                "color(--cubehelix 120 0.5 0.6)",
                0.423645706907426,
                0.7117414041931867,
                0.4816236,
            ),
            (
                "color(--xyb 0.1 0.2 0.3)",
                0.9211804072933064,
                -0.5699783598551871,
                0.5312315163163025,
            ),
            (
                "color(--ictcp 0.4 0.1 -0.1)",
                -0.10179223684613825,
                0.4534342973589102,
                0.7121082260652004,
            ),
            (
                "color(--lab-d65 50 20 -30)",
                0.496339179386505,
                0.429263564723858,
                0.6668091272110849,
            ),
            (
                "color(--lch-d65 50 30 120)",
                0.42773645213847156,
                0.4902539133276805,
                0.2894800603230996,
            ),
            (
                "color(--luv 50 20 -30)",
                0.5680267259713481,
                0.411696851031036,
                0.6110164547252399,
            ),
            (
                "color(--lchuv 50 30 120)",
                0.3843671588190735,
                0.4983948506763934,
                0.3060390997876045,
            ),
            (
                "color(--din99o-lab 50 20 -30)",
                0.43601590586971284,
                0.3648417799785845,
                0.7667393397975085,
            ),
            (
                "color(--din99o-lch 50 30 120)",
                0.3645954048583593,
                0.45844192608914475,
                0.16311682846792533,
            ),
            (
                "color(--okhsl 120 0.5 0.6)",
                0.5403827247984921,
                0.5998730115750163,
                0.3544148923175873,
            ),
            (
                "color(--okhsv 120 0.5 0.6)",
                0.5058346516532283,
                0.5695025323387714,
                0.29472083748814404,
            ),
            (
                "color(--okhsl 300 0.9 0.3)",
                0.3475490991038333,
                0.08713183345481437,
                0.6009782530822354,
            ),
            (
                "color(--okhsv 30 0.95 0.85)",
                0.8433069387387535,
                0.15046041862884338,
                0.08902555076364183,
            ),
        ];
        for (input, r, g, b) in cases {
            let rgb = to_rgb(&parse(input).unwrap().unwrap());
            let got = [rgb.c[0].unwrap(), rgb.c[1].unwrap(), rgb.c[2].unwrap()];
            for (got, want) in got.iter().zip([r, g, b]) {
                assert!((got - want).abs() < 1e-12, "{input}: {got} != {want}");
            }
        }
    }
}
