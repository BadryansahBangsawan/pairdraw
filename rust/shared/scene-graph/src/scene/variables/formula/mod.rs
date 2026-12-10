//! Variable formulas (`variables/formula/`): the tokenizer, Pratt parser, type checker, evaluator
//! and printer, and the graph-facing entry points of `formula/index.ts`: reference names, the
//! formula's source text, and draft validation.

pub mod check;
pub mod evaluate;
pub mod parse;
pub mod print;
pub mod schema;
pub mod signatures;
pub mod tokens;
pub mod tree;

use std::collections::HashMap;

use self::parse::{Reference, parse_formula_syntax};
use self::print::{PrintOptions, print_formula};
use self::signatures::ValueType;
use self::tree::{FormulaNode, Literal, formula_error};
use super::model::VarValue;
use super::resolve::Strict;
use crate::scene::Graph;
use crate::types::JsString;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn has_brace(text: &[u16]) -> bool {
    text.iter()
        .any(|u| *u == u16::from(b'{') || *u == u16::from(b'}'))
}

/// `TYPE_NAMES`.
fn type_name(type_: ValueType) -> &'static str {
    match type_ {
        ValueType::Float => "a number",
        ValueType::Boolean => "true or false",
        ValueType::String => "text",
        ValueType::Color => "a color",
    }
}

impl Graph {
    /// `qualifiedName(graph, id)`.
    fn qualified_name(&self, id: &JsString) -> Option<Vec<u16>> {
        let variable = self.vars.variables.get(id)?;
        let mut name = match self.vars.collections.get(&variable.collection_id) {
            Some(collection) => collection.name.0.clone(),
            None => variable.collection_id.0.clone(),
        };
        name.extend(units("::"));
        name.extend_from_slice(&variable.name.0);
        Some(name)
    }

    /// `variableFormulaReference(graph, id)`.
    pub fn variable_formula_reference(&self, id: &JsString) -> Vec<u16> {
        let by_id = || {
            let mut text = units("{#");
            text.extend_from_slice(&id.0);
            text.extend(units("}"));
            text
        };
        let braced = |name: &[u16]| {
            let mut text = units("{");
            text.extend_from_slice(name);
            text.extend(units("}"));
            text
        };
        let Some(variable) = self.vars.variables.get(id).filter(|v| !v.is_deleted()) else {
            return by_id();
        };
        let live = self.live_variables();
        let count = |name: &[u16], of: &dyn Fn(&JsString) -> Option<Vec<u16>>| {
            live.iter()
                .filter(|other| of(other).as_deref() == Some(name))
                .count()
                == 1
        };
        let plain = &variable.name.0;
        let trimmed = {
            let start = plain
                .iter()
                .position(|u| !super::text::js_space(*u))
                .unwrap_or(plain.len());
            let end = plain
                .iter()
                .rposition(|u| !super::text::js_space(*u))
                .map_or(start, |e| e + 1);
            &plain[start..end.max(start)]
        };
        if !has_brace(plain)
            && plain.first() != Some(&u16::from(b'#'))
            && trimmed == plain.as_slice()
            && count(plain, &|other| {
                self.vars.variables.get(other).map(|v| v.name.0.clone())
            })
        {
            return braced(plain);
        }
        let qualified = self.qualified_name(id).unwrap_or_default();
        if has_brace(&qualified) || !count(&qualified, &|other| self.qualified_name(other)) {
            by_id()
        } else {
            braced(&qualified)
        }
    }

    /// `formatVariableFormula(graph, value, options)`.
    pub fn format_variable_formula(
        &self,
        value: &VarValue,
        width: Option<f64>,
        display: Option<print::DisplayName<'_>>,
    ) -> Result<Vec<u16>, String> {
        let reference = |id: &JsString| self.variable_formula_reference(id);
        let types = |id: &JsString| self.vars.variables.get(id).map(|v| v.type_);
        let options = PrintOptions {
            width,
            display,
            type_: Some(&types),
        };
        let node = match value {
            VarValue::Formula { node, .. } => node.clone(),
            VarValue::Alias(id) => FormulaNode::Alias(id.clone()),
            VarValue::Compose { .. } | VarValue::Unsupported { .. } => return Ok(Vec::new()),
            literal => match literal.as_literal() {
                Some(literal) => FormulaNode::Lit(literal),
                None => return Ok(units("undefined")),
            },
        };
        print_formula(&node, &reference, &options)
    }

    /// `resolveReference(graph, collectionId, name)`.
    fn resolve_reference(
        &self,
        collection_id: &JsString,
        name: &JsString,
    ) -> Result<Reference, String> {
        if name.0.first() == Some(&u16::from(b'#')) {
            let id = JsString(name.0[1..].to_vec());
            if let Some(variable) = self.vars.variables.get(&id) {
                return Ok(Reference {
                    id: variable.id.clone(),
                    type_: variable.type_,
                });
            }
        }
        let candidates: Vec<JsString> = self
            .live_variables()
            .into_iter()
            .filter(|candidate| {
                self.qualified_name(candidate).as_deref() == Some(name.0.as_slice())
                    || self
                        .vars
                        .variables
                        .get(candidate)
                        .is_some_and(|v| v.name == *name)
            })
            .collect();
        let local: Vec<JsString> = candidates
            .iter()
            .filter(|c| {
                self.vars
                    .variables
                    .get(*c)
                    .is_some_and(|v| v.collection_id == *collection_id)
            })
            .cloned()
            .collect();
        let matches = if local.len() == 1 { local } else { candidates };
        let shown = String::from_utf16_lossy(&name.0);
        let Some(found) = matches.first().and_then(|id| self.vars.variables.get(id)) else {
            return Err(formula_error(format!("No variable named {shown}")));
        };
        if matches.len() != 1 {
            return Err(formula_error(format!(
                "More than one variable is named {shown}"
            )));
        }
        Ok(Reference {
            id: found.id.clone(),
            type_: found.type_,
        })
    }

    /// `parseVariableFormula(graph, variableId, modeId, source)`: the value to store and what it
    /// resolves to in that mode.
    pub fn parse_variable_formula(
        &self,
        variable_id: &JsString,
        mode_id: &JsString,
        source: &[u16],
    ) -> Result<(VarValue, Literal), String> {
        let Some(variable) = self.vars.variables.get(variable_id) else {
            return Err(formula_error("Select a variable"));
        };
        let has_mode = self
            .vars
            .collections
            .get(&variable.collection_id)
            .is_some_and(|c| c.modes.iter().any(|m| m.mode_id == *mode_id));
        if !has_mode {
            return Err(formula_error("Unknown variable mode"));
        }
        let collection_id = variable.collection_id.clone();
        let parsed = parse_formula_syntax(source, &mut |name| {
            self.resolve_reference(&collection_id, name)
        })?;
        if parsed.type_ != variable.type_ {
            return Err(formula_error(format!(
                "This gives {}, but {} holds {}",
                type_name(parsed.type_),
                String::from_utf16_lossy(&variable.name.0),
                type_name(variable.type_)
            )));
        }
        let value = match parsed.node {
            node @ FormulaNode::Op { .. } => VarValue::Formula {
                type_: variable.type_,
                node,
            },
            FormulaNode::Alias(id) => VarValue::Alias(id),
            FormulaNode::Lit(literal) => VarValue::from_literal(literal),
        };
        let own = collection_id.clone();
        let mode = mode_id.clone();
        let mode_for = move |g: &Graph, c: &JsString| {
            if *c == own {
                mode.clone()
            } else {
                g.get_active_mode_id(c)
            }
        };
        let mut ctx = Strict {
            mode_for: &mode_for,
            memo: HashMap::new(),
            overrides: Some((variable_id, &value)),
        };
        let resolved = self.resolve_strict(variable_id, &mut ctx, &mut Vec::new())?;
        Ok((value, resolved))
    }
}
