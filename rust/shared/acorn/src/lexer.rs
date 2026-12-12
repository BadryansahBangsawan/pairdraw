//! acorn 8.18.0's tokenizer (`dist/acorn.mjs`): token state, whitespace, comments, words,
//! numbers, strings, templates, regular expressions and operators. Parsing options are the ones
//! the app passes through `parseModule`: a module, `"latest"` (acorn's `1e8`), no locations and
//! no comment/token callbacks, which is why line counters and the callback paths are absent.

use crate::is_identifier_char;
use crate::is_identifier_start;
use crate::token::{keyword_type, Type};

pub type Units = Vec<u16>;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    None,
    Num(f64),
    BigInt(String),
    Str(Units),
    Word(Units),
    Regex { pattern: Units, flags: Units },
    Op(Units),
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Type,
    pub value: Value,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ctx {
    BStat,
    BExpr,
    BTmpl,
    PStat,
    PExpr,
    QTmpl,
    FStat,
    FExpr,
    FExprGen,
    FGen,
}

impl Ctx {
    fn is_expr(self) -> bool {
        matches!(
            self,
            Ctx::BExpr | Ctx::PExpr | Ctx::QTmpl | Ctx::FExpr | Ctx::FExprGen
        )
    }

    fn token(self) -> &'static str {
        match self {
            Ctx::BStat | Ctx::BExpr => "{",
            Ctx::BTmpl => "${",
            Ctx::PStat | Ctx::PExpr => "(",
            Ctx::QTmpl => "`",
            Ctx::FStat | Ctx::FExpr | Ctx::FExprGen | Ctx::FGen => "function",
        }
    }

    fn preserve_space(self) -> bool {
        matches!(self, Ctx::QTmpl)
    }

    fn generator(self) -> bool {
        matches!(self, Ctx::FExprGen | Ctx::FGen)
    }
}

pub struct Lexer {
    pub input: Units,
    pub ecma_version: i32,
    pub in_module: bool,
    pub strict: bool,
    pub pos: usize,
    pub start: usize,
    pub end: usize,
    pub kind: Type,
    pub value: Value,
    pub context: Vec<Ctx>,
    pub expr_allowed: bool,
    pub last_tok_start: usize,
    pub last_tok_end: usize,
    pub contains_esc: bool,
    pub in_template_element: bool,
    pub in_type: bool,
    /// The RegExp literal validation state, created on the first regex literal.
    pub regexp_state: Option<crate::regexp::ValidationState>,
}

#[derive(Clone)]
pub struct LexerSnapshot {
    pub pos: usize,
    pub start: usize,
    pub end: usize,
    pub kind: Type,
    pub value: Value,
    pub context: Vec<Ctx>,
    pub expr_allowed: bool,
    pub last_tok_start: usize,
    pub last_tok_end: usize,
    pub contains_esc: bool,
    pub in_template_element: bool,
    pub in_type: bool,
}

pub fn units(text: &str) -> Units {
    text.encode_utf16().collect()
}

pub fn spell(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// `codePointToString`.
pub fn code_point_to_string(code: u32) -> Units {
    if code <= 0xffff {
        vec![code as u16]
    } else {
        let code = code - 0x10000;
        vec![
            ((code >> 10) + 0xd800) as u16,
            ((code & 1023) + 0xdc00) as u16,
        ]
    }
}

/// `isNewLine`.
pub fn is_new_line(code: u16) -> bool {
    matches!(code, 10 | 13 | 0x2028 | 0x2029)
}

pub fn has_line_break_at(input: &[u16], from: usize, to: usize) -> bool {
    input[from.min(input.len())..to.min(input.len())]
        .iter()
        .copied()
        .any(is_new_line)
}

fn has_line_break(units: &[u16]) -> bool {
    units.iter().copied().any(is_new_line)
}

fn non_ascii_whitespace(code: u16) -> bool {
    matches!(
        code,
        0x1680 | 0x2000..=0x200a | 0x202f | 0x205f | 0x3000 | 0xfeff
    )
}

/// `getLineInfo`: the 1-based line and 0-based column of an offset.
pub fn get_line_info(input: &[u16], offset: usize) -> (usize, usize) {
    let mut line = 1;
    let mut current = 0;
    loop {
        let mut next_break = None;
        let mut index = current;
        while index < offset {
            let code = input.get(index).copied().unwrap_or(0);
            if is_new_line(code) {
                next_break = Some(
                    if index + 1 < offset && code == 13 && input.get(index + 1) == Some(&10) {
                        index + 2
                    } else {
                        index + 1
                    },
                );
                break;
            }
            index += 1;
        }
        match next_break {
            None => return (line, offset - current),
            Some(next) => {
                line += 1;
                current = next;
            }
        }
    }
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        let input = units(source);
        let mut lexer = Lexer {
            input,
            ecma_version: 100_000_000,
            in_module: true,
            strict: true,
            pos: 0,
            start: 0,
            end: 0,
            kind: Type::Eof,
            value: Value::None,
            context: vec![Ctx::BStat],
            expr_allowed: true,
            last_tok_start: 0,
            last_tok_end: 0,
            contains_esc: false,
            in_template_element: false,
            in_type: false,
            regexp_state: None,
        };
        if lexer.input.first() == Some(&35) && lexer.input.get(1) == Some(&33) {
            lexer.skip_line_comment(2);
        }
        lexer
    }

    pub fn with_options(source: &str, ecma_version: i32) -> Self {
        let mut lexer = Lexer::new(source);
        lexer.ecma_version = ecma_version;
        lexer
    }

    /// `input.charCodeAt(pos)`, or `None` past the end (JavaScript's NaN never equals a code).
    fn at(&self, pos: usize) -> Option<u16> {
        self.input.get(pos).copied()
    }

    fn slice(&self, from: usize, to: usize) -> Units {
        self.input[from.min(self.input.len())..to.min(self.input.len())].to_vec()
    }

    pub fn raise(&self, pos: usize, message: &str) -> String {
        let (line, column) = get_line_info(&self.input, pos);
        format!("{message} ({line}:{column})")
    }

    fn unexpected(&self, pos: usize) -> String {
        self.raise(pos, "Unexpected token")
    }

    /// `nextToken`.
    pub fn next_token(&mut self) -> Result<(), String> {
        let cur_context = *self.context.last().unwrap_or(&Ctx::BStat);
        if !cur_context.preserve_space() {
            self.skip_space()?;
        }
        self.start = self.pos;
        if self.pos >= self.input.len() {
            return self.finish_token(Type::Eof, Value::None);
        }
        if cur_context == Ctx::QTmpl {
            return self.try_read_template_token();
        }
        let code = self.full_char_code_at_pos();
        self.read_token(code)
    }

    fn read_token(&mut self, code: u32) -> Result<(), String> {
        if is_identifier_start(code, self.ecma_version >= 6) || code == 92 {
            return self.read_word();
        }
        self.get_token_from_code(code)
    }

    fn full_char_code_at(&self, pos: usize) -> u32 {
        let code = self.at(pos).unwrap_or(0) as u32;
        if code <= 0xd7ff || code >= 0xdc00 {
            return code;
        }
        let next = self.at(pos + 1).unwrap_or(0) as u32;
        if next <= 0xdbff || next >= 0xe000 {
            code
        } else {
            (code << 10) + next - 0x35fdc00
        }
    }

    fn full_char_code_at_pos(&self) -> u32 {
        self.full_char_code_at(self.pos)
    }

    fn skip_block_comment(&mut self) -> Result<(), String> {
        let start = self.pos;
        self.pos += 2;
        let mut end = None;
        while self.pos + 1 < self.input.len() {
            if self.input[self.pos] == 42 && self.input[self.pos + 1] == 47 {
                end = Some(self.pos);
                break;
            }
            self.pos += 1;
        }
        let Some(end) = end else {
            return Err(self.raise(start, "Unterminated comment"));
        };
        self.pos = end + 2;
        Ok(())
    }

    fn skip_line_comment(&mut self, start_skip: usize) {
        self.pos += start_skip;
        while self.pos < self.input.len() && !is_new_line(self.at(self.pos).unwrap_or(0)) {
            self.pos += 1;
        }
    }

    fn skip_space(&mut self) -> Result<(), String> {
        'outer: while self.pos < self.input.len() {
            let ch = self.at(self.pos).unwrap_or(0);
            match ch {
                32 | 160 => self.pos += 1,
                13 | 10 | 0x2028 | 0x2029 => {
                    if ch == 13 && self.at(self.pos + 1) == Some(10) {
                        self.pos += 1;
                    }
                    self.pos += 1;
                }
                47 => match self.at(self.pos + 1) {
                    Some(42) => self.skip_block_comment()?,
                    Some(47) => self.skip_line_comment(2),
                    _ => break 'outer,
                },
                _ => {
                    if (ch > 8 && ch < 14) || (ch >= 5760 && non_ascii_whitespace(ch)) {
                        self.pos += 1;
                    } else {
                        break 'outer;
                    }
                }
            }
        }
        Ok(())
    }

    fn finish_token(&mut self, kind: Type, value: Value) -> Result<(), String> {
        self.end = self.pos;
        let previous = self.kind;
        self.kind = kind;
        self.value = value;
        self.update_context(previous);
        Ok(())
    }

    fn update_context(&mut self, previous: Type) {
        use Type::*;
        let kind = self.kind;
        if kind.keyword().is_some() && previous == Dot {
            self.expr_allowed = false;
            return;
        }
        match kind {
            ParenR | BraceR => {
                if self.context.len() == 1 {
                    self.expr_allowed = true;
                    return;
                }
                let mut out = self.context.pop().unwrap_or(Ctx::BStat);
                if out == Ctx::BStat
                    && self
                        .context
                        .last()
                        .is_some_and(|ctx| ctx.token() == "function")
                {
                    out = self.context.pop().unwrap_or(Ctx::BStat);
                }
                self.expr_allowed = !out.is_expr();
            }
            BraceL => {
                self.context.push(if self.brace_is_block(previous) {
                    Ctx::BStat
                } else {
                    Ctx::BExpr
                });
                self.expr_allowed = true;
            }
            DollarBraceL => {
                self.context.push(Ctx::BTmpl);
                self.expr_allowed = true;
            }
            ParenL => {
                let statement_parens = matches!(previous, If | For | With | While);
                self.context.push(if statement_parens {
                    Ctx::PStat
                } else {
                    Ctx::PExpr
                });
                self.expr_allowed = true;
            }
            IncDec => {}
            Function | Class => {
                let inside = previous.before_expr()
                    && previous != Else
                    && !(previous == Semi
                        && self.context.last().is_some_and(|ctx| *ctx != Ctx::PStat))
                    && !(previous == Return
                        && has_line_break(&self.slice(self.last_tok_end, self.start)))
                    && !((previous == Colon || previous == BraceL)
                        && self.context.last() == Some(&Ctx::BStat));
                self.context
                    .push(if inside { Ctx::FExpr } else { Ctx::FStat });
                self.expr_allowed = false;
            }
            Colon => {
                if self
                    .context
                    .last()
                    .is_some_and(|ctx| ctx.token() == "function")
                {
                    self.context.pop();
                }
                self.expr_allowed = true;
            }
            BackQuote => {
                if self.context.last() == Some(&Ctx::QTmpl) {
                    self.context.pop();
                } else {
                    self.context.push(Ctx::QTmpl);
                }
                self.expr_allowed = false;
            }
            Star => {
                if previous == Function {
                    let index = self.context.len().saturating_sub(1);
                    if self.context.get(index) == Some(&Ctx::FExpr) {
                        self.context[index] = Ctx::FExprGen;
                    } else if self.context.get(index).is_some() {
                        self.context[index] = Ctx::FGen;
                    }
                }
                self.expr_allowed = true;
            }
            Name => {
                let mut allowed = false;
                if self.ecma_version >= 6 && previous != Dot {
                    let word = match &self.value {
                        Value::Word(word) => Some(spell(word)),
                        _ => None,
                    };
                    if let Some(word) = word {
                        if (word == "of" && !self.expr_allowed)
                            || (word == "yield" && self.in_generator_context())
                        {
                            allowed = true;
                        }
                    }
                }
                self.expr_allowed = allowed;
            }
            _ => {
                self.expr_allowed = kind.before_expr();
            }
        }
    }

    fn brace_is_block(&self, previous: Type) -> bool {
        let parent = *self.context.last().unwrap_or(&Ctx::BStat);
        if parent == Ctx::FExpr || parent == Ctx::FStat {
            return true;
        }
        if previous == Type::Colon && matches!(parent, Ctx::BStat | Ctx::BExpr) {
            return !parent.is_expr();
        }
        if previous == Type::Return || (previous == Type::Name && self.expr_allowed) {
            return has_line_break(&self.slice(self.last_tok_end, self.start));
        }
        if matches!(
            previous,
            Type::Else | Type::Semi | Type::Eof | Type::ParenR | Type::Arrow
        ) {
            return true;
        }
        if previous == Type::BraceL {
            return parent == Ctx::BStat;
        }
        if matches!(previous, Type::Var | Type::Const | Type::Name) {
            return false;
        }
        !self.expr_allowed
    }

    pub fn in_generator_context(&self) -> bool {
        for ctx in self.context.iter().rev().skip(1) {
            if ctx.token() == "function" {
                return ctx.generator();
            }
        }
        false
    }

    pub fn override_context(&mut self, context: Ctx) {
        if self.context.last() != Some(&context) {
            if let Some(last) = self.context.last_mut() {
                *last = context;
            }
        }
    }

    fn finish_op(&mut self, kind: Type, size: usize) -> Result<(), String> {
        let text = self.slice(self.pos, self.pos + size);
        self.pos += size;
        self.finish_token(kind, Value::Op(text))
    }

    fn read_token_dot(&mut self) -> Result<(), String> {
        let next = self.at(self.pos + 1).unwrap_or(0);
        if (48..=57).contains(&next) {
            return self.read_number(true);
        }
        let next2 = self.at(self.pos + 2).unwrap_or(0);
        if self.ecma_version >= 6 && next == 46 && next2 == 46 {
            self.pos += 3;
            return self.finish_token(Type::Ellipsis, Value::None);
        }
        self.pos += 1;
        self.finish_token(Type::Dot, Value::None)
    }

    fn read_token_slash(&mut self) -> Result<(), String> {
        let next = self.at(self.pos + 1).unwrap_or(0);
        if self.expr_allowed {
            self.pos += 1;
            return self.read_regexp();
        }
        if next == 61 {
            return self.finish_op(Type::Assign, 2);
        }
        self.finish_op(Type::Slash, 1)
    }

    fn read_token_mult_modulo_exp(&mut self, code: u32) -> Result<(), String> {
        let mut next = self.at(self.pos + 1).unwrap_or(0);
        let mut size = 1;
        let mut kind = if code == 42 { Type::Star } else { Type::Modulo };
        if self.ecma_version >= 7 && code == 42 && next == 42 {
            size += 1;
            kind = Type::StarStar;
            next = self.at(self.pos + 2).unwrap_or(0);
        }
        if next == 61 {
            return self.finish_op(Type::Assign, size + 1);
        }
        self.finish_op(kind, size)
    }

    fn read_token_pipe_amp(&mut self, code: u32) -> Result<(), String> {
        let next = self.at(self.pos + 1).unwrap_or(0);
        if u32::from(next) == code {
            if self.ecma_version >= 12 && self.at(self.pos + 2) == Some(61) {
                return self.finish_op(Type::Assign, 3);
            }
            return self.finish_op(
                if code == 124 {
                    Type::LogicalOr
                } else {
                    Type::LogicalAnd
                },
                2,
            );
        }
        if next == 61 {
            return self.finish_op(Type::Assign, 2);
        }
        self.finish_op(
            if code == 124 {
                Type::BitwiseOr
            } else {
                Type::BitwiseAnd
            },
            1,
        )
    }

    fn read_token_caret(&mut self) -> Result<(), String> {
        if self.at(self.pos + 1) == Some(61) {
            return self.finish_op(Type::Assign, 2);
        }
        self.finish_op(Type::BitwiseXor, 1)
    }

    fn read_token_plus_min(&mut self, code: u32) -> Result<(), String> {
        let next = self.at(self.pos + 1).unwrap_or(0);
        if u32::from(next) == code {
            if next == 45
                && !self.in_module
                && self.at(self.pos + 2) == Some(62)
                && (self.last_tok_end == 0
                    || has_line_break(&self.slice(self.last_tok_end, self.pos)))
            {
                self.skip_line_comment(3);
                self.skip_space()?;
                return self.next_token();
            }
            return self.finish_op(Type::IncDec, 2);
        }
        if next == 61 {
            return self.finish_op(Type::Assign, 2);
        }
        self.finish_op(Type::PlusMin, 1)
    }

    fn read_token_lt_gt(&mut self, code: u32) -> Result<(), String> {
        let next = self.at(self.pos + 1).unwrap_or(0);
        let mut size = 1;
        if u32::from(next) == code {
            size = if code == 62 && self.at(self.pos + 2) == Some(62) {
                3
            } else {
                2
            };
            if self.at(self.pos + size) == Some(61) {
                return self.finish_op(Type::Assign, size + 1);
            }
            return self.finish_op(Type::BitShift, size);
        }
        if next == 33
            && code == 60
            && !self.in_module
            && self.at(self.pos + 2) == Some(45)
            && self.at(self.pos + 3) == Some(45)
        {
            self.skip_line_comment(4);
            self.skip_space()?;
            return self.next_token();
        }
        if next == 61 {
            size = 2;
        }
        self.finish_op(Type::Relational, size)
    }

    fn read_token_eq_excl(&mut self, code: u32) -> Result<(), String> {
        let next = self.at(self.pos + 1).unwrap_or(0);
        if next == 61 {
            return self.finish_op(
                Type::Equality,
                if self.at(self.pos + 2) == Some(61) {
                    3
                } else {
                    2
                },
            );
        }
        if code == 61 && next == 62 && self.ecma_version >= 6 {
            self.pos += 2;
            return self.finish_token(Type::Arrow, Value::None);
        }
        self.finish_op(if code == 61 { Type::Eq } else { Type::Prefix }, 1)
    }

    fn read_token_question(&mut self) -> Result<(), String> {
        if self.ecma_version >= 11 {
            let next = self.at(self.pos + 1).unwrap_or(0);
            if next == 46 {
                let next2 = self.at(self.pos + 2).unwrap_or(0);
                if !(48..=57).contains(&next2) {
                    return self.finish_op(Type::QuestionDot, 2);
                }
            }
            if next == 63 {
                if self.ecma_version >= 12 && self.at(self.pos + 2) == Some(61) {
                    return self.finish_op(Type::Assign, 3);
                }
                return self.finish_op(Type::Coalesce, 2);
            }
        }
        self.finish_op(Type::Question, 1)
    }

    fn read_token_number_sign(&mut self) -> Result<(), String> {
        let mut code = 35;
        if self.ecma_version >= 13 {
            self.pos += 1;
            code = self.full_char_code_at_pos();
            if is_identifier_start(code, true) || code == 92 {
                let word = self.read_word1()?;
                return self.finish_token(Type::PrivateId, Value::Word(word));
            }
        }
        Err(self.raise(
            self.pos,
            &format!(
                "Unexpected character '{}'",
                spell(&code_point_to_string(code))
            ),
        ))
    }

    pub fn snapshot(&self) -> LexerSnapshot {
        LexerSnapshot {
            pos: self.pos,
            start: self.start,
            end: self.end,
            kind: self.kind,
            value: self.value.clone(),
            context: self.context.clone(),
            expr_allowed: self.expr_allowed,
            last_tok_start: self.last_tok_start,
            last_tok_end: self.last_tok_end,
            contains_esc: self.contains_esc,
            in_template_element: self.in_template_element,
            in_type: self.in_type,
        }
    }

    pub fn restore(&mut self, snapshot: LexerSnapshot) {
        self.pos = snapshot.pos;
        self.start = snapshot.start;
        self.end = snapshot.end;
        self.kind = snapshot.kind;
        self.value = snapshot.value;
        self.context = snapshot.context;
        self.expr_allowed = snapshot.expr_allowed;
        self.last_tok_start = snapshot.last_tok_start;
        self.last_tok_end = snapshot.last_tok_end;
        self.contains_esc = snapshot.contains_esc;
        self.in_template_element = snapshot.in_template_element;
        self.in_type = snapshot.in_type;
    }

    fn get_token_from_code(&mut self, code: u32) -> Result<(), String> {
        if self.in_type && (code == 60 || code == 62) {
            return self.finish_op(Type::Relational, 1);
        }
        match code {
            46 => self.read_token_dot(),
            40 => {
                self.pos += 1;
                self.finish_token(Type::ParenL, Value::None)
            }
            41 => {
                self.pos += 1;
                self.finish_token(Type::ParenR, Value::None)
            }
            59 => {
                self.pos += 1;
                self.finish_token(Type::Semi, Value::None)
            }
            44 => {
                self.pos += 1;
                self.finish_token(Type::Comma, Value::None)
            }
            91 => {
                self.pos += 1;
                self.finish_token(Type::BracketL, Value::None)
            }
            93 => {
                self.pos += 1;
                self.finish_token(Type::BracketR, Value::None)
            }
            123 => {
                self.pos += 1;
                self.finish_token(Type::BraceL, Value::None)
            }
            125 => {
                self.pos += 1;
                self.finish_token(Type::BraceR, Value::None)
            }
            58 => {
                self.pos += 1;
                self.finish_token(Type::Colon, Value::None)
            }
            96 => {
                if self.ecma_version < 6 {
                    return Err(self.raise(self.pos, "Unexpected character '`'"));
                }
                self.pos += 1;
                self.finish_token(Type::BackQuote, Value::None)
            }
            48 => {
                let next = self.at(self.pos + 1).unwrap_or(0);
                if next == 120 || next == 88 {
                    return self.read_radix_number(16);
                }
                if self.ecma_version >= 6 {
                    if next == 111 || next == 79 {
                        return self.read_radix_number(8);
                    }
                    if next == 98 || next == 66 {
                        return self.read_radix_number(2);
                    }
                }
                self.read_number(false)
            }
            49..=57 => self.read_number(false),
            34 | 39 => self.read_string(code as u16),
            47 => self.read_token_slash(),
            37 | 42 => self.read_token_mult_modulo_exp(code),
            124 | 38 => self.read_token_pipe_amp(code),
            94 => self.read_token_caret(),
            43 | 45 => self.read_token_plus_min(code),
            60 | 62 => self.read_token_lt_gt(code),
            61 | 33 => self.read_token_eq_excl(code),
            63 => self.read_token_question(),
            126 => self.finish_op(Type::Prefix, 1),
            35 => self.read_token_number_sign(),
            _ => Err(self.raise(
                self.pos,
                &format!(
                    "Unexpected character '{}'",
                    spell(&code_point_to_string(code))
                ),
            )),
        }
    }

    pub fn read_regexp_token(&mut self) -> Result<(), String> {
        self.pos += 1;
        self.read_regexp()
    }

    fn read_regexp(&mut self) -> Result<(), String> {
        let mut escaped = false;
        let mut in_class = false;
        let start = self.pos;
        loop {
            if self.pos >= self.input.len() {
                return Err(self.raise(start, "Unterminated regular expression"));
            }
            let ch = self.input[self.pos];
            if is_new_line(ch) {
                return Err(self.raise(start, "Unterminated regular expression"));
            }
            if !escaped {
                if ch == 91 {
                    in_class = true;
                } else if ch == 93 && in_class {
                    in_class = false;
                } else if ch == 47 && !in_class {
                    break;
                }
                escaped = ch == 92;
            } else {
                escaped = false;
            }
            self.pos += 1;
        }
        let pattern = self.slice(start, self.pos);
        self.pos += 1;
        let flags_start = self.pos;
        let flags = self.read_word1()?;
        if self.contains_esc {
            return Err(self.unexpected(flags_start));
        }
        let state = self
            .regexp_state
            .get_or_insert_with(crate::regexp::ValidationState::new);
        state.reset(start, &pattern, &flags);
        if let Err(message) = crate::regexp::validate_flags(state) {
            return Err(self.raise(start, &message));
        }
        if let Err(message) = crate::regexp::validate_pattern(state) {
            return Err(self.raise(start, &message));
        }
        self.finish_token(Type::Regexp, Value::Regex { pattern, flags })
    }

    fn read_int(
        &mut self,
        radix: u32,
        len: Option<usize>,
        maybe_legacy_octal: bool,
    ) -> Result<Option<f64>, String> {
        let allow_separators = self.ecma_version >= 12 && len.is_none();
        let is_legacy_octal = maybe_legacy_octal && self.at(self.pos) == Some(48);
        let start = self.pos;
        let mut total = 0f64;
        let mut last_code = 0u16;
        let mut index = 0usize;
        let end = len.unwrap_or(usize::MAX);
        while index < end {
            let code = match self.at(self.pos) {
                Some(code) => code,
                None => break,
            };
            if allow_separators && code == 95 {
                if is_legacy_octal {
                    return Err(self.raise(
                        self.pos,
                        "Numeric separator is not allowed in legacy octal numeric literals",
                    ));
                }
                if last_code == 95 {
                    return Err(
                        self.raise(self.pos, "Numeric separator must be exactly one underscore")
                    );
                }
                if index == 0 {
                    return Err(self.raise(
                        self.pos,
                        "Numeric separator is not allowed at the first of digits",
                    ));
                }
                last_code = code;
                index += 1;
                self.pos += 1;
                continue;
            }
            let value = if code >= 97 {
                f64::from(code) - 97.0 + 10.0
            } else if code >= 65 {
                f64::from(code) - 65.0 + 10.0
            } else if (48..=57).contains(&code) {
                f64::from(code) - 48.0
            } else {
                break;
            };
            if value >= f64::from(radix) {
                break;
            }
            last_code = code;
            total = total * f64::from(radix) + value;
            index += 1;
            self.pos += 1;
        }
        if allow_separators && last_code == 95 {
            return Err(self.raise(
                self.pos - 1,
                "Numeric separator is not allowed at the last of digits",
            ));
        }
        if self.pos == start || (len.is_some() && self.pos - start != len.unwrap_or(0)) {
            return Ok(None);
        }
        Ok(Some(total))
    }

    fn read_radix_number(&mut self, radix: u32) -> Result<(), String> {
        let start = self.pos;
        self.pos += 2;
        let value = self.read_int(radix, None, false)?;
        if value.is_none() {
            return Err(self.raise(self.start + 2, &format!("Expected number in radix {radix}")));
        }
        if self.ecma_version >= 11 && self.at(self.pos) == Some(110) {
            let digits = spell(&self.slice(start, self.pos));
            let big = crate::regexp::bigint_from_radix(&digits);
            self.pos += 1;
            if is_identifier_start(self.full_char_code_at_pos(), self.ecma_version >= 6) {
                return Err(self.raise(self.pos, "Identifier directly after number"));
            }
            return self.finish_token(Type::Num, Value::BigInt(big));
        }
        if is_identifier_start(self.full_char_code_at_pos(), self.ecma_version >= 6) {
            return Err(self.raise(self.pos, "Identifier directly after number"));
        }
        self.finish_token(Type::Num, Value::Num(value.unwrap_or(0.0)))
    }

    fn read_number(&mut self, starts_with_dot: bool) -> Result<(), String> {
        let start = self.pos;
        if !starts_with_dot && self.read_int(10, None, true)?.is_none() {
            return Err(self.raise(start, "Invalid number"));
        }
        let mut octal = self.pos - start >= 2 && self.at(start) == Some(48);
        if octal && self.strict {
            return Err(self.raise(start, "Invalid number"));
        }
        let mut next = self.at(self.pos).unwrap_or(0);
        if !octal && !starts_with_dot && self.ecma_version >= 11 && next == 110 {
            let digits = spell(&self.slice(start, self.pos));
            let big = crate::regexp::bigint_from_decimal(&digits);
            self.pos += 1;
            if is_identifier_start(self.full_char_code_at_pos(), self.ecma_version >= 6) {
                return Err(self.raise(self.pos, "Identifier directly after number"));
            }
            return self.finish_token(Type::Num, Value::BigInt(big));
        }
        if octal
            && self
                .slice(start, self.pos)
                .iter()
                .any(|code| matches!(code, 56 | 57))
        {
            octal = false;
        }
        if next == 46 && !octal {
            self.pos += 1;
            self.read_int(10, None, false)?;
            next = self.at(self.pos).unwrap_or(0);
        }
        if (next == 69 || next == 101) && !octal {
            self.pos += 1;
            next = self.at(self.pos).unwrap_or(0);
            if next == 43 || next == 45 {
                self.pos += 1;
            }
            if self.read_int(10, None, false)?.is_none() {
                return Err(self.raise(start, "Invalid number"));
            }
        }
        if is_identifier_start(self.full_char_code_at_pos(), self.ecma_version >= 6) {
            return Err(self.raise(self.pos, "Identifier directly after number"));
        }
        let text = spell(&self.slice(start, self.pos)).replace('_', "");
        let value = if octal {
            crate::regexp::parse_int_radix(&text, 8)
        } else {
            crate::regexp::parse_float(&text)
        };
        self.finish_token(Type::Num, Value::Num(value))
    }

    fn read_code_point(&mut self) -> Result<u32, String> {
        let ch = self.at(self.pos).unwrap_or(0);
        let code;
        if ch == 123 {
            if self.ecma_version < 6 {
                return Err(self.unexpected(self.pos));
            }
            let code_pos = self.pos + 1;
            self.pos += 1;
            let close = self.input[self.pos..]
                .iter()
                .position(|code| *code == 125)
                .map(|offset| self.pos + offset);
            let Some(close) = close else {
                return Err(self.invalid_string_token(code_pos, "Bad character escape sequence"));
            };
            code = self.read_hex_char(close - self.pos)?;
            self.pos += 1;
            if code > 0x10ffff {
                return Err(self.invalid_string_token(code_pos, "Code point out of bounds"));
            }
        } else {
            code = self.read_hex_char(4)?;
        }
        Ok(code)
    }

    fn invalid_string_token(&self, position: usize, message: &str) -> String {
        self.raise(position, message)
    }

    fn read_string(&mut self, quote: u16) -> Result<(), String> {
        let mut out: Units = Vec::new();
        self.pos += 1;
        let mut chunk_start = self.pos;
        loop {
            if self.pos >= self.input.len() {
                return Err(self.raise(self.start, "Unterminated string constant"));
            }
            let ch = self.input[self.pos];
            if ch == quote {
                break;
            }
            if ch == 92 {
                out.extend(self.slice(chunk_start, self.pos));
                out.extend(self.read_escaped_char(false)?);
                chunk_start = self.pos;
            } else if ch == 0x2028 || ch == 0x2029 {
                if self.ecma_version < 10 {
                    return Err(self.raise(self.start, "Unterminated string constant"));
                }
                self.pos += 1;
            } else {
                if is_new_line(ch) {
                    return Err(self.raise(self.start, "Unterminated string constant"));
                }
                self.pos += 1;
            }
        }
        out.extend(self.slice(chunk_start, self.pos));
        self.pos += 1;
        self.finish_token(Type::String, Value::Str(out))
    }

    fn try_read_template_token(&mut self) -> Result<(), String> {
        self.in_template_element = true;
        let result = self.read_tmpl_token();
        self.in_template_element = false;
        result
    }

    fn read_tmpl_token(&mut self) -> Result<(), String> {
        let mut out: Units = Vec::new();
        let mut chunk_start = self.pos;
        loop {
            if self.pos >= self.input.len() {
                return Err(self.raise(self.start, "Unterminated template"));
            }
            let ch = self.input[self.pos];
            if ch == 96 || (ch == 36 && self.at(self.pos + 1) == Some(123)) {
                if self.pos == self.start
                    && matches!(self.kind, Type::Template | Type::InvalidTemplate)
                {
                    if ch == 36 {
                        self.pos += 2;
                        return self.finish_token(Type::DollarBraceL, Value::None);
                    }
                    self.pos += 1;
                    return self.finish_token(Type::BackQuote, Value::None);
                }
                out.extend(self.slice(chunk_start, self.pos));
                return self.finish_token(Type::Template, Value::Str(out));
            }
            if ch == 92 {
                out.extend(self.slice(chunk_start, self.pos));
                out.extend(self.read_escaped_char(true)?);
                chunk_start = self.pos;
            } else if is_new_line(ch) {
                out.extend(self.slice(chunk_start, self.pos));
                self.pos += 1;
                match ch {
                    13 => {
                        if self.at(self.pos) == Some(10) {
                            self.pos += 1;
                        }
                        out.push(10);
                    }
                    10 => out.push(10),
                    other => out.push(other),
                }
                chunk_start = self.pos;
            } else {
                self.pos += 1;
            }
        }
    }

    fn read_escaped_char(&mut self, in_template: bool) -> Result<Units, String> {
        self.pos += 1;
        let ch = self.at(self.pos).unwrap_or(0);
        self.pos += 1;
        match ch {
            110 => Ok(vec![10]),
            114 => Ok(vec![13]),
            120 => Ok(vec![self.read_hex_char(2)? as u16]),
            117 => Ok(code_point_to_string(self.read_code_point()?)),
            116 => Ok(vec![9]),
            98 => Ok(vec![8]),
            118 => Ok(vec![11]),
            102 => Ok(vec![12]),
            13 => {
                if self.at(self.pos) == Some(10) {
                    self.pos += 1;
                }
                Ok(Vec::new())
            }
            10 => Ok(Vec::new()),
            56 | 57 => {
                if self.strict || in_template {
                    let message = if in_template {
                        "Invalid escape sequence in template string"
                    } else {
                        "Invalid escape sequence"
                    };
                    return Err(self.invalid_string_token(self.pos - 1, message));
                }
                Ok(vec![ch])
            }
            _ => {
                if (48..=55).contains(&ch) {
                    let start = self.pos - 1;
                    let candidate = self.slice(start, start + 3);
                    let mut octal_str: Units = Vec::new();
                    for code in candidate {
                        if (48..=55).contains(&code) {
                            octal_str.push(code);
                        } else {
                            break;
                        }
                    }
                    let mut octal = crate::regexp::parse_int_radix(&spell(&octal_str), 8) as u32;
                    if octal > 255 {
                        octal_str.pop();
                        octal = crate::regexp::parse_int_radix(&spell(&octal_str), 8) as u32;
                    }
                    self.pos += octal_str.len() - 1;
                    let following = self.at(self.pos).unwrap_or(0);
                    if (spell(&octal_str) != "0" || following == 56 || following == 57)
                        && (self.strict || in_template)
                    {
                        let message = if in_template {
                            "Octal literal in template string"
                        } else {
                            "Octal literal in strict mode"
                        };
                        return Err(
                            self.invalid_string_token(self.pos - 1 - octal_str.len(), message)
                        );
                    }
                    return Ok(vec![octal as u16]);
                }
                if is_new_line(ch) {
                    return Ok(Vec::new());
                }
                Ok(vec![ch])
            }
        }
    }

    fn read_hex_char(&mut self, len: usize) -> Result<u32, String> {
        let code_pos = self.pos;
        let value = self.read_int(16, Some(len), false)?;
        match value {
            None => Err(self.invalid_string_token(code_pos, "Bad character escape sequence")),
            Some(value) => Ok(value as u32),
        }
    }

    fn read_word1(&mut self) -> Result<Units, String> {
        self.contains_esc = false;
        let mut word: Units = Vec::new();
        let mut first = true;
        let mut chunk_start = self.pos;
        let astral = self.ecma_version >= 6;
        while self.pos < self.input.len() {
            let ch = self.full_char_code_at_pos();
            if is_identifier_char(ch, astral) {
                self.pos += if ch <= 0xffff { 1 } else { 2 };
            } else if ch == 92 {
                self.contains_esc = true;
                word.extend(self.slice(chunk_start, self.pos));
                let esc_start = self.pos;
                self.pos += 1;
                if self.at(self.pos) != Some(117) {
                    return Err(self.invalid_string_token(
                        self.pos,
                        "Expecting Unicode escape sequence \\uXXXX",
                    ));
                }
                self.pos += 1;
                let escape = self.read_code_point()?;
                let valid = if first {
                    is_identifier_start(escape, astral)
                } else {
                    is_identifier_char(escape, astral)
                };
                if !valid {
                    return Err(self.invalid_string_token(esc_start, "Invalid Unicode escape"));
                }
                word.extend(code_point_to_string(escape));
                chunk_start = self.pos;
            } else {
                break;
            }
            first = false;
        }
        word.extend(self.slice(chunk_start, self.pos));
        Ok(word)
    }

    fn read_word(&mut self) -> Result<(), String> {
        let word = self.read_word1()?;
        let text = spell(&word);
        let kind = if self.keywords_contains(&text) {
            keyword_type(&text).unwrap_or(Type::Name)
        } else {
            Type::Name
        };
        self.finish_token(kind, Value::Word(word))
    }

    fn keywords_contains(&self, word: &str) -> bool {
        keyword_type(word).is_some()
    }

    /// The next token, so callers outside the parser can drive the tokenizer.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<Token, String> {
        self.last_tok_start = self.start;
        self.last_tok_end = self.end;
        self.next_token()?;
        Ok(Token {
            kind: self.kind,
            value: self.value.clone(),
            start: self.start,
            end: self.end,
        })
    }
}

/// Tokenize a module the way acorn's tokenizer iterator would: every token up to and including
/// the `eof` token.
pub fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut lexer = Lexer::new(source);
    let mut tokens = Vec::new();
    loop {
        let token = lexer.next()?;
        let done = token.kind == Type::Eof;
        tokens.push(token);
        if done {
            return Ok(tokens);
        }
    }
}

/// `stringToNumber`: `parseFloat(text)` after numeric separators are removed.
pub fn parse_float(text: &str) -> f64 {
    crate::regexp::parse_float(text)
}
