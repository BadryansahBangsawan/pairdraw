//! Tokenizer for XPath 3.1: names (with `Q{uri}` braced names), numbers, strings that double
//! their quote, variables, symbols, and nested `(: ... :)` comments.

use super::Failure;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NumKind {
    Integer,
    Decimal,
    Double,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tok {
    Name(String),
    BracedName { ns: String, local: String },
    Str(String),
    Num(f64, NumKind),
    Var(String),
    Sym(&'static str),
}

impl Tok {
    pub fn name(&self) -> Option<&str> {
        match self {
            Tok::Name(name) => Some(name),
            _ => None,
        }
    }

    pub fn is_sym(&self, sym: &str) -> bool {
        matches!(self, Tok::Sym(found) if *found == sym)
    }
}

fn is_name_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '\u{B7}' | '\u{203F}' | '\u{2040}')
}

/// A name continues across a single colon (`p:local`); `::` is an axis separator, not a QName.
fn scan_name(chars: &[char], mut at: usize) -> usize {
    while chars.get(at).is_some_and(|c| is_name_char(*c)) {
        at += 1;
    }
    if chars.get(at) == Some(&':')
        && chars.get(at + 1) != Some(&':')
        && chars.get(at + 1).is_some_and(|c| is_name_start(*c))
    {
        at += 1;
        while chars.get(at).is_some_and(|c| is_name_char(*c)) {
            at += 1;
        }
    }
    at
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// Strips nested comments and returns the same text with their spans replaced by spaces (so
/// positions in error messages still line up with the source).
pub(crate) fn strip_comments(source: &str) -> QRes<String> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '(' && chars.get(at + 1) == Some(&':') {
            let mut depth = 1_usize;
            out.push(' ');
            out.push(' ');
            at += 2;
            while at < chars.len() && depth > 0 {
                if chars[at] == '(' && chars.get(at + 1) == Some(&':') {
                    depth += 1;
                    out.push(' ');
                    out.push(' ');
                    at += 2;
                } else if chars[at] == ':' && chars.get(at + 1) == Some(&')') {
                    depth -= 1;
                    out.push(' ');
                    out.push(' ');
                    at += 2;
                } else {
                    out.push(chars[at]);
                    at += 1;
                }
            }
            if depth > 0 {
                return Err(Failure::Syntax);
            }
        } else {
            out.push(chars[at]);
            at += 1;
        }
    }
    Ok(out)
}

/// Whether `text` is only XML whitespace.
pub(crate) fn blank(text: &str) -> bool {
    text.chars().all(is_space)
}

pub(crate) fn lex(source: &str) -> QRes<Vec<Tok>> {
    let cleaned = strip_comments(source)?;
    let chars: Vec<char> = cleaned.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if is_space(c) {
            at += 1;
            continue;
        }
        if c == '"' || c == '\'' {
            let quote = c;
            let mut text = String::new();
            at += 1;
            loop {
                match chars.get(at) {
                    None => return Err(Failure::Syntax),
                    Some(&found) if found == quote => {
                        if chars.get(at + 1) == Some(&quote) {
                            text.push(quote);
                            at += 2;
                        } else {
                            at += 1;
                            break;
                        }
                    }
                    Some(&other) => {
                        text.push(other);
                        at += 1;
                    }
                }
            }
            tokens.push(Tok::Str(text));
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && chars.get(at + 1).is_some_and(char::is_ascii_digit)) {
            let start = at;
            let mut kind = NumKind::Integer;
            while chars.get(at).is_some_and(char::is_ascii_digit) {
                at += 1;
            }
            if chars.get(at) == Some(&'.') {
                kind = NumKind::Decimal;
                at += 1;
                while chars.get(at).is_some_and(char::is_ascii_digit) {
                    at += 1;
                }
            }
            if matches!(chars.get(at), Some('e' | 'E')) {
                let mut probe = at + 1;
                if matches!(chars.get(probe), Some('+' | '-')) {
                    probe += 1;
                }
                if chars.get(probe).is_some_and(char::is_ascii_digit) {
                    kind = NumKind::Double;
                    at = probe;
                    while chars.get(at).is_some_and(char::is_ascii_digit) {
                        at += 1;
                    }
                }
            }
            let text: String = chars[start..at].iter().collect();
            let Ok(value) = text.parse::<f64>() else {
                return Err(Failure::Syntax);
            };
            tokens.push(Tok::Num(value, kind));
            if chars.get(at).is_some_and(|c| is_name_start(*c)) {
                return Err(Failure::Syntax);
            }
            continue;
        }
        if c == 'Q' && chars.get(at + 1) == Some(&'{') {
            let mut end = at + 2;
            while end < chars.len() && chars[end] != '}' {
                end += 1;
            }
            if chars.get(end) != Some(&'}') {
                return Err(Failure::Syntax);
            }
            let ns: String = chars[at + 2..end].iter().collect();
            if ns.contains(['{', '}']) {
                return Err(Failure::Syntax);
            }
            let local_start = end + 1;
            if !chars.get(local_start).is_some_and(|c| is_name_start(*c)) {
                return Err(Failure::Syntax);
            }
            let local_end = scan_name(&chars, local_start);
            tokens.push(Tok::BracedName {
                ns,
                local: chars[local_start..local_end].iter().collect(),
            });
            at = local_end;
            continue;
        }
        if is_name_start(c) {
            let end = scan_name(&chars, at);
            tokens.push(Tok::Name(chars[at..end].iter().collect()));
            at = end;
            continue;
        }
        if c == '$' {
            let start = at + 1;
            if !chars.get(start).is_some_and(|c| is_name_start(*c)) {
                return Err(Failure::Syntax);
            }
            let end = scan_name(&chars, start);
            tokens.push(Tok::Var(chars[start..end].iter().collect()));
            at = end;
            continue;
        }
        let two: String = chars[at..(at + 2).min(chars.len())].iter().collect();
        let two_sym = match two.as_str() {
            "::" => Some("::"),
            ":=" => Some(":="),
            "//" => Some("//"),
            ".." => Some(".."),
            "!=" => Some("!="),
            "<=" => Some("<="),
            ">=" => Some(">="),
            "<<" => Some("<<"),
            ">>" => Some(">>"),
            "=>" => Some("=>"),
            "||" => Some("||"),
            "?*" => Some("?*"),
            _ => None,
        };
        if let Some(sym) = two_sym {
            tokens.push(Tok::Sym(sym));
            at += 2;
            continue;
        }
        let sym = match c {
            '/' => "/",
            '[' => "[",
            ']' => "]",
            '{' => "{",
            '}' => "}",
            '(' => "(",
            ')' => ")",
            '@' => "@",
            ',' => ",",
            '|' => "|",
            '=' => "=",
            '<' => "<",
            '>' => ">",
            '+' => "+",
            '-' => "-",
            '*' => "*",
            '.' => ".",
            ':' => ":",
            '?' => "?",
            '#' => "#",
            '!' => "!",
            _ => return Err(Failure::Syntax),
        };
        tokens.push(Tok::Sym(sym));
        at += 1;
    }
    Ok(tokens)
}

type QRes<T> = Result<T, Failure>;
