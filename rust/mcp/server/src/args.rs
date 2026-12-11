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

/// Validate `args` against a tool's manifest `inputSchema`, matching the outer checks the TS MCP
/// layer makes (required entries, picklists, primitive types, strict-object unknown keys, in the
/// order Valibot reports them). Returns the full `Invalid arguments for <tool>:...` text.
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

    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Invalid arguments for {name}:\n{}",
            problems.join("\n")
        ))
    }
}
