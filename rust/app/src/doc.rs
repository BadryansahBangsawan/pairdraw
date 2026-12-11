//! `loadDocument` on the Rust engine. A `.fig` archive opens into a `fig-session` Graph with its
//! first page loaded (the IO registry's fig reader), and loads the pages the CLI's
//! `prepareDocumentForRPC` asks for. A `.pen` document is read by core-editor's E9 reader, which
//! is reachable only through its script driver (`core_editor::e9::ops`): the CLI runs a two-op
//! script and takes the graph the read made. The other readers are not wired yet.

use fig_kiwi::canvas::parse_fig_buffer;
use std::cell::RefCell;
use std::rc::Rc;

use fig_session::{Archive, Populate, Session};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, SceneNode};
use sg_script::{Op, Script};

pub fn text(s: &JsString) -> String {
    String::from_utf16_lossy(&s.0)
}

/// An opened document: a `.fig` session, or the graph another reader made.
pub struct Doc {
    session: Option<Session>,
    read: Option<Graph>,
    layout: core_editor::layout::State,
    /// Set when a layout pass met an engine piece not ported yet: the graph's structure is
    /// right, its geometry may not be.
    pub layout_gap: Option<String>,
    /// Set when the ids the read generated (pages, collections, variables) differ from the TS
    /// read's: the Rust `.pen` read draws 2 fewer ids from the generator than the TS one.
    pub generated_ids_gap: Option<String>,
    /// What `printReadWarnings` prints for the read, line by line.
    pub read_warnings: Vec<String>,
}

fn record_value(value: &js_value::JsValue) -> Result<serde_json::Value, String> {
    let encoded = pen::encode(value);
    let mut reader = serde_json::Deserializer::from_str(&encoded);
    reader.disable_recursion_limit();
    let parsed = <serde_json::Value as serde::Deserialize>::deserialize(&mut reader)
        .map_err(|e| e.to_string())?;
    reader.end().map_err(|e| e.to_string())?;
    Ok(parsed)
}

fn archive_of(bytes: &[u8]) -> Result<Archive, String> {
    let parsed = parse_fig_buffer(bytes, None)?;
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

impl Doc {
    /// The fig reader of `readDocument`: the first page loaded.
    pub fn open_fig(bytes: &[u8]) -> Result<Doc, String> {
        let archive = archive_of(bytes)?;
        let session = Session::open(archive, Populate::FirstPage)?;
        let mut doc = Doc {
            session: Some(session),
            read: None,
            layout: core_editor::layout::State::default(),
            layout_gap: None,
            generated_ids_gap: None,
            read_warnings: Vec::new(),
        };
        doc.layout(None)?;
        Ok(doc)
    }

    /// `graph.applyDerivedLayoutDuring(() => computeAllLayouts(graph, scope))`.
    fn layout(&mut self, scope: Option<&JsString>) -> Result<(), String> {
        let state = &mut self.layout;
        let graph = match (&mut self.session, &mut self.read) {
            (Some(session), _) => &mut session.graph,
            (None, Some(graph)) => graph,
            (None, None) => return Ok(()),
        };
        let result = graph.apply_derived_layout_during(|g| {
            core_editor::layout::compute_all_layouts(state, g, scope)
        });
        match result {
            Err(error) if error.starts_with("Unported") => {
                self.layout_gap.get_or_insert(error);
                Ok(())
            }
            other => other,
        }
    }

    fn loaded(&self) -> Vec<String> {
        self.session
            .as_ref()
            .and_then(|s| s.checkpoint().ok())
            .map(|c| c.loaded_page_ids.clone())
            .unwrap_or_default()
    }

    /// `populateFigPage` plus the layout of the page when it loaded.
    fn populate(&mut self, source: &str) -> Result<(), String> {
        if self.loaded().iter().any(|id| id == source) {
            return Ok(());
        }
        let Some(session) = self.session.as_mut() else {
            return Ok(());
        };
        session.load_page(source)?;
        let page = session.graph_page_id(source);
        self.layout(page.as_ref())
    }

    pub fn graph(&self) -> &Graph {
        match (&self.session, &self.read) {
            (Some(session), _) => &session.graph,
            (None, Some(graph)) => graph,
            // INFALLIBLE: every constructor sets one of the two.
            (None, None) => unreachable!("a document without a graph"),
        }
    }

    /// Reader diagnostics of the `.fig` session.
    pub fn has_diagnostics(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| !s.diagnostics().is_empty())
    }

    /// Runs core-editor script ops on the document's graph ([`run_ops_on`]).
    pub fn run_ops(
        &mut self,
        ops: Vec<serde_json::Value>,
    ) -> Result<Vec<serde_json::Value>, String> {
        match (&mut self.session, &mut self.read) {
            (Some(session), _) => run_ops_on(&mut session.graph, ops),
            (None, Some(graph)) => run_ops_on(graph, ops),
            (None, None) => Err("no graph".into()),
        }
    }

    /// The `.pen` reader of `readDocument`, then `computeAllLayouts`, with the CLI host's file
    /// access (`documentAssetReader`, `documentImportOpener`) for files that do not exist: every
    /// image and import the read asks for is missing. A read that names a file that does exist,
    /// which the TS host would read, is declined (`Ok(Err(why))`), as is a read that fails.
    /// `shown` is the path as the user gave it, for the read warnings.
    pub fn open_pen(name: &str, text: &str, shown: &str) -> Result<Result<Doc, String>, String> {
        let script = serde_json::json!([
            { "op": "ioReadDocument", "name": name, "data": text, "files": {}, "imports": {} },
            { "op": "cliTakeGraph" }
        ]);
        let output = sg_script::run_graph_script_with(&script.to_string(), cli_ops)?;
        let graph = TAKEN.with(|t| t.borrow_mut().take());
        let mut reader = serde_json::Deserializer::from_str(&output);
        reader.disable_recursion_limit();
        let parsed = <serde_json::Value as serde::Deserialize>::deserialize(&mut reader)
            .map_err(|e| e.to_string())?;
        let read = &parsed["results"][0]["ok"];
        if !read.is_object() {
            let mut why = parsed["results"][0].to_string();
            why.truncate(300);
            return Ok(Err(format!("pen read: {why}")));
        }
        let folder = std::path::Path::new(name)
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        let mut warnings = Vec::new();
        for warning in read["warnings"].as_array().map_or(&[][..], Vec::as_slice) {
            let list = |key: &str| -> Vec<String> {
                warning[key]
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|i| i.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let kind = warning["kind"].as_str().unwrap_or("");
            let named = match kind {
                "unresolved-imports" => list("paths"),
                "missing-image" => list("urls"),
                _ => Vec::new(),
            };
            if named
                .iter()
                .any(|path| path.contains('%') || folder.join(path).exists())
            {
                return Ok(Err(format!("pen read: {kind} names a file that exists")));
            }
            // `printReadWarnings`.
            warnings.push(match kind {
                "unknown-variable" => format!(
                    "⚠ {shown}: references variables it does not define ({}); they read as their fallbacks.",
                    list("names").join(", ")
                ),
                "missing-image" => format!(
                    "⚠ {shown}: names image files it cannot read ({}); their fills are left out.",
                    named.join(", ")
                ),
                "unknown-node" => format!(
                    "⚠ {shown}: uses node types it does not know ({}); they read as placeholder frames.",
                    list("types").join(", ")
                ),
                _ => format!(
                    "⚠ {shown}: could not open the libraries it imports ({}); their components read as placeholders.",
                    named.join(", ")
                ),
            });
        }
        let Some(graph) = graph else {
            return Ok(Err(format!("no graph: {}", parsed["results"][1])));
        };
        let mut doc = Doc {
            session: None,
            read: Some(graph),
            layout: core_editor::layout::State::default(),
            // The TS measures the text of a format laid out on read with CanvasKit and its fonts
            // (`measureTextHeadlessly`); the Rust read estimates it, so geometry is not reported.
            layout_gap: Some("pen text measured with CanvasKit (render parity)".into()),
            generated_ids_gap: Some("pen read: generated ids 2 lower than the TS read".into()),
            read_warnings: warnings,
        };
        doc.layout(None)?;
        Ok(Ok(doc))
    }

    /// `populateFigPage` of the graph page `page_id`.
    pub fn load_page(&mut self, page_id: &JsString) -> Result<(), String> {
        let Some(session) = &self.session else {
            return Ok(());
        };
        let source = session.pages.iter().find_map(|page| {
            (session.graph_page_id(&page.id).as_ref() == Some(page_id)).then(|| page.id.clone())
        });
        match source {
            Some(source) => self.populate(&source),
            None => Ok(()),
        }
    }

    /// `populateAllFigPages`.
    pub fn load_all(&mut self) -> Result<(), String> {
        // `populateAllFigPages`: every page `getPages()` lists, in graph order, then one layout.
        let loaded = self.loaded();
        let Some(session) = self.session.as_mut() else {
            return Ok(());
        };
        let pages: Vec<JsString> = session.graph.get_pages(false);
        let mut changed = false;
        for page in pages {
            let source = session.pages.iter().find_map(|p| {
                (session.graph_page_id(&p.id).as_ref() == Some(&page)).then(|| p.id.clone())
            });
            if let Some(source) = source
                && !loaded.contains(&source)
            {
                session.load_page(&source)?;
                changed = true;
            }
        }
        if changed {
            self.layout(None)?;
        }
        Ok(())
    }

    /// `graph.getPages()`.
    pub fn pages(&self) -> Vec<&SceneNode> {
        let graph = self.graph();
        graph
            .get_pages(false)
            .iter()
            .filter_map(|id| graph.node(id))
            .collect()
    }
}

thread_local! {
    /// The graph the `.pen` read script made, taken by its last op.
    static TAKEN: RefCell<Option<Graph>> = const { RefCell::new(None) };
}

/// E7's and E9's script ops, plus the CLI's own: `cliPutGraph` swaps the graph in [`TAKEN`]
/// into the script, and `cliTakeGraph` moves the script's graph out to [`TAKEN`].
fn cli_ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    match name {
        "cliPutGraph" => TAKEN.with(|t| match t.borrow_mut().as_mut() {
            Some(graph) => {
                std::mem::swap(g, graph);
                Some(Ok("null".into()))
            }
            None => Some(Err("no graph to put".into())),
        }),
        "cliTakeGraph" => {
            let mut counter = 0u64;
            let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
                counter += 1;
                format!("cli:{counter}")
            }));
            Some(match Graph::new(ids) {
                Ok(empty) => {
                    let graph = std::mem::replace(g, empty);
                    TAKEN.with(|t| *t.borrow_mut() = Some(graph));
                    Ok("null".into())
                }
                Err(error) => Err(format!("{error:?}")),
            })
        }
        _ => match core_editor::e7::ops(script, g, name, op) {
            Some(result) => Some(result),
            None => core_editor::e9::ops(script, g, name, op),
        },
    }
}

/// Runs `ops` on `graph` through the core-editor script driver, which is the only public way
/// into E7's and E9's operations, and gives the graph back with each op's result.
fn run_ops_on(
    graph: &mut Graph,
    ops: Vec<serde_json::Value>,
) -> Result<Vec<serde_json::Value>, String> {
    let mut script = vec![serde_json::json!({ "op": "cliPutGraph" })];
    let count = ops.len();
    script.extend(ops);
    script.push(serde_json::json!({ "op": "cliTakeGraph" }));
    let placeholder = {
        let mut counter = 0u64;
        let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            counter += 1;
            format!("cli:{counter}")
        }));
        Graph::new(ids).map_err(|e| format!("{e:?}"))?
    };
    TAKEN.with(|t| *t.borrow_mut() = Some(std::mem::replace(graph, placeholder)));
    let output =
        sg_script::run_graph_script_with(&serde_json::Value::Array(script).to_string(), cli_ops);
    // The script ends by taking its graph out: the document's own graph, swapped in at the start.
    match TAKEN.with(|t| t.borrow_mut().take()) {
        Some(back) => *graph = back,
        None => return Err("the script kept the graph".into()),
    }
    let output = output?;
    let mut reader = serde_json::Deserializer::from_str(&output);
    reader.disable_recursion_limit();
    let parsed = <serde_json::Value as serde::Deserialize>::deserialize(&mut reader)
        .map_err(|e| e.to_string())?;
    let results = parsed["results"].as_array().cloned().unwrap_or_default();
    if results.len() != count + 2 || results[0].get("ok").is_none() {
        return Err("the script did not run every op".into());
    }
    Ok(results[1..=count].to_vec())
}

pub fn name(node: &SceneNode) -> String {
    node.name.value().map(text).unwrap_or_default()
}

pub fn id(node: &SceneNode) -> String {
    node.id.value().map(text).unwrap_or_default()
}

pub fn kind(node: &SceneNode) -> String {
    node.type_
        .value()
        .map(|t| t.as_str().to_string())
        .unwrap_or_default()
}

pub fn children(node: &SceneNode) -> &[JsString] {
    node.child_ids.value().map_or(&[], Vec::as_slice)
}

pub fn num(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}
