//! The Rust port of `packages/emit/src/estree.ts`.
//!
//! The parser (`parseModule`, `parseExpression`, `parseType`) is `rust/shared/acorn`; the
//! builders, `fill` and the printer (`printModule`, `printExpression` over `rust/shared/esrap`)
//! live in the shared library `rust/shared/emit` (ADR-021/022), which other ports call as their
//! TypeScript imports `@pairdraw/emit`; this module binds them.

#![forbid(unsafe_code)]

use emit::estree;

/// Port of `parseModule` (`packages/emit/src/estree.ts:30`).
pub fn parse_module(source: String) -> Result<serde_json::Value, String> {
    acorn::parser::parse_module(&source)
}

/// Port of `parseExpression` (`packages/emit/src/estree.ts:36`).
pub fn parse_expression(source: String) -> Result<serde_json::Value, String> {
    let program = acorn::parser::parse_module(&format!("({source})"))?;
    let expression = program
        .get("body")
        .and_then(serde_json::Value::as_array)
        .and_then(|body| body.first())
        .and_then(|statement| statement.get("expression"))
        .cloned();
    match expression {
        Some(expression) if estree::is_node(&expression) => Ok(expression),
        _ => Err(format!("Expected an expression: {source}")),
    }
}

/// Port of `parseType` (`packages/emit/src/estree.ts:42`).
pub fn parse_type(source: String) -> Result<serde_json::Value, String> {
    let program = acorn::parser::parse_module(&format!("type T = {source}"))?;
    let type_annotation = program
        .get("body")
        .and_then(serde_json::Value::as_array)
        .and_then(|body| body.first())
        .and_then(|statement| statement.get("typeAnnotation"))
        .cloned();
    match type_annotation {
        Some(type_annotation) if estree::is_node(&type_annotation) => Ok(type_annotation),
        _ => Err(format!("Expected a type: {source}")),
    }
}

/// Port of `isNode` (`packages/emit/src/estree.ts:15`).
pub fn is_node(value: serde_json::Value) -> Result<bool, String> {
    Ok(estree::is_node(&value))
}

/// Port of `child` (`packages/emit/src/estree.ts:20`).
pub fn child(node: Option<serde_json::Value>, key: String) -> Result<serde_json::Value, String> {
    Ok(estree::child(node.as_ref(), &key))
}

/// Port of `children` (`packages/emit/src/estree.ts:25`).
pub fn children(
    node: Option<serde_json::Value>,
    key: String,
) -> Result<Vec<serde_json::Value>, String> {
    Ok(estree::children(node.as_ref(), &key))
}

/// Port of `fill` (`packages/emit/src/estree.ts:57`).
pub fn fill(
    template: serde_json::Value,
    holes: serde_json::Value,
) -> Result<serde_json::Value, String> {
    emit::estree::fill(&template, &holes)
}

/// Port of `printModule` (`packages/emit/src/estree.ts:98`).
pub fn print_module(program: serde_json::Value) -> Result<String, String> {
    emit::estree::print_module(&program)
}

/// Port of `printExpression` (`packages/emit/src/estree.ts:103`).
pub fn print_expression(expression: serde_json::Value) -> Result<String, String> {
    emit::estree::print_expression(&expression)
}

/// Port of `identifier` (`packages/emit/src/estree.ts:112`).
pub fn identifier(name: String) -> Result<serde_json::Value, String> {
    Ok(estree::identifier(&name))
}

/// Port of `string` (`packages/emit/src/estree.ts:114`).
pub fn string(value: String) -> Result<serde_json::Value, String> {
    Ok(estree::string(value))
}

/// Port of `number` (`packages/emit/src/estree.ts:117`).
pub fn number(value: f64) -> Result<serde_json::Value, String> {
    estree::number(value)
}

/// Port of `isIdentifierName` (`packages/emit/src/estree.ts:126`).
pub fn is_identifier_name(name: String) -> Result<bool, String> {
    Ok(estree::is_identifier_name(&name))
}

/// Port of `object` (`packages/emit/src/estree.ts:130`).
pub fn object(entries: serde_json::Value) -> Result<serde_json::Value, String> {
    estree::object(&entries)
}

/// Port of `array` (`packages/emit/src/estree.ts:145`).
pub fn array(elements: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(estree::array(elements))
}

/// Port of `member` (`packages/emit/src/estree.ts:148`).
pub fn member(object: serde_json::Value, key: String) -> Result<serde_json::Value, String> {
    Ok(estree::member(object, key))
}

/// Port of `json` (`packages/emit/src/estree.ts:163`).
pub fn json(value: serde_json::Value) -> Result<serde_json::Value, String> {
    estree::json(&value)
}

/// Port of `call` (`packages/emit/src/estree.ts:174`).
pub fn call(callee: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(estree::call(callee, args))
}

/// Port of `stringUnionType` (`packages/emit/src/estree.ts:181`).
pub fn string_union_type(values: Vec<String>) -> Result<serde_json::Value, String> {
    Ok(estree::string_union_type(values))
}

/// Port of `objectType` (`packages/emit/src/estree.ts:189`).
pub fn object_type(entries: serde_json::Value) -> Result<serde_json::Value, String> {
    estree::object_type(&entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json as value;

    #[test]
    fn writes_negative_numbers_as_unary_minus() {
        assert_eq!(number(-2.0).unwrap()["operator"], "-");
        assert_eq!(number(0.5).unwrap()["value"], 0.5);
        assert!(number(f64::NAN).is_err());
    }

    #[test]
    fn reads_identifier_names_as_ascii() {
        assert!(is_identifier_name("$a_1".into()).unwrap());
        assert!(!is_identifier_name("a-b".into()).unwrap());
        assert!(!is_identifier_name("é".into()).unwrap());
        assert!(!is_identifier_name(String::new()).unwrap());
    }

    #[test]
    fn json_quotes_keys_that_are_not_identifiers() {
        let node = json(value!({ "a-b": [1, true] })).unwrap();
        assert_eq!(node["properties"][0]["key"]["type"], "Literal");
        assert_eq!(node["properties"][0]["value"]["type"], "ArrayExpression");
    }
}
