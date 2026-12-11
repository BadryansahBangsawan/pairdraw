//! A CSS Syntax tokenizer over UTF-16 code units, as css-tree 3.2.1's tokenizer splits the
//! subset `readCustomProperties` and `parseFeatureCondition` read: comments, names, strings,
//! numbers, blocks and delimiters, with css-tree's token boundaries (offsets are UTF-16 indices,
//! like css-tree's positions in a JavaScript string).

#![forbid(unsafe_code)]

/// The CSS text, one UTF-16 code unit per element.
pub(crate) type Units = [u16];

/// The token kind. `Delim` carries the delimiter code point; css-tree keeps its delimiter tokens
/// one per character, and the readers only test the character.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Whitespace,
    Comment,
    Ident,
    Function,
    AtKeyword,
    Hash,
    Str,
    Url,
    Number,
    Percentage,
    Dimension,
    Delim(u16),
    Colon,
    Semicolon,
    Comma,
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Cdo,
    Cdc,
}

/// One token: its kind and its `[start, end)` offsets in UTF-16 units.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

/// `text` as UTF-16 code units.
pub(crate) fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// A slice of code units as text; the slices are token-bounded, so they are valid UTF-16.
pub(crate) fn text(units: &[u16]) -> String {
    String::from_utf16(units).unwrap_or_default()
}

/// CSS whitespace: tab, LF, FF, CR and space (CSS Syntax §3.3).
pub(crate) fn is_css_whitespace(unit: u16) -> bool {
    matches!(unit, 0x0009 | 0x000a | 0x000c | 0x000d | 0x0020)
}

/// JavaScript's `\s`: what `String.prototype.trim` and `/\s+/` remove.
pub(crate) fn is_js_whitespace(unit: u16) -> bool {
    matches!(
        unit,
        0x0009 | 0x000a | 0x000b | 0x000c | 0x000d | 0x0020 | 0x00a0 | 0x1680 | 0x2000
            ..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff
    )
}

fn is_ascii_letter(unit: u16) -> bool {
    matches!(unit, 0x0041..=0x005a | 0x0061..=0x007a)
}

fn is_ascii_digit(unit: u16) -> bool {
    matches!(unit, 0x0030..=0x0039)
}

fn is_ascii_hexdigit(unit: u16) -> bool {
    matches!(unit, 0x0030..=0x0039 | 0x0041..=0x0046 | 0x0061..=0x0066)
}

fn is_name_start(unit: u16) -> bool {
    is_ascii_letter(unit) || unit == 0x005f || unit >= 0x0080
}

fn is_name(unit: u16) -> bool {
    is_name_start(unit) || is_ascii_digit(unit) || unit == 0x002d
}

fn is_valid_escape(at: &Units, index: usize) -> bool {
    at.get(index) == Some(&0x005c)
        && at
            .get(index + 1)
            .is_some_and(|unit| !matches!(unit, 0x000a | 0x000c | 0x000d))
}

fn would_start_ident(at: &Units, index: usize) -> bool {
    match at.get(index).copied() {
        Some(0x002d) => match at.get(index + 1).copied() {
            Some(unit) if is_name_start(unit) || unit == 0x002d => true,
            _ => is_valid_escape(at, index + 1),
        },
        Some(unit) if is_name_start(unit) => true,
        _ => is_valid_escape(at, index),
    }
}

fn would_start_number(at: &Units, index: usize) -> bool {
    match at.get(index).copied() {
        Some(unit) if is_ascii_digit(unit) => true,
        Some(0x002e) => at.get(index + 1).is_some_and(|unit| is_ascii_digit(*unit)),
        Some(0x002b | 0x002d) => match at.get(index + 1).copied() {
            Some(unit) if is_ascii_digit(unit) => true,
            Some(0x002e) => at.get(index + 2).is_some_and(|unit| is_ascii_digit(*unit)),
            _ => false,
        },
        _ => false,
    }
}

/// The end of a name whose next code unit is `index` (CSS Syntax "consume a name").
fn consume_name(at: &Units, mut index: usize) -> usize {
    while let Some(unit) = at.get(index).copied() {
        if is_name(unit) {
            index += 1;
        } else if is_valid_escape(at, index) {
            index = consume_escape(at, index);
        } else {
            break;
        }
    }
    index
}

/// The end of the escape starting at `index` (the `\`).
fn consume_escape(at: &Units, index: usize) -> usize {
    let mut i = index + 1;
    if at.get(i).is_some_and(|unit| is_ascii_hexdigit(*unit)) {
        let mut digits = 0;
        while digits < 6 && at.get(i).is_some_and(|unit| is_ascii_hexdigit(*unit)) {
            i += 1;
            digits += 1;
        }
        // One whitespace after the digits belongs to the escape.
        if at.get(i).is_some_and(|unit| is_css_whitespace(*unit)) {
            if at.get(i) == Some(&0x000d) && at.get(i + 1) == Some(&0x000a) {
                i += 2;
            } else {
                i += 1;
            }
        }
        i
    } else {
        (i + 1).min(at.len())
    }
}

/// The end of a number whose next code unit is `index` (CSS Syntax "consume a number").
pub(crate) fn consume_number(at: &Units, mut index: usize) -> usize {
    if matches!(at.get(index), Some(0x002b | 0x002d)) {
        index += 1;
    }
    while at.get(index).is_some_and(|unit| is_ascii_digit(*unit)) {
        index += 1;
    }
    if at.get(index) == Some(&0x002e) && at.get(index + 1).is_some_and(|unit| is_ascii_digit(*unit))
    {
        index += 1;
        while at.get(index).is_some_and(|unit| is_ascii_digit(*unit)) {
            index += 1;
        }
    }
    if matches!(at.get(index), Some(0x0065 | 0x0045)) {
        let mut exponent = index + 1;
        if matches!(at.get(exponent), Some(0x002b | 0x002d)) {
            exponent += 1;
        }
        if at.get(exponent).is_some_and(|unit| is_ascii_digit(*unit)) {
            index = exponent;
            while at.get(index).is_some_and(|unit| is_ascii_digit(*unit)) {
                index += 1;
            }
        }
    }
    index
}

fn eq_ascii_ci(units: &[u16], ascii: &[u8]) -> bool {
    units.len() == ascii.len()
        && units.iter().zip(ascii).all(|(unit, byte)| {
            u8::try_from(*unit).is_ok_and(|unit| unit.eq_ignore_ascii_case(byte))
        })
}

/// The end of the string token starting at `index`. An unescaped newline ends a bad-string
/// token before it (CSS Syntax "consume a string token"), so an unterminated string does not run
/// to the end of the source.
fn consume_string(at: &Units, index: usize) -> usize {
    let quote = at[index];
    let mut i = index + 1;
    while let Some(unit) = at.get(i).copied() {
        match unit {
            0x005c => {
                i += 1;
                if at.get(i) == Some(&0x000d) {
                    i += if at.get(i + 1) == Some(&0x000a) { 2 } else { 1 };
                } else if at.get(i).is_some() {
                    i += 1;
                }
            }
            0x000a | 0x000c | 0x000d => return i,
            unit if unit == quote => return i + 1,
            _ => i += 1,
        }
    }
    at.len()
}

/// The end of a URL token's body: to `)` or the end.
fn consume_url(at: &Units, mut index: usize) -> usize {
    while let Some(unit) = at.get(index).copied() {
        match unit {
            0x0029 => return index + 1,
            0x005c => {
                index += 1;
                if at.get(index).is_some() {
                    index += 1;
                }
            }
            _ => index += 1,
        }
    }
    at.len()
}

fn starts_with(at: &Units, index: usize, needle: &[u16]) -> bool {
    at.get(index..index + needle.len()) == Some(needle)
}

/// CSS Syntax tokenization, as css-tree splits the input.
pub(crate) fn tokenize(at: &[u16]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < at.len() {
        let start = i;
        let kind = match at[i] {
            unit if is_css_whitespace(unit) => {
                i += 1;
                while at.get(i).is_some_and(|unit| is_css_whitespace(*unit)) {
                    i += 1;
                }
                Kind::Whitespace
            }
            0x002f if at.get(i + 1) == Some(&0x002a) => {
                i += 2;
                let mut closed = false;
                while i + 1 < at.len() {
                    if at[i] == 0x002a && at[i + 1] == 0x002f {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    i = at.len();
                }
                Kind::Comment
            }
            0x0022 | 0x0027 => {
                i = consume_string(at, i);
                Kind::Str
            }
            0x0023 => {
                if at.get(i + 1).is_some_and(|unit| is_name(*unit)) || is_valid_escape(at, i + 1) {
                    i = consume_name(at, i + 1);
                    Kind::Hash
                } else {
                    i += 1;
                    Kind::Delim(0x0023)
                }
            }
            0x0040 => {
                if would_start_ident(at, i + 1) {
                    i = consume_name(at, i + 1);
                    Kind::AtKeyword
                } else {
                    i += 1;
                    Kind::Delim(0x0040)
                }
            }
            0x003c if starts_with(at, i, &[0x003c, 0x0021, 0x002d, 0x002d]) => {
                i += 4;
                Kind::Cdo
            }
            0x002d if starts_with(at, i, &[0x002d, 0x002d, 0x003e]) => {
                i += 3;
                Kind::Cdc
            }
            _ if would_start_number(at, i) => {
                i = consume_number(at, i);
                if at.get(i) == Some(&0x0025) {
                    i += 1;
                    Kind::Percentage
                } else if would_start_ident(at, i) {
                    i = consume_name(at, i);
                    Kind::Dimension
                } else {
                    Kind::Number
                }
            }
            _ if would_start_ident(at, i) => {
                let name_end = consume_name(at, i);
                if at.get(name_end) == Some(&0x0028) {
                    if eq_ascii_ci(&at[i..name_end], b"url") {
                        let mut next = name_end + 1;
                        while at.get(next).is_some_and(|unit| is_css_whitespace(*unit)) {
                            next += 1;
                        }
                        if matches!(at.get(next), Some(0x0022 | 0x0027)) {
                            i = name_end + 1;
                            Kind::Function
                        } else {
                            i = consume_url(at, name_end + 1);
                            Kind::Url
                        }
                    } else {
                        i = name_end + 1;
                        Kind::Function
                    }
                } else {
                    i = name_end;
                    Kind::Ident
                }
            }
            0x003a => {
                i += 1;
                Kind::Colon
            }
            0x003b => {
                i += 1;
                Kind::Semicolon
            }
            0x002c => {
                i += 1;
                Kind::Comma
            }
            0x007b => {
                i += 1;
                Kind::LBrace
            }
            0x007d => {
                i += 1;
                Kind::RBrace
            }
            0x0028 => {
                i += 1;
                Kind::LParen
            }
            0x0029 => {
                i += 1;
                Kind::RParen
            }
            0x005b => {
                i += 1;
                Kind::LBracket
            }
            0x005d => {
                i += 1;
                Kind::RBracket
            }
            unit => {
                i += 1;
                Kind::Delim(unit)
            }
        };
        out.push(Token {
            kind,
            start,
            end: i,
        });
    }
    out
}

/// css-tree's `utils/string.js` `decode`: the value a string token stands for.
pub(crate) fn decode_string(raw: &[u16]) -> String {
    let len = raw.len();
    let first = raw.first().copied();
    let start = usize::from(matches!(first, Some(0x0022 | 0x0027)));
    let end = if start == 1 && len > 1 && raw.last().copied() == first {
        len.saturating_sub(2)
    } else {
        len.saturating_sub(1)
    };
    let mut decoded: Vec<u16> = Vec::new();
    let mut i = start;
    while i <= end && i < len {
        let unit = raw[i];
        if unit == 0x005c {
            if i == end {
                if i != len - 1 {
                    decoded.extend_from_slice(&raw[i + 1..]);
                }
                break;
            }
            i += 1;
            let escaped = raw.get(i).copied().unwrap_or(0);
            if !matches!(escaped, 0x000a | 0x000c | 0x000d) {
                let escape_end = consume_escape(raw, i - 1);
                decode_escaped(&raw[i..escape_end], &mut decoded);
                i = escape_end;
                continue;
            }
            if escaped == 0x000d && raw.get(i + 1) == Some(&0x000a) {
                i += 1;
            }
        } else {
            decoded.push(unit);
        }
        i += 1;
    }
    text(&decoded)
}

fn decode_escaped(digits: &[u16], out: &mut Vec<u16>) {
    if digits.first().is_some_and(|unit| is_ascii_hexdigit(*unit)) {
        let mut value: u32 = 0;
        for unit in digits.iter().copied().take(6) {
            if !is_ascii_hexdigit(unit) {
                break;
            }
            let digit = match unit {
                0x0030..=0x0039 => unit - 0x0030,
                0x0041..=0x0046 => unit - 0x0037,
                _ => unit - 0x0057,
            };
            value = value * 16 + u32::from(digit);
        }
        let code = if value == 0 || value > 0x10ffff || (0xd800..=0xdfff).contains(&value) {
            0xfffd
        } else {
            value
        };
        if let Some(ch) = char::from_u32(code) {
            let mut buffer = [0u16; 2];
            out.extend_from_slice(ch.encode_utf16(&mut buffer));
        }
    } else {
        out.extend_from_slice(digits);
    }
}
