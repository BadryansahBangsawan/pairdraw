//! The Rust port of `packages/core/src/text/web-font/`.

#![forbid(unsafe_code)]

use crate::script_unicode::SCRIPTS;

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
    subsets: &'static [&'static str],
}

const SCRIPT_SUBSETS: [ScriptSubsets; 7] = [
    ScriptSubsets {
        subsets: &["arabic"],
    },
    ScriptSubsets {
        subsets: &["hebrew"],
    },
    ScriptSubsets { subsets: &["thai"] },
    ScriptSubsets {
        subsets: &["devanagari"],
    },
    ScriptSubsets {
        subsets: &["korean"],
    },
    ScriptSubsets {
        subsets: &["japanese"],
    },
    ScriptSubsets {
        subsets: &["chinese-simplified", "chinese-traditional", "japanese"],
    },
];

/// Whether `text` holds a code point of the script set, as V8's `test` does.
fn matches_script(text: &str, ranges: &[(u32, u32)]) -> bool {
    text.chars().any(|c| {
        let cp = u32::from(c);
        ranges
            .iter()
            .any(|(start, end)| (*start..=*end).contains(&cp))
    })
}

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
    for (entry, ranges) in SCRIPT_SUBSETS.iter().zip(SCRIPTS.iter()) {
        if matches_script(&text, ranges) {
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
