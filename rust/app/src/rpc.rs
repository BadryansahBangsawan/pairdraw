//! The read commands of `packages/core/src/rpc/read-commands.ts` on the Rust graph (`info`,
//! `pages`, `tree`, `find`), and the CLI's printing of their results.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};

use crate::Out;
use crate::doc::{self, Doc};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begin_cli_tool_ignores_events_from_loading() {
        core_editor::edit_scope::reset();
        let mut next = 0u64;
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let mut graph = Graph::new(ids).expect("graph");
        let root = graph.root_id().clone();
        let page = graph
            .create_node("CANVAS", &root, &scene_graph::types::NodePatch::default())
            .expect("page");
        graph
            .create_node("TEXT", &page, &scene_graph::types::NodePatch::default())
            .expect("text");
        let mut doc = crate::doc::Doc::from_graph(graph);
        begin_cli_tool(&mut doc);
        core_editor::edit_scope::pump(doc.graph_mut());
        assert!(
            core_editor::edit_scope::text_ids(doc.graph()).is_empty(),
            "load events must not belong to the call's impact"
        );
        core_editor::edit_scope::end_call(doc.graph_mut());
        core_editor::edit_scope::reset();
    }
}

/// `startPendingLayout` for a fresh CLI tool session.
pub fn reset_tool_pending_layout() {
    core_editor::edit_scope::reset();
}

/// `flushPendingLayout(graph)` before a CLI save or preview: lays out the edits recorded since
/// the last read and feeds the archive tracker.
pub fn flush_tool_pending_layout(doc: &mut Doc) {
    let _ = core_editor::edit_scope::fresh_read_graph(doc.graph_mut());
    let _ = doc.drain_graph_events();
}

/// `Math.round`.
pub fn js_round(x: f64) -> f64 {
    let r = (x + 0.5).floor();
    if r == 0.0 { 0.0 } else { r }
}

/// `formatType`.
pub fn format_type(kind: &str) -> String {
    match kind {
        "FRAME" => "frame".into(),
        "RECTANGLE" => "rect".into(),
        "ROUNDED_RECTANGLE" => "rounded-rect".into(),
        "ELLIPSE" => "ellipse".into(),
        "TEXT" => "text".into(),
        "COMPONENT" => "component".into(),
        "COMPONENT_SET" => "component-set".into(),
        "INSTANCE" => "instance".into(),
        "GROUP" => "group".into(),
        "VECTOR" => "vector".into(),
        "LINE" => "line".into(),
        "POLYGON" => "polygon".into(),
        "STAR" => "star".into(),
        "BOOLEAN_OPERATION" => "boolean".into(),
        "SECTION" => "section".into(),
        "CANVAS" => "page".into(),
        other => other.to_lowercase(),
    }
}

/// agentfmt's `entity`.
pub fn entity(kind: &str, name: &str, id: &str) -> String {
    let id = if id.is_empty() {
        String::new()
    } else {
        format!(" ({id})")
    };
    format!("[{kind}] \"{name}\"{id}")
}

/// agentfmt's `histogram`: a label and its count behind a bar, with a tag and a mark after it.
pub fn histogram(items: &[HistogramItem], unit: &str) -> String {
    let lines: Vec<String> = items
        .iter()
        .map(|item| {
            let bar = "█".repeat((item.value / 10.0).ceil().clamp(0.0, 30.0) as usize);
            let tag = match item.tag.as_deref() {
                Some(tag) if !tag.is_empty() => format!(" ({tag})"),
                _ => String::new(),
            };
            let suffix = if item.marked { " ⚠" } else { "" };
            let value = crate::jsjson::number(item.value);
            format!("{}  {bar} {value}{unit}{tag}{suffix}", item.label)
        })
        .collect();
    lines.join("\n")
}

#[derive(Default)]
pub struct HistogramItem {
    pub label: String,
    pub value: f64,
    pub tag: Option<String>,
    /// The `⚠` behind a value off the grid.
    pub marked: bool,
}

/// agentfmt's `summary`: the counts over zero.
pub fn summary<'a>(counts: impl IntoIterator<Item = (&'a str, f64)>) -> String {
    let counts: Vec<String> = counts
        .into_iter()
        .filter(|(_, count)| *count > 0.0)
        .map(|(label, count)| format!("{} {label}", crate::jsjson::number(count)))
        .collect();
    counts.join(", ")
}

/// A result's list, or none.
pub fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// A result's number, as JavaScript prints it.
pub fn count_text(value: &Value) -> String {
    crate::jsjson::number(value.as_f64().unwrap_or(0.0))
}

fn counts(value: &Value) -> Vec<(&str, f64)> {
    value
        .as_object()
        .into_iter()
        .flatten()
        .map(|(key, count)| (key.as_str(), count.as_f64().unwrap_or(0.0)))
        .collect()
}

/// `commands/info.ts`.
pub fn print_info(data: &Value, out: &mut Out) {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    out.line("");
    out.line(&format!(
        "  {} pages, {} nodes",
        count_text(&data["pages"]),
        count_text(&data["totalNodes"])
    ));
    out.line("");
    let pages: Vec<HistogramItem> = counts(&data["pageCounts"])
        .into_iter()
        .map(|(label, value)| HistogramItem {
            label: label.to_owned(),
            value,
            ..HistogramItem::default()
        })
        .collect();
    out.line(&histogram(&pages, "nodes"));
    out.line("");
    out.line(&summary(counts(&data["types"])));
    let fonts: Vec<String> = items(&data["fonts"]).iter().map(text).collect();
    if !fonts.is_empty() {
        out.line("");
        out.line(&format!("Fonts: {}", fonts.join(", ")));
    }
    // What the reader could not use, named by the components a person would look at.
    let notes: Vec<String> = items(&data["diagnostics"])
        .iter()
        .map(|entry| format!("{} ×{}", text(&entry["kind"]), count_text(&entry["count"])))
        .collect();
    if !notes.is_empty() {
        let components = items(&data["diagnosticComponents"]);
        let top: Vec<String> = components
            .iter()
            .take(3)
            .map(|c| text(&c["name"]))
            .collect();
        let more = components.len() - top.len();
        let mut names = String::new();
        if !top.is_empty() {
            names = format!("; {}", top.join(", "));
        }
        if more > 0 {
            names.push_str(&format!(" (+{more} more)"));
        }
        out.line("");
        out.line(&format!("Reader notes: {}{names}", notes.join(", ")));
    }
    out.line("");
}

/// `colorToHex` for a `NodeResult` fill color.
fn color_hex(color: &Value) -> Option<String> {
    color.get("r")?;
    sg_color::color_to_hex(color.clone()).ok()
}

/// agentfmt's `node`: the entity line and its details, as `commands/node.ts` lists them.
pub fn format_node(data: &Value) -> String {
    let text = |key: &str| data.get(key).and_then(Value::as_str).unwrap_or("");
    let number = |key: &str| data.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let js = crate::jsjson::number;
    let mut lines = vec![entity(&format_type(text("type")), text("name"), text("id"))];
    lines.push(format!(
        "  box: {}×{} at ({}, {})",
        js(number("width")),
        js(number("height")),
        js(number("x")),
        js(number("y"))
    ));
    if let Some(parent) = data.get("parent").filter(|parent| parent.is_object()) {
        lines.push(format!(
            "  parent: {} ({})",
            parent["name"].as_str().unwrap_or(""),
            parent["id"].as_str().unwrap_or("")
        ));
    }
    if let Some(value) = data.get("text").and_then(Value::as_str)
        && !value.is_empty()
    {
        lines.push(format!("  text: {value}"));
    }
    if let Some(fills) = data.get("fills").and_then(Value::as_array)
        && let Some(fill) = fills.iter().find(|fill| {
            fill["type"].as_str() == Some("SOLID") && fill["visible"].as_bool() == Some(true)
        })
        && let Some(hex) = color_hex(&fill["color"])
    {
        let opacity = fill["opacity"].as_f64().unwrap_or(1.0);
        lines.push(format!(
            "  fill: {}",
            if opacity < 1.0 {
                format!("{hex} {}%", js(js_round(opacity * 100.0)))
            } else {
                hex
            }
        ));
    }
    if number("cornerRadius") != 0.0 {
        lines.push(format!("  radius: {}px", js(number("cornerRadius"))));
    }
    if number("rotation") != 0.0 {
        lines.push(format!("  rotate: {}°", js(js_round(number("rotation")))));
    }
    if number("opacity") < 1.0 {
        lines.push(format!("  opacity: {}", js(number("opacity"))));
    }
    if data["visible"].as_bool() == Some(false) {
        lines.push("  visible: false".into());
    }
    if data["locked"].as_bool() == Some(true) {
        lines.push("  locked: true".into());
    }
    if let Some(family) = data.get("fontFamily").and_then(Value::as_str)
        && !family.is_empty()
    {
        lines.push(format!("  font: {}px {family}", js(number("fontSize"))));
    }
    if let Some(layout) = data.get("layoutMode").and_then(Value::as_str)
        && layout != "NONE"
    {
        lines.push(format!("  layout: {}", layout.to_lowercase()));
    }
    if number("children") > 0.0 {
        lines.push(format!("  children: {}", js(number("children"))));
    }
    if let Some(bound) = data.get("boundVariables").and_then(Value::as_object) {
        for (field, name) in bound {
            lines.push(format!("  var:{field}: {}", name.as_str().unwrap_or("")));
        }
    }
    lines.join("\n")
}

/// The Figma API of a call, on the page and selection the call before it left.
fn tools_create(doc: &Doc) -> Value {
    let mut create = json!({ "op": "toolsCreate" });
    if let Some(page) = &doc.current_page {
        create["pageId"] = Value::from(doc::text(page));
    }
    if !doc.selection.is_empty() {
        create["selection"] = doc.selection.iter().map(doc::text).collect();
    }
    create
}

/// Runs tool operations on the document's graph, as `query` runs its `toolRun` script: the graph
/// moves into an editor for the run, and the `swapDocGraph` operation at both ends moves it back.
pub fn run_tool_ops(doc: &mut Doc, calls: &[Value]) -> Result<Vec<Value>, String> {
    // A tool result prints in the property order TS's object holds (MCP's `v_to_json`).
    let calls: Vec<Value> = calls
        .iter()
        .cloned()
        .map(|mut call| {
            if call.get("op").and_then(Value::as_str) == Some("toolRun")
                && let Some(object) = call.as_object_mut()
            {
                // The CLI reports `error.message`, not the driver's `Class: message`.
                object.insert("op".to_owned(), Value::String("toolRunCli".to_owned()));
                object.insert("ordered".to_owned(), Value::Bool(true));
            }
            call
        })
        .collect();
    if calls.len() != 1 {
        let mut ops = Vec::with_capacity(calls.len() + 4);
        ops.push(json!({ "op": "swapDocGraph" }));
        ops.push(json!({ "op": "editorCreate" }));
        ops.push(tools_create(doc));
        ops.push(json!({ "op": "syncHostFonts" }));
        ops.extend(calls.iter().cloned());
        ops.push(json!({ "op": "swapDocGraph" }));
        return run_tool_script(doc, &ops);
    }
    let call = &calls[0];
    let is_tool = call.get("op").and_then(Value::as_str) == Some("toolRunCli");
    if !is_tool {
        let ops = vec![
            json!({ "op": "swapDocGraph" }),
            json!({ "op": "editorCreate" }),
            tools_create(doc),
            json!({ "op": "syncHostFonts" }),
            call.clone(),
            json!({ "op": "swapDocGraph" }),
        ];
        return run_tool_script(doc, &ops);
    }
    // `runHeadlessTool`'s `editDocument` around a CLI core tool call: the shared edit scope runs
    // the tool's fresh reads and post-steps (font readiness, text sizing, component sync) and
    // keeps its writes pending for the next call.
    let _ = doc.drain_graph_events();
    core_editor::edit_scope::begin_call();
    let ops = vec![
        json!({ "op": "swapDocGraph" }),
        json!({ "op": "editorCreate" }),
        tools_create(doc),
        json!({ "op": "syncHostFonts" }),
        call.clone(),
        json!({ "op": "toolState" }),
        json!({ "op": "swapDocGraph" }),
    ];
    let results = match run_tool_script(doc, &ops) {
        Ok(results) => results,
        Err(error) => {
            let g = doc.graph_mut();
            core_editor::edit_scope::end_call(g);
            let _ = doc.drain_graph_events();
            return Err(error);
        }
    };
    if let Some(state) = results.get(4).and_then(|result| result.get("ok")) {
        doc.current_page = state["page"].as_str().map(JsString::from);
        doc.selection = items(&state["selection"])
            .iter()
            .filter_map(|id| id.as_str().map(JsString::from))
            .collect();
    }
    // A tool that threw reports an op error (`{"error": ...}`); a tool that returned `{ error }`
    // comes back as `{"ok": {"error": ...}}` and runs the post-steps, as TS's `editDocument` does.
    if results
        .get(3)
        .and_then(|result| result.get("error"))
        .is_some()
    {
        let g = doc.graph_mut();
        core_editor::edit_scope::end_call(g);
        let _ = doc.drain_graph_events();
        return Ok(results);
    }
    finish_cli_tool(doc)?;
    Ok(results)
}

/// Runs `editDocument`'s post-steps on the document's graph after a CLI tool call (also when the
/// tool returned an `{ error }` result): resolve the touched text's faces, size auto-resizing
/// text, sync edited components, and leave the post-step writes pending for the next read.
pub(crate) fn finish_cli_tool(doc: &mut Doc) -> Result<(), String> {
    {
        let (g, state) = doc.graph_and_layout();
        core_editor::edit_scope::pump(g);
        let text_ids = core_editor::edit_scope::text_ids(g);
        if !text_ids.is_empty() {
            if let Ok(host) = core_font_host::process_host() {
                host.borrow_mut()
                    .resolve_graph_fonts(g, &text_ids, "", false)?;
            }
            core_editor::edit_scope::size_text(g, &text_ids);
        }
        core_editor::edit_scope::sync_components(g, state)?;
        core_editor::edit_scope::end_call(g);
    }
    let _ = doc.drain_graph_events();
    Ok(())
}

/// Drains the graph journal from loading, then starts a CLI core-tool call's edit scope.
pub(crate) fn begin_cli_tool(doc: &mut Doc) {
    // Events still in the journal (the document load and its layout) belong to no call, as
    // `run_tool_ops` drains them before `editDocument`'s scope opens.
    let _ = doc.drain_graph_events();
    core_editor::edit_scope::begin_call();
}

/// A CLI core tool that did not complete: its writes stay pending for the next read.
pub(crate) fn fail_cli_tool(doc: &mut Doc) {
    core_editor::edit_scope::end_call(doc.graph_mut());
    let _ = doc.drain_graph_events();
}

/// A CLI fresh read outside a script run (`tool call render`'s body): flushes pending layout.
pub(crate) fn fresh_read_cli_tool(doc: &mut Doc) -> Result<(), String> {
    core_editor::edit_scope::fresh_read_graph(doc.graph_mut())
}

/// An empty stand-in graph while a script holds the document's own; its ids come from a local
/// counter so building it never consumes the process allocator's ids (TS has no such graph).
fn placeholder_graph() -> Result<Graph, String> {
    let mut next = 0u64;
    let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        next += 1;
        format!("0:{next}")
    }));
    Graph::new(ids).map_err(|error| error.to_string())
}

fn run_tool_script(doc: &mut Doc, ops: &[Value]) -> Result<Vec<Value>, String> {
    let script_text = serde_json::to_string(&ops).map_err(|error| error.to_string())?;
    let placeholder = placeholder_graph()?;
    let held = std::mem::replace(doc.graph_mut(), placeholder);
    QUERY_GRAPH.with(|cell| *cell.borrow_mut() = Some(held));
    let run_result = sg_script::run_graph_script_with(&script_text, query_extra_ops);
    QUERY_GRAPH.with(|cell| {
        if let Some(restored) = cell.borrow_mut().take() {
            *doc.graph_mut() = restored;
        }
    });
    let output = run_result?;
    let parsed: Value = crate::jsjson::parse(&output).map_err(|error| error.to_string())?;
    let mut results: Vec<Value> = parsed["results"].as_array().cloned().unwrap_or_default();
    // The internal `syncHostFonts` op sits before the calls; keep the caller's result indices.
    if results.len() > 3 {
        results.remove(3);
    }
    Ok(results)
}

/// Applies lint fixes on the document's graph through an editor, as `editorApplyLintFixes` does;
/// returns how many were applied.
pub fn run_lint_fixes(doc: &mut Doc, requests: &Value) -> Result<f64, String> {
    let ops = vec![
        json!({ "op": "swapDocGraph" }),
        json!({ "op": "editorCreate" }),
        json!({ "op": "editorApplyLintFixes", "requests": requests }),
        json!({ "op": "swapDocGraph" }),
    ];
    let script_text = serde_json::to_string(&ops).map_err(|error| error.to_string())?;
    let placeholder = placeholder_graph()?;
    let held = std::mem::replace(doc.graph_mut(), placeholder);
    QUERY_GRAPH.with(|cell| *cell.borrow_mut() = Some(held));
    let run_result = sg_script::run_graph_script_with(&script_text, lint_fix_extra_ops);
    QUERY_GRAPH.with(|cell| {
        if let Some(restored) = cell.borrow_mut().take() {
            *doc.graph_mut() = restored;
        }
    });
    let output = run_result?;
    let parsed: Value = crate::jsjson::parse(&output).map_err(|error| error.to_string())?;
    let results = parsed["results"].as_array().cloned().unwrap_or_default();
    let result = results.get(2).cloned().unwrap_or(Value::Null);
    if let Some(error) = result.get("error").and_then(Value::as_str) {
        return Err(core_editor::error::message_text(error).to_owned());
    }
    Ok(result["ok"].as_f64().unwrap_or(0.0))
}

fn lint_fix_extra_ops(
    script: &mut sg_script::Script,
    g: &mut Graph,
    name: &str,
    op: sg_script::Op<'_>,
) -> Option<Result<String, String>> {
    if name == "swapDocGraph" {
        QUERY_GRAPH.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(held) = slot.take() {
                *slot = Some(std::mem::replace(g, held));
            }
        });
        return Some(Ok("null".to_owned()));
    }
    core_editor::driver::editor_ops(script, g, name, op, Some(core_editor::e7::ops))
}

std::thread_local! {
    static QUERY_GRAPH: std::cell::RefCell<Option<Graph>> = const { std::cell::RefCell::new(None) };
}

fn query_extra_ops(
    script: &mut sg_script::Script,
    g: &mut Graph,
    name: &str,
    op: sg_script::Op<'_>,
) -> Option<Result<String, String>> {
    if name == "swapDocGraph" {
        QUERY_GRAPH.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(held) = slot.take() {
                *slot = Some(std::mem::replace(g, held));
            }
        });
        return Some(Ok("null".to_owned()));
    }
    if name == "syncHostFonts" {
        return Some(sync_tool_fonts(script));
    }
    if name == "toolState" {
        return Some(core_editor::driver::with_editor(script, |e| {
            let page = e.figma_current_page();
            let selection: Vec<String> = e.figma_selection()?.iter().map(doc::text).collect();
            Ok(json!({ "page": page.as_ref().map(doc::text), "selection": selection }).to_string())
        }));
    }
    if name == "toolRunCli" {
        let asked = op.iter().find_map(|(key, value)| match value {
            js_json::Json::Str(asked) if String::from_utf16_lossy(key) == "name" => {
                Some(String::from_utf16_lossy(asked))
            }
            _ => None,
        });
        if let Some(tool) = asked.and_then(|name| crate::tools::find(&name)) {
            return Some(
                core_editor::e10::run_tool(script, g, op, &tool)
                    .map_err(|error| core_editor::error::message_text(&error).to_owned()),
            );
        }
        return core_editor::e10::ops_cli(script, g, name, op);
    }
    core_editor::driver::editor_ops(script, g, name, op, Some(core_editor::e10::ops))
}

/// Gives the E10 font state the session's process font host: its loaded faces and their sources,
/// and a loader for faces a tool asks for (`fontManager` in TS is the host itself).
pub(crate) fn sync_tool_fonts(script: &mut sg_script::Script) -> Result<String, String> {
    let Some(host) = core_font_host::shared() else {
        return Ok("null".to_owned());
    };
    let families = host.borrow().list_families();
    let entries: Vec<(String, String, Option<String>, Vec<u8>)> = host
        .borrow()
        .loaded_entries()
        .into_iter()
        .map(|(family, style, source, data)| {
            (
                family,
                style,
                source.map(|source| source.as_str().to_owned()),
                data.bytes().to_vec(),
            )
        })
        .collect();
    core_editor::driver::with_editor(script, |e| {
        let host_for_loader = host.clone();
        e.e10
            .font_manager
            .borrow_mut()
            .set_host_loader(std::rc::Rc::new(move |family: &str, style: &str| {
                let mut host = host_for_loader.borrow_mut();
                if !host.load_font(family, style, "").unwrap_or(false) {
                    return None;
                }
                let source = host
                    .loaded_font_source(family, style)
                    .map(|source| source.as_str().to_owned());
                let bytes = host.loaded_data(family, style)?;
                Some((bytes, source))
            }));
        let mut manager = e.e10.font_manager.borrow_mut();
        for (family, style, source, bytes) in entries {
            manager.mark_host_face(&family, &style, bytes, source);
            let pair = (family, style);
            if !e.e10.loaded_fonts.contains(&pair) {
                e.e10.loaded_fonts.push(pair);
            }
        }
        manager.set_host_families(families);
        Ok(())
    })?;
    Ok("null".to_owned())
}
