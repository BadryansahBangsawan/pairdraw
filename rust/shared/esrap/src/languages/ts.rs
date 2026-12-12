//! esrap 2.3.13's `languages/ts` visitors (`src/languages/ts/index.js`), ported for ASTs without
//! `loc` and without `comments` (the usage map: no caller passes `comments`, and the ASTs the
//! app prints carry no locations). Comments, source maps and the JSDoc cast machinery are the
//! only parts those options drive, so they are absent here; every other branch is transliterated.

use serde_json::{Map, Value};

use crate::context::Context;

/// A node the TypeScript visitors handle.
pub fn has(kind: &str) -> bool {
    matches!(
        kind,
        "ArrayExpression"
            | "ArrayPattern"
            | "ArrowFunctionExpression"
            | "AssignmentExpression"
            | "AssignmentPattern"
            | "AwaitExpression"
            | "BinaryExpression"
            | "BlockStatement"
            | "BreakStatement"
            | "CallExpression"
            | "ChainExpression"
            | "ClassBody"
            | "ClassDeclaration"
            | "ClassExpression"
            | "ConditionalExpression"
            | "ContinueStatement"
            | "DebuggerStatement"
            | "Decorator"
            | "DoWhileStatement"
            | "EmptyStatement"
            | "ExportAllDeclaration"
            | "ExportDefaultDeclaration"
            | "ExportNamedDeclaration"
            | "ExportSpecifier"
            | "ExpressionStatement"
            | "ForStatement"
            | "ForInStatement"
            | "ForOfStatement"
            | "FunctionDeclaration"
            | "FunctionExpression"
            | "Identifier"
            | "IfStatement"
            | "ImportDeclaration"
            | "ImportExpression"
            | "ImportSpecifier"
            | "LabeledStatement"
            | "Literal"
            | "LogicalExpression"
            | "MemberExpression"
            | "MetaProperty"
            | "NewExpression"
            | "ObjectExpression"
            | "ObjectPattern"
            | "ParenthesizedExpression"
            | "PrivateIdentifier"
            | "Program"
            | "Property"
            | "PropertyDefinition"
            | "RestElement"
            | "ReturnStatement"
            | "SequenceExpression"
            | "SpreadElement"
            | "StaticBlock"
            | "Super"
            | "SwitchCase"
            | "SwitchStatement"
            | "TaggedTemplateExpression"
            | "TemplateLiteral"
            | "TemplateElement"
            | "ThisExpression"
            | "ThrowStatement"
            | "CatchClause"
            | "MethodDefinition"
            | "TSAbstractMethodDefinition"
            | "TSDeclareFunction"
            | "TSNumberKeyword"
            | "TSStringKeyword"
            | "TSBooleanKeyword"
            | "TSAnyKeyword"
            | "TSVoidKeyword"
            | "TSUnknownKeyword"
            | "TSNeverKeyword"
            | "TSSymbolKeyword"
            | "TSNullKeyword"
            | "TSUndefinedKeyword"
            | "TSObjectKeyword"
            | "TSBigIntKeyword"
            | "TSIntrinsicKeyword"
            | "TSArrayType"
            | "TSTypeAnnotation"
            | "TSTypeLiteral"
            | "TSPropertySignature"
            | "TSTypeReference"
            | "TSTypeOperator"
            | "TSTemplateLiteralType"
            | "TSJSDocNullableType"
            | "TSParameterProperty"
            | "TSExportAssignment"
            | "TSNamespaceExportDeclaration"
            | "TSExpressionWithTypeArguments"
            | "TSTypeAssertion"
            | "TSTypeParameterInstantiation"
            | "TSTypeParameterDeclaration"
            | "TSTypeParameter"
            | "TSTypePredicate"
            | "TSTypeQuery"
            | "TSClassImplements"
            | "TSEnumMember"
            | "TSFunctionType"
            | "TSConstructorType"
            | "TSIndexSignature"
            | "TSMappedType"
            | "TSMethodSignature"
            | "TSTupleType"
            | "TSNamedTupleMember"
            | "TSUnionType"
            | "TSIntersectionType"
            | "TSInferType"
            | "TSLiteralType"
            | "TSCallSignatureDeclaration"
            | "TSConditionalType"
            | "TSConstructSignatureDeclaration"
            | "TSExternalModuleReference"
            | "TSIndexedAccessType"
            | "TSImportEqualsDeclaration"
            | "TSImportType"
            | "TSOptionalType"
            | "TSRestType"
            | "TSThisType"
            | "TSAsExpression"
            | "TSEnumDeclaration"
            | "TSModuleBlock"
            | "TSModuleDeclaration"
            | "TSNonNullExpression"
            | "TSInterfaceBody"
            | "TSInterfaceDeclaration"
            | "TSInstantiationExpression"
            | "TSInterfaceHeritage"
            | "TSParenthesizedType"
            | "TSSatisfiesExpression"
            | "TSTypeAliasDeclaration"
            | "TSQualifiedName"
            | "TSAbstractPropertyDefinition"
            | "AccessorProperty"
            | "TSAbstractAccessorProperty"
            | "TryStatement"
            | "UnaryExpression"
            | "UpdateExpression"
            | "VariableDeclaration"
            | "VariableDeclarator"
            | "WhileStatement"
            | "WithStatement"
            | "YieldExpression"
    )
}

pub fn visit(context: &mut Context<'_>, kind: &str, node: &Value) {
    match kind {
        "Program" => program(context, node),
        "ExpressionStatement" => expression_statement(context, node),
        "Identifier" => identifier(context, node),
        "PrivateIdentifier" => private_identifier(context, node),
        "Literal" => literal(context, node),
        "VariableDeclaration" => variable_declaration(context, node),
        "VariableDeclarator" => variable_declarator(context, node),
        "BinaryExpression" | "LogicalExpression" => binary(context, node),
        "UnaryExpression" => unary(context, node),
        "UpdateExpression" => update(context, node),
        "SequenceExpression" => sequence_expression(context, node),
        "ParenthesizedExpression" => parenthesized(context, node),
        "ArrayExpression" | "ArrayPattern" => array_expression(context, node),
        "ObjectExpression" => object_expression(context, node),
        "ObjectPattern" => object_pattern(context, node),
        "Property" => property(context, node),
        "MemberExpression" => member_expression(context, node),
        "CallExpression" | "NewExpression" => call_expression(context, node),
        "ChainExpression" => chain_expression(context, node),
        "ArrowFunctionExpression" => arrow_function(context, node),
        "AssignmentExpression" => assignment_expression(context, node),
        "AssignmentPattern" => assignment_pattern(context, node),
        "AwaitExpression" => await_expression(context, node),
        "ConditionalExpression" => conditional_expression(context, node),
        "EmptyStatement" => context.write(";", None),
        "BlockStatement" | "ClassBody" => block_statement(context, node),
        "ReturnStatement" => return_statement(context, node),
        "ThrowStatement" => throw_statement(context, node),
        "BreakStatement" => break_statement(context, node),
        "ContinueStatement" => continue_statement(context, node),
        "DebuggerStatement" => {
            context.write("debugger", Some(node));
            context.write(";", None);
        }
        "DoWhileStatement" => do_while_statement(context, node),
        "WhileStatement" => while_statement(context, node),
        "IfStatement" => if_statement(context, node),
        "LabeledStatement" => labeled_statement(context, node),
        "ForStatement" => for_statement(context, node),
        "ForInStatement" | "ForOfStatement" => for_in_of(context, node),
        "TryStatement" => try_statement(context, node),
        "CatchClause" => catch_clause(context, node),
        "SwitchStatement" => switch_statement(context, node),
        "SwitchCase" => switch_case(context, node),
        "ClassDeclaration" | "ClassExpression" => class_declaration(context, node),
        "MethodDefinition" | "TSAbstractMethodDefinition" => method_definition(context, node),
        "PropertyDefinition"
        | "TSAbstractPropertyDefinition"
        | "AccessorProperty"
        | "TSAbstractAccessorProperty" => property_definition(context, node),
        "FunctionDeclaration" | "FunctionExpression" => function_declaration(context, node),
        "ThisExpression" => context.write("this", None),
        "Super" => context.write("super", None),
        "TemplateLiteral" => template_literal(context, node),
        "TaggedTemplateExpression" => tagged_template(context, node),
        "StaticBlock" => static_block(context, node),
        "MetaProperty" => meta_property(context, node),
        "Decorator" => decorator(context, node),
        "ImportDeclaration" => import_declaration(context, node),
        "ImportSpecifier" => import_specifier(context, node),
        "ImportExpression" => import_expression(context, node),
        "ExportAllDeclaration" => export_all(context, node),
        "ExportDefaultDeclaration" => export_default(context, node),
        "ExportNamedDeclaration" => export_named(context, node),
        "ExportSpecifier" => export_specifier(context, node),
        "SpreadElement" | "RestElement" => rest_spread(context, node),
        "YieldExpression" => yield_expression(context, node),
        "TSDeclareFunction" => ts_declare_function(context, node),
        "TSNumberKeyword" => write_node(context, "number", node),
        "TSStringKeyword" => write_node(context, "string", node),
        "TSBooleanKeyword" => write_node(context, "boolean", node),
        "TSAnyKeyword" => write_node(context, "any", node),
        "TSVoidKeyword" => write_node(context, "void", node),
        "TSUnknownKeyword" => write_node(context, "unknown", node),
        "TSNeverKeyword" => write_node(context, "never", node),
        "TSSymbolKeyword" => write_node(context, "symbol", node),
        "TSNullKeyword" => write_node(context, "null", node),
        "TSUndefinedKeyword" => write_node(context, "undefined", node),
        "TSObjectKeyword" => write_node(context, "object", node),
        "TSBigIntKeyword" => write_node(context, "bigint", node),
        "TSIntrinsicKeyword" => write_node(context, "intrinsic", node),
        "TSArrayType" => ts_array_type(context, node),
        "TSTypeAnnotation" => ts_type_annotation(context, node),
        "TSTypeLiteral" => ts_type_literal(context, node),
        "TSPropertySignature" => ts_property_signature(context, node),
        "TSTypeReference" => ts_type_reference(context, node),
        "TSTypeOperator" => ts_type_operator(context, node),
        "TSTemplateLiteralType" => ts_template_literal_type(context, node),
        "TSJSDocNullableType" => ts_jsdoc_nullable(context, node),
        "TSParameterProperty" => ts_parameter_property(context, node),
        "TSExportAssignment" => ts_export_assignment(context, node),
        "TSNamespaceExportDeclaration" => ts_namespace_export(context, node),
        "TSExpressionWithTypeArguments" => ts_expression_with_type_arguments(context, node),
        "TSTypeAssertion" => ts_type_assertion(context, node),
        "TSTypeParameterInstantiation" => ts_type_parameter_instantiation(context, node),
        "TSTypeParameterDeclaration" => ts_type_parameter_declaration(context, node),
        "TSTypeParameter" => ts_type_parameter(context, node),
        "TSTypePredicate" => ts_type_predicate(context, node),
        "TSTypeQuery" => ts_type_query(context, node),
        "TSClassImplements" => ts_class_implements(context, node),
        "TSEnumMember" => ts_enum_member(context, node),
        "TSFunctionType" | "TSConstructorType" => ts_function_type(context, node),
        "TSIndexSignature" => ts_index_signature(context, node),
        "TSMappedType" => ts_mapped_type(context, node),
        "TSMethodSignature" => ts_method_signature(context, node),
        "TSTupleType" => ts_tuple_type(context, node),
        "TSNamedTupleMember" => ts_named_tuple_member(context, node),
        "TSUnionType" => ts_union_type(context, node),
        "TSIntersectionType" => ts_intersection_type(context, node),
        "TSInferType" => ts_infer_type(context, node),
        "TSLiteralType" => ts_literal_type(context, node),
        "TSCallSignatureDeclaration" | "TSConstructSignatureDeclaration" => {
            ts_call_signature(context, node)
        }
        "TSConditionalType" => ts_conditional_type(context, node),
        "TSExternalModuleReference" => ts_external_module_reference(context, node),
        "TSIndexedAccessType" => ts_indexed_access_type(context, node),
        "TSImportEqualsDeclaration" => ts_import_equals(context, node),
        "TSImportType" => ts_import_type(context, node),
        "TSOptionalType" => ts_optional_type(context, node),
        "TSRestType" => ts_rest_type(context, node),
        "TSThisType" => write_node(context, "this", node),
        "TSAsExpression" => ts_as_expression(context, node),
        "TSEnumDeclaration" => ts_enum_declaration(context, node),
        "TSModuleBlock" => ts_module_block(context, node),
        "TSModuleDeclaration" => ts_module_declaration(context, node),
        "TSNonNullExpression" => ts_non_null_expression(context, node),
        "TSInterfaceBody" => ts_interface_body(context, node),
        "TSInterfaceDeclaration" => ts_interface_declaration(context, node),
        "TSInstantiationExpression" => ts_instantiation_expression(context, node),
        "TSInterfaceHeritage" => ts_interface_heritage(context, node),
        "TSParenthesizedType" => ts_parenthesized_type(context, node),
        "TSSatisfiesExpression" => ts_satisfies_expression(context, node),
        "TSTypeAliasDeclaration" => ts_type_alias_declaration(context, node),
        "TSQualifiedName" => ts_qualified_name(context, node),
        other => context.fail(format!("Not yet ported: {other}")),
    }
}

// ---- JavaScript-shaped helpers -------------------------------------------------------------

pub fn get<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    node.as_object().and_then(|object| object.get(key))
}

pub fn get_str<'a>(node: &'a Value, key: &str) -> Option<&'a str> {
    get(node, key).and_then(Value::as_str)
}

pub fn get_bool(node: &Value, key: &str) -> bool {
    matches!(get(node, key), Some(Value::Bool(true)))
}

pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None => false,
        Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(_)) => true,
    }
}

pub fn array<'a>(node: &'a Value, key: &str) -> &'a [Value] {
    match get(node, key) {
        Some(Value::Array(items)) => items,
        _ => &[],
    }
}

pub fn kind(node: &Value) -> &str {
    get_str(node, "type").unwrap_or("")
}

fn write_node(context: &mut Context<'_>, text: &str, node: &Value) {
    context.write(text, Some(node));
}

/// `quote(string, char)`.
pub fn quote(text: &str, character: char) -> String {
    let mut out = String::new();
    out.push(character);
    for c in text.chars() {
        if c == '\\' {
            out.push_str("\\\\");
        } else if c == character {
            out.push('\\');
            out.push(c);
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\r' {
            out.push_str("\\r");
        } else {
            out.push(c);
        }
    }
    out.push(character);
    out
}

fn precedence(kind: &str) -> Option<i32> {
    Some(match kind {
        "JSXFragment"
        | "JSXElement"
        | "ArrayPattern"
        | "ObjectPattern"
        | "ArrayExpression"
        | "TaggedTemplateExpression"
        | "ThisExpression"
        | "Identifier"
        | "TemplateLiteral"
        | "Super"
        | "SequenceExpression" => 20,
        "MemberExpression"
        | "MetaProperty"
        | "CallExpression"
        | "ChainExpression"
        | "ImportExpression"
        | "NewExpression"
        | "TSNonNullExpression" => 19,
        "Literal" | "TSInstantiationExpression" | "TSTypeAssertion" => 18,
        "AwaitExpression" | "ClassExpression" | "FunctionExpression" | "ObjectExpression" => 17,
        "UpdateExpression" => 16,
        "UnaryExpression" => 15,
        "BinaryExpression" => 14,
        "TSAsExpression" | "TSSatisfiesExpression" => 13,
        "LogicalExpression" => 12,
        "ConditionalExpression" => 4,
        "ArrowFunctionExpression" | "AssignmentExpression" => 3,
        "YieldExpression" => 2,
        "RestElement" => 1,
        _ => return None,
    })
}

fn operator_precedence(operator: &str) -> Option<i32> {
    Some(match operator {
        "||" => 2,
        "&&" => 3,
        "??" => 4,
        "|" => 5,
        "^" => 6,
        "&" => 7,
        "==" | "!=" | "===" | "!==" => 8,
        "<" | ">" | "<=" | ">=" | "in" | "instanceof" => 9,
        "<<" | ">>" | ">>>" => 10,
        "+" | "-" => 11,
        "*" | "%" | "/" => 12,
        "**" => 13,
        _ => return None,
    })
}

fn before(a: &Value, b: &Value) -> bool {
    let line = |v: &Value| get(v, "line").and_then(Value::as_f64).unwrap_or(0.0);
    let column = |v: &Value| get(v, "column").and_then(Value::as_f64).unwrap_or(0.0);
    if line(a) < line(b) {
        return true;
    }
    if line(a) > line(b) {
        return false;
    }
    column(a) < column(b)
}

pub fn has_preceding_decorator(node: &Value) -> bool {
    let declaration = match get_str(node, "type") {
        Some("ExportNamedDeclaration") | Some("ExportDefaultDeclaration") => {
            get(node, "declaration")
        }
        _ => None,
    };
    let mut target = declaration.unwrap_or(node);
    if let Some(parameter) = get(target, "parameter") {
        if get(parameter, "decorators").is_some() {
            target = parameter;
        }
    }
    match get(target, "decorators")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
    {
        Some(decorator) => match (
            get(decorator, "loc").and_then(|loc| get(loc, "start")),
            get(node, "loc").and_then(|loc| get(loc, "start")),
        ) {
            (Some(start), Some(node_start)) => before(start, node_start),
            _ => false,
        },
        None => false,
    }
}

// ---- shared helpers -------------------------------------------------------------------------

fn track_binding(_node: Option<&Value>) {}
fn track_bindings(_nodes: &[Value]) {}

fn write_import_attributes(context: &mut Context<'_>, node: &Value) {
    let attributes = get(node, "attributes").or_else(|| get(node, "assertions"));
    let Some(Value::Array(attributes)) = attributes else {
        return;
    };
    if attributes.is_empty() {
        return;
    }
    context.write(
        if get(node, "attributes").is_some() {
            " with { "
        } else {
            " assert { "
        },
        None,
    );
    for (index, attribute) in attributes.iter().enumerate() {
        context.visit(get(attribute, "key").unwrap_or(&Value::Null));
        context.write(": ", None);
        context.visit(get(attribute, "value").unwrap_or(&Value::Null));
        if index < attributes.len() - 1 {
            context.write(", ", None);
        }
    }
    context.write(" }", None);
}

fn has_object_or_array_value(node: Option<&Value>) -> bool {
    let Some(node) = node else { return false };
    if kind(node) != "Property" {
        return false;
    }
    let value = match get(node, "value") {
        Some(value) if kind(value) == "AssignmentPattern" => {
            get(value, "left").unwrap_or(&Value::Null)
        }
        Some(value) => value,
        None => return false,
    };
    matches!(kind(value), "ObjectExpression" | "ArrayExpression")
}

/// `sequence(context, nodes, until, pad, separator, trailing_newline)` without `loc`/comments.
pub fn sequence(
    context: &mut Context<'_>,
    nodes: &[Value],
    _until: Option<&Value>,
    pad: bool,
    separator: &str,
    trailing_newline: bool,
) {
    let mut multiline = false;
    let mut length: i64 = -1;
    let mut multiline_nodes: Vec<bool> = Vec::new();

    let mut children: Vec<Context<'_>> = Vec::new();
    for (index, child) in nodes.iter().enumerate() {
        let mut child_context = context.new_context();
        let present = !child.is_null();
        if present {
            child_context.visit(child);
        }
        multiline_nodes.push(child_context.multiline);
        if index < nodes.len() - 1 || !present {
            child_context.write(separator, None);
        }
        length += child_context.measure() as i64 + 1;
        multiline = multiline || child_context.multiline;
        children.push(child_context);
    }

    multiline = multiline || length > 60;

    if multiline {
        context.indent();
        context.newline();
    } else if pad && length > 0 {
        context.write(" ", None);
    }

    let mut prev: Option<usize> = None;
    for index in 0..nodes.len() {
        if let Some(previous) = prev {
            if multiline_nodes[previous]
                && multiline_nodes[index]
                && (!has_object_or_array_value(nodes.get(previous))
                    || !has_object_or_array_value(nodes.get(index)))
            {
                context.margin();
            }
            if !nodes[index].is_null() {
                if multiline {
                    context.newline();
                } else {
                    context.write(" ", None);
                }
            }
        }
        context.append(children.remove(0));
        prev = Some(index);
    }

    if multiline {
        context.dedent();
        if trailing_newline {
            context.newline();
        }
    } else if pad && length > 0 {
        context.write(" ", None);
    }
}

fn body(context: &mut Context<'_>, node: &Value) {
    let statements = array(node, "body");
    let mut prev_type: Option<String> = None;
    let mut prev_multiline = false;
    for statement in statements {
        if kind(statement) == "EmptyStatement" {
            continue;
        }
        let mut child_context = context.new_context();
        child_context.visit(statement);
        if prev_type.is_some() {
            if child_context.multiline
                || prev_multiline
                || kind(statement) != prev_type.as_deref().unwrap_or("")
            {
                context.margin();
            }
            context.newline();
        }
        prev_multiline = child_context.multiline;
        context.append(child_context);
        prev_type = Some(kind(statement).to_string());
    }
}

fn maybe_wrap(context: &mut Context<'_>, node: &Value, wrap: bool) {
    if wrap {
        context.write("(", None);
        context.visit(node);
        context.write(")", None);
    } else {
        context.visit(node);
    }
}

fn block_decorators(context: &mut Context<'_>, node: &Value) {
    let Some(Value::Array(decorators)) = get(node, "decorators") else {
        return;
    };
    for decorator in decorators {
        context.visit(decorator);
        context.newline();
    }
}

fn inline_decorators(context: &mut Context<'_>, node: &Value) {
    let Some(Value::Array(decorators)) = get(node, "decorators") else {
        return;
    };
    for decorator in decorators {
        context.visit(decorator);
        context.write(" ", None);
    }
}

fn visit_without_decorators(context: &mut Context<'_>, node: &Value) {
    if let Some(Value::Array(decorators)) = get(node, "decorators") {
        if !decorators.is_empty() {
            let mut copy: Map<String, Value> = node.as_object().cloned().unwrap_or_default();
            copy.insert("decorators".into(), Value::Array(Vec::new()));
            copy.insert("loc".into(), Value::Null);
            context.visit(&Value::Object(copy));
            return;
        }
    }
    context.visit(node);
}

fn has_call_expression(mut node: &Value) -> bool {
    loop {
        match kind(node) {
            "CallExpression" => return true,
            "MemberExpression" => match get(node, "object") {
                Some(object) => node = object,
                None => return false,
            },
            _ => return false,
        }
    }
}

fn arrow_concise_body_needs_wrap(node: &Value) -> bool {
    match kind(node) {
        "BlockStatement" => false,
        "ObjectExpression" => true,
        "AssignmentExpression" => {
            get(node, "left").is_some_and(|left| kind(left) == "ObjectPattern")
        }
        "LogicalExpression" => {
            get(node, "left").is_some_and(|left| kind(left) == "ObjectExpression")
        }
        "ConditionalExpression" => {
            get(node, "test").is_some_and(|test| kind(test) == "ObjectExpression")
        }
        "TSAsExpression" | "TSSatisfiesExpression" | "TSNonNullExpression" => {
            match get(node, "expression") {
                Some(expression) => arrow_concise_body_needs_wrap(expression),
                None => false,
            }
        }
        _ => false,
    }
}

fn operand_needs_wrap(node: &Value, parent: &Value, is_right: bool) -> bool {
    if kind(node) == "PrivateIdentifier" {
        return false;
    }
    let operator = get_str(parent, "operator").unwrap_or("");
    if !is_right && matches!(kind(node), "TSAsExpression" | "TSSatisfiesExpression") {
        return operator == "**" || operator == "&" || operator == "|";
    }
    if kind(node) == "LogicalExpression"
        && kind(parent) == "LogicalExpression"
        && ((operator == "??" && get_str(node, "operator") != Some("??"))
            || (operator != "??" && get_str(node, "operator") == Some("??")))
    {
        return true;
    }
    let unary_base_of_pow = !is_right
        && operator == "**"
        && matches!(
            kind(node),
            "UnaryExpression" | "AwaitExpression" | "TSTypeAssertion"
        );
    if unary_base_of_pow {
        return true;
    }
    let node_precedence = precedence(kind(node));
    let parent_precedence = precedence(kind(parent));
    if node_precedence != parent_precedence {
        return node_precedence.unwrap_or(0) < parent_precedence.unwrap_or(0);
    }
    let node_operator = get_str(node, "operator").unwrap_or("");
    if node_operator == "**" && operator == "**" {
        return !is_right;
    }
    let node_operator = operator_precedence(node_operator).unwrap_or(0);
    let parent_operator = operator_precedence(operator).unwrap_or(0);
    if is_right {
        return node_operator <= parent_operator;
    }
    node_operator < parent_operator
}

fn statement_ends_with_unmatched_if(node: &Value) -> bool {
    match kind(node) {
        "IfStatement" => match get(node, "alternate") {
            Some(Value::Null) | None => true,
            Some(alternate) => statement_ends_with_unmatched_if(alternate),
        },
        "ForStatement" | "ForInStatement" | "ForOfStatement" | "LabeledStatement"
        | "WhileStatement" | "WithStatement" => {
            get(node, "body").is_some_and(statement_ends_with_unmatched_if)
        }
        _ => false,
    }
}

fn contains_in_operator(node: &Value) -> bool {
    match kind(node) {
        "BinaryExpression" | "LogicalExpression" => {
            get_str(node, "operator") == Some("in")
                || get(node, "left").is_some_and(|left| {
                    !operand_needs_wrap(left, node, false) && contains_in_operator(left)
                })
                || get(node, "right").is_some_and(|right| {
                    !operand_needs_wrap(right, node, true) && contains_in_operator(right)
                })
        }
        "ConditionalExpression" => {
            (get(node, "test").is_some_and(|test| {
                precedence(kind(test)).unwrap_or(0)
                    > precedence("ConditionalExpression").unwrap_or(0)
                    && contains_in_operator(test)
            })) || get(node, "alternate").is_some_and(contains_in_operator)
        }
        "AssignmentExpression" => get(node, "right").is_some_and(contains_in_operator),
        "ArrowFunctionExpression" => get(node, "body")
            .is_some_and(|body| !arrow_concise_body_needs_wrap(body) && contains_in_operator(body)),
        "YieldExpression" => match get(node, "argument") {
            Some(argument) => contains_in_operator(argument),
            None => false,
        },
        "TSAsExpression" | "TSSatisfiesExpression" => {
            get(node, "expression").is_some_and(|expression| {
                precedence(kind(expression)).unwrap_or(0) >= precedence(kind(node)).unwrap_or(0)
                    && contains_in_operator(expression)
            })
        }
        "TSInstantiationExpression" => get(node, "expression").is_some_and(contains_in_operator),
        _ => false,
    }
}

fn leads_with_curly_or_keyword(mut node: &Value) -> bool {
    loop {
        match kind(node) {
            "ObjectExpression" | "ObjectPattern" | "FunctionExpression" | "ClassExpression" => {
                return true
            }
            "BinaryExpression" | "LogicalExpression" => {
                if get(node, "left").is_some_and(|left| operand_needs_wrap(left, node, false)) {
                    return false;
                }
                match get(node, "left") {
                    Some(left) => node = left,
                    None => return false,
                }
            }
            "AssignmentExpression" => match get(node, "left") {
                Some(left) => node = left,
                None => return false,
            },
            "ConditionalExpression" => {
                if get(node, "test").is_some_and(|test| {
                    precedence(kind(test)).unwrap_or(0)
                        <= precedence("ConditionalExpression").unwrap_or(0)
                }) {
                    return false;
                }
                match get(node, "test") {
                    Some(test) => node = test,
                    None => return false,
                }
            }
            "MemberExpression" => {
                if get(node, "object").is_some_and(|object| {
                    kind(object) == "ChainExpression"
                        || precedence(kind(object)).unwrap_or(0)
                            < precedence("MemberExpression").unwrap_or(0)
                }) {
                    return false;
                }
                match get(node, "object") {
                    Some(object) => node = object,
                    None => return false,
                }
            }
            "CallExpression" => {
                if get(node, "callee").is_some_and(|callee| {
                    kind(callee) == "ChainExpression"
                        || precedence(kind(callee)).unwrap_or(0)
                            < precedence("CallExpression").unwrap_or(0)
                }) {
                    return false;
                }
                match get(node, "callee") {
                    Some(callee) => node = callee,
                    None => return false,
                }
            }
            "TaggedTemplateExpression" => {
                if get(node, "tag").is_some_and(|tag| {
                    kind(tag) == "ChainExpression"
                        || precedence(kind(tag)).unwrap_or(0)
                            < precedence("CallExpression").unwrap_or(0)
                }) {
                    return false;
                }
                match get(node, "tag") {
                    Some(tag) => node = tag,
                    None => return false,
                }
            }
            "UpdateExpression" => {
                if get_bool(node, "prefix") {
                    return false;
                }
                match get(node, "argument") {
                    Some(argument) => node = argument,
                    None => return false,
                }
            }
            "TSAsExpression" | "TSSatisfiesExpression" | "TSNonNullExpression" => {
                match get(node, "expression") {
                    Some(expression) => node = expression,
                    None => return false,
                }
            }
            "SequenceExpression" => return false,
            _ => return false,
        }
    }
}

fn same_module_name(a: &Value, b: &Value) -> bool {
    if kind(a) != kind(b) {
        return false;
    }
    if kind(a) == "Identifier" {
        return get_str(a, "name") == get_str(b, "name");
    }
    kind(a) == "Literal" && get(a, "value") == get(b, "value")
}

fn handle_var_declarator(node: &Value, context: &mut Context<'_>, no_in: bool) {
    let id = match get(node, "id") {
        Some(id) => {
            if get_bool(node, "definite") {
                let mut copy: Map<String, Value> = id.as_object().cloned().unwrap_or_default();
                copy.insert("definite".into(), Value::Bool(true));
                Value::Object(copy)
            } else {
                id.clone()
            }
        }
        None => Value::Null,
    };
    track_binding(Some(&id));
    context.visit(&id);
    if let Some(init) = get(node, "init") {
        if !init.is_null() {
            context.write(" = ", None);
            maybe_wrap(context, init, no_in && contains_in_operator(init));
        }
    }
}

fn write_for_head_declaration(node: &Value, context: &mut Context<'_>, no_in: bool) {
    handle_var_declaration(node, context, no_in);
}

fn handle_var_declaration(node: &Value, context: &mut Context<'_>, no_in: bool) {
    let open = crate::context::new_commands();
    let join = crate::context::new_commands();
    let mut child_context = context.new_context();

    let keyword = if get_bool(node, "declare") {
        format!("declare {}", get_str(node, "kind").unwrap_or(""))
    } else {
        get_str(node, "kind").unwrap_or("").to_string()
    };
    write_node(&mut child_context, &keyword, node);
    child_context.write(" ", None);
    child_context
        .commands
        .borrow_mut()
        .push(crate::context::Command::Nested(open.clone()));

    let declarations = array(node, "declarations");
    let mut first = true;
    for declaration in declarations {
        if !first {
            child_context
                .commands
                .borrow_mut()
                .push(crate::context::Command::Nested(join.clone()));
        }
        first = false;
        handle_var_declarator(declaration, &mut child_context, no_in);
    }

    let length = child_context.measure() as i64 + 2 * (declarations.len() as i64 - 1);
    let multiline = child_context.multiline || (declarations.len() > 1 && length > 50);

    context.append(child_context);
    if multiline {
        context.multiline = true;
        if declarations.len() > 1 {
            open.borrow_mut().push(crate::context::Command::Indent);
        }
        join.borrow_mut()
            .push(crate::context::Command::Text(",".into()));
        join.borrow_mut().push(crate::context::Command::Newline);
        if declarations.len() > 1 {
            context.dedent();
        }
    } else {
        join.borrow_mut()
            .push(crate::context::Command::Text(", ".into()));
    }
}

// ---- statements and expressions -------------------------------------------------------------

fn program(context: &mut Context<'_>, node: &Value) {
    body(context, node);
}

fn expression_statement(context: &mut Context<'_>, node: &Value) {
    let expression = get(node, "expression").unwrap_or(&Value::Null);
    let wrap = leads_with_curly_or_keyword(expression);
    maybe_wrap(context, expression, wrap);
    context.write(";", None);
}

fn identifier(context: &mut Context<'_>, node: &Value) {
    inline_decorators(context, node);
    write_node(context, get_str(node, "name").unwrap_or(""), node);
    if get_bool(node, "optional") {
        context.write("?", None);
    } else if get_bool(node, "definite") {
        context.write("!", None);
    }
    if let Some(annotation) = get(node, "typeAnnotation") {
        if !annotation.is_null() {
            context.visit(annotation);
        }
    }
}

fn private_identifier(context: &mut Context<'_>, node: &Value) {
    context.write("#", None);
    context.write(get_str(node, "name").unwrap_or(""), None);
}

fn literal(context: &mut Context<'_>, node: &Value) {
    let character = match context.options.quotes {
        crate::Quotes::Double => '"',
        crate::Quotes::Single => '\'',
    };
    let raw = get_str(node, "raw").filter(|raw| !raw.is_empty());
    let value = match raw {
        Some(raw) => raw.to_string(),
        None => match get(node, "bigint") {
            Some(Value::String(bigint)) if !bigint.is_empty() => format!("{bigint}n"),
            Some(_) => match get(node, "value") {
                Some(Value::String(text)) => quote(text, character),
                Some(value) => js_string(value),
                None => "undefined".into(),
            },
            None => match get(node, "value") {
                Some(Value::String(text)) => quote(text, character),
                Some(value) => js_string(value),
                None => "undefined".into(),
            },
        },
    };
    context.write(value, Some(node));
}

fn variable_declaration(context: &mut Context<'_>, node: &Value) {
    handle_var_declaration(node, context, false);
    context.write(";", None);
}

fn variable_declarator(context: &mut Context<'_>, node: &Value) {
    handle_var_declarator(node, context, false);
}

fn binary(context: &mut Context<'_>, node: &Value) {
    let left = get(node, "left").unwrap_or(&Value::Null);
    let right = get(node, "right").unwrap_or(&Value::Null);
    maybe_wrap(context, left, operand_needs_wrap(left, node, false));
    context.write(
        format!(" {} ", get_str(node, "operator").unwrap_or("")),
        None,
    );
    maybe_wrap(context, right, operand_needs_wrap(right, node, true));
}

fn unary(context: &mut Context<'_>, node: &Value) {
    let operator = get_str(node, "operator").unwrap_or("");
    write_node(context, operator, node);
    let argument = get(node, "argument").unwrap_or(&Value::Null);
    if operator.encode_utf16().count() > 1 {
        context.write(" ", None);
    } else if operator == "+" || operator == "-" {
        let same_unary =
            kind(argument) == "UnaryExpression" && get_str(argument, "operator") == Some(operator);
        let same_update = kind(argument) == "UpdateExpression"
            && get_bool(argument, "prefix")
            && get_str(argument, "operator").is_some_and(|inner| inner.starts_with(operator));
        if same_unary || same_update {
            context.write(" ", None);
        }
    }
    let wrap = precedence(kind(argument)).unwrap_or(0) < precedence("UnaryExpression").unwrap_or(0);
    maybe_wrap(context, argument, wrap);
}

fn update(context: &mut Context<'_>, node: &Value) {
    let argument = get(node, "argument").unwrap_or(&Value::Null);
    let wrap = kind(argument) == "TSTypeAssertion"
        || precedence(kind(argument)).unwrap_or(0) < precedence("UpdateExpression").unwrap_or(0);
    if get_bool(node, "prefix") {
        context.write(get_str(node, "operator").unwrap_or(""), None);
    }
    maybe_wrap(context, argument, wrap);
    if !get_bool(node, "prefix") {
        context.write(get_str(node, "operator").unwrap_or(""), None);
    }
}

fn sequence_expression(context: &mut Context<'_>, node: &Value) {
    context.write("(", None);
    sequence(context, array(node, "expressions"), None, false, ",", true);
    context.write(")", None);
}

fn parenthesized(context: &mut Context<'_>, node: &Value) {
    // Acorn's `ParenthesizedExpression` only exists when `preserveParens` is on; the app's ASTs
    // carry no `loc`, so the branch is the one the printer takes without locations.
    maybe_wrap(
        context,
        get(node, "expression").unwrap_or(&Value::Null),
        true,
    );
}

fn array_expression(context: &mut Context<'_>, node: &Value) {
    if get(node, "decorators").is_some() {
        inline_decorators(context, node);
    }
    context.write("[", None);
    sequence(context, array(node, "elements"), None, false, ",", true);
    context.write("]", None);
    if let Some(annotation) = get(node, "typeAnnotation").filter(|value| !value.is_null()) {
        context.visit(annotation);
    }
}

fn object_expression(context: &mut Context<'_>, node: &Value) {
    context.write("{", None);
    sequence(context, array(node, "properties"), None, true, ",", true);
    context.write("}", None);
}

fn object_pattern(context: &mut Context<'_>, node: &Value) {
    inline_decorators(context, node);
    context.write("{", None);
    sequence(context, array(node, "properties"), None, true, ",", true);
    context.write("}", None);
    if let Some(annotation) = get(node, "typeAnnotation").filter(|value| !value.is_null()) {
        context.visit(annotation);
    }
}

fn property(context: &mut Context<'_>, node: &Value) {
    let value = match get(node, "value") {
        Some(value) if kind(value) == "AssignmentPattern" => {
            get(value, "left").unwrap_or(&Value::Null)
        }
        other => other.unwrap_or(&Value::Null),
    };
    let shorthand = !get_bool(node, "computed")
        && get_str(node, "kind") == Some("init")
        && kind(get(node, "key").unwrap_or(&Value::Null)) == "Identifier"
        && kind(value) == "Identifier"
        && get_str(get(node, "key").unwrap_or(&Value::Null), "name") == get_str(value, "name");
    if shorthand {
        context.visit(get(node, "value").unwrap_or(&Value::Null));
        return;
    }
    let function = get(node, "value").filter(|value| kind(value) == "FunctionExpression");
    if let Some(function) = function {
        let concise = get_bool(node, "method")
            || get_str(node, "kind") == Some("get")
            || get_str(node, "kind") == Some("set");
        if concise {
            if get_str(node, "kind") != Some("init") {
                context.write(format!("{} ", get_str(node, "kind").unwrap_or("")), None);
            }
            if get_bool(function, "async") {
                context.write("async ", None);
            }
            if get_bool(function, "generator") {
                context.write("*", None);
            }
            if get_bool(node, "computed") {
                context.write("[", None);
            }
            context.visit(get(node, "key").unwrap_or(&Value::Null));
            if get_bool(node, "computed") {
                context.write("]", None);
            }
            if let Some(type_parameters) = get(function, "typeParameters").filter(|v| !v.is_null())
            {
                context.visit(type_parameters);
            }
            track_bindings(array(function, "params"));
            context.write("(", None);
            sequence(context, array(function, "params"), None, false, ",", true);
            context.write(")", None);
            if let Some(return_type) = get(function, "returnType").filter(|v| !v.is_null()) {
                context.visit(return_type);
            }
            context.write(" ", None);
            context.visit(get(function, "body").unwrap_or(&Value::Null));
            return;
        }
    }
    if get_bool(node, "computed") {
        context.write("[", None);
    }
    if get_str(node, "kind") == Some("get") || get_str(node, "kind") == Some("set") {
        context.write(format!("{} ", get_str(node, "kind").unwrap_or("")), None);
    }
    context.visit(get(node, "key").unwrap_or(&Value::Null));
    if get_bool(node, "computed") {
        context.write("]", None);
    }
    context.write(": ", None);
    context.visit(get(node, "value").unwrap_or(&Value::Null));
}

fn member_expression(context: &mut Context<'_>, node: &Value) {
    let object = get(node, "object").unwrap_or(&Value::Null);
    let wrap = kind(object) == "ChainExpression"
        || precedence(kind(object)).unwrap_or(0) < precedence("MemberExpression").unwrap_or(0);
    maybe_wrap(context, object, wrap);
    if get_bool(node, "computed") {
        if get_bool(node, "optional") {
            context.write("?.", None);
        }
        context.write("[", None);
        context.visit(get(node, "property").unwrap_or(&Value::Null));
        context.write("]", None);
    } else {
        context.write(
            if get_bool(node, "optional") {
                "?."
            } else {
                "."
            },
            None,
        );
        context.visit(get(node, "property").unwrap_or(&Value::Null));
    }
}

fn call_expression(context: &mut Context<'_>, node: &Value) {
    if kind(node) == "NewExpression" {
        write_node(context, "new", node);
        context.write(" ", None);
    }
    let callee = get(node, "callee").unwrap_or(&Value::Null);
    let wrap = kind(callee) == "ChainExpression"
        || precedence(kind(callee)).unwrap_or(0) < precedence("CallExpression").unwrap_or(0)
        || (kind(node) == "NewExpression" && has_call_expression(callee));
    maybe_wrap(context, callee, wrap);
    if truthy(get(node, "optional")) {
        context.write("?.", None);
    }
    if let Some(type_arguments) = get(node, "typeArguments").filter(|value| !value.is_null()) {
        context.visit(type_arguments);
    }

    let open = crate::context::new_commands();
    let join = crate::context::new_commands();
    context.write("(", None);
    context
        .commands
        .borrow_mut()
        .push(crate::context::Command::Nested(open.clone()));

    let mut child_context = context.new_context();
    let mut final_context = context.new_context();
    let child_commands = child_context.commands.clone();
    let final_commands = final_context.commands.clone();
    context
        .commands
        .borrow_mut()
        .push(crate::context::Command::Nested(child_commands));
    context
        .commands
        .borrow_mut()
        .push(crate::context::Command::Nested(final_commands));

    let arguments = array(node, "arguments");
    for (index, argument) in arguments.iter().enumerate() {
        let is_last = index == arguments.len() - 1;
        if is_last {
            final_context.visit(argument);
        } else {
            child_context.visit(argument);
            child_context.write(",", None);
        }
        if !is_last {
            let join_commands = crate::context::Command::Nested(join.clone());
            child_context.commands.borrow_mut().push(join_commands);
        }
    }

    context.multiline = context.multiline || child_context.multiline || final_context.multiline;

    if child_context.multiline {
        open.borrow_mut().push(crate::context::Command::Indent);
        open.borrow_mut().push(crate::context::Command::Newline);
        join.borrow_mut().push(crate::context::Command::Newline);
        context.dedent();
        context.newline();
    } else {
        join.borrow_mut()
            .push(crate::context::Command::Text(" ".into()));
    }

    context.write(")", None);
}

fn chain_expression(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "expression").unwrap_or(&Value::Null));
}

fn arrow_function(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "async") {
        context.write("async ", None);
    }
    if let Some(type_parameters) = get(node, "typeParameters") {
        if !type_parameters.is_null() {
            context.visit(type_parameters);
        }
    }
    track_bindings(array(node, "params"));
    context.write("(", None);
    sequence(context, array(node, "params"), None, false, ",", true);
    context.write(")", None);
    if let Some(return_type) = get(node, "returnType") {
        if !return_type.is_null() {
            context.visit(return_type);
        }
    }
    context.write(" => ", None);
    let body = get(node, "body").unwrap_or(&Value::Null);
    maybe_wrap(context, body, arrow_concise_body_needs_wrap(body));
}

fn assignment_expression(context: &mut Context<'_>, node: &Value) {
    let left = get(node, "left").unwrap_or(&Value::Null);
    let wrap = matches!(
        kind(left),
        "TSAsExpression" | "TSSatisfiesExpression" | "TSTypeAssertion"
    );
    maybe_wrap(context, left, wrap);
    context.write(
        format!(" {} ", get_str(node, "operator").unwrap_or("")),
        None,
    );
    context.visit(get(node, "right").unwrap_or(&Value::Null));
}

fn assignment_pattern(context: &mut Context<'_>, node: &Value) {
    inline_decorators(context, node);
    context.visit(get(node, "left").unwrap_or(&Value::Null));
    context.write(" = ", None);
    context.visit(get(node, "right").unwrap_or(&Value::Null));
}

fn await_expression(context: &mut Context<'_>, node: &Value) {
    write_node(context, "await", node);
    if let Some(argument) = get(node, "argument") {
        if !argument.is_null() {
            context.write(" ", None);
            let argument_precedence = precedence(kind(argument));
            if argument_precedence.is_some_and(|p| p < precedence("AwaitExpression").unwrap_or(0)) {
                maybe_wrap(context, argument, true);
            } else {
                context.visit(argument);
            }
        }
    }
}

fn conditional_expression(context: &mut Context<'_>, node: &Value) {
    let test = get(node, "test").unwrap_or(&Value::Null);
    let wrap =
        precedence(kind(test)).unwrap_or(0) <= precedence("ConditionalExpression").unwrap_or(0);
    maybe_wrap(context, test, wrap);

    let mut consequent = context.new_context();
    let mut alternate = context.new_context();
    consequent.visit(get(node, "consequent").unwrap_or(&Value::Null));
    alternate.visit(get(node, "alternate").unwrap_or(&Value::Null));

    if consequent.multiline
        || alternate.multiline
        || consequent.measure() + alternate.measure() > 50
    {
        context.indent();
        context.newline();
        context.write("? ", None);
        context.append(consequent);
        context.newline();
        context.write(": ", None);
        context.append(alternate);
        context.dedent();
    } else {
        context.write(" ? ", None);
        context.append(consequent);
        context.write(" : ", None);
        context.append(alternate);
    }
}

fn block_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "{", node);
    let mut child_context = context.new_context();
    body(&mut child_context, node);
    if !child_context.empty() {
        context.indent();
        context.newline();
        context.append(child_context);
        context.dedent();
        context.newline();
    }
    context.write("}", None);
}

fn return_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "return", node);
    if let Some(argument) = get(node, "argument") {
        if !argument.is_null() {
            context.write(" ", None);
            context.visit(argument);
        }
    }
    context.write(";", None);
}

fn throw_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "throw", node);
    context.write(" ", None);
    context.visit(get(node, "argument").unwrap_or(&Value::Null));
    context.write(";", None);
}

fn break_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "break", node);
    if let Some(label) = get(node, "label") {
        if !label.is_null() {
            context.write(" ", None);
            context.visit(label);
        }
    }
    context.write(";", None);
}

fn continue_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "continue", node);
    if let Some(label) = get(node, "label") {
        if !label.is_null() {
            context.write(" ", None);
            context.visit(label);
        }
    }
    context.write(";", None);
}

fn do_while_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "do", node);
    context.write(" ", None);
    context.visit(get(node, "body").unwrap_or(&Value::Null));
    context.write(" while (", None);
    context.visit(get(node, "test").unwrap_or(&Value::Null));
    context.write(");", None);
}

fn while_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "while", node);
    context.write(" (", None);
    context.visit(get(node, "test").unwrap_or(&Value::Null));
    context.write(") ", None);
    context.visit(get(node, "body").unwrap_or(&Value::Null));
}

fn if_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "if", node);
    context.write(" (", None);
    context.visit(get(node, "test").unwrap_or(&Value::Null));
    context.write(") ", None);
    let consequent = get(node, "consequent").unwrap_or(&Value::Null);
    let alternate = get(node, "alternate").filter(|value| !value.is_null());
    if alternate.is_some() && statement_ends_with_unmatched_if(consequent) {
        context.write("{", None);
        context.indent();
        context.newline();
        context.visit(consequent);
        context.dedent();
        context.newline();
        context.write("}", None);
    } else {
        context.visit(consequent);
    }
    if let Some(alternate) = alternate {
        context.space();
        context.write("else ", None);
        context.visit(alternate);
    }
}

fn labeled_statement(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "label").unwrap_or(&Value::Null));
    context.write(": ", None);
    context.visit(get(node, "body").unwrap_or(&Value::Null));
}

fn for_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "for", node);
    context.write(" (", None);
    if let Some(init) = get(node, "init").filter(|value| !value.is_null()) {
        if kind(init) == "VariableDeclaration" {
            write_for_head_declaration(init, context, true);
        } else {
            maybe_wrap(context, init, contains_in_operator(init));
        }
    }
    context.write("; ", None);
    if let Some(test) = get(node, "test").filter(|value| !value.is_null()) {
        context.visit(test);
    }
    context.write("; ", None);
    if let Some(update) = get(node, "update").filter(|value| !value.is_null()) {
        context.visit(update);
    }
    context.write(") ", None);
    context.visit(get(node, "body").unwrap_or(&Value::Null));
}

fn for_in_of(context: &mut Context<'_>, node: &Value) {
    write_node(context, "for", node);
    context.write(" ", None);
    if kind(node) == "ForOfStatement" && get_bool(node, "await") {
        context.write("await ", None);
    }
    context.write("(", None);
    let left = get(node, "left").unwrap_or(&Value::Null);
    if kind(left) == "VariableDeclaration" {
        write_for_head_declaration(left, context, false);
    } else {
        context.visit(left);
    }
    context.write(
        if kind(node) == "ForInStatement" {
            " in "
        } else {
            " of "
        },
        None,
    );
    context.visit(get(node, "right").unwrap_or(&Value::Null));
    context.write(") ", None);
    context.visit(get(node, "body").unwrap_or(&Value::Null));
}

fn try_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "try", node);
    context.write(" ", None);
    context.visit(get(node, "block").unwrap_or(&Value::Null));
    if let Some(handler) = get(node, "handler").filter(|value| !value.is_null()) {
        context.write(" ", None);
        context.visit(handler);
    }
    if let Some(finalizer) = get(node, "finalizer").filter(|value| !value.is_null()) {
        context.write(" finally ", None);
        context.visit(finalizer);
    }
}

fn catch_clause(context: &mut Context<'_>, node: &Value) {
    write_node(context, "catch", node);
    if let Some(param) = get(node, "param").filter(|value| !value.is_null()) {
        context.write("(", None);
        context.visit(param);
        context.write(")", None);
    }
    context.write(" ", None);
    context.visit(get(node, "body").unwrap_or(&Value::Null));
}

fn switch_statement(context: &mut Context<'_>, node: &Value) {
    write_node(context, "switch", node);
    context.write(" (", None);
    context.visit(get(node, "discriminant").unwrap_or(&Value::Null));
    context.write(") {", None);
    let cases = array(node, "cases");
    if !cases.is_empty() {
        context.indent();
        let mut first = true;
        for case in cases {
            if !first {
                context.margin();
            }
            first = false;
            context.newline();
            context.visit(case);
        }
        context.dedent();
        context.newline();
    }
    context.write("}", None);
}

fn switch_case(context: &mut Context<'_>, node: &Value) {
    if let Some(test) = get(node, "test").filter(|value| !value.is_null()) {
        context.write("case ", None);
        context.visit(test);
        context.write(":", None);
    } else {
        context.write("default:", None);
    }
    if let Some(Value::Array(consequent)) = get(node, "consequent") {
        if !consequent.is_empty() {
            context.indent();
            for statement in consequent {
                context.newline();
                context.visit(statement);
            }
            context.dedent();
        }
    }
}

fn method_definition(context: &mut Context<'_>, node: &Value) {
    block_decorators(context, node);
    if get_bool(node, "abstract") || kind(node) == "TSAbstractMethodDefinition" {
        context.write("abstract ", None);
    }
    if let Some(accessibility) = get_str(node, "accessibility") {
        context.write(format!("{accessibility} "), None);
    }
    if get_bool(node, "override") {
        context.write("override ", None);
    }
    if get_bool(node, "static") {
        context.write("static ", None);
    }
    let value = get(node, "value").unwrap_or(&Value::Null);
    let definition_kind = get_str(node, "kind").unwrap_or("");
    if definition_kind == "get" || definition_kind == "set" {
        context.write(format!("{definition_kind} "), None);
    }
    if get_bool(value, "async") {
        context.write("async ", None);
    }
    if get_bool(value, "generator") {
        context.write("*", None);
    }
    if get_bool(node, "computed") {
        context.write("[", None);
    }
    context.visit(get(node, "key").unwrap_or(&Value::Null));
    if get_bool(node, "computed") {
        context.write("]", None);
    }
    if get_bool(node, "optional") {
        context.write("?", None);
    }
    let type_parameters = get(value, "typeParameters")
        .or_else(|| get(node, "typeParameters"))
        .filter(|value| !value.is_null());
    if let Some(type_parameters) = type_parameters {
        context.visit(type_parameters);
    }
    track_bindings(array(value, "params"));
    context.write("(", None);
    sequence(context, array(value, "params"), None, false, ",", true);
    context.write(")", None);
    if let Some(return_type) = get(value, "returnType").filter(|value| !value.is_null()) {
        context.visit(return_type);
    }
    if let Some(body) = get(value, "body").filter(|value| !value.is_null()) {
        context.write(" ", None);
        context.visit(body);
    } else {
        context.write(";", None);
    }
}

fn property_definition(context: &mut Context<'_>, node: &Value) {
    block_decorators(context, node);
    if get_bool(node, "declare") {
        context.write("declare ", None);
    }
    if let Some(accessibility) = get_str(node, "accessibility") {
        context.write(format!("{accessibility} "), None);
    }
    if get_bool(node, "abstract")
        || kind(node) == "TSAbstractPropertyDefinition"
        || kind(node) == "TSAbstractAccessorProperty"
    {
        context.write("abstract ", None);
    }
    if get_bool(node, "static") {
        context.write("static ", None);
    }
    if get_bool(node, "override") {
        context.write("override ", None);
    }
    if get_bool(node, "readonly") {
        context.write("readonly ", None);
    }
    if get_bool(node, "accessor")
        || kind(node) == "AccessorProperty"
        || kind(node) == "TSAbstractAccessorProperty"
    {
        context.write("accessor ", None);
    }
    if get_bool(node, "computed") {
        context.write("[", None);
        context.visit(get(node, "key").unwrap_or(&Value::Null));
        context.write("]", None);
    } else {
        context.visit(get(node, "key").unwrap_or(&Value::Null));
    }
    if get_bool(node, "optional") {
        context.write("?", None);
    } else if get_bool(node, "definite") {
        context.write("!", None);
    }
    if let Some(annotation) = get(node, "typeAnnotation").filter(|value| !value.is_null()) {
        if kind(node) == "AccessorProperty" || kind(node) == "TSAbstractAccessorProperty" {
            context.visit(annotation);
        } else {
            context.write(": ", None);
            context.visit(get(annotation, "typeAnnotation").unwrap_or(&Value::Null));
        }
    }
    if let Some(value) = get(node, "value").filter(|value| !value.is_null()) {
        context.write(" = ", None);
        context.visit(value);
    }
    context.write(";", None);
}

fn static_block(context: &mut Context<'_>, node: &Value) {
    context.write("static {", None);
    context.indent();
    context.newline();
    body(context, node);
    context.dedent();
    context.newline();
    context.write("}", None);
}

fn class_declaration(context: &mut Context<'_>, node: &Value) {
    block_decorators(context, node);
    if get_bool(node, "declare") {
        context.write("declare ", None);
    }
    if get_bool(node, "abstract") {
        context.write("abstract ", None);
    }
    context.write("class ", None);
    if let Some(id) = get(node, "id").filter(|value| !value.is_null()) {
        context.visit(id);
    }
    if let Some(type_parameters) = get(node, "typeParameters").filter(|value| !value.is_null()) {
        context.visit(type_parameters);
    }
    if get(node, "id").is_some_and(|id| !id.is_null())
        || get(node, "typeParameters").is_some_and(|p| !p.is_null())
    {
        context.write(" ", None);
    }
    if let Some(super_class) = get(node, "superClass").filter(|value| !value.is_null()) {
        context.write("extends ", None);
        let wrap =
            precedence(kind(super_class)).unwrap_or(0) < precedence("NewExpression").unwrap_or(0);
        maybe_wrap(context, super_class, wrap);
        if let Some(type_arguments) = get(node, "superTypeParameters")
            .or_else(|| get(node, "superTypeArguments"))
            .filter(|value| !value.is_null())
        {
            context.visit(type_arguments);
        }
        context.write(" ", None);
    }
    let implements = array(node, "implements");
    if !implements.is_empty() {
        context.write("implements", None);
        sequence(context, implements, None, true, ",", true);
    }
    context.visit(get(node, "body").unwrap_or(&Value::Null));
}

fn function_declaration(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "async") {
        context.write("async ", None);
    }
    context.write(
        if get_bool(node, "generator") {
            "function* "
        } else {
            "function "
        },
        None,
    );
    if let Some(id) = get(node, "id").filter(|value| !value.is_null()) {
        context.visit(id);
    }
    if let Some(type_parameters) = get(node, "typeParameters").filter(|value| !value.is_null()) {
        context.visit(type_parameters);
    }
    track_bindings(array(node, "params"));
    context.write("(", None);
    sequence(context, array(node, "params"), None, false, ",", true);
    context.write(")", None);
    if let Some(return_type) = get(node, "returnType").filter(|value| !value.is_null()) {
        context.visit(return_type);
    }
    context.write(" ", None);
    context.visit(get(node, "body").unwrap_or(&Value::Null));
}

fn template_literal(context: &mut Context<'_>, node: &Value) {
    context.write("`", None);
    let quasis = array(node, "quasis");
    let expressions = array(node, "expressions");
    for (index, expression) in expressions.iter().enumerate() {
        let raw = get(quasis.get(index).unwrap_or(&Value::Null), "value")
            .and_then(|value| get_str(value, "raw"))
            .unwrap_or("");
        context.write(format!("{raw}${{"), None);
        context.visit(expression);
        context.write("}", None);
        if raw.contains('\n') {
            context.multiline = true;
        }
    }
    let last = quasis.last().unwrap_or(&Value::Null);
    let raw = get(last, "value")
        .and_then(|value| get_str(value, "raw"))
        .unwrap_or("");
    context.write(format!("{raw}`"), None);
    if raw.contains('\n') {
        context.multiline = true;
    }
}

fn tagged_template(context: &mut Context<'_>, node: &Value) {
    let tag = get(node, "tag").unwrap_or(&Value::Null);
    let wrap = kind(tag) == "ChainExpression"
        || precedence(kind(tag)).unwrap_or(0) < precedence("CallExpression").unwrap_or(0);
    maybe_wrap(context, tag, wrap);
    if let Some(type_arguments) = get(node, "typeArguments").filter(|value| !value.is_null()) {
        context.visit(type_arguments);
    }
    context.visit(get(node, "quasi").unwrap_or(&Value::Null));
}

fn meta_property(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "meta").unwrap_or(&Value::Null));
    context.write(".", None);
    context.visit(get(node, "property").unwrap_or(&Value::Null));
}

fn decorator(context: &mut Context<'_>, node: &Value) {
    context.write("@", None);
    let expression = get(node, "expression").unwrap_or(&Value::Null);
    let wrap = kind(expression) == "ChainExpression"
        || precedence(kind(expression)).unwrap_or(0) < precedence("CallExpression").unwrap_or(0);
    maybe_wrap(context, expression, wrap);
}

fn import_declaration(context: &mut Context<'_>, node: &Value) {
    write_node(context, "import", node);
    context.write(" ", None);
    let specifiers = array(node, "specifiers");
    if specifiers.is_empty() {
        if get_str(node, "importKind") == Some("type") {
            context.write("type {} from ", None);
        }
        context.visit(get(node, "source").unwrap_or(&Value::Null));
        write_import_attributes(context, node);
        context.write(";", None);
        return;
    }
    let mut namespace_specifier: Option<&Value> = None;
    let mut default_specifier: Option<&Value> = None;
    let mut named_specifiers: Vec<&Value> = Vec::new();
    for specifier in specifiers {
        match kind(specifier) {
            "ImportNamespaceSpecifier" => namespace_specifier = Some(specifier),
            "ImportDefaultSpecifier" => default_specifier = Some(specifier),
            _ => named_specifiers.push(specifier),
        }
    }
    if get_str(node, "importKind") == Some("type") {
        context.write("type ", None);
    }
    if let Some(default) = default_specifier {
        let local = get(default, "local").unwrap_or(&Value::Null);
        write_node(context, get_str(local, "name").unwrap_or(""), default);
        if namespace_specifier.is_some() || !named_specifiers.is_empty() {
            context.write(", ", None);
        }
    }
    if let Some(namespace) = namespace_specifier {
        let local = get(namespace, "local").unwrap_or(&Value::Null);
        let text = format!("* as {}", get_str(local, "name").unwrap_or(""));
        write_node(context, &text, namespace);
    }
    if !named_specifiers.is_empty() {
        context.write("{", None);
        let named: Vec<Value> = named_specifiers
            .iter()
            .map(|value| (*value).clone())
            .collect();
        sequence(context, &named, None, true, ",", true);
        context.write("}", None);
    }
    context.write(" from ", None);
    context.visit(get(node, "source").unwrap_or(&Value::Null));
    write_import_attributes(context, node);
    context.write(";", None);
}

fn import_specifier(context: &mut Context<'_>, node: &Value) {
    if get_str(node, "importKind") == Some("type") {
        context.write("type ", None);
    }
    let imported = get(node, "imported").unwrap_or(&Value::Null);
    let local = get(node, "local").unwrap_or(&Value::Null);
    if !same_module_name(imported, local) {
        context.visit(imported);
        context.write(" as ", None);
        context.visit(local);
    } else {
        context.visit(local);
    }
}

fn import_expression(context: &mut Context<'_>, node: &Value) {
    context.write("import(", None);
    context.visit(get(node, "source").unwrap_or(&Value::Null));
    context.write(")", None);
}

fn export_all(context: &mut Context<'_>, node: &Value) {
    write_node(context, "export", node);
    context.write(
        if get_str(node, "exportKind") == Some("type") {
            " type * "
        } else {
            " * "
        },
        None,
    );
    if let Some(exported) = get(node, "exported").filter(|value| !value.is_null()) {
        context.write("as ", None);
        context.visit(exported);
    }
    context.write(" from ", None);
    context.visit(get(node, "source").unwrap_or(&Value::Null));
    write_import_attributes(context, node);
    context.write(";", None);
}

fn export_default(context: &mut Context<'_>, node: &Value) {
    let declaration = get(node, "declaration").unwrap_or(&Value::Null);
    if get(declaration, "decorators").is_some() {
        block_decorators(context, declaration);
    }
    write_node(context, "export", node);
    context.write(" default ", None);
    visit_without_decorators(context, declaration);
    if kind(declaration) != "FunctionDeclaration" {
        context.write(";", None);
    }
}

fn export_named(context: &mut Context<'_>, node: &Value) {
    if let Some(declaration) = get(node, "declaration").filter(|value| !value.is_null()) {
        if get(declaration, "decorators").is_some() {
            block_decorators(context, declaration);
        }
        write_node(context, "export", node);
        context.write(" ", None);
        visit_without_decorators(context, declaration);
        return;
    }
    write_node(context, "export", node);
    context.write(" ", None);
    if get_str(node, "exportKind") == Some("type") {
        context.write("type ", None);
    }
    context.write("{", None);
    sequence(context, array(node, "specifiers"), None, true, ",", true);
    context.write("}", None);
    if let Some(source) = get(node, "source").filter(|value| !value.is_null()) {
        context.write(" from ", None);
        context.visit(source);
        write_import_attributes(context, node);
    }
    context.write(";", None);
}

fn export_specifier(context: &mut Context<'_>, node: &Value) {
    if get_str(node, "exportKind") == Some("type") {
        context.write("type ", None);
    }
    let local = get(node, "local").unwrap_or(&Value::Null);
    context.visit(local);
    if !same_module_name(local, get(node, "exported").unwrap_or(&Value::Null)) {
        context.write(" as ", None);
        context.visit(get(node, "exported").unwrap_or(&Value::Null));
    }
}

fn rest_spread(context: &mut Context<'_>, node: &Value) {
    context.write("...", None);
    context.visit(get(node, "argument").unwrap_or(&Value::Null));
    if let Some(annotation) = get(node, "typeAnnotation").filter(|value| !value.is_null()) {
        context.visit(annotation);
    }
}

fn yield_expression(context: &mut Context<'_>, node: &Value) {
    write_node(context, "yield", node);
    if get_bool(node, "delegate") {
        context.write("*", None);
    }
    if let Some(argument) = get(node, "argument").filter(|value| !value.is_null()) {
        context.write(" ", None);
        context.visit(argument);
    }
}

fn ts_declare_function(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "declare") {
        context.write("declare ", None);
    }
    if get_bool(node, "async") {
        context.write("async ", None);
    }
    context.write("function", None);
    if get_bool(node, "generator") {
        context.write("*", None);
    }
    if let Some(id) = get(node, "id").filter(|value| !value.is_null()) {
        context.write(" ", None);
        track_binding(Some(id));
        context.visit(id);
    }
    if let Some(type_parameters) = get(node, "typeParameters").filter(|value| !value.is_null()) {
        context.visit(type_parameters);
    }
    track_bindings(array(node, "params"));
    context.write("(", None);
    sequence(context, array(node, "params"), None, false, ",", true);
    context.write(")", None);
    if let Some(return_type) = get(node, "returnType").filter(|value| !value.is_null()) {
        context.visit(return_type);
    }
    context.write(";", None);
}

fn ts_array_type(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "elementType").unwrap_or(&Value::Null));
    context.write("[]", None);
}

fn ts_type_annotation(context: &mut Context<'_>, node: &Value) {
    context.write(": ", None);
    context.visit(get(node, "typeAnnotation").unwrap_or(&Value::Null));
}

fn ts_type_literal(context: &mut Context<'_>, node: &Value) {
    context.write("{ ", None);
    sequence(context, array(node, "members"), None, false, ";", true);
    context.write(" }", None);
}

fn ts_property_signature(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "readonly") {
        context.write("readonly ", None);
    }
    if get_bool(node, "computed") {
        context.write("[", None);
    }
    context.visit(get(node, "key").unwrap_or(&Value::Null));
    if get_bool(node, "computed") {
        context.write("]", None);
    }
    if get_bool(node, "optional") {
        context.write("?", None);
    }
    if let Some(annotation) = get(node, "typeAnnotation").filter(|value| !value.is_null()) {
        context.visit(annotation);
    }
}

fn ts_type_reference(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "typeName").unwrap_or(&Value::Null));
    if let Some(type_arguments) = get(node, "typeArguments").filter(|value| !value.is_null()) {
        context.visit(type_arguments);
    }
}

fn ts_type_operator(context: &mut Context<'_>, node: &Value) {
    context.write(
        format!("{} ", get_str(node, "operator").unwrap_or("")),
        None,
    );
    if let Some(annotation) = get(node, "typeAnnotation").filter(|value| !value.is_null()) {
        context.visit(annotation);
    }
}

fn ts_template_literal_type(context: &mut Context<'_>, node: &Value) {
    context.write("`", None);
    let quasis = array(node, "quasis");
    let types = array(node, "types");
    for (index, value) in types.iter().enumerate() {
        let raw = get(quasis.get(index).unwrap_or(&Value::Null), "value")
            .and_then(|value| get_str(value, "raw"))
            .unwrap_or("");
        context.write(format!("{raw}${{"), None);
        context.visit(value);
        context.write("}", None);
        if raw.contains('\n') {
            context.multiline = true;
        }
    }
    let raw = quasis
        .last()
        .and_then(|quasi| get(quasi, "value"))
        .and_then(|value| get_str(value, "raw"))
        .unwrap_or("");
    context.write(format!("{raw}`"), None);
    if raw.contains('\n') {
        context.multiline = true;
    }
}

fn ts_jsdoc_nullable(context: &mut Context<'_>, node: &Value) {
    if !get_bool(node, "postfix") {
        context.write("?", None);
    }
    context.visit(get(node, "typeAnnotation").unwrap_or(&Value::Null));
    if get_bool(node, "postfix") {
        context.write("?", None);
    }
}

fn ts_parameter_property(context: &mut Context<'_>, node: &Value) {
    let parameter = get(node, "parameter").unwrap_or(&Value::Null);
    let parameter_decorators = get(parameter, "decorators");
    if let Some(Value::Array(decorators)) = parameter_decorators {
        if !decorators.is_empty() {
            let mut copy: Map<String, Value> = node.as_object().cloned().unwrap_or_default();
            copy.insert("decorators".into(), Value::Array(decorators.clone()));
            inline_decorators(context, &Value::Object(copy));
        } else {
            inline_decorators(context, node);
        }
    } else {
        inline_decorators(context, node);
    }
    if let Some(accessibility) = get_str(node, "accessibility") {
        context.write(format!("{accessibility} "), None);
    }
    if get_bool(node, "override") {
        context.write("override ", None);
    }
    if get_bool(node, "readonly") {
        context.write("readonly ", None);
    }
    let has_parameter_decorators =
        matches!(parameter_decorators, Some(Value::Array(items)) if !items.is_empty());
    if has_parameter_decorators {
        let mut copy: Map<String, Value> = parameter.as_object().cloned().unwrap_or_default();
        copy.insert("decorators".into(), Value::Array(Vec::new()));
        context.visit(&Value::Object(copy));
    } else {
        context.visit(parameter);
    }
}

fn ts_export_assignment(context: &mut Context<'_>, node: &Value) {
    context.write("export = ", None);
    context.visit(get(node, "expression").unwrap_or(&Value::Null));
    context.write(";", None);
}

fn ts_namespace_export(context: &mut Context<'_>, node: &Value) {
    write_node(context, "export", node);
    context.write(" as namespace ", None);
    context.visit(get(node, "id").unwrap_or(&Value::Null));
    context.write(";", None);
}

fn ts_expression_with_type_arguments(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "expression").unwrap_or(&Value::Null));
    if let Some(arguments) = get(node, "typeArguments")
        .or_else(|| get(node, "typeParameters"))
        .filter(|value| !value.is_null())
    {
        context.visit(arguments);
    }
}

fn ts_type_assertion(context: &mut Context<'_>, node: &Value) {
    context.write("<", None);
    context.visit(get(node, "typeAnnotation").unwrap_or(&Value::Null));
    context.write(">", None);
    let expression = get(node, "expression").unwrap_or(&Value::Null);
    let wrap =
        precedence(kind(expression)).unwrap_or(0) < precedence("TSTypeAssertion").unwrap_or(0);
    maybe_wrap(context, expression, wrap);
}

fn ts_type_parameter_instantiation(context: &mut Context<'_>, node: &Value) {
    context.write("<", None);
    let params = array(node, "params");
    for (index, param) in params.iter().enumerate() {
        context.visit(param);
        if index != params.len() - 1 {
            context.write(", ", None);
        }
    }
    context.write(">", None);
}

fn ts_type_parameter_declaration(context: &mut Context<'_>, node: &Value) {
    context.write("<", None);
    let params = array(node, "params");
    for (index, param) in params.iter().enumerate() {
        context.visit(param);
        if index != params.len() - 1 {
            context.write(", ", None);
        }
    }
    context.write(">", None);
}

fn ts_type_parameter(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "const") {
        context.write("const ", None);
    }
    if get_bool(node, "in") {
        context.write("in ", None);
    }
    if get_bool(node, "out") {
        context.write("out ", None);
    }
    match get(node, "name") {
        Some(name) if get(name, "type").is_some() => context.visit(name),
        Some(name) => write_node(context, &js_string(name), node),
        None => {}
    }
    if let Some(constraint) = get(node, "constraint").filter(|value| !value.is_null()) {
        context.write(" extends ", None);
        context.visit(constraint);
    }
    if let Some(default) = get(node, "default").filter(|value| !value.is_null()) {
        context.write(" = ", None);
        context.visit(default);
    }
}

fn ts_type_predicate(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "asserts") {
        context.write("asserts ", None);
    }
    if let Some(parameter) = get(node, "parameterName").filter(|value| !value.is_null()) {
        context.visit(parameter);
    }
    if let Some(annotation) = get(node, "typeAnnotation").filter(|value| !value.is_null()) {
        context.write(" is ", None);
        context.visit(get(annotation, "typeAnnotation").unwrap_or(&Value::Null));
    }
}

fn ts_type_query(context: &mut Context<'_>, node: &Value) {
    context.write("typeof ", None);
    context.visit(get(node, "exprName").unwrap_or(&Value::Null));
    if let Some(arguments) = get(node, "typeArguments").filter(|value| !value.is_null()) {
        context.visit(arguments);
    }
}

fn ts_class_implements(context: &mut Context<'_>, node: &Value) {
    if let Some(expression) = get(node, "expression").filter(|value| !value.is_null()) {
        context.visit(expression);
    }
    if let Some(arguments) = get(node, "typeArguments").filter(|value| !value.is_null()) {
        context.visit(arguments);
    }
}

fn ts_enum_member(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "id").unwrap_or(&Value::Null));
    if let Some(initializer) = get(node, "initializer").filter(|value| !value.is_null()) {
        context.write(" = ", None);
        context.visit(initializer);
    }
}

fn ts_function_type(context: &mut Context<'_>, node: &Value) {
    if kind(node) == "TSConstructorType" {
        if get_bool(node, "abstract") {
            context.write("abstract ", None);
        }
        context.write("new ", None);
    }
    if let Some(type_parameters) = get(node, "typeParameters").filter(|value| !value.is_null()) {
        context.visit(type_parameters);
    }
    let parameters = get(node, "parameters").or_else(|| get(node, "params"));
    let params: Vec<Value> = match parameters {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    track_bindings(&params);
    context.write("(", None);
    sequence(context, &params, None, false, ",", true);
    context.write(")", None);
    context.write(" => ", None);
    let annotation = match get(node, "typeAnnotation") {
        Some(Value::Object(object)) => object.get("typeAnnotation").cloned(),
        _ => None,
    }
    .or_else(|| {
        get(node, "returnType")
            .and_then(|return_type| get(return_type, "typeAnnotation"))
            .cloned()
    });
    if let Some(annotation) = annotation {
        context.visit(&annotation);
    }
}

fn ts_index_signature(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "readonly") {
        context.write("readonly ", None);
    }
    context.write("[", None);
    track_bindings(array(node, "parameters"));
    sequence(context, array(node, "parameters"), None, false, ",", true);
    context.write("]", None);
    context.visit(get(node, "typeAnnotation").unwrap_or(&Value::Null));
}

fn ts_mapped_type(context: &mut Context<'_>, node: &Value) {
    context.write("{", None);
    if let Some(readonly) = get(node, "readonly") {
        let text = match readonly {
            Value::String(s) if s == "-" => "-readonly ",
            Value::String(s) if s == "+" => "+readonly ",
            Value::Bool(false) => "",
            _ => "readonly ",
        };
        context.write(text, None);
    }
    context.write("[", None);
    let legacy = get(node, "typeParameter");
    let key = get(node, "key").or_else(|| legacy.and_then(|p| get(p, "name")));
    let constraint = get(node, "constraint").or_else(|| legacy.and_then(|p| get(p, "constraint")));
    match key {
        Some(key) if key.is_object() => context.visit(key),
        Some(key) => write_node(context, &js_string(key), node),
        None => {}
    }
    if let Some(constraint) = constraint.filter(|value| !value.is_null()) {
        context.write(" in ", None);
        context.visit(constraint);
    }
    if let Some(name_type) = get(node, "nameType").filter(|value| !value.is_null()) {
        context.write(" as ", None);
        context.visit(name_type);
    }
    context.write("]", None);
    if let Some(optional) = get(node, "optional") {
        let text = match optional {
            Value::String(s) if s == "-" => "-?",
            Value::String(s) if s == "+" => "+?",
            Value::Bool(false) => "",
            _ => "?",
        };
        context.write(text, None);
    }
    if let Some(annotation) = get(node, "typeAnnotation").filter(|value| !value.is_null()) {
        context.write(": ", None);
        context.visit(annotation);
    }
    context.write("}", None);
}

fn ts_method_signature(context: &mut Context<'_>, node: &Value) {
    if get_str(node, "kind") == Some("get") || get_str(node, "kind") == Some("set") {
        context.write(format!("{} ", get_str(node, "kind").unwrap_or("")), None);
    }
    if get_bool(node, "computed") {
        context.write("[", None);
    }
    context.visit(get(node, "key").unwrap_or(&Value::Null));
    if get_bool(node, "computed") {
        context.write("]", None);
    }
    if get_bool(node, "optional") {
        context.write("?", None);
    }
    if let Some(type_parameters) = get(node, "typeParameters").filter(|value| !value.is_null()) {
        context.visit(type_parameters);
    }
    let params: Vec<Value> = match get(node, "parameters").or_else(|| get(node, "params")) {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    track_bindings(&params);
    context.write("(", None);
    sequence(context, &params, None, false, ",", true);
    context.write(")", None);
    if let Some(annotation) = get(node, "typeAnnotation")
        .or_else(|| get(node, "returnType"))
        .filter(|value| !value.is_null())
    {
        context.visit(annotation);
    }
}

fn ts_tuple_type(context: &mut Context<'_>, node: &Value) {
    context.write("[", None);
    sequence(context, array(node, "elementTypes"), None, false, ",", true);
    context.write("]", None);
}

fn ts_named_tuple_member(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "label").unwrap_or(&Value::Null));
    if get_bool(node, "optional") {
        context.write("?", None);
    }
    context.write(": ", None);
    context.visit(get(node, "elementType").unwrap_or(&Value::Null));
}

fn ts_union_type(context: &mut Context<'_>, node: &Value) {
    sequence(context, array(node, "types"), None, false, " |", false);
}

fn ts_intersection_type(context: &mut Context<'_>, node: &Value) {
    sequence(context, array(node, "types"), None, false, " &", false);
}

fn ts_infer_type(context: &mut Context<'_>, node: &Value) {
    context.write("infer ", None);
    context.visit(get(node, "typeParameter").unwrap_or(&Value::Null));
}

fn ts_literal_type(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "literal").unwrap_or(&Value::Null));
}

fn ts_call_signature(context: &mut Context<'_>, node: &Value) {
    if kind(node) == "TSConstructSignatureDeclaration" {
        context.write("new", None);
    }
    if let Some(type_parameters) = get(node, "typeParameters").filter(|value| !value.is_null()) {
        context.visit(type_parameters);
    }
    let params: Vec<Value> = match get(node, "parameters").or_else(|| get(node, "params")) {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    track_bindings(&params);
    context.write("(", None);
    sequence(context, &params, None, false, ",", true);
    context.write(")", None);
    if let Some(annotation) = get(node, "typeAnnotation")
        .or_else(|| get(node, "returnType"))
        .filter(|value| !value.is_null())
    {
        context.visit(annotation);
    }
}

fn ts_conditional_type(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "checkType").unwrap_or(&Value::Null));
    context.write(" extends ", None);
    context.visit(get(node, "extendsType").unwrap_or(&Value::Null));
    context.write(" ? ", None);
    context.visit(get(node, "trueType").unwrap_or(&Value::Null));
    context.write(" : ", None);
    context.visit(get(node, "falseType").unwrap_or(&Value::Null));
}

fn ts_external_module_reference(context: &mut Context<'_>, node: &Value) {
    context.write("require(", None);
    context.visit(get(node, "expression").unwrap_or(&Value::Null));
    context.write(");", None);
}

fn ts_indexed_access_type(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "objectType").unwrap_or(&Value::Null));
    context.write("[", None);
    context.visit(get(node, "indexType").unwrap_or(&Value::Null));
    context.write("]", None);
}

fn ts_import_equals(context: &mut Context<'_>, node: &Value) {
    write_node(context, "import", node);
    context.write(" ", None);
    if get_str(node, "importKind") == Some("type") {
        context.write("type ", None);
    }
    context.visit(get(node, "id").unwrap_or(&Value::Null));
    context.write(" = ", None);
    context.visit(get(node, "moduleReference").unwrap_or(&Value::Null));
}

fn ts_import_type(context: &mut Context<'_>, node: &Value) {
    write_node(context, "import", node);
    context.write("(", None);
    context.visit(get(node, "argument").unwrap_or(&Value::Null));
    context.write(")", None);
    if let Some(qualifier) = get(node, "qualifier").filter(|value| !value.is_null()) {
        context.write(".", None);
        context.visit(qualifier);
    }
    if let Some(arguments) = get(node, "typeArguments").filter(|value| !value.is_null()) {
        context.visit(arguments);
    }
}

fn ts_optional_type(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "typeAnnotation").unwrap_or(&Value::Null));
    context.write("?", None);
}

fn ts_rest_type(context: &mut Context<'_>, node: &Value) {
    context.write("...", None);
    context.visit(get(node, "typeAnnotation").unwrap_or(&Value::Null));
}

fn ts_as_expression(context: &mut Context<'_>, node: &Value) {
    if let Some(expression) = get(node, "expression").filter(|value| !value.is_null()) {
        let wrap =
            precedence(kind(expression)).unwrap_or(0) < precedence("TSAsExpression").unwrap_or(0);
        maybe_wrap(context, expression, wrap);
    }
    context.write(" as ", None);
    context.visit(get(node, "typeAnnotation").unwrap_or(&Value::Null));
}

fn ts_enum_declaration(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "declare") {
        context.write("declare ", None);
    }
    if get_bool(node, "const") {
        context.write("const ", None);
    }
    context.write("enum ", None);
    context.visit(get(node, "id").unwrap_or(&Value::Null));
    context.write(" {", None);
    context.indent();
    context.newline();
    let members: Vec<Value> = match get(node, "members") {
        Some(Value::Array(items)) => items.clone(),
        _ => match get(node, "body").and_then(|body| get(body, "members")) {
            Some(Value::Array(items)) => items.clone(),
            _ => Vec::new(),
        },
    };
    sequence(context, &members, None, false, ",", true);
    context.dedent();
    context.newline();
    context.write("}", None);
}

fn ts_module_block(context: &mut Context<'_>, node: &Value) {
    context.write(" {", None);
    context.indent();
    context.newline();
    body(context, node);
    context.dedent();
    context.newline();
    context.write("}", None);
}

fn ts_module_declaration(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "declare") {
        context.write("declare ", None);
    }
    if get_bool(node, "global") {
        write_node(context, "global", get(node, "id").unwrap_or(node));
    } else {
        let id = get(node, "id").unwrap_or(&Value::Null);
        let declaration_kind = match get_str(node, "kind") {
            Some(kind) => kind.to_string(),
            None => {
                if kind(id) == "Literal" {
                    "module".to_string()
                } else {
                    "namespace".to_string()
                }
            }
        };
        context.write(format!("{declaration_kind} "), None);
        context.visit(id);
    }
    let mut current = get(node, "body").cloned();
    while let Some(body) = current.clone() {
        if kind(&body) == "TSModuleDeclaration" {
            context.write(".", None);
            context.visit(get(&body, "id").unwrap_or(&Value::Null));
            current = get(&body, "body").cloned();
        } else {
            break;
        }
    }
    match current {
        None => {}
        Some(body) if body.is_null() => {}
        Some(body) => context.visit(&body),
    }
}

fn ts_non_null_expression(context: &mut Context<'_>, node: &Value) {
    let expression = get(node, "expression").unwrap_or(&Value::Null);
    let wrap = kind(expression) == "ChainExpression"
        || precedence(kind(expression)).unwrap_or(0)
            < precedence("TSNonNullExpression").unwrap_or(0);
    maybe_wrap(context, expression, wrap);
    context.write("!", None);
}

fn ts_interface_body(context: &mut Context<'_>, node: &Value) {
    sequence(context, array(node, "body"), None, true, ";", true);
}

fn ts_interface_declaration(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "declare") {
        context.write("declare ", None);
    }
    context.write("interface ", None);
    context.visit(get(node, "id").unwrap_or(&Value::Null));
    if let Some(type_parameters) = get(node, "typeParameters").filter(|value| !value.is_null()) {
        context.visit(type_parameters);
    }
    let extends = array(node, "extends");
    if !extends.is_empty() {
        context.write(" extends ", None);
        sequence(context, extends, None, false, ",", true);
    }
    context.write(" {", None);
    context.visit(get(node, "body").unwrap_or(&Value::Null));
    context.write("}", None);
}

fn ts_instantiation_expression(context: &mut Context<'_>, node: &Value) {
    let expression = get(node, "expression").unwrap_or(&Value::Null);
    let wrap = kind(expression) == "ChainExpression"
        || kind(expression) == "TSTypeAssertion"
        || precedence(kind(expression)).unwrap_or(0)
            < precedence("TSInstantiationExpression").unwrap_or(0);
    maybe_wrap(context, expression, wrap);
    context.visit(get(node, "typeArguments").unwrap_or(&Value::Null));
}

fn ts_interface_heritage(context: &mut Context<'_>, node: &Value) {
    if let Some(expression) = get(node, "expression").filter(|value| !value.is_null()) {
        context.visit(expression);
    }
    if let Some(arguments) = get(node, "typeArguments").filter(|value| !value.is_null()) {
        context.visit(arguments);
    }
}

fn ts_parenthesized_type(context: &mut Context<'_>, node: &Value) {
    maybe_wrap(
        context,
        get(node, "typeAnnotation").unwrap_or(&Value::Null),
        true,
    );
}

fn ts_satisfies_expression(context: &mut Context<'_>, node: &Value) {
    if let Some(expression) = get(node, "expression").filter(|value| !value.is_null()) {
        let wrap = precedence(kind(expression)).unwrap_or(0)
            < precedence("TSSatisfiesExpression").unwrap_or(0);
        maybe_wrap(context, expression, wrap);
    }
    context.write(" satisfies ", None);
    context.visit(get(node, "typeAnnotation").unwrap_or(&Value::Null));
}

fn ts_type_alias_declaration(context: &mut Context<'_>, node: &Value) {
    if get_bool(node, "declare") {
        context.write("declare ", None);
    }
    context.write("type ", None);
    context.visit(get(node, "id").unwrap_or(&Value::Null));
    if let Some(type_parameters) = get(node, "typeParameters").filter(|value| !value.is_null()) {
        context.visit(type_parameters);
    }
    context.write(" = ", None);
    context.visit(get(node, "typeAnnotation").unwrap_or(&Value::Null));
    context.write(";", None);
}

fn ts_qualified_name(context: &mut Context<'_>, node: &Value) {
    context.visit(get(node, "left").unwrap_or(&Value::Null));
    context.write(".", None);
    context.visit(get(node, "right").unwrap_or(&Value::Null));
}

const SAFE_INTEGER_LIMIT: f64 = 9_007_199_254_740_992.0;

/// JS `String.prototype.toString`: the shortest digits that read back as the same number.
pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.fract() == 0.0 && x.abs() < SAFE_INTEGER_LIMIT {
        return (x as i64).to_string();
    }
    let json = serde_json::to_string(&x).unwrap_or_default();
    let (sign, json) = match json.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", json.as_str()),
    };
    let (mantissa, exponent) = match json.find(['e', 'E']) {
        Some(i) => (&json[..i], json[i + 1..].parse::<i64>().unwrap_or(0)),
        None => (json, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all = format!("{int}{frac}");
    let lead = all.len() - all.trim_start_matches('0').len();
    let digits = all[lead..].trim_end_matches('0');
    let (k, n) = (
        count(digits.len()),
        count(int.len()) - count(lead) + exponent,
    );
    let mut out = String::with_capacity(digits.len() + 8);
    out.push_str(sign);
    if k <= n && n <= 21 {
        out.push_str(digits);
        out.extend(std::iter::repeat_n('0', index(n - k)));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..index(n)]);
        out.push('.');
        out.push_str(&digits[index(n)..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', index(-n)));
        out.push_str(digits);
    } else {
        let e = n - 1;
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if e < 0 { '-' } else { '+' });
        out.push_str(&e.abs().to_string());
    }
    out
}

fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn index(n: i64) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// JavaScript's `String(value)` for a literal's value.
pub fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_null() {
                    String::new()
                } else {
                    js_string(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}
