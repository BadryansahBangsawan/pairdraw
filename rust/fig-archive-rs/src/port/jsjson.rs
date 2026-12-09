//! `JSON.parse` and `JSON.stringify` over JavaScript values: UTF-16 strings (lone surrogates
//! kept), numbers as V8 reads and prints them (`1e400` is Infinity, which prints as `null`), and
//! object keys in JavaScript's order (array-index keys first, ascending; a repeated key keeps its
//! first place and its last value).

#![allow(dead_code)]

use crate::js;

/// A value `JSON.parse` returns.
#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<J>),
    Obj(Vec<(Vec<u16>, J)>),
}

/// The array index a key names (`"0"`, `"12"`, not `"01"`), as property order sees it.
pub fn array_index(key: &[u16]) -> Option<u32> {
    if key.is_empty() || key.len() > 10 || (key.len() > 1 && key[0] == u16::from(b'0')) {
        return None;
    }
    let mut n: u64 = 0;
    for &u in key {
        if !(0x30..=0x39).contains(&u) {
            return None;
        }
        n = n * 10 + u64::from(u - 0x30);
    }
    u32::try_from(n).ok().filter(|&n| n != u32::MAX)
}

/// `object[key] = value` on a plain object, keeping JavaScript's key order.
pub fn set_key(entries: &mut Vec<(Vec<u16>, J)>, key: Vec<u16>, value: J) {
    if let Some(slot) = entries.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = value;
        return;
    }
    let at = match array_index(&key) {
        Some(index) => entries
            .iter()
            .position(|(k, _)| array_index(k).is_none_or(|other| other > index))
            .unwrap_or(entries.len()),
        None => entries.len(),
    };
    entries.insert(at, (key, value));
}

impl J {
    pub fn get(&self, key: &str) -> Option<&J> {
        let key: Vec<u16> = key.encode_utf16().collect();
        match self {
            J::Obj(entries) => entries.iter().find(|(k, _)| *k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

struct Parser<'a> {
    s: &'a [u16],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u16> {
        self.s.get(self.i).copied()
    }

    fn ws(&mut self) {
        while matches!(self.peek(), Some(0x20 | 0x09 | 0x0A | 0x0D)) {
            self.i += 1;
        }
    }

    fn eat(&mut self, text: &str) -> Option<()> {
        for b in text.bytes() {
            if self.peek()? != u16::from(b) {
                return None;
            }
            self.i += 1;
        }
        Some(())
    }

    fn value(&mut self) -> Option<J> {
        self.ws();
        match self.peek()? {
            0x7B => self.object(),
            0x5B => self.array(),
            0x22 => self.string().map(J::Str),
            0x74 => self.eat("true").map(|()| J::Bool(true)),
            0x66 => self.eat("false").map(|()| J::Bool(false)),
            0x6E => self.eat("null").map(|()| J::Null),
            _ => self.number(),
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.i;
        while matches!(self.peek(), Some(0x30..=0x39)) {
            self.i += 1;
        }
        self.i - start
    }

    fn number(&mut self) -> Option<J> {
        let start = self.i;
        if self.peek() == Some(u16::from(b'-')) {
            self.i += 1;
        }
        match self.peek()? {
            0x30 => self.i += 1,
            0x31..=0x39 => {
                self.digits();
            }
            _ => return None,
        }
        if self.peek() == Some(u16::from(b'.')) {
            self.i += 1;
            if self.digits() == 0 {
                return None;
            }
        }
        if matches!(self.peek(), Some(0x65 | 0x45)) {
            self.i += 1;
            if matches!(self.peek(), Some(0x2B | 0x2D)) {
                self.i += 1;
            }
            if self.digits() == 0 {
                return None;
            }
        }
        let text: String = self.s[start..self.i]
            .iter()
            .map(|&u| char::from(u8::try_from(u).unwrap_or(b'0')))
            .collect();
        text.parse::<f64>().ok().map(J::Num)
    }

    fn string(&mut self) -> Option<Vec<u16>> {
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let u = self.peek()?;
            self.i += 1;
            match u {
                0x22 => return Some(out),
                0x5C => {
                    let e = self.peek()?;
                    self.i += 1;
                    out.push(match e {
                        0x22 | 0x5C | 0x2F => e,
                        0x62 => 0x08,
                        0x66 => 0x0C,
                        0x6E => 0x0A,
                        0x72 => 0x0D,
                        0x74 => 0x09,
                        0x75 => {
                            let hex = self.s.get(self.i..self.i + 4)?;
                            self.i += 4;
                            let text = String::from_utf16(hex).ok()?;
                            if !text.bytes().all(|b| b.is_ascii_hexdigit()) {
                                return None;
                            }
                            u16::from_str_radix(&text, 16).ok()?
                        }
                        _ => return None,
                    });
                }
                0..=0x1F => return None,
                _ => out.push(u),
            }
        }
    }

    fn array(&mut self) -> Option<J> {
        self.i += 1;
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some(0x5D) {
            self.i += 1;
            return Some(J::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.ws();
            match self.peek()? {
                0x2C => self.i += 1,
                0x5D => {
                    self.i += 1;
                    return Some(J::Arr(items));
                }
                _ => return None,
            }
        }
    }

    fn object(&mut self) -> Option<J> {
        self.i += 1;
        let mut entries = Vec::new();
        self.ws();
        if self.peek() == Some(0x7D) {
            self.i += 1;
            return Some(J::Obj(entries));
        }
        loop {
            self.ws();
            if self.peek()? != 0x22 {
                return None;
            }
            let key = self.string()?;
            self.ws();
            self.eat(":")?;
            let value = self.value()?;
            set_key(&mut entries, key, value);
            self.ws();
            match self.peek()? {
                0x2C => self.i += 1,
                0x7D => {
                    self.i += 1;
                    return Some(J::Obj(entries));
                }
                _ => return None,
            }
        }
    }
}

/// `JSON.parse(text)`, or `None` where it throws.
pub fn parse(text: &[u16]) -> Option<J> {
    let mut p = Parser { s: text, i: 0 };
    let value = p.value()?;
    p.ws();
    (p.i == text.len()).then_some(value)
}

fn quote(s: &[u16], out: &mut Vec<u16>) {
    out.push(0x22);
    let mut i = 0;
    while i < s.len() {
        let u = s[i];
        let escape = |c: u8, out: &mut Vec<u16>| out.extend([0x5C, u16::from(c)]);
        match u {
            0x22 => escape(b'"', out),
            0x5C => escape(b'\\', out),
            0x08 => escape(b'b', out),
            0x0C => escape(b'f', out),
            0x0A => escape(b'n', out),
            0x0D => escape(b'r', out),
            0x09 => escape(b't', out),
            0xD800..=0xDBFF if matches!(s.get(i + 1), Some(0xDC00..=0xDFFF)) => {
                out.extend([u, s[i + 1]]);
                i += 1;
            }
            0..=0x1F | 0xD800..=0xDFFF => out.extend(format!("\\u{u:04x}").encode_utf16()),
            _ => out.push(u),
        }
        i += 1;
    }
    out.push(0x22);
}

fn write(value: &J, out: &mut Vec<u16>) {
    match value {
        J::Null => out.extend("null".encode_utf16()),
        J::Bool(b) => out.extend(if *b { "true" } else { "false" }.encode_utf16()),
        J::Num(n) if n.is_finite() => out.extend(js::number_to_string(*n).encode_utf16()),
        J::Num(_) => out.extend("null".encode_utf16()),
        J::Str(s) => quote(s, out),
        J::Arr(items) => {
            out.push(0x5B);
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(0x2C);
                }
                write(item, out);
            }
            out.push(0x5D);
        }
        J::Obj(entries) => {
            out.push(0x7B);
            for (i, (key, item)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(0x2C);
                }
                quote(key, out);
                out.push(0x3A);
                write(item, out);
            }
            out.push(0x7D);
        }
    }
}

/// `JSON.stringify(value)`.
pub fn stringify(value: &J) -> Vec<u16> {
    let mut out = Vec::new();
    write(value, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn orders_keys_as_javascript() {
        let parsed = parse(&u(r#"{"b":1,"2":2,"a":3,"1":4,"b":5,"01":6}"#));
        assert_eq!(
            parsed.map(|j| stringify(&j)),
            Some(u(r#"{"1":4,"2":2,"b":5,"a":3,"01":6}"#))
        );
    }

    #[test]
    fn reads_numbers_and_strings_as_v8() {
        let parsed = parse(&u(r#"[1e400,-0,1.50,"\ud800é\n"]"#));
        assert_eq!(
            parsed.map(|j| stringify(&j)),
            Some(u(r#"[null,0,1.5,"\ud800é\n"]"#))
        );
        assert_eq!(parse(&u("[01]")), None);
        assert_eq!(parse(&u("{\"a\":1,}")), None);
        assert_eq!(parse(&u(" 1 ")), Some(J::Num(1.0)));
    }
}
