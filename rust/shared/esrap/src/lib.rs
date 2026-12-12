//! esrap 2.3.13's printer (`src/{index,context}.js`, `src/languages/{ts,tsx}/index.js`) for the
//! ESTree/TSESTree shape `rust/shared/emit` builds: `print(node, language, options)` returns the
//! code `print(node, tsx({ quotes: 'double' }), { indent: '  ' })` and `print(node, ts(), { indent:
//! '  ' })` return in TypeScript.
//!
//! Options the app uses are ported (`indent`, `quotes`); source maps, comments and locations are
//! left out: the usage map in `rust/target/lanes/lane-M1-D.md` shows every call site passes only
//! `indent: '  '` and the `ts()` / `tsx({ quotes: 'double' })` language, and none sets
//! `sourceMap*` or `comments`. ASTs carry no `loc`, so no Location command can arise.

pub mod context;
pub mod languages;

pub use context::Context;

use serde_json::Value;

/// Which language's visitors to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Ts,
    Tsx,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quotes {
    Single,
    Double,
}

pub struct Options {
    pub indent: String,
    pub quotes: Quotes,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            indent: "\t".into(),
            quotes: Quotes::Single,
        }
    }
}

/// `print(node, visitors, opts)`: the code, or the `Error` the printer throws.
pub fn print(node: &Value, language: Language, options: &Options) -> Result<String, String> {
    let mut context = Context::new(options);
    context.language = language;
    context.visit(node);
    if let Some(error) = context.error() {
        return Err(error);
    }
    run_commands(&context.commands, options)
}

pub fn visit(context: &mut Context<'_>, node: &Value) {
    if node.is_null() {
        context.fail("TypeError: Cannot read properties of null (reading 'type')".into());
        return;
    }
    if node.get("$undefined") == Some(&Value::Bool(true)) {
        context.fail("TypeError: Cannot read properties of undefined (reading 'type')".into());
        return;
    }
    let Some(kind) = node.get("type").and_then(Value::as_str) else {
        // `node.type` is not a string: `.includes` on it throws, as esrap's message does.
        let value = node.get("type");
        let kind = match value {
            Some(Value::Number(_))
            | Some(Value::Bool(_))
            | Some(Value::Array(_))
            | Some(Value::Object(_)) => "node.type.includes is not a function".to_string(),
            _ => "Cannot read properties of undefined (reading 'includes')".to_string(),
        };
        context.fail(format!("TypeError: {kind}"));
        return;
    };
    match context.language {
        Language::Tsx if languages::tsx::has(kind) => languages::tsx::visit(context, kind, node),
        _ if languages::ts::has(kind) => languages::ts::visit(context, kind, node),
        _ => not_implemented(context, node),
    }
}

fn not_implemented(context: &mut Context<'_>, node: &Value) {
    let kind = node
        .get("type")
        .map(|value| match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .unwrap_or_else(|| "undefined".into());
    let mut message = format!("Not implemented: {kind}");
    if kind.contains("TS") {
        message.push_str(" (consider using 'esrap/languages/ts')");
    }
    if kind.contains("JSX") {
        message.push_str(" (consider using 'esrap/languages/tsx')");
    }
    context.fail(message);
}

#[cold]
fn run_commands(commands: &context::Commands, options: &Options) -> Result<String, String> {
    let mut code = String::new();
    let mut current_newline = String::from("\n");
    let indent_str = options.indent.clone();
    let mut needs_newline = false;
    let mut needs_margin = false;
    let mut needs_space = false;

    fn append(code: &mut String, text: &str) {
        code.push_str(text);
    }

    fn run(
        commands: &[context::Command],
        code: &mut String,
        current_newline: &mut String,
        indent_str: &str,
        needs_newline: &mut bool,
        needs_margin: &mut bool,
        needs_space: &mut bool,
    ) {
        for command in commands {
            match command {
                context::Command::Nested(inner) => run(
                    &inner.borrow(),
                    code,
                    current_newline,
                    indent_str,
                    needs_newline,
                    needs_margin,
                    needs_space,
                ),
                context::Command::Newline => *needs_newline = true,
                context::Command::Margin => *needs_margin = true,
                context::Command::Space => *needs_space = true,
                context::Command::Indent => current_newline.push_str(indent_str),
                context::Command::Dedent => {
                    if current_newline.len() >= indent_str.len() {
                        let length = current_newline.len() - indent_str.len();
                        current_newline.truncate(length);
                    } else {
                        current_newline.clear();
                    }
                }
                context::Command::Text(text) => {
                    if *needs_newline {
                        if *needs_margin {
                            append(code, "\n");
                        }
                        append(code, current_newline);
                    } else if *needs_space {
                        append(code, " ");
                    }
                    *needs_margin = false;
                    *needs_newline = false;
                    *needs_space = false;
                    append(code, text);
                }
            }
        }
    }

    let borrowed = commands.borrow();
    run(
        &borrowed,
        &mut code,
        &mut current_newline,
        &indent_str,
        &mut needs_newline,
        &mut needs_margin,
        &mut needs_space,
    );
    Ok(code)
}
