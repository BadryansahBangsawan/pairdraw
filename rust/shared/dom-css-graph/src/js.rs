//! JS string and number helpers the CSS readers share: `String.prototype.trim` and `\s`,
//! `toLowerCase` and `Number(text)`.

/// A JS `\s` character (also what `trim` strips).
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `text.trim()`.
pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `Number(text)`.
pub fn number(text: &str) -> f64 {
    let units: Vec<u16> = text.encode_utf16().collect();
    js_value::ops::string_to_number(&units)
}

/// `text.split(/\s+/)[0]` of trimmed text: the first run of non-space characters.
pub fn first_word(text: &str) -> &str {
    text.split(is_space).next().unwrap_or_default()
}

/// A run of one or more ASCII digits and nothing else (`/^\d+$/`).
pub fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}
