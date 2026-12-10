//! The message V8's `JSON.parse` throws for text it refuses (`src/json/json-parser.cc`, Node 26):
//! which token it stops at, the message template for that place, and the position, line and
//! column it reports. Valibot's `parseJson` puts this message in its issue, so the `.pen` reader's
//! error shows it.

const MAX_CONTEXT: usize = 10;
const MIN_LENGTH_FOR_CONTEXT: usize = MAX_CONTEXT * 2 + 1;

#[derive(Clone, Copy, PartialEq)]
enum Token {
    Eos,
    Number,
    String,
    Other,
}

/// V8's `one_char_json_tokens` class of the unit at `at`, as `ReportUnexpectedToken` needs it.
fn token_at(text: &[u16], at: usize) -> Token {
    match text.get(at) {
        None => Token::Eos,
        Some(&u) if u == u16::from(b'"') => Token::String,
        Some(&u) if u == u16::from(b'-') || (u16::from(b'0')..=u16::from(b'9')).contains(&u) => {
            Token::Number
        }
        Some(_) => Token::Other,
    }
}

/// Why parsing stopped: the place and the message template, when the parser names one.
struct Stop {
    at: usize,
    message: Option<&'static str>,
}

fn stop(at: usize, message: &'static str) -> Stop {
    Stop {
        at,
        message: Some(message),
    }
}

fn unexpected(at: usize) -> Stop {
    Stop { at, message: None }
}

const UNITS_SPECIAL: [&str; 4] = ["NaN", "Infinity", "undefined", "[object Object]"];

/// `CalculateFileLocation`: the line and column of `at`, `\r\n` counting as one break.
fn location(text: &[u16], at: usize) -> (usize, usize) {
    let (cr, lf) = (u16::from(b'\r'), u16::from(b'\n'));
    let mut line = 1;
    let mut last_break = 0;
    let mut i = 0;
    while i < at {
        if text[i] == cr && i + 1 < at && text[i + 1] == lf {
            i += 1;
        }
        if text[i] == cr || text[i] == lf {
            line += 1;
            last_break = i + 1;
        }
        i += 1;
    }
    (line, 1 + i - last_break)
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// The message of the stop, as UTF-16 (it may quote a lone surrogate of the source).
fn message(text: &[u16], stop: &Stop) -> Vec<u16> {
    let at = stop.at;
    let positioned = |template: &str| {
        let (line, column) = location(text, at);
        // Only the trailing-text template names JSON itself: "... after JSON at position".
        let place = if template.ends_with("JSON") {
            ""
        } else {
            " in JSON"
        };
        units(&format!(
            "{template}{place} at position {at} (line {line} column {column})"
        ))
    };
    if let Some(template) = stop.message {
        return positioned(template);
    }
    match token_at(text, at) {
        Token::Eos => units("Unexpected end of JSON input"),
        Token::Number => positioned("Unexpected number"),
        Token::String => positioned("Unexpected string"),
        Token::Other => {
            if UNITS_SPECIAL.iter().any(|special| units(special) == text) {
                let mut out = units("\"");
                out.extend_from_slice(text);
                out.extend(units("\" is not valid JSON"));
                return out;
            }
            let mut out = units("Unexpected token '");
            out.push(text[at]);
            out.extend(units("', "));
            let length = text.len();
            let (start, end, before, after) = if length < MIN_LENGTH_FOR_CONTEXT {
                (0, length, "\"", "\"")
            } else if at < MAX_CONTEXT {
                (0, at + MAX_CONTEXT, "\"", "\"...")
            } else if at < length - MAX_CONTEXT {
                (at - MAX_CONTEXT, at + MAX_CONTEXT, "...\"", "\"...")
            } else {
                (at - MAX_CONTEXT, length, "...\"", "\"")
            };
            out.extend(units(before));
            out.extend_from_slice(&text[start..end.min(length)]);
            out.extend(units(after));
            out.extend(units(" is not valid JSON"));
            out
        }
    }
}

struct Scanner<'a> {
    s: &'a [u16],
    i: usize,
}

fn is_ws(u: u16) -> bool {
    u == 0x20 || u == 0x09 || u == 0x0A || u == 0x0D
}

fn is_digit(u: Option<u16>) -> bool {
    u.is_some_and(|u| (u16::from(b'0')..=u16::from(b'9')).contains(&u))
}

fn is_hex(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(|c| c.is_ascii_hexdigit())
}

enum Frame {
    Object,
    Array,
}

impl Scanner<'_> {
    fn peek(&self) -> Option<u16> {
        self.s.get(self.i).copied()
    }

    fn is(&self, c: u8) -> bool {
        self.peek() == Some(u16::from(c))
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(is_ws) {
            self.i += 1;
        }
    }

    /// `ExpectNext(token, message)`: past whitespace, the unit `c` or a stop.
    fn expect(&mut self, c: u8, message: &'static str) -> Result<(), Stop> {
        self.skip_ws();
        if self.is(c) {
            self.i += 1;
            Ok(())
        } else {
            Err(stop(self.i, message))
        }
    }

    /// `ScanJsonString`, the cursor on the opening quote.
    fn string(&mut self) -> Result<(), Stop> {
        self.i += 1;
        loop {
            let Some(u) = self.peek() else {
                return Err(stop(self.i, "Unterminated string"));
            };
            if u == u16::from(b'"') {
                self.i += 1;
                return Ok(());
            }
            if u < 0x20 {
                return Err(stop(self.i, "Bad control character in string literal"));
            }
            if u == u16::from(b'\\') {
                self.i += 1;
                let Some(e) = self.peek() else {
                    return Err(unexpected(self.i));
                };
                if e == u16::from(b'u') {
                    self.i += 1;
                    for _ in 0..4 {
                        match self.peek() {
                            Some(h) if is_hex(h) => self.i += 1,
                            _ => return Err(stop(self.i, "Bad Unicode escape")),
                        }
                    }
                    continue;
                }
                if !b"\"\\/bfnrt".iter().any(|&c| u16::from(c) == e) {
                    return Err(stop(self.i, "Bad escaped character"));
                }
            }
            self.i += 1;
        }
    }

    /// `ParseJsonNumber`, the cursor on `-` or a digit.
    fn number(&mut self) -> Result<(), Stop> {
        if self.is(b'-') {
            self.i += 1;
            if !is_digit(self.peek()) {
                return Err(stop(self.i, "No number after minus sign"));
            }
        }
        if self.is(b'0') {
            self.i += 1;
            if is_digit(self.peek()) {
                return Err(unexpected(self.i));
            }
        } else {
            while is_digit(self.peek()) {
                self.i += 1;
            }
        }
        if self.is(b'.') {
            self.i += 1;
            if !is_digit(self.peek()) {
                return Err(stop(self.i, "Unterminated fractional number"));
            }
            while is_digit(self.peek()) {
                self.i += 1;
            }
        }
        if self.is(b'e') || self.is(b'E') {
            self.i += 1;
            if self.is(b'+') || self.is(b'-') {
                self.i += 1;
            }
            if !is_digit(self.peek()) {
                return Err(stop(self.i, "Exponent part is missing a number"));
            }
            while is_digit(self.peek()) {
                self.i += 1;
            }
        }
        Ok(())
    }

    /// `ScanLiteral(word)`: the first unit that differs stops as the token it starts.
    fn literal(&mut self, word: &str) -> Result<(), Stop> {
        for c in word.bytes() {
            if !self.is(c) {
                return Err(unexpected(self.i));
            }
            self.i += 1;
        }
        Ok(())
    }

    /// One value, the cursor past whitespace; an object or array pushes a frame instead.
    fn value(&mut self, stack: &mut Vec<Frame>) -> Result<bool, Stop> {
        self.skip_ws();
        match self.peek().and_then(|u| u8::try_from(u).ok()) {
            Some(b'"') => self.string()?,
            Some(b'-' | b'0'..=b'9') => self.number()?,
            Some(b't') => self.literal("true")?,
            Some(b'f') => self.literal("false")?,
            Some(b'n') => self.literal("null")?,
            Some(b'{') => {
                self.i += 1;
                self.skip_ws();
                if self.is(b'}') {
                    self.i += 1;
                    return Ok(true);
                }
                if !self.is(b'"') {
                    return Err(stop(self.i, "Expected property name or '}'"));
                }
                self.string()?;
                self.expect(b':', "Expected ':' after property name")?;
                stack.push(Frame::Object);
                return Ok(false);
            }
            Some(b'[') => {
                self.i += 1;
                self.skip_ws();
                if self.is(b']') {
                    self.i += 1;
                    return Ok(true);
                }
                stack.push(Frame::Array);
                return Ok(false);
            }
            _ => return Err(unexpected(self.i)),
        }
        Ok(true)
    }

    fn document(&mut self) -> Result<(), Stop> {
        let mut stack = Vec::new();
        'values: loop {
            if !self.value(&mut stack)? {
                continue;
            }
            // A value ended: close the containers it ends.
            loop {
                match stack.last() {
                    None => break 'values,
                    Some(Frame::Object) => {
                        self.skip_ws();
                        if self.is(b',') {
                            self.i += 1;
                            self.skip_ws();
                            if !self.is(b'"') {
                                return Err(stop(self.i, "Expected double-quoted property name"));
                            }
                            self.string()?;
                            self.expect(b':', "Expected ':' after property name")?;
                            continue 'values;
                        }
                        self.expect(b'}', "Expected ',' or '}' after property value")?;
                        stack.pop();
                    }
                    Some(Frame::Array) => {
                        self.skip_ws();
                        if self.is(b',') {
                            self.i += 1;
                            continue 'values;
                        }
                        self.expect(b']', "Expected ',' or ']' after array element")?;
                        stack.pop();
                    }
                }
            }
        }
        self.skip_ws();
        if self.peek().is_some() {
            return Err(stop(
                self.i,
                "Unexpected non-whitespace character after JSON",
            ));
        }
        Ok(())
    }
}

/// The message `JSON.parse(text)` throws, or `None` when it reads `text`.
pub fn json_parse_error(text: &[u16]) -> Option<Vec<u16>> {
    let mut scanner = Scanner { s: text, i: 0 };
    scanner.document().err().map(|stop| message(text, &stop))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(text: &str) -> String {
        json_parse_error(&units(text)).map_or_else(|| "OK".into(), |m| String::from_utf16_lossy(&m))
    }

    #[test]
    fn matches_node_messages() {
        assert_eq!(
            err("\"abc"),
            "Unterminated string in JSON at position 4 (line 1 column 5)"
        );
        assert_eq!(
            err("\"a\\x\""),
            "Bad escaped character in JSON at position 3 (line 1 column 4)"
        );
        assert_eq!(err("\"a\\"), "Unexpected end of JSON input");
        assert_eq!(
            err("-01"),
            "Unexpected number in JSON at position 2 (line 1 column 3)"
        );
        assert_eq!(
            err("trux"),
            "Unexpected token 'x', \"trux\" is not valid JSON"
        );
        assert_eq!(
            err("{\"a\":1,}"),
            "Expected double-quoted property name in JSON at position 7 (line 1 column 8)"
        );
        assert_eq!(
            err("[1,]"),
            "Unexpected token ']', \"[1,]\" is not valid JSON"
        );
        assert_eq!(err("NaN"), "\"NaN\" is not valid JSON");
        assert_eq!(
            err("abcdefghijklmnopqrstu"),
            "Unexpected token 'a', \"abcdefghij\"... is not valid JSON"
        );
        assert_eq!(
            err("{\"a\":1}\n\r\n x"),
            "Unexpected non-whitespace character after JSON at position 11 (line 3 column 2)"
        );
        assert_eq!(err("{\"a\":[1,{\"b\":null}]}"), "OK");
    }
}
