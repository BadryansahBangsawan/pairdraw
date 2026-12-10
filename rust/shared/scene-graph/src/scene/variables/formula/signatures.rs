//! `formula/signatures.ts`: every operator's spellings, binding, overloads, error text and what it
//! computes. The parser, printer, tokenizer, type checker and evaluator all read this table.

use super::tree::{Literal, formula_error};
use crate::scene::variables::VarType;
use crate::scene::variables::text::{variable_text, variable_truthy};
use crate::types::JsString;

/// `FormulaValueType`.
pub type ValueType = VarType;

/// `FORMULA_PREFIX_PRECEDENCE`.
pub const PREFIX_PRECEDENCE: u8 = 7;

/// `VariableFormulaOperator`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Negate,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    And,
    Or,
    Not,
    Text,
    Truthy,
    If,
}

/// The table's key order, `Object.keys(SIGNATURES)`.
pub const OPERATORS: [Operator; 17] = [
    Operator::Add,
    Operator::Subtract,
    Operator::Multiply,
    Operator::Divide,
    Operator::Negate,
    Operator::Equal,
    Operator::NotEqual,
    Operator::Less,
    Operator::LessOrEqual,
    Operator::Greater,
    Operator::GreaterOrEqual,
    Operator::And,
    Operator::Or,
    Operator::Not,
    Operator::Text,
    Operator::Truthy,
    Operator::If,
];

use Operator as O;
use VarType as T;

const TEXT_TYPES: [T; 3] = [T::Float, T::Boolean, T::String];

impl Operator {
    /// The operator's identifier, as the stored tree writes it.
    pub fn name(self) -> &'static str {
        match self {
            O::Add => "add",
            O::Subtract => "subtract",
            O::Multiply => "multiply",
            O::Divide => "divide",
            O::Negate => "negate",
            O::Equal => "equal",
            O::NotEqual => "notEqual",
            O::Less => "less",
            O::LessOrEqual => "lessOrEqual",
            O::Greater => "greater",
            O::GreaterOrEqual => "greaterOrEqual",
            O::And => "and",
            O::Or => "or",
            O::Not => "not",
            O::Text => "text",
            O::Truthy => "truthy",
            O::If => "if",
        }
    }

    /// `isFormulaOperator(name)`.
    pub fn parse(name: &JsString) -> Option<Operator> {
        let text = name.to_rust()?;
        OPERATORS.into_iter().find(|o| o.name() == text)
    }

    /// `spellings`: the printer writes the first.
    pub fn spellings(self) -> &'static [&'static str] {
        match self {
            O::Add => &["+"],
            O::Subtract | O::Negate => &["-"],
            O::Multiply => &["*"],
            O::Divide => &["/"],
            O::Equal => &["=="],
            O::NotEqual => &["!="],
            O::Less => &["<"],
            O::LessOrEqual => &["<="],
            O::Greater => &[">"],
            O::GreaterOrEqual => &[">="],
            O::And => &["and", "&&"],
            O::Or => &["or", "||"],
            O::Not => &["not", "!"],
            O::Text => &["text"],
            O::Truthy => &["truthy"],
            O::If => &["if"],
        }
    }

    /// `formulaSymbol(operator)`.
    pub fn symbol(self) -> &'static str {
        self.spellings()[0]
    }

    /// `isFormulaCall(operator)`.
    pub fn is_call(self) -> bool {
        matches!(self, O::Text | O::Truthy | O::If)
    }

    /// `formulaArity(operator)`.
    pub fn arity(self) -> usize {
        match self {
            O::Negate | O::Not | O::Text | O::Truthy => 1,
            O::If => 3,
            _ => 2,
        }
    }

    /// `formulaPrecedence(operator)`.
    pub fn precedence(self) -> Option<u8> {
        match self {
            O::Add | O::Subtract => Some(5),
            O::Multiply | O::Divide => Some(6),
            O::Negate | O::Not => Some(PREFIX_PRECEDENCE),
            O::Equal | O::NotEqual => Some(3),
            O::Less | O::LessOrEqual | O::Greater | O::GreaterOrEqual => Some(4),
            O::And => Some(2),
            O::Or => Some(1),
            O::Text | O::Truthy | O::If => None,
        }
    }

    /// `isFormulaAssociative(operator)`.
    pub fn is_associative(self) -> bool {
        matches!(self, O::Add | O::Multiply | O::And | O::Or)
    }

    /// `overloads`, in the table's order.
    pub fn overloads(self) -> Vec<(Vec<T>, T)> {
        match self {
            O::Add => {
                let mut list = vec![
                    (vec![T::Float, T::Float], T::Float),
                    (vec![T::String, T::String], T::String),
                ];
                for other in [T::Float, T::Boolean] {
                    list.push((vec![T::String, other], T::String));
                    list.push((vec![other, T::String], T::String));
                }
                list
            }
            O::Subtract | O::Multiply | O::Divide => vec![(vec![T::Float, T::Float], T::Float)],
            O::Negate => vec![(vec![T::Float], T::Float)],
            O::Equal | O::NotEqual => TEXT_TYPES
                .iter()
                .map(|t| (vec![*t, *t], T::Boolean))
                .collect(),
            O::Less | O::LessOrEqual | O::Greater | O::GreaterOrEqual => {
                vec![(vec![T::Float, T::Float], T::Boolean)]
            }
            O::And | O::Or => vec![(vec![T::Boolean, T::Boolean], T::Boolean)],
            O::Not => vec![(vec![T::Boolean], T::Boolean)],
            O::Text => TEXT_TYPES.iter().map(|t| (vec![*t], T::String)).collect(),
            O::Truthy => TEXT_TYPES.iter().map(|t| (vec![*t], T::Boolean)).collect(),
            O::If => [T::Float, T::Boolean, T::String, T::Color]
                .iter()
                .map(|t| (vec![T::Boolean, *t, *t], *t))
                .collect(),
        }
    }

    /// `needs`: what the error says when no overload takes the operands.
    pub fn needs(self) -> &'static str {
        match self {
            O::Add => "adds numbers or joins text",
            O::Subtract | O::Multiply | O::Divide | O::Negate => "needs numbers",
            O::Less | O::LessOrEqual | O::Greater | O::GreaterOrEqual => "needs numbers",
            O::Equal | O::NotEqual => {
                "compares two numbers, two texts, or two true or false values"
            }
            O::And | O::Or | O::Not => "needs true or false",
            O::Text | O::Truthy => "needs a number, text, or true or false",
            O::If => "needs true or false, then two values of the same type",
        }
    }

    /// `formulaNeeds(operator).name`: `if()` for a call.
    pub fn error_name(self) -> String {
        if self.is_call() {
            format!("{}()", self.symbol())
        } else {
            self.symbol().to_owned()
        }
    }
}

/// `FORMULA_NON_ASSOCIATIVE`: the comparison levels.
pub fn non_associative(precedence: u8) -> bool {
    precedence == 3 || precedence == 4
}

/// The lowercase spelling of an ASCII word or symbol; `None` where any unit is not ASCII, which
/// no spelling is.
fn lower(spelling: &[u16]) -> Option<String> {
    spelling
        .iter()
        .map(|u| {
            char::from_u32(u32::from(*u))
                .filter(char::is_ascii)
                .map(|c| c.to_ascii_lowercase())
        })
        .collect()
}

fn find(spelling: &[u16], written: impl Fn(Operator) -> bool) -> Option<Operator> {
    let text = lower(spelling)?;
    OPERATORS
        .into_iter()
        .filter(|o| written(*o))
        .find(|o| o.spellings().contains(&text.as_str()))
}

/// `binaryFormulaOperator(spelling)`.
pub fn binary_operator(spelling: &[u16]) -> Option<Operator> {
    find(spelling, |o| o.arity() == 2 && !o.is_call())
}

/// `prefixFormulaOperator(spelling)`.
pub fn prefix_operator(spelling: &[u16]) -> Option<Operator> {
    find(spelling, |o| o.arity() == 1 && !o.is_call())
}

/// `formulaCallOperator(name)`.
pub fn call_operator(spelling: &[u16]) -> Option<Operator> {
    find(spelling, Operator::is_call)
}

/// `FORMULA_KEYWORDS.has(lower)`: `and`, `or` and `not`.
pub fn is_keyword(spelling: &[u16]) -> bool {
    matches!(lower(spelling).as_deref(), Some("and" | "or" | "not"))
}

fn num(value: &Literal) -> f64 {
    match value {
        Literal::Num(n) => *n,
        // Operands are checked against the overloads first; `Number(x)` of the rest is unused.
        _ => f64::NAN,
    }
}

fn joined(a: &Literal, b: &Literal) -> Literal {
    let mut units = variable_text(a).map(|t| t.0).unwrap_or_default();
    units.extend(variable_text(b).map(|t| t.0).unwrap_or_default());
    Literal::Str(JsString(units))
}

/// `applyFormulaOperator(operator, operands)`; operands have been checked against the overloads.
pub fn apply(operator: Operator, operands: &[Literal]) -> Result<Literal, String> {
    let at = |i: usize| operands.get(i).cloned().unwrap_or(Literal::Bool(false));
    let (a, b, c) = (at(0), at(1), at(2));
    let is_true = |v: &Literal| matches!(v, Literal::Bool(true));
    Ok(match operator {
        O::Add => match (&a, &b) {
            (Literal::Num(x), Literal::Num(y)) => Literal::Num(x + y),
            _ => joined(&a, &b),
        },
        O::Subtract => Literal::Num(num(&a) - num(&b)),
        O::Multiply => Literal::Num(num(&a) * num(&b)),
        O::Divide => {
            if num(&b) == 0.0 {
                return Err(formula_error("Cannot divide by zero"));
            }
            Literal::Num(num(&a) / num(&b))
        }
        O::Negate => Literal::Num(-num(&a)),
        O::Equal => Literal::Bool(a == b),
        O::NotEqual => Literal::Bool(a != b),
        O::Less => Literal::Bool(num(&a) < num(&b)),
        O::LessOrEqual => Literal::Bool(num(&a) <= num(&b)),
        O::Greater => Literal::Bool(num(&a) > num(&b)),
        O::GreaterOrEqual => Literal::Bool(num(&a) >= num(&b)),
        O::And => Literal::Bool(is_true(&a) && is_true(&b)),
        O::Or => Literal::Bool(is_true(&a) || is_true(&b)),
        O::Not => Literal::Bool(!is_true(&a)),
        O::Text => Literal::Str(variable_text(&a).unwrap_or_default()),
        O::Truthy => Literal::Bool(variable_truthy(&a).unwrap_or(false)),
        O::If => {
            if is_true(&a) {
                b
            } else {
                c
            }
        }
    })
}
