//! Port of `src/app/shell/accent/palette.ts` and its schema
//! (`src/app/shell/accent/schema.ts`): the accent presets, the OkLCH derivation calibrated on
//! the default blue family, the AA text lightness search and the canvas selection colors.
//! Color conversion runs on the shared `sg-color` port of `packages/scene-graph/src/color/`.

use emit::js;
use serde_json::{Map, Value, json};

/// A scene `Color`: sRGB channels and alpha in 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Color {
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Color {
        Color { r, g, b, a }
    }

    fn to_value(self) -> Value {
        json!({
            "r": js::number(self.r),
            "g": js::number(self.g),
            "b": js::number(self.b),
            "a": js::number(self.a),
        })
    }

    fn from_value(value: &Value) -> Result<Color, String> {
        let channel = |key: &str| -> Result<f64, String> {
            value
                .get(key)
                .and_then(js::as_number)
                .ok_or_else(|| format!("TypeError: color has no numeric {key}"))
        };
        Ok(Color {
            r: channel("r")?,
            g: channel("g")?,
            b: channel("b")?,
            a: channel("a")?,
        })
    }
}

/// An OkHCL color as `rgbaToOkHCL` returns it.
#[derive(Clone, Copy, Debug)]
struct OkHcl {
    l: f64,
    c: f64,
    h: f64,
}

fn parse_color(input: &str) -> Result<Color, String> {
    let value = sg_color::parse_color(input.to_string(), None)?;
    Color::from_value(&value)
}

/// `rgbaToOkHCL(color)` on the sRGB color.
fn rgba_to_ok_hcl(color: Color) -> Result<OkHcl, String> {
    let value = sg_color::rgba_to_ok_hcl(color.to_value(), None)?;
    let number = |key: &str| -> Result<f64, String> {
        value
            .get(key)
            .and_then(js::as_number)
            .ok_or_else(|| format!("TypeError: OkHCL has no numeric {key}"))
    };
    Ok(OkHcl {
        l: number("l")?,
        c: number("c")?,
        h: number("h")?,
    })
}

/// `okhclToRGBA({ l, c, h, a: 1 })`.
fn okhcl_to_rgba(color: OkHcl) -> Result<Color, String> {
    let value = sg_color::okhcl_to_rgba(
        json!({
            "l": js::number(color.l),
            "c": js::number(color.c),
            "h": js::number(color.h),
            "a": 1,
        }),
        None,
    )?;
    Color::from_value(&value)
}

fn color_to_hex(color: Color) -> Result<String, String> {
    sg_color::color_to_hex(color.to_value())
}

fn composite_over(foreground: Color, background: Color, alpha: f64) -> Result<Color, String> {
    let value = sg_color::composite_over(
        foreground.to_value(),
        background.to_value(),
        js::number(alpha),
    )?;
    Color::from_value(&value)
}

fn contrast_ratio(a: Color, b: Color) -> Result<f64, String> {
    sg_color::contrast_ratio(a.to_value(), b.to_value())
}

/// The accent presets of `src/app/shell/accent/schema.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentPreset {
    Pairdraw,
    Blue,
    Purple,
    Pink,
    Red,
    Orange,
    Yellow,
    Green,
    Graphite,
}

impl AccentPreset {
    pub const ALL: [AccentPreset; 9] = [
        AccentPreset::Pairdraw,
        AccentPreset::Blue,
        AccentPreset::Purple,
        AccentPreset::Pink,
        AccentPreset::Red,
        AccentPreset::Orange,
        AccentPreset::Yellow,
        AccentPreset::Green,
        AccentPreset::Graphite,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AccentPreset::Pairdraw => "pairdraw",
            AccentPreset::Blue => "blue",
            AccentPreset::Purple => "purple",
            AccentPreset::Pink => "pink",
            AccentPreset::Red => "red",
            AccentPreset::Orange => "orange",
            AccentPreset::Yellow => "yellow",
            AccentPreset::Green => "green",
            AccentPreset::Graphite => "graphite",
        }
    }

    pub fn from_name(name: &str) -> Option<AccentPreset> {
        AccentPreset::ALL
            .into_iter()
            .find(|preset| preset.as_str() == name)
    }
}

/// A stored accent choice: a named preset, or a `#RRGGBB` custom color.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccentPreference {
    Preset(AccentPreset),
    Custom(String),
}

/// `DEFAULT_ACCENT`.
pub const DEFAULT_ACCENT: AccentPreference = AccentPreference::Preset(AccentPreset::Pairdraw);

/// `ACCENT_PRESET_COLORS`.
pub fn accent_preset_color(preset: AccentPreset) -> &'static str {
    match preset {
        AccentPreset::Pairdraw => "#FF5B2E",
        AccentPreset::Blue => "#2563EB",
        AccentPreset::Purple => "#9333EA",
        AccentPreset::Pink => "#BE185D",
        AccentPreset::Red => "#B91C1C",
        AccentPreset::Orange => "#C2410C",
        AccentPreset::Yellow => "#A16207",
        AccentPreset::Green => "#15803D",
        AccentPreset::Graphite => "#52525B",
    }
}

/// `ACCENT_PRESET_SELECTIONS`: presets whose canvas selection is their brand color as it is.
fn accent_preset_selection(preset: AccentPreset) -> Option<&'static str> {
    match preset {
        AccentPreset::Pairdraw => Some("#FF5B2E"),
        _ => None,
    }
}

/// `ACCENT_TOKENS`: the CSS custom properties an accent recolors.
pub const ACCENT_TOKENS: [&str; 7] = [
    "--color-accent",
    "--color-panel-focus",
    "--color-panel-selected",
    "--color-panel-selected-muted",
    "--color-primary",
    "--color-on-accent",
    "--color-on-primary",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentTheme {
    Dark,
    Light,
}

impl AccentTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            AccentTheme::Dark => "dark",
            AccentTheme::Light => "light",
        }
    }

    pub fn from_name(name: &str) -> Option<AccentTheme> {
        match name {
            "dark" => Some(AccentTheme::Dark),
            "light" => Some(AccentTheme::Light),
            _ => None,
        }
    }
}

/// `ACCENT_PANEL_COLORS` (the palette's own panel surfaces, not `tokens.css`'s).
pub const ACCENT_PANEL_COLORS_DARK: [&str; 3] = ["#1C1C1F", "#19191C", "#26262A"];
pub const ACCENT_PANEL_COLORS_LIGHT: [&str; 3] = ["#FFFFFF", "#FAFAF9", "#F4F4F2"];

fn accent_panel_colors(theme: AccentTheme) -> &'static [&'static str; 3] {
    match theme {
        AccentTheme::Dark => &ACCENT_PANEL_COLORS_DARK,
        AccentTheme::Light => &ACCENT_PANEL_COLORS_LIGHT,
    }
}

/// How much of the accent the unfocused selection tint mixes over the panel.
pub const ACCENT_TINT_AMOUNT: f64 = 0.12;

/// Lightness band a base is held in.
pub const ACCENT_LIGHTNESS_MIN: f64 = 0.4;
pub const ACCENT_LIGHTNESS_MAX: f64 = 0.75;

/// WCAG AA contrast for normal text.
pub const ACCENT_TEXT_CONTRAST: f64 = 4.5;

/// Lightness step and limit for moving primary text away from the panels it sits on.
const PRIMARY_LIGHTNESS_STEP: f64 = 1.0 / 200.0;
const PRIMARY_LIGHTNESS_STEPS: u32 = 200;

/// `LIGHTNESS_SHIFTS`: 61 zigzag steps tried nearest first, `0, -0.005, 0.005, ...`.
fn lightness_shifts() -> Vec<f64> {
    (0..61)
        .map(|index| {
            if index % 2 == 0 {
                (index as f64) / 2.0 / 200.0
            } else {
                -((index + 1) as f64) / 2.0 / 200.0
            }
        })
        .collect()
}

/// `REFERENCE_BASE`: the blue family the derivation is calibrated on.
const REFERENCE_BLUE: &str = "#2563EB";

struct ReferenceTokens {
    accent: &'static str,
    panel_focus: &'static str,
    panel_selected: &'static str,
    primary: &'static str,
}

fn reference_tokens(theme: AccentTheme) -> ReferenceTokens {
    match theme {
        AccentTheme::Dark => ReferenceTokens {
            accent: "#2563EB",
            panel_focus: "#3B82F6",
            panel_selected: "#2F6FDD",
            primary: "#60A5FA",
        },
        AccentTheme::Light => ReferenceTokens {
            accent: "#2563EB",
            panel_focus: "#2563EB",
            panel_selected: "#2563EB",
            primary: "#1D4ED8",
        },
    }
}

const WHITE: Color = Color::new(1.0, 1.0, 1.0, 1.0);

/// `SELECTION_COLOR` (`packages/core/src/constants.ts:15`).
const SELECTION_COLOR: Color = Color::new(0.23, 0.51, 0.96, 1.0);

const INK_HEX: &str = "#17171C";

/// The canvas selection chrome, with text that reads on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionTheme {
    pub color: Color,
    pub foreground: Color,
}

/// The interface tokens an accent recolors: hex values in `ACCENT_TOKENS` order, plus the
/// canvas selection chrome.
#[derive(Clone, Debug, PartialEq)]
pub struct AccentPalette {
    pub tokens: [(&'static str, String); 7],
    pub selection: SelectionTheme,
}

impl AccentPalette {
    /// The tokens as the JSON object the driver and the stylesheet applier use, `tokens` first.
    pub fn to_value(&self) -> Value {
        let mut tokens = Map::new();
        for (name, value) in &self.tokens {
            tokens.insert((*name).to_string(), Value::String(value.clone()));
        }
        json!({
            "tokens": Value::Object(tokens),
            "selection": {
                "color": self.selection.color.to_value(),
                "foreground": self.selection.foreground.to_value(),
            },
        })
    }
}

/// The base color of a preference.
pub fn accent_base_color(preference: &AccentPreference) -> Result<Color, String> {
    match preference {
        AccentPreference::Preset(preset) => parse_color(accent_preset_color(*preset)),
        AccentPreference::Custom(color) => parse_color(color),
    }
}

/// The canvas selection color a preset pins, if any.
fn accent_selection_color(preference: &AccentPreference) -> Option<&'static str> {
    match preference {
        AccentPreference::Preset(preset) => accent_preset_selection(*preset),
        AccentPreference::Custom(_) => None,
    }
}

/// JS `Math.min`: a NaN operand makes the result NaN (Rust's `f64::min` ignores NaN).
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a < b {
        a
    } else if b < a {
        b
    } else if a == 0.0 && a.is_sign_negative() || b == 0.0 && b.is_sign_negative() {
        -0.0
    } else {
        a
    }
}

/// JS `Math.max`: a NaN operand makes the result NaN.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a > b {
        a
    } else if b > a {
        b
    } else if a == 0.0 && !(a.is_sign_negative() && b.is_sign_negative()) {
        0.0
    } else {
        a
    }
}

fn clamp_lightness(lightness: f64) -> f64 {
    js_min(
        ACCENT_LIGHTNESS_MAX,
        js_max(ACCENT_LIGHTNESS_MIN, lightness),
    )
}

/// Rounded to the hex the stylesheet receives, so contrast is checked on what is drawn.
fn drawn(color: Color) -> Result<Color, String> {
    parse_color(&color_to_hex(color)?)
}

/// Moves a reference token the way `base` differs from the default blue, in OkLCH, plus `shift`
/// in lightness.
fn relate_to(base: Color, shift: f64) -> Result<impl Fn(Color) -> Result<Color, String>, String> {
    let reference_base = parse_color(REFERENCE_BLUE)?;
    let from = rgba_to_ok_hcl(reference_base)?;
    let to = rgba_to_ok_hcl(base)?;
    let lightness = clamp_lightness(to.l) - from.l + shift;
    let chroma = to.c / from.c;
    let hue = to.h - from.h;
    Ok(move |reference: Color| {
        let color = rgba_to_ok_hcl(reference)?;
        drawn(okhcl_to_rgba(OkHcl {
            l: color.l + lightness,
            c: color.c * chroma,
            h: color.h + hue,
        })?)
    })
}

fn worst_contrast(text: Color, surfaces: &[Color]) -> Result<f64, String> {
    let mut worst = f64::INFINITY;
    for surface in surfaces {
        worst = js_min(worst, contrast_ratio(text, *surface)?);
    }
    Ok(worst)
}

/// `color` moved in OkLCH lightness, away from the theme's panels, by the smallest step that lets
/// it read as text on every one of them; returned as it is when it already does.
fn readable_on_panels(color: Color, theme: AccentTheme) -> Result<Color, String> {
    let mut panels = Vec::with_capacity(3);
    for value in accent_panel_colors(theme) {
        panels.push(parse_color(value)?);
    }
    if worst_contrast(color, &panels)? >= ACCENT_TEXT_CONTRAST {
        return Ok(color);
    }
    let OkHcl { l, c, h } = rgba_to_ok_hcl(color)?;
    let direction: f64 = match theme {
        AccentTheme::Dark => 1.0,
        AccentTheme::Light => -1.0,
    };
    for step in 1..=PRIMARY_LIGHTNESS_STEPS {
        let lightness = l + direction * f64::from(step) * PRIMARY_LIGHTNESS_STEP;
        let candidate = drawn(okhcl_to_rgba(OkHcl { l: lightness, c, h })?)?;
        if worst_contrast(candidate, &panels)? >= ACCENT_TEXT_CONTRAST {
            return Ok(candidate);
        }
    }
    Ok(if direction > 0.0 {
        WHITE
    } else {
        parse_color(INK_HEX)?
    })
}

/// White or ink, whichever reads worst-case better on every surface the text sits on.
/// `maxBy` keeps the first element on a tie, and returns the first element whose score is NaN.
fn accent_foreground(surfaces: &[Color]) -> Result<Color, String> {
    let ink = parse_color(INK_HEX)?;
    let mut best = WHITE;
    let mut max = f64::NEG_INFINITY;
    for candidate in [WHITE, ink] {
        let value = worst_contrast(candidate, surfaces)?;
        if value.is_nan() {
            return Ok(candidate);
        }
        if value > max {
            max = value;
            best = candidate;
        }
    }
    Ok(best)
}

struct Surfaces {
    relate: Box<dyn Fn(Color) -> Result<Color, String>>,
    reference: ReferenceTokens,
    accent: Color,
    selected: Color,
    primary: Color,
}

fn surfaces(base: Color, theme: AccentTheme, shift: f64) -> Result<Surfaces, String> {
    let relate = relate_to(base, shift)?;
    let reference = reference_tokens(theme);
    let accent = relate(parse_color(reference.accent)?)?;
    let selected = relate(parse_color(reference.panel_selected)?)?;
    let primary = readable_on_panels(relate(parse_color(reference.primary)?)?, theme)?;
    Ok(Surfaces {
        relate: Box::new(relate),
        reference,
        accent,
        selected,
        primary,
    })
}

/// How readable a family's text is: the lower of its accent and primary text contrasts.
fn text_contrast(family: &Surfaces) -> Result<f64, String> {
    let accent_surfaces = [family.accent, family.selected];
    let accent_contrast = worst_contrast(accent_foreground(&accent_surfaces)?, &accent_surfaces)?;
    let primary = [family.primary];
    let primary_contrast = worst_contrast(accent_foreground(&primary)?, &primary)?;
    Ok(js_min(accent_contrast, primary_contrast))
}

/// The family at the nearest shift whose text reaches AA, or the most readable one when none
/// does.
fn readable_family(base: Color, theme: AccentTheme) -> Result<Surfaces, String> {
    let mut best = surfaces(base, theme, 0.0)?;
    let mut best_contrast = f64::NEG_INFINITY;
    for shift in lightness_shifts() {
        let candidate = if shift == 0.0 {
            surfaces(base, theme, 0.0)?
        } else {
            surfaces(base, theme, shift)?
        };
        let contrast = text_contrast(&candidate)?;
        if contrast >= ACCENT_TEXT_CONTRAST {
            return Ok(candidate);
        }
        if contrast > best_contrast {
            best = candidate;
            best_contrast = contrast;
        }
    }
    Ok(best)
}

/// The accent family for `theme`, derived from one base color.
pub fn derive_accent_palette(
    base: Color,
    theme: AccentTheme,
    selection: Option<Color>,
) -> Result<AccentPalette, String> {
    let family = readable_family(base, theme)?;
    let accent = family.accent;
    let selected = family.selected;
    let primary = family.primary;
    let relate = family.relate;
    let reference = family.reference;
    let foreground = accent_foreground(&[accent, selected])?;
    let panel = parse_color(accent_panel_colors(theme)[0])?;
    let tint = composite_over(accent, panel, ACCENT_TINT_AMOUNT)?;
    let focus = relate(parse_color(reference.panel_focus)?)?;
    let on_primary = accent_foreground(&[primary])?;
    let tokens = [
        ("--color-accent", color_to_hex(accent)?),
        ("--color-panel-focus", color_to_hex(focus)?),
        ("--color-panel-selected", color_to_hex(selected)?),
        ("--color-panel-selected-muted", color_to_hex(tint)?),
        ("--color-primary", color_to_hex(primary)?),
        ("--color-on-accent", color_to_hex(foreground)?),
        ("--color-on-primary", color_to_hex(on_primary)?),
    ];
    let selection = match selection {
        Some(color) => SelectionTheme {
            color,
            foreground: accent_foreground(&[color])?,
        },
        None => SelectionTheme {
            color: relate(SELECTION_COLOR)?,
            foreground,
        },
    };
    Ok(AccentPalette { tokens, selection })
}

/// The accent family a stored preference draws in `theme`, with any canvas selection it pins.
pub fn resolve_accent_palette(
    preference: &AccentPreference,
    theme: AccentTheme,
) -> Result<AccentPalette, String> {
    let selection = match accent_selection_color(preference) {
        Some(hex) => Some(parse_color(hex)?),
        None => None,
    };
    derive_accent_palette(accent_base_color(preference)?, theme, selection)
}

/// `AccentPreference` from the JSON shape the driver passes (`{kind:'preset', preset}` or
/// `{kind:'custom', color}`).
pub fn preference_from_value(value: &Value) -> Result<AccentPreference, String> {
    let kind = value
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| "TypeError: invalid accent preference".to_string())?;
    match kind {
        "preset" => {
            let preset = value
                .get("preset")
                .and_then(Value::as_str)
                .and_then(AccentPreset::from_name)
                .ok_or_else(|| "TypeError: invalid accent preference".to_string())?;
            Ok(AccentPreference::Preset(preset))
        }
        "custom" => {
            let color = value
                .get("color")
                .and_then(Value::as_str)
                .ok_or_else(|| "TypeError: invalid accent preference".to_string())?;
            Ok(AccentPreference::Custom(color.to_string()))
        }
        _ => Err("TypeError: invalid accent preference".to_string()),
    }
}

/// A `Color` from a JSON `{r,g,b,a}` object.
pub fn color_from_value(value: &Value) -> Result<Color, String> {
    Color::from_value(value)
}

/// A `Color` as a JSON `{r,g,b,a}` object.
pub fn color_value(color: Color) -> Value {
    color.to_value()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette_of(preset: AccentPreset, theme: AccentTheme) -> AccentPalette {
        match resolve_accent_palette(&AccentPreference::Preset(preset), theme) {
            Ok(palette) => palette,
            Err(error) => panic!("accent derivation failed: {error}"),
        }
    }

    fn tokens(preset: AccentPreset, theme: AccentTheme) -> Vec<String> {
        palette_of(preset, theme)
            .tokens
            .iter()
            .map(|(_, value)| value.clone())
            .collect()
    }

    #[test]
    fn pairdraw_palette_matches_the_vue_tokens() {
        assert_eq!(
            tokens(AccentPreset::Pairdraw, AccentTheme::Dark),
            [
                "#FF5B2E", "#FF8469", "#F76E52", "#372421", "#FFB4A9", "#17171C", "#17171C"
            ]
        );
        assert_eq!(
            tokens(AccentPreset::Pairdraw, AccentTheme::Light),
            [
                "#FF5B2E", "#FF5B2E", "#FF5B2E", "#FFEBE6", "#D42E00", "#17171C", "#FFFFFF"
            ]
        );
    }

    #[test]
    fn blue_palette_matches_the_vue_reference() {
        assert_eq!(
            tokens(AccentPreset::Blue, AccentTheme::Dark),
            [
                "#2563EB", "#3B82F6", "#2F6FDD", "#1D2537", "#60A5FA", "#FFFFFF", "#17171C"
            ]
        );
    }

    #[test]
    fn pairdraw_pins_its_selection_to_the_brand_color() {
        let palette = palette_of(AccentPreset::Pairdraw, AccentTheme::Dark);
        assert_eq!(palette.selection.color.r, 1.0);
        assert_eq!(palette.selection.foreground.r, 0.090_196_078_431_372_55);
        let blue = palette_of(AccentPreset::Blue, AccentTheme::Dark);
        assert_eq!(blue.selection.color.r, 0.231_372_549_019_607_85);
        assert_eq!(blue.selection.foreground, WHITE);
    }

    #[test]
    fn every_preset_resolves_in_both_themes() {
        for preset in AccentPreset::ALL {
            for theme in [AccentTheme::Dark, AccentTheme::Light] {
                let palette = palette_of(preset, theme);
                for (_, hex) in palette.tokens {
                    assert!(hex.starts_with('#') && hex.len() == 7, "{hex}");
                }
            }
        }
    }
}
