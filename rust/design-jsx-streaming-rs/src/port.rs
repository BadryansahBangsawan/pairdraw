//! The Rust port of `readLiteral` from `packages/design-jsx/src/streaming/literals.ts`.
//!
//! The original parses with acorn 8.18 (`parseExpressionAt`, script mode, `ecmaVersion: latest`)
//! and keeps only data: literals, `-`/`+`, arrays and plain objects. Every other expression, and
//! every syntax error, gives null, so this port recognizes exactly the data subset, lexing it as
//! acorn does (comments, numeric separators, legacy octals, string escapes, identifier escapes).

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue, ops};

use crate::js;

const MAX_LITERAL_DEPTH: usize = 32;

/// Any reason the original returns null: a syntax error or an expression that is not data.
struct Unsupported;
type R<T> = Result<T, Unsupported>;

fn is_line_break(u: u16) -> bool {
    matches!(u, 0x0a | 0x0d | 0x2028 | 0x2029)
}

fn is_space(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(ops::is_js_space)
}

fn is_id_start(cp: u32) -> bool {
    cp == 0x24 || cp == 0x5f || char::from_u32(cp).is_some_and(unicode_ident::is_xid_start)
}

fn is_id_char(cp: u32) -> bool {
    matches!(cp, 0x24 | 0x200c | 0x200d)
        || char::from_u32(cp).is_some_and(unicode_ident::is_xid_continue)
}

struct Parser<'a> {
    s: &'a [u16],
    pos: usize,
    /// Where the last token ended, and whether one was read yet (for `-->` comments).
    last_end: usize,
    any_token: bool,
}

impl Parser<'_> {
    fn at(&self, i: usize) -> Option<u16> {
        self.s.get(i).copied()
    }

    fn is(&self, i: usize, c: u8) -> bool {
        self.at(i) == Some(u16::from(c))
    }

    fn code_point(&self) -> Option<(u32, usize)> {
        let rest = self.s.get(self.pos..)?;
        match char::decode_utf16(rest.iter().copied()).next()? {
            Ok(c) => Some((u32::from(c), c.len_utf16())),
            Err(lone) => Some((u32::from(lone.unpaired_surrogate()), 1)),
        }
    }

    fn skip_line_comment(&mut self, from: usize) {
        self.pos = from;
        while self.at(self.pos).is_some_and(|u| !is_line_break(u)) {
            self.pos += 1;
        }
    }

    /// acorn's `skipSpace`, plus the `<!--` and `-->` comments its tokenizer reads in scripts.
    fn skip(&mut self) -> R<()> {
        loop {
            let Some(u) = self.at(self.pos) else {
                return Ok(());
            };
            if is_space(u) {
                self.pos += 1;
            } else if u == u16::from(b'/') && self.is(self.pos + 1, b'*') {
                let rest = &self.s[self.pos + 2..];
                let end = rest
                    .windows(2)
                    .position(|w| w == [0x2a, 0x2f])
                    .ok_or(Unsupported)?;
                self.pos += end + 4;
            } else if u == u16::from(b'/') && self.is(self.pos + 1, b'/') {
                self.skip_line_comment(self.pos + 2);
            } else if u == u16::from(b'<')
                && self.s[self.pos..].starts_with(&[0x3c, 0x21, 0x2d, 0x2d])
            {
                self.skip_line_comment(self.pos + 4);
            } else if u == u16::from(b'-')
                && self.s[self.pos..].starts_with(&[0x2d, 0x2d, 0x3e])
                && (!self.any_token
                    || self.s[self.last_end..self.pos]
                        .iter()
                        .any(|&u| is_line_break(u)))
            {
                self.skip_line_comment(self.pos + 3);
            } else {
                return Ok(());
            }
        }
    }

    fn end_token(&mut self) {
        self.last_end = self.pos;
        self.any_token = true;
    }

    /// The next token is the punctuator `c`; it is consumed when it is.
    fn eat(&mut self, c: u8) -> R<bool> {
        self.skip()?;
        let found = self.is(self.pos, c);
        if found {
            self.pos += 1;
            self.end_token();
        }
        Ok(found)
    }

    /// acorn's `readInt`: digits of `radix` with `_` separators, or exactly `len` digits.
    fn read_int(&mut self, radix: u32, len: Option<usize>, legacy_octal: bool) -> R<Option<f64>> {
        let separators = len.is_none();
        let legacy = legacy_octal && self.is(self.pos, b'0');
        let (start, mut total, mut last) = (self.pos, 0.0, 0u16);
        let mut i = 0;
        while len.is_none_or(|n| i < n) {
            let Some(code) = self.at(self.pos) else {
                break;
            };
            if separators && code == u16::from(b'_') {
                if legacy || last == code || i == 0 {
                    return Err(Unsupported);
                }
                last = code;
            } else {
                match char::from_u32(u32::from(code)).and_then(|c| c.to_digit(36)) {
                    Some(v) if v < radix => total = total * f64::from(radix) + f64::from(v),
                    _ => break,
                }
                last = code;
            }
            i += 1;
            self.pos += 1;
        }
        if separators && last == u16::from(b'_') {
            return Err(Unsupported);
        }
        let read = self.pos - start;
        Ok((read > 0 && len.is_none_or(|n| read == n)).then_some(total))
    }

    fn after_number(&self) -> R<()> {
        match self.code_point() {
            // `n` makes a bigint, which is not data either.
            Some((cp, _)) if is_id_start(cp) => Err(Unsupported),
            _ => Ok(()),
        }
    }

    fn number(&mut self) -> R<f64> {
        let start = self.pos;
        let radix = match self.at(start + 1).map(|u| u | 0x20) {
            Some(0x78) => 16,
            Some(0x6f) => 8,
            Some(0x62) => 2,
            _ => 10,
        };
        if radix != 10 && self.is(start, b'0') {
            self.pos += 2;
            let value = self.read_int(radix, None, false)?.ok_or(Unsupported)?;
            self.after_number()?;
            return Ok(value);
        }
        if !self.is(start, b'.') {
            self.read_int(10, None, true)?;
        }
        let digits = &self.s[start..self.pos];
        let octal = digits.len() >= 2
            && digits[0] == u16::from(b'0')
            && !digits
                .iter()
                .any(|&u| u == u16::from(b'8') || u == u16::from(b'9'));
        if !octal {
            if self.is(self.pos, b'.') {
                self.pos += 1;
                self.read_int(10, None, false)?;
            }
            if self.is(self.pos, b'e') || self.is(self.pos, b'E') {
                self.pos += 1;
                if self.is(self.pos, b'+') || self.is(self.pos, b'-') {
                    self.pos += 1;
                }
                self.read_int(10, None, false)?.ok_or(Unsupported)?;
            }
        }
        self.after_number()?;
        let text: String = String::from_utf16_lossy(&self.s[start..self.pos]).replace('_', "");
        if octal {
            return Ok(u128::from_str_radix(&text, 8).map_or_else(
                |_| text.bytes().fold(0.0, |n, b| n * 8.0 + f64::from(b - b'0')),
                |n| n as f64,
            ));
        }
        text.parse().map_err(|_| Unsupported)
    }

    fn hex_char(&mut self, len: usize) -> R<u32> {
        self.read_int(16, Some(len), false)?
            .map(|n| n as u32)
            .ok_or(Unsupported)
    }

    fn code_point_escape(&mut self) -> R<u32> {
        if !self.is(self.pos, b'{') {
            return self.hex_char(4);
        }
        self.pos += 1;
        let close = self.s[self.pos..]
            .iter()
            .position(|&u| u == u16::from(b'}'));
        let digits = close.ok_or(Unsupported)?;
        let code = self.hex_char(digits)?;
        self.pos += 1;
        if code > 0x10ffff {
            Err(Unsupported)
        } else {
            Ok(code)
        }
    }

    fn push_code_point(out: &mut Vec<u16>, cp: u32) {
        match char::from_u32(cp) {
            Some(c) => out.extend(c.encode_utf16(&mut [0; 2]).iter()),
            None => out.push(cp as u16),
        }
    }

    fn string(&mut self) -> R<Vec<u16>> {
        let quote = self.at(self.pos).ok_or(Unsupported)?;
        self.pos += 1;
        let mut out = Vec::new();
        loop {
            let u = self.at(self.pos).ok_or(Unsupported)?;
            self.pos += 1;
            if u == quote {
                return Ok(out);
            }
            if u == 0x0a || u == 0x0d {
                return Err(Unsupported);
            }
            if u != u16::from(b'\\') {
                out.push(u);
                continue;
            }
            let e = self.at(self.pos).ok_or(Unsupported)?;
            self.pos += 1;
            match u8::try_from(e).unwrap_or(0) {
                b'n' => out.push(0x0a),
                b'r' => out.push(0x0d),
                b't' => out.push(0x09),
                b'b' => out.push(0x08),
                b'v' => out.push(0x0b),
                b'f' => out.push(0x0c),
                b'x' => out.push(self.hex_char(2)? as u16),
                b'u' => {
                    let cp = self.code_point_escape()?;
                    Self::push_code_point(&mut out, cp);
                }
                b'\r' => {
                    if self.is(self.pos, b'\n') {
                        self.pos += 1;
                    }
                }
                b'0'..=b'7' => {
                    let run = self.s[self.pos - 1..].iter().take(3);
                    let mut digits: Vec<u16> = run
                        .take_while(|&&u| (0x30..0x38).contains(&u))
                        .copied()
                        .collect();
                    let value = |d: &[u16]| d.iter().fold(0u16, |n, &u| n * 8 + (u - 0x30));
                    if value(&digits) > 255 {
                        digits.pop();
                    }
                    self.pos += digits.len() - 1;
                    out.push(value(&digits));
                }
                _ if is_line_break(e) => {}
                _ => out.push(e),
            }
        }
    }

    /// acorn's `readWord1`: an identifier name with `\u` escapes decoded.
    fn word(&mut self) -> R<(Vec<u16>, bool)> {
        let (mut out, mut escaped, mut first) = (Vec::new(), false, true);
        while let Some((cp, n)) = self.code_point() {
            if cp == u32::from(b'\\') {
                escaped = true;
                if !self.is(self.pos + 1, b'u') {
                    return Err(Unsupported);
                }
                self.pos += 2;
                let esc = self.code_point_escape()?;
                let fits = if first {
                    is_id_start(esc)
                } else {
                    is_id_char(esc)
                };
                if !fits {
                    return Err(Unsupported);
                }
                Self::push_code_point(&mut out, esc);
            } else if is_id_char(cp) {
                out.extend_from_slice(&self.s[self.pos..self.pos + n]);
                self.pos += n;
            } else {
                break;
            }
            first = false;
        }
        Ok((out, escaped))
    }

    fn starts_word(&self) -> bool {
        self.code_point()
            .is_some_and(|(cp, _)| cp == u32::from(b'\\') || is_id_start(cp))
    }

    fn starts_number(&self) -> bool {
        let digit = |u: Option<u16>| u.is_some_and(|u| (0x30..0x3a).contains(&u));
        digit(self.at(self.pos)) || (self.is(self.pos, b'.') && digit(self.at(self.pos + 1)))
    }

    /// One data expression at `depth`; `top` refuses a parenthesized one, whose end acorn puts
    /// before its `)`, which then reads as trailing text.
    fn value(&mut self, depth: usize, top: bool) -> R<JsValue> {
        if depth > MAX_LITERAL_DEPTH {
            return Err(Unsupported);
        }
        let mut parens = 0;
        while self.eat(b'(')? {
            parens += 1;
        }
        if top && parens > 0 {
            return Err(Unsupported);
        }
        self.skip()?;
        let u = self.at(self.pos).ok_or(Unsupported)?;
        let value = match u8::try_from(u).unwrap_or(0) {
            sign @ (b'-' | b'+') => {
                if self.is(self.pos + 1, sign) {
                    return Err(Unsupported);
                }
                self.pos += 1;
                self.end_token();
                match self.value(depth + 1, false)? {
                    JsValue::Number(n) if sign == b'-' => JsValue::Number(-n),
                    n @ JsValue::Number(_) => n,
                    _ => return Err(Unsupported),
                }
            }
            b'"' | b'\'' => JsValue::String(self.string()?),
            b'[' => self.array(depth)?,
            b'{' => self.object(depth)?,
            _ if self.starts_number() => {
                let n = self.number()?;
                if !n.is_finite() {
                    return Err(Unsupported);
                }
                JsValue::Number(n)
            }
            _ if self.starts_word() => match self.word()? {
                (word, false) if word == js_value::units("true") => JsValue::Bool(true),
                (word, false) if word == js_value::units("false") => JsValue::Bool(false),
                (word, false) if word == js_value::units("null") => JsValue::Null,
                _ => return Err(Unsupported),
            },
            _ => return Err(Unsupported),
        };
        self.end_token();
        for _ in 0..parens {
            if !self.eat(b')')? {
                return Err(Unsupported);
            }
        }
        Ok(value)
    }

    fn array(&mut self, depth: usize) -> R<JsValue> {
        self.pos += 1;
        self.end_token();
        let mut items = Vec::new();
        while !self.eat(b']')? {
            items.push(self.value(depth + 1, false)?);
            if self.eat(b']')? {
                break;
            }
            if !self.eat(b',')? {
                return Err(Unsupported);
            }
        }
        Ok(JsValue::Array(items))
    }

    fn key(&mut self) -> R<Vec<u16>> {
        self.skip()?;
        let u = self.at(self.pos).ok_or(Unsupported)?;
        let key = if u == u16::from(b'"') || u == u16::from(b'\'') {
            self.string()?
        } else if self.starts_number() {
            js_value::units(&js::number_to_string(self.number()?))
        } else if self.starts_word() {
            self.word()?.0
        } else {
            return Err(Unsupported);
        };
        self.end_token();
        Ok(key)
    }

    fn object(&mut self, depth: usize) -> R<JsValue> {
        self.pos += 1;
        self.end_token();
        let mut object = JsObject::new();
        let mut protos = 0;
        while !self.eat(b'}')? {
            let key = self.key()?;
            if !self.eat(b':')? {
                return Err(Unsupported);
            }
            protos += usize::from(key == js_value::units("__proto__"));
            if protos > 1 {
                return Err(Unsupported);
            }
            object.insert(&key, self.value(depth + 1, false)?);
            if self.eat(b'}')? {
                break;
            }
            if !self.eat(b',')? {
                return Err(Unsupported);
            }
        }
        Ok(JsValue::Object(object))
    }
}

/// Port of `readLiteral` (`packages/design-jsx/src/streaming/literals.ts:16`).
pub fn read_literal(source: String) -> Result<Option<serde_json::Value>, String> {
    let s = js_value::units(&source);
    let mut parser = Parser {
        s: &s,
        pos: 0,
        last_end: 0,
        any_token: false,
    };
    if s.starts_with(&[0x23, 0x21]) {
        parser.skip_line_comment(2);
    }
    let parsed = parser.skip().and_then(|()| parser.value(0, true));
    let Ok(value) = parsed else {
        return Ok(None);
    };
    if !s[parser.pos..].iter().all(|&u| is_space(u)) {
        return Ok(None);
    }
    let mut wrapper = JsObject::new();
    wrapper.insert("value", value);
    let json = js_value::to_marker_json(&JsValue::Object(wrapper));
    serde_json::from_str(&json)
        .map(Some)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: &str) -> Option<serde_json::Value> {
        read_literal(source.to_string()).unwrap_or_default()
    }

    #[test]
    fn reads_data() {
        assert_eq!(
            read("{a: [1, -2], 'b': null}"),
            Some(serde_json::json!({"value": {"a": [1, -2], "b": null}}))
        );
        assert_eq!(read("0x1F"), Some(serde_json::json!({"value": 31})));
        assert_eq!(read("010"), Some(serde_json::json!({"value": 8})));
        assert_eq!(read("\"\\101\""), Some(serde_json::json!({"value": "A"})));
    }

    #[test]
    fn refuses_what_is_not_data() {
        for source in [
            "(1)",
            "1 + 2",
            "[1,,2]",
            "{a}",
            "1 // c",
            "0_1",
            "{__proto__: 1, __proto__: 2}",
            "1n",
        ] {
            assert_eq!(read(source), None, "{source}");
        }
    }
}
