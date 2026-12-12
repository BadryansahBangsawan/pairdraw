//! The Rust port of `parse.ts`: the flowchart grammar runs in the QuickJS sandbox and the Rust
//! builder produces the model, serialized as the same JSON the TypeScript driver writes.

#![forbid(unsafe_code)]

use mermaid::parse_flowchart_units;
use serde_json::Value;

/// `JSON.stringify`'s number spelling for the driver's text.
fn js_text(value: &Value, out: &mut String) -> Result<(), String> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => {
            out.push_str(&js_json::number_to_string(number.as_f64().unwrap_or(0.0)))
        }
        Value::String(text) => {
            out.push_str(&serde_json::to_string(text).map_err(|e| e.to_string())?)
        }
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                js_text(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).map_err(|e| e.to_string())?);
                out.push(':');
                js_text(item, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

/// `parseFlowchart(source)` as JSON, or `{"error": message}`.
pub fn run_mermaid_parse(source: String) -> Result<String, String> {
    match parse_flowchart_units(&source) {
        Ok(flowchart) => {
            let mut out = String::new();
            js_text(&flowchart.to_json(), &mut out)?;
            Ok(out)
        }
        Err(error) => {
            // `JSON.stringify({ error: message })` over the message's own units, so a lone
            // surrogate ends up as the same `\udNNNN` escape V8 writes.
            let mut quoted = Vec::new();
            js_json::quote(error.message_units(), &mut quoted);
            let mut out = String::from("{\"error\":");
            out.push_str(&String::from_utf16_lossy(&quoted));
            out.push('}');
            Ok(out)
        }
    }
}
