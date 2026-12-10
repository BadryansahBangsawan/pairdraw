//! `stripJSONComments` (`packages/pen/src/jsonc.ts`) on UTF-16 code units, as JavaScript strings
//! hold text: blanked comments keep one space per unit, and lone surrogates pass through.

/// JavaScript's `\s` for one UTF-16 unit.
fn is_js_space(unit: u16) -> bool {
    matches!(
        unit,
        0x09..=0x0D
            | 0x20
            | 0xA0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
            | 0xFEFF
    )
}

const CR: u16 = b'\r' as u16;
const LF: u16 = b'\n' as u16;
const SPACE: u16 = b' ' as u16;
const QUOTE: u16 = b'"' as u16;
const SLASH: u16 = b'/' as u16;
const STAR: u16 = b'*' as u16;
const COMMA: u16 = b',' as u16;
const BACKSLASH: u16 = b'\\' as u16;

/// `text.indexOf(needle, from)`.
fn index_of(text: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if from > text.len() {
        return None;
    }
    text[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + from)
}

/// `stripJSONComments(text)` (jsonc.ts:7).
pub fn strip_json_comments(text: &[u16]) -> Vec<u16> {
    if !text.contains(&SLASH) && !text.contains(&COMMA) {
        return text.to_vec();
    }
    let mut out = Vec::with_capacity(text.len());
    let mut copied = 0;
    let mut index = 0;
    while index < text.len() {
        let unit = text[index];
        let next = text.get(index + 1).copied();
        let skip = if unit == QUOTE {
            index = string_end(text, index);
            None
        } else if unit == SLASH && next == Some(SLASH) {
            let end = index_of(text, &[LF], index).unwrap_or(text.len());
            Some((end, blank(&text[index..end])))
        } else if unit == SLASH && next == Some(STAR) {
            let end = index_of(text, &[STAR, SLASH], index + 2).map_or(text.len(), |at| at + 2);
            Some((end, blank(&text[index..end])))
        } else if unit == COMMA && closes_next(text, index + 1) {
            Some((index + 1, vec![SPACE]))
        } else {
            index += 1;
            None
        };
        if let Some((end, replacement)) = skip {
            out.extend_from_slice(&text[copied..index]);
            out.extend(replacement);
            copied = end;
            index = end;
        }
    }
    out.extend_from_slice(&text[copied.min(text.len())..]);
    out
}

/// `stringEnd(text, start)`: past the closing quote of the literal opening at `start`.
fn string_end(text: &[u16], start: usize) -> usize {
    let mut index = start + 1;
    while index < text.len() {
        match text[index] {
            BACKSLASH => index += 2,
            QUOTE => return index + 1,
            _ => index += 1,
        }
    }
    text.len()
}

/// `blank(comment)`: a space for every unit but line breaks.
fn blank(comment: &[u16]) -> Vec<u16> {
    comment
        .iter()
        .map(|&unit| {
            if unit == CR || unit == LF {
                unit
            } else {
                SPACE
            }
        })
        .collect()
}

/// `closesNext(text, from)`: whether `}` or `]` comes next, past whitespace and comments.
fn closes_next(text: &[u16], from: usize) -> bool {
    let mut index = from;
    while index < text.len() {
        let unit = text[index];
        let next = text.get(index + 1).copied();
        if is_js_space(unit) {
            index += 1;
        } else if unit == SLASH && next == Some(SLASH) {
            match index_of(text, &[LF], index) {
                Some(newline) => index = newline,
                None => return false,
            }
        } else if unit == SLASH && next == Some(STAR) {
            match index_of(text, &[STAR, SLASH], index + 2) {
                Some(close) => index = close + 2,
                None => return false,
            }
        } else {
            return unit == u16::from(b'}') || unit == u16::from(b']');
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(text: &str) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        String::from_utf16_lossy(&strip_json_comments(&units))
    }

    #[test]
    fn strips_comments_and_trailing_commas() {
        assert_eq!(strip("{\"a\":1}"), "{\"a\":1}");
        assert_eq!(strip("{\"a\":1, // x\n}"), "{\"a\":1      \n}");
        assert_eq!(strip("[1,/* 😀 */]"), "[1         ]");
        assert_eq!(strip("\"a//b\""), "\"a//b\"");
        assert_eq!(strip("[1,\u{FEFF}]"), "[1 \u{FEFF}]");
        assert_eq!(strip("/* open"), "       ");
        assert_eq!(strip("\"a\\"), "\"a\\");
    }
}
