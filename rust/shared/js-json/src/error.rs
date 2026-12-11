//! The message V8 gives `JSON.parse` for text that is not JSON (`JsonParser::ReportUnexpectedToken`
//! in `json-parser.cc`, Node 20 and later), which Valibot's `parseJson` and callers print.

#[derive(Clone, Copy, PartialEq)]
enum Tok {
    Str,
    Num,
    LBrace,
    RBrace,
    LBrack,
    RBrack,
    Colon,
    Comma,
    True,
    False,
    Null,
    Ws,
    Illegal,
    Eos,
}

/// The specific messages the parser passes along with a token.
#[derive(Clone, Copy)]
enum Msg {
    PropNameOrRBrace,
    CommaOrRBrack,
    CommaOrRBrace,
    ColonAfterProperty,
    DoubleQuotedProperty,
    ExponentMissing,
    UnterminatedFraction,
    NoNumberAfterMinus,
    UnterminatedString,
    BadControl,
    BadEscaped,
    BadUnicode,
    NonWhitespaceAfter,
}

impl Msg {
    fn text(self) -> &'static str {
        match self {
            Msg::PropNameOrRBrace => "Expected property name or '}' in JSON",
            Msg::CommaOrRBrack => "Expected ',' or ']' after array element in JSON",
            Msg::CommaOrRBrace => "Expected ',' or '}' after property value in JSON",
            Msg::ColonAfterProperty => "Expected ':' after property name in JSON",
            Msg::DoubleQuotedProperty => "Expected double-quoted property name in JSON",
            Msg::ExponentMissing => "Exponent part is missing a number in JSON",
            Msg::UnterminatedFraction => "Unterminated fractional number in JSON",
            Msg::NoNumberAfterMinus => "No number after minus sign in JSON",
            Msg::UnterminatedString => "Unterminated string in JSON",
            Msg::BadControl => "Bad control character in string literal in JSON",
            Msg::BadEscaped => "Bad escaped character in JSON",
            Msg::BadUnicode => "Bad Unicode escape in JSON",
            Msg::NonWhitespaceAfter => "Unexpected non-whitespace character after JSON",
        }
    }
}

const MAX_CONTEXT: usize = 10;
const MIN_LENGTH_FOR_CONTEXT: usize = MAX_CONTEXT * 2 + 1;

struct Scan<'a> {
    s: &'a [u16],
    i: usize,
}

type Fail = Vec<u16>;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn cat(parts: &[&[u16]]) -> Vec<u16> {
    parts.concat()
}

impl Scan<'_> {
    fn tok_at(&self, at: usize) -> Tok {
        let Some(c) = self.s.get(at) else {
            return Tok::Eos;
        };
        match u8::try_from(*c) {
            Ok(b'"') => Tok::Str,
            Ok(b'0'..=b'9' | b'-') => Tok::Num,
            Ok(b'{') => Tok::LBrace,
            Ok(b'}') => Tok::RBrace,
            Ok(b'[') => Tok::LBrack,
            Ok(b']') => Tok::RBrack,
            Ok(b':') => Tok::Colon,
            Ok(b',') => Tok::Comma,
            Ok(b't') => Tok::True,
            Ok(b'f') => Tok::False,
            Ok(b'n') => Tok::Null,
            Ok(b' ' | b'\t' | b'\r' | b'\n') => Tok::Ws,
            _ => Tok::Illegal,
        }
    }

    fn peek(&self) -> Tok {
        self.tok_at(self.i)
    }

    fn skip_ws(&mut self) {
        while self.peek() == Tok::Ws {
            self.i += 1;
        }
    }

    fn is_digit(&self, at: usize) -> bool {
        self.s.get(at).is_some_and(|c| (0x30..=0x39).contains(c))
    }

    /// `CalculateFileLocation`: the line and column of the error position.
    fn location(&self) -> (usize, usize) {
        let end = self.i.min(self.s.len());
        let (mut line, mut last_break, mut cursor) = (1, 0, 0);
        while cursor < end {
            if self.s[cursor] == 13 && cursor + 1 < end && self.s[cursor + 1] == 10 {
                cursor += 1;
            }
            if self.s[cursor] == 13 || self.s[cursor] == 10 {
                line += 1;
                last_break = cursor + 1;
            }
            cursor += 1;
        }
        (line, 1 + cursor - last_break)
    }

    fn at(&self, message: &str) -> Fail {
        let (line, column) = self.location();
        units(&format!(
            "{message} at position {} (line {line} column {column})",
            self.i
        ))
    }

    fn text(&self, from: usize, to: usize) -> &[u16] {
        &self.s[from..to]
    }

    /// `ReportUnexpectedToken(token, message)`.
    fn fail(&self, token: Tok, message: Option<Msg>) -> Fail {
        if let Some(message) = message {
            return self.at(message.text());
        }
        match token {
            Tok::Eos => units("Unexpected end of JSON input"),
            Tok::Num => self.at("Unexpected number in JSON"),
            Tok::Str => self.at("Unexpected string in JSON"),
            _ => {
                let whole = self.text(0, self.s.len());
                let special = ["[object Object]", "NaN", "Infinity", "undefined"];
                if special.iter().any(|word| units(word) == whole) {
                    return cat(&[&units("\""), whole, &units("\" is not valid JSON")]);
                }
                let unit = self.text(self.i, self.i + 1);
                let (pos, len) = (self.i, self.s.len());
                let head = cat(&[&units("Unexpected token '"), unit, &units("', ")]);
                if len < MIN_LENGTH_FOR_CONTEXT {
                    return cat(&[&head, &units("\""), whole, &units("\" is not valid JSON")]);
                }
                let (before, sub, after) = if pos < MAX_CONTEXT {
                    (
                        "\"",
                        self.text(0, pos + MAX_CONTEXT),
                        "\"... is not valid JSON",
                    )
                } else if pos < len - MAX_CONTEXT {
                    (
                        "...\"",
                        self.text(pos - MAX_CONTEXT, pos + MAX_CONTEXT),
                        "\"... is not valid JSON",
                    )
                } else {
                    (
                        "...\"",
                        self.text(pos - MAX_CONTEXT, len),
                        "\" is not valid JSON",
                    )
                };
                cat(&[&head, &units(before), sub, &units(after)])
            }
        }
    }

    /// `Expect(token, message)` after `SkipWhitespace`.
    fn expect_next(&mut self, token: Tok, message: Msg) -> Result<(), Fail> {
        self.skip_ws();
        if self.peek() == token {
            self.i += 1;
            Ok(())
        } else {
            Err(self.fail(self.peek(), Some(message)))
        }
    }

    fn string(&mut self) -> Result<(), Fail> {
        self.i += 1;
        loop {
            let Some(&c) = self.s.get(self.i) else {
                return Err(self.fail(Tok::Eos, Some(Msg::UnterminatedString)));
            };
            if c == 0x22 {
                self.i += 1;
                return Ok(());
            }
            if c == 0x5c {
                self.i += 1;
                let Some(&escaped) = self.s.get(self.i) else {
                    return Err(self.fail(Tok::Eos, None));
                };
                match u8::try_from(escaped) {
                    Ok(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => self.i += 1,
                    Ok(b'u') => {
                        for _ in 0..4 {
                            self.i += 1;
                            let hex = self
                                .s
                                .get(self.i)
                                .and_then(|u| char::from_u32(u32::from(*u)))
                                .is_some_and(|ch| ch.is_ascii_hexdigit());
                            if !hex {
                                return Err(self.fail(Tok::Illegal, Some(Msg::BadUnicode)));
                            }
                        }
                        self.i += 1;
                    }
                    _ => return Err(self.fail(Tok::Illegal, Some(Msg::BadEscaped))),
                }
            } else if c < 0x20 {
                return Err(self.fail(Tok::Illegal, Some(Msg::BadControl)));
            } else {
                self.i += 1;
            }
        }
    }

    fn number(&mut self) -> Result<(), Fail> {
        if self.s[self.i] == 0x2d {
            self.i += 1;
        }
        if self.s.get(self.i) == Some(&0x30) {
            self.i += 1;
            if self.is_digit(self.i) {
                return Err(self.fail(Tok::Num, None));
            }
        } else {
            let start = self.i;
            while self.is_digit(self.i) {
                self.i += 1;
            }
            if start == self.i {
                return Err(self.fail(Tok::Illegal, Some(Msg::NoNumberAfterMinus)));
            }
        }
        if self.s.get(self.i) == Some(&0x2e) {
            self.i += 1;
            if !self.is_digit(self.i) {
                return Err(self.fail(Tok::Illegal, Some(Msg::UnterminatedFraction)));
            }
            while self.is_digit(self.i) {
                self.i += 1;
            }
        }
        if matches!(self.s.get(self.i), Some(0x65 | 0x45)) {
            self.i += 1;
            if matches!(self.s.get(self.i), Some(0x2b | 0x2d)) {
                self.i += 1;
            }
            if !self.is_digit(self.i) {
                return Err(self.fail(Tok::Illegal, Some(Msg::ExponentMissing)));
            }
            while self.is_digit(self.i) {
                self.i += 1;
            }
        }
        Ok(())
    }

    /// `ScanLiteral`: the rest of `true`, `false` or `null`.
    fn literal(&mut self, word: &str) -> Result<(), Fail> {
        self.i += 1;
        for expected in word.bytes().skip(1) {
            match self.s.get(self.i) {
                None => return Err(self.fail(Tok::Eos, None)),
                Some(c) if *c == u16::from(expected) => self.i += 1,
                Some(_) => return Err(self.fail(self.peek(), None)),
            }
        }
        Ok(())
    }

    /// Reads the value at the cursor; `Ok(true)` when it opened an object or array.
    fn value(&mut self, stack: &mut Vec<bool>) -> Result<bool, Fail> {
        self.skip_ws();
        match self.peek() {
            Tok::Str => self.string()?,
            Tok::Num => self.number()?,
            Tok::True => self.literal("true")?,
            Tok::False => self.literal("false")?,
            Tok::Null => self.literal("null")?,
            Tok::LBrace => {
                self.i += 1;
                self.skip_ws();
                if self.peek() == Tok::RBrace {
                    self.i += 1;
                } else {
                    if self.peek() != Tok::Str {
                        return Err(self.fail(self.peek(), Some(Msg::PropNameOrRBrace)));
                    }
                    self.string()?;
                    self.expect_next(Tok::Colon, Msg::ColonAfterProperty)?;
                    stack.push(true);
                    return Ok(true);
                }
            }
            Tok::LBrack => {
                self.i += 1;
                self.skip_ws();
                if self.peek() == Tok::RBrack {
                    self.i += 1;
                } else {
                    stack.push(false);
                    return Ok(true);
                }
            }
            token => return Err(self.fail(token, None)),
        }
        Ok(false)
    }
}

/// The `SyntaxError` message `JSON.parse(text)` throws, or `None` when `text` is JSON. The
/// message can hold a lone surrogate (the unexpected token), which a `String` cannot.
pub fn parse_error_units(text: &[u16]) -> Option<Vec<u16>> {
    let mut scan = Scan { s: text, i: 0 };
    run(&mut scan).err()
}

/// `parse_error_units` as text, a lone surrogate replaced.
pub fn parse_error(text: &[u16]) -> Option<String> {
    parse_error_units(text).map(|units| String::from_utf16_lossy(&units))
}

fn run(scan: &mut Scan<'_>) -> Result<(), Fail> {
    // `true` for an object being read, `false` for an array.
    let mut stack: Vec<bool> = Vec::new();
    let mut need_value = true;
    loop {
        if need_value {
            // A value opened a container: read its first value, which an object's key preceded.
            if scan.value(&mut stack)? {
                continue;
            }
            need_value = false;
        }
        let Some(&in_object) = stack.last() else {
            scan.skip_ws();
            return if scan.peek() == Tok::Eos {
                Ok(())
            } else {
                Err(scan.fail(scan.peek(), Some(Msg::NonWhitespaceAfter)))
            };
        };
        scan.skip_ws();
        if scan.peek() == Tok::Comma {
            scan.i += 1;
            if in_object {
                scan.skip_ws();
                if scan.peek() != Tok::Str {
                    return Err(scan.fail(scan.peek(), Some(Msg::DoubleQuotedProperty)));
                }
                scan.string()?;
                scan.expect_next(Tok::Colon, Msg::ColonAfterProperty)?;
            }
            need_value = true;
        } else if in_object {
            if scan.peek() != Tok::RBrace {
                return Err(scan.fail(scan.peek(), Some(Msg::CommaOrRBrace)));
            }
            scan.i += 1;
            stack.pop();
        } else {
            if scan.peek() != Tok::RBrack {
                return Err(scan.fail(scan.peek(), Some(Msg::CommaOrRBrack)));
            }
            scan.i += 1;
            stack.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_error;

    fn message(text: &str) -> Option<String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        parse_error(&units)
    }

    #[test]
    fn names_what_v8_names() {
        let cases = [
            ("", "Unexpected end of JSON input"),
            (
                "{",
                "Expected property name or '}' in JSON at position 1 (line 1 column 2)",
            ),
            ("[", "Unexpected end of JSON input"),
            (
                "[1",
                "Expected ',' or ']' after array element in JSON at position 2 (line 1 column 3)",
            ),
            (
                "{\"a\":1",
                "Expected ',' or '}' after property value in JSON at position 6 (line 1 column 7)",
            ),
            (
                "{\"a\"",
                "Expected ':' after property name in JSON at position 4 (line 1 column 5)",
            ),
            (
                "{\"a\":1,}",
                "Expected double-quoted property name in JSON at position 7 (line 1 column 8)",
            ),
            ("[1,]", "Unexpected token ']', \"[1,]\" is not valid JSON"),
            (
                "01",
                "Unexpected number in JSON at position 1 (line 1 column 2)",
            ),
            (
                "-",
                "No number after minus sign in JSON at position 1 (line 1 column 2)",
            ),
            (
                "1.",
                "Unterminated fractional number in JSON at position 2 (line 1 column 3)",
            ),
            (
                "1e+",
                "Exponent part is missing a number in JSON at position 3 (line 1 column 4)",
            ),
            (
                "\"abc",
                "Unterminated string in JSON at position 4 (line 1 column 5)",
            ),
            (
                "\"a\nb\"",
                "Bad control character in string literal in JSON at position 2 (line 1 column 3)",
            ),
            (
                "\"a\\x\"",
                "Bad escaped character in JSON at position 3 (line 1 column 4)",
            ),
            (
                "\"\\u12G4\"",
                "Bad Unicode escape in JSON at position 5 (line 1 column 6)",
            ),
            ("\"\\", "Unexpected end of JSON input"),
            (
                "tru1",
                "Unexpected number in JSON at position 3 (line 1 column 4)",
            ),
            ("nul", "Unexpected end of JSON input"),
            (
                "1 2",
                "Unexpected non-whitespace character after JSON at position 2 (line 1 column 3)",
            ),
            ("NaN", "\"NaN\" is not valid JSON"),
            (
                "not json",
                "Unexpected token 'o', \"not json\" is not valid JSON",
            ),
            (
                "[\"a\"\n,\n\"b\"\r\n x]",
                "Expected ',' or ']' after array element in JSON at position 13 (line 4 column 2)",
            ),
            (
                "abcdefghijklmnopqrstuvwxyzX",
                "Unexpected token 'a', \"abcdefghij\"... is not valid JSON",
            ),
            (
                "[\"abcdefghijklmnopqrstuvwxyz\",x,\"abcdefghijklmnopqrstuvwxyz\"]",
                "Unexpected token 'x', ...\"stuvwxyz\",x,\"abcdefg\"... is not valid JSON",
            ),
            (
                "{\"abcdefghijklmnopqrstuvwxyz\":xyz}",
                "Unexpected token 'x', ...\"stuvwxyz\":xyz}\" is not valid JSON",
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(message(text).as_deref(), Some(expected), "{text:?}");
        }
    }

    #[test]
    fn accepts_json() {
        for text in [
            "0",
            "-1.5e+3",
            "\"\\ud800\"",
            "[]",
            "{}",
            " [1, {\"a\": [true, false, null]}] \n",
        ] {
            assert_eq!(message(text), None, "{text:?}");
        }
    }
}
