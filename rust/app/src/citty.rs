//! citty 0.1.6 as `packages/cli/src/index.ts` drives it: mri-style argument parsing, subcommand
//! descent, `renderUsage`, and the CLI's own wrappers that refuse unknown options and extra
//! positionals. Every message and the order the checks run in follow the original.

use indexmap::IndexMap;
use regex::Regex;
use serde_json::Value;

use crate::spec::{self, Arg, Cmd};

/// A parsed option value, as mri's `toVal` stores it.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Bool(bool),
    Str(String),
    List(Vec<Val>),
}

/// What a command's `run` receives: its path and the parsed values.
pub struct Ctx {
    /// The command path below `pairdraw`, such as `["diff", "create"]`.
    pub path: Vec<&'static str>,
    /// `args._`: every positional, the declared ones included.
    pub rest: Vec<String>,
    pub values: IndexMap<String, Val>,
}

impl Ctx {
    fn get(&self, name: &str) -> Option<&Val> {
        self.values
            .get(name)
            .or_else(|| self.values.get(&camel_case(name)))
    }

    /// A string option or positional; a repeated option reads as its last value.
    pub fn str(&self, name: &str) -> Option<String> {
        match self.get(name)? {
            Val::Str(s) => Some(s.clone()),
            Val::Bool(true) => Some(String::new()),
            Val::Bool(false) => None,
            Val::List(items) => items.last().and_then(|last| match last {
                Val::Str(s) => Some(s.clone()),
                _ => None,
            }),
        }
    }

    /// Every value of an option that may be repeated.
    pub fn all(&self, name: &str) -> Vec<String> {
        let one = |value: &Val| match value {
            Val::Str(text) => Some(text.clone()),
            _ => None,
        };
        match self.get(name) {
            Some(Val::List(items)) => items.iter().filter_map(one).collect(),
            Some(value) => one(value)
                .filter(|text| !text.is_empty())
                .into_iter()
                .collect(),
            None => Vec::new(),
        }
    }

    /// JS truthiness of the value.
    pub fn flag(&self, name: &str) -> bool {
        match self.get(name) {
            Some(Val::Bool(b)) => *b,
            Some(Val::Str(s)) => !s.is_empty(),
            Some(Val::List(_)) => true,
            None => false,
        }
    }

    /// A non-empty string value (`if (args.x)`).
    pub fn some(&self, name: &str) -> Option<String> {
        self.str(name).filter(|s| !s.is_empty())
    }
}

pub enum Error {
    /// A `CLIError` with its code.
    Cli(String, &'static str),
    Plain(String),
    /// Not answered in Rust yet (see `Outcome::Decline`).
    Decline(String),
}

impl Error {
    pub fn message(&self) -> &str {
        match self {
            Error::Cli(m, _) | Error::Plain(m) | Error::Decline(m) => m,
        }
    }
}

/// `withStdinValues`: `--flag -` and `--flag -5` fold into `--flag=-` and `--flag=-5`.
pub fn with_stdin_values(argv: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (index, value) in argv.iter().enumerate() {
        let is_value = value == "-" || starts_dash_digit(value);
        if is_value
            && index > 0
            && argv[index - 1].starts_with("--")
            && !argv[index - 1].contains('=')
            && let Some(last) = out.last_mut()
        {
            *last = format!("{}={value}", argv[index - 1]);
            continue;
        }
        out.push(value.clone());
    }
    out
}

fn starts_dash_digit(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next() == Some('-') && chars.next().is_some_and(|c| c.is_ascii_digit())
}

/// mri's numeric test `x = +val, x * 0 === 0`, kept as the original text.
fn is_value_string(arg: Arg) -> bool {
    arg.kind() == Some("string")
}

struct Opts {
    string: Vec<String>,
    boolean: Vec<String>,
    alias: IndexMap<String, Vec<String>>,
    default: IndexMap<String, Value>,
}

fn parse_options(cmd: Cmd) -> Opts {
    let mut opts = Opts {
        string: Vec::new(),
        boolean: Vec::new(),
        alias: IndexMap::new(),
        default: IndexMap::new(),
    };
    for arg in cmd.args() {
        if arg.is_positional() {
            continue;
        }
        if is_value_string(arg) {
            opts.string.push(arg.name().into());
        } else if arg.kind() == Some("boolean") {
            opts.boolean.push(arg.name().into());
        }
        if let Some(default) = arg.default() {
            opts.default.insert(arg.name().into(), default.clone());
        }
        let aliases = arg.aliases();
        if !aliases.is_empty() {
            opts.alias.insert(
                arg.name().into(),
                aliases.iter().map(|a| (*a).to_string()).collect(),
            );
        }
    }
    // mri: every alias maps to the other names of its group.
    let groups: Vec<(String, Vec<String>)> = opts
        .alias
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (key, arr) in groups {
        for (i, name) in arr.iter().enumerate() {
            let mut others: Vec<String> = arr.clone();
            others.push(key.clone());
            others.remove(i);
            opts.alias.insert(name.clone(), others);
        }
    }
    for list in [&mut opts.boolean, &mut opts.string] {
        let mut i = list.len();
        while i > 0 {
            i -= 1;
            if let Some(arr) = opts.alias.get(&list[i]) {
                for name in arr.iter().rev() {
                    list.push(name.clone());
                }
            }
        }
    }
    let defaults: Vec<(String, Value)> = opts
        .default
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (key, value) in defaults {
        let arr = opts.alias.entry(key.clone()).or_default().clone();
        let list = match value {
            Value::String(_) => Some(&mut opts.string),
            Value::Bool(_) => Some(&mut opts.boolean),
            _ => None,
        };
        if let Some(list) = list {
            list.push(key);
            list.extend(arr);
        }
    }
    opts
}

fn to_val(
    out: &mut IndexMap<String, Val>,
    rest: &mut Vec<String>,
    opts: &Opts,
    key: &str,
    val: Option<&str>,
) {
    // `val` is `None` for mri's `true`.
    let next = if opts.string.iter().any(|s| s == key) {
        Val::Str(val.unwrap_or("").to_string())
    } else if let Some(v) = val {
        if opts.boolean.iter().any(|s| s == key) {
            if v == "false" {
                Val::Bool(false)
            } else if v == "true" {
                Val::Bool(true)
            } else {
                rest.push(v.to_string());
                Val::Bool(!v.is_empty())
            }
        } else {
            Val::Str(v.to_string())
        }
    } else {
        Val::Bool(true)
    };
    match out.get_mut(key) {
        None => {
            out.insert(key.to_string(), next);
        }
        Some(Val::List(items)) => items.push(next),
        Some(old) => {
            let first = old.clone();
            *old = Val::List(vec![first, next]);
        }
    }
}

/// mri's `parseRawArgs`, with `rest` as `out._`.
fn parse_raw(args: &[String], opts: &Opts) -> (Vec<String>, IndexMap<String, Val>) {
    let mut out: IndexMap<String, Val> = IndexMap::new();
    let mut rest: Vec<String> = Vec::new();
    let len = args.len();
    let mut i = 0;
    while i < len {
        let arg = &args[i];
        if arg == "--" {
            rest.extend(args[i + 1..].iter().cloned());
            break;
        }
        let units: Vec<u16> = arg.encode_utf16().collect();
        let j = units.iter().take_while(|&&u| u == 45).count();
        if j == 0 {
            rest.push(arg.clone());
        } else if String::from_utf16_lossy(&units[j..units.len().min(j + 3)]) == "no-" {
            let name = String::from_utf16_lossy(&units[j + 3..]);
            out.insert(name, Val::Bool(false));
        } else {
            let mut idx = j + 1;
            while idx < units.len() && units[idx] != 61 {
                idx += 1;
            }
            let name = String::from_utf16_lossy(&units[j..idx.min(units.len())]);
            let attached = if idx < units.len() {
                String::from_utf16_lossy(&units[(idx + 1).min(units.len())..])
            } else {
                String::new()
            };
            let val: Option<String> = if !attached.is_empty() {
                Some(attached)
            } else if i + 1 == len || args[i + 1].starts_with('-') {
                None
            } else {
                i += 1;
                Some(args[i].clone())
            };
            let names: Vec<String> = if j == 2 {
                vec![name]
            } else {
                name.encode_utf16()
                    .map(|u| String::from_utf16_lossy(&[u]))
                    .collect()
            };
            let count = names.len();
            for (k, name) in names.iter().enumerate() {
                let value = if k + 1 < count { None } else { val.as_deref() };
                to_val(&mut out, &mut rest, opts, name, value);
            }
        }
        i += 1;
    }
    for (key, value) in &opts.default {
        if !out.contains_key(key) {
            let v = match value {
                Value::Bool(b) => Val::Bool(*b),
                other => Val::Str(spec::js_string(other)),
            };
            out.insert(key.clone(), v);
        }
    }
    let mut alias = opts.alias.clone();
    let keys: Vec<String> = out.keys().cloned().collect();
    for key in keys {
        let Some(arr) = alias.get_mut(&key) else {
            continue;
        };
        let names = std::mem::take(arr);
        if let Some(value) = out.get(&key).cloned() {
            for name in names {
                out.insert(name, value.clone());
            }
        }
    }
    (rest, out)
}

/// citty's `parseArgs`: options, then positionals and required checks in declaration order.
fn parse_args(raw: &[String], cmd: Cmd) -> Result<(Vec<String>, IndexMap<String, Val>), Error> {
    let opts = parse_options(cmd);
    let (rest, mut values) = parse_raw(raw, &opts);
    let mut positionals = rest.clone().into_iter();
    for arg in cmd.args() {
        if arg.is_positional() {
            if let Some(next) = positionals.next() {
                values.insert(arg.name().into(), Val::Str(next));
            } else if arg.default().is_none() && arg.required() != Some(&Value::Bool(false)) {
                return Err(Error::Cli(
                    format!(
                        "Missing required positional argument: {}",
                        arg.name().to_uppercase()
                    ),
                    "EARG",
                ));
            } else if let Some(default) = arg.default() {
                values.insert(arg.name().into(), Val::Str(spec::js_string(default)));
            }
        } else if arg.required() == Some(&Value::Bool(true))
            && !values.contains_key(arg.name())
            && !values.contains_key(&camel_case(arg.name()))
        {
            return Err(Error::Cli(
                format!("Missing required argument: --{}", arg.name()),
                "EARG",
            ));
        }
    }
    Ok((rest, values))
}

fn camel_case(name: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in name.chars() {
        if c == '-' || c == '_' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// `refuseUnknownOptions`: every option spelling the command declares.
fn declared_options(cmd: Cmd) -> IndexMap<String, bool> {
    let mut options = IndexMap::new();
    for arg in cmd.args() {
        if arg.is_positional() {
            continue;
        }
        let takes_value = arg.kind() != Some("boolean");
        options.insert(format!("--{}", arg.name()), takes_value);
        if !takes_value {
            options.insert(format!("--no-{}", arg.name()), false);
        }
        for alias in arg.aliases() {
            options.insert(format!("-{alias}"), takes_value);
        }
    }
    options
}

fn check_option_token(
    token: &str,
    next: Option<&String>,
    declared: &IndexMap<String, bool>,
) -> Result<bool, Error> {
    let dashes = if token.starts_with("--") { 2 } else { 1 };
    let body = &token[dashes..];
    let equals = body.find('=');
    let name = equals.map_or(body, |e| &body[..e]);
    let reads_next = equals.is_none() && next.is_some_and(|n| !n.starts_with('-'));
    let flags: Vec<String> = if dashes == 2 || name.starts_with("no-") {
        vec![format!("--{name}")]
    } else {
        name.encode_utf16()
            .map(|u| format!("-{}", String::from_utf16_lossy(&[u])))
            .collect()
    };
    for flag in &flags {
        if !declared.contains_key(flag) {
            return Err(Error::Plain(format!("Unknown option: {flag}")));
        }
    }
    Ok(reads_next
        && flags
            .last()
            .is_some_and(|last| declared.get(last) == Some(&true)))
}

const VARIADIC: &[&str] = &["export", "storybook", "check"];

/// Runs the command `raw` reaches, as citty's `runCommand` with the CLI's wrappers.
pub fn run_command<T>(
    root: Cmd,
    raw: &[String],
    leaf: &mut dyn FnMut(Ctx) -> Result<T, Error>,
) -> Result<T, Error> {
    let mut cmd = root;
    let mut raw: Vec<String> = raw.to_vec();
    let mut path: Vec<&'static str> = Vec::new();
    loop {
        let (rest, values) = parse_args(&raw, cmd)?;
        if let Some(subs) = cmd.subcommands().filter(|subs| !subs.is_empty()) {
            let index = raw.iter().position(|arg| !arg.starts_with('-'));
            match index.filter(|&i| !raw[i].is_empty()) {
                Some(i) => {
                    let name = raw[i].clone();
                    let Some((key, sub)) = subs.into_iter().find(|(key, _)| *key == name) else {
                        return Err(Error::Cli(
                            format!("Unknown command `{name}`"),
                            "E_UNKNOWN_COMMAND",
                        ));
                    };
                    path.push(key);
                    cmd = sub;
                    raw = raw[i + 1..].to_vec();
                    continue;
                }
                None if !cmd.runs() => {
                    return Err(Error::Cli("No command specified.".into(), "E_NO_COMMAND"));
                }
                None => {}
            }
        }
        if !cmd.runs() {
            return Err(Error::Plain("command has no run".into()));
        }
        // refuseUnknownOptions wraps refuseExtraPositionals, which wraps run.
        let declared = declared_options(cmd);
        let mut index = 0;
        while index < raw.len() {
            let token = &raw[index];
            if token == "--" {
                break;
            }
            if token.starts_with('-')
                && token != "-"
                && !starts_dash_digit(token)
                && check_option_token(token, raw.get(index + 1), &declared)?
            {
                index += 1;
            }
            index += 1;
        }
        if !VARIADIC.contains(&cmd.name().unwrap_or("")) {
            let declared = cmd.args().iter().filter(|a| a.is_positional()).count();
            let extra: Vec<&String> = rest.iter().skip(declared).collect();
            if !extra.is_empty() {
                let noun = if extra.len() == 1 {
                    "argument"
                } else {
                    "arguments"
                };
                let joined: Vec<&str> = extra.iter().map(|s| s.as_str()).collect();
                return Err(Error::Plain(format!(
                    "Unexpected {noun}: {}",
                    joined.join(" ")
                )));
            }
        }
        return leaf(Ctx { path, rest, values });
    }
}

/// The command whose usage a run reached and its parent (`usageTarget`, `resolveSubCommand`).
pub fn usage_target(root: Cmd, raw: &[String]) -> (Cmd, Option<Cmd>) {
    let mut cmd = root;
    let mut parent = None;
    let mut args: &[String] = raw;
    loop {
        if cmd.subcommands().is_none() {
            return (cmd, parent);
        }
        let Some(index) = args.iter().position(|arg| !arg.starts_with('-')) else {
            return (cmd, parent);
        };
        let Some(next) = cmd.sub(&args[index]) else {
            return (cmd, parent);
        };
        parent = Some(cmd);
        cmd = next;
        args = &args[index + 1..];
    }
}

fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn pad(s: &str, width: usize, start: bool) -> String {
    let fill = " ".repeat(width.saturating_sub(js_len(s)));
    if start {
        format!("{fill}{s}")
    } else {
        format!("{s}{fill}")
    }
}

fn format_line_columns(lines: &[Vec<String>], prefix: &str) -> String {
    let mut widths: Vec<usize> = Vec::new();
    for line in lines {
        for (i, cell) in line.iter().enumerate() {
            if widths.len() <= i {
                widths.push(0);
            }
            widths[i] = widths[i].max(js_len(cell));
        }
    }
    lines
        .iter()
        .map(|line| {
            line.iter()
                .enumerate()
                .map(|(i, cell)| format!("{prefix}{}", pad(cell, widths[i], i == 0)))
                .collect::<Vec<_>>()
                .join("  ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// citty's `renderUsage` without colors (the recording runs with `NO_COLOR=1`).
pub fn render_usage(cmd: Cmd, parent: Option<Cmd>) -> String {
    let parent_name = parent.and_then(Cmd::name);
    let command_name = format!(
        "{}{}",
        parent_name.map(|n| format!("{n} ")).unwrap_or_default(),
        cmd.name().unwrap_or("pairdraw")
    );
    let mut arg_lines: Vec<Vec<String>> = Vec::new();
    let mut pos_lines: Vec<Vec<String>> = Vec::new();
    let mut commands_lines: Vec<Vec<String>> = Vec::new();
    let mut usage_line: Vec<String> = Vec::new();
    for arg in cmd.args() {
        if arg.is_positional() {
            let name = arg.name().to_uppercase();
            let is_required =
                arg.required() != Some(&Value::Bool(false)) && arg.default().is_none();
            let default_hint = match arg.default() {
                Some(d) if spec::truthy(d) => format!("=\"{}\"", spec::js_string(d)),
                _ => String::new(),
            };
            pos_lines.push(vec![
                format!("`{name}{default_hint}`"),
                arg.description().to_string(),
                arg.value_hint()
                    .map(|h| format!("<{h}>"))
                    .unwrap_or_default(),
            ]);
            usage_line.push(if is_required {
                format!("<{name}>")
            } else {
                format!("[{name}]")
            });
        } else {
            let is_required = arg.required() == Some(&Value::Bool(true)) && arg.default().is_none();
            let mut arg_str =
                if arg.kind() == Some("boolean") && arg.default() == Some(&Value::Bool(true)) {
                    let mut names: Vec<String> =
                        arg.aliases().iter().map(|a| format!("--no-{a}")).collect();
                    names.push(format!("--no-{}", arg.name()));
                    names.join(", ")
                } else {
                    let mut names: Vec<String> =
                        arg.aliases().iter().map(|a| format!("-{a}")).collect();
                    names.push(format!("--{}", arg.name()));
                    names.join(", ")
                };
            let default_truthy = arg.default().is_some_and(spec::truthy);
            if arg.kind() == Some("string") && (arg.value_hint().is_some() || default_truthy) {
                if let Some(hint) = arg.value_hint() {
                    arg_str.push_str(&format!("=<{hint}>"));
                } else {
                    let d = arg
                        .default()
                        .filter(|d| spec::truthy(d))
                        .map(spec::js_string)
                        .unwrap_or_default();
                    arg_str.push_str(&format!("=\"{d}\""));
                }
            }
            arg_lines.push(vec![
                format!(
                    "`{arg_str}{}`",
                    if is_required { " (required)" } else { "" }
                ),
                arg.description().to_string(),
            ]);
            if is_required {
                usage_line.push(arg_str);
            }
        }
    }
    if let Some(subs) = cmd.subcommands() {
        let mut names = Vec::new();
        for (name, sub) in subs {
            commands_lines.push(vec![
                format!("`{name}`"),
                sub.meta_str("description").unwrap_or("").to_string(),
            ]);
            names.push(name);
        }
        usage_line.push(names.join("|"));
    }
    let version = cmd
        .meta_str("version")
        .or_else(|| parent.and_then(|p| p.meta_str("version")));
    let mut lines: Vec<String> = vec![
        format!(
            "{} ({}{})",
            cmd.meta_str("description").unwrap_or("undefined"),
            command_name,
            version.map(|v| format!(" v{v}")).unwrap_or_default()
        ),
        String::new(),
    ];
    let has_options = !arg_lines.is_empty() || !pos_lines.is_empty();
    lines.push(format!(
        "USAGE `{command_name}{} {}`",
        if has_options { " [OPTIONS]" } else { "" },
        usage_line.join(" ")
    ));
    lines.push(String::new());
    if !pos_lines.is_empty() {
        lines.push("ARGUMENTS".into());
        lines.push(String::new());
        lines.push(format_line_columns(&pos_lines, "  "));
        lines.push(String::new());
    }
    if !arg_lines.is_empty() {
        lines.push("OPTIONS".into());
        lines.push(String::new());
        lines.push(format_line_columns(&arg_lines, "  "));
        lines.push(String::new());
    }
    if !commands_lines.is_empty() {
        lines.push("COMMANDS".into());
        lines.push(String::new());
        lines.push(format_line_columns(&commands_lines, "  "));
        lines.push(String::new());
        lines.push(format!(
            "Use `{command_name} <command> --help` for more information about a command."
        ));
    }
    lines.join("\n")
}

/// consola's `characterFormat` without colors: backticks dropped, `_x_` between spaces collapsed.
fn character_format(text: &str) -> String {
    static TICKS: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static UNDERSCORE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let ticks = TICKS.get_or_init(|| Regex::new("`([^`]+)`").unwrap_or_else(|_| unreachable!()));
    let under = UNDERSCORE
        .get_or_init(|| Regex::new(r"\s+_([^_]+)_\s+").unwrap_or_else(|_| unreachable!()));
    let text = ticks.replace_all(text, "$1");
    under.replace_all(&text, " $1 ").into_owned()
}

/// What `consola.log(message)` writes with the fancy reporter and no colors.
pub fn consola_log(message: &str) -> String {
    let (first, rest) = match message.split_once('\n') {
        Some((first, rest)) => (first, Some(rest)),
        None => (message, None),
    };
    let mut line = character_format(first);
    line.push_str(&character_format(
        &rest.map(|r| format!("\n{r}")).unwrap_or_default(),
    ));
    line.push('\n');
    line
}
