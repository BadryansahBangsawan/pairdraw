//! The Rust port of `packages/scene-graph/src/color/`, shared by every crate that needs it
//! (ADR-026; the unit crate `rust/sg-color-rs` bridges it), on the shared culori 4.0.2 mirror
//! (`rust/shared/culori`).
//!
//! Arguments are JavaScript values (`jsv::J`): a property read on `null` or `undefined` throws,
//! arithmetic reads through `ToNumber`, and values the TypeScript passes on untouched (an alpha
//! that is a string, a color returned as it came) come back as they were sent. culori carries
//! alpha through every conversion without reading it, so the port keeps alpha beside the culori
//! color and formats it here.

#![forbid(unsafe_code)]

mod jsv;
/// The marker values of the bindings (`emit::js`), plus `Math.round`.
mod js {
    pub use emit::js::*;

    /// JS `Math.round`: halves toward positive infinity, `-0` for negatives that round to zero.
    pub fn math_round(x: f64) -> f64 {
        if !x.is_finite() || x == x.trunc() {
            return x;
        }
        let floor = x.floor();
        let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
        if r == 0.0 && x < 0.0 { -0.0 } else { r }
    }
}

use culori::{Color as Cc, Mode, js_max, js_min, js_round, number_to_string};
use ferrigura_jsmath::node::pow;
use jsv::J;
use serde_json::{Map, Value, json};

const DISPLAY_P3: &str = "display-p3";
const SRGB: &str = "srgb";

/// How far past 0 or 1 a component may land and still count as inside a gamut (`profile.ts`).
const GAMUT_TOLERANCE: f64 = 1e-6;

// ---------------------------------------------------------------------------------------------
// JavaScript values

/// A scene `Color` as the TypeScript holds it: each field the value it was given.
#[derive(Clone, Debug)]
struct Sc {
    r: J,
    g: J,
    b: J,
    a: J,
}

impl Sc {
    fn nums(r: f64, g: f64, b: f64, a: J) -> Sc {
        Sc {
            r: J::Num(r),
            g: J::Num(g),
            b: J::Num(b),
            a,
        }
    }

    fn black() -> Sc {
        Sc::nums(0.0, 0.0, 0.0, J::Num(1.0))
    }

    fn white() -> Sc {
        Sc::nums(1.0, 1.0, 1.0, J::Num(1.0))
    }

    /// `{ r: color.r, g: color.g, b: color.b, a: color.a }`, reading `color` as JS does.
    fn read(color: &J) -> Result<Sc, String> {
        Ok(Sc {
            r: color.get("r")?,
            g: color.get("g")?,
            b: color.get("b")?,
            a: color.get("a")?,
        })
    }

    /// `{ r: color.r, g: color.g, b: color.b }` for the functions that never read alpha.
    fn read_rgb(color: &J) -> Result<Sc, String> {
        Ok(Sc {
            r: color.get("r")?,
            g: color.get("g")?,
            b: color.get("b")?,
            a: J::Undef,
        })
    }

    fn to_value(&self) -> Value {
        json!({
            "r": self.r.to_value(),
            "g": self.g.to_value(),
            "b": self.b.to_value(),
            "a": self.a.to_value(),
        })
    }

    /// A culori color of `mode` with this color's channels; alpha stays beside it.
    fn culori(&self, mode: Mode) -> Cc {
        Cc {
            mode,
            c: [chan(&self.r), chan(&self.g), chan(&self.b)],
            alpha: None,
        }
    }
}

fn j(value: &Value) -> J {
    J::from(value)
}

/// An optional argument: `None` and an explicit `undefined` both take the default.
fn arg(value: Option<&Value>) -> J {
    value.map_or(J::Undef, j)
}

/// A channel as culori reads it: `undefined` is a missing channel, anything else a number.
fn chan(value: &J) -> Option<f64> {
    match value {
        J::Undef => None,
        other => Some(other.to_num()),
    }
}

fn opt_num(value: Option<f64>) -> J {
    value.map_or(J::Undef, J::Num)
}

/// `value ?? fallback`.
fn nullish_or(value: J, fallback: J) -> J {
    match value {
        J::Undef | J::Null => fallback,
        other => other,
    }
}

/// `a === b` for values from different places: objects sent separately are never the same.
fn strict_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Undef, J::Undef) | (J::Null, J::Null) => true,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Num(x), J::Num(y)) => x == y,
        (J::Str(x), J::Str(y)) => x == y,
        _ => false,
    }
}

/// `normalizeColor` (`normalize.ts`).
fn normalize(color: &J) -> Result<Sc, String> {
    if !color.truthy() {
        return Ok(Sc::black());
    }
    let zero = || J::Num(0.0);
    Ok(Sc {
        r: nullish_or(color.get("r")?, zero()),
        g: nullish_or(color.get("g")?, zero()),
        b: nullish_or(color.get("b")?, zero()),
        a: nullish_or(color.get("a")?, J::Num(1.0)),
    })
}

/// `normalizeColor` of an object whose channels culori computed.
fn normalize_cc(c: &Cc, a: J) -> Sc {
    let z = |v: Option<f64>| v.map_or(J::Num(0.0), J::Num);
    Sc {
        r: z(c.c[0]),
        g: z(c.c[1]),
        b: z(c.c[2]),
        a: nullish_or(a, J::Num(1.0)),
    }
}

// ---------------------------------------------------------------------------------------------
// culori's formatters with alpha as the TypeScript passes it

/// `Math.max(0, Math.min(1, value || 0))`.
fn clamp_or_zero(value: &J) -> f64 {
    if value.truthy() {
        js_max(0.0, js_min(1.0, value.to_num()))
    } else {
        0.0
    }
}

/// `formatHex({ mode: 'rgb', r, g, b })`.
fn hex(color: &Sc) -> String {
    culori::format_hex(&color.culori(Mode::Rgb))
}

/// `formatRgb({ mode: 'rgb', r, g, b, alpha })`.
fn format_rgb(color: &Sc) -> String {
    // A text that is no number stays `NaN` here, where a `NaN` counts as 0.
    let byte = |channel: &J| number_to_string(js_round(clamp_or_zero(channel) * 255.0));
    let [r, g, b] = [byte(&color.r), byte(&color.g), byte(&color.b)];
    if matches!(color.a, J::Undef) || color.a.is_num(1.0) {
        return format!("rgb({r}, {g}, {b})");
    }
    let a = culori::two_decimals(clamp_or_zero(&color.a));
    format!("rgba({r}, {g}, {b}, {})", number_to_string(a))
}

/// `formatCss({ mode: 'p3', r, g, b, alpha })`: each channel printed as given, `none` when
/// missing.
fn format_p3_js(color: &Sc) -> String {
    let channel = |c: &J| match c {
        J::Undef => "none".to_owned(),
        other => other.to_str(),
    };
    let alpha = &color.a;
    let tail = if !matches!(alpha, J::Undef) && alpha.to_num() < 1.0 {
        format!(" / {}", alpha.to_str())
    } else {
        String::new()
    };
    format!(
        "color(display-p3 {} {} {}{tail})",
        channel(&color.r),
        channel(&color.g),
        channel(&color.b)
    )
}

/// `formatCss` of a culori `p3` color with `alpha`.
fn format_p3(c: &Cc, alpha: &J) -> String {
    format_p3_js(&Sc {
        r: opt_num(c.c[0]),
        g: opt_num(c.c[1]),
        b: opt_num(c.c[2]),
        a: alpha.clone(),
    })
}

/// `inGamut('rgb')` or `inGamut('p3')`.
fn in_gamut(c: &Cc, p3: bool) -> bool {
    culori::in_gamut(c, if p3 { Mode::P3 } else { Mode::Rgb })
}

/// `converter('p3')` or `converter('rgb')`.
fn convert(c: &Cc, p3: bool) -> Cc {
    if p3 {
        culori::to_p3(c)
    } else {
        culori::to_rgb(c)
    }
}

/// `toGamut('p3' | 'rgb', 'oklch')` followed by the matching converter.
fn displayable(c: &Cc, p3: bool) -> Cc {
    let dest = if p3 { Mode::P3 } else { Mode::Rgb };
    convert(&culori::to_gamut(c, dest), p3)
}

// ---------------------------------------------------------------------------------------------
// contrast.ts

fn contrast(a: &Sc, b: &Sc) -> f64 {
    culori::wcag_contrast(&a.culori(Mode::Rgb), &b.culori(Mode::Rgb))
}

/// `compositeOver` (`packages/scene-graph/src/color/contrast.ts:7`).
pub fn composite_over(foreground: Value, background: Value, alpha: Value) -> Result<Value, String> {
    let (fg, bg) = (j(&foreground), j(&background));
    let alpha = match j(&alpha) {
        J::Undef => fg.get("a")?,
        a => a,
    }
    .to_num();
    let mut out = [0.0; 3];
    for (slot, key) in out.iter_mut().zip(["r", "g", "b"]) {
        let (top, bottom) = (fg.num(key)?, bg.num(key)?);
        *slot = top * alpha + bottom * (1.0 - alpha);
    }
    Ok(Sc::nums(out[0], out[1], out[2], J::Num(1.0)).to_value())
}

/// `contrastRatio` (`packages/scene-graph/src/color/contrast.ts:18`).
pub fn contrast_ratio(a: Value, b: Value) -> Result<f64, String> {
    let a = Sc::read_rgb(&j(&a))?;
    Ok(contrast(&a, &Sc::read_rgb(&j(&b))?))
}

/// `darkenForContrast` (`packages/scene-graph/src/color/contrast.ts:36`).
pub fn darken_for_contrast(
    background: Value,
    text: Value,
    ratio: Option<f64>,
) -> Result<Value, String> {
    let bg = j(&background);
    let text = match j(&text) {
        J::Undef => Sc::white(),
        t => Sc::read_rgb(&t)?,
    };
    let ratio = ratio.unwrap_or(4.5);
    if contrast(&Sc::read_rgb(&bg)?, &text) >= ratio {
        return Ok(background);
    }
    let channels = [bg.num("r")?, bg.num("g")?, bg.num("b")?];
    let rounded = |factor: f64| channels.map(|c| js_round(c * factor * 255.0) / 255.0);
    let check = |c: [f64; 3]| Sc::nums(c[0], c[1], c[2], J::Undef);
    let (mut enough, mut short) = (0.0, 1.0);
    for _ in 0..20 {
        let middle = (enough + short) / 2.0;
        if contrast(&check(rounded(middle)), &text) >= ratio {
            enough = middle;
        } else {
            short = middle;
        }
    }
    let mut out: Map<String, Value> = bg.spread();
    for (key, value) in ["r", "g", "b"].into_iter().zip(rounded(enough)) {
        out.insert(key.to_owned(), js::number(value));
    }
    Ok(Value::Object(out))
}

/// `readableForeground` (`packages/scene-graph/src/color/contrast.ts:69`).
pub fn readable_foreground(background: Value) -> Result<Value, String> {
    let bg = Sc::read_rgb(&j(&background))?;
    let black = contrast(&bg, &Sc::black());
    let pick = if black >= contrast(&bg, &Sc::white()) {
        Sc::black()
    } else {
        Sc::white()
    };
    Ok(pick.to_value())
}

// ---------------------------------------------------------------------------------------------
// index.ts

/// `tryParseColor` as a scene color.
fn try_parse(input: &str, profile: Option<&str>) -> Result<Option<Sc>, String> {
    let Some(parsed) = culori::parse(input)? else {
        return Ok(None);
    };
    if !culori::all_finite(&parsed) {
        return Ok(None);
    }
    let a = J::Num(parsed.alpha.unwrap_or(1.0));
    if matches!(parsed.mode, Mode::Rgb | Mode::Hsl | Mode::Hwb) {
        return Ok(Some(normalize_cc(&culori::to_rgb(&parsed), a)));
    }
    // fitIntoProfile
    let p3 = profile.unwrap_or(SRGB) == DISPLAY_P3;
    let dest = if p3 { Mode::P3 } else { Mode::Rgb };
    let exactly = |c: &Cc| {
        let converted = convert(c, p3);
        Cc {
            mode: dest,
            c: converted.c.map(|v| Some(v.unwrap_or(0.0))),
            alpha: None,
        }
    };
    let exact = exactly(&parsed);
    let inside = if in_gamut(&exact, p3) {
        exact
    } else {
        exactly(&culori::to_gamut(&parsed, dest))
    };
    let clamp = |v: Option<f64>| js_min(1.0, js_max(0.0, v.unwrap_or(0.0)));
    let [r, g, b] = inside.c.map(clamp);
    Ok(Some(Sc::nums(r, g, b, a)))
}

fn parse_or_black(input: &str, profile: Option<&str>) -> Result<Sc, String> {
    Ok(try_parse(input, profile)?.unwrap_or_else(Sc::black))
}

/// `tryParseColor` (`packages/scene-graph/src/color/index.ts:26`).
pub fn try_parse_color(input: String, profile: Option<String>) -> Result<Option<Value>, String> {
    Ok(try_parse(&input, profile.as_deref())?.map(|c| c.to_value()))
}

/// `parseColor` (`packages/scene-graph/src/color/index.ts:39`).
pub fn parse_color(input: String, profile: Option<String>) -> Result<Value, String> {
    Ok(parse_or_black(&input, profile.as_deref())?.to_value())
}

fn to_hex(color: &J) -> Result<String, String> {
    Ok(hex(&Sc::read_rgb(color)?).to_uppercase())
}

/// `colorToHex` (`packages/scene-graph/src/color/index.ts:43`).
pub fn color_to_hex(color: Value) -> Result<String, String> {
    to_hex(&j(&color))
}

/// `colorToHex8` (`packages/scene-graph/src/color/index.ts:47`).
pub fn color_to_hex8(color: Value, alpha: Option<f64>) -> Result<String, String> {
    let color = j(&color);
    let a = match alpha {
        Some(a) => J::Num(a),
        None => color.get("a")?,
    };
    if a.to_num() >= 1.0 {
        return to_hex(&color);
    }
    let a = if matches!(a, J::Undef) {
        J::Num(1.0)
    } else {
        a
    };
    let byte = js_round(clamp_or_zero(&a) * 255.0);
    let byte = if byte.is_nan() { 0 } else { byte as u32 };
    let rgb = hex(&Sc::read_rgb(&color)?);
    Ok(format!("{rgb}{byte:02x}").to_uppercase())
}

/// `colorToHexRaw` (`packages/scene-graph/src/color/index.ts:53`).
pub fn color_to_hex_raw(color: Value) -> Result<String, String> {
    Ok(to_hex(&j(&color))?.split_off(1))
}

fn rgba255(color: &J) -> Result<[f64; 3], String> {
    Ok([
        js::math_round(color.num("r")? * 255.0),
        js::math_round(color.num("g")? * 255.0),
        js::math_round(color.num("b")? * 255.0),
    ])
}

/// `colorToRgba255` (`packages/scene-graph/src/color/index.ts:57`).
pub fn color_to_rgba255(color: Value) -> Result<Value, String> {
    let color = j(&color);
    let [r, g, b] = rgba255(&color)?;
    Ok(Sc::nums(r, g, b, color.get("a")?).to_value())
}

/// `colorToCSS` (`packages/scene-graph/src/color/index.ts:66`).
pub fn color_to_css(color: Value) -> Result<String, String> {
    Ok(format_rgb(&Sc::read(&j(&color))?))
}

/// `Number.prototype.toFixed(3)`: the exact decimal value, halves rounded away from zero.
pub fn to_fixed3(x: f64) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return number_to_string(x);
    }
    let exact = format!("{:.1100}", x.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut digits: Vec<u8> = format!("{int}{}", &frac[..3]).into_bytes();
    if frac.as_bytes().get(3).is_some_and(|d| *d >= b'5') {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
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
    let (int, frac) = text.split_at(text.len() - 3);
    let sign = if x < 0.0 { "-" } else { "" };
    format!("{sign}{int}.{frac}")
}

/// `colorToCSSCompact` (`packages/scene-graph/src/color/index.ts:70`).
pub fn color_to_css_compact(color: Value) -> Result<String, String> {
    let color = j(&color);
    let [r, g, b] = rgba255(&color)?;
    let a = match color.get("a")? {
        J::Num(a) => jsv::string_to_number(&to_fixed3(a)),
        J::Undef | J::Null => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'toFixed')".into(),
            );
        }
        _ => return Err("TypeError: color.a.toFixed is not a function".into()),
    };
    let [r, g, b] = [r, g, b].map(number_to_string);
    if a >= 1.0 {
        return Ok(format!("rgb({r},{g},{b})"));
    }
    Ok(format!("rgba({r},{g},{b},{})", number_to_string(a)))
}

fn document_css(color: &J, profile: Option<&str>) -> Result<String, String> {
    match profile.unwrap_or(SRGB) {
        SRGB => {
            if color.num("a")? >= 1.0 {
                to_hex(color)
            } else {
                Ok(format_rgb(&Sc::read(color)?))
            }
        }
        from => profile_css(
            color,
            &J::Str(from.to_owned()),
            &J::Str(DISPLAY_P3.to_owned()),
        ),
    }
}

/// `colorToDocumentCSS` (`packages/scene-graph/src/color/index.ts:83`).
pub fn color_to_document_css(color: Value, profile: Option<String>) -> Result<String, String> {
    document_css(&j(&color), profile.as_deref())
}

/// `colorToPreviewCSS` (`packages/scene-graph/src/color/index.ts:92`).
pub fn color_to_preview_css(color: Value, profile: Option<String>) -> Result<String, String> {
    let color = j(&color);
    match profile.as_deref().unwrap_or(SRGB) {
        SRGB => Ok(format_rgb(&Sc::read(&color)?)),
        other => document_css(&color, Some(other)),
    }
}

/// `rgba255ToColor` (`packages/scene-graph/src/color/index.ts:96`).
pub fn rgba255_to_color(r: f64, g: f64, b: f64, a: Option<f64>) -> Result<Value, String> {
    let a = J::Num(a.unwrap_or(1.0));
    Ok(Sc::nums(r / 255.0, g / 255.0, b / 255.0, a).to_value())
}

/// `colorToFill` (`packages/scene-graph/src/color/index.ts:101`).
pub fn color_to_fill(color: Value, profile: Option<String>) -> Result<Value, String> {
    let rgba = match j(&color) {
        J::Str(s) => parse_or_black(&s, profile.as_deref())?,
        other => Sc::read(&other)?,
    };
    Ok(json!({
        "type": "SOLID",
        "color": rgba.to_value(),
        "opacity": rgba.a.to_value(),
        "visible": true,
    }))
}

/// `colorDistance` (`packages/scene-graph/src/color/index.ts:113`).
pub fn color_distance(c1: Value, c2: Value) -> Result<f64, String> {
    let a = Sc::read_rgb(&j(&c1))?.culori(Mode::Rgb);
    let b = Sc::read_rgb(&j(&c2))?.culori(Mode::Rgb);
    Ok(culori::difference_euclidean_rgb(&a, &b) * 255.0)
}

// ---------------------------------------------------------------------------------------------
// management.ts

/// `options?.[key]`.
fn option(options: &J, key: &str) -> Result<J, String> {
    match options {
        J::Undef | J::Null => Ok(J::Undef),
        o => o.get(key),
    }
}

fn resolved(color: Value, css: String, source: &str, target: &J, clipped: bool) -> Value {
    json!({
        "color": color,
        "cssColor": css,
        "sourceSpace": source,
        "targetSpace": target.to_value(),
        "clipped": clipped,
    })
}

/// `resolveOkHCLForPreview` (`packages/scene-graph/src/color/management.ts:107`).
pub fn resolve_ok_hcl_for_preview(color: Value, options: Option<Value>) -> Result<Value, String> {
    let color = j(&color);
    let hue = color.num("h")? % 360.0;
    let l = js_max(0.0, js_min(1.0, color.num("l")?));
    let c = js_max(0.0, color.num("c")?);
    let h = if hue < 0.0 { hue + 360.0 } else { hue };
    let alpha = js_max(
        0.0,
        js_min(1.0, nullish_or(color.get("a")?, J::Num(1.0)).to_num()),
    );
    let oklch = Cc {
        mode: Mode::Oklch,
        c: [Some(l), Some(c), Some(h)],
        alpha: None,
    };
    let options = arg(options.as_ref());
    let target = nullish_or(
        option(&options, "colorSpace")?,
        nullish_or(option(&options, "documentColorSpace")?, J::Str(SRGB.into())),
    );
    let p3 = target.is_str(DISPLAY_P3);
    let clipped = !in_gamut(&oklch, p3);
    let shown = displayable(&oklch, p3);
    let color = normalize_cc(&shown, J::Num(alpha));
    let css = if p3 {
        format_p3(&shown, &J::Num(alpha))
    } else {
        format_rgb(&color)
    };
    Ok(resolved(color.to_value(), css, "oklch", &target, clipped))
}

/// `parseDisplayableColor` (`packages/scene-graph/src/color/management.ts:211`).
pub fn parse_displayable_color(input: String) -> Result<Option<Value>, String> {
    let Some(parsed) = culori::parse(&input)? else {
        return Ok(None);
    };
    let rgb = if culori::in_gamut(&parsed, Mode::Rgb) {
        culori::to_rgb(&parsed)
    } else if parsed.mode == Mode::Rgb {
        culori::clamp_gamut(&parsed, Mode::Rgb)
    } else {
        culori::clamp_gamut(&culori::to_gamut(&parsed, Mode::Rgb), Mode::Rgb)
    };
    Ok(Some(normalize_cc(&rgb, opt_num(parsed.alpha)).to_value()))
}

/// `convertComponents`: `color` is already normalized.
fn convert_components(color: Sc, from: &J, to: &J, same: bool) -> Sc {
    if same || strict_eq(from, to) {
        return color;
    }
    let source = if from.is_str(DISPLAY_P3) {
        Mode::P3
    } else {
        Mode::Rgb
    };
    let p3 = to.is_str(DISPLAY_P3);
    if source == if p3 { Mode::P3 } else { Mode::Rgb } {
        return color;
    }
    let converted = convert(&color.culori(source), p3);
    normalize_cc(&converted, color.a)
}

fn resolve_rgba(color: &J, options: &J) -> Result<Value, String> {
    let document = nullish_or(option(options, "documentColorSpace")?, J::Str(SRGB.into()));
    let explicit = option(options, "colorSpace")?;
    let same = matches!(explicit, J::Undef | J::Null);
    let target = nullish_or(explicit, document.clone());
    let color = convert_components(normalize(color)?, &document, &target, same);
    let p3 = target.is_str(DISPLAY_P3);
    let css = if p3 {
        let shown = culori::to_p3(&color.culori(Mode::Rgb));
        format_p3(&shown, &color.a)
    } else {
        format_rgb(&color)
    };
    let clipped = !same
        && !strict_eq(&target, &document)
        && !in_gamut(&color.culori(if p3 { Mode::P3 } else { Mode::Rgb }), p3);
    Ok(resolved(color.to_value(), css, SRGB, &target, clipped))
}

/// `resolveRGBAForPreview` (`packages/scene-graph/src/color/management.ts:225`).
pub fn resolve_rgba_for_preview(color: Value, options: Option<Value>) -> Result<Value, String> {
    resolve_rgba(&j(&color), &arg(options.as_ref()))
}

/// `colorToDisplayCSS` (`packages/scene-graph/src/color/management.ts:263`).
pub fn color_to_display_css(color: Value, options: Option<Value>) -> Result<String, String> {
    let out = resolve_rgba(&j(&color), &arg(options.as_ref()))?;
    Ok(out["cssColor"].as_str().unwrap_or_default().to_owned())
}

/// `getDefaultRenderColorSpace` (`packages/scene-graph/src/color/management.ts:267`).
pub fn get_default_render_color_space() -> Result<String, String> {
    Ok(SRGB.into())
}

/// `normalizeColor` (`packages/scene-graph/src/color/normalize.ts:4`).
pub fn normalize_color(color: Option<Value>) -> Result<Value, String> {
    Ok(normalize(&arg(color.as_ref()))?.to_value())
}

// ---------------------------------------------------------------------------------------------
// okhcl.ts

/// `clampUnit`: 0 below 0, 1 above 1, and the value as it came otherwise.
fn clamp_unit(value: J) -> J {
    let n = value.to_num();
    if n < 0.0 {
        J::Num(0.0)
    } else if n > 1.0 {
        J::Num(1.0)
    } else {
        value
    }
}

fn normalize_hue(value: f64) -> f64 {
    let hue = value % 360.0;
    if hue < 0.0 { hue + 360.0 } else { hue }
}

/// `okhclToRGBA` (`packages/scene-graph/src/color/okhcl.ts:54`).
pub fn okhcl_to_rgba(color: Value, color_space: Option<String>) -> Result<Value, String> {
    let color = j(&color);
    let h = normalize_hue(color.num("h")?);
    let c = js_max(0.0, color.num("c")?);
    let l = clamp_unit(color.get("l")?);
    let a = clamp_unit(nullish_or(color.get("a")?, J::Num(1.0)));
    let oklch = Cc {
        mode: Mode::Oklch,
        c: [chan(&l), Some(c), Some(h)],
        alpha: None,
    };
    let p3 = color_space.as_deref() == Some(DISPLAY_P3);
    Ok(normalize_cc(&displayable(&oklch, p3), a).to_value())
}

/// `rgbaToOkHCL` (`packages/scene-graph/src/color/okhcl.ts:82`).
pub fn rgba_to_ok_hcl(color: Value, color_space: Option<String>) -> Result<Value, String> {
    let color = Sc::read(&j(&color))?;
    let mode = if color_space.as_deref() == Some(DISPLAY_P3) {
        Mode::P3
    } else {
        Mode::Rgb
    };
    let oklch = culori::to_oklch(&color.culori(mode));
    let num = |v: Option<f64>| v.unwrap_or(f64::NAN);
    Ok(json!({
        "h": js::number(normalize_hue(oklch.c[2].unwrap_or(0.0))),
        "c": js::number(js_max(0.0, num(oklch.c[1]))),
        "l": clamp_unit(opt_num(oklch.c[0])).to_value(),
        "a": clamp_unit(nullish_or(color.a, J::Num(1.0))).to_value(),
    }))
}

/// `JSON.stringify(value)` for a value that is not `undefined`.
fn stringify(value: &J) -> String {
    match value {
        J::Undef | J::Null => "null".into(),
        J::Bool(b) => b.to_string(),
        J::Num(n) if n.is_finite() => number_to_string(*n),
        J::Num(_) => "null".into(),
        J::Str(s) => serde_json::to_string(s).unwrap_or_default(),
        J::Obj(Value::Array(items)) => {
            let parts: Vec<String> = items.iter().map(|v| stringify(&j(v))).collect();
            format!("[{}]", parts.join(","))
        }
        J::Obj(Value::Object(o)) => {
            let parts: Vec<String> = o
                .iter()
                .filter(|(_, v)| !js::is_undefined(v))
                .map(|(k, v)| {
                    let key = serde_json::to_string(k).unwrap_or_default();
                    format!("{key}:{}", stringify(&j(v)))
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        J::Obj(other) => other.to_string(),
    }
}

/// `serializeOkHCLPayload` (`packages/scene-graph/src/color/okhcl.ts:96`).
pub fn serialize_ok_hcl_payload(payload: Value) -> Result<String, String> {
    Ok(stringify(&j(&payload)))
}

/// A JSON number, as Valibot's `number()` takes it.
#[allow(dead_code)]
fn json_number(value: Option<&Value>) -> Option<f64> {
    value?.as_f64()
}

/// `parseOkHCLPayload` (`packages/scene-graph/src/color/okhcl.ts:100`).
pub fn parse_ok_hcl_payload(value: String) -> Result<Option<Value>, String> {
    // `JSON.parse` semantics: an overflowing number is `Infinity`, a lone surrogate stays one
    // UTF-16 unit (`js-json`), not an error the way `serde_json` reads them.
    let units: Vec<u16> = value.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(js_json::Json::Obj(payload)) = parsed.as_ref() else {
        return Ok(None);
    };
    fn field<'a>(record: &'a [(Vec<u16>, js_json::Json)], key: &str) -> Option<&'a js_json::Json> {
        let key: Vec<u16> = key.encode_utf16().collect();
        record
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, value)| value)
    }
    let decoded = (|| {
        let version = match field(payload, "version") {
            Some(js_json::Json::Num(v)) if *v == 1.0 => *v,
            _ => return None,
        };
        let kind = match field(payload, "kind") {
            Some(js_json::Json::Str(k)) => {
                let k = String::from_utf16_lossy(k);
                if !matches!(k.as_str(), "fill" | "stroke") {
                    return None;
                }
                k
            }
            _ => return None,
        };
        let index = match field(payload, "index") {
            Some(js_json::Json::Num(v)) => *v,
            _ => return None,
        };
        let js_json::Json::Obj(color) = field(payload, "color")? else {
            return None;
        };
        let mut out = Map::new();
        for key in ["h", "c", "l"] {
            let js_json::Json::Num(v) = field(color, key)? else {
                return None;
            };
            out.insert(key.into(), js::number(*v));
        }
        if let Some(value) = field(color, "a") {
            out.insert(
                "a".into(),
                match value {
                    js_json::Json::Num(v) => js::number(*v),
                    _ => js::undefined(),
                },
            );
        }
        Some(json!({
            "version": js::number(version),
            "kind": kind,
            "index": js::number(index),
            "color": out,
        }))
    })();
    Ok(decoded)
}

// ---------------------------------------------------------------------------------------------
// profile.ts

fn fits(color: &Sc) -> bool {
    [&color.r, &color.g, &color.b].iter().all(|c| {
        let c = c.to_num();
        (-GAMUT_TOLERANCE..=1.0 + GAMUT_TOLERANCE).contains(&c)
    })
}

/// `fitsGamut` (`packages/scene-graph/src/color/profile.ts:34`).
pub fn fits_gamut(color: Value) -> Result<bool, String> {
    Ok(fits(&Sc::read_rgb(&j(&color))?))
}

/// `convertColor` on a JS color whose `from === to` case the caller handled.
fn convert_color_js(color: &J, from: &J, to: &J, map: bool) -> Result<Option<Sc>, String> {
    if strict_eq(from, to) {
        return Ok(None);
    }
    let color = Sc::read(color)?;
    let source = color.culori(if from.is_str(DISPLAY_P3) {
        Mode::P3
    } else {
        Mode::Rgb
    });
    let p3 = to.is_str(DISPLAY_P3);
    let converted = if source.mode == Mode::Rgb && !p3 {
        color.clone()
    } else {
        let c = convert(&source, p3);
        Sc {
            r: opt_num(c.c[0]),
            g: opt_num(c.c[1]),
            b: opt_num(c.c[2]),
            a: color.a.clone(),
        }
    };
    if !map {
        return Ok(Some(converted));
    }
    if fits(&converted) {
        let clamp = |c: &J| J::Num(js_min(1.0, js_max(0.0, c.to_num())));
        return Ok(Some(Sc {
            r: clamp(&converted.r),
            g: clamp(&converted.g),
            b: clamp(&converted.b),
            a: converted.a,
        }));
    }
    Ok(Some(normalize_cc(&displayable(&source, p3), color.a)))
}

/// `convertColor` (`packages/scene-graph/src/color/profile.ts:53`).
pub fn convert_color(
    color: Value,
    from: String,
    to: String,
    gamut: Option<String>,
) -> Result<Value, String> {
    let map = gamut.as_deref().unwrap_or("extend") != "extend";
    let converted = convert_color_js(&j(&color), &J::Str(from), &J::Str(to), map)?;
    Ok(converted.map_or(color, |c| c.to_value()))
}

fn profile_css(color: &J, from: &J, to: &J) -> Result<String, String> {
    let shown = match convert_color_js(color, from, to, false)? {
        Some(c) => c,
        None => Sc::read(color)?,
    };
    if to.is_str(DISPLAY_P3) {
        Ok(format_p3_js(&shown))
    } else {
        Ok(format_rgb(&shown))
    }
}

/// `colorToProfileCSS` (`packages/scene-graph/src/color/profile.ts:73`).
pub fn color_to_profile_css(color: Value, from: String, to: String) -> Result<String, String> {
    profile_css(&j(&color), &J::Str(from), &J::Str(to))
}

fn linear_matrix(p3: bool) -> [f64; 9] {
    let mode = if p3 { Mode::P3 } else { Mode::Rgb };
    let columns = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|[r, g, b]| {
        culori::to_lrgb(&Cc {
            mode,
            c: [Some(r), Some(g), Some(b)],
            alpha: None,
        })
    });
    std::array::from_fn(|i| columns[i % 3].c[i / 3].unwrap_or(f64::NAN))
}

/// `linearSRGBMatrix` (`packages/scene-graph/src/color/profile.ts:85`).
pub fn linear_srgb_matrix(profile: String) -> Result<Vec<f64>, String> {
    Ok(linear_matrix(profile == DISPLAY_P3).to_vec())
}

/// `Math.sign(channel) || 1`.
fn sign_or_one(channel: f64) -> f64 {
    if channel == 0.0 || channel.is_nan() {
        1.0
    } else {
        channel.signum()
    }
}

fn decode_srgb(channel: f64) -> f64 {
    let magnitude = channel.abs();
    if magnitude <= 0.04045 {
        return channel / 12.92;
    }
    sign_or_one(channel) * pow((magnitude + 0.055) / 1.055, 2.4)
}

fn encode_srgb(channel: f64) -> f64 {
    let magnitude = channel.abs();
    if magnitude <= 0.0031308 {
        return channel * 12.92;
    }
    sign_or_one(channel) * (1.055 * pow(magnitude, 1.0 / 2.4) - 0.055)
}

/// `toExtendedSRGB` (`packages/scene-graph/src/color/profile.ts:103`).
pub fn to_extended_srgb(color: Value, profile: String) -> Result<Value, String> {
    if profile == SRGB {
        return Ok(color);
    }
    let color = j(&color);
    let m = linear_matrix(true);
    let r = decode_srgb(color.num("r")?);
    let g = decode_srgb(color.num("g")?);
    let b = decode_srgb(color.num("b")?);
    Ok(Sc::nums(
        encode_srgb(m[0] * r + m[1] * g + m[2] * b),
        encode_srgb(m[3] * r + m[4] * g + m[5] * b),
        encode_srgb(m[6] * r + m[7] * g + m[8] * b),
        color.get("a")?,
    )
    .to_value())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_fixed_rounds_halves_up() {
        assert_eq!(to_fixed3(0.0625), "0.063");
        assert_eq!(to_fixed3(-0.0005), "-0.001");
        assert_eq!(to_fixed3(0.9996), "1.000");
        assert_eq!(to_fixed3(-0.0), "0.000");
    }

    #[test]
    fn css_keeps_a_text_that_is_no_number() {
        let words = json!({"r": "x", "g": 1, "b": "0.5", "a": 1});
        assert_eq!(color_to_css(words), Ok("rgb(NaN, 255, 128)".into()));
    }

    #[test]
    fn hex_and_css() {
        let red = json!({ "r": 1, "g": 0, "b": 0, "a": 0.5 });
        assert_eq!(color_to_hex(red.clone()), Ok("#FF0000".into()));
        assert_eq!(color_to_hex8(red.clone(), None), Ok("#FF000080".into()));
        assert_eq!(color_to_css(red.clone()), Ok("rgba(255, 0, 0, 0.5)".into()));
        assert_eq!(color_to_css_compact(red), Ok("rgba(255,0,0,0.5)".into()));
    }

    #[test]
    fn payload_round_trip() {
        let text = r#"{"version":1,"kind":"fill","index":0,"color":{"h":1,"c":2,"l":0.5}}"#;
        let parsed = parse_ok_hcl_payload(text.into());
        assert!(parsed.as_ref().is_ok_and(Option::is_some));
        let back = parsed.ok().flatten().map(serialize_ok_hcl_payload);
        assert_eq!(back, Some(Ok(text.into())));
        assert_eq!(parse_ok_hcl_payload("[]".into()), Ok(None));
    }

    #[test]
    fn null_reads_throw() {
        assert!(contrast_ratio(Value::Null, json!({})).is_err_and(|e| e.starts_with("TypeError")));
    }
}
