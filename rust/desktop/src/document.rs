//! Opening a `.fig` or `.pen` document through `shared/core-editor`, the same load path the Rust
//! CLI uses (`rust/app/src/doc.rs`): `open_session_with_info` for `.fig`, `fresh_pen_graph` +
//! `read_pen_document` + `compute_all_layouts` for `.pen`. A `.fig` keeps the archive it was opened
//! from: a page is read out of it when it is needed, and a save changes only what was edited.

use std::cell::RefCell;
use std::rc::Rc;

use app_editor_extras::fonts::document::{
    DocumentFontInput, DocumentFonts, register_document_fonts,
};
use core_editor::e9::{
    ArchiveTracker, ConfinedFiles, FontInput, HeadlessThumbnail, UnfinishedFig, read_pen_document,
    read_pen_document_with,
};
use core_editor::follow::EditLog;
use fig_session::{Populate, Session};
use scene_graph::scene::checkpoint::GraphCheckpoint;
use scene_graph::scene::{Delivery, Flags, Graph};
use scene_graph::types::JsString;

use crate::imported::{self, Imported};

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
        core_editor::edit_scope::hear(delivery, flags);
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

/// The layers of `checkpoint` in a recorded graph of their own.
fn restored_graph(
    checkpoint: &GraphCheckpoint,
    tracker: &SharedTracker,
    edits: &EditLog,
) -> Result<Graph, String> {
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
    let mut graph = recorded_graph(ids, Rc::clone(tracker), edits.clone())?;
    checkpoint.restore(&mut graph)?;
    // Reading the file is no edit of it.
    edits.clear();
    Ok(graph)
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
            Document::read_pen(&name, &text, Some(path))
                .map_err(|error| format!("pen read: {error}"))
        } else if imported::is_imported(path) && imported::is_imported(&name) {
            Document::from_imported(&*imported::read(path)?)
        } else {
            Err(format!("Unsupported document format: {name}"))
        }
    }

    /// The layers another thread read out of a file this app does not write.
    pub fn from_imported(file: &Imported) -> Result<Document, String> {
        seed_pen_session();
        let tracker = SharedTracker::default();
        let edits = EditLog::default();
        let graph = restored_graph(file.layers(), &tracker, &edits)?;
        Ok(Document {
            session: None,
            tracker,
            edits,
            read: Some(graph),
            layout: core_editor::layout::State::default(),
            fonts: DocumentFonts::new(),
        })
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
            session.graph = restored_graph(&checkpoint, &tracker, &edits)?;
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
        self.loads_more(true);
        let loaded = self.graph().get_pages(false).iter().try_for_each(|page| {
            if self.load_page(page)? {
                self.layout(Some(page))?;
            }
            Ok(())
        });
        self.loads_more(false);
        loaded
    }

    fn loads_more(&mut self, follows: bool) {
        if let Some(session) = &mut self.session {
            session.loads_more(follows);
        }
    }

    /// The document as `.fig` bytes, with its fonts and the preview of the page `preview`. One
    /// opened from a `.fig` is that archive with only its changed records rewritten
    /// (`exportFigFile`), so what was never shown stays as it was.
    pub fn fig_bytes(&mut self, name: &str, preview: Option<&JsString>) -> Result<Vec<u8>, String> {
        let (bytes, _) = self.begin_fig(name, preview)?.finish()?;
        Ok(bytes)
    }

    /// [`Document::fig_bytes`] up to the document's last read: another thread can make the file of
    /// what it returns while the document goes on.
    pub fn begin_fig(
        &mut self,
        name: &str,
        preview: Option<&JsString>,
    ) -> Result<UnfinishedFig, String> {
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
            return core_editor::e9::begin_fig_with_fonts(
                self.graph(),
                name,
                thumbnail,
                fonts,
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
        let begun = core_editor::e9::begin_fig_file_with_archive(
            session,
            tracker,
            &options,
            Some(&*shape_text),
            Some(digests.as_ref()),
            Some(&mut draw),
        );
        tracker.drain_events(&mut session.graph);
        begun
    }

    /// `.pen` text that comes from no file, so the images and libraries it names stay unread.
    pub fn open_pen(name: &str, text: &str) -> Result<Document, String> {
        Document::read_pen(name, text, None)
    }

    /// The `.pen` reader of `readDocument`, then `computeAllLayouts`. The images and libraries the
    /// document names are read beside the file at `path`, under the rules of the web app.
    fn read_pen(name: &str, text: &str, path: Option<&str>) -> Result<Document, String> {
        crate::stack::check(text)?;
        // `loadDocument` measures a format that lays out as it is read (`measureTextHeadlessly`).
        core_font_host::install_shared()?;
        seed_pen_session();
        let _pen_read = core_font_host::begin_pen_read_demands();
        let edits = EditLog::default();
        let mut graph = recorded_pen_graph(edits.clone())?;
        match path {
            Some(path) => {
                let path = std::path::absolute(path).map_err(|error| error.to_string())?;
                let name = path.to_string_lossy().into_owned();
                let mut files = ConfinedFiles::new(&path);
                read_pen_document_with(&mut graph, Some(name), text, &mut files)?;
            }
            None => {
                let name = Some(name.to_owned());
                read_pen_document(&mut graph, name, text, &mut |_| None, &mut |_| None)?;
            }
        }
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

    /// The names of the layers of the first page of a document three folders deep in `folder` that
    /// imports `library` and shows its button. The library lies in `folder/a/shared`.
    fn layers_with(folder: &std::path::Path, library: &str) -> Vec<String> {
        let write = |name: &str, text: &str| {
            let file = folder.join(name);
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("mkdir");
            std::fs::write(&file, text).expect("write");
            file.to_string_lossy().into_owned()
        };
        write(
            "a/shared/ui.pen",
            r##"{"version":"2.8","imports":{"base":"./base.pen"},"children":[{"type":"frame","id":"button","name":"Library button","reusable":true,"width":50,"height":20,"children":[{"type":"ref","id":"dot","ref":"base:dot","x":0,"y":0}]}]}"##,
        );
        write(
            "a/shared/base.pen",
            r##"{"version":"2.8","children":[{"type":"frame","id":"dot","name":"Dot","reusable":true,"width":5,"height":5,"fill":"#00ff00"}]}"##,
        );
        let file = write(
            "a/app/screens/in.pen",
            &r##"{"version":"2.21","imports":{"ui":"{library}"},"children":[{"type":"ref","id":"a","ref":"ui:button","x":0,"y":0}]}"##
                .replace("{library}", library),
        );
        let document = Document::open(&file).expect("open");
        let graph = document.graph();
        let mut left = vec![document.first_page().expect("a page")];
        let mut names = Vec::new();
        while let Some(id) = left.pop() {
            for id in graph.get_children(&id) {
                let name = graph.node(&id).and_then(|layer| layer.name.value());
                names.extend(name.map(ToString::to_string));
                left.push(id);
            }
        }
        names
    }

    #[test]
    fn a_pen_document_brings_the_libraries_near_it_and_no_others() {
        let folder = std::env::temp_dir().join(format!("pairdraw-beside-{}", std::process::id()));
        let near = layers_with(&folder, "../../shared/ui.pen");
        let whole = folder
            .join("a/shared/ui.pen")
            .to_string_lossy()
            .replace('\\', "/");
        let by_its_whole_path = layers_with(&folder, &whole);
        let elsewhere = folder.join("elsewhere/ui.pen");
        std::fs::create_dir_all(folder.join("elsewhere")).expect("mkdir");
        std::fs::copy(folder.join("a/shared/ui.pen"), &elsewhere).expect("copy");
        let three_up = layers_with(&folder, "../../../elsewhere/ui.pen");
        std::fs::remove_dir_all(&folder).expect("remove");
        assert_eq!(near, ["Library button", "Dot"]);
        for left_out in [by_its_whole_path, three_up] {
            assert!(!left_out.contains(&"Dot".to_owned()), "{left_out:?}");
        }
    }
}
