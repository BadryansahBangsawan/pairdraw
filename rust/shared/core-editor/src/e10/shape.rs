//! A tool's input schema (`tools/schema.ts`): the schema as data, so one definition gives the
//! Valibot schema that checks a call, the parts the argument errors read (`schemaParts`), and the
//! description the registry publishes. `parse_tool_args` is `parseToolArgs` and its formatting.

use js_value::{JsValue, ops, units};
use valibot::{Action, Issue, Item, Schema};

use crate::R;
use crate::e8::value::{V, obj, s};

/// A schema of the shapes the tools use, as Valibot builds it.
#[derive(Clone, Debug)]
pub enum S {
    /// `v.strictObject(entries)`.
    Strict(Vec<(&'static str, S)>),
    /// `v.object(entries)`: other keys are dropped without an error.
    Obj(Vec<(&'static str, S)>),
    /// `v.array(item)`.
    Arr(Box<S>),
    /// `v.optional(wrapped)`.
    Opt(Box<S>),
    /// `v.optional(wrapped, default)`.
    OptDefault(Box<S>, JsValue),
    /// `v.nullable(wrapped)`.
    Nullable(Box<S>),
    Str,
    Num,
    Bool,
    /// `v.picklist(options)` of strings.
    Pick(Vec<&'static str>),
    /// `v.literal(text)`.
    Lit(&'static str),
    /// `v.unknown()`.
    Unknown,
    Union(Vec<S>),
    /// `v.variant(key, options)`.
    Variant(&'static str, Vec<S>),
    /// `v.record(v.string(), value)`.
    Dict(Box<S>),
    /// `v.objectWithRest({}, value)`.
    ObjectWithRest(Box<S>),
    /// `v.lazy` over the recursive `VariableData` of `figma-api/reactions.ts`.
    VariableData,
    /// `v.pipe(first, ...items)`.
    Pipe(Box<S>, Vec<Item2>),
}

/// One step of a pipe after its first schema.
#[derive(Clone, Debug)]
pub enum Item2 {
    Act(Act),
    Schema(S),
}

/// The pipe actions the tools use.
#[derive(Clone, Debug)]
pub enum Act {
    Desc(String),
    MinLen(f64),
    /// `v.nonEmpty()`.
    NonEmpty,
    MaxLen(f64),
    MinVal(f64),
    MaxVal(f64),
    Integer,
    /// `v.regex(/\S/, message)`: a string with a non-space character.
    NonBlank(&'static str),
    /// `v.transform(Number)`.
    ToNumber,
    /// `v.minEntries(n)`.
    MinEntries(f64),
}

pub fn pipe(first: S, items: Vec<Item2>) -> S {
    S::Pipe(Box::new(first), items)
}

pub fn desc(text: &str) -> Item2 {
    Item2::Act(Act::Desc(text.to_owned()))
}

pub fn act(a: Act) -> Item2 {
    Item2::Act(a)
}

/// `v.pipe(first, v.description(text))`.
pub fn described(first: S, text: &str) -> S {
    pipe(first, vec![desc(text)])
}

pub fn opt(inner: S) -> S {
    S::Opt(Box::new(inner))
}

/// `v.optional(inner, default)`.
pub fn opt_default(inner: S, default: f64) -> S {
    S::OptDefault(Box::new(inner), JsValue::Number(default))
}

/// `v.optional(inner, value)`.
pub fn opt_default_value(inner: S, default: JsValue) -> S {
    S::OptDefault(Box::new(inner), default)
}

/// `v.optional(inner, 'text')`.
pub fn opt_default_text(inner: S, default: &str) -> S {
    S::OptDefault(
        Box::new(inner),
        JsValue::String(default.encode_utf16().collect()),
    )
}

pub fn nullable(inner: S) -> S {
    S::Nullable(Box::new(inner))
}

/// `lengthShorthandInput(text)`: a length, or CSS shorthand for it.
pub fn length_shorthand(text: &str) -> S {
    S::Union(vec![
        pipe(
            S::Num,
            vec![
                act(Act::MinVal(0.0)),
                act(Act::MaxVal(f64::MAX)),
                desc(text),
            ],
        ),
        pipe(S::Str, vec![desc(text)]),
    ])
}

pub fn arr(item: S) -> S {
    S::Arr(Box::new(item))
}

/// `v.pipe(v.array(v.string()), v.minLength(1), v.description(text))`.
pub fn string_list(text: &str) -> S {
    pipe(arr(S::Str), vec![act(Act::MinLen(1.0)), desc(text)])
}

/// `toolNumber(schema)` where `schema` is `v.pipe(v.number(), ...acts)` (`v.number()` alone when
/// `acts` is empty).
pub fn tool_number(acts: Vec<Item2>) -> S {
    let schema = if acts.is_empty() {
        S::Num
    } else {
        pipe(S::Num, acts.clone())
    };
    let text = acts
        .iter()
        .rev()
        .find_map(|item| match item {
            Item2::Act(Act::Desc(text)) => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "Numeric value".to_owned());
    let finite = |schema: S| {
        pipe(
            schema,
            vec![act(Act::MinVal(-f64::MAX)), act(Act::MaxVal(f64::MAX))],
        )
    };
    S::Union(vec![
        finite(schema.clone()),
        pipe(
            S::Str,
            vec![
                act(Act::NonBlank("Expected a nonblank numeric string")),
                desc(&text),
                act(Act::ToNumber),
                Item2::Schema(finite(schema)),
            ],
        ),
    ])
}

/// `v.strictObject({})`.
pub fn empty() -> S {
    S::Strict(Vec::new())
}

fn action(a: &Act) -> Action {
    match a {
        Act::Desc(text) => valibot::description(text),
        Act::MinLen(n) => valibot::min_length(*n),
        Act::NonEmpty => valibot::non_empty(),
        Act::MaxLen(n) => valibot::max_length(*n),
        Act::MinVal(n) => valibot::min_value(*n),
        Act::MaxVal(n) => valibot::max_value(*n),
        Act::Integer => valibot::integer(),
        Act::NonBlank(message) => valibot::check(|input| match input {
            JsValue::String(text) => text.iter().any(|u| !is_space(*u)),
            _ => false,
        })
        .message(message),
        Act::ToNumber => valibot::transform(|input| match input {
            JsValue::String(text) => JsValue::Number(ops::string_to_number(&text)),
            other => other,
        }),
        Act::MinEntries(n) => valibot::min_entries(*n),
    }
}

/// `variableDataSchema` (`figma-api/reactions.ts`): Figma's plugin `VariableData`, a literal, an
/// alias, or an expression tree.
fn variable_data() -> valibot::Schema {
    let text = move |value: &str| valibot::literal(JsValue::String(value.encode_utf16().collect()));
    let object = move |kind: &str, extra: Vec<(&'static str, valibot::Schema)>| {
        let mut entries = vec![("kind", text(kind))];
        entries.extend(extra);
        valibot::strict_object(entries)
    };
    valibot::lazy(move |_| {
        valibot::variant(
            "kind",
            vec![
                object("boolean", vec![("value", valibot::boolean())]),
                object("number", vec![("value", valibot::number())]),
                object("string", vec![("value", valibot::string())]),
                object(
                    "color",
                    vec![(
                        "value",
                        valibot::strict_object([
                            ("r", unit()),
                            ("g", unit()),
                            ("b", unit()),
                            ("a", valibot::optional(unit())),
                        ]),
                    )],
                ),
                object("alias", vec![("variableId", valibot::string())]),
                object(
                    "expression",
                    vec![
                        (
                            "fn",
                            valibot::picklist_str(EXPRESSION_FUNCTIONS.iter().copied()),
                        ),
                        ("args", valibot::array(variable_data())),
                    ],
                ),
            ],
        )
    })
}

/// A color channel: `v.pipe(v.number(), v.minValue(0), v.maxValue(1))`.
fn unit() -> valibot::Schema {
    valibot::pipe(
        valibot::number(),
        [
            Item::Action(valibot::min_value(0.0)),
            Item::Action(valibot::max_value(1.0)),
        ],
    )
}

/// `expressionFunctionSchema`'s options.
const EXPRESSION_FUNCTIONS: [&str; 21] = [
    "ADDITION",
    "SUBTRACTION",
    "RESOLVE_VARIANT",
    "MULTIPLY",
    "DIVIDE",
    "EQUALS",
    "NOT_EQUAL",
    "LESS_THAN",
    "LESS_THAN_OR_EQUAL",
    "GREATER_THAN",
    "GREATER_THAN_OR_EQUAL",
    "AND",
    "OR",
    "NOT",
    "STRINGIFY",
    "TERNARY",
    "VAR_MODE_LOOKUP",
    "NEGATE",
    "IS_TRUTHY",
    "KEYFRAME",
    "COMPOSE_COLOR",
];

/// `\s` of a JavaScript regex, for one UTF-16 unit.
fn is_space(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(ops::is_js_space)
}

impl S {
    /// The Valibot schema that checks a value.
    pub fn schema(&self) -> Schema {
        match self {
            S::Strict(entries) => {
                valibot::strict_object(entries.iter().map(|(key, s)| (*key, s.schema())))
            }
            S::Obj(entries) => valibot::object(entries.iter().map(|(key, s)| (*key, s.schema()))),
            S::Arr(item) => valibot::array(item.schema()),
            S::Opt(wrapped) => valibot::optional(wrapped.schema()),
            S::OptDefault(wrapped, default) => {
                valibot::optional_with(wrapped.schema(), default.clone())
            }
            S::Nullable(wrapped) => valibot::nullable(wrapped.schema()),
            S::Str => valibot::string(),
            S::Num => valibot::number(),
            S::Bool => valibot::boolean(),
            S::Pick(options) => valibot::picklist_str(options.iter().copied()),
            S::Lit(text) => valibot::literal(JsValue::String(text.encode_utf16().collect())),
            S::Unknown => valibot::unknown(),
            S::Union(options) => valibot::union(options.iter().map(S::schema)),
            S::Variant(key, options) => valibot::variant(key, options.iter().map(S::schema)),
            S::Dict(value) | S::ObjectWithRest(value) => {
                valibot::record(valibot::string(), value.schema())
            }
            S::VariableData => variable_data(),
            S::Pipe(first, items) => valibot::pipe(
                first.schema(),
                items.iter().map(|item| match item {
                    Item2::Act(a) => Item::Action(action(a)),
                    Item2::Schema(s) => Item::Schema(s.schema()),
                }),
            ),
        }
    }

    /// The schema a pipe copies its properties from.
    fn head(&self) -> &S {
        match self {
            S::Pipe(first, _) => first.head(),
            other => other,
        }
    }

    fn entries(&self) -> Option<&[(&'static str, S)]> {
        match self.head() {
            S::Strict(entries) | S::Obj(entries) => Some(entries),
            _ => None,
        }
    }

    fn item(&self) -> Option<&S> {
        match self.head() {
            S::Arr(item) => Some(item),
            _ => None,
        }
    }

    fn wrapped(&self) -> Option<&S> {
        match self.head() {
            S::Opt(wrapped) | S::OptDefault(wrapped, _) | S::Nullable(wrapped) => Some(wrapped),
            _ => None,
        }
    }

    /// A union's schemas, or a picklist's values (as `None` here; see `values`).
    fn branches(&self) -> Option<&[S]> {
        match self.head() {
            S::Union(options) | S::Variant(_, options) => Some(options),
            _ => None,
        }
    }

    fn values(&self) -> Option<&[&'static str]> {
        match self.head() {
            S::Pick(options) => Some(options),
            _ => None,
        }
    }

    /// `describeSchema` of the driver: what the registry and the argument errors read from it.
    pub fn describe(&self) -> V {
        let schema = self.schema();
        let mut fields = if matches!(self.head(), S::ObjectWithRest(_)) {
            vec![
                ("type", s("object_with_rest")),
                ("expects", s(&schema.expects())),
                ("entries", V::Obj(Vec::new())),
            ]
        } else {
            vec![
                ("type", s(schema.type_name())),
                ("expects", s(&schema.expects())),
            ]
        };
        if !matches!(self.head(), S::ObjectWithRest(_))
            && let Some(entries) = self.entries()
        {
            fields.push((
                "entries",
                V::Obj(
                    entries
                        .iter()
                        .map(|(key, entry)| (units(key), entry.describe()))
                        .collect(),
                ),
            ));
        }
        if let Some(item) = self.item() {
            fields.push(("item", item.describe()));
        }
        if let Some(wrapped) = self.wrapped() {
            fields.push(("wrapped", wrapped.describe()));
        }
        if let Some(branches) = self.branches() {
            fields.push((
                "options",
                V::Arr(branches.iter().map(S::describe).collect()),
            ));
        }
        if let Some(values) = self.values() {
            fields.push(("options", V::Arr(values.iter().map(|v| s(v)).collect())));
        }
        if let S::Pipe(_, items) = self {
            fields.push(("pipe", V::Arr(items.iter().map(describe_item).collect())));
        }
        obj(fields)
    }
}

fn describe_item(item: &Item2) -> V {
    let action = |kind: &str, type_: &str, requirement: Option<V>| {
        let mut fields = vec![("type", s(type_)), ("kind", s(kind))];
        if let Some(requirement) = requirement {
            fields.push(("requirement", requirement));
        }
        obj(fields)
    };
    match item {
        Item2::Schema(schema) => {
            let mut described = schema.describe();
            if let V::Obj(fields) = &mut described {
                // A schema in a pipe has `kind: 'schema'` as well.
                fields.push((units("kind"), s("schema")));
            }
            described
        }
        Item2::Act(Act::Desc(text)) => {
            obj(vec![("type", s("description")), ("description", s(text))])
        }
        Item2::Act(Act::MinLen(n)) => action("validation", "min_length", Some(V::Num(*n))),
        Item2::Act(Act::NonEmpty) => action("validation", "non_empty", None),
        Item2::Act(Act::MaxLen(n)) => action("validation", "max_length", Some(V::Num(*n))),
        Item2::Act(Act::MinVal(n)) => action("validation", "min_value", Some(V::Num(*n))),
        Item2::Act(Act::MaxVal(n)) => action("validation", "max_value", Some(V::Num(*n))),
        Item2::Act(Act::Integer) => action("validation", "integer", None),
        Item2::Act(Act::NonBlank(_)) => action("validation", "regex", Some(s("\\S"))),
        Item2::Act(Act::ToNumber) => action("transformation", "transform", None),
        Item2::Act(Act::MinEntries(n)) => action("validation", "min_entries", Some(V::Num(*n))),
    }
}

/// A path key: an object key or an array index.
#[derive(Clone, Debug)]
enum Key {
    Name(String),
    Index(f64),
}

fn issue_keys(issue: &Issue) -> Vec<Key> {
    let mut keys = Vec::new();
    for item in issue.path.iter().flatten() {
        match &item.key {
            JsValue::String(text) => keys.push(Key::Name(String::from_utf16_lossy(text))),
            JsValue::Number(n) => keys.push(Key::Index(*n)),
            _ => {}
        }
    }
    keys
}

fn key_text(key: &Key) -> String {
    match key {
        Key::Name(name) => name.clone(),
        Key::Index(n) => js_json::number_to_string(*n),
    }
}

/// `placeOf`: `operations[0].props`.
fn place_of(keys: &[Key]) -> String {
    keys.iter().fold(String::new(), |place, key| match key {
        Key::Index(n) => format!("{place}[{}]", js_json::number_to_string(*n)),
        Key::Name(name) if place.is_empty() => name.clone(),
        Key::Name(name) => format!("{place}.{name}"),
    })
}

/// `unwrappedSchema`: down to the schema with the rules.
fn unwrapped(schema: &S) -> &S {
    let mut current = schema;
    while let Some(wrapped) = current.wrapped() {
        current = wrapped;
    }
    current
}

fn schema_at_path<'a>(root: &'a S, keys: &[Key]) -> Option<&'a S> {
    let mut current = unwrapped(root);
    for key in keys {
        let name = key_text(key);
        let next = current
            .entries()
            .and_then(|entries| entries.iter().find(|(k, _)| *k == name).map(|(_, s)| s))
            .or_else(|| current.item())?;
        current = unwrapped(next);
    }
    Some(current)
}

/// `branchIssues`: a union's issues replaced by those of the branch that got furthest.
fn branch_issues(schema: &S, issue: &Issue) -> Vec<(Vec<Key>, Issue)> {
    let keys = issue_keys(issue);
    let single = || vec![(keys.clone(), issue.clone())];
    if issue.type_ != "union" {
        return single();
    }
    let Some(options) = schema_at_path(schema, &keys).and_then(S::branches) else {
        return single();
    };
    if options.is_empty() {
        return single();
    }
    let mut best: Option<Vec<Issue>> = None;
    for option in options {
        let parsed = valibot::safe_parse(&option.schema(), issue.input.clone());
        let Some(issues) = parsed.issues else {
            continue;
        };
        if best.as_ref().is_none_or(|b| issues.len() < b.len()) {
            best = Some(issues);
        }
    }
    match best {
        Some(best) if !best.is_empty() => best
            .into_iter()
            .map(|nested| {
                let mut all = keys.clone();
                all.extend(issue_keys(&nested));
                (all, nested)
            })
            .collect(),
        _ => single(),
    }
}

/// `JSON.stringify(schema)` for the branches a union of picklists and strings holds.
fn stringify_schema(schema: &S) -> Option<String> {
    let quote = |text: &str| {
        let mut out = Vec::new();
        js_json::quote(&units(text), &mut out);
        String::from_utf16_lossy(&out)
    };
    let standard = "\"~standard\":{\"version\":1,\"vendor\":\"valibot\"}";
    match schema {
        S::Str => Some(format!(
            "{{\"kind\":\"schema\",\"type\":\"string\",\"expects\":\"string\",\"async\":false,{standard}}}"
        )),
        S::Pick(options) => {
            let listed: Vec<String> = options.iter().map(|o| quote(o)).collect();
            let expects = quote(&format!(
                "({})",
                options
                    .iter()
                    .map(|o| quote(o))
                    .collect::<Vec<_>>()
                    .join(" | ")
            ));
            Some(format!(
                "{{\"kind\":\"schema\",\"type\":\"picklist\",\"expects\":{expects},\"async\":false,\"options\":[{}],{standard}}}",
                listed.join(",")
            ))
        }
        S::Pipe(first, items) => {
            let head = stringify_schema(first)?;
            let mut piped = vec![head.clone()];
            for item in items {
                match item {
                    Item2::Act(Act::Desc(text)) => piped.push(format!(
                        "{{\"kind\":\"metadata\",\"type\":\"description\",\"description\":{}}}",
                        quote(text)
                    )),
                    _ => return None,
                }
            }
            let body = head.strip_suffix('}')?;
            Some(format!("{body},\"pipe\":[{}]}}", piped.join(",")))
        }
        _ => None,
    }
}

fn format_issue(schema: &S, keys: &[Key], issue: &Issue) -> String {
    if let Some(key) = keys.last() {
        let name = key_text(key);
        if issue.type_ == "object" || issue.type_ == "strict_object" {
            if issue.expected.as_deref() == Some("never") {
                let accepted: Vec<&str> = schema_at_path(schema, &keys[..keys.len() - 1])
                    .and_then(S::entries)
                    .map_or_else(Vec::new, |entries| {
                        entries.iter().map(|(k, _)| *k).collect()
                    });
                return if accepted.is_empty() {
                    format!("Unknown argument \"{name}\"")
                } else {
                    format!(
                        "Unknown argument \"{name}\". Accepted: {}",
                        accepted.join(", ")
                    )
                };
            }
            if issue.received == "undefined" {
                return format!("Missing required argument \"{name}\"");
            }
        }
        if issue.type_ == "picklist"
            && let Some(resolved) = schema_at_path(schema, keys)
            && resolved.values().is_none()
            && let Some(branches) = resolved.branches()
            && let Some(accepted) = branches
                .iter()
                .map(stringify_schema)
                .collect::<Option<Vec<_>>>()
            && !accepted.is_empty()
        {
            // The argument is a union: its options are the branch schemas, which `JSON.stringify`
            // writes out in full.
            return format!(
                "Invalid value {} for argument \"{name}\". Accepted: {}",
                issue.received,
                accepted.join(", ")
            );
        }
        if issue.type_ == "picklist"
            && let Some(options) = schema_at_path(schema, keys).and_then(S::values)
            && !options.is_empty()
        {
            let accepted: Vec<String> = options
                .iter()
                .map(|option| {
                    let mut out = Vec::new();
                    js_json::quote(&units(option), &mut out);
                    String::from_utf16_lossy(&out)
                })
                .collect();
            return format!(
                "Invalid value {} for argument \"{name}\". Accepted: {}",
                issue.received,
                accepted.join(", ")
            );
        }
    }
    issue.message.clone()
}

/// `parseToolArgs(name, schema, args)`: the parsed arguments, or the refusal every surface gives.
pub fn parse_tool_args(name: &str, shape: &S, args: JsValue) -> R<JsValue> {
    let result = valibot::try_safe_parse(&shape.schema(), args)?;
    if result.success {
        return Ok(result.output);
    }
    let issues = result.issues.unwrap_or_default();
    let problems: Vec<String> = issues
        .iter()
        .flat_map(|issue| branch_issues(shape, issue))
        .map(|(keys, issue)| {
            let place = if keys.is_empty() {
                String::new()
            } else {
                format!("\n  → at {}", place_of(&keys))
            };
            format!("× {}{place}", format_issue(shape, &keys, &issue))
        })
        .collect();
    Err(format!(
        "Error: Invalid arguments for {name}:\n{}",
        problems.join("\n")
    ))
}

#[cfg(test)]
mod min_entries_tests {
    use super::*;

    #[test]
    fn min_entries_on_null_reaches_tool_args_as_the_type_error() {
        let shape = S::Pipe(Box::new(S::Unknown), vec![Item2::Act(Act::MinEntries(1.0))]);
        assert_eq!(
            parse_tool_args("probe", &shape, JsValue::Null),
            Err("TypeError: Cannot convert undefined or null to object".into())
        );
    }
}
