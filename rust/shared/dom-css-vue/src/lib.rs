//! `packages/dom-css/src/export/components/vue.ts`: a generated component as a Vue single-file
//! component on Reka UI, its parts and props, its icons and shaders, and a scoped stylesheet.
//!
//! The ESTree and template nodes come from `rust/shared/emit`; the component model and its
//! parts from `rust/shared/dom-css-components`; parsing from `rust/shared/acorn`.

#![forbid(unsafe_code)]

pub mod index;

use serde_json::Value;

/// `es.parseModule`: the program the source parses to.
pub fn parse_module(source: &str) -> Result<Value, String> {
    acorn::parser::parse_module(source)
}

/// `es.parseExpression`: the expression the source parses to.
pub fn parse_expression(source: &str) -> Result<Value, String> {
    let program = acorn::parser::parse_module(&format!("({source})"))?;
    let expression = program
        .get("body")
        .and_then(Value::as_array)
        .and_then(|body| body.first())
        .and_then(|statement| statement.get("expression"))
        .cloned();
    match expression {
        Some(expression) if emit::estree::is_node(&expression) => Ok(expression),
        _ => Err(format!("Expected an expression: {source}")),
    }
}

/// `es.parseType`: the type the source parses to.
pub fn parse_type(source: &str) -> Result<Value, String> {
    let program = acorn::parser::parse_module(&format!("type T = {source}"))?;
    let type_annotation = program
        .get("body")
        .and_then(Value::as_array)
        .and_then(|body| body.first())
        .and_then(|statement| statement.get("typeAnnotation"))
        .cloned();
    match type_annotation {
        Some(type_annotation) if emit::estree::is_node(&type_annotation) => Ok(type_annotation),
        _ => Err(format!("Expected a type: {source}")),
    }
}

/// `es.fill` with a plain object of holes.
pub fn fill(template: &Value, holes: Vec<(&str, Value)>) -> Result<Value, String> {
    let mut filled = serde_json::Map::new();
    for (key, value) in holes {
        filled.insert(key.to_owned(), value);
    }
    emit::estree::fill(template, &Value::Object(filled))
}

/// The statements a filled template body holds.
pub fn body(template: &Value, holes: Vec<(&str, Value)>) -> Result<Vec<Value>, String> {
    Ok(fill(template, holes)?
        .get("body")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}
