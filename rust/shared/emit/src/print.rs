//! `printJSX` (`packages/emit/src/jsx.ts:124`): esrap 2.3.13's `print(node, tsx({quotes: 'double'}),
//! {indent: '  '})` for the nodes the design export builds, as plain Rust over `serde_json::Value`.
//!
//! The command list and the run loop are `esrap/src/context.js` and `esrap/src/index.js`; the
//! visitors are those of `esrap/src/languages/tsx` and `languages/ts` for JSX nodes, literals,
//! identifiers, members, calls, objects, arrays and unary signs. Nodes carry no locations or
//! comments, so none of that machinery is here. Any other node type is
//! `Error: Not implemented: <type>`, as esrap says.

use serde_json::Value;

use crate::js;

const INDENT: &str = "  ";
/// `sequence`'s width limit before a list breaks onto lines.
const WIDTH: usize = 60;

enum Command {
    Margin,
    Newline,
    Indent,
    Dedent,
    /// A call's separator slot, filled once its arguments are known.
    Join,
    Text(String),
    Nested(Vec<Command>),
}

/// `Context` of esrap: a command list that knows whether it holds a line break.
#[derive(Default)]
struct Context {
    commands: Vec<Command>,
    has_newline: bool,
    multiline: bool,
}

impl Context {
    fn write(&mut self, content: &str) {
        self.commands.push(Command::Text(content.to_owned()));
        if self.has_newline {
            self.multiline = true;
        }
    }

    fn newline(&mut self) {
        self.has_newline = true;
        self.commands.push(Command::Newline);
    }

    fn append(&mut self, other: Context) {
        if self.has_newline || other.multiline {
            self.multiline = true;
        }
        self.commands.push(Command::Nested(other.commands));
    }

    fn measure(&self) -> usize {
        measure(&self.commands)
    }
}

/// `measure`: the length in UTF-16 units of the text in `commands`.
fn measure(commands: &[Command]) -> usize {
    commands
        .iter()
        .map(|command| match command {
            Command::Text(text) => text.encode_utf16().count(),
            Command::Nested(inner) => measure(inner),
            _ => 0,
        })
        .sum()
}

type R = Result<(), String>;

fn type_of(node: &Value) -> &str {
    node.get("type").and_then(Value::as_str).unwrap_or("")
}

fn get<'a>(node: &'a Value, key: &str) -> &'a Value {
    node.get(key).unwrap_or(&Value::Null)
}

fn items<'a>(node: &'a Value, key: &str) -> &'a [Value] {
    node.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn text_of(node: &Value, key: &str) -> String {
    node.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// `quote(string, '"')`.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn visit(node: &Value, context: &mut Context) -> R {
    match type_of(node) {
        "JSXElement" => {
            visit(get(node, "openingElement"), context)?;
            let children = items(node, "children");
            if !children.is_empty() {
                context.commands.push(Command::Indent);
            }
            for child in children {
                visit(child, context)?;
            }
            if !children.is_empty() {
                context.commands.push(Command::Dedent);
            }
            if let Some(closing) = node.get("closingElement").filter(|v| !v.is_null()) {
                visit(closing, context)?;
            }
        }
        "JSXOpeningElement" => {
            context.write("<");
            visit(get(node, "name"), context)?;
            for attribute in items(node, "attributes") {
                context.write(" ");
                visit(attribute, context)?;
            }
            if node.get("selfClosing").and_then(Value::as_bool) == Some(true) {
                context.write(" /");
            }
            context.write(">");
        }
        "JSXClosingElement" => {
            context.write("</");
            visit(get(node, "name"), context)?;
            context.write(">");
        }
        "JSXNamespacedName" => {
            visit(get(node, "namespace"), context)?;
            context.write(":");
            visit(get(node, "name"), context)?;
        }
        "JSXIdentifier" | "Identifier" => context.write(&text_of(node, "name")),
        "JSXMemberExpression" => {
            visit(get(node, "object"), context)?;
            context.write(".");
            visit(get(node, "property"), context)?;
        }
        "JSXText" => {
            // `node.raw ?? node.value`.
            let key = if node.get("raw").is_some_and(|v| !v.is_null()) {
                "raw"
            } else {
                "value"
            };
            context.write(&text_of(node, key));
        }
        "JSXAttribute" => {
            visit(get(node, "name"), context)?;
            if let Some(value) = node.get("value").filter(|v| !v.is_null()) {
                context.write("=");
                visit(value, context)?;
            }
        }
        "JSXEmptyExpression" => {}
        "JSXFragment" => {
            visit(get(node, "openingFragment"), context)?;
            let children = items(node, "children");
            if !children.is_empty() {
                context.commands.push(Command::Indent);
            }
            for child in children {
                visit(child, context)?;
            }
            if !children.is_empty() {
                context.commands.push(Command::Dedent);
            }
            visit(get(node, "closingFragment"), context)?;
        }
        "JSXOpeningFragment" => context.write("<>"),
        "JSXClosingFragment" => context.write("</>"),
        "JSXExpressionContainer" => {
            context.write("{");
            visit(get(node, "expression"), context)?;
            context.write("}");
        }
        "JSXSpreadChild" => {
            context.write("{...");
            visit(get(node, "expression"), context)?;
            context.write("}");
        }
        "JSXSpreadAttribute" => {
            context.write("{...");
            visit(get(node, "argument"), context)?;
            context.write("}");
        }
        "Literal" => literal(node, context),
        "MemberExpression" => {
            // `EXPRESSIONS_PRECEDENCE[object.type] < MemberExpression (19)`.
            let wrap = precedence(get(node, "object")) < 19;
            maybe_wrap(get(node, "object"), wrap, context)?;
            let optional = node.get("optional").and_then(Value::as_bool) == Some(true);
            if node.get("computed").and_then(Value::as_bool) == Some(true) {
                if optional {
                    context.write("?.");
                }
                context.write("[");
                visit(get(node, "property"), context)?;
                context.write("]");
            } else {
                context.write(if optional { "?." } else { "." });
                visit(get(node, "property"), context)?;
            }
        }
        "ObjectExpression" => {
            context.write("{");
            sequence(context, items(node, "properties"), true)?;
            context.write("}");
        }
        "ArrayExpression" => {
            context.write("[");
            sequence(context, items(node, "elements"), false)?;
            context.write("]");
        }
        "Property" => property(node, context)?,
        "CallExpression" => call(node, context)?,
        "UnaryExpression" => {
            let operator = text_of(node, "operator");
            context.write(&operator);
            let argument = get(node, "argument");
            // A word operator is spaced, and a sign before the same sign is, or it would read as `--`.
            let doubled = (operator == "+" || operator == "-")
                && type_of(argument) == "UnaryExpression"
                && text_of(argument, "operator") == operator;
            if operator.chars().count() > 1 || doubled {
                context.write(" ");
            }
            maybe_wrap(argument, precedence(argument) < 15, context)?;
        }
        other => return Err(format!("Error: Not implemented: {other}")),
    }
    Ok(())
}

/// `EXPRESSIONS_PRECEDENCE` for the expressions the builders make.
fn precedence(node: &Value) -> u8 {
    match type_of(node) {
        "JSXFragment" | "JSXElement" | "ArrayExpression" | "Identifier" => 20,
        "MemberExpression" | "CallExpression" => 19,
        "Literal" => 18,
        "ObjectExpression" => 17,
        "UnaryExpression" => 15,
        _ => 20,
    }
}

fn maybe_wrap(node: &Value, wrap: bool, context: &mut Context) -> R {
    if wrap {
        context.write("(");
        visit(node, context)?;
        context.write(")");
        Ok(())
    } else {
        visit(node, context)
    }
}

fn literal(node: &Value, context: &mut Context) {
    let raw = node
        .get("raw")
        .and_then(Value::as_str)
        .filter(|r| !r.is_empty());
    let text = match (raw, node.get("value")) {
        (Some(raw), _) => raw.to_owned(),
        (None, Some(Value::String(value))) => quote(value),
        (None, Some(Value::Number(number))) => {
            js::number_to_string(js::as_number(&Value::Number(number.clone())).unwrap_or(f64::NAN))
        }
        (None, Some(Value::Bool(flag))) => flag.to_string(),
        (None, _) => "null".to_owned(),
    };
    context.write(&text);
}

fn property(node: &Value, context: &mut Context) -> R {
    let value = get(node, "value");
    let key = get(node, "key");
    let computed = node.get("computed").and_then(Value::as_bool) == Some(true);
    let shorthand = !computed
        && text_of(node, "kind") == "init"
        && type_of(key) == "Identifier"
        && type_of(value) == "Identifier"
        && text_of(key, "name") == text_of(value, "name");
    if shorthand {
        return visit(value, context);
    }
    if computed {
        context.write("[");
    }
    visit(key, context)?;
    if computed {
        context.write("]");
    }
    context.write(": ");
    visit(value, context)
}

fn call(node: &Value, context: &mut Context) -> R {
    let callee = get(node, "callee");
    maybe_wrap(callee, precedence(callee) < 19, context)?;
    if node.get("optional").and_then(Value::as_bool) == Some(true) {
        context.write("?.");
    }
    // `child` holds the arguments but the last, `last` the last one: a multiline last argument
    // does not force the others onto their own lines.
    let mut child = Context::default();
    let mut last = Context::default();
    let arguments = items(node, "arguments");
    for (index, argument) in arguments.iter().enumerate() {
        let is_last = index + 1 == arguments.len();
        let target = if is_last { &mut last } else { &mut child };
        visit(argument, target)?;
        if !is_last {
            target.write(",");
            target.commands.push(Command::Join);
        }
    }
    let stacked = child.multiline;
    let join = if stacked {
        Command::Newline
    } else {
        Command::Text(" ".to_owned())
    };
    for command in &mut child.commands {
        if matches!(command, Command::Join) {
            *command = match &join {
                Command::Newline => Command::Newline,
                _ => Command::Text(" ".to_owned()),
            };
        }
    }
    context.write("(");
    if stacked {
        context.commands.push(Command::Indent);
        context.newline();
    }
    let multiline = child.multiline || last.multiline;
    context.append(child);
    context.append(last);
    if multiline {
        context.multiline = true;
    }
    if stacked {
        context.commands.push(Command::Dedent);
        context.newline();
    }
    context.write(")");
    Ok(())
}

/// `sequence(context, nodes, until, pad)` without comments or locations.
fn sequence(context: &mut Context, nodes: &[Value], pad: bool) -> R {
    let mut multiline = false;
    let mut length: isize = -1;
    let mut multiline_nodes = Vec::new();
    let mut children = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        let mut child = Context::default();
        if !node.is_null() {
            visit(node, &mut child)?;
        }
        multiline_nodes.push(child.multiline);
        if index + 1 < nodes.len() || node.is_null() {
            child.write(",");
        }
        length += isize::try_from(child.measure()).unwrap_or(isize::MAX) + 1;
        multiline = multiline || child.multiline;
        children.push(child);
    }
    multiline = multiline || length > WIDTH as isize;
    if multiline {
        context.commands.push(Command::Indent);
        context.newline();
    } else if pad && length > 0 {
        context.write(" ");
    }
    let mut first = true;
    for (index, child) in children.into_iter().enumerate() {
        if !first {
            if multiline_nodes[index - 1]
                && multiline_nodes[index]
                && (!has_object_or_array_value(&nodes[index - 1])
                    || !has_object_or_array_value(&nodes[index]))
            {
                context.commands.push(Command::Margin);
            }
            if !nodes[index].is_null() {
                if multiline {
                    context.newline();
                } else {
                    context.write(" ");
                }
            }
        }
        context.append(child);
        first = false;
    }
    if multiline {
        context.commands.push(Command::Dedent);
        context.newline();
    } else if pad && length > 0 {
        context.write(" ");
    }
    Ok(())
}

fn has_object_or_array_value(node: &Value) -> bool {
    type_of(node) == "Property"
        && matches!(
            type_of(get(node, "value")),
            "ObjectExpression" | "ArrayExpression"
        )
}

/// `print(node, tsx({quotes: 'double'}), {indent: '  '}).code`.
///
/// # Errors
/// `Error: Not implemented: <type>` for a node this printer does not know.
pub fn print_jsx(node: &Value) -> Result<String, String> {
    let mut context = Context::default();
    visit(node, &mut context)?;
    let mut code = String::new();
    let mut state = Run {
        newline: String::from("\n"),
        needs_newline: false,
        needs_margin: false,
    };
    run(&context.commands, &mut code, &mut state);
    Ok(code)
}

struct Run {
    newline: String,
    needs_newline: bool,
    needs_margin: bool,
}

fn run(commands: &[Command], code: &mut String, state: &mut Run) {
    for command in commands {
        match command {
            Command::Nested(inner) => run(inner, code, state),
            Command::Newline => state.needs_newline = true,
            Command::Margin => state.needs_margin = true,
            Command::Join => {}
            Command::Indent => state.newline.push_str(INDENT),
            Command::Dedent => {
                let keep = state.newline.len() - INDENT.len();
                state.newline.truncate(keep);
            }
            Command::Text(text) => {
                if state.needs_newline {
                    if state.needs_margin {
                        code.push('\n');
                    }
                    code.push_str(&state.newline);
                }
                state.needs_margin = false;
                state.needs_newline = false;
                code.push_str(text);
            }
        }
    }
}
