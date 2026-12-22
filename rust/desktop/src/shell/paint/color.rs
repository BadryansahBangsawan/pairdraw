//! The colour model of the pickers: `controls/color-model/model.ts` over reka's colour
//! conversions (`reka-ui/src/shared/color/convert.ts`), and the OkHCL values of
//! `controls/okhcl/helpers.ts`.

use scene_graph::scene::color::OkHcl;
use scene_graph::types::Color;

pub(super) const BLACK: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};
const CHROMA_MAX: f64 = 0.4;
const HUE_PREVIEW_MIN_CHROMA: f64 = 0.15;
const HUE_PREVIEW_LIGHTNESS: f64 = 0.7;

/// `{ h, s, x, alpha }` in reka's units: degrees and percents. `x` is lightness or brightness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hsx {
    pub h: f64,
    pub s: f64,
    pub x: f64,
    pub alpha: f64,
}

pub(super) fn clamp_unit(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

pub(super) fn clamp_percent(value: f64) -> f64 {
    value.clamp(0.0, 100.0)
}

pub(super) fn normalize_hue(value: f64) -> f64 {
    let hue = value % 360.0;
    if hue < 0.0 { hue + 360.0 } else { hue }
}

/// The scene colour as reka reads it: through 0..255 and back, as `sceneToRekaColor` and the
/// conversions do.
fn channels(color: &Color) -> (f64, f64, f64) {
    (
        color.r * 255.0 / 255.0,
        color.g * 255.0 / 255.0,
        color.b * 255.0 / 255.0,
    )
}

fn hue_of(r: f64, g: f64, b: f64, max: f64, min: f64) -> f64 {
    if max == min {
        return 0.0;
    }
    let d = max - min;
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h / 6.0
}

/// `convertToHsl`.
pub(super) fn to_hsl(color: &Color) -> Hsx {
    let (r, g, b) = channels(color);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let s = if max == min {
        0.0
    } else if l > 0.5 {
        (max - min) / (2.0 - max - min)
    } else {
        (max - min) / (max + min)
    };
    Hsx {
        h: hue_of(r, g, b, max, min) * 360.0,
        s: s * 100.0,
        x: l * 100.0,
        alpha: color.a,
    }
}

/// `convertToHsb`.
pub(super) fn to_hsb(color: &Color) -> Hsx {
    let (r, g, b) = channels(color);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    Hsx {
        h: hue_of(r, g, b, max, min) * 360.0,
        s: if max == 0.0 { 0.0 } else { (max - min) / max } * 100.0,
        x: max * 100.0,
        alpha: color.a,
    }
}

/// `rekaToSceneColor`'s last step: 0..255 channels back to units.
fn scene(r: f64, g: f64, b: f64, a: f64) -> Color {
    Color {
        r: r * 255.0 / 255.0,
        g: g * 255.0 / 255.0,
        b: b * 255.0 / 255.0,
        a,
    }
}

/// `rekaToSceneColor` of an HSL colour (`hslToRgb`).
pub(super) fn from_hsl(c: Hsx) -> Color {
    let (h, s, l) = (c.h / 360.0, c.s / 100.0, c.x / 100.0);
    if s == 0.0 {
        return scene(l, l, l, c.alpha);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |t: f64| {
        let t = if t < 0.0 { t + 1.0 } else { t };
        let t = if t > 1.0 { t - 1.0 } else { t };
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 1.0 / 2.0 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    scene(
        channel(h + 1.0 / 3.0),
        channel(h),
        channel(h - 1.0 / 3.0),
        c.alpha,
    )
}

/// `rekaToSceneColor` of an HSB colour (`hsbToRgb`).
pub(super) fn from_hsb(c: Hsx) -> Color {
    let (h, s, v) = (c.h / 360.0, c.s / 100.0, c.x / 100.0);
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match (i % 6.0) as i64 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    scene(r, g, b, c.alpha)
}

/// `withHue(model, hue)`.
pub(super) fn with_hue(color: &Color, hue: f64) -> Color {
    let hsb = to_hsb(color);
    from_hsb(Hsx {
        h: normalize_hue(hue),
        s: if hsb.s == 0.0 { 100.0 } else { hsb.s },
        x: if hsb.x == 0.0 { 100.0 } else { hsb.x },
        ..hsb
    })
}

/// `withRGBChannel`, `withHSLChannel` or `withHSBChannel` of channel `index`.
pub(super) fn with_channel(color: &Color, format: &str, index: i32, value: f64) -> Color {
    match format {
        "hsl" => {
            let hsl = to_hsl(color);
            let mut next = hsl;
            match index {
                0 => next.h = normalize_hue(value),
                1 => {
                    next.s = clamp_percent(value);
                    if hsl.s == 0.0 && next.s > 0.0 && (hsl.x >= 100.0 || hsl.x <= 0.0) {
                        next.x = 50.0;
                    }
                }
                _ => next.x = clamp_percent(value),
            }
            from_hsl(next)
        }
        "hsb" => {
            let mut next = to_hsb(color);
            match index {
                0 => next.h = normalize_hue(value),
                1 => next.s = clamp_percent(value),
                _ => next.x = clamp_percent(value),
            }
            from_hsb(next)
        }
        _ => {
            let mut next = color.clone();
            let unit = clamp_unit(value / 255.0);
            match index {
                0 => next.r = unit,
                1 => next.g = unit,
                _ => next.b = unit,
            }
            next
        }
    }
}

fn json(color: &Color) -> serde_json::Value {
    serde_json::json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a })
}

fn read(value: &serde_json::Value) -> Option<Color> {
    let channel = |key: &str| value.get(key).and_then(serde_json::Value::as_f64);
    Some(Color {
        r: channel("r")?,
        g: channel("g")?,
        b: channel("b")?,
        a: channel("a").unwrap_or(1.0),
    })
}

/// `rgbaToOkHCL(color, profile)`.
pub(super) fn to_okhcl(color: &Color, profile: Option<&str>) -> OkHcl {
    let value = sg_color::rgba_to_ok_hcl(json(color), profile.map(str::to_owned)).ok();
    let channel = |key: &str| {
        value
            .as_ref()
            .and_then(|v| v.get(key))
            .and_then(serde_json::Value::as_f64)
    };
    OkHcl {
        h: channel("h").unwrap_or(0.0),
        c: channel("c").unwrap_or(0.0),
        l: channel("l").unwrap_or(0.0),
        a: channel("a"),
    }
}

fn okhcl_json(c: OkHcl) -> serde_json::Value {
    match c.a {
        Some(a) => serde_json::json!({ "h": c.h, "c": c.c, "l": c.l, "a": a }),
        None => serde_json::json!({ "h": c.h, "c": c.c, "l": c.l }),
    }
}

/// `okhclToRGBA(color, profile)`.
pub(super) fn from_okhcl(c: OkHcl, profile: Option<&str>) -> Result<Color, String> {
    let value = sg_color::okhcl_to_rgba(okhcl_json(c), profile.map(str::to_owned))?;
    read(&value).ok_or_else(|| "OkHCL color has no channels".to_owned())
}

/// The OkHCL colour of a stored payload (`getFillOkHCL(node, index)?.color`).
pub(super) fn payload_okhcl(payload: &js_value::JsValue) -> Option<OkHcl> {
    let member = |value: &js_value::JsValue, key: &str| match value {
        js_value::JsValue::Object(object) => object.get(key).cloned(),
        _ => None,
    };
    let color = member(payload, "color")?;
    let number = |key: &str| match member(&color, key) {
        Some(js_value::JsValue::Number(n)) => Some(n),
        _ => None,
    };
    Some(OkHcl {
        h: number("h")?,
        c: number("c")?,
        l: number("l")?,
        a: number("a"),
    })
}

/// `getPreviewInfo`: the space an OkHCL colour previews in, and whether it had to be clipped.
pub(super) fn preview_info(c: Option<OkHcl>, document: &str) -> (String, bool) {
    let Some(c) = c else {
        return (document.to_owned(), false);
    };
    let options = serde_json::json!({ "documentColorSpace": document });
    match sg_color::resolve_ok_hcl_for_preview(okhcl_json(c), Some(options)) {
        Ok(value) => (
            value
                .get("targetSpace")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(document)
                .to_owned(),
            value.get("clipped").and_then(serde_json::Value::as_bool) == Some(true),
        ),
        Err(_) => (document.to_owned(), false),
    }
}

/// The thumb of the OkHCL hue slider (`createOkHCLSliderPreviewModel`).
pub(super) fn okhcl_hue_thumb(c: OkHcl) -> Color {
    from_okhcl(
        OkHcl {
            c: c.c.max(HUE_PREVIEW_MIN_CHROMA),
            l: if c.l <= 0.0 || c.l >= 1.0 {
                HUE_PREVIEW_LIGHTNESS
            } else {
                c.l
            },
            ..c
        },
        None,
    )
    .unwrap_or(BLACK)
}

/// The tracks of the OkHCL chroma and lightness sliders (`createOkHCLSliderGradientModel`).
pub(super) fn okhcl_tracks(c: OkHcl) -> ([Color; 3], [Color; 3]) {
    let at = |c: OkHcl| from_okhcl(c, None).unwrap_or(BLACK);
    let low = at(OkHcl { c: 0.0, ..c });
    let high = at(OkHcl { c: CHROMA_MAX, ..c });
    let middle = mix(&low, &high, 0.5);
    (
        [low, middle, high],
        [
            at(OkHcl { l: 0.0, ..c }),
            at(OkHcl { l: 0.5, ..c }),
            at(OkHcl { l: 1.0, ..c }),
        ],
    )
}

pub(super) fn mix(a: &Color, b: &Color, t: f64) -> Color {
    let at = |a: f64, b: f64| a + (b - a) * t;
    Color {
        r: at(a.r, b.r),
        g: at(a.g, b.g),
        b: at(a.b, b.b),
        a: at(a.a, b.a),
    }
}

/// What the hex field shows: the stored colour as an sRGB code (`colorToHexRaw`).
pub(super) fn hex(color: &Color, profile: &str) -> String {
    sg_color::convert_color(json(color), profile.to_owned(), "srgb".to_owned(), None)
        .and_then(sg_color::color_to_hex_raw)
        .unwrap_or_default()
}

/// `updateHex(input)`: the typed code in the document's components, the colour's own alpha.
/// A code nothing can parse is black, as `parseColor` gives.
pub(super) fn parse_hex(input: &str, profile: &str, alpha: f64) -> Option<Color> {
    let text = if input.starts_with('#') {
        input.to_owned()
    } else {
        format!("#{input}")
    };
    let parsed = sg_color::parse_color(text, None).ok()?;
    let stored = if profile == "srgb" {
        parsed
    } else {
        sg_color::convert_color(parsed, "srgb".to_owned(), profile.to_owned(), None).ok()?
    };
    read(&stored).map(|c| Color { a: alpha, ..c })
}

/// A stored colour as the interface draws it: a Display P3 document's components in sRGB
/// (`colorToPreviewCSS`).
pub(super) fn shown(color: &Color, profile: &str) -> slint::Color {
    let color = if profile == "srgb" {
        color.clone()
    } else {
        sg_color::convert_color(json(color), profile.to_owned(), "srgb".to_owned(), None)
            .ok()
            .as_ref()
            .and_then(read)
            .unwrap_or_else(|| color.clone())
    };
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    slint::Color::from_argb_u8(byte(color.a), byte(color.r), byte(color.g), byte(color.b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(r: f64, g: f64, b: f64) -> Color {
        Color { r, g, b, a: 1.0 }
    }

    #[test]
    fn a_channel_leaves_the_others_exact() {
        let color = rgb(0.4980392156862745, 0.2, 0.1);
        let next = with_channel(&color, "rgb", 1, 40.0);
        assert_eq!(next, rgb(0.4980392156862745, 40.0 / 255.0, 0.1));
        assert_eq!(with_channel(&color, "rgb", 0, 999.0).r, 1.0);
    }

    #[test]
    fn saturation_lifts_black_and_white_to_the_middle() {
        let red = with_channel(&rgb(0.0, 0.0, 0.0), "hsl", 1, 100.0);
        assert_eq!(red, rgb(1.0, 0.0, 0.0));
        let grey = with_channel(&rgb(0.0, 0.0, 0.0), "hsl", 1, 0.0);
        assert_eq!(grey, rgb(0.0, 0.0, 0.0));
    }

    #[test]
    fn hue_gives_a_grey_a_colour() {
        assert_eq!(with_hue(&rgb(0.0, 0.0, 0.0), 0.0), rgb(1.0, 0.0, 0.0));
        assert_eq!(with_hue(&rgb(1.0, 1.0, 1.0), 120.0), rgb(0.0, 1.0, 0.0));
        assert_eq!(with_hue(&rgb(1.0, 0.0, 0.0), 360.0), rgb(1.0, 0.0, 0.0));
    }

    #[test]
    fn hsl_and_hsb_come_back() {
        let color = rgb(0.2, 0.6, 0.4);
        for back in [from_hsl(to_hsl(&color)), from_hsb(to_hsb(&color))] {
            assert!((back.r - color.r).abs() < 1e-12);
            assert!((back.g - color.g).abs() < 1e-12);
            assert!((back.b - color.b).abs() < 1e-12);
        }
    }

    #[test]
    fn a_vivid_okhcl_colour_is_clipped_in_srgb() {
        let vivid = OkHcl {
            h: 150.0,
            c: 0.4,
            l: 0.7,
            a: Some(1.0),
        };
        assert!(preview_info(Some(vivid), "srgb").1);
        let calm = OkHcl { c: 0.02, ..vivid };
        assert_eq!(preview_info(Some(calm), "srgb"), ("srgb".to_owned(), false));
    }
}
