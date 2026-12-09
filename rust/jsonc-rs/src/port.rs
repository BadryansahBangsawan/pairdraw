//! The Rust port of `packages/pen/src/jsonc.ts`.
//!
//! Every character the scanner acts on is ASCII, so it walks UTF-8 bytes and only ever slices at
//! ASCII positions. Blanked comments keep JavaScript's length: one space per UTF-16 unit.

#![forbid(unsafe_code)]

/// JavaScript's `\s` for one character.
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

/// Byte offset of `needle` at or after `from`.
fn find(text: &str, needle: &str, from: usize) -> Option<usize> {
    text.get(from..)
        .and_then(|rest| rest.find(needle))
        .map(|i| i + from)
}

/// Port of `stripJSONComments` (`packages/pen/src/jsonc.ts:7`).
pub fn strip_json_comments(text: String) -> Result<String, String> {
    if !text.contains('/') && !text.contains(',') {
        return Ok(text);
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut index = 0;
    while index < bytes.len() {
        let char = bytes[index];
        let next = bytes.get(index + 1).copied();
        let skip = if char == b'"' {
            index = string_end(bytes, index);
            None
        } else if char == b'/' && next == Some(b'/') {
            let end = find(&text, "\n", index).unwrap_or(text.len());
            Some((end, blank(&text[index..end])))
        } else if char == b'/' && next == Some(b'*') {
            let end = find(&text, "*/", index + 2).map_or(text.len(), |c| c + 2);
            Some((end, blank(&text[index..end])))
        } else if char == b',' && closes_next(&text, index + 1) {
            Some((index + 1, " ".to_owned()))
        } else {
            index += 1;
            None
        };
        if let Some((end, replacement)) = skip {
            out.push_str(&text[copied..index]);
            out.push_str(&replacement);
            copied = end;
            index = end;
        }
    }
    out.push_str(&text[copied.min(text.len())..]);
    Ok(out)
}

/// The end of the string literal opening at `start`, past its closing quote.
fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'"' => return index + 1,
            _ => index += 1,
        }
    }
    bytes.len()
}

/// Spaces in place of every UTF-16 unit of `comment` but its line breaks.
fn blank(comment: &str) -> String {
    comment
        .chars()
        .map(|c| match c {
            '\r' | '\n' => c.to_string(),
            _ => " ".repeat(c.len_utf16()),
        })
        .collect()
}

/// Whether a closing bracket or brace comes next, past whitespace and comments.
fn closes_next(text: &str, from: usize) -> bool {
    let bytes = text.as_bytes();
    let mut index = from;
    while index < bytes.len() {
        let Some(c) = text.get(index..).and_then(|rest| rest.chars().next()) else {
            return false;
        };
        if is_js_space(c) {
            index += c.len_utf8();
        } else if c == '/' && bytes.get(index + 1) == Some(&b'/') {
            match find(text, "\n", index) {
                Some(newline) => index = newline,
                None => return false,
            }
        } else if c == '/' && bytes.get(index + 1) == Some(&b'*') {
            match find(text, "*/", index + 2) {
                Some(close) => index = close + 2,
                None => return false,
            }
        } else {
            return c == '}' || c == ']';
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(s: &str) -> String {
        strip_json_comments(s.to_owned()).unwrap_or_default()
    }

    #[test]
    fn strips_comments_and_trailing_commas() {
        assert_eq!(strip("{\"a\":1}"), "{\"a\":1}");
        assert_eq!(strip("{\"a\":1, // x\n}"), "{\"a\":1      \n}");
        assert_eq!(strip("[1,/* 😀 */]"), "[1         ]");
        assert_eq!(strip("\"a//b\""), "\"a//b\"");
        assert_eq!(strip("[1,\u{FEFF}]"), "[1 \u{FEFF}]");
        assert_eq!(strip("/* open"), "       ");
    }
}
