//! culori's converters to `hsl`, `hwb`, `lab`, `lch` and `oklab`, from `src/hsl/convertRgbToHsl.js`,
//! `src/hsv/convertRgbToHsv.js`, `src/hwb/convertRgbToHwb.js`, `src/xyz50/convertRgbToXyz50.js`,
//! `src/lab/convertXyz50ToLab.js`, `src/lab/convertRgbToLab.js`, `src/lch/convertLabToLch.js` and
//! `src/oklab/convertLrgbToOklab.js`. Each `to_*` follows `converter.js`: a color already in the
//! target mode is returned as it is, a direct converter one of the modes registers is used when
//! there is one, and every other mode goes through `rgb`.

use super::{
    Color, Mode, cbrt, color, js_max, js_min, lab_to_lch, lch_to_lab, lin3, lrgb_to_oklab,
    rgb_to_oklab, to_rgb, z,
};
use ferrigura_jsmath::node::pow;

/// The `r`, `g`, `b` channels with `undefined` read as 0.
fn channels(c: &Color) -> [f64; 3] {
    [z(c.c[0]), z(c.c[1]), z(c.c[2])]
}

/// The hue `convertRgbToHsl` and `convertRgbToHsv` share: `undefined` when `M - m` is 0.
fn rgb_hue([r, g, b]: [f64; 3], max: f64, min: f64) -> Option<f64> {
    let d = max - min;
    if d == 0.0 {
        return None;
    }
    let sector = if max == r {
        (g - b) / d + f64::from(u8::from(g < b)) * 6.0
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some(sector * 60.0)
}

fn max_min([r, g, b]: [f64; 3]) -> (f64, f64) {
    (js_max(js_max(r, g), b), js_min(js_min(r, g), b))
}

/// `convertRgbToHsl`.
fn rgb_to_hsl(c: &Color) -> Color {
    let rgb = channels(c);
    let (max, min) = max_min(rgb);
    let s = if max == min {
        0.0
    } else {
        (max - min) / (1.0 - (max + min - 1.0).abs())
    };
    Color {
        mode: Mode::Hsl,
        c: [rgb_hue(rgb, max, min), Some(s), Some(0.5 * (max + min))],
        alpha: c.alpha,
    }
}

/// `convertRgbToHwb`, through `convertRgbToHsv`.
fn rgb_to_hwb(c: &Color) -> Color {
    let rgb = channels(c);
    let (max, min) = max_min(rgb);
    let s = if max == 0.0 { 0.0 } else { 1.0 - min / max };
    Color {
        mode: Mode::Hwb,
        c: [
            rgb_hue(rgb, max, min),
            Some((1.0 - s) * max),
            Some(1.0 - max),
        ],
        alpha: c.alpha,
    }
}

/// `convertRgbToXyz50`.
pub fn rgb_to_xyz50(c: &Color) -> Color {
    let [r, g, b] = lin3(c);
    color(
        Mode::Xyz50,
        0.436_065_742_824_811 * r + 0.385_151_468_833_791_2 * g + 0.143_078_454_422_641_97 * b,
        0.222_493_191_756_237_02 * r + 0.716_887_053_823_882_3 * g + 0.060_619_790_536_165_37 * b,
        0.013_923_904_500_943_465 * r + 0.097_081_285_665_746_34 * g + 0.714_099_358_400_515_5 * b,
        c.alpha,
    )
}

/// `convertXyz50ToLab`.
fn xyz50_to_lab(c: &Color) -> Color {
    let k = pow(29.0, 3.0) / pow(3.0, 3.0);
    let e = pow(6.0, 3.0) / pow(29.0, 3.0);
    let f = |v: f64| {
        if v > e {
            cbrt(v)
        } else {
            (k * v + 16.0) / 116.0
        }
    };
    let [x, y, zz] = channels(c);
    let f0 = f(x / (0.3457 / 0.3585));
    let f1 = f(y / 1.0);
    let f2 = f(zz / ((1.0 - 0.3457 - 0.3585) / 0.3585));
    color(
        Mode::Lab,
        116.0 * f1 - 16.0,
        500.0 * (f0 - f1),
        200.0 * (f1 - f2),
        c.alpha,
    )
}

/// `convertRgbToLab`: no chroma for achromatic colors.
fn rgb_to_lab(c: &Color) -> Color {
    let mut out = xyz50_to_lab(&rgb_to_xyz50(c));
    if c.c[0] == c.c[2] && c.c[2] == c.c[1] {
        out.c[1] = Some(0.0);
        out.c[2] = Some(0.0);
    }
    out
}

/// `converter('hsl')`.
pub fn to_hsl(c: &Color) -> Color {
    match c.mode {
        Mode::Hsl => *c,
        _ => rgb_to_hsl(&to_rgb(c)),
    }
}

/// `converter('hwb')`.
pub fn to_hwb(c: &Color) -> Color {
    match c.mode {
        Mode::Hwb => *c,
        _ => rgb_to_hwb(&to_rgb(c)),
    }
}

/// `converter('lab')`: direct from `xyz50` and `lch`.
pub fn to_lab(c: &Color) -> Color {
    match c.mode {
        Mode::Lab => *c,
        Mode::Xyz50 => xyz50_to_lab(c),
        Mode::Lch => lch_to_lab(c, Mode::Lab),
        _ => rgb_to_lab(&to_rgb(c)),
    }
}

/// `converter('lch')`: direct from `lab`.
pub fn to_lch(c: &Color) -> Color {
    match c.mode {
        Mode::Lch => *c,
        Mode::Lab => lab_to_lch(c, Mode::Lch),
        _ => lab_to_lch(&rgb_to_lab(&to_rgb(c)), Mode::Lch),
    }
}

/// `converter('oklab')`: direct from `lrgb` and `oklch`.
pub fn to_oklab(c: &Color) -> Color {
    match c.mode {
        Mode::Oklab => *c,
        Mode::Lrgb => lrgb_to_oklab(c),
        Mode::Oklch => lch_to_lab(c, Mode::Oklab),
        _ => rgb_to_oklab(&to_rgb(c)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(r: f64, g: f64, b: f64) -> Color {
        color(Mode::Rgb, r, g, b, None)
    }

    fn values(c: &Color) -> [Option<f64>; 3] {
        c.c
    }

    // Expected values are what culori 4.0.2 returns under Node 26 for the same colors.

    #[test]
    fn converts_to_hsl_and_hwb() {
        let c = rgb(1.0, 0.36, 0.18);
        assert_eq!(
            values(&to_hsl(&c)),
            [Some(13.17073170731707), Some(1.0), Some(0.59)]
        );
        assert_eq!(
            values(&to_hwb(&c)),
            [
                Some(13.17073170731707),
                Some(0.17999999999999994),
                Some(0.0)
            ]
        );
        assert_eq!(
            values(&to_hsl(&rgb(0.5, 0.5, 0.5))),
            [None, Some(0.0), Some(0.5)]
        );
    }

    #[test]
    fn converts_to_lab_lch_and_oklab() {
        let c = rgb(1.0, 0.36, 0.18);
        assert_eq!(
            values(&to_lab(&c)),
            [
                Some(61.69900757217775),
                Some(61.62362245562591),
                Some(58.856282146051775)
            ]
        );
        assert_eq!(
            values(&to_lch(&c)),
            [
                Some(61.69900757217775),
                Some(85.21462780889895),
                Some(43.684186833848194)
            ]
        );
        assert_eq!(
            values(&to_oklab(&c)),
            [
                Some(0.6853221691339544),
                Some(0.16753943993419548),
                Some(0.12137650820710294)
            ]
        );
        let p3 = color(Mode::P3, 0.2, 0.4, 0.6, None);
        assert_eq!(
            values(&to_lab(&p3)),
            [
                Some(41.40103861625906),
                Some(-7.970535156679587),
                Some(-36.315819413209404)
            ]
        );
        assert_eq!(
            values(&to_lab(&rgb(0.5, 0.5, 0.5)))[1..],
            [Some(0.0), Some(0.0)]
        );
    }
}
