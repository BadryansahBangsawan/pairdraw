//! Rust port of `packages/scene-graph/src/font-style.ts`, shared by every crate that needs it.
//!
//! After `normalizeFontStyleName` a style holds only `[a-z0-9]`, so the weight and width regexes
//! become plain ASCII scans. `\s` is JavaScript's whitespace set, not Rust's `char::is_whitespace`.

#![forbid(unsafe_code)]

/// JavaScript's `Math.round`.
pub fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x == x.trunc() {
        return x;
    }
    let floor = x.floor();
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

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
pub fn is_js_space(c: char) -> bool {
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
pub fn find_first(text: &str, names: &[&str]) -> Option<(usize, usize)> {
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

pub fn normalize_font_style_name(style: &str) -> String {
    replace_first(&style.to_lowercase(), &["italic", "oblique"])
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

/// `FONT_WIDTH_NAME`: the names longest first, ties in their listed order.
pub fn width_names() -> Vec<&'static str> {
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

pub fn parse(style: &str) -> (f64, bool) {
    let normalized = normalize_font_style_name(style);
    let weight = weight_of_style_name(&replace_first(&normalized, &width_names()));
    (weight, names_italic(style))
}

fn weight_label(weight: f64) -> &'static str {
    let rounded = math_round(weight / 100.0) * 100.0;
    FONT_WEIGHT_NAMES
        .iter()
        .find(|(w, _)| *w == rounded)
        .map_or("Regular", |(_, label)| label)
}

pub fn load_key(weight: f64, italic: bool) -> String {
    let label = weight_label(weight);
    if italic {
        format!("{label} Italic")
    } else {
        label.to_string()
    }
}

pub fn standard_name(weight: f64, italic: bool) -> String {
    let label = weight_label(weight);
    match (italic, label) {
        (false, _) => label.to_string(),
        (true, "Regular") => "Italic".to_string(),
        (true, _) => format!("{label} Italic"),
    }
}

pub fn spelling(style: &str) -> String {
    style
        .to_lowercase()
        .chars()
        .filter(|&c| !is_js_space(c))
        .collect()
}

/// Whether `style` spells the weight's load key or its standard name.
pub fn spells_weight(style: &str, weight: f64, italic: bool) -> bool {
    let spelled = spelling(style);
    [load_key(weight, italic), standard_name(weight, italic)]
        .iter()
        .any(|name| spelling(name) == spelled)
}

/// `namesWidth`.
pub fn names_width(style: &str) -> bool {
    find_first(&normalize_font_style_name(style), &width_names()).is_some()
}

/// `styleToWeight` (`undefined` is the empty string).
pub fn style_to_weight(style: &str) -> f64 {
    parse(style).0
}

/// `normalizeFontFamily`: drops a final `\s+(Variable|\d+(?:pt|px|em))`, matched without case.
pub fn normalize_font_family(family: &str) -> String {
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
        return family.to_string();
    };
    let head = family[..token_start].trim_end_matches(is_js_space);
    if head.len() == token_start {
        return family.to_string();
    }
    head.to_string()
}

/// `faceLoadKey`.
pub fn face_load_key(weight: f64, italic: bool) -> String {
    load_key(weight, italic)
}

/// `standardStyleName`.
pub fn standard_style_name(weight: f64, italic: bool) -> String {
    standard_name(weight, italic)
}

/// `styleSpelling`.
pub fn style_spelling(style: &str) -> String {
    spelling(style)
}

/// `namesWeight`.
pub fn names_weight(style: &str) -> bool {
    let (weight, italic) = parse(style);
    spells_weight(style, weight, italic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_parse_to_weight_and_slant() {
        assert_eq!(style_to_weight("Semi Bold Italic"), 600.0);
        assert_eq!(style_to_weight("Condensed 300"), 300.0);
        assert_eq!(style_to_weight("ExtraCondensed Bold"), 700.0);
        assert_eq!(parse("Bold Oblique"), (700.0, true));
        assert!(names_width("Semi Condensed"));
        assert!(names_weight("Bold Italic"));
        assert!(!names_weight("Book"));
    }

    #[test]
    fn families_drop_variable_and_size_suffixes() {
        assert_eq!(normalize_font_family("Inter Variable"), "Inter");
        assert_eq!(normalize_font_family("Inter  12PT"), "Inter");
        assert_eq!(normalize_font_family("Inter12pt"), "Inter12pt");
    }

    #[test]
    fn face_keys_round_weights() {
        assert_eq!(face_load_key(650.0, true), "Bold Italic");
        assert_eq!(standard_style_name(420.0, true), "Italic");
        assert_eq!(style_spelling("Semi Bold"), "semibold");
        assert_eq!(math_round(-0.4), -0.0);
        assert_eq!(math_round(2.5), 3.0);
    }
}
