//! `--okhsl` and `--okhsv`: Björn Ottosson's palette helpers as culori carries them
//! (`src/okhsl/helpers.js`, `convertOkhslToOklab.js`, `src/okhsv/convertOkhsvToOklab.js`).

use super::{Color, Mode, cbrt, color, oklab_to_lrgb_channels, z};
use ferrigura_jsmath::node::{cos, sin};
use std::f64::consts::PI;

const WL: f64 = 4.076_741_662_1;
const WM: f64 = -3.307_711_591_3;
const WS: f64 = 0.230_969_929_2;
const GL: f64 = -1.268_438_004_6;
const GM: f64 = 2.609_757_401_1;
const GS: f64 = -0.341_319_396_5;
const BL: f64 = -0.004_196_086_3;
const BM: f64 = -0.703_418_614_7;
const BS: f64 = 1.707_614_701;

/// `toe_inv`.
fn toe_inv(x: f64) -> f64 {
    let k1 = 0.206;
    let k2 = 0.03;
    let k3 = (1.0 + k1) / (1.0 + k2);
    (x * x + k1 * x) / (k3 * (x + k2))
}

/// `compute_max_saturation`.
fn compute_max_saturation(a: f64, b: f64) -> f64 {
    let (k0, k1, k2, k3, k4, wl, wm, ws) = if -1.881_703_28 * a - 0.809_364_93 * b > 1.0 {
        (
            1.190_862_77,
            1.765_767_28,
            0.596_626_41,
            0.755_151_97,
            0.567_712_45,
            WL,
            WM,
            WS,
        )
    } else if 1.814_441_04 * a - 1.194_452_76 * b > 1.0 {
        (
            0.739_565_15,
            -0.459_544_04,
            0.082_854_27,
            0.125_410_7,
            0.145_032_04,
            GL,
            GM,
            GS,
        )
    } else {
        (
            1.357_336_52,
            -0.009_157_99,
            -1.151_302_1,
            -0.505_596_06,
            0.006_921_67,
            BL,
            BM,
            BS,
        )
    };
    let s0 = k0 + k1 * a + k2 * b + k3 * a * a + k4 * a * b;
    // The hue's rows of the Oklab matrix, as the helper derives them from `a` and `b`.
    let kl = 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let km = -0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let ks = -0.089_484_177_5 * a - 1.291_485_548 * b;
    let l_ = 1.0 + s0 * kl;
    let m_ = 1.0 + s0 * km;
    let s_ = 1.0 + s0 * ks;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;
    let (l_ds, m_ds, s_ds) = (3.0 * kl * l_ * l_, 3.0 * km * m_ * m_, 3.0 * ks * s_ * s_);
    let (l_ds2, m_ds2, s_ds2) = (6.0 * kl * kl * l_, 6.0 * km * km * m_, 6.0 * ks * ks * s_);
    let f = wl * l + wm * m + ws * s3;
    let f1 = wl * l_ds + wm * m_ds + ws * s_ds;
    let f2 = wl * l_ds2 + wm * m_ds2 + ws * s_ds2;
    s0 - (f * f1) / (f1 * f1 - 0.5 * f * f2)
}

/// `find_cusp`.
fn find_cusp(a: f64, b: f64) -> (f64, f64) {
    let s_cusp = compute_max_saturation(a, b);
    let rgb = oklab_to_lrgb_channels(1.0, s_cusp * a, s_cusp * b);
    let l_cusp = cbrt(1.0 / js_max3(rgb[0], rgb[1], rgb[2]));
    (l_cusp, l_cusp * s_cusp)
}

fn js_max3(a: f64, b: f64, c: f64) -> f64 {
    a.max(b).max(c)
}

/// `find_gamut_intersection`.
fn find_gamut_intersection(
    a: f64,
    b: f64,
    l1: f64,
    c1: f64,
    l0: f64,
    cusp: Option<(f64, f64)>,
) -> f64 {
    let cusp = cusp.unwrap_or_else(|| find_cusp(a, b));
    let mut t;
    if (l1 - l0) * cusp.1 - (cusp.0 - l0) * c1 <= 0.0 {
        t = (cusp.1 * l0) / (c1 * cusp.0 + cusp.1 * (l0 - l1));
    } else {
        t = (cusp.1 * (l0 - 1.0)) / (c1 * (cusp.0 - 1.0) + cusp.1 * (l0 - l1));
        let dl = l1 - l0;
        let dc = c1;
        let kl = 0.396_337_777_4 * a + 0.215_803_757_3 * b;
        let km = -0.105_561_345_8 * a - 0.063_854_172_8 * b;
        let ks = -0.089_484_177_5 * a - 1.291_485_548 * b;
        let l_dt = dl + dc * kl;
        let m_dt = dl + dc * km;
        let s_dt = dl + dc * ks;
        let l = l0 * (1.0 - t) + t * l1;
        let c = t * c1;
        let l_ = l + c * kl;
        let m_ = l + c * km;
        let s_ = l + c * ks;
        let ll = l_ * l_ * l_;
        let m = m_ * m_ * m_;
        let ss = s_ * s_ * s_;
        let ldt = 3.0 * l_dt * l_ * l_;
        let mdt = 3.0 * m_dt * m_ * m_;
        let sdt = 3.0 * s_dt * s_ * s_;
        let ldt2 = 6.0 * l_dt * l_dt * l_;
        let mdt2 = 6.0 * m_dt * m_dt * m_;
        let sdt2 = 6.0 * s_dt * s_dt * s_;
        let r = WL * ll + WM * m + WS * ss - 1.0;
        let r1 = WL * ldt + WM * mdt + WS * sdt;
        let r2 = WL * ldt2 + WM * mdt2 + WS * sdt2;
        let u_r = r1 / (r1 * r1 - 0.5 * r * r2);
        let mut t_r = -r * u_r;
        let g = GL * ll + GM * m + GS * ss - 1.0;
        let g1 = GL * ldt + GM * mdt + GS * sdt;
        let g2 = GL * ldt2 + GM * mdt2 + GS * sdt2;
        let u_g = g1 / (g1 * g1 - 0.5 * g * g2);
        let mut t_g = -g * u_g;
        let bb = BL * ll + BM * m + BS * ss - 1.0;
        let b1 = BL * ldt + BM * mdt + BS * sdt;
        let b2 = BL * ldt2 + BM * mdt2 + BS * sdt2;
        let u_b = b1 / (b1 * b1 - 0.5 * bb * b2);
        let mut t_b = -bb * u_b;
        t_r = if u_r >= 0.0 { t_r } else { 1e6 };
        t_g = if u_g >= 0.0 { t_g } else { 1e6 };
        t_b = if u_b >= 0.0 { t_b } else { 1e6 };
        t += t_r.min(t_g).min(t_b);
    }
    t
}

/// `get_ST_max`.
fn get_st_max(a: f64, b: f64, cusp: Option<(f64, f64)>) -> (f64, f64) {
    let (l, c) = cusp.unwrap_or_else(|| find_cusp(a, b));
    (c / l, c / (1.0 - l))
}

/// `get_Cs`.
fn get_cs(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let cusp = find_cusp(a, b);
    let c_max = find_gamut_intersection(a, b, l, 1.0, l, Some(cusp));
    let st_max = get_st_max(a, b, Some(cusp));
    let s_mid = 0.115_169_93
        + 1.0
            / (7.447_789_7
                + 4.159_012_4 * b
                + a * (-2.195_573_47
                    + 1.751_984_01 * b
                    + a * (-2.137_049_48 - 10.023_010_43 * b
                        + a * (-4.248_945_61 + 5.387_708_19 * b + 4.698_910_13 * a))));
    let t_mid = 0.112_396_42
        + 1.0
            / (1.613_203_2 - 0.681_243_79 * b
                + a * (0.403_706_12
                    + 0.901_481_23 * b
                    + a * (-0.270_879_43
                        + 0.612_239_9 * b
                        + a * (0.002_992_15 - 0.453_995_68 * b - 0.146_618_72 * a))));
    let k = c_max / (l * st_max.0).min((1.0 - l) * st_max.1);
    let c_a = l * s_mid;
    let c_b = (1.0 - l) * t_mid;
    let c_mid = 0.9
        * k
        * (1.0 / (1.0 / (c_a * c_a * c_a * c_a) + 1.0 / (c_b * c_b * c_b * c_b)))
            .sqrt()
            .sqrt();
    let c_a0 = l * 0.4;
    let c_b0 = (1.0 - l) * 0.8;
    let c_0 = (1.0 / (1.0 / (c_a0 * c_a0) + 1.0 / (c_b0 * c_b0))).sqrt();
    (c_0, c_mid, c_max)
}

/// `convertOkhslToOklab`.
pub(crate) fn okhsl_to_oklab(c: &Color) -> Color {
    let h = z(c.c[0]);
    let s = z(c.c[1]);
    let l = z(c.c[2]);
    let l_ok = toe_inv(l);
    if s == 0.0 || l == 1.0 {
        return color(Mode::Oklab, l_ok, 0.0, 0.0, c.alpha);
    }
    let a_ = cos((h / 180.0) * PI);
    let b_ = sin((h / 180.0) * PI);
    let (c_0, c_mid, c_max) = get_cs(l_ok, a_, b_);
    let (t, k0, k1, k2);
    if s < 0.8 {
        t = 1.25 * s;
        k0 = 0.0;
        k1 = 0.8 * c_0;
        k2 = 1.0 - k1 / c_mid;
    } else {
        t = 5.0 * (s - 0.8);
        k0 = c_mid;
        k1 = (0.2 * c_mid * c_mid * 1.25 * 1.25) / c_0;
        k2 = 1.0 - k1 / (c_max - c_mid);
    }
    let ch = k0 + (t * k1) / (1.0 - k2 * t);
    color(Mode::Oklab, l_ok, ch * a_, ch * b_, c.alpha)
}

/// `convertOkhsvToOklab`.
pub(crate) fn okhsv_to_oklab(c: &Color) -> Color {
    let h = z(c.c[0]);
    let s = z(c.c[1]);
    let v = z(c.c[2]);
    let a_ = cos((h / 180.0) * PI);
    let b_ = sin((h / 180.0) * PI);
    let (s_max, t) = get_st_max(a_, b_, None);
    let s_0 = 0.5;
    let k = 1.0 - s_0 / s_max;
    let l_v = 1.0 - (s * s_0) / (s_0 + t - t * k * s);
    let c_v = (s * t * s_0) / (s_0 + t - t * k * s);
    let l_vt = toe_inv(l_v);
    let c_vt = (c_v * l_vt) / l_v;
    let rgb_scale = oklab_to_lrgb_channels(l_vt, a_ * c_vt, b_ * c_vt);
    let scale_l = cbrt(1.0 / js_max3(rgb_scale[0], rgb_scale[1], rgb_scale[2]).max(0.0));
    let l_new = toe_inv(v * l_v);
    let ch = (c_v * l_new) / l_v;
    color(
        Mode::Oklab,
        l_new * scale_l,
        ch * a_ * scale_l,
        ch * b_ * scale_l,
        c.alpha,
    )
}
