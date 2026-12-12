//! `packages/dom-css/src/import/jsx/source/`: the static JSX/TSX reader. sucrase and acorn parse
//! the source in the QuickJS sandbox (ADR-019; third-party tools only), and the AST traversal,
//! evaluation and `CodeReport` here are Rust. Nothing in the source runs.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use indexmap::IndexMap;
use js_json::number_to_string;
use js_sandbox::{Limits, Sandbox};
use serde_json::{Map, Value, json};

/// The most layers one paste may draw.
pub const MAX_CODE_ELEMENTS: usize = 2_000;
const MAX_EXPANDED_ITEMS: usize = 100;
const MAX_COMPONENT_DEPTH: usize = 16;

/// Attributes a layer has a place for.
const KEPT_ATTRIBUTES: [&str; 15] = [
    "id",
    "href",
    "src",
    "alt",
    "srcset",
    "title",
    "type",
    "value",
    "placeholder",
    "name",
    "role",
    "for",
    "lang",
    "rows",
    "cols",
];

/// Class-merging helpers whose literal arguments read as one class list.
const CLASS_HELPERS: [&str; 5] = ["cn", "clsx", "classnames", "twMerge", "cx"];

/// Variants whose utility draws nothing in a layer.
const LAYERLESS_VARIANTS: [&str; 6] = [
    "before",
    "after",
    "placeholder",
    "file",
    "marker",
    "selection",
];

// ---------------------------------------------------------------- AST access

fn ty(node: &Value) -> &str {
    node.get("type").and_then(Value::as_str).unwrap_or("")
}

fn field<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    node.get(key).filter(|value| !value.is_null())
}

fn list<'a>(node: &'a Value, key: &str) -> &'a [Value] {
    node.get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn text_field<'a>(node: &'a Value, key: &str) -> Option<&'a str> {
    node.get(key).and_then(Value::as_str)
}

fn bool_field(node: &Value, key: &str) -> bool {
    node.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn is_node(value: &Value) -> bool {
    value.is_object() && value.get("type").is_some() && value.get("start").is_some()
}

fn is_element_call(node: &Value) -> bool {
    ty(node) == "CallExpression" && callee_name(node) == Some("__h")
}

fn callee_name(node: &Value) -> Option<&str> {
    let callee = field(node, "callee")?;
    if ty(callee) == "Identifier" {
        text_field(callee, "name")
    } else {
        None
    }
}

fn member_name(node: &Value) -> Option<String> {
    let object = field(node, "object")?;
    if ty(object) != "Identifier" {
        return None;
    }
    let name = text_field(object, "name")?;
    if !bool_field(node, "computed") {
        let property = field(node, "property")?;
        if ty(property) == "Identifier" {
            return Some(format!(
                "{name}.{}",
                text_field(property, "name").unwrap_or("")
            ));
        }
    }
    Some(name.to_owned())
}

fn property_key(property: &Value) -> Option<String> {
    if bool_field(property, "computed") {
        return None;
    }
    let key = field(property, "key")?;
    if ty(key) == "Identifier" {
        return text_field(key, "name").map(str::to_owned);
    }
    match field(key, "value") {
        Some(Value::String(text)) => Some(text.clone()),
        _ => None,
    }
}

fn function_node(node: &Value) -> Option<&Value> {
    matches!(
        ty(node),
        "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
    )
    .then_some(node)
}

fn declaration_of(node: &Value) -> Option<&Value> {
    match ty(node) {
        "ExportNamedDeclaration" | "ExportDefaultDeclaration" => field(node, "declaration"),
        _ => Some(node),
    }
}

fn pascal_case(value: &str) -> String {
    value
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut characters = part.chars();
            match characters.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), characters.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("")
}

fn nodes_in(value: Option<&Value>) -> Vec<&Value> {
    match value {
        Some(Value::Array(items)) => items.iter().filter(|item| is_node(item)).collect(),
        Some(value) if is_node(value) => vec![value],
        _ => Vec::new(),
    }
}

/// The nodes a node holds, so a walk reads children rather than every property of a node.
fn child_nodes(node: &Value) -> Vec<&Value> {
    match ty(node) {
        "Program" | "BlockStatement" => list(node, "body").iter().collect(),
        "ExportNamedDeclaration" | "ExportDefaultDeclaration" => {
            nodes_in(field(node, "declaration"))
        }
        "ExpressionStatement" => nodes_in(field(node, "expression")),
        "ReturnStatement" => nodes_in(field(node, "argument")),
        "IfStatement" => {
            let mut out = Vec::new();
            out.extend(nodes_in(field(node, "test")));
            out.extend(nodes_in(field(node, "consequent")));
            out.extend(nodes_in(field(node, "alternate")));
            out
        }
        "VariableDeclaration" => list(node, "declarations").iter().collect(),
        "VariableDeclarator" => nodes_in(field(node, "init")),
        "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression" => {
            let mut out: Vec<&Value> = list(node, "params").iter().collect();
            out.extend(nodes_in(field(node, "body")));
            out
        }
        "CallExpression" => {
            let mut out = Vec::new();
            out.extend(nodes_in(field(node, "callee")));
            out.extend(list(node, "arguments").iter());
            out
        }
        "MemberExpression" => {
            let mut out = Vec::new();
            out.extend(nodes_in(field(node, "object")));
            out.extend(nodes_in(field(node, "property")));
            out
        }
        "ObjectExpression" | "ObjectPattern" => list(node, "properties").iter().collect(),
        "Property" => {
            let mut out = nodes_in(field(node, "key"));
            out.extend(nodes_in(field(node, "value")));
            out
        }
        "ArrayExpression" => nodes_in(field(node, "elements")),
        "SpreadElement" | "RestElement" => nodes_in(field(node, "argument")),
        "TemplateLiteral" => list(node, "expressions").iter().collect(),
        "UnaryExpression" => nodes_in(field(node, "argument")),
        "BinaryExpression" | "LogicalExpression" => {
            let mut out = nodes_in(field(node, "left"));
            out.extend(nodes_in(field(node, "right")));
            out
        }
        "ConditionalExpression" => {
            let mut out = Vec::new();
            out.extend(nodes_in(field(node, "test")));
            out.extend(nodes_in(field(node, "consequent")));
            out.extend(nodes_in(field(node, "alternate")));
            out
        }
        "AssignmentPattern" => {
            let mut out = nodes_in(field(node, "left"));
            out.extend(nodes_in(field(node, "right")));
            out
        }
        _ => Vec::new(),
    }
}

fn draws_elements(node: &Value) -> bool {
    if is_element_call(node) {
        return true;
    }
    child_nodes(node).into_iter().any(draws_elements)
}

fn expression_text(node: &Value) -> String {
    match ty(node) {
        "Identifier" => text_field(node, "name").unwrap_or("").to_owned(),
        "Literal" => match field(node, "value") {
            Some(Value::String(text)) => serde_json::to_string(text).unwrap_or_default(),
            Some(value) => js_string_of_value(value),
            None => "null".to_owned(),
        },
        "MemberExpression" => {
            let object = expression_text(field(node, "object").unwrap_or(&json!(null)));
            if !bool_field(node, "computed")
                && let Some(property) = field(node, "property")
                && ty(property) == "Identifier"
            {
                return format!("{object}.{}", text_field(property, "name").unwrap_or(""));
            }
            format!(
                "{object}[{}]",
                expression_text(field(node, "property").unwrap_or(&json!(null)))
            )
        }
        "CallExpression" => {
            let arguments = list(node, "arguments")
                .iter()
                .map(expression_text)
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "{}({arguments})",
                expression_text(field(node, "callee").unwrap_or(&json!(null)))
            )
        }
        "ConditionalExpression" => format!(
            "{} ? …",
            expression_text(field(node, "test").unwrap_or(&json!(null)))
        ),
        "TemplateLiteral" => "`…`".to_owned(),
        _ => "…".to_owned(),
    }
}

fn js_string_of_value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number_to_string(number.as_f64().unwrap_or(0.0)),
        Value::Null => "null".to_owned(),
        _ => String::new(),
    }
}

// ---------------------------------------------------------------- literal values

/// A value the reader could work out without running anything.
#[derive(Clone)]
enum Lit {
    Str(String),
    Num(f64),
    Bool(bool),
    Arr(Vec<Lit>),
    Obj(IndexMap<String, Lit>),
    Func(Rc<Func>),
}

struct Func {
    node: Value,
    env: Env,
    name: Option<String>,
}

type Env = Rc<RefCell<HashMap<String, Lit>>>;

fn new_env() -> Env {
    Rc::new(RefCell::new(HashMap::new()))
}

fn truthy(value: &Lit) -> bool {
    match value {
        Lit::Str(text) => !text.is_empty(),
        Lit::Num(number) => *number != 0.0 && !number.is_nan(),
        Lit::Bool(flag) => *flag,
        Lit::Arr(items) => !items.is_empty(),
        Lit::Obj(object) => !object.is_empty(),
        Lit::Func(_) => true,
    }
}

fn js_string(value: &Lit) -> String {
    match value {
        Lit::Str(text) => text.clone(),
        Lit::Num(number) => number_to_string(*number),
        Lit::Bool(flag) => flag.to_string(),
        _ => String::new(),
    }
}

fn to_number(value: &Lit) -> Option<f64> {
    match value {
        Lit::Num(number) => Some(*number),
        Lit::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
        Lit::Str(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Some(0.0)
            } else {
                trimmed.parse::<f64>().ok()
            }
        }
        _ => None,
    }
}

fn is_object(value: &Lit) -> bool {
    matches!(value, Lit::Obj(_))
}

fn evaluate(node: &Value, env: &Env) -> Option<Lit> {
    match ty(node) {
        "Literal" => match field(node, "value") {
            Some(Value::String(text)) => Some(Lit::Str(text.clone())),
            Some(Value::Number(number)) => Some(Lit::Num(number.as_f64().unwrap_or(0.0))),
            Some(Value::Bool(flag)) => Some(Lit::Bool(*flag)),
            _ => None,
        },
        "Identifier" => env
            .borrow()
            .get(text_field(node, "name").unwrap_or(""))
            .cloned(),
        "TemplateLiteral" => evaluate_template(node, env),
        "ArrayExpression" => evaluate_array(node, env),
        "ObjectExpression" => evaluate_object(node, env),
        "ArrowFunctionExpression" | "FunctionExpression" | "FunctionDeclaration" => {
            function_node(node).map(|node| {
                Lit::Func(Rc::new(Func {
                    node: node.clone(),
                    env: env.clone(),
                    name: None,
                }))
            })
        }
        "UnaryExpression" => evaluate_unary(node, env),
        "BinaryExpression" => evaluate_binary(node, env),
        "ConditionalExpression" => evaluate_conditional(node, env),
        "LogicalExpression" => evaluate_logical(node, env),
        "MemberExpression" => evaluate_member(node, env),
        "CallExpression" => evaluate_call(node, env),
        _ => None,
    }
}

fn evaluate_template(node: &Value, env: &Env) -> Option<Lit> {
    let quasis = list(node, "quasis");
    let expressions = list(node, "expressions");
    let mut values = Vec::new();
    for expression in expressions {
        values.push(evaluate(expression, env)?);
    }
    let mut text = String::new();
    for (index, quasi) in quasis.iter().enumerate() {
        let cooked = field(quasi, "value")
            .and_then(|value| text_field(value, "cooked"))
            .unwrap_or("");
        text.push_str(cooked);
        if let Some(value) = values.get(index)
            && !is_object(value)
        {
            text.push_str(&js_string(value));
        }
    }
    Some(Lit::Str(text))
}

fn evaluate_array(node: &Value, env: &Env) -> Option<Lit> {
    let mut values = Vec::new();
    for element in list(node, "elements") {
        if element.is_null() {
            continue;
        }
        if ty(element) == "SpreadElement" {
            match evaluate(field(element, "argument")?, env)? {
                Lit::Arr(items) => values.extend(items),
                _ => return None,
            }
            continue;
        }
        values.push(evaluate(element, env)?);
    }
    Some(Lit::Arr(values))
}

fn evaluate_object(node: &Value, env: &Env) -> Option<Lit> {
    let mut result = IndexMap::new();
    for property in list(node, "properties") {
        if ty(property) == "SpreadElement" {
            match evaluate(field(property, "argument")?, env)? {
                Lit::Obj(object) => {
                    for (key, value) in object {
                        result.insert(key, value);
                    }
                }
                _ => return None,
            }
            continue;
        }
        let name = property_key(property)?;
        let value = evaluate(field(property, "value")?, env)?;
        result.insert(name, value);
    }
    Some(Lit::Obj(result))
}

fn evaluate_unary(node: &Value, env: &Env) -> Option<Lit> {
    let argument = evaluate(field(node, "argument")?, env)?;
    match text_field(node, "operator")? {
        "-" => match argument {
            Lit::Num(number) => Some(Lit::Num(-number)),
            _ => None,
        },
        "!" => Some(Lit::Bool(!truthy(&argument))),
        _ => None,
    }
}

fn evaluate_conditional(node: &Value, env: &Env) -> Option<Lit> {
    let test = evaluate(field(node, "test")?, env)?;
    let branch = if truthy(&test) {
        field(node, "consequent")?
    } else {
        field(node, "alternate")?
    };
    evaluate(branch, env)
}

fn evaluate_logical(node: &Value, env: &Env) -> Option<Lit> {
    let operator = text_field(node, "operator")?;
    let left = evaluate(field(node, "left")?, env);
    if operator == "??" {
        return left.or_else(|| evaluate(field(node, "right")?, env));
    }
    let left = left?;
    Some(match operator {
        "||" if !truthy(&left) => evaluate(field(node, "right")?, env)?,
        "&&" if truthy(&left) => evaluate(field(node, "right")?, env)?,
        _ => left,
    })
}

fn member_key(node: &Value, env: &Env) -> Option<String> {
    if bool_field(node, "computed") {
        let value = evaluate(field(node, "property")?, env)?;
        return Some(js_string(&value));
    }
    let property = field(node, "property")?;
    (ty(property) == "Identifier").then(|| text_field(property, "name").unwrap_or("").to_owned())
}

fn evaluate_member(node: &Value, env: &Env) -> Option<Lit> {
    let object = evaluate(field(node, "object")?, env)?;
    let Lit::Obj(object) = object else {
        return None;
    };
    let key = member_key(node, env)?;
    object.get(&key).cloned()
}

fn evaluate_call(node: &Value, env: &Env) -> Option<Lit> {
    if CLASS_HELPERS.contains(&callee_name(node).unwrap_or("")) {
        return Some(Lit::Str(merge_classes(node, env)));
    }
    let callee = field(node, "callee")?;
    if ty(callee) != "Identifier" {
        return None;
    }
    let target = env.borrow().get(text_field(callee, "name")?).cloned()?;
    let Lit::Func(function) = target else {
        return None;
    };
    let mut args = Vec::new();
    for argument in list(node, "arguments") {
        if ty(argument) == "SpreadElement" {
            args.push(None);
        } else {
            args.push(evaluate(argument, env));
        }
    }
    call_function(&function, &args)
}

/// `cn("flex", { "gap-2": active })`: the class names its literal arguments name.
fn merge_classes(node: &Value, env: &Env) -> String {
    let mut names = Vec::new();
    for argument in list(node, "arguments") {
        if ty(argument) == "SpreadElement" {
            continue;
        }
        match evaluate(argument, env) {
            Some(Lit::Arr(items)) => {
                for item in items {
                    if let Lit::Str(text) = item
                        && !text.trim().is_empty()
                    {
                        names.push(text);
                    }
                }
            }
            Some(Lit::Str(text)) if !text.trim().is_empty() => names.push(text),
            _ => {}
        }
    }
    names.join(" ")
}

fn call_function(function: &Rc<Func>, args: &[Option<Lit>]) -> Option<Lit> {
    let env: Env = Rc::new(RefCell::new(function.env.borrow().clone()));
    bind_params(&function.node, args, &env);
    let body = field(&function.node, "body")?;
    if ty(body) != "BlockStatement" {
        return evaluate(body, &env);
    }
    for statement in list(body, "body") {
        if ty(statement) != "ReturnStatement" {
            continue;
        }
        return field(statement, "argument").and_then(|argument| evaluate(argument, &env));
    }
    None
}

fn bind_params(node: &Value, args: &[Option<Lit>], env: &Env) {
    for (index, param) in list(node, "params").iter().enumerate() {
        let argument = args.get(index).cloned().flatten();
        match ty(param) {
            "Identifier" => {
                if let (Some(name), Some(value)) = (text_field(param, "name"), argument) {
                    env.borrow_mut().insert(name.to_owned(), value);
                }
            }
            "AssignmentPattern" => {
                let left = field(param, "left");
                if let Some(left) = left
                    && ty(left) == "Identifier"
                    && let Some(name) = text_field(left, "name")
                {
                    let value = argument
                        .or_else(|| field(param, "right").and_then(|right| evaluate(right, env)));
                    if let Some(value) = value {
                        env.borrow_mut().insert(name.to_owned(), value);
                    }
                }
            }
            "ObjectPattern" => {
                let source = match &argument {
                    Some(Lit::Obj(object)) => Some(object.clone()),
                    _ => None,
                };
                for property in list(param, "properties") {
                    if ty(property) != "Property" {
                        continue;
                    }
                    let Some(key) = property_key(property) else {
                        continue;
                    };
                    let Some(value) = field(property, "value") else {
                        continue;
                    };
                    if ty(value) != "Identifier" {
                        continue;
                    }
                    let Some(name) = text_field(value, "name") else {
                        continue;
                    };
                    if let Some(value) =
                        source.as_ref().and_then(|object| object.get(&key).cloned())
                    {
                        env.borrow_mut().insert(name.to_owned(), value);
                    }
                }
            }
            _ => {}
        }
    }
}

fn evaluate_binary(node: &Value, env: &Env) -> Option<Lit> {
    let left = evaluate(field(node, "left")?, env)?;
    let right = evaluate(field(node, "right")?, env)?;
    if is_object(&left) || is_object(&right) {
        return None;
    }
    let operator = text_field(node, "operator")?;
    Some(match operator {
        "+" => {
            if matches!(left, Lit::Str(_)) || matches!(right, Lit::Str(_)) {
                Lit::Str(format!("{}{}", js_string(&left), js_string(&right)))
            } else {
                Lit::Num(to_number(&left)? + to_number(&right)?)
            }
        }
        "-" => Lit::Num(to_number(&left)? - to_number(&right)?),
        "*" => Lit::Num(to_number(&left)? * to_number(&right)?),
        "/" => Lit::Num(to_number(&left)? / to_number(&right)?),
        "%" => Lit::Num(to_number(&left)? % to_number(&right)?),
        "===" => Lit::Bool(strict_equal(&left, &right)),
        "!==" => Lit::Bool(!strict_equal(&left, &right)),
        "<" => Lit::Bool(relational(&left, &right, std::cmp::Ordering::is_lt)),
        ">" => Lit::Bool(relational(&left, &right, std::cmp::Ordering::is_gt)),
        "<=" => Lit::Bool(relational(&left, &right, |order| {
            order.is_lt() || order.is_eq()
        })),
        ">=" => Lit::Bool(relational(&left, &right, |order| {
            order.is_gt() || order.is_eq()
        })),
        _ => return None,
    })
}

fn strict_equal(left: &Lit, right: &Lit) -> bool {
    match (left, right) {
        (Lit::Str(a), Lit::Str(b)) => a == b,
        (Lit::Num(a), Lit::Num(b)) => a == b,
        (Lit::Bool(a), Lit::Bool(b)) => a == b,
        _ => false,
    }
}

fn relational(left: &Lit, right: &Lit, test: impl Fn(std::cmp::Ordering) -> bool) -> bool {
    if let (Lit::Str(a), Lit::Str(b)) = (left, right) {
        return test(a.cmp(b));
    }
    match (to_number(left), to_number(right)) {
        (Some(a), Some(b)) => a.partial_cmp(&b).is_some_and(test),
        _ => false,
    }
}

// ---------------------------------------------------------------- report and tree

/// What a paste could not keep, so the caller can tell the user in one toast.
#[derive(Default, Clone)]
pub struct Report {
    pub placeholders: usize,
    pub components_as_frames: usize,
    pub dropped_props: usize,
    pub approximations: usize,
    pub images_as_placeholders: usize,
}

impl Report {
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "placeholders": self.placeholders,
            "componentsAsFrames": self.components_as_frames,
            "droppedProps": self.dropped_props,
            "approximations": self.approximations,
            "imagesAsPlaceholders": self.images_as_placeholders
        })
    }
}

/// The element tree a source describes, and what it could not keep.
pub struct Tree {
    pub children: Vec<Value>,
    pub report: Report,
}

impl Tree {
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({ "children": self.children, "report": self.report.to_json() })
    }
}

struct State {
    report: Report,
    components: IndexMap<String, Rc<Func>>,
    depth: usize,
    elements: usize,
}

type Rendered = Result<Vec<Value>, String>;

// ---------------------------------------------------------------- collecting

/// Every top-level function that builds an element, so a component the source defines expands.
fn collect_components(program: &Value, env: &Env) -> IndexMap<String, Rc<Func>> {
    let mut components = IndexMap::new();
    for statement in list(program, "body") {
        let Some(target) = declaration_of(statement) else {
            continue;
        };
        if ty(target) == "FunctionDeclaration" {
            add_function(&mut components, target, env);
            continue;
        }
        if ty(target) != "VariableDeclaration" {
            continue;
        }
        for declarator in list(target, "declarations") {
            let id = field(declarator, "id");
            if id.map(ty) != Some("Identifier") {
                continue;
            }
            let Some(init) = field(declarator, "init") else {
                continue;
            };
            let Some(function) = function_node(init) else {
                continue;
            };
            let Some(name) = id.and_then(|id| text_field(id, "name")) else {
                continue;
            };
            add_named_function(&mut components, name, function, env);
        }
    }
    components
}

fn add_function(components: &mut IndexMap<String, Rc<Func>>, node: &Value, env: &Env) {
    if let Some(id) = field(node, "id")
        && let Some(name) = text_field(id, "name")
    {
        add_named_function(components, name, node, env);
    }
}

fn add_named_function(
    components: &mut IndexMap<String, Rc<Func>>,
    name: &str,
    node: &Value,
    env: &Env,
) {
    if !draws_elements(node) {
        return;
    }
    components.insert(
        name.to_owned(),
        Rc::new(Func {
            node: node.clone(),
            env: env.clone(),
            name: Some(name.to_owned()),
        }),
    );
}

/// Module-scope `const` values, read as literals; anything else stays unknown.
fn collect_bindings(statement: &Value, env: &Env) {
    if ty(statement) != "VariableDeclaration" {
        return;
    }
    for declarator in list(statement, "declarations") {
        let id = field(declarator, "id");
        if id.map(ty) != Some("Identifier") {
            continue;
        }
        let Some(init) = field(declarator, "init") else {
            continue;
        };
        let Some(name) = id.and_then(|id| text_field(id, "name")) else {
            continue;
        };
        if let Some(function) = function_node(init) {
            env.borrow_mut().insert(
                name.to_owned(),
                Lit::Func(Rc::new(Func {
                    node: function.clone(),
                    env: env.clone(),
                    name: Some(name.to_owned()),
                })),
            );
            continue;
        }
        if let Some(value) = evaluate(init, env) {
            env.borrow_mut().insert(name.to_owned(), value);
        }
    }
}

// ---------------------------------------------------------------- rendering

/// The trees the paste stands for: its default export, its last exported component, or all of them.
fn render_roots(program: &Value, env: &Env, state: &mut State) -> Rendered {
    let body = list(program, "body");
    if let Some(default_export) = body
        .iter()
        .find(|statement| ty(statement) == "ExportDefaultDeclaration")
        && let Some(declaration) = field(default_export, "declaration")
    {
        return render_exported(declaration, env, state);
    }
    let exports: Vec<&Value> = body
        .iter()
        .filter(|statement| {
            ty(statement) == "ExportNamedDeclaration" && field(statement, "declaration").is_some()
        })
        .collect();
    if let Some(last) = exports.last()
        && let Some(declaration) = field(last, "declaration")
    {
        let rendered = render_exported(declaration, env, state)?;
        if !rendered.is_empty() {
            return Ok(rendered);
        }
    }
    let expressions: Vec<&Value> = body
        .iter()
        .filter(|statement| {
            ty(statement) == "ExpressionStatement"
                && field(statement, "expression").is_some_and(is_element_call)
        })
        .collect();
    if let Some(last) = expressions.last()
        && let Some(expression) = field(last, "expression")
    {
        return render_expression(expression, env, state);
    }
    let mut rendered = Vec::new();
    let components: Vec<Rc<Func>> = state.components.values().cloned().collect();
    for component in components {
        if rendered.len() >= MAX_EXPANDED_ITEMS {
            break;
        }
        let nodes = render_function(&component, &[], state)?;
        rendered.extend(name_after_component(component.name.as_deref(), nodes));
    }
    Ok(rendered)
}

fn render_exported(declaration: &Value, env: &Env, state: &mut State) -> Rendered {
    if !draws_elements(declaration) {
        return Ok(Vec::new());
    }
    if let Some(component) = function_node(declaration) {
        let id = if ty(component) == "FunctionDeclaration" {
            field(component, "id")
        } else {
            None
        };
        let name = id.and_then(|id| text_field(id, "name")).unwrap_or("");
        let known = state.components.get(name).cloned();
        let function = known.unwrap_or_else(|| {
            Rc::new(Func {
                node: component.clone(),
                env: env.clone(),
                name: (!name.is_empty()).then(|| name.to_owned()),
            })
        });
        return render_function(&function, &[], state);
    }
    if let Some(Lit::Func(function)) = evaluate(declaration, env) {
        return render_function(&function, &[], state);
    }
    render_expression(declaration, env, state)
}

fn render_function(function: &Rc<Func>, args: &[Option<Lit>], state: &mut State) -> Rendered {
    if state.depth >= MAX_COMPONENT_DEPTH {
        state.report.approximations += 1;
        let name = function.name.as_deref().unwrap_or("component");
        return Ok(vec![
            json!({ "type": "text", "text": format!("{{{name}}}") }),
        ]);
    }
    let env: Env = Rc::new(RefCell::new(function.env.borrow().clone()));
    bind_params(&function.node, args, &env);
    let depth = state.depth;
    state.depth = depth + 1;
    let rendered = render_body(&function.node, &env, state);
    state.depth = depth;
    rendered
}

fn render_body(node: &Value, env: &Env, state: &mut State) -> Rendered {
    let Some(body) = field(node, "body") else {
        return Ok(Vec::new());
    };
    if ty(body) != "BlockStatement" {
        return render_expression(body, env, state);
    }
    Ok(run_statements(list(body, "body"), env, state)?.unwrap_or_default())
}

fn run_statements(
    statements: &[Value],
    env: &Env,
    state: &mut State,
) -> Result<Option<Vec<Value>>, String> {
    for statement in statements {
        if ty(statement) == "VariableDeclaration" {
            collect_bindings(statement, env);
            continue;
        }
        if ty(statement) == "ReturnStatement" {
            let Some(argument) = field(statement, "argument") else {
                return Ok(Some(Vec::new()));
            };
            return Ok(Some(render_expression(argument, env, state)?));
        }
        if ty(statement) != "IfStatement" {
            continue;
        }
        if let Some(nested) = render_branch(statement, env, state)? {
            return Ok(Some(nested));
        }
    }
    Ok(None)
}

fn render_branch(
    statement: &Value,
    env: &Env,
    state: &mut State,
) -> Result<Option<Vec<Value>>, String> {
    let Some(test) = field(statement, "test") else {
        return Ok(None);
    };
    let Some(test) = evaluate(test, env) else {
        state.report.approximations += 1;
        return Ok(None);
    };
    let branch = if truthy(&test) {
        field(statement, "consequent")
    } else {
        field(statement, "alternate")
    };
    let Some(branch) = branch else {
        return Ok(None);
    };
    if ty(branch) == "BlockStatement" {
        return run_statements(list(branch, "body"), env, state);
    }
    run_statements(std::slice::from_ref(branch), env, state)
}

/// The nodes an expression draws: elements, an array of them, or text.
fn render_expression(node: &Value, env: &Env, state: &mut State) -> Rendered {
    if is_element_call(node) {
        return render_element(node, env, state);
    }
    if let Some(drawn) = render_composite(node, env, state)? {
        return Ok(drawn);
    }
    match evaluate(node, env) {
        Some(value) => Ok(literal_nodes(&value)),
        None => Ok(placeholder(node, state)),
    }
}

fn render_composite(
    node: &Value,
    env: &Env,
    state: &mut State,
) -> Result<Option<Vec<Value>>, String> {
    match ty(node) {
        "ArrayExpression" => {
            let mut out = Vec::new();
            for element in list(node, "elements") {
                if element.is_null() || ty(element) == "SpreadElement" {
                    continue;
                }
                out.extend(render_expression(element, env, state)?);
            }
            Ok(Some(out))
        }
        "ConditionalExpression" => {
            let test = field(node, "test").and_then(|test| evaluate(test, env));
            if test.is_none() {
                state.report.approximations += 1;
            }
            let chosen = if test.as_ref().is_none_or(truthy) {
                field(node, "consequent")
            } else {
                field(node, "alternate")
            };
            match chosen {
                Some(chosen) => Ok(Some(render_expression(chosen, env, state)?)),
                None => Ok(Some(Vec::new())),
            }
        }
        "LogicalExpression" => {
            let left = field(node, "left").and_then(|left| evaluate(left, env));
            let operator = text_field(node, "operator").unwrap_or("");
            if operator == "&&" {
                if left.is_none() {
                    state.report.approximations += 1;
                }
                if left.as_ref().is_some_and(truthy) {
                    return Ok(Some(match field(node, "right") {
                        Some(right) => render_expression(right, env, state)?,
                        None => Vec::new(),
                    }));
                }
                return Ok(Some(Vec::new()));
            }
            let chosen = if left.as_ref().is_some_and(truthy) {
                field(node, "left")
            } else {
                field(node, "right")
            };
            match chosen {
                Some(chosen) => Ok(Some(render_expression(chosen, env, state)?)),
                None => Ok(Some(Vec::new())),
            }
        }
        "CallExpression" => render_mapped(node, env, state),
        "Identifier" => {
            let value = text_field(node, "name").and_then(|name| env.borrow().get(name).cloned());
            match value {
                Some(value) => Ok(Some(literal_nodes(&value))),
                None => Ok(Some(placeholder(node, state))),
            }
        }
        _ => Ok(None),
    }
}

/// `items.map((item) => <li>{item.label}</li>)` over a literal array, one element per item.
fn render_mapped(node: &Value, env: &Env, state: &mut State) -> Result<Option<Vec<Value>>, String> {
    let Some(callee) = field(node, "callee") else {
        return Ok(None);
    };
    if ty(callee) != "MemberExpression" {
        return Ok(None);
    }
    let property = field(callee, "property");
    if bool_field(callee, "computed")
        || property.map(ty) != Some("Identifier")
        || property.and_then(|property| text_field(property, "name")) != Some("map")
    {
        return Ok(None);
    }
    let Some(object) = field(callee, "object") else {
        return Ok(None);
    };
    let Some(Lit::Arr(items)) = evaluate(object, env) else {
        return Ok(None);
    };
    let Some(callback) = list(node, "arguments").first() else {
        return Ok(None);
    };
    let Some(function) = function_node(callback) else {
        return Ok(None);
    };
    if items.len() > MAX_EXPANDED_ITEMS {
        state.report.approximations += 1;
    }
    let mut rendered = Vec::new();
    for item in items.iter().take(MAX_EXPANDED_ITEMS) {
        let callback_env: Env = Rc::new(RefCell::new(env.borrow().clone()));
        if let Some(first) = list(function, "params").first()
            && ty(first) == "Identifier"
            && let Some(name) = text_field(first, "name")
        {
            callback_env
                .borrow_mut()
                .insert(name.to_owned(), item.clone());
        }
        let Some(body) = field(function, "body") else {
            continue;
        };
        let nodes = if ty(body) == "BlockStatement" {
            run_statements(list(body, "body"), &callback_env, state)?.unwrap_or_default()
        } else {
            render_expression(body, &callback_env, state)?
        };
        rendered.extend(nodes);
    }
    Ok(Some(rendered))
}

/// Props an element keeps, with what it has no place for counted.
#[derive(Default)]
struct ReadProps {
    class: Option<String>,
    style: Option<IndexMap<String, String>>,
    attrs: IndexMap<String, String>,
}

/// One `__h(tag, props, …children)` call as a layer.
fn render_element(node: &Value, env: &Env, state: &mut State) -> Rendered {
    state.elements += 1;
    if state.elements > MAX_CODE_ELEMENTS {
        return Err(format!(
            "The paste draws more than {MAX_CODE_ELEMENTS} layers; paste a smaller part of it."
        ));
    }
    let arguments = list(node, "arguments");
    let tag = arguments.first();
    let props_node = arguments.get(1);
    let mut props = match props_node {
        Some(props) => read_props(props, env, state),
        None => ReadProps::default(),
    };
    let mut children = Vec::new();
    for child in arguments.iter().skip(2) {
        if ty(child) == "SpreadElement" {
            continue;
        }
        children.extend(render_expression(child, env, state)?);
    }
    let Some(tag) = tag.filter(|tag| ty(tag) != "SpreadElement") else {
        return Ok(children);
    };
    if ty(tag) == "Identifier" {
        let name = text_field(tag, "name").unwrap_or("");
        if name == "__fragment" {
            return Ok(children);
        }
        let component =
            state
                .components
                .get(name)
                .cloned()
                .or_else(|| match env.borrow().get(name) {
                    Some(Lit::Func(function)) => Some(function.clone()),
                    _ => None,
                });
        if let Some(component) = component {
            let passed = props_node.and_then(|props| evaluate(props, env));
            let first = match passed {
                Some(Lit::Obj(object)) => Some(Lit::Obj(object)),
                _ => None,
            };
            return render_function(&component, &[first], state);
        }
        let mut frame_props = component_props(&mut props, state);
        let frame = component_frame(name, &mut frame_props, children, state);
        return Ok(vec![frame]);
    }
    let member = (ty(tag) == "MemberExpression")
        .then(|| member_name(tag))
        .flatten();
    let value = if member.is_none() {
        evaluate(tag, env)
    } else {
        None
    };
    let Some(Lit::Str(value)) = value else {
        let frame_name = member.unwrap_or_else(|| expression_text(tag));
        let mut frame_props = component_props(&mut props, state);
        let frame = component_frame(&frame_name, &mut frame_props, children, state);
        return Ok(vec![frame]);
    };
    let element = element_node(&value, &mut props, children);
    if value.to_lowercase() == "img" {
        state.report.images_as_placeholders += 1;
    }
    Ok(vec![element])
}

fn read_props(node: &Value, env: &Env, state: &mut State) -> ReadProps {
    if ty(node) != "ObjectExpression" {
        state.report.dropped_props += 1;
        return ReadProps::default();
    }
    let mut props = ReadProps::default();
    for property in list(node, "properties") {
        if ty(property) == "SpreadElement" {
            state.report.dropped_props += 1;
            continue;
        }
        let name = property_key(property).unwrap_or_default();
        if name.is_empty() || name == "key" || name.starts_with("on") {
            continue;
        }
        let Some(value) = field(property, "value") else {
            continue;
        };
        read_property(&name, value, &mut props, env, state);
    }
    props
}

fn read_property(name: &str, value: &Value, props: &mut ReadProps, env: &Env, state: &mut State) {
    if name == "className" || name == "class" {
        if let Some(classes) = read_classes(value, env, state) {
            props.class = Some(classes);
        }
        return;
    }
    if name == "style" {
        if let Some(style) = read_style(value, env) {
            props.style = Some(style);
        }
        return;
    }
    if let Some(kept) = attribute_value(value, env) {
        if is_kept_attribute(name) {
            props.attrs.insert(name.to_owned(), kept);
        } else {
            state.report.dropped_props += 1;
        }
        return;
    }
    if is_kept_attribute(name) {
        props
            .attrs
            .insert(name.to_owned(), format!("{{{}}}", expression_text(value)));
        state.report.placeholders += 1;
        return;
    }
    state.report.dropped_props += 1;
}

fn is_kept_attribute(name: &str) -> bool {
    name.starts_with("data-") || name.starts_with("aria-") || KEPT_ATTRIBUTES.contains(&name)
}

/// `cn("flex", cond && "gap-2")` read as one class list, leaving out arguments it cannot know.
fn read_classes(node: &Value, env: &Env, state: &mut State) -> Option<String> {
    let value = evaluate(node, env);
    if let Some(text) = classes_of(value.as_ref()) {
        return Some(text);
    }
    if ty(node) == "CallExpression" && CLASS_HELPERS.contains(&callee_name(node).unwrap_or("")) {
        let merged = merge_classes(node, env);
        return (!merged.is_empty()).then_some(merged);
    }
    if ty(node) == "ConditionalExpression" {
        return read_class_choice(node, env, state);
    }
    if ty(node) == "LogicalExpression" {
        return read_class_logical(node, env, state);
    }
    if value.is_none() {
        state.report.approximations += 1;
    }
    None
}

fn classes_of(value: Option<&Lit>) -> Option<String> {
    match value {
        Some(Lit::Str(text)) if !text.is_empty() => Some(text.clone()),
        Some(Lit::Arr(items)) => {
            let names: Vec<String> = items
                .iter()
                .filter_map(|item| match item {
                    Lit::Str(text) => Some(text.clone()),
                    _ => None,
                })
                .collect();
            (!names.is_empty()).then(|| names.join(" "))
        }
        _ => None,
    }
}

fn read_class_choice(node: &Value, env: &Env, state: &mut State) -> Option<String> {
    let test = field(node, "test").and_then(|test| evaluate(test, env));
    if test.is_none() {
        state.report.approximations += 1;
    }
    let chosen = if test.as_ref().is_none_or(truthy) {
        field(node, "consequent")
    } else {
        field(node, "alternate")
    };
    chosen.and_then(|chosen| read_classes(chosen, env, state))
}

fn read_class_logical(node: &Value, env: &Env, state: &mut State) -> Option<String> {
    let left = field(node, "left").and_then(|left| evaluate(left, env));
    if text_field(node, "operator") == Some("&&") {
        if left.is_none() {
            state.report.approximations += 1;
        }
        if left.as_ref().is_some_and(truthy) {
            return field(node, "right").and_then(|right| read_classes(right, env, state));
        }
        return None;
    }
    field(node, "right").and_then(|right| read_classes(right, env, state))
}

fn read_style(node: &Value, env: &Env) -> Option<IndexMap<String, String>> {
    match evaluate(node, env) {
        Some(Lit::Str(text)) => style_from_text(&text),
        Some(Lit::Obj(object)) => {
            let mut declaration = IndexMap::new();
            for (property, entry) in &object {
                if is_object(entry) {
                    continue;
                }
                declaration.insert(css_property(property), js_string(entry));
            }
            (!declaration.is_empty()).then_some(declaration)
        }
        _ => None,
    }
}

fn style_from_text(value: &str) -> Option<IndexMap<String, String>> {
    let mut declaration = IndexMap::new();
    for part in value.split(';') {
        let Some(colon) = part.find(':') else {
            continue;
        };
        let property = css_property(part[..colon].trim());
        let entry = part[colon + 1..].trim();
        if !property.is_empty() && !entry.is_empty() {
            declaration.insert(property, entry.to_owned());
        }
    }
    (!declaration.is_empty()).then_some(declaration)
}

fn css_property(name: &str) -> String {
    if name.starts_with("--") {
        return name.to_owned();
    }
    let mut out = String::new();
    for character in name.chars() {
        if character.is_ascii_uppercase() {
            out.push('-');
            out.push(character.to_ascii_lowercase());
        } else {
            out.push(character);
        }
    }
    out
}

fn attribute_value(node: &Value, env: &Env) -> Option<String> {
    match evaluate(node, env) {
        Some(value) if !is_object(&value) => Some(js_string(&value)),
        _ => None,
    }
}

fn element_node(tag: &str, props: &mut ReadProps, children: Vec<Value>) -> Value {
    let mut attrs = Map::new();
    attrs.insert("data-name".to_owned(), Value::String(pascal_case(tag)));
    for (name, value) in std::mem::take(&mut props.attrs) {
        attrs.insert(name, Value::String(value));
    }
    if let Some(class) = props.class.take() {
        attrs.insert("class".to_owned(), Value::String(class));
    }
    let mut object = Map::new();
    object.insert("type".to_owned(), Value::String("element".to_owned()));
    object.insert("tagName".to_owned(), Value::String(tag.to_lowercase()));
    object.insert("attrs".to_owned(), Value::Object(attrs));
    if let Some(style) = props.style.take() {
        let style: Map<String, Value> = style
            .into_iter()
            .map(|(name, value)| (name, Value::String(value)))
            .collect();
        object.insert("inlineStyle".to_owned(), Value::Object(style));
    }
    object.insert("children".to_owned(), Value::Array(children));
    Value::Object(object)
}

/// A component's props an element would hold have no place on a frame; only classes carry over.
fn component_props(props: &mut ReadProps, state: &mut State) -> ReadProps {
    state.report.dropped_props += props.attrs.len();
    ReadProps {
        class: props.class.take(),
        style: props.style.take(),
        attrs: IndexMap::new(),
    }
}

fn component_frame(
    name: &str,
    props: &mut ReadProps,
    children: Vec<Value>,
    state: &mut State,
) -> Value {
    state.report.components_as_frames += 1;
    let mut attrs = Map::new();
    attrs.insert("data-name".to_owned(), Value::String(name.to_owned()));
    for (key, value) in std::mem::take(&mut props.attrs) {
        attrs.insert(key, Value::String(value));
    }
    if let Some(class) = props.class.take() {
        attrs.insert("class".to_owned(), Value::String(class));
    }
    let mut object = Map::new();
    object.insert("type".to_owned(), Value::String("element".to_owned()));
    object.insert("tagName".to_owned(), Value::String("div".to_owned()));
    object.insert("attrs".to_owned(), Value::Object(attrs));
    if let Some(style) = props.style.take() {
        let style: Map<String, Value> = style
            .into_iter()
            .map(|(name, value)| (name, Value::String(value)))
            .collect();
        object.insert("inlineStyle".to_owned(), Value::Object(style));
    }
    object.insert("children".to_owned(), Value::Array(children));
    Value::Object(object)
}

/// A component's rendered roots take its name, so the layer tree says which component drew them.
fn name_after_component(name: Option<&str>, mut nodes: Vec<Value>) -> Vec<Value> {
    let Some(name) = name else {
        return nodes;
    };
    let Some(Value::Object(first)) = nodes.first_mut() else {
        return nodes;
    };
    if first.get("type").and_then(Value::as_str) != Some("element") {
        return nodes;
    }
    if let Some(Value::Object(attrs)) = first.get_mut("attrs") {
        attrs.insert("data-name".to_owned(), Value::String(name.to_owned()));
    }
    nodes
}

fn placeholder(node: &Value, state: &mut State) -> Vec<Value> {
    state.report.placeholders += 1;
    vec![json!({ "type": "text", "text": format!("{{{}}}", expression_text(node)) })]
}

fn literal_nodes(value: &Lit) -> Vec<Value> {
    match value {
        Lit::Str(text) if !text.trim().is_empty() => {
            vec![json!({ "type": "text", "text": text })]
        }
        Lit::Str(_) => Vec::new(),
        Lit::Num(_) | Lit::Bool(_) => vec![json!({ "type": "text", "text": js_string(value) })],
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- public API

/// `parseSource(source)`: sucrase transforms and acorn parses in the sandbox, and the ESTree
/// program comes back as JSON.
///
/// # Errors
/// The sandbox could not be created or the source is not readable.
pub fn parse_source(source: &str) -> Result<Value, String> {
    let sandbox = Sandbox::new(Limits::default()).map_err(|error| error.to_string())?;
    let text = sandbox
        .parse_jsx_source(source, Some(Duration::from_secs(20)))
        .map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

/// `jsxSourceToTree(source)`: the element tree and its `CodeReport`.
///
/// # Errors
/// The source is not readable, or it draws more than `MAX_CODE_ELEMENTS` layers.
pub fn jsx_source_to_tree(source: &str) -> Result<Tree, String> {
    // `parseSource` refuses an empty paste before the sandbox sees it, and wraps what a parse
    // throws: the tool messages carry the reader's error name, not the engine's.
    if source.trim().is_empty() {
        return Err("Nothing to paste".to_owned());
    }
    let program = match parse_source(source) {
        Ok(program) => program,
        Err(error) => {
            return Err(format!(
                "Not readable as JSX or HTML: {}",
                js_error_message(&error)
            ));
        }
    };
    let mut report = Report::default();
    let env = new_env();
    for statement in list(&program, "body") {
        collect_bindings(statement, &env);
    }
    let mut state = State {
        report,
        components: collect_components(&program, &env),
        depth: 0,
        elements: 0,
    };
    let children = render_roots(&program, &env, &mut state)?;
    if children.is_empty() {
        return Err(
            "No JSX element found: paste a React or JSX component, or HTML markup.".to_owned(),
        );
    }
    report = state.report;
    Ok(Tree { children, report })
}

/// The JS error a sandbox failure carries (`SandboxError` adds the engine's own prefixes).
fn js_error_message(message: &str) -> String {
    let text = message.strip_prefix("engine: ").unwrap_or(message);
    let text = text
        .strip_prefix("Exception generated by QuickJS: ")
        .unwrap_or(text);
    text.strip_prefix("Error: ").unwrap_or(text).to_owned()
}

/// `tailwindUtilities(classes)`: one base utility per class and its variant count.
#[must_use]
pub fn tailwind_utilities<'a>(classes: impl IntoIterator<Item = &'a str>) -> (Vec<String>, usize) {
    let mut candidates: IndexMap<String, ()> = IndexMap::new();
    let mut variants_stripped = 0;
    for token in classes {
        if token.is_empty() {
            continue;
        }
        let Some(base) = base_utility(token) else {
            continue;
        };
        if base.1 {
            variants_stripped += 1;
        }
        candidates.insert(base.0, ());
    }
    (candidates.into_keys().collect(), variants_stripped)
}

/// `md:hover:bg-slate-50` → `bg-slate-50`; `before:content-['*']` → nothing.
fn base_utility(token: &str) -> Option<(String, bool)> {
    let mut variants = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, character) in token.char_indices() {
        match character {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => {
                variants.push(&token[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    let utility = &token[start..];
    if variants.is_empty() {
        return Some((token.to_owned(), false));
    }
    if variants
        .iter()
        .any(|variant| LAYERLESS_VARIANTS.contains(variant))
    {
        return None;
    }
    if utility.is_empty() || utility.starts_with('[') {
        return None;
    }
    Some((utility.to_owned(), true))
}

/// The Tailwind utilities pasted markup names, with the base utility kept from every variant.
#[must_use]
pub fn tailwind_candidates(nodes: &[Value]) -> (Vec<String>, usize) {
    let mut classes = Vec::new();
    fn visit(node: &Value, classes: &mut Vec<String>) {
        if node.get("type").and_then(Value::as_str) != Some("element") {
            return;
        }
        if let Some(Value::String(class)) = node.get("attrs").and_then(|attrs| attrs.get("class")) {
            classes.extend(class.split_whitespace().map(str::to_owned));
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                visit(child, classes);
            }
        }
    }
    for node in nodes {
        visit(node, &mut classes);
    }
    tailwind_utilities(classes.iter().map(String::as_str))
}
