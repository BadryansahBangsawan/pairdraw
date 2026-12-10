//! `formula/tree.ts`: the expression tree, its limits and the bottom-up fold every reader of a
//! formula shares.

use crate::types::{Color, JsString};

/// `MAX_FORMULA_DEPTH`.
pub const MAX_FORMULA_DEPTH: usize = 64;
/// `MAX_FORMULA_LENGTH`, in UTF-16 code units.
pub const MAX_FORMULA_LENGTH: usize = 4096;

/// A value a formula holds or gives: `VariableLiteral`.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Num(f64),
    Str(JsString),
    Bool(bool),
    Color(Color),
}

/// `VariableFormulaNode`: a literal, a reference, or an operation. The operator is kept as the
/// data spells it, so an unknown one reaches the evaluator's message.
#[derive(Clone, Debug, PartialEq)]
pub enum FormulaNode {
    Lit(Literal),
    Alias(JsString),
    Op {
        operator: JsString,
        operands: Vec<FormulaNode>,
    },
}

/// `new VariableFormulaError(message)` as the drivers print it.
pub fn formula_error(message: impl AsRef<str>) -> String {
    format!("VariableFormulaError: {}", message.as_ref())
}

/// `FormulaFold<T>`.
pub trait FormulaFold<T> {
    fn literal(&mut self, value: &Literal) -> Result<T, String>;
    fn reference(&mut self, id: &JsString) -> Result<T, String>;
    fn operation(&mut self, operator: &JsString, operands: Vec<T>) -> Result<T, String>;
}

/// `foldFormula(node, fold, depth)`.
pub fn fold_formula<T>(
    node: &FormulaNode,
    fold: &mut dyn FormulaFold<T>,
    depth: usize,
) -> Result<T, String> {
    if depth > MAX_FORMULA_DEPTH {
        return Err(formula_error("Formula is too deeply nested"));
    }
    match node {
        FormulaNode::Op { operator, operands } => {
            let mut values = Vec::with_capacity(operands.len());
            for operand in operands {
                values.push(fold_formula(operand, fold, depth + 1)?);
            }
            fold.operation(operator, values)
        }
        FormulaNode::Alias(id) => fold.reference(id),
        FormulaNode::Lit(value) => fold.literal(value),
    }
}

/// The references of a formula in the order `mapFormulaReferences` visits them; the fold's error
/// when the tree is deeper than `MAX_FORMULA_DEPTH`.
pub fn formula_references(node: &FormulaNode) -> Result<Vec<JsString>, String> {
    struct Refs(Vec<JsString>);
    impl FormulaFold<()> for Refs {
        fn literal(&mut self, _: &Literal) -> Result<(), String> {
            Ok(())
        }
        fn reference(&mut self, id: &JsString) -> Result<(), String> {
            self.0.push(id.clone());
            Ok(())
        }
        fn operation(&mut self, _: &JsString, _: Vec<()>) -> Result<(), String> {
            Ok(())
        }
    }
    let mut refs = Refs(Vec::new());
    fold_formula(node, &mut refs, 0).map(|()| refs.0)
}
