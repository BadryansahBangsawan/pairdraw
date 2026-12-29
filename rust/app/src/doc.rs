//! `loadDocument` on the Rust engine. A `.fig` archive opens into a `fig-session` Graph with its
//! first page loaded (the IO registry's fig reader), and loads the pages the CLI's
//! `prepareDocumentForRPC` asks for. A `.pen` document is read by core-editor's E9 reader
//! (`core_editor::e9::read_pen_document`) on a graph whose ids come from the reader's own
//! counter, as the TS read draws them. The other readers are not wired yet.

use std::cell::RefCell;
use std::rc::Rc;

use crate::fsx;
use fig_session::{Populate, Session};
use scene_graph::scene::{Delivery, Flags, Graph};
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot};

pub fn text(s: &JsString) -> String {
    String::from_utf16_lossy(&s.0)
}

/// An opened document: a `.fig` session, or the graph another reader made.
pub struct Doc {
    session: Option<Session>,
    /// The archive the `.fig` session was opened from, for `writePatchedFigFile`.
    tracker: Option<core_editor::e9::ArchiveTracker>,
    read: Option<Graph>,
    layout: core_editor::layout::State,
    /// Set when a layout pass met an engine piece not ported yet: the graph's structure is
    /// right, its geometry may not be.
    pub layout_gap: Option<String>,
    /// What `printReadWarnings` prints for the read, line by line.
    pub read_warnings: Vec<String>,
    /// The page tools run on, once one was named or a tool switched to it (`figma.currentPage`).
    pub current_page: Option<JsString>,
    /// The layers the last tool left selected.
    pub selection: Vec<JsString>,
}

/// Whether `path` is `folder` or below it.
fn within(folder: &str, path: &str) -> bool {
    std::path::Path::new(path).starts_with(folder)
}

/// The files a `.pen` document names, confined as the TS host confines them (`headless.ts`):
/// images to the document's own folder, libraries to the working directory when the document is
/// in it and to its folder otherwise, reached through no link that leaves them.
struct FilesBeside;

/// The folder of `document` and the file `path` names from there, both without links.
fn beside(document: &str, path: &str) -> Option<(String, String)> {
    let folder = std::path::Path::new(document).parent()?;
    let folder = fsx::realpath(&folder.to_string_lossy())?;
    let target = std::path::Path::new(&folder).join(path);
    let target = fsx::realpath(&target.to_string_lossy())?;
    Some((folder, target))
}

impl core_editor::e9::PenFiles for FilesBeside {
    fn asset(&mut self, document: &str, path: &str) -> Option<Vec<u8>> {
        let (folder, target) = beside(document, path)?;
        within(&folder, &target).then(|| fsx::read(&target).ok())?
    }

    fn import(&mut self, document: &str, path: &str) -> Option<(String, Vec<u8>)> {
        let (folder, target) = beside(document, path)?;
        let cwd = fsx::realpath(".").unwrap_or_default();
        let root = if within(&cwd, &folder) { cwd } else { folder };
        if !within(&root, &target) || !target.to_lowercase().ends_with(".pen") {
            return None;
        }
        let bytes = fsx::read(&target).ok()?;
        Some((target, bytes))
    }
}

impl Doc {
    /// The fig reader of `readDocument`: the first page loaded.
    pub fn open_fig(bytes: &[u8]) -> Result<Doc, String> {
        // `ids.ts`: each process starts in a random session; the reader's own graph uses the
        // parity hook's fixed session instead, so new layers move to the process allocator.
        seed_pen_session();
        let (mut session, info, fonts) =
            core_editor::e9::open_session_with_fonts(bytes, Populate::FirstPage)?;
        // `createImportedGraph` mints later layers from the process's `generateId` and the
        // headless graph feeds `e4::note_event` for the design-memory guard, as the MCP host's
        // graph does; the reader's graph has a journal-only sink and the fixed session.
        {
            let checkpoint =
                scene_graph::scene::checkpoint::capture_graph_checkpoint(&session.graph);
            let journal: Rc<RefCell<Vec<(Delivery, Flags)>>> = Rc::new(RefCell::new(Vec::new()));
            let sink_journal = Rc::clone(&journal);
            // The placeholder root and page `with_sink` creates must not consume the process's
            // id counter (TS's `.fig` open mints none), while every later layer takes the
            // process allocator as `generateId()` does.
            let minted = std::cell::Cell::new(0u32);
            let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
                let count = minted.get();
                minted.set(count + 1);
                if count < 2 {
                    format!("fig-placeholder:{count}")
                } else {
                    pen::read::ids::generate_id()
                }
            }));
            let sink: scene_graph::scene::Sink =
                Box::new(move |delivery: &Delivery, flags: Flags| {
                    sink_journal.borrow_mut().push((delivery.clone(), flags));
                    if let Delivery::Node(event) = delivery {
                        core_editor::e4::note_event(event)?;
                    }
                    Ok(())
                });
            let mut rebuilt = Graph::with_sink(ids, sink, journal)?;
            checkpoint.restore(&mut rebuilt)?;
            // The restore announces every layer into the fresh journal; those are setup, not
            // edits, so the archive tracker must not see them.
            let _ = rebuilt.drain();
            session.graph = rebuilt;
        }
        // `parseFigFileMainThread` registers the archive; `populate: 'first-page'` leaves the
        // records unreleased, so the tracker is not complete.
        let tracker = core_editor::e9::ArchiveTracker::attach(
            &mut session.graph,
            bytes.to_vec(),
            info,
            false,
        );
        // `registerReaderFonts`, before the text is measured.
        let fonts = fonts.into_iter();
        core_font_host::register_document_fonts(
            fonts.map(|font| (font.family, font.style, font.data)),
        )?;
        let mut doc = Doc {
            session: Some(session),
            tracker: Some(tracker),
            read: None,
            layout: core_editor::layout::State::default(),
            layout_gap: None,
            read_warnings: Vec::new(),
            current_page: None,
            selection: Vec::new(),
        };
        doc.layout(None)?;
        Ok(doc)
    }

    /// `graph.applyDerivedLayoutDuring(() => computeAllLayouts(graph, scope))`.
    pub fn layout(&mut self, scope: Option<&JsString>) -> Result<(), String> {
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

    /// The `.fig` session and its archive tracker, when the graph was opened from an archive.
    pub fn fig_patch_target(
        &mut self,
    ) -> Option<(&mut Session, &mut core_editor::e9::ArchiveTracker)> {
        self.session.as_mut().zip(self.tracker.as_mut())
    }

    pub fn graph_mut(&mut self) -> &mut Graph {
        match (&mut self.session, &mut self.read) {
            (Some(session), _) => &mut session.graph,
            (None, Some(graph)) => graph,
            // INFALLIBLE: every constructor sets one of the two.
            (None, None) => unreachable!("a document without a graph"),
        }
    }

    /// The document's graph and its layout state, which lives as long as the document.
    pub fn graph_and_layout(&mut self) -> (&mut Graph, &mut core_editor::layout::State) {
        let layout = &mut self.layout;
        let graph = match (&mut self.session, &mut self.read) {
            (Some(session), _) => &mut session.graph,
            (None, Some(graph)) => graph,
            // INFALLIBLE: every constructor sets one of the two.
            (None, None) => unreachable!("a document without a graph"),
        };
        (graph, layout)
    }

    /// Drains the graph's journal events and feeds the archive tracker, returning the events.
    /// Events the shared edit scope drained mid-call are included in order.
    pub fn drain_graph_events(
        &mut self,
    ) -> Vec<(scene_graph::scene::Delivery, scene_graph::scene::Flags)> {
        let mut events = core_editor::edit_scope::take_spill();
        let rest = match (&mut self.session, &mut self.read) {
            (Some(session), _) => session.graph.drain(),
            (None, Some(graph)) => graph.drain(),
            (None, None) => Vec::new(),
        };
        events.extend(rest);
        if let Some(tracker) = &mut self.tracker {
            tracker.record_events(&events);
        }
        events
    }

    /// What the `.fig` reader could not use so far; no other reader reports any.
    pub fn diagnostics(&self) -> &[serde_json::Value] {
        self.session.as_ref().map_or(&[], Session::diagnostics)
    }

    /// The `.pen` reader of `readDocument`, then `computeAllLayouts`. A read that fails is
    /// `Ok(Err(why))`. `shown` is the path as the user gave it, for the read warnings.
    pub fn open_pen(name: &str, text: &str, shown: &str) -> Result<Result<Doc, String>, String> {
        // `loadDocument` measures a format that lays out as it is read (`headless.ts`
        // `measureTextHeadlessly`): the bundled faces' paragraphs size its text from the read on.
        core_font_host::install_shared()?;
        seed_pen_session();
        // `loadDocument` lays out `.pen` on read (`measureTextHeadlessly`), where TS's
        // `measureTextNode` fires the un-awaited per-node `demandFace` calls.
        let _pen_read = core_font_host::begin_pen_read_demands();
        let mut graph = core_editor::e9::fresh_pen_graph()?;
        let read = match core_editor::e9::read_pen_document_with(
            &mut graph,
            Some(name.to_owned()),
            text,
            &mut FilesBeside,
        ) {
            Ok(warnings) => js_value::to_marker_json(&js_value::JsValue::Array(warnings)),
            Err(error) => return Ok(Err(error)),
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
            tracker: None,
            read: Some(graph),
            layout: core_editor::layout::State::default(),
            // The text of a `.pen` is measured as the TS reads it (`measureTextHeadlessly`), so its
            // geometry is the app's.
            layout_gap: None,
            read_warnings: warnings,
            current_page: None,
            selection: Vec::new(),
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

    /// TS `populateNodePage`: awaits the page holding `id`, then its fonts. In Rust the page
    /// loads synchronously; the await after the `.pen` read settles its pending per-node demands.
    pub fn populate_node_page(&mut self, id: &JsString) -> Result<(), String> {
        if self.graph().node(id).is_none() {
            self.load_all()?;
        }
        core_font_host::settle_pen_demands_now();
        Ok(())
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
        session.loads_more(true);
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
        session.loads_more(false);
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
        // `loadDocument` measures a format that lays out as it is read (`measureTextHeadlessly`):
        // the headless process loads its default faces and the measurer the read lays out with.
        core_font_host::install_shared().map_err(|error| format!("font host: {error}"))?;
        // `detectMermaidDiagram` (`packages/mermaid/src/detect.ts`), before anything is parsed.
        let code = mermaid::prepare_source(text).code;
        let first = code.trim_start();
        let flowchart = ["graph", "flowchart"].iter().any(|keyword| {
            first.strip_prefix(keyword).is_some_and(|rest| {
                !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            })
        });
        if !flowchart {
            return Err("Error: This file holds no Mermaid flowchart".to_owned());
        }
        let chart = mermaid::parse_flowchart(text).map_err(|error| format!("Error: {error}"))?;
        seed_pen_session();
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
        doc.layout(None)?;
        Ok(doc)
    }

    /// A document on a graph the caller built, such as the HTML reader's layers.
    pub fn from_graph(graph: Graph) -> Doc {
        Doc {
            session: None,
            tracker: None,
            read: Some(graph),
            layout: core_editor::layout::State::default(),
            layout_gap: None,
            read_warnings: Vec::new(),
            current_page: None,
            selection: Vec::new(),
        }
    }

    /// The first page with this name.
    pub fn page_named(&self, page: &str) -> Option<JsString> {
        let pages = self.pages();
        let found = pages.iter().find(|found| name(found) == page)?;
        found.id.value().cloned()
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

/// `ids.ts` seeds each process with a random session from 2 up, so the layers a process adds
/// never share an ID with a copy another process wrote; the parity hooks pin it.
pub(crate) fn seed_pen_session() {
    if pen::read::ids::session() != 0 {
        return;
    }
    use std::hash::BuildHasher as _;
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    std::hash::Hasher::write_u64(&mut hasher, 0);
    let session = 2 + std::hash::Hasher::finish(&hasher) % 0x7fff_fffe;
    pen::read::ids::reset(session);
}

/// The session of this process, for a document whose ids count from 1.
pub(crate) fn id_session() -> u64 {
    seed_pen_session();
    pen::read::ids::session()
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
