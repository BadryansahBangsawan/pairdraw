//! Files of other formats that open as a design: draw.io diagrams, HTML pages and Mermaid flowcharts. They are read
//! beside the window, and the app never writes them: a document made from one asks for a `.fig` or `.pen` of its own.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use core_editor::nesting;
use scene_graph::scene::checkpoint::{GraphCheckpoint, capture_graph_checkpoint};

/// What the dialog for opening a document offers: the app's own files, and those it only reads.
pub const OPENS: [&str; 10] = [
    "fig", "jam", "pen", "drawio", "dio", "html", "htm", "xhtml", "mmd", "mermaid",
];

/// The readers call themselves once per level, on every system with the same room.
const STACK: usize = 120 << 20;

#[derive(Clone, Copy)]
enum Kind {
    Drawio,
    Html,
    Mermaid,
}

fn kind_of(path: &str) -> Option<Kind> {
    let ending = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    match ending.as_str() {
        "drawio" | "dio" => Some(Kind::Drawio),
        "html" | "htm" | "xhtml" => Some(Kind::Html),
        "mmd" | "mermaid" => Some(Kind::Mermaid),
        _ => None,
    }
}

/// Whether the app opens `path` without ever writing it.
pub fn is_imported(path: &str) -> bool {
    kind_of(path).is_some()
}

/// The layers of a file, on their way to the graph of a document. A graph itself stays on its thread.
pub struct Imported(GraphCheckpoint);

impl Imported {
    pub(crate) fn layers(&self) -> &GraphCheckpoint {
        &self.0
    }
}

pub type Read = Result<Arc<Imported>, String>;

/// Reads `path` on a thread of its own.
pub fn start(path: &str) -> Receiver<Read> {
    let (sender, receiver) = channel();
    let (path, failed) = (path.to_owned(), sender.clone());
    let started = crate::end::spawn_with_stack(STACK, move || {
        // The layers of a file nobody waits for any more are dropped here.
        let _ = sender.send(read_here(&path));
    });
    if let Err(error) = started {
        let _ = failed.send(Err(error.to_string()));
    }
    receiver
}

/// Reads `path` and waits for it.
pub fn read(path: &str) -> Read {
    start(path).recv().unwrap_or_else(|_| Err(stopped()))
}

/// What came of a reading, once it is over.
pub fn over(reading: &Receiver<Read>) -> Option<Read> {
    match reading.try_recv() {
        Ok(read) => Some(read),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(stopped())),
    }
}

/// The reader ended without an answer: the file is at fault, and the app goes on.
fn stopped() -> String {
    "The file could not be read.".to_owned()
}

fn read_here(path: &str) -> Read {
    let bytes = std::fs::read(path).map_err(|error| format!("failed to read {path}: {error}"))?;
    let Some(kind) = kind_of(path) else {
        return Err(format!("Unsupported document format: {path}"));
    };
    // The texts are measured as the file is read. A font from the web is left to the window, which asks for what it
    // lacks when it shows the page: a network that does not answer must not hold the reading.
    core_font_host::install_shared()?;
    core_font_host::defer_downloads(|_| {});
    crate::document::seed_pen_session();
    let graph = match kind {
        Kind::Drawio => core_editor::e9::read_drawio_document(&bytes),
        Kind::Html => {
            let text = String::from_utf8_lossy(&bytes);
            let name = app_documents::files::document_name_from_fig_path(path);
            let text = text.trim_start_matches('\u{feff}');
            core_editor::e9::read_html_document(text, None, Some(name)).map(|(graph, _)| graph)
        }
        Kind::Mermaid => {
            let text = String::from_utf8_lossy(&bytes);
            let text = text.trim_start_matches('\u{feff}');
            core_mermaid_layers::read_flowchart_document(text).map(|mut graph| {
                let mut layout = core_editor::layout::State::default();
                let _ = core_editor::layout::compute_all_layouts(&mut layout, &mut graph, None);
                graph
            })
        }
    };
    let graph = graph.map_err(|error| match error.strip_prefix("Error: ") {
        Some(message) => message.to_owned(),
        None => error,
    })?;
    // The window has less room than this thread.
    if let Some(refused) = nesting::too_deep(nesting::deepest(graph.nodes())) {
        return Err(refused);
    }
    Ok(Arc::new(Imported(capture_graph_checkpoint(&graph))))
}
