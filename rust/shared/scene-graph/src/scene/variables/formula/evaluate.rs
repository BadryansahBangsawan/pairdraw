//! `formula/evaluate.ts`: evaluating a formula tree with every operand evaluated and checked.

use super::check::{check_operands, known_operator, value_type};
use super::signatures::apply;
use super::tree::{FormulaFold, FormulaNode, Literal, fold_formula, formula_error};
use crate::types::JsString;

/// `checked(value)`: a finite number, or any other value a formula holds.
fn checked(value: Literal) -> Result<Literal, String> {
    match value {
        Literal::Num(n) if !n.is_finite() => Err(formula_error("Formula result must be finite")),
        Literal::Num(_) => Ok(value),
        other => value_type(&other).map(|_| other),
    }
}

struct Evaluate<'a> {
    resolve: &'a mut dyn FnMut(&JsString) -> Result<Option<Literal>, String>,
}

impl FormulaFold<Literal> for Evaluate<'_> {
    fn literal(&mut self, value: &Literal) -> Result<Literal, String> {
        checked(value.clone())
    }
    fn reference(&mut self, id: &JsString) -> Result<Literal, String> {
        match (self.resolve)(id)? {
            Some(value) => checked(value),
            None => Err(formula_error(format!(
                "Cannot resolve variable {}",
                String::from_utf16_lossy(&id.0)
            ))),
        }
    }
    fn operation(
        &mut self,
        operator: &JsString,
        operands: Vec<Literal>,
    ) -> Result<Literal, String> {
        let operator = known_operator(operator)?;
        let types = operands
            .iter()
            .map(value_type)
            .collect::<Result<Vec<_>, _>>()?;
        check_operands(operator, &types)?;
        checked(apply(operator, &operands)?)
    }
}

/// `evaluateVariableFormula(node, resolve)`; `resolve` may fail as the strict resolver throws.
pub fn evaluate(
    node: &FormulaNode,
    resolve: &mut dyn FnMut(&JsString) -> Result<Option<Literal>, String>,
) -> Result<Literal, String> {
    fold_formula(node, &mut Evaluate { resolve }, 0)
}
