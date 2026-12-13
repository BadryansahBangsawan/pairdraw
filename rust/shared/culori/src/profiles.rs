//! culori's converters for the `color(--x …)` profiles whose serializers are not CSS colors:
//! `--yiq`, `--hsv`, `--hsi`, `--cubehelix`, `--xyb`, `--ictcp`, `--lab-d65`, `--lch-d65`,
//! `--luv`, `--lchuv`, `--din99o-lab` and `--din99o-lch` (`src/<mode>/convert*To*.js`). Each
//! converter reads a missing channel as 0 and a missing hue as 0, as culori's do.

use super::{Color, Mode, cbrt, color, from_linear, js_exp, lch_to_lab, normalize_hue, z};
use ferrigura_jsmath::node::{cos, pow, sin};
use std::f64::consts::PI;

const D50_X: f64 = 0.3457 / 0.3585;
const D65_X: f64 = 0.3127 / 0.329;
const D65_Z: f64 = (1.0 - 0.3127 - 0.329) / 0.329;

fn k_e() -> (f64, f64) {
    let k = (29f64 * 29.0 * 29.0) / 27.0;
    let e = 216.0 / (29f64 * 29.0 * 29.0);
    (k, e)
}

fn degrees_to_radians(degrees: f64) -> f64 {
    degrees * (PI / 180.0)
}

/// `convertYiqToRgb`.
pub(crate) fn yiq_to_rgb(c: &Color) -> Color {
    let [y, i, q] = [z(c.c[0]), z(c.c[1]), z(c.c[2])];
    color(
        Mode::Rgb,
        y + 0.95608445 * i + 0.6208885 * q,
        y - 0.27137664 * i - 0.6486059 * q,
        y - 1.10561724 * i + 1.70250126 * q,
        c.alpha,
    )
}

/// `convertHsvToRgb`.
pub(crate) fn hsv_to_rgb(c: &Color) -> Color {
    let h = normalize_hue(z(c.c[0]));
    let s = z(c.c[1]);
    let v = z(c.c[2]);
    let f = (((h / 60.0) % 2.0) - 1.0).abs();
    let (r, g, b) = match (h / 60.0).floor() as i64 {
        0 => (v, v * (1.0 - s * f), v * (1.0 - s)),
        1 => (v * (1.0 - s * f), v, v * (1.0 - s)),
        2 => (v * (1.0 - s), v, v * (1.0 - s * f)),
        3 => (v * (1.0 - s), v * (1.0 - s * f), v),
        4 => (v * (1.0 - s * f), v * (1.0 - s), v),
        5 => (v, v * (1.0 - s), v * (1.0 - s * f)),
        _ => (v * (1.0 - s), v * (1.0 - s), v * (1.0 - s)),
    };
    color(Mode::Rgb, r, g, b, c.alpha)
}

/// `convertHsiToRgb`.
pub(crate) fn hsi_to_rgb(c: &Color) -> Color {
    let h = normalize_hue(z(c.c[0]));
    let s = z(c.c[1]);
    let i = z(c.c[2]);
    let f = (((h / 60.0) % 2.0) - 1.0).abs();
    let big = 3.0 / (2.0 - f) - 1.0;
    let small = (3.0 * (1.0 - f)) / (2.0 - f) - 1.0;
    let (r, g, b) = match (h / 60.0).floor() as i64 {
        0 => (i * (1.0 + s * big), i * (1.0 + s * small), i * (1.0 - s)),
        1 => (i * (1.0 + s * small), i * (1.0 + s * big), i * (1.0 - s)),
        2 => (i * (1.0 - s), i * (1.0 + s * big), i * (1.0 + s * small)),
        3 => (i * (1.0 - s), i * (1.0 + s * small), i * (1.0 + s * big)),
        4 => (i * (1.0 + s * small), i * (1.0 - s), i * (1.0 + s * big)),
        5 => (i * (1.0 + s * big), i * (1.0 - s), i * (1.0 + s * small)),
        _ => (i * (1.0 - s), i * (1.0 - s), i * (1.0 - s)),
    };
    color(Mode::Rgb, r, g, b, c.alpha)
}

/// `convertCubehelixToRgb`.
pub(crate) fn cubehelix_to_rgb(c: &Color) -> Color {
    const M: [f64; 6] = [-0.14861, 1.78277, -0.29227, -0.90649, 1.97294, 0.0];
    let h = degrees_to_radians(z(c.c[0]) + 120.0);
    let l = z(c.c[2]);
    let amp = z(c.c[1]) * l * (1.0 - l);
    let cosh = cos(h);
    let sinh = sin(h);
    color(
        Mode::Rgb,
        l + amp * (M[0] * cosh + M[1] * sinh),
        l + amp * (M[2] * cosh + M[3] * sinh),
        l + amp * (M[4] * cosh + M[5] * sinh),
        c.alpha,
    )
}

/// `convertXybToRgb` (`src/xyb/`).
pub(crate) fn xyb_to_rgb(c: &Color) -> Color {
    const BIAS: f64 = 0.003_793_073_255_275_449_3;
    let bias_cbrt = cbrt(BIAS);
    let [x, y, b] = [z(c.c[0]), z(c.c[1]), z(c.c[2])];
    let transfer = |v: f64| pow(v + bias_cbrt, 3.0) - BIAS;
    let l = transfer(x + y);
    let m = transfer(y - x);
    let s = transfer(b + y);
    from_linear(
        Mode::Rgb,
        11.031566904639861 * l - 9.866943908131562 * m - 0.16462299650829934 * s,
        -3.2541473810744237 * l + 4.418770377582723 * m - 0.16462299650829934 * s,
        -3.6588512867136815 * l + 2.7129230459360922 * m + 1.9459282407775895 * s,
        c.alpha,
    )
}

/// `transferPqDecode` (`src/hdr/transfer.js`).
fn pq_decode(v: f64) -> f64 {
    if v < 0.0 {
        return 0.0;
    }
    let c = pow(v, 1.0 / 78.84375);
    let base = ((c - 0.8359375) / (18.8515625 - 18.6875 * c)).max(0.0);
    1e4 * pow(base, 1.0 / 0.1593017578125)
}

/// `convertItpToXyz65`.
pub(crate) fn itp_to_xyz65(c: &Color) -> Color {
    const YW: f64 = 203.0;
    let [i, t, p] = [z(c.c[0]), z(c.c[1]), z(c.c[2])];
    let l = pq_decode(i + 0.008609037037932761 * t + 0.11102962500302593 * p);
    let m = pq_decode(i - 0.00860903703793275 * t - 0.11102962500302599 * p);
    let s = pq_decode(i + 0.5600313357106791 * t - 0.32062717498731885 * p);
    let rel = |v: f64| (v / YW).max(0.0);
    color(
        Mode::Xyz65,
        rel(2.070_152_218_389_422 * l - 1.3263473389671556 * m + 0.2066510476294051 * s),
        rel(0.3647385209748074 * l + 0.680566024947227 * m - 0.0453045459220346 * s),
        rel(-0.049747207535812 * l - 0.0492609666966138 * m + 1.1880659249923042 * s),
        c.alpha,
    )
}

/// `convertLab65ToXyz65`.
pub(crate) fn lab65_to_xyz65(c: &Color) -> Color {
    let (k, e) = k_e();
    let fn_ = |v: f64| {
        if pow(v, 3.0) > e {
            pow(v, 3.0)
        } else {
            (116.0 * v - 16.0) / k
        }
    };
    let [l, a, b] = [z(c.c[0]), z(c.c[1]), z(c.c[2])];
    let fy = (l + 16.0) / 116.0;
    let fx = a / 500.0 + fy;
    let fz = fy - b / 200.0;
    color(
        Mode::Xyz65,
        fn_(fx) * D65_X,
        fn_(fy),
        fn_(fz) * D65_Z,
        c.alpha,
    )
}

/// `convertDlchToLab65`.
pub(crate) fn dlch_to_lab65(c: &Color) -> Color {
    const KE: f64 = 1.0;
    const KCH: f64 = 1.0;
    let theta = (26.0 / 180.0) * PI;
    let (cos_t, sin_t) = (cos(theta), sin(theta));
    let factor = 100.0 / ferrigura_jsmath::node::log(139f64 / 100.0);
    let [l, ch, h] = [z(c.c[0]), z(c.c[1]), z(c.c[2])];
    let l65 = ((js_exp((l * KE) / factor)) - 1.0) / 0.0039;
    let g = (js_exp(0.0435 * ch * KCH * KE) - 1.0) / 0.075;
    let e = g * cos((h / 180.0) * PI - theta);
    let f = g * sin((h / 180.0) * PI - theta);
    color(
        Mode::Lab65,
        l65,
        e * cos_t - (f / 0.83) * sin_t,
        e * sin_t + (f / 0.83) * cos_t,
        c.alpha,
    )
}

/// `convertLuvToXyz50`.
pub(crate) fn luv_to_xyz50(c: &Color) -> Color {
    let (k, _) = k_e();
    let (un, vn) = {
        let (u, v) = u_v(D50_X, 1.0, (1.0 - 0.3457 - 0.3585) / 0.3585);
        (u, v)
    };
    let l = z(c.c[0]);
    if l == 0.0 {
        return color(Mode::Xyz50, 0.0, 0.0, 0.0, c.alpha);
    }
    let (u, v) = (z(c.c[1]), z(c.c[2]));
    let up = u / (13.0 * l) + un;
    let vp = v / (13.0 * l) + vn;
    let y = if l <= 8.0 {
        l / k
    } else {
        pow((l + 16.0) / 116.0, 3.0)
    };
    let x = (y * (9.0 * up)) / (4.0 * vp);
    let zz = (y * (12.0 - 3.0 * up - 20.0 * vp)) / (4.0 * vp);
    color(Mode::Xyz50, x, y, zz, c.alpha)
}

/// `u_fn` and `v_fn` (`src/luv/convertXyz50ToLuv.js`).
fn u_v(x: f64, y: f64, zz: f64) -> (f64, f64) {
    let den = x + 15.0 * y + 3.0 * zz;
    ((4.0 * x) / den, (9.0 * y) / den)
}

/// The LCh profiles convert to their Lab-like base first (`convertLchToLab`).
pub(crate) fn lchuv_to_luv(c: &Color) -> Color {
    lch_to_lab(c, Mode::Luv)
}

/// `lch65` (`convertLchToLab` with the `lab65` modes).
pub(crate) fn lch65_to_lab65(c: &Color) -> Color {
    lch_to_lab(c, Mode::Lab65)
}

/// `dlab` (`convertDlchToLab65` after `convertLabToLch`).
pub(crate) fn dlab_to_lab65(c: &Color) -> Color {
    dlch_to_lab65(&super::lab_to_lch(c, Mode::Dlch))
}
