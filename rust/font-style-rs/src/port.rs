//! The Rust port of `packages/scene-graph/src/font-style.ts`.
//!
//! After `normalizeFontStyleName` a style holds only `[a-z0-9]`, so the weight and width regexes
//! become plain ASCII scans. `\s` is JavaScript's whitespace set, not Rust's `char::is_whitespace`.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::js;

const FONT_WEIGHT_NAMES: [(f64, &str); 9] = [
    (100.0, "Thin"),
    (200.0, "ExtraLight"),
    (300.0, "Light"),
    (400.0, "Regular"),
    (500.0, "Medium"),
    (600.0, "SemiBold"),
    (700.0, "Bold"),
    (800.0, "ExtraBold"),
    (900.0, "Black"),
];

const FONT_WEIGHT_ALIASES: [(f64, &[&str]); 9] = [
    (100.0, &["thin", "hairline", "extrathin", "ultrathin"]),
    (200.0, &["extralight", "ultralight"]),
    (300.0, &["light"]),
    (400.0, &["regular", "normal", "book", "roman", "plain"]),
    (500.0, &["medium"]),
    (600.0, &["semibold", "demibold"]),
    (700.0, &["bold"]),
    (800.0, &["extrabold", "ultrabold"]),
    (900.0, &["black", "heavy"]),
];

const FONT_WIDTH_NAMES: [&str; 19] = [
    "ultracondensed",
    "ultracompressed",
    "extracompressed",
    "extracondensed",
    "compressed",
    "condensed",
    "narrow",
    "semicompressed",
    "semicondensed",
    "demicondensed",
    "semiexpanded",
    "semiextended",
    "expanded",
    "extended",
    "wide",
    "extraexpanded",
    "extraextended",
    "ultraexpanded",
    "ultraextended",
];

/// JavaScript's `\s`: WhiteSpace and LineTerminator.
fn is_js_space(c: char) -> bool {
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

/// The byte range of the first match of an alternation, trying `names` in order at each position.
fn find_first(text: &str, names: &[&str]) -> Option<(usize, usize)> {
    (0..=text.len())
        .filter(|&i| text.is_char_boundary(i))
        .find_map(|i| {
            names
                .iter()
                .find(|name| text[i..].starts_with(*name))
                .map(|name| (i, i + name.len()))
        })
}

fn replace_first(text: &str, names: &[&str]) -> String {
    match find_first(text, names) {
        Some((start, end)) => format!("{}{}", &text[..start], &text[end..]),
        None => text.to_string(),
    }
}

fn normalize_font_style_name(style: &str) -> String {
    replace_first(&style.to_lowercase(), &["italic", "oblique"])
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

/// `FONT_WIDTH_NAME`: the names longest first, ties in their listed order.
fn width_names() -> Vec<&'static str> {
    let mut names = FONT_WIDTH_NAMES.to_vec();
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    names
}

fn weight_of_style_name(name: &str) -> f64 {
    let bytes = name.as_bytes();
    let numeric = (0..bytes.len().saturating_sub(2)).find(|&i| {
        matches!(bytes[i], b'1'..=b'9')
            && bytes[i + 1] == b'0'
            && bytes[i + 2] == b'0'
            && (i == 0 || !bytes[i - 1].is_ascii_digit())
            && bytes.get(i + 3).is_none_or(|b| !b.is_ascii_digit())
    });
    if let Some(i) = numeric {
        return f64::from(bytes[i] - b'0') * 100.0;
    }
    FONT_WEIGHT_ALIASES
        .iter()
        .find(|(_, names)| names.contains(&name))
        .map_or(400.0, |(weight, _)| *weight)
}

/// `/(?:italic|oblique)/iu`: no non-ASCII letter folds onto these letters.
fn names_italic(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    lower.contains("italic") || lower.contains("oblique")
}

fn parse(style: &str) -> (f64, bool) {
    let normalized = normalize_font_style_name(style);
    let weight = weight_of_style_name(&replace_first(&normalized, &width_names()));
    (weight, names_italic(style))
}

fn weight_label(weight: f64) -> &'static str {
    let rounded = js::math_round(weight / 100.0) * 100.0;
    FONT_WEIGHT_NAMES
        .iter()
        .find(|(w, _)| *w == rounded)
        .map_or("Regular", |(_, label)| label)
}

fn load_key(weight: f64, italic: bool) -> String {
    let label = weight_label(weight);
    if italic {
        format!("{label} Italic")
    } else {
        label.to_string()
    }
}

fn standard_name(weight: f64, italic: bool) -> String {
    let label = weight_label(weight);
    match (italic, label) {
        (false, _) => label.to_string(),
        (true, "Regular") => "Italic".to_string(),
        (true, _) => format!("{label} Italic"),
    }
}

fn spelling(style: &str) -> String {
    style
        .to_lowercase()
        .chars()
        .filter(|&c| !is_js_space(c))
        .collect()
}

/// Whether `style` spells the weight's load key or its standard name.
fn spells_weight(style: &str, weight: f64, italic: bool) -> bool {
    let spelled = spelling(style);
    [load_key(weight, italic), standard_name(weight, italic)]
        .iter()
        .any(|name| spelling(name) == spelled)
}

/// Port of `parseFontStyle` (`packages/scene-graph/src/font-style.ts:82`).
pub fn parse_font_style(style: Option<String>) -> Result<Value, String> {
    let (weight, italic) = parse(style.as_deref().unwrap_or(""));
    Ok(json!({ "weight": js::number(weight), "italic": italic }))
}

/// Port of `namesWidth` (`packages/scene-graph/src/font-style.ts:91`).
pub fn names_width(style: String) -> Result<bool, String> {
    Ok(find_first(&normalize_font_style_name(&style), &width_names()).is_some())
}

/// Port of `styleToWeight` (`packages/scene-graph/src/font-style.ts:95`).
pub fn style_to_weight(style: Option<String>) -> Result<f64, String> {
    Ok(parse(style.as_deref().unwrap_or("")).0)
}

/// Port of `normalizeFontFamily` (`packages/scene-graph/src/font-style.ts:99`): drops a final
/// `\s+(Variable|\d+(?:pt|px|em))`, matched without case.
pub fn normalize_font_family(family: String) -> Result<String, String> {
    let lower = family.to_ascii_lowercase();
    let token_start = if lower.ends_with("variable") {
        Some(family.len() - "variable".len())
    } else if ["pt", "px", "em"].iter().any(|unit| lower.ends_with(unit)) {
        let digits_end = family.len() - 2;
        let digits_start = family[..digits_end].trim_end_matches(|c: char| c.is_ascii_digit());
        (digits_start.len() < digits_end).then_some(digits_start.len())
    } else {
        None
    };
    let Some(token_start) = token_start else {
        return Ok(family);
    };
    let head = family[..token_start].trim_end_matches(is_js_space);
    if head.len() == token_start {
        return Ok(family);
    }
    Ok(head.to_string())
}

/// Port of `faceLoadKey` (`packages/scene-graph/src/font-style.ts:103`).
pub fn face_load_key(weight: f64, italic: Option<bool>) -> Result<String, String> {
    Ok(load_key(weight, italic.unwrap_or(false)))
}

/// Port of `standardStyleName` (`packages/scene-graph/src/font-style.ts:113`).
pub fn standard_style_name(weight: f64, italic: Option<bool>) -> Result<String, String> {
    Ok(standard_name(weight, italic.unwrap_or(false)))
}

/// Port of `styleSpelling` (`packages/scene-graph/src/font-style.ts:120`).
pub fn style_spelling(style: String) -> Result<String, String> {
    Ok(spelling(&style))
}

/// Port of `namesWeight` (`packages/scene-graph/src/font-style.ts:128`).
pub fn names_weight(style: String) -> Result<bool, String> {
    let (weight, italic) = parse(&style);
    Ok(spells_weight(&style, weight, italic))
}

/// JavaScript truthiness of a received value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        other if js::is_undefined(other) => false,
        other => js::as_number(other).is_none_or(|n| n != 0.0 && !n.is_nan()),
    }
}

/// `ToNumber` for the values a caller can pass as `fontWeight`.
fn to_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::String(s)) => {
            let trimmed = s.trim_matches(is_js_space);
            let lower = trimmed.to_ascii_lowercase();
            if trimmed.is_empty() {
                0.0
            } else if lower.contains("inf") || lower.contains("nan") {
                match trimmed {
                    "Infinity" | "+Infinity" => f64::INFINITY,
                    "-Infinity" => f64::NEG_INFINITY,
                    _ => f64::NAN,
                }
            } else {
                trimmed.parse().unwrap_or(f64::NAN)
            }
        }
        Some(other) => js::as_number(other).unwrap_or(f64::NAN),
    }
}

/// Port of `faceStyleKey` (`packages/scene-graph/src/font-style.ts:149`).
pub fn face_style_key(arg0: Value) -> Result<String, String> {
    if arg0.is_null() || js::is_undefined(&arg0) {
        let what = if arg0.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot destructure property 'fontWeight' of '{what}' as it is {what}."
        ));
    }
    let field = |name: &str| arg0.as_object().and_then(|o| o.get(name));
    let font_weight = to_number(field("fontWeight"));
    let italic = field("italic").is_some_and(truthy);
    let key = load_key(font_weight, italic);
    let Some(font_style) = field("fontStyle").filter(|v| truthy(v)) else {
        return Ok(key);
    };
    let Some(font_style) = font_style.as_str() else {
        return Err("TypeError: style.toLowerCase is not a function".into());
    };
    if spells_weight(font_style, font_weight, italic) {
        Ok(key)
    } else {
        Ok(font_style.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_parse_to_weight_and_slant() {
        assert_eq!(style_to_weight(Some("Semi Bold Italic".into())), Ok(600.0));
        assert_eq!(style_to_weight(Some("Condensed 300".into())), Ok(300.0));
        assert_eq!(
            style_to_weight(Some("ExtraCondensed Bold".into())),
            Ok(700.0)
        );
        assert_eq!(names_width("Semi Condensed".into()), Ok(true));
        assert_eq!(names_weight("Bold Italic".into()), Ok(true));
        assert_eq!(names_weight("Book".into()), Ok(false));
    }

    #[test]
    fn families_drop_variable_and_size_suffixes() {
        assert_eq!(
            normalize_font_family("Inter Variable".into()),
            Ok("Inter".into())
        );
        assert_eq!(
            normalize_font_family("Inter  12PT".into()),
            Ok("Inter".into())
        );
        assert_eq!(
            normalize_font_family("Inter12pt".into()),
            Ok("Inter12pt".into())
        );
    }

    #[test]
    fn face_keys_round_weights() {
        assert_eq!(face_load_key(650.0, Some(true)), Ok("Bold Italic".into()));
        assert_eq!(standard_style_name(420.0, Some(true)), Ok("Italic".into()));
        let face = json!({ "fontWeight": 600, "italic": false, "fontStyle": "Semi Bold" });
        assert_eq!(face_style_key(face), Ok("SemiBold".into()));
        assert!(face_style_key(Value::Null).is_err());
    }
}
