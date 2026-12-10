//! The Rust port of `packages/core/src/io/formats/code/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use js_value::ops::is_js_space;
use regex::Regex;
use serde_json::json;

/// The most source a paste reads, in UTF-16 code units (`MAX_CODE_LENGTH`).
const MAX_CODE_LENGTH: usize = 200_000;

/// A JavaScript pattern (no `u` flag) in the `regex` crate's syntax: `\s` is JavaScript's
/// whitespace, `\w` and `\b` are ASCII, and a multiline `^` (always followed by `\s*` here, which
/// takes line terminators too) becomes "the start, or a line terminator".
fn js_regex(pattern: &str) -> Regex {
    const SPACE: &str = r"[\t\n\x0B\f\r \xA0\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";
    let (start, rest) = match pattern.strip_prefix('^') {
        Some(rest) => (r"(?:\A|[\n\r\x{2028}\x{2029}])", rest),
        None => ("", pattern),
    };
    let translated = start.to_string()
        + &rest
            .replace(r"\s", SPACE)
            .replace(r"\w", "A-Za-z0-9_")
            .replace(r"\b", r"(?-u:\b)");
    Regex::new(&translated).unwrap_or_else(|e| unreachable!("pattern {pattern}: {e}"))
}

macro_rules! patterns {
    ($($name:ident = $pattern:expr;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| js_regex($pattern));)*
    };
}

// `\w` is written bare inside classes below (`[\w.:-]`), so it expands to class contents.
patterns! {
    ELEMENT = r"<[A-Za-z][\w.:-]*(?:\s[^<>]*)?/?>";
    CLOSING = r"</[A-Za-z][\w.:-]*\s*>";
    SELF_CLOSING = r"<[A-Za-z][\w.:-]*(?:\s[^<>]*)?/>";
    JSX_MARKUP = r"\bclassName\s*=|\{[^<>\n]*=>|\b(?:export\s+(?:default|function|const)\b|function\s+[A-Z_a-z][\w]*\s*\()";
    IMPORT_STATEMENT = r#"^\s*import\s+(?:['"]|(?:type\s+)?(?:[A-Za-z_$][\w$]*|\*\s+as\s+[A-Za-z_$][\w$]*|\{[^}]*\})(?:\s*,\s*(?:\*\s+as\s+[A-Za-z_$][\w$]*|\{[^}]*\}))?\s+from\s+['"])"#;
    EXPORT_STATEMENT = r"^\s*export\s+(?:default\b|async\s+function\b|function\b|const\b|let\b|var\b|class\b|type\b|interface\b|\{|\*)";
    FUNCTION_DECLARATION = r"^\s*(?:async\s+)?function\s+[A-Za-z_$][\w$]*\s*(?:<[^>\n]*>\s*)?\((?:[^()]|\([^()]*\))*\)\s*(?::[^{\n]*)?\{";
    CLASS_DECLARATION = r"^\s*class\s+[A-Za-z_$][\w$]*\s+extends\b";
    VARIABLE_DECLARATION = r"^\s*(?:const|let|var)\s+[A-Za-z_$][\w$]*\s*(?:=|:)";
    RETURN_MARKUP = r"^\s*return\s*(?:\(\s*)?<";
    RETURN = r"\breturn\b";
    ARROW_MARKUP = r"=>\s*(?:\(\s*)?<";
}

fn has_fragment(trimmed: &str, tail: &str) -> bool {
    let Some(open) = trimmed.find("<>") else {
        return false;
    };
    trimmed[open + 2..].contains("</>") || tail.contains("</>")
}

fn has_component_code(trimmed: &str) -> bool {
    if IMPORT_STATEMENT.is_match(trimmed)
        || EXPORT_STATEMENT.is_match(trimmed)
        || FUNCTION_DECLARATION.is_match(trimmed)
        || RETURN_MARKUP.is_match(trimmed)
    {
        return true;
    }
    (VARIABLE_DECLARATION.is_match(trimmed) || CLASS_DECLARATION.is_match(trimmed))
        && (ARROW_MARKUP.is_match(trimmed) || RETURN.is_match(trimmed))
}

fn looks_like_code(trimmed: &str, tail: &str) -> Option<&'static str> {
    if !ELEMENT.is_match(trimmed) {
        return None;
    }
    let fragment = has_fragment(trimmed, tail);
    if !CLOSING.is_match(trimmed)
        && !SELF_CLOSING.is_match(trimmed)
        && !fragment
        && !CLOSING.is_match(tail)
    {
        return None;
    }
    if !trimmed.starts_with('<') {
        return has_component_code(trimmed).then_some("jsx");
    }
    if (fragment && trimmed.starts_with("<>")) || JSX_MARKUP.is_match(trimmed) {
        return Some("jsx");
    }
    Some("html")
}

/// Port of `detectCodeText` (`packages/core/src/io/formats/code/detect.ts:95`).
pub fn detect_code_text(text: String) -> Result<Option<String>, String> {
    // Lengths and slices count UTF-16 code units. A cut through a surrogate pair leaves a lone
    // surrogate, which no pattern here treats differently from U+FFFD.
    let units: Vec<u16> = text.encode_utf16().collect();
    let too_large = units.len() > MAX_CODE_LENGTH;
    if too_large {
        // `detectCode` answers `too-large` for any code past the limit (its 4096-unit tail only
        // decides between that and null), and this export turns `too-large` into null.
        return Ok(None);
    }
    let trimmed = text.trim_matches(is_js_space);
    if trimmed.is_empty() {
        return Ok(None);
    }
    Ok(looks_like_code(trimmed, "").map(str::to_string))
}

/// `/^\s*@import\b.*$/gm` replaced by nothing: each match runs from a line start over
/// whitespace (line breaks included) to the end of an `@import` line.
fn drop_imports(part: &str, dropped: &mut f64) -> String {
    let terminator = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    let chars: Vec<char> = part.chars().collect();
    let mut out = String::with_capacity(part.len());
    let mut pos = 0;
    while pos < chars.len() {
        let line_start = pos == 0 || terminator(chars[pos - 1]);
        let mut at = pos;
        while line_start && at < chars.len() && is_js_space(chars[at]) {
            at += 1;
        }
        let word = "@import"
            .chars()
            .enumerate()
            .all(|(n, c)| chars.get(at + n) == Some(&c));
        let boundary = !chars
            .get(at + 7)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_');
        if line_start && word && boundary {
            *dropped += 1.0;
            pos = at + 7;
            while pos < chars.len() && !terminator(chars[pos]) {
                pos += 1;
            }
        } else {
            out.push(chars[pos]);
            pos += 1;
        }
    }
    out
}

/// Port of `codeStylesheet` (`packages/core/src/io/formats/code/stylesheet.ts:13`).
pub fn code_stylesheet(parts: Vec<Option<String>>) -> Result<serde_json::Value, String> {
    let mut imports_dropped = 0.0;
    let kept: Vec<String> = parts
        .iter()
        .flatten()
        .filter(|part| !part.trim_matches(is_js_space).is_empty())
        .map(|part| drop_imports(part, &mut imports_dropped))
        .collect();
    Ok(json!({ "css": kept.join("\n"), "importsDropped": imports_dropped }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_markup_kinds() {
        let detect = |s: &str| detect_code_text(s.into());
        assert_eq!(detect("<div class=\"a\">x</div>"), Ok(Some("html".into())));
        assert_eq!(
            detect("<div className=\"a\">x</div>"),
            Ok(Some("jsx".into()))
        );
        assert_eq!(
            detect("const A = () => <div>hi</div>"),
            Ok(Some("jsx".into()))
        );
        assert_eq!(detect("text <b>bold</b> text"), Ok(None));
        assert_eq!(detect("plain"), Ok(None));
    }

    #[test]
    fn drops_imports() {
        assert_eq!(
            code_stylesheet(vec![
                Some("\n  @import a;\nb{}".into()),
                None,
                Some("@importx".into())
            ]),
            Ok(json!({ "css": "\nb{}\n@importx", "importsDropped": 1.0 }))
        );
    }
}
