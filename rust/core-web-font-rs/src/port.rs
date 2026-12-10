//! The Rust port of `packages/core/src/text/web-font/`.

#![forbid(unsafe_code)]

use regex::Regex;
use std::sync::LazyLock;

/// `DEFAULT_WEB_FONT_SUBSETS` (`resolver.ts:63`).
const DEFAULT_WEB_FONT_SUBSETS: [&str; 7] = [
    "latin",
    "latin-ext",
    "vietnamese",
    "cyrillic",
    "cyrillic-ext",
    "greek",
    "greek-ext",
];

/// One script pattern from `#core/text/fallbacks` and the subsets it adds, in source order.
struct ScriptSubsets {
    pattern: &'static str,
    subsets: &'static [&'static str],
}

const SCRIPT_SUBSETS: [ScriptSubsets; 7] = [
    ScriptSubsets {
        pattern: r"\p{Script=Arabic}",
        subsets: &["arabic"],
    },
    ScriptSubsets {
        pattern: r"\p{Script=Hebrew}",
        subsets: &["hebrew"],
    },
    ScriptSubsets {
        pattern: r"\p{Script=Thai}",
        subsets: &["thai"],
    },
    ScriptSubsets {
        pattern: r"\p{Script=Devanagari}",
        subsets: &["devanagari"],
    },
    ScriptSubsets {
        pattern: r"\p{Script=Hangul}",
        subsets: &["korean"],
    },
    ScriptSubsets {
        pattern: r"[\p{Script=Hiragana}\p{Script=Katakana}]",
        subsets: &["japanese"],
    },
    ScriptSubsets {
        pattern: r"\p{Script=Han}",
        subsets: &["chinese-simplified", "chinese-traditional", "japanese"],
    },
];

static SCRIPT_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    SCRIPT_SUBSETS
        .iter()
        .filter_map(|entry| Regex::new(entry.pattern).ok())
        .collect()
});

/// Port of `normalizedCoverageText` (`packages/core/src/text/web-font/resolver.ts:73`):
/// the distinct code points, sorted by UTF-16 code units as `Array.prototype.sort` does.
pub fn normalized_coverage_text(text: String) -> Result<String, String> {
    let mut seen: Vec<char> = Vec::new();
    for c in text.chars() {
        if !seen.contains(&c) {
            seen.push(c);
        }
    }
    seen.sort_by_cached_key(|c| {
        let mut buf = [0u16; 2];
        c.encode_utf16(&mut buf).to_vec()
    });
    Ok(seen.into_iter().collect())
}

/// Port of `webFontSubsetsForText` (`packages/core/src/text/web-font/resolver.ts:77`).
pub fn web_font_subsets_for_text(text: String) -> Result<Vec<String>, String> {
    let mut subsets: Vec<String> = DEFAULT_WEB_FONT_SUBSETS
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    for (entry, pattern) in SCRIPT_SUBSETS.iter().zip(SCRIPT_PATTERNS.iter()) {
        if pattern.is_match(&text) {
            for subset in entry.subsets {
                if !subsets.iter().any(|s| s == subset) {
                    subsets.push((*subset).to_owned());
                }
            }
        }
    }
    Ok(subsets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_sorts_by_utf16_units() {
        assert_eq!(
            normalized_coverage_text("\u{FF00}b😀ab".to_owned()),
            Ok("ab😀\u{FF00}".to_owned())
        );
    }

    #[test]
    fn han_adds_japanese_once() {
        let subsets = web_font_subsets_for_text("かな漢".to_owned()).unwrap_or_default();
        assert_eq!(subsets.len(), 10);
        assert_eq!(subsets[7], "japanese");
        assert_eq!(subsets[9], "chinese-traditional");
    }
}
