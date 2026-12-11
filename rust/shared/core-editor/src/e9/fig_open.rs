//! `figOpenDocument` of the E9 driver (`rust/parity/core-engine/e9/fig-open.ts`): `readDocument`
//! of a `.fig` file into a Graph on `rust/shared/fig-session`, and the opened graph as data. The
//! opened sessions are kept by name for the rest of the script.

use std::cell::RefCell;

use fig_kiwi::canvas::parse_fig_buffer;
use fig_session::{Archive, Populate, Session};
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use serde_json::Value;
use sg_script::read::{invalid, optional_text};
use sg_script::{Op, Script};
use sha2::{Digest, Sha256};

use crate::R;

use super::fig_io::{file_of, object, script_error};

thread_local! {
    static OPENED: RefCell<Vec<(String, Session)>> = const { RefCell::new(Vec::new()) };
}

/// Forgets the opened documents and restarts the id allocator (`resetOpened`).
pub fn reset_opened() {
    OPENED.with(|opened| opened.borrow_mut().clear());
    fig_session::reset_generated_ids();
}

fn enc(value: &JsValue) -> String {
    pen::encode(value)
}

fn record_value(value: &JsValue) -> R<Value> {
    let text = pen::encode(value);
    let mut reader = serde_json::Deserializer::from_str(&text);
    reader.disable_recursion_limit();
    let parsed =
        <Value as serde::Deserialize>::deserialize(&mut reader).map_err(|e| e.to_string())?;
    reader.end().map_err(|e| e.to_string())?;
    Ok(parsed)
}

fn archive_of(bytes: &[u8]) -> R<Archive> {
    let parsed = parse_fig_buffer(bytes, None).map_err(script_error)?;
    let mut records = Vec::new();
    for record in &parsed.canvas.node_changes {
        records.push(record_value(&record.to_js())?);
    }
    let blobs = parsed
        .canvas
        .blobs
        .iter()
        .map(|blob| serde_json::json!({ "$bytes": blob }))
        .collect();
    Ok(Archive {
        records,
        blobs,
        images: parsed.images,
        fig_kiwi_version: f64::from(parsed.canvas.fig_kiwi_version),
        fig_schema_deflated: parsed.canvas.fig_schema_deflated,
        kind: parsed.canvas.kind.name().to_owned(),
    })
}

fn populate_of(op: Op<'_>, fallback: Populate) -> R<Populate> {
    match optional_text(op, "populate")?
        .map(|t| String::from_utf16_lossy(&t.0))
        .as_deref()
    {
        None => Ok(fallback),
        Some("all") => Ok(Populate::All),
        Some("first-page") => Ok(Populate::FirstPage),
        Some("none") => Ok(Populate::None),
        Some(_) => Err(invalid("\"populate\" must be all, first-page or none")),
    }
}

fn digest(bytes: &[u8]) -> JsValue {
    JsValue::Object(object([
        ("size", JsValue::Number(bytes.len() as f64)),
        (
            "sha256",
            JsValue::string(&format!("{:x}", Sha256::digest(bytes))),
        ),
    ]))
}

fn js_of(value: &Value) -> R<JsValue> {
    js_value::from_marker_json(&value.to_string())
}

/// `figGraphDump(graph, tables)` of `fig-open.ts`.
fn graph_dump(script: &mut Script, session: &mut Session) -> R<String> {
    let graph = &mut session.graph;
    let tables = sg_variable_ops::variable_ops(script, graph, "variablesState", &[])
        .unwrap_or_else(|| Err("variablesState".to_owned()))?;
    let nodes: Vec<String> = graph.nodes().map(scene_graph::types::encode_node).collect();
    let set = |ids: &mut dyn Iterator<Item = &scene_graph::types::JsString>| {
        JsValue::Set(ids.map(|i| JsValue::String(i.0.clone())).collect())
    };
    let index = JsValue::Map(
        graph
            .instance_index()
            .iter()
            .map(|(component, ids)| (JsValue::String(component.0.clone()), set(&mut ids.iter())))
            .collect(),
    );
    let mut images = JsObject::new();
    for (hash, bytes) in &graph.images {
        images.insert(hash.0.as_slice(), digest(bytes));
    }
    let map_of = |map: &indexmap::IndexMap<scene_graph::types::JsString, JsValue>| {
        JsValue::Map(
            map.iter()
                .map(|(k, v)| (JsValue::String(k.0.clone()), v.clone()))
                .collect(),
        )
    };
    let mut state = JsObject::new();
    state.insert("instanceIndex", index);
    state.insert("connectorIds", set(&mut graph.connector_ids().iter()));
    state.insert("images", JsValue::Object(images));
    state.insert(
        "figKiwiVersion",
        graph
            .fig_kiwi_version
            .map_or(JsValue::Null, JsValue::Number),
    );
    state.insert(
        "figSchemaDeflated",
        graph
            .fig_schema_deflated
            .as_deref()
            .map_or(JsValue::Null, digest),
    );
    state.insert(
        "documentColorSpace",
        JsValue::String(graph.document_color_space.0.clone()),
    );
    state.insert(
        "documentKind",
        JsValue::String(graph.document_kind.0.clone()),
    );
    state.insert("annotationCategories", map_of(&graph.annotation_categories));
    state.insert("enabledLibraries", map_of(&graph.enabled_libraries));
    Ok(format!(
        "{{\"rootId\":{},\"nodes\":[{}],\"tables\":{},\"state\":{}}}",
        enc(&JsValue::String(graph.root_id().0.clone())),
        nodes.join(","),
        tables,
        enc(&JsValue::Object(state))
    ))
}

/// `readerDiagnostics(graph)`: a missing-target property report whose path names layers the file
/// holds is a stale target.
fn reader_diagnostics(session: &Session) -> R<JsValue> {
    let mut out = Vec::new();
    for entry in session.diagnostics() {
        let mut entry = entry.clone();
        if entry.get("kind").and_then(Value::as_str) == Some("property")
            && let Some(diagnostic) = entry.get_mut("diagnostic")
        {
            let missing =
                diagnostic.get("reason").and_then(Value::as_str) == Some("missing-target");
            let path = diagnostic.get("path").and_then(Value::as_array);
            let all_exist = path.is_some_and(|path| {
                !path.is_empty()
                    && path.iter().all(|guid| {
                        let id = format!(
                            "{}:{}",
                            number_text(guid.get("sessionID")),
                            number_text(guid.get("localID"))
                        );
                        session
                            .graph
                            .node(&scene_graph::types::JsString::from(id.as_str()))
                            .is_some()
                    })
            });
            if missing && all_exist {
                // `{ ...diagnostic, reason: 'stale-target' }`: the key keeps its place.
                diagnostic["reason"] = Value::String("stale-target".to_owned());
            }
        }
        out.push(js_of(&entry)?);
    }
    Ok(JsValue::Array(out))
}

fn number_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        _ => "undefined".to_owned(),
    }
}

fn checkpoint_js(session: &Session) -> R<JsValue> {
    let c = session.checkpoint()?;
    let text = |id: &scene_graph::types::JsString| JsValue::String(id.0.clone());
    let pair = |a: JsValue, b: JsValue| JsValue::Array(vec![a, b]);
    let components = c
        .components
        .iter()
        .map(|(id, checkpoint)| {
            let nodes = checkpoint
                .nodes
                .iter()
                .map(|node| {
                    JsValue::Object(object([
                        ("path", JsValue::Array(node.path.iter().map(text).collect())),
                        ("nodeId", text(&node.node_id)),
                        (
                            "mainComponentId",
                            match &node.main_component_id {
                                Some(Some(id)) => text(id),
                                Some(None) => JsValue::Null,
                                None => JsValue::Undefined,
                            },
                        ),
                    ]))
                })
                .collect();
            pair(
                text(id),
                JsValue::Object(object([
                    ("rootId", text(&checkpoint.root_id)),
                    ("nodes", JsValue::Array(nodes)),
                ])),
            )
        })
        .collect();
    Ok(JsValue::Object(object([
        ("nextImportedId", JsValue::Number(c.next_imported_id as f64)),
        (
            "sources",
            JsValue::Array(
                c.sources
                    .iter()
                    .map(|(a, b)| pair(text(a), text(b)))
                    .collect(),
            ),
        ),
        (
            "componentIds",
            JsValue::Array(
                c.component_ids
                    .iter()
                    .map(|(a, b)| pair(JsValue::string(a), text(b)))
                    .collect(),
            ),
        ),
        (
            "savedSizeNodeIds",
            JsValue::Array(c.saved_size_node_ids.iter().map(text).collect()),
        ),
        (
            "loadedPageIds",
            JsValue::Array(
                c.loaded_page_ids
                    .iter()
                    .map(|s| JsValue::string(s))
                    .collect(),
            ),
        ),
        ("components", JsValue::Array(components)),
    ])))
}

/// `openFigDocument(op, fallback, tablesOf)`.
pub fn open_document(script: &mut Script, op: Op<'_>, fallback: Populate) -> R<String> {
    let populate = populate_of(op, fallback)?;
    let bytes = file_of(op)?;
    let name = optional_text(op, "name")?
        .map(|t| String::from_utf16_lossy(&t.0))
        .unwrap_or_else(|| "doc".to_owned());
    let opened = archive_of(&bytes).and_then(|archive| Session::open(archive, populate));
    let mut session = match opened {
        Ok(session) => session,
        Err(error) => {
            return Ok(format!(
                "{{\"error\":{}}}",
                enc(&JsValue::string(&script_error(error)))
            ));
        }
    };
    let result = (|| {
        let dump = graph_dump(script, &mut session)?;
        let diagnostics = reader_diagnostics(&session)?;
        let pages = JsValue::Array(
            session
                .pages
                .iter()
                .map(|page| {
                    JsValue::Object(object([
                        ("sourceId", JsValue::string(&page.id)),
                        ("name", JsValue::string(&page.name)),
                        (
                            "position",
                            page.position
                                .as_ref()
                                .map_or(JsValue::Null, |p| JsValue::string(p)),
                        ),
                        ("internalOnly", JsValue::Bool(page.internal_only)),
                    ]))
                })
                .collect(),
        );
        Ok(format!(
            "{{\"graph\":{dump},\"diagnostics\":{},\"pages\":{},\"checkpoint\":{}}}",
            enc(&diagnostics),
            enc(&pages),
            enc(&checkpoint_js(&session)?)
        ))
    })();
    OPENED.with(|opened| {
        let mut opened = opened.borrow_mut();
        opened.retain(|(n, _)| *n != name);
        opened.push((name, session));
    });
    result
}

/// `figPopulatePage`: loads one more page of an opened document, and returns the graph as it
/// stands. A load that fails is its error text.
pub fn populate_page(script: &mut Script, op: Op<'_>) -> R<String> {
    let name = optional_text(op, "name")?
        .map(|t| String::from_utf16_lossy(&t.0))
        .unwrap_or_else(|| "doc".to_owned());
    let source = sg_script::read::text(op, "sourceId")?;
    let source = String::from_utf16_lossy(&source.0);
    let mut session = OPENED
        .with(|opened| {
            let mut opened = opened.borrow_mut();
            let at = opened.iter().position(|(n, _)| *n == name)?;
            Some(opened.remove(at))
        })
        .ok_or_else(|| invalid(format!("no opened document \"{name}\"")))?;
    let result = (|| {
        let page_id = session
            .1
            .graph_page_id(&source)
            .map_or_else(|| source.clone(), |id| String::from_utf16_lossy(&id.0));
        let Some(source) = session
            .1
            .pages
            .iter()
            .find(|page| {
                session
                    .1
                    .graph_page_id(&page.id)
                    .is_some_and(|id| String::from_utf16_lossy(&id.0) == page_id)
            })
            .map(|page| page.id.clone())
        else {
            return Ok(format!(
                "{{\"error\":{}}}",
                enc(&JsValue::string(&format!(
                    "Error: Unknown graph page {page_id}"
                )))
            ));
        };
        let populated = !session.1.checkpoint()?.loaded_page_ids.contains(&source);
        if let Err(error) = session.1.load_page(&source) {
            return Ok(format!(
                "{{\"error\":{}}}",
                enc(&JsValue::string(&script_error(error)))
            ));
        }
        let dump = graph_dump(script, &mut session.1)?;
        let diagnostics = reader_diagnostics(&session.1)?;
        Ok(format!(
            "{{\"populated\":{populated},\"graph\":{dump},\"diagnostics\":{},\"checkpoint\":{}}}",
            enc(&diagnostics),
            enc(&checkpoint_js(&session.1)?)
        ))
    })();
    OPENED.with(|opened| opened.borrow_mut().push(session));
    result
}

/// Runs `f` on the graph of the document opened as `name`.
pub fn with_opened<T>(name: &str, f: impl FnOnce(&Graph) -> R<T>) -> R<T> {
    OPENED.with(|opened| {
        let opened = opened.borrow();
        let (_, session) = opened
            .iter()
            .find(|(n, _)| n == name)
            .ok_or_else(|| invalid(format!("no opened document \"{name}\"")))?;
        f(&session.graph)
    })
}

/// `ioReadDocument` for a `.fig`: the registry's reader opens the first page.
pub fn read_document(script: &mut Script, op: Op<'_>) -> R<String> {
    let opened = open_document(script, op, Populate::FirstPage)?;
    Ok(format!("{{\"sourceFormat\":\"fig\",\"opened\":{opened}}}"))
}
