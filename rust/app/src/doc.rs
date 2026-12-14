//! `loadDocument` on the Rust engine. A `.fig` archive opens into a `fig-session` Graph with its
//! first page loaded (the IO registry's fig reader), and loads the pages the CLI's
//! `prepareDocumentForRPC` asks for. A `.pen` document is read by core-editor's E9 reader
//! (`core_editor::e9::read_pen_document`) on a graph whose ids come from the reader's own
//! counter, as the TS read draws them. The other readers are not wired yet.

use crate::fsx;
use fig_kiwi::canvas::parse_fig_buffer;

use fig_session::{Archive, Populate, Session};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot};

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

/// Whether `path` is `folder` or below it.
fn within(folder: &str, path: &str) -> bool {
    path == folder || path.starts_with(&format!("{folder}/"))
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

    pub fn graph_mut(&mut self) -> &mut Graph {
        match (&mut self.session, &mut self.read) {
            (Some(session), _) => &mut session.graph,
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

    /// The `.pen` reader of `readDocument`, then `computeAllLayouts`, with the CLI host's file
    /// access (`documentAssetReader`, `documentImportOpener`) for files that do not exist: every
    /// image and import the read asks for is missing. A read that names a file that does exist,
    /// which the TS host would read, is declined (`Ok(Err(why))`), as is a read that fails.
    /// `shown` is the path as the user gave it, for the read warnings.
    pub fn open_pen(name: &str, text: &str, shown: &str) -> Result<Result<Doc, String>, String> {
        // `loadDocument` measures a format that lays out as it is read (`headless.ts`
        // `measureTextHeadlessly`): the bundled faces' paragraphs size its text from the read on.
        core_font_host::install_shared()?;
        // `ids.ts` seeds each process with a random session from 2 up, so the layers a process
        // adds never share an ID with a copy another process wrote; the parity hooks pin it.
        if pen::read::ids::session() == 0 {
            use std::hash::BuildHasher as _;
            let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
            std::hash::Hasher::write_u64(&mut hasher, 0);
            let session = 2 + std::hash::Hasher::finish(&hasher) % 0x7fff_fffe;
            pen::read::ids::reset(session);
        }
        let mut graph = core_editor::e9::fresh_pen_graph()?;
        // The host reads the images and libraries the document names, confined the way the TS
        // host confines them: its own folder, or the working directory when the document is in
        // it, reached through no link that leaves it.
        let folder = fsx::realpath(
            &std::path::Path::new(name)
                .parent()
                .map(|parent| parent.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .unwrap_or_default();
        let cwd = fsx::realpath(".").unwrap_or_default();
        let root = if within(&cwd, &folder) {
            cwd
        } else {
            folder.clone()
        };
        let resolve = |path: &str| -> Option<String> {
            let joined = if std::path::Path::new(path).is_absolute() {
                path.to_owned()
            } else {
                format!("{folder}/{path}")
            };
            fsx::realpath(&joined)
        };
        let mut read_asset = |path: &str| -> Option<Vec<u8>> {
            let target = resolve(path)?;
            if !within(&folder, &target) {
                return None;
            }
            fsx::read(&target).ok()
        };
        let mut open_import = |path: &str| -> Option<(String, Vec<u8>)> {
            let target = resolve(path)?;
            if !within(&root, &target) || !target.to_lowercase().ends_with(".pen") {
                return None;
            }
            let bytes = fsx::read(&target).ok()?;
            Some((target, bytes))
        };
        let read = match core_editor::e9::read_pen_document(
            &mut graph,
            Some(name.to_owned()),
            text,
            &mut read_asset,
            &mut open_import,
        ) {
            Ok(warnings) => js_value::to_marker_json(&js_value::JsValue::Array(warnings)),
            Err(error) => {
                let mut why = error;
                why.truncate(300);
                return Ok(Err(format!("pen read: {why}")));
            }
        };
        let read: serde_json::Value = serde_json::from_str(&read).map_err(|e| e.to_string())?;
        let mut warnings = Vec::new();
        for warning in read.as_array().map_or(&[][..], Vec::as_slice) {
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
        let mut doc = Doc {
            session: None,
            read: Some(graph),
            layout: core_editor::layout::State::default(),
            // The text of a `.pen` is measured as the TS reads it (`measureTextHeadlessly`), so its
            // geometry is the app's.
            layout_gap: None,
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

    /// `computeAllLayouts(graph)` on the whole document.
    pub fn relayout(&mut self) -> Result<(), String> {
        self.layout(None)
    }

    /// `mermaidFormat.readDocument` (`mermaidToSceneGraph`): a fresh graph with the flowchart's
    /// layers on its first page, laid out by `addFlowchart`.
    pub fn open_mermaid(text: &str) -> Result<Doc, String> {
        let chart =
            mermaid::parse_flowchart(text).map_err(|error| format!("mermaid read: {error}"))?;
        let mut graph = core_editor::e9::fresh_pen_graph()?;
        let page = graph
            .get_pages(false)
            .into_iter()
            .next()
            .ok_or_else(|| "A new document has no page".to_owned())?;
        if let Some(title) = &chart.title {
            graph.update_node(
                &page,
                NodePatch(vec![NodeField::Name(Slot::Value(JsString::from(
                    title.as_str(),
                )))]),
            )?;
        }
        core_mermaid_layers::add_flowchart(
            &mut graph,
            &page,
            &chart,
            core_mermaid_layers::Placement::default(),
        )?;
        let mut doc = Doc::from_graph(graph);
        doc.layout_gap = Some("mermaid text measured with CanvasKit (render parity)".into());
        Ok(doc)
    }

    /// A document on a graph the caller built, such as the HTML reader's layers.
    pub fn from_graph(graph: Graph) -> Doc {
        Doc {
            session: None,
            read: Some(graph),
            layout: core_editor::layout::State::default(),
            layout_gap: None,
            read_warnings: Vec::new(),
        }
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
