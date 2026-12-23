//! Opening a `.fig` or `.pen` document through `shared/core-editor`, the same load path the Rust
//! CLI uses (`rust/app/src/doc.rs`): `open_session_with_info` for `.fig`, `fresh_pen_graph` +
//! `read_pen_document` + `compute_all_layouts` for `.pen`.

use std::cell::RefCell;
use std::rc::Rc;

use app_editor_extras::fonts::document::{
    DocumentFontInput, DocumentFonts, register_document_fonts,
};
use fig_session::{Populate, Session};
use scene_graph::scene::{Delivery, Flags, Graph};
use scene_graph::types::JsString;

/// An opened document: a `.fig` session, or the graph another reader made, plus its layout state.
pub struct Document {
    session: Option<Session>,
    read: Option<Graph>,
    layout: core_editor::layout::State,
    /// The fonts the document carries (`documentFontsOf`): the ones its file holds and the ones
    /// dropped on it.
    pub fonts: DocumentFonts,
}

/// Whether `path` is `folder` or below it.
fn within(folder: &str, path: &str) -> bool {
    path == folder || path.starts_with(&format!("{folder}/"))
}

/// `std::fs::canonicalize` with the path as a UTF-8 string.
fn realpath(path: &str) -> Option<String> {
    std::fs::canonicalize(path)
        .ok()
        .map(|resolved| resolved.to_string_lossy().into_owned())
}

/// A graph whose events also reach the canvases, which draw a changed layer anew, and the edits the
/// editor has open (`recordSceneMutations`). An
/// edit recorded that way (`record_edit`: a component turned into a frame, a swap, variations)
/// leaves no undo step on a graph that does not feed them.
fn recorded_graph(ids: scene_graph::scene::IdGen) -> Result<Graph, String> {
    let sink: scene_graph::scene::Sink = Box::new(|delivery: &Delivery, _flags: Flags| {
        if let Delivery::Node(event) = delivery {
            crate::stale::note_event(event);
            core_editor::e4::note_event(event)?;
        }
        Ok(())
    });
    crate::stale::note_other_graph();
    Graph::with_events_sink(ids, sink)
}

/// `e9::fresh_pen_graph` (`createDocumentGraph`), recorded.
fn recorded_pen_graph() -> Result<Graph, String> {
    recorded_graph(Rc::new(RefCell::new(|_: &Graph| {
        pen::read::ids::generate_id()
    })))
}

impl Document {
    /// Opens `path`: `.fig` archives and `.pen` text, as the CLI's `open_document` does.
    pub fn open(path: &str) -> Result<Document, String> {
        let bytes =
            std::fs::read(path).map_err(|error| format!("failed to read {path}: {error}"))?;
        let name = realpath(path).unwrap_or_else(|| path.to_owned());
        let lower = name.to_lowercase();
        if lower.ends_with(".fig") || lower.ends_with(".jam") {
            Document::open_fig(&bytes).map_err(|error| format!("fig read: {error}"))
        } else if lower.ends_with(".pen") {
            let text = String::from_utf8_lossy(&bytes);
            Document::open_pen(&name, &text).map_err(|error| format!("pen read: {error}"))
        } else {
            Err(format!("Unsupported document format: {name}"))
        }
    }

    /// `createDocumentGraph`: an empty design with its first page, as a new tab starts.
    pub fn blank() -> Result<Document, String> {
        seed_pen_session();
        let graph = recorded_pen_graph()?;
        Ok(Document {
            session: None,
            read: Some(graph),
            layout: core_editor::layout::State::default(),
            fonts: DocumentFonts::new(),
        })
    }

    /// The `.fig` reader of `readDocument`: the first page loaded and laid out.
    pub fn open_fig(bytes: &[u8]) -> Result<Document, String> {
        seed_pen_session();
        let (mut session, _info, archived) =
            core_editor::e9::open_session_with_fonts(bytes, Populate::FirstPage)?;
        // `createImportedGraph` mints later layers from the process's `generateId` and the
        // headless graph feeds `e4::note_event` for the design-memory guard, as the CLI opens it.
        {
            let checkpoint =
                scene_graph::scene::checkpoint::capture_graph_checkpoint(&session.graph);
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
            let mut rebuilt = recorded_graph(ids)?;
            checkpoint.restore(&mut rebuilt)?;
            session.graph = rebuilt;
        }
        let mut doc = Document {
            session: Some(session),
            read: None,
            layout: core_editor::layout::State::default(),
            fonts: DocumentFonts::new(),
        };
        // `registerReaderFonts`, before the text is measured.
        doc.register_fonts(archived.into_iter().map(|font| DocumentFontInput {
            data: font.data,
            family: Some(font.family),
            style: Some(font.style),
        }))?;
        doc.layout(None)?;
        Ok(doc)
    }

    /// `registerDocumentFonts(graph, inputs)`: the document's text draws in these fonts from here
    /// on. Answers how many held no font.
    pub fn register_fonts(
        &mut self,
        inputs: impl IntoIterator<Item = DocumentFontInput>,
    ) -> Result<f64, String> {
        let inputs: Vec<DocumentFontInput> = inputs.into_iter().collect();
        if inputs.is_empty() {
            return Ok(0.0);
        }
        let host = core_font_host::process_host()?;
        let out = register_document_fonts(&mut host.borrow_mut(), &mut self.fonts, &inputs)?;
        Ok(out.skipped)
    }

    /// The document as `.fig` bytes, with its fonts.
    pub fn fig_bytes(
        &self,
        name: &str,
        thumbnail: Option<core_editor::e9::HeadlessThumbnail>,
    ) -> Result<Vec<u8>, String> {
        let fonts: Vec<core_editor::e9::FontInput> = self
            .fonts
            .values()
            .into_iter()
            .map(|font| core_editor::e9::FontInput {
                family: font.family,
                style: font.style,
                data: font.data,
            })
            .collect();
        let (shape_text, digests) =
            core_export::fig_write_runtime(Some(core_font_host::process_host()?));
        core_editor::e9::write_fig_bytes_with_fonts(
            self.graph(),
            name,
            thumbnail,
            &fonts,
            &*shape_text,
            digests(self.graph()),
        )
    }

    /// The `.pen` reader of `readDocument`, then `computeAllLayouts`. The read's host reads
    /// images and libraries beside the document and nowhere else, as the CLI's does.
    pub fn open_pen(name: &str, text: &str) -> Result<Document, String> {
        // `loadDocument` measures a format that lays out as it is read (`measureTextHeadlessly`).
        core_font_host::install_shared()?;
        seed_pen_session();
        let _pen_read = core_font_host::begin_pen_read_demands();
        let mut graph = recorded_pen_graph()?;
        let folder = realpath(
            &std::path::Path::new(name)
                .parent()
                .map(|parent| parent.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .unwrap_or_default();
        let cwd = realpath(".").unwrap_or_default();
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
            realpath(&joined)
        };
        let mut read_asset = |path: &str| -> Option<Vec<u8>> {
            let target = resolve(path)?;
            if !within(&folder, &target) {
                return None;
            }
            std::fs::read(&target).ok()
        };
        let mut open_import = |path: &str| -> Option<(String, Vec<u8>)> {
            let target = resolve(path)?;
            if !within(&root, &target) || !target.to_lowercase().ends_with(".pen") {
                return None;
            }
            let bytes = std::fs::read(&target).ok()?;
            Some((target, bytes))
        };
        core_editor::e9::read_pen_document(
            &mut graph,
            Some(name.to_owned()),
            text,
            &mut read_asset,
            &mut open_import,
        )?;
        let mut doc = Document {
            session: None,
            read: Some(graph),
            layout: core_editor::layout::State::default(),
            fonts: DocumentFonts::new(),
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
            Err(error) if error.starts_with("Unported") => Ok(()),
            other => other,
        }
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

    /// Replaces the document's graph with `placeholder` and returns the live graph without
    /// cloning, so an MCP call can borrow ownership for the duration of `execute_owned`.
    pub fn swap_graph(&mut self, replacement: Graph) -> Graph {
        match (&mut self.session, &mut self.read) {
            (Some(session), _) => std::mem::replace(&mut session.graph, replacement),
            (None, Some(graph)) => std::mem::replace(graph, replacement),
            // INFALLIBLE: every constructor sets one of the two.
            (None, None) => unreachable!("a document without a graph"),
        }
    }

    /// The first page of the document, as the app's `currentPageId` starts.
    pub fn first_page(&self) -> Option<JsString> {
        self.graph().get_pages(false).into_iter().next()
    }
}

/// Pins the `.pen` id generator session (`generateId()`), resetting the counter to 1 so flows
/// mint the same ids as TS (`rust/parity/flows/SCHEMA.md`).
pub fn set_pen_id_session(session: u64) {
    pen::read::ids::reset(session);
}

/// Takes the next id of the process (`generateId()`), for a parity flow that must start where TS
/// starts after it made its blank tabs.
pub fn mint_id() -> String {
    pen::read::ids::generate_id()
}

/// `ids.ts` seeds each process with a random session from 2 up, so the layers a process adds
/// never share an ID with a copy another process wrote; the parity hooks pin it.
pub fn seed_pen_session() {
    if pen::read::ids::session() != 0 {
        return;
    }
    use std::hash::BuildHasher as _;
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    std::hash::Hasher::write_u64(&mut hasher, 0);
    let session = 2 + std::hash::Hasher::finish(&hasher) % 0x7fff_fffe;
    pen::read::ids::reset(session);
}
