//! The Rust port of `document-diff.ts`: two graphs built from S1/variable operations, then the
//! structural document diff between them.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use core_diff_documents::{DiffOptions, DocumentDiff, diff_documents};
use scene_graph::scene::{Graph, IdGen};
use serde_json::{Value, json};
use sg_script::{Op, Script};

thread_local! {
    static CAPTURED: RefCell<Option<Graph>> = const { RefCell::new(None) };
}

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

fn error_json(message: &str) -> String {
    let mut out = String::new();
    let _ = js_text(&json!({ "error": message }), &mut out);
    out
}

/// A graph for the runner to hold after its own was captured; no operation reads it.
fn placeholder() -> Result<Graph, String> {
    let counter = Rc::new(RefCell::new(0u64));
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        let mut next = counter.borrow_mut();
        *next += 1;
        format!("0:{next}")
    }));
    Graph::new(ids).map_err(|error| format!("Error: {error:?}"))
}

fn extra_ops(
    script: &mut Script,
    graph: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    if name == "captureGraph" {
        let replacement = match placeholder() {
            Ok(graph) => graph,
            Err(error) => return Some(Err(error)),
        };
        let taken = std::mem::replace(graph, replacement);
        CAPTURED.with(|slot| *slot.borrow_mut() = Some(taken));
        return Some(Ok("null".into()));
    }
    sg_variable_ops::variable_ops(script, graph, name, op)
}

fn build(ops: &[Value]) -> Result<Graph, String> {
    let mut items = ops.to_vec();
    items.push(json!({ "op": "captureGraph" }));
    let text = serde_json::to_string(&items).map_err(|error| error.to_string())?;
    let output = sg_script::run_graph_script_with(&text, extra_ops)?;
    CAPTURED
        .with(|slot| slot.borrow_mut().take())
        .ok_or_else(|| format!("Error: the graph was not captured: {output}"))
}

/// `diffDocuments(before, after, options)` on a graph the script itself builds; `undefined` fields
/// of the TypeScript options read as absent.
fn options(value: Option<&Value>) -> DiffOptions {
    let object = value.and_then(Value::as_object);
    let page = object
        .and_then(|map| map.get("page"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let depth = object
        .and_then(|map| map.get("depth"))
        .and_then(Value::as_f64)
        .unwrap_or(f64::INFINITY);
    DiffOptions { page, depth }
}

fn document_diff(value: DocumentDiff) -> Result<String, String> {
    let mut out = String::new();
    js_text(&value.to_json(), &mut out)?;
    Ok(out)
}

/// Port of `runDocumentDiffScript` (`document-diff.ts`): `[beforeOps, afterOps, options?]`.
pub fn run_document_diff_script(script: String) -> Result<String, String> {
    let Ok(parsed) = serde_json::from_str::<Value>(&script) else {
        return Ok(error_json("invalid script"));
    };
    let Some(parts) = parsed.as_array() else {
        return Ok(error_json("invalid script"));
    };
    let (Some(before_ops), Some(after_ops)) = (
        parts.first().and_then(Value::as_array),
        parts.get(1).and_then(Value::as_array),
    ) else {
        return Ok(error_json("invalid script"));
    };
    let before = build(before_ops)?;
    let after = build(after_ops)?;
    let diff = diff_documents(&before, &after, &options(parts.get(2)))?;
    document_diff(diff)
}
