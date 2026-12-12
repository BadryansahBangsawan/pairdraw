//! The Rust port of `design-tokens-export.ts`: the `exportDesignTokens` operation on the driver's
//! graph, and the S1/variable operations that build it.

#![forbid(unsafe_code)]

use design_tokens::export::export_design_tokens;
use scene_graph::scene::Graph;
use serde_json::{Value, json};
use sg_script::{Op, Script};

/// `JSON.stringify`'s number spelling for the driver's text: V8 prints an integral double below
/// 1e21 without an exponent, where serde_json prints one.
fn js_text(value: &Value, out: &mut String) -> Result<(), String> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => {
            let number = number.as_f64().unwrap_or(0.0);
            out.push_str(&js_json::number_to_string(number));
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

fn extra_ops(
    script: &mut Script,
    graph: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    if name == "exportDesignTokens" {
        return Some(export_design_tokens(graph).and_then(|export| {
            let files: Vec<Value> = export
                .files
                .iter()
                .map(|file| json!({ "path": file.path, "content": file.content }))
                .collect();
            let mut out = String::new();
            js_text(
                &json!({ "files": files, "issues": export.issues }),
                &mut out,
            )?;
            Ok(out)
        }));
    }
    sg_variable_ops::variable_ops(script, graph, name, op)
}

/// Port of `runDesignTokensScript` (`design-tokens-export.ts:18`).
pub fn run_design_tokens_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, extra_ops)
}
