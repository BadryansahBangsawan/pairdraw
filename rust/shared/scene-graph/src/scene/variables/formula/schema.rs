//! `formula/schema.ts`: `variableFormulaSchema`, the check files are read against, as a yes or no
//! over marker JSON. Like Valibot's `v.object`, an object may hold keys the schema does not name.

use super::check::infer_type;
use super::signatures::Operator;
use super::tree::{FormulaNode, Literal, MAX_FORMULA_DEPTH};
use crate::scene::variables::VarType;
use crate::types::{Color, JsString, Val};

fn get<'a>(entries: &'a [(Vec<u16>, Val)], name: &str) -> Option<&'a Val> {
    entries
        .iter()
        .find(|(k, _)| k.iter().copied().eq(name.encode_utf16()))
        .map(|(_, v)| v)
}

fn finite(v: Option<&Val>) -> Option<f64> {
    match v {
        Some(Val::Num(n)) if n.is_finite() => Some(*n),
        _ => None,
    }
}

/// `nodeSchema(depth)`: the node as the tree the type check reads, or `None` where it fails.
fn node(v: &Val, depth: usize) -> Option<FormulaNode> {
    match v {
        Val::Num(n) if n.is_finite() => Some(FormulaNode::Lit(Literal::Num(*n))),
        Val::Num(_) => None,
        Val::Bool(b) => Some(FormulaNode::Lit(Literal::Bool(*b))),
        Val::Str(s) => Some(FormulaNode::Lit(Literal::Str(JsString(s.clone())))),
        Val::Obj(entries) if depth > 0 && get(entries, "operator").is_some() => {
            let Some(Val::Str(name)) = get(entries, "operator") else {
                return None;
            };
            let operator = Operator::parse(&JsString(name.clone()))?;
            let Some(Val::Arr(items)) = get(entries, "operands") else {
                return None;
            };
            if items.is_empty() || items.len() > 3 {
                return None;
            }
            let operands = items
                .iter()
                .map(|item| node(item, depth - 1))
                .collect::<Option<Vec<_>>>()?;
            if operands.len() != operator.arity() {
                return None;
            }
            Some(FormulaNode::Op {
                operator: JsString(name.clone()),
                operands,
            })
        }
        Val::Obj(entries) if get(entries, "aliasId").is_some() => match get(entries, "aliasId") {
            Some(Val::Str(id)) => Some(FormulaNode::Alias(JsString(id.clone()))),
            _ => None,
        },
        Val::Obj(entries) => Some(FormulaNode::Lit(Literal::Color(Color {
            r: finite(get(entries, "r"))?,
            g: finite(get(entries, "g"))?,
            b: finite(get(entries, "b"))?,
            a: finite(get(entries, "a"))?,
        }))),
        _ => None,
    }
}

/// `v.is(variableFormulaSchema, value)`.
pub fn is_variable_formula(v: &Val) -> bool {
    let Val::Obj(entries) = v else {
        return false;
    };
    if !matches!(get(entries, "expression"), Some(Val::Str(s)) if s.iter().copied().eq("FORMULA".encode_utf16()))
    {
        return false;
    }
    let Some(Val::Str(type_)) = get(entries, "type") else {
        return false;
    };
    let Some(type_) = VarType::parse(type_) else {
        return false;
    };
    let Some(tree) = get(entries, "value").and_then(|value| node(value, MAX_FORMULA_DEPTH)) else {
        return false;
    };
    // fitsType: a reference fits any operand.
    match infer_type(&tree, &|_| None) {
        Ok(found) => found.is_none_or(|t| t == type_),
        Err(_) => false,
    }
}
