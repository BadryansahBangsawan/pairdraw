//! Opening a `.fig` or `.pen` document through `shared/core-editor`, the same load path the Rust
//! CLI uses (`rust/app/src/doc.rs`): `open_session_with_info` for `.fig`, `fresh_pen_graph` +
//! `read_pen_document` + `compute_all_layouts` for `.pen`. A `.fig` keeps the archive it was opened
//! from: a page is read out of it when it is needed, and a save changes only what was edited.

use std::cell::RefCell;
use std::rc::Rc;

use app_editor_extras::fonts::document::{
    DocumentFontInput, DocumentFonts, register_document_fonts,
};
use core_editor::e9::{ArchiveTracker, FontInput, HeadlessThumbnail};
use core_editor::follow::EditLog;
use fig_session::{Populate, Session};
use scene_graph::scene::{Delivery, Flags, Graph};
use scene_graph::types::JsString;

/// An opened document: a `.fig` session, or the graph another reader made, plus its layout state.
pub struct Document {
    session: Option<Session>,
    /// What changed since the `.fig` session's archive was read, for a save. The graph's sink feeds
    /// it, so it knows of every edit whoever makes it.
    tracker: SharedTracker,
    /// The edits the editor has still to follow, fed by the graph's sink.
    pub edits: EditLog,
    read: Option<Graph>,
    layout: core_editor::layout::State,
    /// The fonts the document carries (`documentFontsOf`): the ones its file holds and the ones
    /// dropped on it.
    pub fonts: DocumentFonts,
}

type SharedTracker = Rc<RefCell<Option<ArchiveTracker>>>;

/// Whether `path` is `folder` or below it.
fn within(folder: &str, path: &str) -> bool {
    std::path::Path::new(path).starts_with(folder)
}

/// The real path as a UTF-8 string, on Windows without the `\\?\` before it as in Node.
fn realpath(path: &str) -> Option<String> {
    dunce::canonicalize(path)
        .ok()
        .map(|resolved| resolved.to_string_lossy().into_owned())
}

/// A graph whose events also reach the canvases, which draw a changed layer anew, and the edits the
/// editor has open (`recordSceneMutations`). An
/// edit recorded that way (`record_edit`: a component turned into a frame, a swap, variations)
/// leaves no undo step on a graph that does not feed them. `tracker` hears every change too; one
/// made while a save holds it waits in the graph's journal, which the save reads.
fn recorded_graph(
    ids: scene_graph::scene::IdGen,
    tracker: SharedTracker,
    edits: EditLog,
) -> Result<Graph, String> {
    let journal: Rc<RefCell<Vec<(Delivery, Flags)>>> = Rc::default();
    let waiting = Rc::clone(&journal);
    let heard = edits.clone();
    let sink: scene_graph::scene::Sink = Box::new(move |delivery: &Delivery, flags: Flags| {
        match tracker.try_borrow_mut() {
            Ok(mut tracker) => {
                if let Some(tracker) = tracker.as_mut() {
                    tracker.process(delivery, flags);
                }
            }
            Err(_) => waiting.borrow_mut().push((delivery.clone(), flags)),
        }
        if let Delivery::Node(event) = delivery {
            crate::stale::note_event(event);
            heard.note(event, flags);
            core_editor::e4::note_event(event)?;
        }
        Ok(())
    });
    crate::stale::note_other_graph();
    let graph = Graph::with_sink(ids, sink, journal)?;
    core_editor::layout::follow_flows(&graph, edits);
    Ok(graph)
}

/// `e9::fresh_pen_graph` (`createDocumentGraph`), recorded.
fn recorded_pen_graph(edits: EditLog) -> Result<Graph, String> {
    recorded_graph(
        Rc::new(RefCell::new(|_: &Graph| pen::read::ids::generate_id())),
        SharedTracker::default(),
        edits,
    )
}

fn headless_thumbnail(thumbnail: core_export::FigThumbnail) -> HeadlessThumbnail {
    HeadlessThumbnail {
        png: thumbnail.png,
        size: thumbnail.size,
        region: thumbnail.region,
    }
}

/// The preview picture of a `.fig`; one that cannot be drawn is left out of the file.
fn draw_thumbnail(graph: &mut Graph, page: &JsString) -> Option<HeadlessThumbnail> {
    let (thumbnail, warning) = core_export::fig_thumbnail(graph, page);
    if let Some(warning) = warning {
        eprintln!("[.fig] Could not draw the file preview: {warning}");
    }
    thumbnail.map(headless_thumbnail)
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
        let edits = EditLog::default();
        let graph = recorded_pen_graph(edits.clone())?;
        Ok(Document {
            session: None,
            tracker: SharedTracker::default(),
            edits,
            read: Some(graph),
            layout: core_editor::layout::State::default(),
            fonts: DocumentFonts::new(),
        })
    }

    /// The `.fig` reader of `readDocument`: the first page loaded and laid out.
    pub fn open_fig(bytes: &[u8]) -> Result<Document, String> {
        seed_pen_session();
        let tracker = SharedTracker::default();
        let edits = EditLog::default();
        let (mut session, info, archived) =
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
            let mut rebuilt = recorded_graph(ids, Rc::clone(&tracker), edits.clone())?;
            checkpoint.restore(&mut rebuilt)?;
            // Reading the file is no edit of it.
            edits.clear();
            session.graph = rebuilt;
        }
        // `parseFigFileMainThread` registers the archive once its first page is read.
        let attached = ArchiveTracker::attach(&mut session.graph, bytes.to_vec(), info, false);
        *tracker.borrow_mut() = Some(attached);
        let mut doc = Document {
            session: Some(session),
            tracker,
            edits,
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

    /// What the reader of the opened `.fig` could not place (`readerDiagnostics`).
    pub fn reader_diagnostics(&self) -> &[serde_json::Value] {
        self.session
            .as_ref()
            .map(Session::diagnostics)
            .unwrap_or_default()
    }

    /// The session's name for the graph page `page`, when the opened archive holds it.
    fn source_of(&self, page: &JsString) -> Option<String> {
        let session = self.session.as_ref()?;
        session.pages.iter().find_map(|source| {
            (session.graph_page_id(&source.id).as_ref() == Some(page)).then(|| source.id.clone())
        })
    }

    /// `loadPageNodes(pageId)`: reads the layers of a page of the opened archive, which are not in
    /// the graph before. Returns whether the page comes from the archive; its layout is left to the
    /// caller.
    pub fn load_page(&mut self, page: &JsString) -> Result<bool, String> {
        let Some(source) = self.source_of(page) else {
            return Ok(false);
        };
        let edited = self
            .tracker
            .borrow()
            .as_ref()
            .is_some_and(ArchiveTracker::edited);
        if let Some(session) = &mut self.session {
            session.load_page_with(&source, edited)?;
        }
        Ok(true)
    }

    /// `populateAllFigPages`: for a format that is written from the whole graph.
    pub fn load_all_pages(&mut self) -> Result<(), String> {
        for page in self.graph().get_pages(false) {
            if self.load_page(&page)? {
                self.layout(Some(&page))?;
            }
        }
        Ok(())
    }

    /// The document as `.fig` bytes, with its fonts and the preview of the page `preview`. One
    /// opened from a `.fig` is that archive with only its changed records rewritten
    /// (`exportFigFile`), so what was never shown stays as it was.
    pub fn fig_bytes(&mut self, name: &str, preview: Option<&JsString>) -> Result<Vec<u8>, String> {
        let fonts: Vec<FontInput> = self
            .fonts
            .values()
            .into_iter()
            .map(|font| FontInput {
                family: font.family,
                style: font.style,
                data: font.data,
            })
            .collect();
        let (shape_text, digests) =
            core_export::fig_write_runtime(Some(core_font_host::process_host()?));
        if self.session.is_none() {
            let thumbnail = preview.and_then(|page| draw_thumbnail(self.graph_mut(), page));
            return core_editor::e9::write_fig_bytes_with_fonts(
                self.graph(),
                name,
                thumbnail,
                &fonts,
                &*shape_text,
                digests(self.graph()),
            );
        }
        if let Some(page) = preview
            && self.load_page(page)?
        {
            self.layout(Some(page))?;
        }
        let shared = Rc::clone(&self.tracker);
        let mut tracker = shared.borrow_mut();
        let (Some(session), Some(tracker)) = (&mut self.session, tracker.as_mut()) else {
            return Err("The document has no archive to save.".to_owned());
        };
        tracker.fonts = fonts;
        // The frame is read before the preview draws, and the preview draws after the records are
        // encoded, so its layout never reaches them.
        let thumbnail = preview
            .and_then(|page| core_export::fig_thumbnail_frame(&mut session.graph, page))
            .map(headless_thumbnail);
        let options = core_editor::e9::FigWriteOptions {
            document_name: Some(JsString(name.encode_utf16().collect())),
            thumbnail_page_id: None,
            headless_thumbnail: thumbnail,
            font_digest_map: None,
        };
        let mut draw = |graph: &mut Graph| {
            preview
                .and_then(|page| draw_thumbnail(graph, page))
                .map(|thumbnail| thumbnail.png)
        };
        let written = core_editor::e9::export_fig_file_with_archive_with_provider(
            session,
            tracker,
            &options,
            Some(&*shape_text),
            Some(digests.as_ref()),
            Some(&mut draw),
        );
        tracker.drain_events(&mut session.graph);
        written.map(|(bytes, _)| bytes)
    }

    /// The `.pen` reader of `readDocument`, then `computeAllLayouts`. The read's host reads
    /// images and libraries beside the document and nowhere else, as the CLI's does.
    pub fn open_pen(name: &str, text: &str) -> Result<Document, String> {
        crate::stack::check(text)?;
        // `loadDocument` measures a format that lays out as it is read (`measureTextHeadlessly`).
        core_font_host::install_shared()?;
        seed_pen_session();
        let _pen_read = core_font_host::begin_pen_read_demands();
        let edits = EditLog::default();
        let mut graph = recorded_pen_graph(edits.clone())?;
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
            let joined = std::path::Path::new(&folder).join(path);
            realpath(&joined.to_string_lossy())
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
        edits.clear();
        let mut doc = Document {
            session: None,
            tracker: SharedTracker::default(),
            edits,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pen_document_brings_the_library_beside_it() {
        let folder = std::env::temp_dir().join(format!("pairdraw-beside-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("library")).expect("mkdir");
        std::fs::write(
            folder.join("library/ui.pen"),
            r##"{"version":"2.8","children":[{"type":"frame","id":"button","name":"Library button","reusable":true,"width":50,"height":20,"fill":"#00ff00"}]}"##,
        )
        .expect("write");
        let file = folder.join("in.pen");
        std::fs::write(
            &file,
            r##"{"version":"2.21","imports":{"ui":"./library/ui.pen"},"children":[{"type":"ref","id":"a","ref":"ui:button","x":0,"y":0}]}"##,
        )
        .expect("write");
        let document = Document::open(&file.to_string_lossy()).expect("open");
        let page = document.first_page().expect("a page");
        let names: Vec<String> = document
            .graph()
            .get_children(&page)
            .iter()
            .filter_map(|id| document.graph().node(id))
            .filter_map(|layer| layer.name.value())
            .map(ToString::to_string)
            .collect();
        std::fs::remove_dir_all(&folder).expect("remove");
        assert_eq!(names, ["Library button"]);
    }
}
