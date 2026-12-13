//! culori's `formatter.js` (`formatHex`, `formatHex8`, `formatRgb`, `formatCss`), `wcag.js` and
//! `differenceEuclidean('rgb')` from `difference.js`.

use super::{Color, Mode, js_max, js_min, to_lrgb, to_rgb};
use ferrigura_jsmath::node::pow;

/// `Math.round`: halves round up, toward positive infinity.
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 && x.is_sign_negative() {
        -0.0
    } else {
        rounded
    }
}

/// JavaScript's `String(n)`.
pub fn number_to_string(n: f64) -> String {
    ryu_js::Buffer::new().format(n).to_owned()
}

/// `Math.max(0, Math.min(1, value || 0))`.
fn clamp(value: Option<f64>) -> f64 {
    let v = value.filter(|v| *v != 0.0 && !v.is_nan()).unwrap_or(0.0);
    js_max(0.0, js_min(1.0, v))
}

/// `Math.round(clamp(value) * 255)`, an integer from 0 to 255.
fn fixup(value: Option<f64>) -> u32 {
    // Within 0..=255 after the clamp, so the cast is exact.
    js_round(clamp(value) * 255.0) as u32
}

/// `round(2)`.
pub fn two_decimals(value: f64) -> f64 {
    let precision = pow(10.0, 2.0);
    js_round(value * precision) / precision
}

/// The 0 to 255 channels `serializeHex` and `serializeRgb` print for an `rgb` color.
pub fn rgb_bytes(color: &Color) -> [u32; 3] {
    color.c.map(fixup)
}

fn hex(color: &Color) -> String {
    let [r, g, b] = rgb_bytes(color);
    let n = (1 << 24) | (r << 16) | (g << 8) | b;
    format!("#{}", &format!("{n:x}")[1..])
}

/// `formatHex`.
pub fn format_hex(color: &Color) -> String {
    hex(&to_rgb(color))
}

/// `formatHex8`.
pub fn format_hex8(color: &Color) -> String {
    let rgb = to_rgb(color);
    let a = fixup(Some(rgb.alpha.unwrap_or(1.0)));
    format!("{}{}", hex(&rgb), &format!("{:x}", (1 << 8) | a)[1..])
}

/// `formatRgb`.
pub fn format_rgb(color: &Color) -> String {
    let rgb = to_rgb(color);
    let [r, g, b] = rgb_bytes(&rgb);
    match rgb.alpha {
        None | Some(1.0) => format!("rgb({r}, {g}, {b})"),
        Some(a) => format!(
            "rgba({r}, {g}, {b}, {})",
            number_to_string(two_decimals(clamp(Some(a))))
        ),
    }
}

/// `formatCss` for the modes culori serializes as `color(<profile> …)`; every TS caller passes
/// `mode: 'p3'`, so the other modes (whose serializers are not ported) never reach this.
pub fn format_css(color: &Color) -> Option<String> {
    let profile = match color.mode {
        Mode::Rgb => "srgb",
        Mode::Lrgb => "srgb-linear",
        Mode::P3 => "display-p3",
        Mode::A98 => "a98-rgb",
        Mode::Prophoto => "prophoto-rgb",
        Mode::Rec2020 => "rec2020",
        Mode::Xyz50 => "xyz-d50",
        Mode::Xyz65 => "xyz-d65",
        Mode::Yiq => "--yiq",
        Mode::Hsv => "--hsv",
        Mode::Hsi => "--hsi",
        Mode::Cubehelix => "--cubehelix",
        Mode::Xyb => "--xyb",
        Mode::Itp => "--ictcp",
        Mode::Lab65 => "--lab-d65",
        Mode::Lch65 => "--lch-d65",
        Mode::Luv => "--luv",
        Mode::Lchuv => "--lchuv",
        Mode::Dlab => "--din99o-lab",
        Mode::Dlch => "--din99o-lch",
        _ => return None,
    };
    let channels = color
        .c
        .map(|v| v.map_or_else(|| "none".to_owned(), number_to_string))
        .join(" ");
    let alpha = match color.alpha {
        Some(a) if a < 1.0 => format!(" / {}", number_to_string(a)),
        _ => String::new(),
    };
    Some(format!("color({profile} {channels}{alpha})"))
}

/// `luminance` from `wcag.js`.
pub fn luminance(color: &Color) -> f64 {
    let c = to_lrgb(color);
    let ch = |i: usize| c.c[i].unwrap_or(f64::NAN);
    0.2126 * ch(0) + 0.7152 * ch(1) + 0.0722 * ch(2)
}

/// `wcagContrast`.
pub fn wcag_contrast(a: &Color, b: &Color) -> f64 {
    let l1 = luminance(a);
    let l2 = luminance(b);
    (js_max(l1, l2) + 0.05) / (js_min(l1, l2) + 0.05)
}

/// `differenceEuclidean('rgb')` with its default weights `[1, 1, 1, 0]`.
pub fn difference_euclidean_rgb(std: &Color, smp: &Color) -> f64 {
    let (s, p) = (to_rgb(std), to_rgb(smp));
    let get = |c: &Color, i: usize| if i < 3 { c.c[i] } else { c.alpha }.unwrap_or(f64::NAN);
    let sum = [1.0, 1.0, 1.0, 0.0]
        .iter()
        .enumerate()
        .fold(0.0, |sum, (i, weight)| {
            let delta = get(&s, i) - get(&p, i);
            sum + weight * pow(if delta.is_nan() { 0.0 } else { delta }, 2.0)
        });
    sum.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(r: f64, g: f64, b: f64, alpha: Option<f64>) -> Color {
        Color {
            mode: Mode::Rgb,
            c: [Some(r), Some(g), Some(b)],
            alpha,
        }
    }

    #[test]
    fn formats_like_culori() {
        assert_eq!(format_hex(&rgb(1.0, 0.5, 0.0, None)), "#ff8000");
        assert_eq!(format_hex8(&rgb(0.0, 0.0, 1.0, Some(0.5))), "#0000ff80");
        assert_eq!(format_rgb(&rgb(1.0, 0.0, 0.0, Some(1.0))), "rgb(255, 0, 0)");
        assert_eq!(
            format_rgb(&rgb(1.0, 0.0, 0.0, Some(0.333))),
            "rgba(255, 0, 0, 0.33)"
        );
        let p3 = Color {
            mode: Mode::P3,
            c: [Some(1.0), None, Some(0.25)],
            alpha: Some(0.5),
        };
        assert_eq!(
            format_css(&p3).as_deref(),
            Some("color(display-p3 1 none 0.25 / 0.5)")
        );
    }

    #[test]
    fn contrast_and_difference() {
        let black = rgb(0.0, 0.0, 0.0, None);
        let white = rgb(1.0, 1.0, 1.0, None);
        assert_eq!(wcag_contrast(&black, &white), 21.0);
        assert_eq!(
            difference_euclidean_rgb(&black, &rgb(3.0, 4.0, 0.0, None)),
            5.0
        );
    }

    #[test]
    fn rounds_like_math_round() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(0.499_999_999_999_999_94), 0.0);
    }
}
