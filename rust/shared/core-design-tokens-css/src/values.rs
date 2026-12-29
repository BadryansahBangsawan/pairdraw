//! `values.ts` of the CSS design-token reader: a custom property's value as a token reads it, and
//! the comparison and write-back of two such values.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use culori::Mode;
use js_value::{JsValue, ops};
use regex::Regex;
use serde_json::Value;

use dom_css_tokens::{ValueTokenKind, token_property, value_tokens};

/// The stored number for a value typed in a unit.
pub fn token_number_from_unit(value: f64, unit: &str) -> f64 {
    if unit == "rem" { value * 16.0 } else { value }
}

/// A stored number as it reads in its unit.
pub fn token_number_in_unit(value: f64, unit: &str) -> f64 {
    if unit == "rem" { value / 16.0 } else { value }
}

/// A custom property's value as a token reads it.
pub enum CssTokenValue {
    Color { color: Value, notation: String },
    Number { value: f64, unit: String },
    String { value: String },
    Font { family: String },
    Reference { name: String },
    Expression { css: String, unit: Option<String> },
    Other { css: String },
}

fn regex(pattern: &str) -> Option<Regex> {
    Regex::new(pattern).ok()
}

static NUMBER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    regex(r"(?i)^([+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:e[+-]?[0-9]+)?)([a-z%]*)$")
});
static HSL_CHANNELS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    regex(r"(?i)^([+-]?[\d.]+)(?:deg)?\s+([\d.]+)%\s+([\d.]+)%(?:\s*/\s*([\d.]+%?))?$")
});
static COLOR_FUNCTION: LazyLock<Option<Regex>> = LazyLock::new(|| regex(r"(?i)^([a-z-]+)\("));

fn color_function_notation(name: &str) -> Option<&'static str> {
    Some(match name {
        "rgb" | "rgba" => "rgb",
        "hsl" | "hsla" => "hsl",
        "hwb" => "hwb",
        "lab" => "lab",
        "lch" => "lch",
        "oklab" => "oklab",
        "oklch" => "oklch",
        _ => return None,
    })
}

fn notation_of(css: &str) -> String {
    if css.starts_with('#') {
        return "hex".into();
    }
    let name = COLOR_FUNCTION
        .as_ref()
        .and_then(|pattern| pattern.captures(css))
        .and_then(|captures| captures.get(1))
        .map(|name| name.as_str().to_lowercase());
    match name.as_deref().and_then(color_function_notation) {
        Some(notation) => notation.into(),
        None => "other".into(),
    }
}

fn literal_unit(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "" => "none",
        "px" => "px",
        "rem" => "rem",
        "%" => "%",
        "ms" => "ms",
        "s" => "s",
        "deg" => "deg",
        _ => return None,
    })
}

fn number_match(css: &str) -> Option<(f64, String)> {
    let captures = NUMBER.as_ref()?.captures(css)?;
    let number = js_value::ops::string_to_number(
        &captures.get(1)?.as_str().encode_utf16().collect::<Vec<_>>(),
    );
    if !number.is_finite() {
        return None;
    }
    Some((number, captures.get(2)?.as_str().to_lowercase()))
}

/// `16px`, `1.5rem`, `150ms`, `0.5`: the stored number and its unit, or a unit only CSS computes.
fn read_number(css: &str) -> Option<CssTokenValue> {
    let (number, written) = number_match(css)?;
    if let Some(unit) = literal_unit(&written) {
        return Some(CssTokenValue::Number {
            value: token_number_from_unit(number, unit),
            unit: unit.into(),
        });
    }
    let unit = if ["rad", "grad", "turn"].contains(&written.as_str()) {
        "deg"
    } else {
        "px"
    };
    Some(CssTokenValue::Expression {
        css: css.into(),
        unit: Some(unit.into()),
    })
}

/// The unit a CSS expression's own numbers are written in, if any.
fn expression_unit(css: &str) -> Option<String> {
    let mut other = false;
    for token in value_tokens(css) {
        if token.kind != ValueTokenKind::Number {
            continue;
        }
        let Some((_, written)) = number_match(&token.text) else {
            continue;
        };
        if written.is_empty() {
            continue;
        }
        if let Some(unit) = literal_unit(&written) {
            return Some(unit.into());
        }
        other = true;
    }
    other.then(|| "px".into())
}

fn read_expression(css: &str) -> Option<CssTokenValue> {
    let tokens = value_tokens(css);
    let first = tokens.first()?;
    let numeric = ["calc", "clamp", "min", "max", "round", "abs", "var"]
        .contains(&first.text.to_lowercase().as_str());
    if first.kind != ValueTokenKind::Function || !numeric {
        return None;
    }
    let last = tokens.last()?;
    if last.kind != ValueTokenKind::Paren || last.to != css.encode_utf16().count() {
        return None;
    }
    Some(CssTokenValue::Expression {
        css: css.into(),
        unit: expression_unit(css),
    })
}

fn is_js_space(unit: u16) -> bool {
    matches!(
        unit,
        0x0009 | 0x000a | 0x000b | 0x000c | 0x000d | 0x0020 | 0x00a0 | 0x1680 | 0x2000
            ..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff
    )
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(|ch: char| u32::from(ch) <= 0xffff && is_js_space(ch as u16))
}

fn unquote(css: &str) -> Option<String> {
    let mut chars = css.chars();
    let first = chars.next()?;
    if first != '"' && first != '\'' {
        return None;
    }
    let last = chars.next_back()?;
    if last != first {
        return None;
    }
    let inner = &css[first.len_utf8()..css.len() - last.len_utf8()];
    let mut out = String::new();
    let mut iter = inner.chars().peekable();
    while let Some(ch) = iter.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let Some(next) = iter.next() else {
            break;
        };
        if next.eq_ignore_ascii_case(&'a') {
            let whitespace = iter.peek().is_some_and(|ch| ch.is_ascii_whitespace());
            if whitespace {
                iter.next();
            }
            out.push('\n');
        } else {
            out.push(next);
        }
    }
    Some(out)
}

fn first_family(css: &str) -> Option<String> {
    let first = css.split(',').next().unwrap_or("");
    let trimmed = js_trim(first);
    let family = unquote(trimmed).unwrap_or_else(|| trimmed.to_string());
    let family = js_trim(&family).to_string();
    (!family.is_empty()).then_some(family)
}

fn read_color(value: &str, profile: &str) -> Result<Option<Value>, String> {
    match culori::parse(value) {
        Err(error) => Err(error),
        Ok(Some(parsed)) if matches!(parsed.mode, Mode::Rgb | Mode::Hsl | Mode::Hwb) => {
            sg_color::parse_displayable_color(value.into())
        }
        Ok(Some(_)) => sg_color::try_parse_color(value.into(), Some(profile.into())),
        Ok(None) => sg_color::parse_displayable_color(value.into()),
    }
}

/// A custom property's value as a token.
pub fn read_css_token_value(css: &str, font: bool, profile: &str) -> Result<CssTokenValue, String> {
    let value = js_trim(css);
    let tokens = value_tokens(value);
    if tokens.len() == 1
        && tokens[0].kind == ValueTokenKind::Reference
        && let Some(name) = token_property(&tokens[0])
    {
        return Ok(CssTokenValue::Reference {
            name: name[2..].to_string(),
        });
    }
    if let Some(number) = read_number(value) {
        return Ok(number);
    }
    if let Some(captures) = HSL_CHANNELS
        .as_ref()
        .and_then(|pattern| pattern.captures(value))
    {
        let hue = captures.get(1).map_or("", |m| m.as_str());
        let saturation = captures.get(2).map_or("", |m| m.as_str());
        let lightness = captures.get(3).map_or("", |m| m.as_str());
        let alpha = captures.get(4).map(|m| m.as_str());
        let written = match alpha {
            Some(alpha) => format!("hsl({hue} {saturation}% {lightness}% / {alpha})"),
            None => format!("hsl({hue} {saturation}% {lightness}%)"),
        };
        if let Some(color) = sg_color::parse_displayable_color(written)? {
            return Ok(CssTokenValue::Color {
                color,
                notation: "hsl-channels".into(),
            });
        }
    }
    if let Some(color) = read_color(value, profile)? {
        return Ok(CssTokenValue::Color {
            color,
            notation: notation_of(value),
        });
    }
    if let Some(expression) = read_expression(value) {
        return Ok(expression);
    }
    if font && let Some(family) = first_family(value) {
        return Ok(CssTokenValue::Font { family });
    }
    if let Some(string) = unquote(value) {
        return Ok(CssTokenValue::String { value: string });
    }
    Ok(CssTokenValue::Other { css: value.into() })
}

/// Whether a custom property names fonts.
pub fn names_font(name: &str) -> bool {
    name == "font" || name.starts_with("font-") || name.ends_with("-font")
}

fn to_js(value: &Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn channel(color: &JsValue, key: &str) -> Result<Option<f64>, String> {
    match ops::get(color, key)? {
        JsValue::Undefined => Ok(None),
        other => ops::to_number(&other).map(Some),
    }
}

fn below_one(alpha: &JsValue) -> Result<bool, String> {
    Ok(match alpha {
        JsValue::BigInt(digits) => digits == "0" || digits.starts_with('-'),
        other => ops::to_number(other)? < 1.0,
    })
}

fn round(value: Option<f64>, digits: usize) -> String {
    let fixed = svgpath::to_fixed(value.unwrap_or(0.0), digits);
    let units: Vec<u16> = fixed.encode_utf16().collect();
    culori::number_to_string(ops::string_to_number(&units))
}

fn alpha_suffix(alpha: &JsValue) -> Result<String, String> {
    if !below_one(alpha)? {
        return Ok(String::new());
    }
    match alpha {
        JsValue::Number(n) => Ok(format!(" / {}", round(Some(*n), 3))),
        JsValue::Null => Ok(format!(" / {}", round(None, 3))),
        _ => Err("TypeError: (value ?? 0).toFixed is not a function".into()),
    }
}

/// culori's conversions out of `rgb` compare the channels as they are given (`M === r`, `g < b`,
/// `r === b`), so a channel that is no number takes another branch than its number does.
struct AsGiven {
    channels: [JsValue; 3],
    rgb: culori::Color,
}

impl AsGiven {
    /// The `rgb` channels when one of them is neither a number nor missing.
    fn read(color: &JsValue, rgb: &culori::Color) -> Result<Option<Self>, String> {
        let channels = [
            ops::get(color, "r")?,
            ops::get(color, "g")?,
            ops::get(color, "b")?,
        ];
        let plain = |channel: &JsValue| matches!(channel, JsValue::Number(_) | JsValue::Undefined);
        let plain = rgb.mode != Mode::Rgb || channels.iter().all(plain);
        Ok((!plain).then_some(Self {
            channels,
            rgb: *rgb,
        }))
    }

    /// The hue of `convertRgbToHsl` and `convertRgbToHsv`.
    fn hue(&self) -> Result<Option<f64>, String> {
        let [r, g, b] = self.rgb.c.map(|channel| channel.unwrap_or(0.0));
        let max = culori::js_max(culori::js_max(r, g), b);
        let delta = max - culori::js_min(culori::js_min(r, g), b);
        if delta == 0.0 {
            return Ok(None);
        }
        let [given_r, given_g, given_b] = &self.channels;
        let is_max = |channel: &JsValue, number: f64| {
            matches!(channel, JsValue::Number(_) | JsValue::Undefined) && max == number
        };
        let sector = if is_max(given_r, r) {
            let below = less_than((given_g, g), (given_b, b))?;
            (g - b) / delta + if below { 6.0 } else { 0.0 }
        } else if is_max(given_g, g) {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        Ok(Some(sector * 60.0))
    }

    /// The end of `convertRgbToLab` and `convertRgbToOklab`: no chroma when the channels are the same.
    fn without_gray(&self, mut lab: culori::Color) -> culori::Color {
        let [r, g, b] = &self.channels;
        if ops::strict_equals(r, b) && ops::strict_equals(b, g) {
            let [l, ..] = lab.c;
            lab.c = [l, Some(0.0), Some(0.0)];
        }
        lab
    }

    fn lab(&self) -> culori::Color {
        self.without_gray(culori::to_lab(&culori::rgb_to_xyz50(&self.rgb)))
    }

    fn oklab(&self) -> culori::Color {
        self.without_gray(culori::to_oklab(&culori::to_lrgb(&self.rgb)))
    }
}

/// `a < b`: by code unit when both read as text, by number otherwise.
fn less_than(a: (&JsValue, f64), b: (&JsValue, f64)) -> Result<bool, String> {
    let is_text = |value: &JsValue| {
        !matches!(
            value,
            JsValue::Number(_)
                | JsValue::Undefined
                | JsValue::Null
                | JsValue::Bool(_)
                | JsValue::BigInt(_)
        )
    };
    Ok(if is_text(a.0) && is_text(b.0) {
        ops::to_js_string(a.0)? < ops::to_js_string(b.0)?
    } else {
        a.1 < b.1
    })
}

/// A color written in a notation.
pub fn format_css_color(
    color: Value,
    notation: &str,
    profile: Option<&str>,
) -> Result<String, String> {
    let value = to_js(&color)?;
    let rgb = culori::Color {
        mode: if profile == Some("display-p3") {
            Mode::P3
        } else {
            Mode::Rgb
        },
        c: [
            channel(&value, "r")?,
            channel(&value, "g")?,
            channel(&value, "b")?,
        ],
        alpha: match ops::get(&value, "a")? {
            JsValue::Number(n) => Some(n),
            JsValue::Null => Some(0.0),
            _ => None,
        },
    };
    let alpha = ops::get(&value, "a")?;
    let a = alpha_suffix(&alpha)?;
    let given = AsGiven::read(&value, &rgb)?;
    let hue = |converted: Option<f64>| given.as_ref().map_or(Ok(converted), AsGiven::hue);
    let lab = given.as_ref().map_or(rgb, AsGiven::lab);
    let oklab = given.as_ref().map_or(rgb, AsGiven::oklab);
    let r = |v: Option<f64>, digits: usize| round(v, digits);
    let pct = |v: Option<f64>| round(v.map(|v| v * 100.0), 1);
    Ok(match notation {
        "rgb" => sg_color::color_to_css(color)?,
        "hsl" | "hsl-channels" => {
            let [h, s, l] = culori::to_hsl(&rgb).c;
            let channels = format!("{} {}% {}%", r(hue(h)?, 1), pct(s), pct(l));
            if notation == "hsl" {
                format!("hsl({channels}{a})")
            } else {
                format!("{channels}{a}")
            }
        }
        "hwb" => {
            let [h, w, b] = culori::to_hwb(&rgb).c;
            format!("hwb({} {}% {}%{a})", r(hue(h)?, 1), pct(w), pct(b))
        }
        "lab" => {
            let [l, x, b] = culori::to_lab(&lab).c;
            format!("lab({} {} {}{a})", r(l, 2), r(x, 2), r(b, 2))
        }
        "lch" => {
            let [l, c, h] = culori::to_lch(&lab).c;
            format!("lch({} {} {}{a})", r(l, 2), r(c, 2), r(h, 2))
        }
        "oklab" => {
            let [l, x, b] = culori::to_oklab(&oklab).c;
            format!("oklab({} {} {}{a})", r(l, 4), r(x, 4), r(b, 4))
        }
        "oklch" => {
            let [l, c, h] = culori::to_oklch(&oklab).c;
            format!("oklch({} {} {}{a})", r(l, 4), r(c, 4), r(h, 2))
        }
        _ if below_one(&alpha)? => culori::format_hex8(&rgb),
        _ => culori::format_hex(&rgb),
    })
}

/// A `CSSTokenValue` from its JSON shape, as far as the comparison needs it.
enum Loose {
    Color { r: f64, g: f64, b: f64, a: f64 },
    Number { value: f64, unit: JsValue },
    Text { value: String },
    Other { css: String },
    Reference { name: String },
    Unknown,
}

fn loose(value: &Value) -> Loose {
    let Ok(js) = to_js(value) else {
        return Loose::Unknown;
    };
    let kind = ops::get(&js, "kind").ok();
    let kind_text = match &kind {
        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
        _ => return Loose::Unknown,
    };
    let ch = |key: &str| {
        ops::get(&js, key)
            .ok()
            .and_then(|value| ops::to_number(&value).ok())
            .unwrap_or(f64::NAN)
    };
    match kind_text.as_str() {
        "color" => {
            let color = ops::get(&js, "color").ok().unwrap_or(JsValue::Undefined);
            Loose::Color {
                r: ops::get(&color, "r")
                    .ok()
                    .and_then(|v| ops::to_number(&v).ok())
                    .unwrap_or(f64::NAN),
                g: ops::get(&color, "g")
                    .ok()
                    .and_then(|v| ops::to_number(&v).ok())
                    .unwrap_or(f64::NAN),
                b: ops::get(&color, "b")
                    .ok()
                    .and_then(|v| ops::to_number(&v).ok())
                    .unwrap_or(f64::NAN),
                a: ops::get(&color, "a")
                    .ok()
                    .and_then(|v| ops::to_number(&v).ok())
                    .unwrap_or(f64::NAN),
            }
        }
        "number" => Loose::Number {
            value: ch("value"),
            unit: ops::get(&js, "unit").ok().unwrap_or(JsValue::Undefined),
        },
        "string" => Loose::Text {
            value: text_of(ops::get(&js, "value").ok()),
        },
        "font" => Loose::Text {
            value: text_of(ops::get(&js, "family").ok()),
        },
        "reference" => Loose::Reference {
            name: text_of(ops::get(&js, "name").ok()),
        },
        "expression" | "other" => Loose::Other {
            css: text_of(ops::get(&js, "css").ok()),
        },
        _ => Loose::Unknown,
    }
}

fn text_of(value: Option<JsValue>) -> String {
    match value {
        Some(JsValue::String(units)) => String::from_utf16_lossy(&units),
        _ => String::new(),
    }
}

fn same_color(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1.0 / 512.0
}

fn same_unit_kind(a: &JsValue, b: &JsValue) -> bool {
    if ops::strict_equals(a, b) {
        return true;
    }
    let text = |value: &JsValue| match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    };
    match (text(a), text(b)) {
        (Some(a), Some(b)) => {
            a == b || (matches!(a.as_str(), "px" | "rem") && matches!(b.as_str(), "px" | "rem"))
        }
        _ => false,
    }
}

fn collapse(css: &str) -> String {
    let mut out = String::new();
    let mut in_space = false;
    for ch in css.chars() {
        if u32::from(ch) <= 0xffff && is_js_space(ch as u16) {
            if !in_space {
                out.push(' ');
                in_space = true;
            }
        } else {
            out.push(ch);
            in_space = false;
        }
    }
    js_trim(&out).to_string()
}

/// A value's `kind`, read as a JavaScript property read: null and undefined throw.
fn kind_read(value: &Value) -> Result<Option<String>, String> {
    match value {
        Value::Null => Err("TypeError: Cannot read properties of null (reading 'kind')".into()),
        Value::Object(map)
            if map.len() == 1 && map.get("$undefined") == Some(&Value::Bool(true)) =>
        {
            Err("TypeError: Cannot read properties of undefined (reading 'kind')".into())
        }
        _ => Ok(value
            .get("kind")
            .and_then(Value::as_str)
            .map(str::to_string)),
    }
}

fn compared_kind(kind: Option<&str>) -> bool {
    matches!(
        kind,
        Some("color" | "number" | "string" | "font" | "reference" | "expression" | "other")
    )
}

/// Whether two values mean the same token value.
pub fn same_css_token_value(a: &Value, b: &Value) -> Result<bool, String> {
    let a_kind = kind_read(a)?;
    if compared_kind(a_kind.as_deref()) {
        kind_read(b)?;
    }
    Ok(match (loose(a), loose(b)) {
        (
            Loose::Color { r, g, b, a },
            Loose::Color {
                r: r2,
                g: g2,
                b: b2,
                a: a2,
            },
        ) => same_color(r, r2) && same_color(g, g2) && same_color(b, b2) && same_color(a, a2),
        (
            Loose::Number { value, unit },
            Loose::Number {
                value: value2,
                unit: unit2,
            },
        ) => same_unit_kind(&unit, &unit2) && (value - value2).abs() < 1e-6,
        (Loose::Text { value }, Loose::Text { value: value2 }) => value == value2,
        (Loose::Reference { name }, Loose::Reference { name: name2 }) => name == name2,
        (Loose::Other { css, .. }, Loose::Other { css: css2, .. }) => {
            collapse(&css) == collapse(&css2)
        }
        _ => false,
    })
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key)
}

/// `next` written as `previous` writes its kind of value.
pub fn rewrite_css_token_value(
    previous: &Value,
    next: &Value,
    next_css: &str,
    profile: &str,
) -> Result<String, String> {
    let previous_kind = kind_read(previous)?;
    let next_kind = if matches!(previous_kind.as_deref(), Some("color" | "number")) {
        kind_read(next)?
    } else {
        None
    };
    if previous_kind.as_deref() == Some("color") && next_kind.as_deref() == Some("color") {
        let notation = field(previous, "notation")
            .and_then(Value::as_str)
            .unwrap_or("other");
        if notation != "other" {
            let color = field(next, "color").cloned().unwrap_or(Value::Null);
            return format_css_color(color, notation, Some(profile));
        }
    }
    if previous_kind.as_deref() == Some("number") && next_kind.as_deref() == Some("number") {
        let previous_unit = field(previous, "unit")
            .and_then(Value::as_str)
            .unwrap_or("");
        let next_unit = field(next, "unit").and_then(Value::as_str).unwrap_or("");
        if previous_unit == "rem" && next_unit == "px" {
            let value = field(next, "value")
                .and_then(Value::as_f64)
                .unwrap_or(f64::NAN);
            let rem = token_number_in_unit(value, "rem");
            let fixed = svgpath::to_fixed(rem, 6);
            let number = ops::string_to_number(&fixed.encode_utf16().collect::<Vec<_>>());
            return Ok(format!("{}rem", culori::number_to_string(number)));
        }
    }
    Ok(next_css.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values are what `formatCSSColor` returns.

    #[test]
    fn a_channel_that_is_no_number_takes_the_branch_culori_takes() {
        let written = |color: serde_json::Value, notation: &str| {
            format_css_color(color, notation, None).unwrap_or_else(|error| error)
        };
        let half = serde_json::json!({"r": "0.5", "g": 0, "b": 0, "a": 1});
        assert_eq!(written(half, "hsl"), "hsl(300 100% 25%)");
        let yes = serde_json::json!({"r": true, "g": 0, "b": 0, "a": 1});
        assert_eq!(written(yes, "hwb"), "hwb(300 0% 0%)");
        let texts = serde_json::json!({"r": 10, "g": "10", "b": "9", "a": 1});
        assert_eq!(written(texts, "hwb"), "hwb(420 900% -900%)");
        let gray = serde_json::json!({"r": "0.25", "g": 0.25, "b": 0.25, "a": 1});
        assert_eq!(written(gray.clone(), "oklch"), "oklch(0.3705 0 161.57)");
        assert_eq!(written(gray, "lab"), "lab(26.98 0 0)");
        let words = serde_json::json!({"r": "x", "g": "x", "b": "x", "a": 1});
        assert_eq!(written(words, "lab"), "lab(NaN 0 0)");
    }
}
