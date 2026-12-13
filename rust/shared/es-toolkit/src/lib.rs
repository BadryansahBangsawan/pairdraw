//! es-toolkit 1.52.0 (`es-toolkit/string`): `camelCase`, with the `words` and `capitalize` it
//! is made of. Strings are UTF-16 code units, as in JavaScript, so a lone surrogate passes through.
//!
//! `words` matches `CASE_SPLIT_PATTERN` by hand:
//! `/\p{Lu}?\p{Ll}+|[0-9]+|\p{Lu}+(?!\p{Ll})|\p{Emoji_Presentation}|\p{Extended_Pictographic}|\p{L}+/gu`.
//! The class tables are Rust's Unicode data, which may be older or newer than Node's.

#![forbid(unsafe_code)]

use icu_properties::props::{EmojiPresentation, ExtendedPictographic, GeneralCategory};
use icu_properties::{CodePointMapData, CodePointSetData};

/// One code point at `at`: its value and length in units; a lone surrogate is not a letter.
fn code_point(units: &[u16], at: usize) -> (Option<u32>, usize) {
    let first = u32::from(units[at]);
    if (0xD800..0xDC00).contains(&first)
        && let Some(&second) = units.get(at + 1)
        && (0xDC00..0xE000).contains(&u32::from(second))
    {
        return (
            Some(0x10000 + ((first - 0xD800) << 10) + (u32::from(second) - 0xDC00)),
            2,
        );
    }
    if (0xD800..0xE000).contains(&first) {
        (None, 1)
    } else {
        (Some(first), 1)
    }
}

fn category(cp: Option<u32>) -> Option<GeneralCategory> {
    cp.map(|cp| CodePointMapData::<GeneralCategory>::new().get32(cp))
}

fn is_upper(cp: Option<u32>) -> bool {
    category(cp) == Some(GeneralCategory::UppercaseLetter)
}

fn is_lower(cp: Option<u32>) -> bool {
    category(cp) == Some(GeneralCategory::LowercaseLetter)
}

fn is_letter(cp: Option<u32>) -> bool {
    matches!(
        category(cp),
        Some(
            GeneralCategory::UppercaseLetter
                | GeneralCategory::LowercaseLetter
                | GeneralCategory::TitlecaseLetter
                | GeneralCategory::ModifierLetter
                | GeneralCategory::OtherLetter
        )
    )
}

/// The end of the run of code points from `at` that satisfy `test`.
fn run_end(units: &[u16], mut at: usize, test: impl Fn(Option<u32>) -> bool) -> usize {
    while at < units.len() {
        let (cp, len) = code_point(units, at);
        if !test(cp) {
            break;
        }
        at += len;
    }
    at
}

/// The end of the match at `at`, or `None` when no alternative matches there.
fn match_at(units: &[u16], at: usize) -> Option<usize> {
    let (cp, len) = code_point(units, at);
    // \p{Lu}?\p{Ll}+
    let after_upper = if is_upper(cp) { at + len } else { at };
    if after_upper < units.len() && is_lower(code_point(units, after_upper).0) {
        return Some(run_end(units, after_upper, is_lower));
    }
    // [0-9]+
    if (0x30..=0x39).contains(&units[at]) {
        return Some(run_end(units, at, |c| {
            c.is_some_and(|c| (0x30..=0x39).contains(&c))
        }));
    }
    // \p{Lu}+(?!\p{Ll})
    if is_upper(cp) {
        let end = run_end(units, at, is_upper);
        let followed_by_lower = end < units.len() && is_lower(code_point(units, end).0);
        if !followed_by_lower {
            return Some(end);
        }
        // Give back the last capital, which starts the next word.
        let mut last = at;
        let mut walk = at;
        while walk < end {
            last = walk;
            walk += code_point(units, walk).1;
        }
        if last > at {
            return Some(last);
        }
    }
    // \p{Emoji_Presentation}|\p{Extended_Pictographic}
    if let Some(c) = cp
        && (CodePointSetData::new::<EmojiPresentation>().contains32(c)
            || CodePointSetData::new::<ExtendedPictographic>().contains32(c))
    {
        return Some(at + len);
    }
    // \p{L}+
    if is_letter(cp) {
        return Some(run_end(units, at, is_letter));
    }
    None
}

/// `words(str)`: `str.match(CASE_SPLIT_PATTERN)`.
#[must_use]
pub fn words(units: &[u16]) -> Vec<Vec<u16>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < units.len() {
        match match_at(units, at) {
            Some(end) => {
                found.push(units[at..end].to_vec());
                at = end;
            }
            None => at += code_point(units, at).1,
        }
    }
    found
}

/// `str.toLowerCase()` on code units: lone surrogates stay.
fn lower(units: &[u16]) -> Vec<u16> {
    map_text(units, str::to_lowercase)
}

/// `str.toUpperCase()` on code units: lone surrogates stay.
fn upper(units: &[u16]) -> Vec<u16> {
    map_text(units, str::to_uppercase)
}

fn map_text(units: &[u16], convert: fn(&str) -> String) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.len());
    let mut run = String::new();
    let mut at = 0;
    while at < units.len() {
        let (cp, len) = code_point(units, at);
        match cp.and_then(char::from_u32) {
            Some(c) => run.push(c),
            None => {
                out.extend(convert(&run).encode_utf16());
                run.clear();
                out.extend_from_slice(&units[at..at + len]);
            }
        }
        at += len;
    }
    out.extend(convert(&run).encode_utf16());
    out
}

/// `capitalize(str)`: `str.charAt(0).toUpperCase() + str.slice(1).toLowerCase()`.
#[must_use]
pub fn capitalize(units: &[u16]) -> Vec<u16> {
    let Some((first, rest)) = units.split_first() else {
        return Vec::new();
    };
    let mut out = upper(&[*first]);
    out.extend(lower(rest));
    out
}

/// `camelCase(str)`.
#[must_use]
pub fn camel_case(units: &[u16]) -> Vec<u16> {
    let parts = words(units);
    let Some((first, rest)) = parts.split_first() else {
        return Vec::new();
    };
    let mut out = lower(first);
    for word in rest {
        out.extend(capitalize(word));
    }
    out
}

/// `upperFirst(str)`: the first character uppercased, the rest as it is.
#[must_use]
pub fn upper_first(units: &[u16]) -> Vec<u16> {
    let Some((first, rest)) = units.split_first() else {
        return Vec::new();
    };
    let mut out = upper(&[*first]);
    out.extend_from_slice(rest);
    out
}

/// `kebabCase(str)`: the words lowercased and joined with `-`.
#[must_use]
pub fn kebab_case(units: &[u16]) -> Vec<u16> {
    let mut out = Vec::new();
    for (index, word) in words(units).iter().enumerate() {
        if index > 0 {
            out.push(u16::from(b'-'));
        }
        out.extend(lower(word));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camel(text: &str) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        String::from_utf16_lossy(&camel_case(&units))
    }

    fn split(text: &str) -> Vec<String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        words(&units)
            .iter()
            .map(|w| String::from_utf16_lossy(w))
            .collect()
    }

    #[test]
    fn splits_as_the_documented_examples() {
        assert_eq!(
            split("camelCaseHTTPRequest\u{1F680}"),
            ["camel", "Case", "HTTP", "Request", "\u{1F680}"]
        );
        assert_eq!(split("Lunedì 18 Set"), ["Lunedì", "18", "Set"]);
        assert_eq!(
            split("fred, barney, & pebbles"),
            ["fred", "barney", "pebbles"]
        );
    }

    #[test]
    fn camel_cases_as_the_documented_examples() {
        assert_eq!(camel("camelCase"), "camelCase");
        assert_eq!(camel("some whitespace"), "someWhitespace");
        assert_eq!(camel("hyphen-text"), "hyphenText");
        assert_eq!(camel("HTTPRequest"), "httpRequest");
        assert_eq!(camel("Keep unicode \u{1F605}"), "keepUnicode\u{1F605}");
        assert_eq!(camel(""), "");
        assert_eq!(camel("!!"), "");
    }
}
