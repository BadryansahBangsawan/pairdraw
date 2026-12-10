//! `formula/check.ts`: operand type checks, value types and type inference.

use super::signatures::{Operator, ValueType};
use super::tree::{FormulaFold, FormulaNode, Literal, fold_formula, formula_error};
use crate::types::JsString;

/// `formulaResultTypes(operator, types)`: `None` stands for an unknown operand type.
fn result_types(operator: Operator, types: &[Option<ValueType>]) -> Vec<ValueType> {
    let mut results = Vec::new();
    if types.len() != operator.arity() {
        return results;
    }
    for (operands, result) in operator.overloads() {
        let fits = operands.iter().enumerate().all(|(i, t)| {
            types
                .get(i)
                .copied()
                .flatten()
                .is_none_or(|have| have == *t)
        });
        if fits && !results.contains(&result) {
            results.push(result);
        }
    }
    results
}

/// `checkFormulaOperands(operator, types)`.
pub fn check_operands(operator: Operator, types: &[ValueType]) -> Result<ValueType, String> {
    for (operands, result) in operator.overloads() {
        if operands.as_slice() == types {
            return Ok(result);
        }
    }
    let arity = operator.arity();
    if types.len() != arity {
        if !operator.is_call() {
            return Err(formula_error(format!(
                "Wrong number of operands for {}",
                operator.name()
            )));
        }
        let noun = if arity == 1 { "value" } else { "values" };
        return Err(formula_error(format!(
            "{} takes {arity} {noun}",
            operator.error_name()
        )));
    }
    Err(formula_error(format!(
        "{} {}",
        operator.error_name(),
        operator.needs()
    )))
}

/// `formulaValueType(value)`.
pub fn value_type(value: &Literal) -> Result<ValueType, String> {
    Ok(match value {
        Literal::Num(_) => ValueType::Float,
        Literal::Bool(_) => ValueType::Boolean,
        Literal::Str(_) => ValueType::String,
        Literal::Color(c) if [c.r, c.g, c.b, c.a].iter().all(|x| x.is_finite()) => ValueType::Color,
        Literal::Color(_) => {
            return Err(formula_error(
                "Formulas use numbers, text, true or false, and colors",
            ));
        }
    })
}

/// `Unknown formula operator x` for an operator the table does not have.
pub fn known_operator(operator: &JsString) -> Result<Operator, String> {
    Operator::parse(operator).ok_or_else(|| {
        formula_error(format!(
            "Unknown formula operator {}",
            String::from_utf16_lossy(&operator.0)
        ))
    })
}

struct Infer<'a> {
    reference: &'a dyn Fn(&JsString) -> Option<ValueType>,
}

impl FormulaFold<Option<ValueType>> for Infer<'_> {
    fn literal(&mut self, value: &Literal) -> Result<Option<ValueType>, String> {
        value_type(value).map(Some)
    }
    fn reference(&mut self, id: &JsString) -> Result<Option<ValueType>, String> {
        Ok((self.reference)(id))
    }
    fn operation(
        &mut self,
        operator: &JsString,
        types: Vec<Option<ValueType>>,
    ) -> Result<Option<ValueType>, String> {
        // `SIGNATURES[operator]` of an unknown operator throws a TypeError reading its fields:
        // `overloads` when every type is known, else `arity` first.
        let all_known = types.iter().copied().collect::<Option<Vec<_>>>();
        let field = if all_known.is_some() {
            "overloads"
        } else {
            "arity"
        };
        let operator = Operator::parse(operator).ok_or_else(|| unknown_signature(field))?;
        if let Some(known) = all_known {
            return check_operands(operator, &known).map(Some);
        }
        let results = result_types(operator, &types);
        if results.is_empty() {
            let filled: Vec<ValueType> = types
                .iter()
                .map(|t| t.unwrap_or(ValueType::Float))
                .collect();
            check_operands(operator, &filled)?;
        }
        Ok(if results.len() == 1 {
            Some(results[0])
        } else {
            None
        })
    }
}

/// The TypeError an unknown operator raises where the table is read without a check.
pub fn unknown_signature(field: &str) -> String {
    format!("TypeError: Cannot read properties of undefined (reading '{field}')")
}

/// `inferFormulaType(node, reference)`.
pub fn infer_type(
    node: &FormulaNode,
    reference: &dyn Fn(&JsString) -> Option<ValueType>,
) -> Result<Option<ValueType>, String> {
    fold_formula(node, &mut Infer { reference }, 0)
}
