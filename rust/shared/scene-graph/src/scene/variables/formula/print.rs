//! `formula/print.ts`: a formula tree as text with only the parentheses its precedence needs.
//! Text is UTF-16, since quoted strings and references may hold lone surrogates.

use super::check::{infer_type, unknown_signature};
use super::signatures::{Operator, PREFIX_PRECEDENCE, ValueType, non_associative};
use super::tree::{FormulaNode, Literal, MAX_FORMULA_DEPTH};
use crate::types::{Color, JsString};

const ATOM: u8 = PREFIX_PRECEDENCE + 1;
const CONTINUATION: &str = "\n  ";

/// `BREAKABLE`: the levels of `or`, `and`, and `+` and `-`.
fn breakable(precedence: u8) -> bool {
    matches!(precedence, 1 | 2 | 5)
}

/// How a reference is written: its display name, or `{Collection::name}`.
pub type DisplayName<'a> = &'a dyn Fn(&JsString) -> Vec<u16>;
/// A reference's value type, where known.
pub type ReferenceType<'a> = &'a dyn Fn(&JsString) -> Option<ValueType>;

/// `PrintFormulaOptions`.
#[derive(Default)]
pub struct PrintOptions<'a> {
    pub width: Option<f64>,
    pub display: Option<DisplayName<'a>>,
    pub type_: Option<ReferenceType<'a>>,
}

struct Printed {
    text: Vec<u16>,
    precedence: u8,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn group(printed: &Printed) -> Vec<u16> {
    let mut out = units("(");
    out.extend_from_slice(&printed.text);
    out.extend(units(")"));
    out
}

/// The operator of an operation node; an unknown one throws where the table is read.
fn operator_of(operator: &JsString, field: &str) -> Result<Operator, String> {
    Operator::parse(operator).ok_or_else(|| unknown_signature(field))
}

/// `Math.round(clamp(value) * 255)` of culori's `fixup`.
fn byte(value: f64) -> u32 {
    let v = if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    };
    let scaled = v * 255.0;
    let floor = scaled.floor();
    // Within 0..=255, so the cast is exact.
    (if scaled - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }) as u32
}

/// `colorToHex8(color)`.
fn color_hex8(color: &Color) -> String {
    let mut text = format!(
        "#{:02X}{:02X}{:02X}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    );
    // Not `a >= 1`: a NaN alpha also prints its byte, as in TS.
    if color.a.partial_cmp(&1.0).is_none_or(|o| o.is_lt()) {
        text.push_str(&format!("{:02X}", byte(color.a)));
    }
    text
}

fn node_precedence(node: &FormulaNode) -> Result<u8, String> {
    let FormulaNode::Op { operator, .. } = node else {
        return Ok(ATOM);
    };
    let operator = operator_of(operator, "call")?;
    if operator.is_call() {
        return Ok(ATOM);
    }
    if operator.arity() == 1 {
        return Ok(PREFIX_PRECEDENCE);
    }
    Ok(operator.precedence().unwrap_or(0))
}

struct Printer<'a> {
    reference: &'a dyn Fn(&JsString) -> Vec<u16>,
    regroups: &'a dyn Fn(&FormulaNode) -> bool,
}

impl Printer<'_> {
    fn print(
        &self,
        node: &FormulaNode,
        depth: usize,
        break_at: Option<u8>,
    ) -> Result<Printed, String> {
        if depth > MAX_FORMULA_DEPTH {
            return Ok(Printed {
                text: units("…"),
                precedence: ATOM,
            });
        }
        match node {
            FormulaNode::Lit(Literal::Num(n)) => Ok(Printed {
                text: units(&js_json::number_to_string(*n)),
                precedence: if *n < 0.0 { PREFIX_PRECEDENCE } else { ATOM },
            }),
            FormulaNode::Lit(Literal::Bool(b)) => Ok(Printed {
                text: units(if *b { "true" } else { "false" }),
                precedence: ATOM,
            }),
            FormulaNode::Lit(Literal::Str(s)) => {
                let mut text = Vec::new();
                js_json::quote(&s.0, &mut text);
                Ok(Printed {
                    text,
                    precedence: ATOM,
                })
            }
            FormulaNode::Lit(Literal::Color(c)) => Ok(Printed {
                text: units(&color_hex8(c)),
                precedence: ATOM,
            }),
            FormulaNode::Alias(id) => Ok(Printed {
                text: (self.reference)(id),
                precedence: ATOM,
            }),
            FormulaNode::Op { operator, operands } => {
                let op = operator_of(operator, "call")?;
                if op.is_call() {
                    return self.call(op, operands, depth);
                }
                if op.arity() == 1 {
                    self.unary(op, operands, depth)
                } else {
                    self.binary(node, op, operands, depth, break_at)
                }
            }
        }
    }

    fn call(
        &self,
        op: Operator,
        operands: &[FormulaNode],
        depth: usize,
    ) -> Result<Printed, String> {
        let mut text = units(op.symbol());
        text.extend(units("("));
        for (i, operand) in operands.iter().enumerate() {
            if i > 0 {
                text.extend(units(", "));
            }
            text.extend(self.print(operand, depth + 1, None)?.text);
        }
        text.extend(units(")"));
        Ok(Printed {
            text,
            precedence: ATOM,
        })
    }

    fn unary(
        &self,
        op: Operator,
        operands: &[FormulaNode],
        depth: usize,
    ) -> Result<Printed, String> {
        // `const [operandNode] = node.operands`: a missing operand prints as `undefined` would,
        // which the stored tree never holds; the checker keeps arity in the evaluator's hands.
        let Some(first) = operands.first() else {
            return Err(missing_operand());
        };
        let operand = self.print(first, depth + 1, None)?;
        let inner = if operand.precedence < ATOM {
            group(&operand)
        } else {
            operand.text
        };
        let symbol = op.symbol();
        let mut text = units(symbol);
        if symbol.starts_with(|c: char| c.is_alphabetic()) {
            text.extend(units(" "));
        }
        text.extend(inner);
        Ok(Printed {
            text,
            precedence: PREFIX_PRECEDENCE,
        })
    }

    fn binary(
        &self,
        node: &FormulaNode,
        op: Operator,
        operands: &[FormulaNode],
        depth: usize,
        break_at: Option<u8>,
    ) -> Result<Printed, String> {
        let (Some(left_node), Some(right_node)) = (operands.first(), operands.get(1)) else {
            return Err(missing_operand());
        };
        let precedence = op.precedence().unwrap_or(0);
        let chained = non_associative(precedence);
        let same_associative = op.is_associative()
            && matches!(right_node, FormulaNode::Op { operator, .. } if Operator::parse(operator) == Some(op))
            && (op != Operator::Add || (self.regroups)(node));
        let breaking = break_at == Some(precedence);
        let left = self.print(left_node, depth + 1, if breaking { break_at } else { None })?;
        let right = self.print(
            right_node,
            depth + 1,
            if breaking && same_associative {
                break_at
            } else {
                None
            },
        )?;
        let nested = |p: &Printed| chained && non_associative(p.precedence);
        let left_text = if left.precedence < precedence || nested(&left) {
            group(&left)
        } else {
            left.text.clone()
        };
        let right_grouped = right.precedence < precedence
            || nested(&right)
            || (right.precedence == precedence && !same_associative);
        let right_text = if right_grouped {
            group(&right)
        } else {
            right.text.clone()
        };
        let mut text = left_text;
        text.extend(units(if breaking { CONTINUATION } else { " " }));
        text.extend(units(op.symbol()));
        text.extend(units(" "));
        text.extend(right_text);
        Ok(Printed { text, precedence })
    }
}

/// Reading a field of an operand `undefined` (a stored operation with too few operands).
fn missing_operand() -> String {
    "TypeError: Cannot read properties of undefined (reading 'operator')".to_owned()
}

/// `printFormula(node, reference, options)`.
pub fn print_formula(
    node: &FormulaNode,
    reference: &dyn Fn(&JsString) -> Vec<u16>,
    options: &PrintOptions<'_>,
) -> Result<Vec<u16>, String> {
    let unknown = |_: &JsString| None;
    let types: &dyn Fn(&JsString) -> Option<ValueType> = options.type_.unwrap_or(&unknown);
    let type_of = |of: &FormulaNode| infer_type(of, types).ok().flatten();
    fn chain(of: &FormulaNode, out: &mut Vec<FormulaNode>) {
        match of {
            FormulaNode::Op { operator, operands }
                if Operator::parse(operator) == Some(Operator::Add) && operands.len() >= 2 =>
            {
                chain(&operands[0], out);
                out.push(operands[1].clone());
            }
            _ => out.push(of.clone()),
        }
    }
    let regroups = |sum: &FormulaNode| {
        let Some(result) = type_of(sum) else {
            return false;
        };
        let FormulaNode::Op { operands, .. } = sum else {
            return false;
        };
        let (Some(left), Some(right)) = (operands.first(), operands.get(1)) else {
            return false;
        };
        let mut all = vec![left.clone()];
        chain(right, &mut all);
        all.iter().all(|of| type_of(of) == Some(result))
    };
    let print_with = |reference: &dyn Fn(&JsString) -> Vec<u16>, root_break: Option<u8>| {
        Printer {
            reference,
            regroups: &regroups,
        }
        .print(node, 0, root_break)
        .map(|p| p.text)
    };
    let line = print_with(reference, None)?;
    let outer = node_precedence(node)?;
    let shown = match options.display {
        Some(display) => print_with(display, None)?,
        None => line.clone(),
    };
    match options.width {
        None => Ok(line),
        Some(width) if (shown.len() as f64) <= width || !breakable(outer) => Ok(line),
        Some(_) => print_with(reference, Some(outer)),
    }
}
