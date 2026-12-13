//! The pure Rust port of `packages/scene-graph/src/css/`, shared by `sg-css-rs` (its bindings) and
//! the ports that call these helpers. Results that hold numbers carry them as the bindings'
//! marker JSON (`js::number`).
//!
//! `vp` is postcss-value-parser 4.2.0, working on UTF-16 code units and JavaScript arithmetic as
//! the original does; culori 4.0.2 comes from the shared `rust/shared/culori` crate.

mod gradient;
mod js;
pub mod vp;

use serde_json::{Value, json};
use vp::{Kind, Node};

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

pub fn js_trim(s: &str) -> &str {
    s.trim_matches(js_ws)
}

fn s16(v: &[u16]) -> String {
    String::from_utf16_lossy(v)
}

fn lower16(v: &[u16]) -> String {
    s16(v).to_lowercase()
}

/// JavaScript's `Number(text)` for any string.
fn js_to_number(text: &str) -> f64 {
    let t = js_trim(text);
    if t.is_empty() {
        return 0.0;
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let b = t.as_bytes();
    if b.len() > 2 && b[0] == b'0' {
        let radix = match b[1] {
            b'x' | b'X' => 16,
            b'o' | b'O' => 8,
            b'b' | b'B' => 2,
            _ => 0,
        };
        if radix != 0 {
            let digits = &t[2..];
            if !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits.chars().fold(0.0, |acc, c| {
                acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
            });
        }
    }
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
    let mantissa_ok = digits(int) && digits(frac) && !(int.is_empty() && frac.is_empty());
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && digits(e)
    });
    if !mantissa_ok || !exponent_ok {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

fn color_json(r: f64, g: f64, b: f64, a: f64) -> Value {
    json!({ "r": js::number(r), "g": js::number(g), "b": js::number(b), "a": js::number(a) })
}

fn length_json(value: f64, unit: &str) -> Value {
    json!({ "value": js::number(value), "unit": unit })
}

// ---------------------------------------------------------------------------------------------
// values.ts

fn css_number(value: Option<&str>) -> Option<f64> {
    let value = value.filter(|v| !v.is_empty())?;
    let units = vp::units(js_trim(value));
    let (number, unit) = vp::unit(&units)?;
    let number = vp::number(&number);
    if !number.is_finite() {
        return None;
    }
    match lower16(&unit).as_str() {
        "" | "px" => Some(number),
        "rem" => Some(number * 16.0),
        _ => None,
    }
}

/// `tryParseColor` from `color/index.ts`.
fn try_parse_color(input: &str, display_p3: bool) -> Result<Option<[f64; 4]>, String> {
    use culori::{Mode, js_max, js_min};
    let Some(parsed) = culori::parse(input)? else {
        return Ok(None);
    };
    if !culori::all_finite(&parsed) {
        return Ok(None);
    }
    let a = parsed.alpha.unwrap_or(1.0);
    let z = |v: Option<f64>| v.unwrap_or(0.0);
    if matches!(parsed.mode, Mode::Rgb | Mode::Hsl | Mode::Hwb) {
        let rgb = culori::to_rgb(&parsed);
        return Ok(Some([z(rgb.c[0]), z(rgb.c[1]), z(rgb.c[2]), a]));
    }
    // fitIntoProfile
    let dest = if display_p3 { Mode::P3 } else { Mode::Rgb };
    let exactly = |c: &culori::Color| {
        let converted = if display_p3 {
            culori::to_p3(c)
        } else {
            culori::to_rgb(c)
        };
        [z(converted.c[0]), z(converted.c[1]), z(converted.c[2])]
    };
    let exact = exactly(&parsed);
    let check = culori::Color {
        mode: dest,
        c: exact.map(Some),
        alpha: None,
    };
    let inside = if culori::in_gamut(&check, dest) {
        exact
    } else {
        exactly(&culori::to_gamut(&parsed, dest))
    };
    let clamp = |v: f64| js_min(1.0, js_max(0.0, v));
    Ok(Some([
        clamp(inside[0]),
        clamp(inside[1]),
        clamp(inside[2]),
        a,
    ]))
}

/// `parseDisplayableColor` from `color/management.ts`.
fn parse_displayable_color(input: &str) -> Result<Option<[f64; 4]>, String> {
    use culori::Mode;
    let Some(parsed) = culori::parse(input)? else {
        return Ok(None);
    };
    let rgb = if culori::in_gamut(&parsed, Mode::Rgb) {
        culori::to_rgb(&parsed)
    } else if parsed.mode == Mode::Rgb {
        culori::clamp_gamut(&parsed, Mode::Rgb)
    } else {
        culori::clamp_gamut(&culori::to_gamut(&parsed, Mode::Rgb), Mode::Rgb)
    };
    let z = |v: Option<f64>| v.unwrap_or(0.0);
    Ok(Some([
        z(rgb.c[0]),
        z(rgb.c[1]),
        z(rgb.c[2]),
        parsed.alpha.unwrap_or(1.0),
    ]))
}

/// Port of `parseCSSNumber` (`packages/scene-graph/src/css/values.ts:14`).
pub fn parse_css_number(value: Option<String>) -> Result<Option<f64>, String> {
    Ok(css_number(value.as_deref()))
}

/// Port of `parseCSSColor` (`packages/scene-graph/src/css/values.ts:36`).
pub fn parse_css_color(
    value: Option<String>,
    profile: Option<String>,
) -> Result<Option<Value>, String> {
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return Ok(Some(Value::Null));
    };
    let p3 = profile.as_deref() == Some("display-p3");
    Ok(Some(match try_parse_color(js_trim(&value), p3)? {
        Some([r, g, b, a]) if a > 0.0 => color_json(r, g, b, a),
        _ => Value::Null,
    }))
}

/// Port of `splitCSSValue` (`packages/scene-graph/src/css/values.ts:46`).
pub fn split_css_value(value: String) -> Result<Vec<String>, String> {
    Ok(vp::parse(&vp::units(&value))
        .iter()
        .filter(|n| n.kind != Kind::Space && n.kind != Kind::Comment)
        .map(|n| s16(&vp::stringify(std::slice::from_ref(n))))
        .collect())
}

/// `cssLayers`: the layers of a value list split at top-level commas, spaces and comments dropped.
fn css_layers(nodes: &[Node]) -> Vec<Vec<&Node>> {
    let mut layers = Vec::new();
    let mut current = Vec::new();
    for node in nodes {
        if node.kind == Kind::Div && node.value == [u16::from(b',')] {
            layers.push(std::mem::take(&mut current));
        } else if node.kind != Kind::Space && node.kind != Kind::Comment {
            current.push(node);
        }
    }
    layers.push(current);
    layers
}

/// `cssDimension`.
fn css_dimension(node: Option<&Node>) -> Option<(f64, String)> {
    let node = node.filter(|n| n.kind == Kind::Word)?;
    let (number, unit) = vp::unit(&node.value)?;
    let value = vp::number(&number);
    value.is_finite().then(|| (value, lower16(&unit)))
}

// ---------------------------------------------------------------------------------------------
// layout.ts and layout/keywords.ts

fn alignment_keyword(value: Option<&str>) -> Option<String> {
    let value = value.filter(|v| !v.is_empty())?;
    let nodes: Vec<Node> = vp::parse(&vp::units(value))
        .into_iter()
        .filter(|n| n.kind != Kind::Space)
        .collect();
    if nodes.iter().any(|n| n.kind != Kind::Word) {
        return None;
    }
    let mut words: Vec<String> = nodes.iter().map(|n| lower16(&n.value)).collect();
    if words.first().is_some_and(|w| w == "safe" || w == "unsafe") {
        words.remove(0);
    }
    if words.first().is_some_and(|w| w == "first") && words.get(1).is_some_and(|w| w == "baseline")
    {
        words.remove(0);
    }
    if words.len() == 1 { words.pop() } else { None }
}

fn keyword(value: &str) -> String {
    js_trim(&value.to_lowercase()).to_string()
}

fn position(name: &str) -> Option<&'static str> {
    match name {
        "start" | "flex-start" => Some("MIN"),
        "center" => Some("CENTER"),
        "end" | "flex-end" => Some("MAX"),
        _ => None,
    }
}

fn counter_axis_align(value: &str) -> Option<&'static str> {
    match keyword(value).as_str() {
        "stretch" => Some("STRETCH"),
        "baseline" => Some("BASELINE"),
        name => position(name),
    }
}

/// Port of `parseCSSFlexDirection` (`packages/scene-graph/src/css/layout.ts:28`).
pub fn parse_css_flex_direction(value: Option<String>) -> Result<Option<String>, String> {
    let kw = alignment_keyword(value.as_deref());
    Ok(match kw.as_deref() {
        Some("row") => Some("HORIZONTAL".into()),
        Some("column") => Some("VERTICAL".into()),
        _ => None,
    })
}

/// Port of `parseCSSJustifyContent` (`packages/scene-graph/src/css/layout.ts:37`).
pub fn parse_css_justify_content(value: Option<String>) -> Result<Option<String>, String> {
    let Some(kw) = alignment_keyword(value.as_deref()) else {
        return Ok(None);
    };
    Ok(match kw.as_str() {
        "between" | "around" => None,
        "normal" => Some("MIN".into()),
        _ => match keyword(&kw).as_str() {
            "space-between" | "between" => Some("SPACE_BETWEEN".into()),
            "space-around" | "around" => Some("SPACE_AROUND".into()),
            name => position(name).map(String::from),
        },
    })
}

/// Port of `parseCSSAlignItems` (`packages/scene-graph/src/css/layout.ts:44`).
pub fn parse_css_align_items(value: Option<String>) -> Result<Option<String>, String> {
    let Some(kw) = alignment_keyword(value.as_deref()) else {
        return Ok(None);
    };
    Ok(if kw == "normal" {
        Some("STRETCH".into())
    } else {
        counter_axis_align(&kw).map(String::from)
    })
}

/// Port of `parseCSSAlignSelf` (`packages/scene-graph/src/css/layout.ts:50`).
pub fn parse_css_align_self(value: Option<String>) -> Result<Option<String>, String> {
    let Some(kw) = alignment_keyword(value.as_deref()) else {
        return Ok(None);
    };
    Ok(if kw == "normal" {
        Some("STRETCH".into())
    } else if keyword(&kw) == "auto" {
        Some("AUTO".into())
    } else {
        counter_axis_align(&kw).map(String::from)
    })
}

// ---------------------------------------------------------------------------------------------
// grid.ts

fn track(sizing: &str, value: f64) -> Value {
    json!({ "sizing": sizing, "value": js::number(value) })
}

fn word_track(word: &[u16]) -> Value {
    if let Some((number, unit)) = vp::unit(word)
        && lower16(&unit) == "fr"
    {
        let n = vp::number(&number);
        return track("FR", if n == 0.0 || n.is_nan() { 1.0 } else { n });
    }
    match css_number(Some(&s16(word))) {
        Some(pixels) => track("FIXED", pixels),
        None => track("AUTO", 0.0),
    }
}

fn function_tracks(node: &Node) -> Vec<Value> {
    let mut args: Vec<Vec<&Node>> = vec![Vec::new()];
    for child in &node.nodes {
        if child.kind == Kind::Div && child.value == [u16::from(b',')] {
            args.push(Vec::new());
        } else if let Some(last) = args.last_mut() {
            last.push(child);
        }
    }
    let empty = Vec::new();
    let second = args.get(1).unwrap_or(&empty);
    match lower16(&node.value).as_str() {
        "repeat" => {
            let count = args[0]
                .iter()
                .find(|c| c.kind == Kind::Word)
                .map_or(f64::NAN, |c| js_to_number(&s16(&c.value)));
            if count.fract() != 0.0 || !count.is_finite() || count < 1.0 {
                return vec![track("AUTO", 0.0)];
            }
            let rest: Vec<&Node> = args.iter().skip(1).flatten().copied().collect();
            let tracks = tracks_of(&rest);
            let times = count.min(100.0) as usize;
            (0..times).flat_map(|_| tracks.clone()).collect()
        }
        "minmax" => tracks_of(second),
        _ => vec![track("AUTO", 0.0)],
    }
}

fn tracks_of(nodes: &[&Node]) -> Vec<Value> {
    nodes
        .iter()
        .flat_map(|node| match node.kind {
            Kind::Word => vec![word_track(&node.value)],
            Kind::Function => function_tracks(node),
            _ => Vec::new(),
        })
        .collect()
}

/// Port of `parseCSSGridTracks` (`packages/scene-graph/src/css/grid.ts:68`).
pub fn parse_css_grid_tracks(value: String) -> Result<Vec<Value>, String> {
    let nodes = vp::parse(&vp::units(&value));
    Ok(tracks_of(&nodes.iter().collect::<Vec<_>>()))
}

// ---------------------------------------------------------------------------------------------
// text.ts

fn decode_css_escapes(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        i += 1;
        let hex_len = chars[i..]
            .iter()
            .take(6)
            .take_while(|c| c.is_ascii_hexdigit())
            .count();
        if hex_len > 0 {
            let hex: String = chars[i..i + hex_len].iter().collect();
            i += hex_len;
            if chars.get(i) == Some(&'\r') && chars.get(i + 1) == Some(&'\n') {
                i += 2;
            } else if matches!(chars.get(i), Some(' ' | '\t' | '\n' | '\r' | '\u{0C}')) {
                i += 1;
            }
            let cp = u32::from_str_radix(&hex, 16).unwrap_or(0);
            out.push(if cp == 0 {
                '\u{FFFD}'
            } else {
                char::from_u32(cp).unwrap_or('\u{FFFD}')
            });
        } else if chars.get(i) == Some(&'\r') && chars.get(i + 1) == Some(&'\n') {
            i += 2;
        } else if matches!(chars.get(i), Some('\n' | '\r' | '\u{0C}')) {
            i += 1;
        } else if let Some(&c) = chars.get(i) {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn unescaped_index_of(text: &[u16], stop: u16, from: usize) -> usize {
    let mut index = from;
    while index < text.len() && text[index] != stop {
        index += if text[index] == u16::from(b'\\') {
            2
        } else {
            1
        };
    }
    index
}

fn slice16(text: &[u16], start: usize, end: usize) -> String {
    let end = end.min(text.len());
    if start >= end {
        String::new()
    } else {
        s16(&text[start..end])
    }
}

fn font_family(value: Option<&str>) -> Option<String> {
    let text = value?.trim_start_matches(js_ws);
    if text.is_empty() {
        return None;
    }
    let units = vp::units(text);
    let quote = units[0];
    if quote == u16::from(b'"') || quote == u16::from(b'\'') {
        let decoded = decode_css_escapes(&slice16(&units, 1, unescaped_index_of(&units, quote, 1)));
        return (!decoded.is_empty()).then_some(decoded);
    }
    let words = decode_css_escapes(&slice16(
        &units,
        0,
        unescaped_index_of(&units, u16::from(b','), 0),
    ));
    let joined = js_trim(&words)
        .split(js_ws)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    // `replace(/\s+/gu, ' ')` on a trimmed string: runs inside collapse to one space.
    (!joined.is_empty()).then_some(joined)
}

/// Port of `parseCSSFontFamily` (`packages/scene-graph/src/css/text.ts:38`).
pub fn parse_css_font_family(value: Option<String>) -> Result<Option<String>, String> {
    Ok(font_family(value.as_deref()))
}

fn is_css_identifier(word: &str) -> bool {
    let rest = if let Some(r) = word.strip_prefix("--") {
        r
    } else {
        let w = word.strip_prefix('-').unwrap_or(word);
        let mut it = w.chars();
        match it.next() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' || c >= '\u{80}' => it.as_str(),
            _ => return false,
        }
    };
    rest.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c >= '\u{80}')
}

/// Port of `formatCSSFontFamily` (`packages/scene-graph/src/css/text.ts:72`).
pub fn format_css_font_family(family: String) -> Result<String, String> {
    let keyword = matches!(
        family.to_lowercase().as_str(),
        "inherit" | "initial" | "unset" | "revert" | "revert-layer" | "default"
    );
    if family.split(' ').all(is_css_identifier) && !keyword {
        return Ok(family);
    }
    let mut out = String::from("'");
    for c in family.chars() {
        match c {
            '\0' => out.push('\u{FFFD}'),
            '\'' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => out.push_str(&format!("\\{:x} ", c as u32)),
            c => out.push(c),
        }
    }
    out.push('\'');
    Ok(out)
}

/// Port of `parseCSSFontFamilies` (`packages/scene-graph/src/css/text.ts:89`).
pub fn parse_css_font_families(value: Option<String>) -> Result<Vec<String>, String> {
    let Some(text) = value.as_deref().map(js_trim).filter(|t| !t.is_empty()) else {
        return Ok(Vec::new());
    };
    let mut families: Vec<Vec<u16>> = Vec::new();
    let mut current: Vec<Node> = Vec::new();
    for node in vp::parse(&vp::units(text)) {
        if node.kind == Kind::Div && node.value == [u16::from(b',')] {
            families.push(vp::stringify(&current));
            current.clear();
        } else {
            current.push(node);
        }
    }
    families.push(vp::stringify(&current));
    Ok(families
        .iter()
        .filter_map(|f| font_family(Some(&s16(f))))
        .collect())
}

/// Port of `isGenericFontFamily` (`packages/scene-graph/src/css/text.ts:129`).
pub fn is_generic_font_family(family: String) -> Result<bool, String> {
    Ok(matches!(
        js_trim(&family).to_lowercase().as_str(),
        "serif"
            | "sans-serif"
            | "monospace"
            | "cursive"
            | "fantasy"
            | "system-ui"
            | "ui-serif"
            | "ui-sans-serif"
            | "ui-monospace"
            | "ui-rounded"
            | "-apple-system"
            | "blinkmacsystemfont"
            | "math"
            | "emoji"
            | "fangsong"
    ))
}

/// Port of `genericFontFamilyClass` (`packages/scene-graph/src/css/text.ts:166`).
pub fn generic_font_family_class(family: String) -> Result<Option<String>, String> {
    Ok(match js_trim(&family).to_lowercase().as_str() {
        "sans-serif" | "ui-sans-serif" | "system-ui" | "-apple-system" | "blinkmacsystemfont" => {
            Some("sans-serif")
        }
        "serif" | "ui-serif" => Some("serif"),
        "monospace" | "ui-monospace" => Some("monospace"),
        _ => None,
    }
    .map(String::from))
}

fn text_dimension(value: &str) -> Option<(f64, String)> {
    let (number, unit) = vp::unit(&vp::units(value))?;
    let n = vp::number(&number);
    n.is_finite().then(|| (n, lower16(&unit)))
}

/// Port of `parseCSSLineHeight` (`packages/scene-graph/src/css/text.ts:183`).
pub fn parse_css_line_height(value: Option<String>) -> Result<Option<Value>, String> {
    let Some(trimmed) = value.as_deref().map(js_trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    if trimmed == "normal" {
        return Ok(Some(Value::Null));
    }
    match text_dimension(trimmed) {
        Some((n, u)) if u.is_empty() || u == "em" => {
            return Ok(Some(length_json(n * 100.0, "PERCENT")));
        }
        Some((n, u)) if u == "%" => return Ok(Some(length_json(n, "PERCENT"))),
        _ => {}
    }
    Ok(css_number(Some(trimmed)).map(|p| length_json(p, "PIXELS")))
}

/// Port of `parseCSSLetterSpacing` (`packages/scene-graph/src/css/text.ts:198`).
pub fn parse_css_letter_spacing(value: Option<String>) -> Result<Option<Value>, String> {
    let Some(trimmed) = value.as_deref().map(js_trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    if trimmed == "normal" {
        return Ok(Some(length_json(0.0, "PIXELS")));
    }
    if let Some((n, u)) = text_dimension(trimmed)
        && u == "em"
    {
        return Ok(Some(length_json(n * 100.0, "PERCENT")));
    }
    Ok(css_number(Some(trimmed)).map(|p| length_json(p, "PIXELS")))
}

/// Port of `parseCSSBackgroundImages` (`packages/scene-graph/src/css/gradient.ts:417`).
pub fn parse_css_background_images(
    value: Option<String>,
    width: f64,
    height: f64,
) -> Result<Vec<Value>, String> {
    gradient::background_images(value.as_deref(), width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_as_js_number_does() {
        assert_eq!(js_to_number("0x10"), 16.0);
        assert_eq!(js_to_number(" 3 "), 3.0);
        assert!(js_to_number("inf").is_nan());
        assert!(js_to_number("3px").is_nan());
        assert_eq!(js_to_number(""), 0.0);
    }

    #[test]
    fn escapes_decode() {
        assert_eq!(decode_css_escapes(r"\41 b\\"), "Ab\\");
        assert_eq!(decode_css_escapes("a\\"), "a");
    }

    #[test]
    fn hex_colors_parse() {
        assert_eq!(
            try_parse_color("#ff0000", false),
            Ok(Some([1.0, 0.0, 0.0, 1.0]))
        );
    }

    #[test]
    fn wide_colors_fit_the_profile() {
        // Values from tryParseColor('color(display-p3 1 0 0)') under Node (V8).
        assert_eq!(
            try_parse_color("color(display-p3 1 0 0)", false),
            Ok(Some([
                0.999_999_999_999_999_4,
                0.043_490_927_705_857_99,
                0.045_346_205_655_026_28,
                1.0
            ]))
        );
        assert_eq!(
            try_parse_color("color(display-p3 1 0 0)", true),
            Ok(Some([1.0, 0.0, 0.0, 1.0]))
        );
        assert_eq!(try_parse_color("rgb(1e999 0 0)", false), Ok(None));
        // The `color(--x …)` profiles parse now; xyb lands inside sRGB once fitted.
        let xyb = try_parse_color("color(--xyb 0.1 0 0)", false)
            .unwrap()
            .unwrap();
        assert!(xyb.iter().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn displayable_colors_clamp() {
        assert_eq!(
            parse_displayable_color("rgb(300 -20 0 / 50%)"),
            Ok(Some([1.0, 0.0, 0.0, 0.5]))
        );
        assert_eq!(parse_displayable_color("nope"), Ok(None));
    }
}
