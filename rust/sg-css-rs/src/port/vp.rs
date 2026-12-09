//! postcss-value-parser 4.2.0: `parse`, `stringify` and `unit`, over UTF-16 code units as the
//! JavaScript original indexes them.

/// A parsed node. `value`, `before` and `after` hold UTF-16 units.
#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    pub value: Vec<u16>,
    pub before: Vec<u16>,
    pub after: Vec<u16>,
    pub quote: u16,
    pub unclosed: bool,
    /// `sourceIndex` and `sourceEndIndex`.
    pub start: usize,
    pub end: usize,
    /// For `url(`: whether `after` was set before `nodes` (no address inside).
    pub url: Option<bool>,
    pub nodes: Vec<Node>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Word,
    Space,
    Str,
    Comment,
    Div,
    Function,
    UnicodeRange,
}

const OPEN: u16 = b'(' as u16;
const CLOSE: u16 = b')' as u16;
const SQ: u16 = b'\'' as u16;
const DQ: u16 = b'"' as u16;
const BS: u16 = b'\\' as u16;
const SLASH: u16 = b'/' as u16;
const COMMA: u16 = b',' as u16;
const COLON: u16 = b':' as u16;
const STAR: u16 = b'*' as u16;

fn node(kind: Kind, value: &[u16], start: usize, end: usize) -> Node {
    Node {
        kind,
        value: value.to_vec(),
        before: Vec::new(),
        after: Vec::new(),
        quote: 0,
        unclosed: false,
        nodes: Vec::new(),
        start,
        end,
        url: None,
    }
}

/// `charCodeAt`: `None` past the end, where JS gives NaN.
fn at(v: &[u16], i: usize) -> Option<u16> {
    v.get(i).copied()
}

fn ws(c: Option<u16>) -> bool {
    matches!(c, Some(c) if c <= 32)
}

fn is_calc(stack: &[Node]) -> bool {
    stack.len() > 1 && stack.last().is_some_and(|p| p.value == units("calc"))
}

pub fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn index_of(v: &[u16], c: u16, from: usize) -> Option<usize> {
    v.iter().skip(from).position(|&x| x == c).map(|p| p + from)
}

fn current(stack: &mut [Node]) -> &mut Vec<Node> {
    let last = stack.len() - 1;
    &mut stack[last].nodes
}

/// Skips back over backslashes before `pos`: whether an odd number of them escape it.
fn escaped(v: &[u16], pos: usize) -> bool {
    let mut p = pos;
    let mut escape = false;
    while p > 0 && v[p - 1] == BS {
        p -= 1;
        escape = !escape;
    }
    escape
}

pub fn parse(input: &[u16]) -> Vec<Node> {
    let mut value = input.to_vec();
    let max = input.len();
    let mut pos = 0usize;
    let mut code = at(&value, 0);
    // stack[0] is the root; the rest are open functions.
    let mut stack = vec![node(Kind::Function, &[], 0, 0)];
    let mut balanced = 0usize;
    let mut name: Vec<u16> = Vec::new();
    let mut before: Vec<u16> = Vec::new();
    let mut after: Vec<u16> = Vec::new();
    let mut closed_once = false;

    while pos < max {
        let c = code.unwrap_or(0xFFFF);
        if code.is_some() && c <= 32 {
            let mut next = pos;
            loop {
                next += 1;
                code = at(&value, next);
                if !ws(code) {
                    break;
                }
            }
            let token = value[pos..next].to_vec();
            // JS `parent` is undefined at the root until a function closes; then it is the root
            // object, which has no type, so a slash no longer takes the whitespace before it.
            let parent_not_calc = if stack.len() > 1 {
                !is_calc(&stack)
            } else {
                !closed_once
            };
            let tokens = current(&mut stack);
            let prev_div = tokens.last().is_some_and(|p| p.kind == Kind::Div);
            if code == Some(CLOSE) && balanced > 0 {
                after = token;
            } else if prev_div {
                if let Some(prev) = tokens.last_mut() {
                    prev.end += token.len();
                    prev.after = token;
                }
            } else if code == Some(COMMA)
                || code == Some(COLON)
                || (code == Some(SLASH) && at(&value, next + 1) != Some(STAR) && parent_not_calc)
            {
                before = token;
            } else {
                tokens.push(node(Kind::Space, &token, pos, next));
            }
            pos = next;
        } else if code == Some(SQ) || code == Some(DQ) {
            let quote = c;
            let mut next = pos;
            let mut unclosed = false;
            loop {
                match index_of(&value, quote, next + 1) {
                    Some(n) => {
                        next = n;
                        if !escaped(&value, n) {
                            break;
                        }
                    }
                    None => {
                        value.push(quote);
                        next = value.len() - 1;
                        unclosed = true;
                        break;
                    }
                }
            }
            let end = if unclosed { next } else { next + 1 };
            let mut token = node(Kind::Str, &value[pos + 1..next], pos, end);
            token.quote = quote;
            token.unclosed = unclosed;
            current(&mut stack).push(token);
            pos = next + 1;
            code = at(&value, pos);
        } else if code == Some(SLASH) && at(&value, pos + 1) == Some(STAR) {
            let found = (pos..value.len().saturating_sub(1))
                .find(|&i| value[i] == STAR && value[i + 1] == SLASH);
            let (next, unclosed) = match found {
                Some(n) => (n, false),
                None => (value.len(), true),
            };
            // `slice(pos + 2, next)` is empty when `next` is the opening `/*`'s own star.
            let text = if next > pos + 2 {
                value[pos + 2..next].to_vec()
            } else {
                Vec::new()
            };
            let mut token = node(
                Kind::Comment,
                &text,
                pos,
                if unclosed { value.len() } else { next + 2 },
            );
            token.unclosed = unclosed;
            current(&mut stack).push(token);
            pos = next + 2;
            code = at(&value, pos);
        } else if (code == Some(SLASH) || code == Some(STAR)) && is_calc(&stack) {
            current(&mut stack).push(node(Kind::Word, &[c], pos - before.len(), pos + 1));
            pos += 1;
            code = at(&value, pos);
        } else if code == Some(SLASH) || code == Some(COMMA) || code == Some(COLON) {
            let mut token = node(Kind::Div, &[c], pos - before.len(), pos + 1);
            token.before = std::mem::take(&mut before);
            current(&mut stack).push(token);
            pos += 1;
            code = at(&value, pos);
        } else if code == Some(OPEN) {
            let mut next = pos;
            loop {
                next += 1;
                code = at(&value, next);
                if !ws(code) {
                    break;
                }
            }
            let open = pos;
            let mut token = node(Kind::Function, &name, pos - name.len(), 0);
            token.before = value[open + 1..next].to_vec();
            pos = next;
            if name == units("url") && code != Some(SQ) && code != Some(DQ) {
                next -= 1;
                loop {
                    match index_of(&value, CLOSE, next + 1) {
                        Some(n) => {
                            next = n;
                            if !escaped(&value, n) {
                                break;
                            }
                        }
                        None => {
                            value.push(CLOSE);
                            next = value.len() - 1;
                            token.unclosed = true;
                            break;
                        }
                    }
                }
                let mut wpos = next;
                loop {
                    wpos -= 1;
                    code = at(&value, wpos);
                    if !ws(code) {
                        break;
                    }
                }
                token.url = Some(open >= wpos);
                if open < wpos {
                    if pos != wpos + 1 {
                        token.nodes = vec![node(Kind::Word, &value[pos..wpos + 1], pos, wpos + 1)];
                    }
                    if token.unclosed && wpos + 1 != next {
                        token
                            .nodes
                            .push(node(Kind::Space, &value[wpos + 1..next], wpos + 1, next));
                    } else {
                        token.after = value[wpos + 1..next].to_vec();
                    }
                }
                pos = next + 1;
                token.end = if token.unclosed { next } else { pos };
                code = at(&value, pos);
                current(&mut stack).push(token);
            } else {
                balanced += 1;
                token.end = pos + 1;
                stack.push(token);
            }
            name.clear();
        } else if code == Some(CLOSE) && balanced > 0 {
            pos += 1;
            code = at(&value, pos);
            balanced -= 1;
            closed_once = true;
            if let Some(mut done) = stack.pop() {
                done.after = std::mem::take(&mut after);
                done.end = pos;
                current(&mut stack).push(done);
            }
        } else {
            let calc = is_calc(&stack);
            let mut next = pos;
            loop {
                if code == Some(BS) {
                    next += 1;
                }
                next += 1;
                code = at(&value, next);
                let stop = match code {
                    None => false,
                    Some(k) => {
                        k <= 32
                            || k == SQ
                            || k == DQ
                            || k == COMMA
                            || k == COLON
                            || k == SLASH
                            || k == OPEN
                            || (k == STAR && calc)
                            || (k == CLOSE && balanced > 0)
                    }
                };
                if !(next < max && !stop) {
                    break;
                }
            }
            let end = next.min(value.len());
            let token = value[pos..end].to_vec();
            if code == Some(OPEN) {
                name = token;
            } else if (token.first() == Some(&(b'u' as u16))
                || token.first() == Some(&(b'U' as u16)))
                && token.get(1) == Some(&(b'+' as u16))
                && is_unicode_range(&token[2..])
            {
                current(&mut stack).push(node(Kind::UnicodeRange, &token, pos, next));
            } else {
                current(&mut stack).push(node(Kind::Word, &token, pos, next));
            }
            pos = next;
        }
    }
    while stack.len() > 1 {
        if let Some(mut open) = stack.pop() {
            open.unclosed = true;
            open.end = value.len();
            current(&mut stack).push(open);
        }
    }
    stack.pop().map(|root| root.nodes).unwrap_or_default()
}

fn is_unicode_range(v: &[u16]) -> bool {
    !v.is_empty()
        && v.iter().all(|&c| {
            c < 128 && {
                let b = c as u8;
                b.is_ascii_digit()
                    || (b'a'..=b'f').contains(&b.to_ascii_lowercase())
                    || b == b'?'
                    || b == b'-'
            }
        })
}

pub fn stringify_node(node: &Node, out: &mut Vec<u16>) {
    match node.kind {
        Kind::Word | Kind::Space | Kind::UnicodeRange => out.extend_from_slice(&node.value),
        Kind::Str => {
            out.push(node.quote);
            out.extend_from_slice(&node.value);
            if !node.unclosed {
                out.push(node.quote);
            }
        }
        Kind::Comment => {
            out.extend_from_slice(&units("/*"));
            out.extend_from_slice(&node.value);
            if !node.unclosed {
                out.extend_from_slice(&units("*/"));
            }
        }
        Kind::Div => {
            out.extend_from_slice(&node.before);
            out.extend_from_slice(&node.value);
            out.extend_from_slice(&node.after);
        }
        Kind::Function => {
            out.extend_from_slice(&node.value);
            out.push(OPEN);
            out.extend_from_slice(&node.before);
            stringify_into(&node.nodes, out);
            out.extend_from_slice(&node.after);
            if !node.unclosed {
                out.push(CLOSE);
            }
        }
    }
}

pub fn stringify_into(nodes: &[Node], out: &mut Vec<u16>) {
    for n in nodes {
        stringify_node(n, out);
    }
}

pub fn stringify(nodes: &[Node]) -> Vec<u16> {
    let mut out = Vec::new();
    stringify_into(nodes, &mut out);
    out
}

fn digit(c: Option<u16>) -> bool {
    matches!(c, Some(c) if (48..=57).contains(&c))
}

/// `valueParser.unit`: the number and unit of a dimension, or `None`.
pub fn unit(v: &[u16]) -> Option<(Vec<u16>, Vec<u16>)> {
    let c0 = at(v, 0);
    let plus = Some(b'+' as u16);
    let minus = Some(b'-' as u16);
    let dot = Some(b'.' as u16);
    let like = if c0 == plus || c0 == minus {
        digit(at(v, 1)) || (at(v, 1) == dot && digit(at(v, 2)))
    } else if c0 == dot {
        digit(at(v, 1))
    } else {
        digit(c0)
    };
    if v.is_empty() || !like {
        return None;
    }
    let mut pos = 0;
    if c0 == plus || c0 == minus {
        pos += 1;
    }
    while digit(at(v, pos)) {
        pos += 1;
    }
    if at(v, pos) == dot && digit(at(v, pos + 1)) {
        pos += 2;
        while digit(at(v, pos)) {
            pos += 1;
        }
    }
    let code = at(v, pos);
    let next = at(v, pos + 1);
    if (code == Some(b'e' as u16) || code == Some(b'E' as u16))
        && (digit(next) || ((next == plus || next == minus) && digit(at(v, pos + 2))))
    {
        pos += if next == plus || next == minus { 3 } else { 2 };
        while digit(at(v, pos)) {
            pos += 1;
        }
    }
    Some((v[..pos].to_vec(), v[pos..].to_vec()))
}

/// JS `Number(text)` for the number part of a dimension (always a valid decimal literal).
pub fn number(text: &[u16]) -> f64 {
    String::from_utf16_lossy(text)
        .parse::<f64>()
        .unwrap_or(f64::NAN)
}

/// The node as the JavaScript object postcss-value-parser builds, keys in creation order.
pub fn to_json(n: &Node) -> serde_json::Value {
    use serde_json::{Map, Value};
    let mut m = Map::new();
    let s = |v: &[u16]| Value::String(String::from_utf16_lossy(v));
    let ty = match n.kind {
        Kind::Word => "word",
        Kind::Space => "space",
        Kind::Str => "string",
        Kind::Comment => "comment",
        Kind::Div => "div",
        Kind::Function => "function",
        Kind::UnicodeRange => "unicode-range",
    };
    m.insert("type".into(), ty.into());
    m.insert("sourceIndex".into(), n.start.into());
    match n.kind {
        Kind::Word | Kind::Space | Kind::UnicodeRange => {
            m.insert("sourceEndIndex".into(), n.end.into());
            m.insert("value".into(), s(&n.value));
        }
        Kind::Str => {
            m.insert("quote".into(), s(&[n.quote]));
            if n.unclosed {
                m.insert("unclosed".into(), true.into());
            }
            m.insert("value".into(), s(&n.value));
            m.insert("sourceEndIndex".into(), n.end.into());
        }
        Kind::Comment => {
            m.insert("sourceEndIndex".into(), n.end.into());
            if n.unclosed {
                m.insert("unclosed".into(), true.into());
            }
            m.insert("value".into(), s(&n.value));
        }
        Kind::Div => {
            m.insert("sourceEndIndex".into(), n.end.into());
            m.insert("value".into(), s(&n.value));
            m.insert("before".into(), s(&n.before));
            m.insert("after".into(), s(&n.after));
        }
        Kind::Function => {
            m.insert("value".into(), s(&n.value));
            m.insert("before".into(), s(&n.before));
            let nodes = Value::Array(n.nodes.iter().map(to_json).collect());
            match n.url {
                None => {
                    m.insert("after".into(), s(&n.after));
                    m.insert("sourceEndIndex".into(), n.end.into());
                    m.insert("nodes".into(), nodes);
                    if n.unclosed {
                        m.insert("unclosed".into(), true.into());
                    }
                }
                Some(after_first) => {
                    if n.unclosed {
                        m.insert("unclosed".into(), true.into());
                    }
                    if after_first {
                        m.insert("after".into(), s(&n.after));
                        m.insert("nodes".into(), nodes);
                    } else {
                        m.insert("nodes".into(), nodes);
                        m.insert("after".into(), s(&n.after));
                    }
                    m.insert("sourceEndIndex".into(), n.end.into());
                }
            }
        }
    }
    Value::Object(m)
}
