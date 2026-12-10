//! culori's legacy color regexes, with JavaScript's `\s` and ASCII `\d` spelled out.

use regex::{Captures, Regex};
use std::sync::LazyLock;

/// JavaScript's `\s`.
const S: &str = r"[\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";
const NUM: &str = r"([+-]?[0-9]*\.?[0-9]+(?:[eE][+-]?[0-9]+)?)";

/// A built-in pattern; every one here compiles, and one that did not would match nothing.
fn re(pattern: &str) -> Option<Regex> {
    Regex::new(pattern).ok()
}

/// `pattern.exec(text)`.
pub fn captures<'t>(pattern: &LazyLock<Option<Regex>>, text: &'t str) -> Option<Captures<'t>> {
    pattern.as_ref()?.captures(text)
}

fn per() -> String {
    format!("{NUM}%")
}

fn num_per() -> String {
    format!("(?:{NUM}%|{NUM})")
}

fn comma() -> String {
    format!("{S}*,{S}*")
}

pub static HEX: LazyLock<Option<Regex>> =
    LazyLock::new(|| re(r"^#?([0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{4}|[0-9a-fA-F]{3})$"));

pub static HSL_OLD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let hue = format!("(?:{NUM}(deg|grad|rad|turn)|{NUM})");
    let (c, p, np) = (comma(), per(), num_per());
    re(&format!(
        r"^hsla?\({S}*{hue}{c}{p}{c}{p}{S}*(?:,{S}*{np}{S}*)?\)$"
    ))
});

pub static RGB_NUM_OLD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let (c, np) = (comma(), num_per());
    re(&format!(
        r"^rgba?\({S}*{NUM}{c}{NUM}{c}{NUM}{S}*(?:,{S}*{np}{S}*)?\)$"
    ))
});

pub static RGB_PER_OLD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let (c, p, np) = (comma(), per(), num_per());
    re(&format!(
        r"^rgba?\({S}*{p}{c}{p}{c}{p}{S}*(?:,{S}*{np}{S}*)?\)$"
    ))
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_compiles() {
        for pattern in [&HEX, &HSL_OLD, &RGB_NUM_OLD, &RGB_PER_OLD] {
            assert!(pattern.is_some());
        }
    }
}
