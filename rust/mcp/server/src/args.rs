//! Local argument validation for forwarded tools, matching the TS MCP layer.
//!
//! `packages/mcp/src/tool/registration.ts` validates every call against the registered Valibot
//! schema before it reaches the app, so a bad call is refused the same way whether the app is
//! open or closed. The Rust surface's schemas are the manifest's `inputSchema` JSON Schemas
//! (generated from those Valibot schemas by `rust/parity/mcp/generate-manifest.ts`), so this
//! module reads them and words each refusal as `parseToolArgs` does.

use serde_json::{Map, Value};

fn quoted(text: &str) -> String {
    let mut out = Vec::new();
    let units: Vec<u16> = text.encode_utf16().collect();
    js_json::quote(&units, &mut out);
    String::from_utf16_lossy(&out)
}

/// How Valibot names a received JSON value in a type issue.
fn received_text(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(v) => v.to_string(),
        Value::Number(v) => v.to_string(),
        Value::String(text) => quoted(text),
        Value::Array(_) => "Array".to_owned(),
        Value::Object(_) => "Object".to_owned(),
    }
}

/// How Valibot names a schema's expected type in a type issue.
fn expected_text(schema_type: &str) -> &str {
    match schema_type {
        "array" => "Array",
        "object" => "Object",
        // Valibot's whole number is a number first, and asks for a whole one after that.
        "integer" => "number",
        other => other,
    }
}

fn matches_type(value: &Value, schema_type: &str) -> bool {
    match schema_type {
        "string" => value.is_string(),
        "number" | "integer" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "null" => value.is_null(),
        _ => true,
    }
}

fn type_of(schema: &Value) -> Option<&str> {
    schema.get("type").and_then(Value::as_str)
}

fn branches(schema: &Value) -> &[Value] {
    let branches = schema.get("anyOf").and_then(Value::as_array);
    branches.map_or(&[], Vec::as_slice)
}

fn issue(message: String, key: &str) -> String {
    format!("× {message}\n  → at {key}")
}

fn unknown(key: &str, at: &str, accepted: &[&str]) -> String {
    let mut said = format!("Unknown argument \"{key}\"");
    if !accepted.is_empty() {
        said.push_str(". Accepted: ");
        said.push_str(&accepted.join(", "));
    }
    issue(said, at)
}

/// Which numbers an argument takes, for one that takes any.
struct Numeric<'a> {
    /// The branch with the bounds.
    schema: &'a Value,
    /// Whether the text of a number does as well (`toolNumber`).
    from_text: bool,
    /// Whether any other text is a value of its own, such as a padding in CSS shorthand.
    beside_text: bool,
}

fn numeric(schema: &Value) -> Option<Numeric<'_>> {
    let is_numeric = |one: &&Value| matches!(type_of(one), Some("number" | "integer"));
    if is_numeric(&schema) {
        return Some(Numeric {
            schema,
            from_text: false,
            beside_text: false,
        });
    }
    let branches = branches(schema);
    let text = branches
        .iter()
        .find(|branch| type_of(branch) == Some("string"));
    // The text of a number must not be blank; free text may be anything.
    let from_text = text.is_some_and(|text| text.get("pattern").is_some());
    Some(Numeric {
        schema: branches.iter().find(is_numeric)?,
        from_text,
        beside_text: text.is_some() && !from_text,
    })
}

/// What Valibot says about a number: that it is none, not a whole one, or outside its bounds. Nothing for a value
/// that is no number where the argument takes other text too.
fn number_problems(numeric: &Numeric<'_>, value: &Value) -> Vec<String> {
    let received = match value {
        Value::Number(number) => number.as_f64(),
        Value::String(_) if numeric.beside_text => return Vec::new(),
        Value::String(text) if numeric.from_text && !text.trim().is_empty() => {
            let units: Vec<u16> = text.encode_utf16().collect();
            Some(js_value::ops::string_to_number(&units)).filter(|number| !number.is_nan())
        }
        _ => None,
    };
    let Some(received) = received else {
        return vec![format!(
            "Invalid type: Expected number but received {}",
            received_text(value)
        )];
    };
    let said = js_json::number_to_string(received);
    let mut problems = Vec::new();
    if type_of(numeric.schema) == Some("integer") && received.fract() != 0.0 {
        problems.push(format!("Invalid integer: Received {said}"));
    }
    let bound = |name: &str| numeric.schema.get(name).and_then(Value::as_f64);
    // A bound of its own does not take the place of the largest number there is, which holds for every one.
    let least = bound("minimum");
    let most = bound("maximum");
    let ends_low = [least.unwrap_or(f64::MIN), f64::MIN];
    let ends_high = [most.unwrap_or(f64::MAX), f64::MAX];
    let mut outside = |end: f64, sign: &str| {
        let line = format!(
            "Invalid value: Expected {sign}{} but received {said}",
            js_json::number_to_string(end)
        );
        if !problems.contains(&line) {
            problems.push(line);
        }
    };
    for end in ends_low.into_iter().filter(|end| received < *end) {
        outside(end, ">=");
    }
    for end in ends_high.into_iter().filter(|end| received > *end) {
        outside(end, "<=");
    }
    problems
}

/// Arguments whose empty text 0.22.5 refuses as `nonEmpty`, which the manifest writes as a length of 1 like the others.
const NOT_EMPTY: [(&str, &str); 1] = [("set_image_fill", "url")];

/// A tool 0.22.5 does not have. It tells in words of its own what is wrong inside its question (`ask.rs`).
const OWN_WORDS: &str = "ask_person";

/// What Valibot says about a text or a list that is too short or too long. A text counts as JavaScript counts it.
fn length_problem(tool: &str, key: &str, schema: &Value, value: &Value) -> Option<String> {
    let (length, least, most) = match value {
        Value::String(text) => (text.encode_utf16().count(), "minLength", "maxLength"),
        Value::Array(items) => (items.len(), "minItems", "maxItems"),
        _ => return None,
    };
    let bound = |name: &str| {
        let bound = schema.get(name).and_then(Value::as_u64)?;
        usize::try_from(bound).ok()
    };
    let expected = match (bound(least), bound(most)) {
        (Some(_), _) if length == 0 && NOT_EMPTY.contains(&(tool, key)) => "!0".to_owned(),
        (Some(least), _) if length < least => format!(">={least}"),
        (_, Some(most)) if length > most => format!("<={most}"),
        _ => return None,
    };
    Some(format!(
        "Invalid length: Expected {expected} but received {length}"
    ))
}

/// Whether this module words the refusals of everything inside `schema`. Choices between objects are left to the app,
/// which holds the schemas themselves: half of the issues would hide the other half.
fn is_plain(schema: &Value) -> bool {
    if schema.get("oneOf").is_some() || schema.get("$ref").is_some() {
        return false;
    }
    let inner = schema.get("properties").and_then(Value::as_object);
    let any_of = branches(schema);
    (any_of.is_empty() || numeric(schema).is_some())
        && inner.is_none_or(|inner| inner.values().all(is_plain))
        && schema.get("items").is_none_or(is_plain)
}

/// What is wrong with one value, at `at` of the call.
fn check(tool: &str, key: &str, at: &str, schema: &Value, value: &Value, out: &mut Vec<String>) {
    if let Some(options) = schema.get("enum").and_then(Value::as_array) {
        if !options.contains(value) {
            let accepted: Vec<String> = options.iter().map(received_text).collect();
            out.push(issue(
                format!(
                    "Invalid value {} for argument \"{key}\". Accepted: {}",
                    serde_json::to_string(value).unwrap_or_else(|_| received_text(value)),
                    accepted.join(", ")
                ),
                at,
            ));
        }
        return;
    }
    if let Some(numeric) = numeric(schema) {
        let problems = number_problems(&numeric, value);
        out.extend(problems.into_iter().map(|problem| issue(problem, at)));
        return;
    }
    let matches = match type_of(schema) {
        Some(schema_type) => matches_type(value, schema_type),
        None => branches(schema)
            .iter()
            .any(|branch| type_of(branch).is_none_or(|one| matches_type(value, one))),
    };
    // Of several types, Valibot's `branchIssues` keeps the first on a tie.
    let schema_type = type_of(schema).or_else(|| type_of(branches(schema).first()?));
    let Some(schema_type) = schema_type else {
        return;
    };
    if !matches {
        out.push(issue(
            format!(
                "Invalid type: Expected {} but received {}",
                expected_text(schema_type),
                received_text(value)
            ),
            at,
        ));
        return;
    }
    if tool == OWN_WORDS {
        return;
    }
    let before = out.len();
    if is_plain(schema) {
        match value {
            Value::Array(items) => {
                for (place, item) in items.iter().enumerate() {
                    if let Some(schema) = schema.get("items") {
                        let at = format!("{at}[{place}]");
                        check(tool, &place.to_string(), &at, schema, item, out);
                    }
                }
            }
            Value::Object(entries) => check_entries(tool, &format!("{at}."), schema, entries, out),
            _ => {}
        }
    }
    // Valibot looks at the length of a list only once everything in it has its type; no list of the manifest bounds
    // both its length and what is in it.
    if out.len() == before
        && let Some(problem) = length_problem(tool, key, schema, value)
    {
        out.push(issue(problem, at));
    }
}

/// What is wrong with the entries of an object, in the order Valibot tells it: each declared entry, then the others.
fn check_entries(
    tool: &str,
    before: &str,
    schema: &Value,
    entries: &Map<String, Value>,
    out: &mut Vec<String>,
) {
    let nothing = Map::new();
    let declared = schema.get("properties").and_then(Value::as_object);
    let properties = declared.unwrap_or(&nothing);
    let required = schema.get("required").and_then(Value::as_array);
    for (key, property) in properties {
        let at = format!("{before}{key}");
        match entries.get(key) {
            Some(value) => check(tool, key, &at, property, value, out),
            None if required.is_some_and(|names| names.iter().any(|name| name == key)) => {
                out.push(issue(format!("Missing required argument \"{key}\""), &at));
            }
            None => {}
        }
    }
    let others = schema.get("additionalProperties");
    let accepted: Vec<&str> = properties.keys().map(String::as_str).collect();
    for (key, value) in entries {
        if properties.contains_key(key) {
            continue;
        }
        let at = format!("{before}{key}");
        if let Some(one @ Value::Object(_)) = others {
            check(tool, key, &at, one, value, out);
        } else if before.is_empty() || others == Some(&Value::Bool(false)) {
            // The arguments of a tool are always strict; an object inside them only where it says so.
            out.push(unknown(key, &at, &accepted));
            // Valibot stops at the first.
            break;
        }
    }
}

/// The numbers of a call that are not what their argument takes, worded as [`validate_tool_args`] does. For callers
/// whose arguments did not come through the MCP server.
pub fn check_tool_numbers(
    name: &str,
    schema: &Value,
    args: &Map<String, Value>,
) -> Result<(), String> {
    let properties = schema.get("properties").and_then(Value::as_object);
    let mut problems = Vec::new();
    for (key, property) in properties.into_iter().flatten() {
        if let (Some(numeric), Some(value)) = (numeric(property), args.get(key)) {
            let wrong = number_problems(&numeric, value);
            problems.extend(wrong.into_iter().map(|problem| issue(problem, key)));
        }
    }
    refusal(name, &problems)
}

fn refusal(name: &str, problems: &[String]) -> Result<(), String> {
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Invalid arguments for {name}:\n{}",
        problems.join("\n")
    ))
}

/// Validate `args` against a tool's manifest `inputSchema`, matching the outer checks the TS MCP
/// layer makes (required entries, picklists, primitive types, whole numbers and the bounds of numbers, the
/// lengths of texts and lists, strict-object unknown keys, in the order Valibot reports them). Returns the
/// full `Invalid arguments for <tool>:...` text.
pub fn validate_tool_args(
    name: &str,
    schema: &Value,
    args: &Map<String, Value>,
) -> Result<(), String> {
    let mut problems = Vec::new();
    check_entries(name, "", schema, args, &mut problems);
    refusal(name, &problems)
}

/// What one action of a tool takes, for the tools whose arguments the app reads without a schema of the action. The
/// other tools with actions are checked there, against the schema of the old tool each action is.
struct ActionOf {
    tool: &'static str,
    /// The argument that chooses, and its value.
    by: (&'static str, &'static str),
    /// In the order and under the names 0.22.5 tells them: the source of an import is `svg` or `code` to it.
    accepted: &'static [&'static str],
    required: Option<&'static str>,
}

const fn action(
    tool: &'static str,
    by: (&'static str, &'static str),
    accepted: &'static [&'static str],
    required: Option<&'static str>,
) -> ActionOf {
    ActionOf {
        tool,
        by,
        accepted,
        required,
    }
}

const DOCUMENT_ID: &str = "document_id";
const PAGE_ID: &str = "page_id";

const ACTIONS: [ActionOf; 15] = [
    action(
        "document",
        ("action", "open"),
        &["path", DOCUMENT_ID, PAGE_ID],
        Some("path"),
    ),
    action(
        "document",
        ("action", "new"),
        &["path", DOCUMENT_ID, PAGE_ID],
        None,
    ),
    action(
        "document",
        ("action", "save"),
        &["path", DOCUMENT_ID, PAGE_ID],
        None,
    ),
    action(
        "document",
        ("action", "close"),
        &["unsaved", "path", DOCUMENT_ID, PAGE_ID],
        None,
    ),
    action(
        "document",
        ("action", "activate"),
        &[DOCUMENT_ID, PAGE_ID],
        Some(DOCUMENT_ID),
    ),
    action("document", ("action", "recent"), &[], None),
    action("design_memory", ("action", "get"), &[], None),
    action(
        "design_memory",
        ("action", "check"),
        &["colors", "fonts", "font_sizes", "spacing", "radius"],
        None,
    ),
    action(
        "design_memory",
        ("action", "record"),
        &["text", "example_node_id"],
        Some("text"),
    ),
    action(
        "import",
        ("format", "svg"),
        &["svg", "name", "color", "parent_id", "x", "y"],
        None,
    ),
    action(
        "import",
        ("format", "code"),
        &["code", "css", "language", "tailwind", "parent_id", "x", "y"],
        None,
    ),
    action("export", ("format", "svg"), &["ids", "path"], None),
    action("get_node", ("view", "behaviour"), &["id"], None),
    action("fonts", ("action", "status"), &[], None),
    action("fonts", ("action", "available"), &["family"], None),
];

/// The arguments that belong to another action of the tool than the one `args` asks for, which fit its `inputSchema`
/// all the same: that is every action's together. For a call that passed [`validate_tool_args`].
pub fn check_action_args(
    name: &str,
    schema: &Value,
    args: &Map<String, Value>,
) -> Result<(), String> {
    let chosen = |action: &&ActionOf| {
        action.tool == name && args.get(action.by.0).and_then(Value::as_str) == Some(action.by.1)
    };
    let Some(action) = ACTIONS.iter().find(chosen) else {
        return Ok(());
    };
    let nothing = Map::new();
    let declared = schema.get("properties").and_then(Value::as_object);
    let properties = declared.unwrap_or(&nothing);
    let mut problems = Vec::new();
    if let Some(key) = action.required.filter(|key| !args.contains_key(*key)) {
        problems.push(issue(format!("Missing required argument \"{key}\""), key));
    }
    let is_source = |key: &str| name == "import" && key == "source";
    // Which document a call is for is no argument of its action, but for the tool that is about documents.
    let is_target = |key: &str| name != "document" && [DOCUMENT_ID, PAGE_ID].contains(&key);
    let foreign = properties.keys().find(|key| {
        let key = key.as_str();
        args.contains_key(key)
            && key != action.by.0
            && !is_source(key)
            && !is_target(key)
            && !action.accepted.contains(&key)
    });
    if let Some(key) = foreign {
        // Without a folder for files, the schema has no path, and 0.22.5 does not name one.
        let accepted: Vec<&str> = action
            .accepted
            .iter()
            .copied()
            .filter(|key| *key != "path" || properties.contains_key("path"))
            .collect();
        problems.push(unknown(key, key, &accepted));
    }
    refusal(name, &problems)
}
