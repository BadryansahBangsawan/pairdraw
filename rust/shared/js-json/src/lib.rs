//! `JSON.parse` and `JSON.stringify` as V8 runs them, over JavaScript values.
//!
//! - Strings are UTF-16 code units, so lone surrogates read and write as V8 has them
//!   (`"\ud800"` stays one unit and prints escaped).
//! - Numbers read correctly rounded (`1e400` is Infinity, `-0` stays negative zero) and print as
//!   `Number.prototype.toString` does; a non-finite number prints `null`.
//! - Object keys keep JavaScript's property order: array-index keys (`"0"` to `"4294967294"`)
//!   first, ascending, then the rest in insertion order; a repeated key keeps its first place and
//!   its last value. `__proto__` is an ordinary own key, as `JSON.parse` creates it.
//! - Parsing, printing and dropping do not recurse, so nesting as deep as V8 accepts (a million
//!   levels) works. `Clone`, `PartialEq` and `Debug` do recurse.
//!
//! `tests/fixtures/generate.mjs` writes the fixtures `tests/fixtures.rs` checks this crate
//! against: `JSON.stringify(JSON.parse(text))` for hand-picked and generated texts (`null` where
//! V8 throws `SyntaxError`), and `String(x)` for numbers.

#![forbid(unsafe_code)]

use std::mem;

mod error;
pub use error::{parse_error, parse_error_units};

/// A value `JSON.parse` returns or `JSON.stringify` prints.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<Json>),
    /// Own keys in JavaScript's property order; build with [`set_key`] to keep it.
    Obj(Vec<(Vec<u16>, Json)>),
}

impl Json {
    /// The value of own key `key` of an object (`undefined` for other values).
    pub fn get(&self, key: &str) -> Option<&Json> {
        let Json::Obj(entries) = self else {
            return None;
        };
        let key: Vec<u16> = key.encode_utf16().collect();
        entries.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    fn take_children(&mut self, out: &mut Vec<Json>) {
        match self {
            Json::Arr(items) => out.append(items),
            Json::Obj(entries) => out.extend(mem::take(entries).into_iter().map(|(_, v)| v)),
            _ => {}
        }
    }
}

impl Drop for Json {
    fn drop(&mut self) {
        let mut pending = Vec::new();
        self.take_children(&mut pending);
        while let Some(mut value) = pending.pop() {
            value.take_children(&mut pending);
        }
    }
}

/// The array index a key names (`"0"`, `"12"`, not `"01"` or `"4294967295"`), which property
/// order puts first.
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

/// Whether two keys are the same. The keys of an object often have the same length and seldom the
/// same end, so most pairs are told apart without comparing them whole.
pub fn same_key(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len() && a.last() == b.last() && a == b
}

/// `object[key] = value` on a plain object, keeping JavaScript's key order.
pub fn set_key(entries: &mut Vec<(Vec<u16>, Json)>, key: Vec<u16>, value: Json) {
    if let Some(slot) = entries.iter_mut().find(|(k, _)| same_key(k, &key)) {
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

/// An array or object being filled; an object holds the key its next value goes under.
enum Open {
    Arr(Vec<Json>),
    Obj(Vec<(Vec<u16>, Json)>, Vec<u16>),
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

    /// Skips whitespace and takes `unit` if it comes next.
    fn take(&mut self, unit: u8) -> bool {
        self.ws();
        let found = self.peek() == Some(u16::from(unit));
        if found {
            self.i += 1;
        }
        found
    }

    fn word(&mut self, text: &str, value: Json) -> Option<Json> {
        for b in text.bytes() {
            if self.peek()? != u16::from(b) {
                return None;
            }
            self.i += 1;
        }
        Some(value)
    }

    fn digits(&mut self) -> usize {
        let start = self.i;
        while matches!(self.peek(), Some(0x30..=0x39)) {
            self.i += 1;
        }
        self.i - start
    }

    fn number(&mut self) -> Option<Json> {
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
        // Every unit in the span is an ASCII digit, sign, point or exponent letter.
        let text: String = self.s[start..self.i]
            .iter()
            .filter_map(|&u| char::from_u32(u32::from(u)))
            .collect();
        text.parse::<f64>().ok().map(Json::Num)
    }

    /// A string literal; the cursor is on its opening quote.
    fn string(&mut self) -> Option<Vec<u16>> {
        if self.peek()? != 0x22 {
            return None;
        }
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
                            let mut code = 0u16;
                            for _ in 0..4 {
                                let digit =
                                    char::from_u32(u32::from(self.peek()?))?.to_digit(16)?;
                                code = code * 16 + u16::try_from(digit).ok()?;
                                self.i += 1;
                            }
                            code
                        }
                        _ => return None,
                    });
                }
                0..=0x1F => return None,
                _ => out.push(u),
            }
        }
    }

    /// `"key" :` inside an object.
    fn key(&mut self) -> Option<Vec<u16>> {
        self.ws();
        let key = self.string()?;
        self.take(b':').then_some(key)
    }

    /// A whole value, holding open arrays and objects on a stack instead of recursing.
    fn value(&mut self) -> Option<Json> {
        let mut open: Vec<Open> = Vec::new();
        loop {
            self.ws();
            let mut value = match self.peek()? {
                0x5B => {
                    self.i += 1;
                    if self.take(b']') {
                        Json::Arr(Vec::new())
                    } else {
                        open.push(Open::Arr(Vec::new()));
                        continue;
                    }
                }
                0x7B => {
                    self.i += 1;
                    if self.take(b'}') {
                        Json::Obj(Vec::new())
                    } else {
                        open.push(Open::Obj(Vec::new(), self.key()?));
                        continue;
                    }
                }
                0x22 => Json::Str(self.string()?),
                0x74 => self.word("true", Json::Bool(true))?,
                0x66 => self.word("false", Json::Bool(false))?,
                0x6E => self.word("null", Json::Null)?,
                _ => self.number()?,
            };
            // Put the value in its container; close each container that ends after it.
            loop {
                match open.last_mut() {
                    None => return Some(value),
                    Some(Open::Arr(items)) => {
                        items.push(value);
                        if self.take(b',') {
                            break;
                        }
                        if !self.take(b']') {
                            return None;
                        }
                        value = Json::Arr(mem::take(items));
                    }
                    Some(Open::Obj(entries, key)) => {
                        set_key(entries, mem::take(key), value);
                        if self.take(b',') {
                            *key = self.key()?;
                            break;
                        }
                        if !self.take(b'}') {
                            return None;
                        }
                        value = Json::Obj(mem::take(entries));
                    }
                }
                open.pop();
            }
        }
    }
}

/// `JSON.parse(text)` without a reviver, or `None` where it throws `SyntaxError`.
pub fn parse(text: &[u16]) -> Option<Json> {
    let mut p = Parser { s: text, i: 0 };
    let value = p.value()?;
    p.ws();
    (p.i == text.len()).then_some(value)
}

/// `Number.prototype.toString()` (`String(x)`): `NaN`, `Infinity`, `0` for `-0`, `1e+21`,
/// `5e-324`, and otherwise the shortest digits that read back as `x`.
pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if x == 0.0 {
        return "0".into();
    }
    // Ryu prints the shortest round-trip digits, the even one on a tie as V8 does, either
    // plainly (`0.001`, `123.5`) or as `1.5e-7`.
    let mut buffer = ryu::Buffer::new();
    let printed = buffer.format_finite(x.abs());
    let (mantissa, exp) = printed.split_once('e').unwrap_or((printed, "0"));
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all = format!("{int}{frac}");
    let lead = all.len() - all.trim_start_matches('0').len();
    let digits = all[lead..].trim_end_matches('0').to_owned();
    let k = digits.len() as i64;
    let n = int.len() as i64 - lead as i64 + exp.parse::<i64>().unwrap_or(0);
    let mut out = String::with_capacity(digits.len() + 8);
    if x < 0.0 {
        out.push('-');
    }
    if k <= n && n <= 21 {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        let (int, frac) = digits.split_at(n as usize);
        out.push_str(int);
        out.push('.');
        out.push_str(frac);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-n) as usize));
        out.push_str(&digits);
    } else {
        let (first, rest) = digits.split_at(1);
        out.push_str(first);
        if !rest.is_empty() {
            out.push('.');
            out.push_str(rest);
        }
        out.push_str(&format!(
            "e{}{}",
            if n > 0 { '+' } else { '-' },
            (n - 1).abs()
        ));
    }
    out
}

/// `JSON.stringify`'s quoting: short escapes, `\u00xx` for other controls and for lone
/// surrogates, everything else as it is.
pub fn quote(s: &[u16], out: &mut Vec<u16>) {
    out.push(0x22);
    let mut i = 0;
    while i < s.len() {
        let u = s[i];
        let short = match u {
            0x22 => Some(b'"'),
            0x5C => Some(b'\\'),
            0x08 => Some(b'b'),
            0x0C => Some(b'f'),
            0x0A => Some(b'n'),
            0x0D => Some(b'r'),
            0x09 => Some(b't'),
            _ => None,
        };
        let paired = (0xD800..=0xDBFF).contains(&u)
            && s.get(i + 1).is_some_and(|n| (0xDC00..=0xDFFF).contains(n));
        if let Some(c) = short {
            out.extend([0x5C, u16::from(c)]);
        } else if paired {
            out.extend([u, s[i + 1]]);
            i += 1;
        } else if u <= 0x1F || (0xD800..=0xDFFF).contains(&u) {
            out.extend(format!("\\u{u:04x}").encode_utf16());
        } else {
            out.push(u);
        }
        i += 1;
    }
    out.push(0x22);
}

/// What is left to print: a value, or literal text between values.
enum Step<'a> {
    Value(&'a Json),
    Unit(u16),
    Key(&'a [u16]),
}

/// `JSON.stringify(value)` without a replacer or indent.
pub fn stringify(value: &Json) -> Vec<u16> {
    let mut out = Vec::new();
    let mut todo = vec![Step::Value(value)];
    while let Some(step) = todo.pop() {
        let value = match step {
            Step::Unit(u) => {
                out.push(u);
                continue;
            }
            Step::Key(key) => {
                quote(key, &mut out);
                out.push(0x3A);
                continue;
            }
            Step::Value(value) => value,
        };
        match value {
            Json::Null => out.extend("null".encode_utf16()),
            Json::Bool(b) => out.extend(if *b { "true" } else { "false" }.encode_utf16()),
            Json::Num(n) if n.is_finite() => out.extend(number_to_string(*n).encode_utf16()),
            Json::Num(_) => out.extend("null".encode_utf16()),
            Json::Str(s) => quote(s, &mut out),
            Json::Arr(items) => {
                out.push(0x5B);
                todo.push(Step::Unit(0x5D));
                for (i, item) in items.iter().enumerate().rev() {
                    todo.push(Step::Value(item));
                    if i > 0 {
                        todo.push(Step::Unit(0x2C));
                    }
                }
            }
            Json::Obj(entries) => {
                out.push(0x7B);
                todo.push(Step::Unit(0x7D));
                for (i, (key, item)) in entries.iter().enumerate().rev() {
                    todo.push(Step::Value(item));
                    todo.push(Step::Key(key));
                    if i > 0 {
                        todo.push(Step::Unit(0x2C));
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn keeps_negative_zero_and_reads_overflow_as_infinity() {
        let parsed = parse(&u("[-0,1e400]"));
        let Some(Json::Arr(items)) = &parsed else {
            panic!("an array: {parsed:?}");
        };
        assert!(matches!(items[0], Json::Num(z) if z == 0.0 && z.is_sign_negative()));
        assert_eq!(items[1], Json::Num(f64::INFINITY));
    }

    #[test]
    fn set_key_orders_as_javascript() {
        let mut entries = Vec::new();
        for (key, n) in [("b", 1.0), ("7", 2.0), ("a", 3.0), ("3", 4.0), ("b", 5.0)] {
            set_key(&mut entries, u(key), Json::Num(n));
        }
        let keys: Vec<String> = entries
            .iter()
            .map(|(k, _)| String::from_utf16_lossy(k))
            .collect();
        assert_eq!(keys, ["3", "7", "b", "a"]);
        assert_eq!(Json::Obj(entries).get("b"), Some(&Json::Num(5.0)));
    }
}
