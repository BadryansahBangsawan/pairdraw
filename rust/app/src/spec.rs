//! The TS CLI's command tree and format table, dumped by `rust/parity/cli-spec.ts` into
//! `spec.json`: command names, descriptions, arguments in declaration order and subcommand order,
//! exactly as citty reads them, so help and parsing match the original.

use std::sync::OnceLock;

use serde_json::Value;

static SPEC: OnceLock<Value> = OnceLock::new();

fn spec() -> &'static Value {
    SPEC.get_or_init(|| {
        // INFALLIBLE: spec.json is generated and checked in; a broken file fails every test.
        serde_json::from_str(include_str!("spec.json")).unwrap_or(Value::Null)
    })
}

/// Commands of the web app's CLI that this app does not have (ADR-002, ADR-004).
const REMOVED: &[&str] = &["agent", "eval", "models"];

/// The root `pairdraw` command.
pub fn root() -> Cmd {
    Cmd(&spec()["commands"])
}

/// The IO format table `pairdraw formats` lists, in registry order.
pub fn formats() -> &'static [Value] {
    spec()["formats"].as_array().map_or(&[], Vec::as_slice)
}

/// The tools `tool list` lists, with their effect, description and argument schema.
pub fn tools() -> &'static [Value] {
    spec()["tools"].as_array().map_or(&[], Vec::as_slice)
}

/// Format ids `listReadableFormats` / `listWritableFormats` return.
pub fn format_ids(kind: &str) -> Vec<&'static str> {
    spec()[kind]
        .as_array()
        .map(|ids| ids.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

#[derive(Clone, Copy)]
pub struct Cmd(pub &'static Value);

/// One declared argument, as citty's `resolveArgs` gives it.
#[derive(Clone, Copy)]
pub struct Arg(pub &'static Value);

impl Cmd {
    pub fn meta_str(self, key: &str) -> Option<&'static str> {
        self.0["meta"][key].as_str()
    }

    pub fn name(self) -> Option<&'static str> {
        self.meta_str("name")
    }

    pub fn runs(self) -> bool {
        self.0["run"].as_bool().unwrap_or(false)
    }

    pub fn args(self) -> Vec<Arg> {
        self.0["args"]
            .as_array()
            .map(|args| args.iter().map(Arg).collect())
            .unwrap_or_default()
    }

    /// `None` when the command declares no `subCommands` at all.
    pub fn subcommands(self) -> Option<Vec<(&'static str, Cmd)>> {
        let subs = self.0["subCommands"].as_array()?;
        let root = std::ptr::eq(self.0, root().0);
        Some(
            subs.iter()
                .map(|sub| (sub["key"].as_str().unwrap_or(""), Cmd(sub)))
                .filter(|(key, _)| !(root && REMOVED.contains(key)))
                .collect(),
        )
    }

    pub fn sub(self, name: &str) -> Option<Cmd> {
        self.subcommands()?
            .into_iter()
            .find(|(key, _)| *key == name)
            .map(|(_, cmd)| cmd)
    }
}

impl Arg {
    pub fn name(self) -> &'static str {
        self.0["name"].as_str().unwrap_or("")
    }

    pub fn kind(self) -> Option<&'static str> {
        self.0["type"].as_str()
    }

    pub fn is_positional(self) -> bool {
        self.kind() == Some("positional")
    }

    pub fn description(self) -> &'static str {
        self.0["description"].as_str().unwrap_or("")
    }

    pub fn value_hint(self) -> Option<&'static str> {
        self.0["valueHint"].as_str()
    }

    pub fn default(self) -> Option<&'static Value> {
        self.0.get("default")
    }

    pub fn required(self) -> Option<&'static Value> {
        self.0.get("required")
    }

    pub fn aliases(self) -> Vec<&'static str> {
        match &self.0["alias"] {
            Value::String(alias) => vec![alias.as_str()],
            Value::Array(aliases) => aliases.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        }
    }
}

/// JS truthiness of a spec value (`arg.default ? ... : ...`).
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `String(value)` of a spec value.
pub fn js_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}
