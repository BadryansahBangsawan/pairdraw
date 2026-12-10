//! `formula/parse.ts`: the Pratt parser from formula text to the expression tree, checking
//! operand types on the way.

use super::check::check_operands;
use super::signatures::{
    Operator, PREFIX_PRECEDENCE, ValueType, binary_operator, call_operator, non_associative,
    prefix_operator,
};
use super::tokens::{Token, TokenKind, token_name, tokens};
use super::tree::{FormulaNode, Literal, MAX_FORMULA_DEPTH, MAX_FORMULA_LENGTH, formula_error};
use crate::scene::variables::text::js_space;
use crate::types::{Color, JsString};

/// `FormulaReference`.
pub struct Reference {
    pub id: JsString,
    pub type_: ValueType,
}

/// `ParsedFormula`.
pub struct Parsed {
    pub node: FormulaNode,
    pub type_: ValueType,
}

fn lossy(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// `Unexpected <text>`. Messages are Rust strings, so a lone surrogate in them is replaced.
fn unexpected(text: &[u16]) -> String {
    unexpected_text("Unexpected ", text)
}

/// `checkedTokens(source)`.
fn checked_tokens(source: &[u16]) -> Result<Vec<Token>, String> {
    let list = tokens(source);
    for token in &list {
        if token.kind == TokenKind::Invalid {
            return Err(unexpected(&token.text));
        }
        if token.kind == TokenKind::String
            && (token.text.len() < 2 || token.text.last() != Some(&u16::from(b'"')))
        {
            return Err(formula_error("A text is missing its closing \""));
        }
        if token.kind != TokenKind::Reference {
            continue;
        }
        if token.text.last() != Some(&u16::from(b'}')) {
            return Err(formula_error("A reference is missing its closing }"));
        }
        if token_name(token).0.is_empty() {
            return Err(formula_error("Empty variable reference"));
        }
    }
    Ok(list)
}

/// `stringValue(token)`: the token read as a JSON string.
fn string_value(token: &Token) -> Result<JsString, String> {
    match js_json::parse(&token.text) {
        Some(js_json::Json::Str(ref s)) => Ok(JsString(s.clone())),
        _ => Err(unexpected_text("Invalid text ", &token.text)),
    }
}

fn unexpected_text(prefix: &str, text: &[u16]) -> String {
    let mut units: Vec<u16> = format!("VariableFormulaError: {prefix}")
        .encode_utf16()
        .collect();
    units.extend_from_slice(text);
    lossy(&units)
}

/// `colorValue(token)`: `#RRGGBB` or `#RRGGBBAA`, as culori parses it.
fn color_value(token: &Token) -> Result<Color, String> {
    let digits: Option<Vec<u32>> = token
        .text
        .iter()
        .skip(1)
        .map(|u| char::from_u32(u32::from(*u)).and_then(|c| c.to_digit(16)))
        .collect();
    let byte = |d: &[u32], i: usize| f64::from(d[i * 2] * 16 + d[i * 2 + 1]) / 255.0;
    match digits {
        Some(d) if d.len() == 6 || d.len() == 8 => Ok(Color {
            r: byte(&d, 0),
            g: byte(&d, 1),
            b: byte(&d, 2),
            a: if d.len() == 8 { byte(&d, 3) } else { 1.0 },
        }),
        _ => Err(unexpected_text("Invalid color ", &token.text)),
    }
}

/// `Number(text)` of a `NUMBER` token.
fn number_value(text: &[u16]) -> f64 {
    lossy(text).parse::<f64>().unwrap_or(f64::NAN)
}

struct Parser<'a> {
    tokens: Vec<Token>,
    index: usize,
    reference: &'a mut dyn FnMut(&JsString) -> Result<Reference, String>,
}

/// Operators, keywords, parens and booleans by their lowercase spelling; operands read as nothing.
fn symbol(token: Option<&Token>) -> Vec<u16> {
    match token {
        Some(t)
            if matches!(
                t.kind,
                TokenKind::Operator | TokenKind::Keyword | TokenKind::Paren | TokenKind::Bool
            ) =>
        {
            t.text
                .iter()
                .map(|u| match char::from_u32(u32::from(*u)) {
                    Some(c) if c.is_ascii_uppercase() => u16::from(c.to_ascii_lowercase() as u8),
                    _ => *u,
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn is(symbol: &[u16], text: &str) -> bool {
    symbol.iter().copied().eq(text.encode_utf16())
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.index)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.index).cloned();
        self.index += 1;
        token
    }

    fn operation(&self, operator: Operator, operands: Vec<Parsed>) -> Result<Parsed, String> {
        let types: Vec<ValueType> = operands.iter().map(|o| o.type_).collect();
        let type_ = check_operands(operator, &types)?;
        Ok(Parsed {
            node: FormulaNode::Op {
                operator: JsString::from(operator.name()),
                operands: operands.into_iter().map(|o| o.node).collect(),
            },
            type_,
        })
    }

    fn call(&mut self, operator: Operator, name: &str, depth: usize) -> Result<Parsed, String> {
        let open = self.next();
        if !is(&symbol(open.as_ref()), "(") {
            return Err(formula_error(format!("Write {name}(…)")));
        }
        let mut operands = Vec::new();
        if !is(&symbol(self.peek()), ")") {
            operands.push(self.expression(0, depth + 1)?);
            while self.peek().is_some_and(|t| t.kind == TokenKind::Comma) {
                self.index += 1;
                operands.push(self.expression(0, depth + 1)?);
            }
        }
        let close = self.next();
        if !is(&symbol(close.as_ref()), ")") {
            return Err(formula_error("Missing )"));
        }
        self.operation(operator, operands)
    }

    fn prefix(&mut self, depth: usize) -> Result<Parsed, String> {
        if depth > MAX_FORMULA_DEPTH {
            return Err(formula_error("Formula is too deeply nested"));
        }
        let Some(token) = self.next() else {
            return Err(formula_error("The formula ends too early"));
        };
        let lit = |l: Literal, t: ValueType| Parsed {
            node: FormulaNode::Lit(l),
            type_: t,
        };
        match token.kind {
            TokenKind::Number => {
                return Ok(lit(
                    Literal::Num(number_value(&token.text)),
                    ValueType::Float,
                ));
            }
            TokenKind::String => {
                return Ok(lit(Literal::Str(string_value(&token)?), ValueType::String));
            }
            TokenKind::Color => {
                return Ok(lit(Literal::Color(color_value(&token)?), ValueType::Color));
            }
            _ => {}
        }
        if token.kind == TokenKind::Function
            && let Some(callee) = call_operator(&token.text)
        {
            return self.call(callee, callee.symbol(), depth);
        }
        if matches!(token.kind, TokenKind::Reference | TokenKind::Name) {
            let found = (self.reference)(&token_name(&token))?;
            return Ok(Parsed {
                node: FormulaNode::Alias(found.id),
                type_: found.type_,
            });
        }
        let sym = symbol(Some(&token));
        if is(&sym, "true") || is(&sym, "false") {
            return Ok(lit(Literal::Bool(is(&sym, "true")), ValueType::Boolean));
        }
        if is(&sym, "(") {
            let inner = self.expression(0, depth + 1)?;
            let close = self.next();
            if !is(&symbol(close.as_ref()), ")") {
                return Err(formula_error("Missing )"));
            }
            return Ok(inner);
        }
        if is(&sym, "+") {
            return self.prefix(depth + 1);
        }
        let Some(operator) = prefix_operator(&sym) else {
            return Err(unexpected(&token.text));
        };
        let operand = self.expression(PREFIX_PRECEDENCE, depth + 1)?;
        // A negative number is a literal, not the negation of one.
        if operator == Operator::Negate
            && let FormulaNode::Lit(Literal::Num(n)) = operand.node
        {
            return Ok(lit(Literal::Num(-n), ValueType::Float));
        }
        self.operation(operator, vec![operand])
    }

    fn expression(&mut self, minimum: u8, depth: usize) -> Result<Parsed, String> {
        let mut left = self.prefix(depth)?;
        loop {
            let operator = binary_operator(&symbol(self.peek()));
            let precedence = operator.and_then(Operator::precedence).unwrap_or(0);
            let Some(operator) = operator.filter(|_| precedence > minimum) else {
                return Ok(left);
            };
            self.index += 1;
            let right = self.expression(precedence, depth + 1)?;
            left = self.operation(operator, vec![left, right])?;
            let next = binary_operator(&symbol(self.peek()));
            if next
                .is_some_and(|n| non_associative(precedence) && n.precedence() == Some(precedence))
            {
                return Err(formula_error("Join comparisons with and or or"));
            }
        }
    }
}

/// `parseFormulaSyntax(source, reference)`.
pub fn parse_formula_syntax(
    source: &[u16],
    reference: &mut dyn FnMut(&JsString) -> Result<Reference, String>,
) -> Result<Parsed, String> {
    if source.iter().all(|u| js_space(*u)) {
        return Err(formula_error("Enter a value or formula"));
    }
    if source.len() > MAX_FORMULA_LENGTH {
        return Err(formula_error("Formula is too long"));
    }
    let tokens = checked_tokens(source)?;
    let mut parser = Parser {
        tokens,
        index: 0,
        reference,
    };
    let result = parser.expression(0, 0)?;
    if let Some(extra) = parser.peek() {
        return Err(unexpected(&token_name(extra).0));
    }
    Ok(result)
}
