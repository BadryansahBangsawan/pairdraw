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
        Value::String(_) => quoted(value.as_str().unwrap_or("")),
        Value::Array(_) => "Array".to_owned(),
        Value::Object(_) => "Object".to_owned(),
    }
}

/// How Valibot names a schema's expected type in a type issue.
fn expected_text(schema_type: &str) -> &str {
    match schema_type {
        "array" => "Array",
        "object" => "Object",
        other => other,
    }
}

fn matches_type(value: &Value, schema_type: &str) -> bool {
    match schema_type {
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => value
            .as_f64()
            .is_some_and(|n| n.fract() == 0.0 && n.is_finite()),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "null" => value.is_null(),
        _ => true,
    }
}

/// The type a union of primitive schemas reports: the first branch, as Valibot's `branchIssues`
/// keeps the first on a tie.
fn union_type(property: &Value) -> Option<&str> {
    property
        .get("anyOf")
        .and_then(Value::as_array)?
        .first()?
        .get("type")?
        .as_str()
}

fn issue(message: String, key: &str) -> String {
    format!("× {message}\n  → at {key}")
}

/// The number `value` stands for: itself, or the text of one where the schema takes that too
/// (`toolNumber`).
fn number_of(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok().filter(|n: &f64| n.is_finite()),
        _ => None,
    }
}

/// What Valibot says about a number outside the bounds of its argument.
fn range_problem(property: &Value, value: &Value) -> Option<String> {
    let branches = property.get("anyOf").and_then(Value::as_array);
    let mut branches = branches
        .map_or(std::slice::from_ref(property), Vec::as_slice)
        .iter();
    let numeric = branches.find(|branch| {
        let kind = branch.get("type").and_then(Value::as_str);
        matches!(kind, Some("number" | "integer"))
    })?;
    let received = number_of(value)?;
    let bound = |name: &str| numeric.get(name).and_then(Value::as_f64);
    let expected = match (bound("minimum"), bound("maximum")) {
        (Some(least), _) if received < least => format!(">={}", js_json::number_to_string(least)),
        (_, Some(most)) if received > most => format!("<={}", js_json::number_to_string(most)),
        _ => return None,
    };
    let received = js_json::number_to_string(received);
    Some(format!(
        "Invalid value: Expected {expected} but received {received}"
    ))
}

/// The numbers of a call that are outside their bounds, worded as [`validate_tool_args`] does. For callers whose
/// arguments did not come through the MCP server.
pub fn check_tool_ranges(
    name: &str,
    schema: &Value,
    args: &Map<String, Value>,
) -> Result<(), String> {
    let properties = schema.get("properties").and_then(Value::as_object);
    let problems: Vec<String> = properties
        .into_iter()
        .flatten()
        .filter_map(|(key, property)| Some(issue(range_problem(property, args.get(key)?)?, key)))
        .collect();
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
/// layer makes (required entries, picklists, primitive types, the bounds of numbers, strict-object
/// unknown keys, in the order Valibot reports them). Returns the full `Invalid arguments for <tool>:...` text.
pub fn validate_tool_args(
    name: &str,
    schema: &Value,
    args: &Map<String, Value>,
) -> Result<(), String> {
    let properties = schema
        .get("properties")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let required: Vec<String> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let mut problems: Vec<String> = Vec::new();

    for (key, property) in &properties {
        let Some(value) = args.get(key) else {
            if required.iter().any(|r| r == key) {
                problems.push(issue(format!("Missing required argument \"{key}\""), key));
            }
            continue;
        };
        if let Some(options) = property.get("enum").and_then(Value::as_array) {
            let accepted: Vec<String> = options
                .iter()
                .map(|option| match option {
                    Value::String(s) => quoted(s),
                    other => other.to_string(),
                })
                .collect();
            let listed = match value {
                Value::String(received) => accepted.iter().any(|a| a == &quoted(received)),
                _ => false,
            };
            if !listed {
                problems.push(issue(
                    format!(
                        "Invalid value {} for argument \"{key}\". Accepted: {}",
                        serde_json::to_string(value).unwrap_or_else(|_| received_text(value)),
                        accepted.join(", ")
                    ),
                    key,
                ));
                continue;
            }
        }
        let (schema_type, matches) =
            match property.get("type").and_then(Value::as_str) {
                Some(schema_type) => (schema_type, matches_type(value, schema_type)),
                None => match (
                    union_type(property),
                    property
                        .get("anyOf")
                        .and_then(Value::as_array)
                        .is_some_and(|branches| {
                            branches.iter().all(|branch| {
                                branch.get("type").is_some_and(|t| t.as_str().is_some())
                            })
                        }),
                ) {
                    (Some(schema_type), true) => {
                        let matches = property.get("anyOf").and_then(Value::as_array).is_some_and(
                            |branches| {
                                branches.iter().any(|branch| {
                                    branch
                                        .get("type")
                                        .and_then(Value::as_str)
                                        .is_some_and(|t| matches_type(value, t))
                                })
                            },
                        );
                        (schema_type, matches)
                    }
                    _ => continue,
                },
            };
        if !matches {
            problems.push(issue(
                format!(
                    "Invalid type: Expected {} but received {}",
                    expected_text(schema_type),
                    received_text(value)
                ),
                key,
            ));
        } else if let Some(problem) = range_problem(property, value) {
            problems.push(issue(problem, key));
        }
    }

    for key in args.keys() {
        if !properties.contains_key(key) {
            let accepted: Vec<&str> = properties.keys().map(String::as_str).collect();
            problems.push(issue(
                if accepted.is_empty() {
                    format!("Unknown argument \"{key}\"")
                } else {
                    format!(
                        "Unknown argument \"{key}\". Accepted: {}",
                        accepted.join(", ")
                    )
                },
                key,
            ));
        }
    }

    refusal(name, &problems)
}
