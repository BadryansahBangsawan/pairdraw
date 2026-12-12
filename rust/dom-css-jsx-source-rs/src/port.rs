//! The Rust port of `jsx-source.ts`: the static JSX/TSX reader. sucrase and acorn parse the
//! source in the QuickJS sandbox (ADR-019); the traversal, `CodeReport` and tree are Rust.

#![forbid(unsafe_code)]

use dom_css_jsx_source::jsx_source_to_tree;
use serde_json::Value;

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

/// `jsxSourceToTree(source)`: `{"children","report"}` or `{"error":"source error"}`.
pub fn run_jsx_source(source: String) -> Result<String, String> {
    match jsx_source_to_tree(&source) {
        Ok(tree) => {
            let mut out = String::new();
            js_text(&tree.to_json(), &mut out)?;
            Ok(out)
        }
        Err(_) => Ok(r#"{"error":"source error"}"#.to_owned()),
    }
}
