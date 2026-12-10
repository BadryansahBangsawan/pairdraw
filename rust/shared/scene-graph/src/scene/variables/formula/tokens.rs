//! `formula/tokens.ts`: the tokenizer the parser and the editor share, over UTF-16 code units.
//! The patterns are matched by hand; `\p{L}` and `\p{N}` read Unicode general categories, and a
//! lone surrogate is a code point of neither.

use icu_properties::CodePointMapData;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};

use super::signatures::{call_operator, is_keyword};
use crate::scene::variables::text::js_space;
use crate::types::JsString;

/// `FormulaTokenKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Number,
    String,
    Color,
    Reference,
    Name,
    Function,
    Keyword,
    Bool,
    Operator,
    Paren,
    Comma,
    Invalid,
}

impl TokenKind {
    pub fn as_str(self) -> &'static str {
        match self {
            TokenKind::Number => "number",
            TokenKind::String => "string",
            TokenKind::Color => "color",
            TokenKind::Reference => "reference",
            TokenKind::Name => "name",
            TokenKind::Function => "function",
            TokenKind::Keyword => "keyword",
            TokenKind::Bool => "bool",
            TokenKind::Operator => "operator",
            TokenKind::Paren => "paren",
            TokenKind::Comma => "comma",
            TokenKind::Invalid => "invalid",
        }
    }
}

/// `FormulaToken`: `from` and `to` count UTF-16 code units.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub text: Vec<u16>,
    pub from: usize,
    pub to: usize,
}

/// The code point at `at` and its length in units; a lone surrogate stands for itself.
fn code_point(source: &[u16], at: usize) -> Option<(u32, usize)> {
    let unit = *source.get(at)?;
    if (0xd800..0xdc00).contains(&unit)
        && let Some(low) = source.get(at + 1).filter(|u| (0xdc00..0xe000).contains(*u))
    {
        let cp = 0x10000 + ((u32::from(unit) - 0xd800) << 10) + (u32::from(*low) - 0xdc00);
        return Some((cp, 2));
    }
    Some((u32::from(unit), 1))
}

fn in_group(cp: u32, group: GeneralCategoryGroup) -> bool {
    if (0xd800..0xe000).contains(&cp) {
        return false;
    }
    group.contains(CodePointMapData::<GeneralCategory>::new().get32(cp))
}

/// `[\p{L}_$]`.
fn word_start(cp: u32) -> bool {
    cp == u32::from('_') || cp == u32::from('$') || in_group(cp, GeneralCategoryGroup::Letter)
}

/// `[\p{L}\p{N}_$]`.
fn word_part(cp: u32) -> bool {
    word_start(cp) || in_group(cp, GeneralCategoryGroup::Number)
}

fn digit(source: &[u16], at: usize) -> bool {
    source.get(at).is_some_and(|u| (0x30..=0x39).contains(u))
}

fn digits(source: &[u16], mut at: usize) -> usize {
    while digit(source, at) {
        at += 1;
    }
    at
}

/// `NUMBER`: the length matched at `at`.
fn number_at(source: &[u16], at: usize) -> Option<usize> {
    let dot = u16::from(b'.');
    let mut end = if digit(source, at) {
        let end = digits(source, at);
        if source.get(end) == Some(&dot) {
            digits(source, end + 1)
        } else {
            end
        }
    } else if source.get(at) == Some(&dot) && digit(source, at + 1) {
        digits(source, at + 1)
    } else {
        return None;
    };
    if source
        .get(end)
        .is_some_and(|u| *u == u16::from(b'e') || *u == u16::from(b'E'))
    {
        let mut exp = end + 1;
        if source
            .get(exp)
            .is_some_and(|u| *u == u16::from(b'+') || *u == u16::from(b'-'))
        {
            exp += 1;
        }
        if digit(source, exp) {
            end = digits(source, exp);
        }
    }
    Some(end - at)
}

fn hex(source: &[u16], at: usize) -> bool {
    source
        .get(at)
        .is_some_and(|u| char::from_u32(u32::from(*u)).is_some_and(|c| c.is_ascii_hexdigit()))
}

/// `COLOR`: `#` and eight or six hex digits not followed by a word character.
fn color_at(source: &[u16], at: usize) -> Option<usize> {
    if source.get(at) != Some(&u16::from(b'#')) {
        return None;
    }
    let run = (1..=8).take_while(|i| hex(source, at + i)).count();
    let free = |end: usize| code_point(source, end).is_none_or(|(cp, _)| !word_part(cp));
    if run >= 8 && free(at + 9) {
        return Some(9);
    }
    if run >= 6 && free(at + 7) {
        return Some(7);
    }
    None
}

fn word_at(source: &[u16], at: usize) -> Option<usize> {
    let (cp, len) = code_point(source, at)?;
    if !word_start(cp) {
        return None;
    }
    let mut end = at + len;
    while let Some((cp, len)) = code_point(source, end) {
        if !word_part(cp) {
            break;
        }
        end += len;
    }
    Some(end - at)
}

fn operator_at(source: &[u16], at: usize) -> Option<usize> {
    let a = char::from_u32(u32::from(*source.get(at)?))?;
    let b = source
        .get(at + 1)
        .and_then(|u| char::from_u32(u32::from(*u)));
    match (a, b) {
        ('<' | '>' | '=' | '!', Some('=')) | ('&', Some('&')) | ('|', Some('|')) => Some(2),
        ('-' | '+' | '*' | '/' | '<' | '>' | '!', _) => Some(1),
        _ => None,
    }
}

/// `stringEnd(source, at)`.
fn string_end(source: &[u16], at: usize) -> usize {
    let mut index = at + 1;
    while index < source.len() {
        if source[index] == u16::from(b'\\') {
            index += 1;
        } else if source[index] == u16::from(b'"') {
            return index + 1;
        }
        index += 1;
    }
    source.len()
}

/// `referenceEnd(source, at)`.
fn reference_end(source: &[u16], at: usize) -> usize {
    for (index, &unit) in source.iter().enumerate().skip(at + 1) {
        if unit == u16::from(b'}') {
            return index + 1;
        }
        if unit == u16::from(b'{') {
            return index;
        }
    }
    source.len()
}

/// `wordKind(word)`.
fn word_kind(word: &[u16]) -> TokenKind {
    if is_keyword(word) {
        return TokenKind::Keyword;
    }
    if call_operator(word).is_some() {
        return TokenKind::Function;
    }
    let lower: Option<String> = word
        .iter()
        .map(|u| {
            char::from_u32(u32::from(*u))
                .filter(char::is_ascii)
                .map(|c| c.to_ascii_lowercase())
        })
        .collect();
    if matches!(lower.as_deref(), Some("true" | "false")) {
        TokenKind::Bool
    } else {
        TokenKind::Name
    }
}

/// `readFormulaToken(source, at)`; `at` must not be whitespace.
pub fn read_token(source: &[u16], at: usize) -> Token {
    let token = |kind: TokenKind, length: usize| {
        let to = (at + length).min(source.len());
        Token {
            kind,
            text: source[at.min(to)..to].to_vec(),
            from: at,
            to: at + length,
        }
    };
    let unit = source.get(at).copied().unwrap_or(0);
    match char::from_u32(u32::from(unit)) {
        Some('{') => return token(TokenKind::Reference, reference_end(source, at) - at),
        Some('"') => return token(TokenKind::String, string_end(source, at) - at),
        Some('(' | ')') => return token(TokenKind::Paren, 1),
        Some(',') => return token(TokenKind::Comma, 1),
        _ => {}
    }
    if let Some(length) = color_at(source, at) {
        return token(TokenKind::Color, length);
    }
    if let Some(length) = number_at(source, at) {
        return token(TokenKind::Number, length);
    }
    if let Some(length) = word_at(source, at) {
        return token(word_kind(&source[at..at + length]), length);
    }
    match operator_at(source, at) {
        Some(length) => token(TokenKind::Operator, length),
        None => token(TokenKind::Invalid, 1),
    }
}

/// `formulaTokens(source)`.
pub fn tokens(source: &[u16]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < source.len() {
        if js_space(source[at]) {
            while at < source.len() && js_space(source[at]) {
                at += 1;
            }
            continue;
        }
        let token = read_token(source, at);
        at = token.to;
        out.push(token);
    }
    out
}

/// `formulaTokenName(token)`: a reference's name without braces or surrounding spaces.
pub fn token_name(token: &Token) -> JsString {
    if token.kind != TokenKind::Reference {
        return JsString(token.text.clone());
    }
    let text = &token.text;
    let end = if text.last() == Some(&u16::from(b'}')) {
        text.len() - 1
    } else {
        text.len()
    };
    let inner = text.get(1..end).unwrap_or(&[]);
    let start = inner
        .iter()
        .position(|u| !js_space(*u))
        .unwrap_or(inner.len());
    let stop = inner
        .iter()
        .rposition(|u| !js_space(*u))
        .map_or(start, |e| e + 1);
    JsString(inner[start..stop.max(start)].to_vec())
}
