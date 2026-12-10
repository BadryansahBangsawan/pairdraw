//! `parseScriptInput` (`packages/design-jsx/src/schema.ts:28`) with `v.summarize`.

use js_value::{JsValue as Js, ops};
use valibot::{self as vb, Issue, Schema};

/// `v.summarize(issues)`: each message, with its dot path when it has one.
#[must_use]
pub fn summarize(issues: &[Issue]) -> String {
    let mut lines = Vec::new();
    for issue in issues {
        lines.push(format!("× {}", issue.message));
        let keys: Vec<String> = issue
            .path
            .iter()
            .flatten()
            .map(|item| String::from_utf16_lossy(&ops::to_js_string(&item.key).unwrap_or_default()))
            .collect();
        if !keys.is_empty() {
            lines.push(format!("  → at {}", keys.join(".")));
        }
    }
    lines.join("\n")
}

/// `parseScriptInput(heading, schema, value)`: the parsed value, or `heading:` and the summary.
///
/// # Errors
/// The `heading:` text with the summarized issues when `value` does not match `schema`.
pub fn parse_script_input(heading: &str, schema: &Schema, value: Js) -> Result<Js, String> {
    let result = vb::safe_parse(schema, value);
    if result.success {
        return Ok(result.output);
    }
    let issues = result.issues.unwrap_or_default();
    Err(format!("{heading}:\n{}", summarize(&issues)))
}
