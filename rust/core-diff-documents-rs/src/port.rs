//! The Rust port of `document-diff.ts`: two graphs built from S1/variable operations, then the
//! structural document diff between them. The script holds UTF-16 escapes for text a JS string
//! can hold (`\ud800`), so it is parsed with `js_json` and handed to the graph runner rewritten.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use core_diff_documents::{DiffOptions, DocumentDiff, diff_documents};
use js_json::Json;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::read_spelled;
use sg_script::{Op, Script};

thread_local! {
    static CAPTURED: RefCell<Option<Graph>> = const { RefCell::new(None) };
}

fn key(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}

fn entries(value: &Json) -> Option<&Vec<(Vec<u16>, Json)>> {
    match value {
        Json::Obj(entries) => Some(entries),
        _ => None,
    }
}

fn field<'j>(entries: &'j [(Vec<u16>, Json)], name: &str) -> Option<&'j Json> {
    entries
        .iter()
        .find(|(key, _)| *key == name.encode_utf16().collect::<Vec<u16>>())
        .map(|(_, value)| value)
}

fn error_json(message: &str) -> String {
    let json = Json::Obj(vec![(
        key("error"),
        Json::Str(message.encode_utf16().collect()),
    )]);
    String::from_utf16_lossy(&js_json::stringify(&json))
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

fn build(ops: &[Json]) -> Result<Graph, String> {
    let mut items = ops.to_vec();
    items.push(Json::Obj(vec![(key("op"), Json::Str(key("captureGraph")))]));
    let text = String::from_utf16_lossy(&js_json::stringify(&Json::Arr(items)));
    let output = sg_script::run_graph_script_with(&text, extra_ops)?;
    CAPTURED
        .with(|slot| slot.borrow_mut().take())
        .ok_or_else(|| format!("Error: the graph was not captured: {output}"))
}

/// `diffDocuments(before, after, options)` on a graph the script itself builds; `undefined` fields
/// of the TypeScript options read as absent.
fn options(value: Option<&Json>) -> DiffOptions {
    let object = value.and_then(entries);
    let page = object
        .and_then(|entries| field(entries, "page"))
        .and_then(|value| match value {
            Json::Str(units) => Some(String::from_utf16_lossy(units)),
            _ => None,
        });
    let depth = object
        .and_then(|entries| field(entries, "depth"))
        .and_then(|value| match value {
            Json::Num(number) => Some(*number),
            _ => None,
        })
        .unwrap_or(f64::INFINITY);
    DiffOptions { page, depth }
}

fn document_diff(value: DocumentDiff) -> Result<String, String> {
    // A page patch embeds Design JSX, whose lone surrogates the export spells (`spell_units`);
    // JSON carries them as exact UTF-16 units.
    let text = |value: &str| Json::Str(read_spelled(value));
    let pages: Vec<Json> = value
        .pages
        .iter()
        .map(|page| {
            Json::Obj(vec![
                (key("name"), Json::Str(page.name.encode_utf16().collect())),
                (
                    key("status"),
                    Json::Str(page.status.encode_utf16().collect()),
                ),
                (key("diff"), page.diff.as_deref().map_or(Json::Null, text)),
            ])
        })
        .collect();
    let out = Json::Obj(vec![
        (key("pages"), Json::Arr(pages)),
        (key("diff"), value.diff.as_deref().map_or(Json::Null, text)),
        (key("changed"), Json::Bool(value.changed)),
    ]);
    Ok(String::from_utf16_lossy(&js_json::stringify(&out)))
}

/// Port of `runDocumentDiffScript` (`document-diff.ts`): `[beforeOps, afterOps, options?]`.
pub fn run_document_diff_script(script: String) -> Result<String, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(Json::Arr(parts)) = &parsed else {
        return Ok(error_json("invalid script"));
    };
    let (Some(Json::Arr(before_ops)), Some(Json::Arr(after_ops))) = (parts.first(), parts.get(1))
    else {
        return Ok(error_json("invalid script"));
    };
    let before = build(before_ops)?;
    let after = build(after_ops)?;
    let diff = diff_documents(&before, &after, &options(parts.get(2)))?;
    document_diff(diff)
}
