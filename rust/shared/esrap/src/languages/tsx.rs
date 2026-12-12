//! esrap 2.3.13's `languages/tsx` layer (`src/languages/tsx/index.js`): the TypeScript visitors
//! plus the JSX ones, and its unambiguous single-parameter `TSTypeParameterDeclaration`.

use serde_json::Value;

use crate::context::Context;

pub fn has(kind: &str) -> bool {
    matches!(
        kind,
        "TSTypeParameterDeclaration"
            | "JSXElement"
            | "JSXOpeningElement"
            | "JSXClosingElement"
            | "JSXNamespacedName"
            | "JSXIdentifier"
            | "JSXMemberExpression"
            | "JSXText"
            | "JSXAttribute"
            | "JSXEmptyExpression"
            | "JSXFragment"
            | "JSXOpeningFragment"
            | "JSXClosingFragment"
            | "JSXExpressionContainer"
            | "JSXSpreadChild"
            | "JSXSpreadAttribute"
    )
}

pub fn visit(context: &mut Context<'_>, kind: &str, node: &Value) {
    match kind {
        // Keep single-parameter declarations unambiguous with JSX.
        "TSTypeParameterDeclaration" => {
            context.write("<", None);
            let params = crate::languages::ts::array(node, "params");
            for (index, param) in params.iter().enumerate() {
                if index > 0 {
                    context.write(", ", None);
                }
                context.visit(param);
            }
            if params.len() == 1 {
                context.write(",", None);
            }
            context.write(">", None);
        }
        "JSXElement" => jsx_element(context, node),
        "JSXOpeningElement" => jsx_opening_element(context, node),
        "JSXClosingElement" => jsx_closing_element(context, node),
        "JSXNamespacedName" => jsx_namespaced_name(context, node),
        "JSXIdentifier" => {
            let name = crate::languages::ts::get_str(node, "name").unwrap_or("");
            context.write(name, Some(node));
        }
        "JSXMemberExpression" => {
            context.visit(crate::languages::ts::get(node, "object").unwrap_or(&Value::Null));
            context.write(".", None);
            context.visit(crate::languages::ts::get(node, "property").unwrap_or(&Value::Null));
        }
        "JSXText" => {
            let raw = crate::languages::ts::get_str(node, "raw");
            let value = crate::languages::ts::get_str(node, "value").unwrap_or("");
            context.write(raw.unwrap_or(value), Some(node));
        }
        "JSXAttribute" => {
            context.visit(crate::languages::ts::get(node, "name").unwrap_or(&Value::Null));
            if let Some(value) = crate::languages::ts::get(node, "value").filter(|v| !v.is_null()) {
                context.write("=", None);
                context.visit(value);
            }
        }
        "JSXEmptyExpression" => {}
        "JSXFragment" => jsx_fragment(context, node),
        "JSXOpeningFragment" => context.write("<>", None),
        "JSXClosingFragment" => context.write("</>", None),
        "JSXExpressionContainer" => {
            context.write("{", None);
            context.visit(crate::languages::ts::get(node, "expression").unwrap_or(&Value::Null));
            context.write("}", None);
        }
        "JSXSpreadChild" => {
            context.write("{...", None);
            context.visit(crate::languages::ts::get(node, "expression").unwrap_or(&Value::Null));
            context.write("}", None);
        }
        "JSXSpreadAttribute" => {
            context.write("{...", None);
            context.visit(crate::languages::ts::get(node, "argument").unwrap_or(&Value::Null));
            context.write("}", None);
        }
        other => context.fail(format!("Not yet ported: {other}")),
    }
}

fn jsx_element(context: &mut Context<'_>, node: &Value) {
    context.visit(crate::languages::ts::get(node, "openingElement").unwrap_or(&Value::Null));
    let children = crate::languages::ts::array(node, "children");
    if !children.is_empty() {
        context.indent();
    }
    for child in children {
        context.visit(child);
    }
    if !children.is_empty() {
        context.dedent();
    }
    if let Some(closing) =
        crate::languages::ts::get(node, "closingElement").filter(|v| !v.is_null())
    {
        context.visit(closing);
    }
}

fn jsx_opening_element(context: &mut Context<'_>, node: &Value) {
    context.write("<", None);
    context.visit(crate::languages::ts::get(node, "name").unwrap_or(&Value::Null));
    if let Some(type_arguments) =
        crate::languages::ts::get(node, "typeArguments").filter(|v| !v.is_null())
    {
        context.visit(type_arguments);
    }
    for attribute in crate::languages::ts::array(node, "attributes") {
        context.write(" ", None);
        context.visit(attribute);
    }
    if crate::languages::ts::get_bool(node, "selfClosing") {
        context.write(" /", None);
    }
    context.write(">", None);
}

fn jsx_closing_element(context: &mut Context<'_>, node: &Value) {
    context.write("</", None);
    context.visit(crate::languages::ts::get(node, "name").unwrap_or(&Value::Null));
    context.write(">", None);
}

fn jsx_namespaced_name(context: &mut Context<'_>, node: &Value) {
    context.visit(crate::languages::ts::get(node, "namespace").unwrap_or(&Value::Null));
    context.write(":", None);
    context.visit(crate::languages::ts::get(node, "name").unwrap_or(&Value::Null));
}

fn jsx_fragment(context: &mut Context<'_>, node: &Value) {
    context.visit(crate::languages::ts::get(node, "openingFragment").unwrap_or(&Value::Null));
    let children = crate::languages::ts::array(node, "children");
    if !children.is_empty() {
        context.indent();
    }
    for child in children {
        context.visit(child);
    }
    if !children.is_empty() {
        context.dedent();
    }
    context.visit(crate::languages::ts::get(node, "closingFragment").unwrap_or(&Value::Null));
}
