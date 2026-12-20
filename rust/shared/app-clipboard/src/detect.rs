//! Pasted-text detection the clipboard uses: `detectCode` (`packages/core/src/io/formats/code/
//! detect.ts`), `isSVGMarkup` (`packages/core/src/io/formats/svg/metadata.ts`) and
//! `detectMermaidDiagram` (`packages/mermaid/src/detect.ts`).

use std::sync::LazyLock;

use js_value::ops::is_js_space;
use regex::Regex;

/// The most source a paste reads, in UTF-16 code units (`MAX_CODE_LENGTH`).
const MAX_CODE_LENGTH: usize = 200_000;

/// The end of a paste too long to read whole, where its closing markup still is.
const STRUCTURE_TAIL: usize = 4096;

/// A JavaScript pattern (no `u` flag) in the `regex` crate's syntax: `\s` is JavaScript's
/// whitespace, `\w` and `\b` are ASCII, and a multiline `^` becomes "the start, or a line
/// terminator". Same translation as `core-code-format/src/lib.rs`.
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
    MERMAID = r"^\s*(?:graph|flowchart)\b";
}

/// `detectCode`'s answer (`detect.ts:9`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeDetection {
    Jsx,
    Html,
    TooLarge,
}

impl CodeDetection {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jsx => "jsx",
            Self::Html => "html",
            Self::TooLarge => "too-large",
        }
    }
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

fn looks_like_code(trimmed: &str, tail: &str) -> Option<CodeDetection> {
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
        return has_component_code(trimmed).then_some(CodeDetection::Jsx);
    }
    if (fragment && trimmed.starts_with("<>")) || JSX_MARKUP.is_match(trimmed) {
        return Some(CodeDetection::Jsx);
    }
    Some(CodeDetection::Html)
}

/// Port of `detectCode` (`packages/core/src/io/formats/code/detect.ts:82`).
#[must_use]
pub fn detect_code(text: &str) -> Option<CodeDetection> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let too_large = units.len() > MAX_CODE_LENGTH;
    let limited = if too_large {
        String::from_utf16_lossy(&units[..MAX_CODE_LENGTH])
    } else {
        text.to_owned()
    };
    let trimmed = limited.trim_matches(is_js_space);
    let tail = if too_large {
        let start = units.len().saturating_sub(STRUCTURE_TAIL);
        String::from_utf16_lossy(&units[start..])
    } else {
        String::new()
    };
    let kind = if trimmed.is_empty() {
        None
    } else {
        looks_like_code(trimmed, &tail)
    }?;
    Some(if too_large {
        CodeDetection::TooLarge
    } else {
        kind
    })
}

/// `isSVGMarkup` (`packages/core/src/io/formats/svg/metadata.ts:50`): text that starts as an SVG
/// document and whose root element parses as `<svg>`.
#[must_use]
pub fn is_svg_markup(text: &str) -> bool {
    static SVG_START: LazyLock<Regex> = LazyLock::new(|| {
        const SPACE: &str = r"[\t\n\x0B\f\r \xA0\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";
        // `/^\s*(?:<\?xml[^>]*>\s*)?(?:<!--[\s\S]*?-->\s*)*(?:<!DOCTYPE[^>]*>\s*)?<svg[\s>]/i`
        // with ASCII case folding spelled out (JS `/i` without `u` folds ASCII only) and
        // `[\s\S]*?` as `(?s:.)*?`.
        let pattern = format!(
            r"^{SPACE}*(?:<\?[xX][mM][lL][^>]*>{SPACE}*)?(?:<!--(?s:.)*?-->{SPACE}*)*(?:<![dD][oO][cC][tT][yY][pP][eE][^>]*>{SPACE}*)?<[sS][vV][gG][{SPACE}>]",
        );
        Regex::new(&pattern).unwrap_or_else(|e| unreachable!("{e}"))
    });
    if !SVG_START.is_match(text) {
        return false;
    }
    let markup = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let Ok(doc) = xmldom::parse_from_string(markup) else {
        return false;
    };
    doc.document_element()
        .and_then(|id| doc.element(id))
        .is_some_and(|root| root.local_name == "svg")
}

/// `detectMermaidDiagram` (`packages/mermaid/src/detect.ts:12`): the kind of Mermaid diagram the
/// text holds, by its first keyword after front matter, directives and comments.
#[must_use]
pub fn detect_mermaid_diagram(text: &str) -> Option<&'static str> {
    let prepared = mermaid::prepare_source(text);
    MERMAID.is_match(&prepared.code).then_some("flowchart")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_code_kinds() {
        assert_eq!(
            detect_code("<div class=\"a\">x</div>"),
            Some(CodeDetection::Html)
        );
        assert_eq!(
            detect_code("<div className=\"a\">x</div>"),
            Some(CodeDetection::Jsx)
        );
        assert_eq!(detect_code("prose"), None);
        let huge = format!("<div class=\"p-4\">{}</div>", "x".repeat(210_000));
        assert_eq!(detect_code(&huge), Some(CodeDetection::TooLarge));
        let prose = "x".repeat(210_000);
        assert_eq!(detect_code(&prose), None);
    }

    #[test]
    fn detects_svg_markup() {
        assert!(is_svg_markup(
            "<svg viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg>"
        ));
        assert!(is_svg_markup("<?xml version=\"1.0\"?><svg></svg>"));
        assert!(is_svg_markup("<!-- note --><svg ></svg>"));
        assert!(!is_svg_markup("<div><svg></svg></div>"));
        assert!(!is_svg_markup("<svg/>"));
        assert!(!is_svg_markup("<svg"));
    }

    #[test]
    fn detects_mermaid() {
        assert_eq!(detect_mermaid_diagram("graph TD\nA-->B"), Some("flowchart"));
        assert_eq!(
            detect_mermaid_diagram("---\ntitle: x\n---\nflowchart LR\nA-->B"),
            Some("flowchart")
        );
        assert_eq!(detect_mermaid_diagram("sequenceDiagram\nA->>B: hi"), None);
    }
}
