//! The Rust port of the JSX node builders in `packages/emit/src/jsx.ts`.
//!
//! The builders and the printers (`printJSX`, `printModule`) live once in the shared library
//! `rust/shared/emit` (ADR-021/022), whose printers run `rust/shared/esrap`; this module binds
//! them.

#![forbid(unsafe_code)]

use emit::jsx;

/// Port of `printJSX` (`packages/emit/src/jsx.ts:124`).
pub fn print_jsx(node: serde_json::Value) -> Result<String, String> {
    jsx::print_jsx(&node)
}

/// Port of `printModule` (`packages/emit/src/jsx.ts:135`).
pub fn print_module(program: serde_json::Value) -> Result<String, String> {
    jsx::print_module(&program)
}

/// Port of `identifier` (`packages/emit/src/jsx.ts:15`).
pub fn identifier(name: String) -> Result<serde_json::Value, String> {
    Ok(jsx::identifier(&name))
}

/// Port of `literal` (`packages/emit/src/jsx.ts:26`).
pub fn literal(value: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(jsx::literal(value))
}

/// Port of `container` (`packages/emit/src/jsx.ts:31`).
pub fn container(expression: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(jsx::container(expression))
}

/// Port of `whitespace` (`packages/emit/src/jsx.ts:37`).
pub fn whitespace(value: String) -> Result<serde_json::Value, String> {
    Ok(jsx::whitespace(&value))
}

/// Port of `stringValue` (`packages/emit/src/jsx.ts:40`).
pub fn string_value(value: String) -> Result<serde_json::Value, String> {
    Ok(jsx::string_value(value))
}

/// Port of `spread` (`packages/emit/src/jsx.ts:44`).
pub fn spread(argument: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(jsx::spread(argument))
}

/// Port of `attribute` (`packages/emit/src/jsx.ts:51`).
pub fn attribute(
    name: String,
    value: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    Ok(jsx::attribute(&name, value))
}

/// Port of `text` (`packages/emit/src/jsx.ts:65`).
pub fn text(value: String) -> Result<serde_json::Value, String> {
    Ok(jsx::text(value))
}

/// Port of `inlineText` (`packages/emit/src/jsx.ts:74`).
pub fn inline_text(value: String) -> Result<serde_json::Value, String> {
    Ok(jsx::inline_text(value))
}

/// Port of `element` (`packages/emit/src/jsx.ts:92`).
pub fn element(
    tag: String,
    attributes: serde_json::Value,
    children: serde_json::Value,
    depth: f64,
    inline: Option<bool>,
) -> Result<serde_json::Value, String> {
    jsx::element(&tag, attributes, children, depth, inline)
}

/// Port of `fragment` (`packages/emit/src/jsx.ts:115`).
pub fn fragment(children: serde_json::Value, depth: f64) -> Result<serde_json::Value, String> {
    jsx::fragment(children, depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use emit::jsx::indent;
    use serde_json::{Value, json};

    #[test]
    fn repeat_rejects_negative_and_infinite_counts() {
        assert_eq!(indent("\n", 2.0).unwrap(), "\n    ");
        assert_eq!(indent("\n", -0.5).unwrap(), "\n");
        assert_eq!(indent("\n", f64::NAN).unwrap(), "\n");
        assert!(indent("\n", -1.5).unwrap_err().ends_with("-1.5"));
        assert!(
            indent("\n", 1e300)
                .unwrap_err()
                .ends_with("Invalid string length")
        );
    }

    #[test]
    fn text_trims_as_javascript_does() {
        assert_eq!(text("a".into()).unwrap()["type"], "JSXText");
        assert_eq!(text(" a".into()).unwrap()["type"], "JSXExpressionContainer");
        assert_eq!(text("a\u{85}".into()).unwrap()["type"], "JSXText");
        assert_eq!(
            text("\u{feff}a".into()).unwrap()["type"],
            "JSXExpressionContainer"
        );
    }

    #[test]
    fn dotted_tags_become_member_expressions() {
        let node = element("A.B".into(), json!([]), json!([]), 0.0, None).unwrap();
        assert_eq!(
            node["openingElement"]["name"]["type"],
            "JSXMemberExpression"
        );
        assert_eq!(node["closingElement"], Value::Null);
    }
}
