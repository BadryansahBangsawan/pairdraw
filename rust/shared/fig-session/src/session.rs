//! `createFigDocumentSession` (`materialize.ts`) over an archive's records, and the reader of
//! `packages/core/src/kiwi/fig/session/reader.ts` that opens it: its diagnostics sink and populate
//! modes.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use fig_document::reader::{Page, Reader, Records};
use fig_graph::checkpoint::{ComponentCheckpoint, checkpoint_component};
use fig_graph::interpret::{Call, E, Options, Sink};
use fig_import::blobs::Blobs;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::{Map, Value};

use crate::R;
use crate::assemble::{self, State};

/// What `parseFigBuffer` read: the records as marker values, whole or read on demand, and the
/// parts the session keeps.
pub struct Archive {
    pub records: Records,
    pub blobs: Blobs,
    /// `images/` entries: hash and bytes.
    pub images: Vec<(String, Vec<u8>)>,
    pub fig_kiwi_version: f64,
    pub fig_schema_deflated: Vec<u8>,
    /// `design` or `board`.
    pub kind: String,
}

/// `populate` of `openReaderSession`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Populate {
    All,
    FirstPage,
    None,
}

/// An error as `String(error)` shows it: a `Name: message` text keeps its name.
pub fn error_text(error: E) -> String {
    let text = error.text();
    let named = text.split_once(": ").is_some_and(|(name, _)| {
        name.ends_with("Error") && name.chars().all(char::is_alphanumeric)
    });
    if named {
        text
    } else {
        format!("Error: {text}")
    }
}

/// `FigSessionCheckpoint`.
pub struct Checkpoint {
    pub next_imported_id: usize,
    pub sources: Vec<(JsString, JsString)>,
    pub component_ids: Vec<(String, JsString)>,
    pub saved_size_node_ids: Vec<JsString>,
    pub loaded_page_ids: Vec<String>,
    pub components: Vec<(JsString, ComponentCheckpoint)>,
}

/// The sink of reader diagnostics: an entry reported again is not listed twice.
#[derive(Default)]
pub(crate) struct Diagnostics {
    pub list: Vec<Value>,
    keys: HashSet<String>,
}

impl Diagnostics {
    pub fn report(&mut self, kind: &str, diagnostic: Value) {
        let mut entry = Map::new();
        entry.insert("kind".into(), Value::String(kind.to_owned()));
        entry.insert("diagnostic".into(), diagnostic);
        let entry = Value::Object(entry);
        let key = entry.to_string();
        if self.keys.insert(key) {
            self.list.push(entry);
        }
    }

    /// The reports an interpreter run collected, in the order they were made.
    pub fn drain(&mut self, sink: &mut Sink) {
        let (mut property, mut assignment, mut component, mut slot) = (0, 0, 0, 0);
        let calls = std::mem::take(&mut sink.calls);
        for call in calls {
            let (kind, list, at) = match call {
                Call::UnresolvedProperty => ("property", &sink.unresolved_property, &mut property),
                Call::UnresolvedAssignment => {
                    ("assignment", &sink.unresolved_assignment, &mut assignment)
                }
                Call::MissingComponent => ("component", &sink.missing_component, &mut component),
                Call::MissingSlotContent => ("slot-content", &sink.missing_slot_content, &mut slot),
            };
            if let Some(found) = list.get(*at) {
                self.report(kind, found.clone());
            }
            *at += 1;
        }
        sink.unresolved_property.clear();
        sink.unresolved_assignment.clear();
        sink.missing_component.clear();
        sink.missing_slot_content.clear();
    }
}

/// `readerSessionOptions`: every callback is given, and bounds are derived.
pub(crate) fn reader_options() -> Options {
    Options {
        derived_bounds: true,
        on_unresolved_property: true,
        on_unresolved_assignment: true,
        on_missing_component: true,
        on_missing_slot_content: true,
    }
}

pub struct Session {
    pub graph: Graph,
    pub(crate) reader: Reader,
    pub(crate) blobs: Rc<Blobs>,
    pub(crate) state: Option<State>,
    pub(crate) diagnostics: Diagnostics,
    pub(crate) archive_images: Vec<(String, Vec<u8>)>,
    loaded: Vec<String>,
    /// Whether another page is loaded right after this one, which reads more records.
    pub(crate) more_follows: bool,
    /// Whether [`Session::open`] is over: from then on the graph keeps its events to be drained.
    pub(crate) opened: Rc<Cell<bool>>,
    pub pages: Vec<Page>,
}

impl Session {
    /// `createFigDocumentSession(bytes, readerSessionOptions(diagnostics))` and the populate step
    /// of `openReaderSession`.
    pub fn open(archive: Archive, populate: Populate) -> R<Session> {
        let Archive {
            records,
            blobs,
            images,
            fig_kiwi_version,
            fig_schema_deflated,
            kind,
        } = archive;
        let reader = Reader::open(records).map_err(error_text)?;
        let mut session = Session {
            graph: placeholder_graph()?,
            reader,
            blobs: Rc::new(blobs),
            state: None,
            diagnostics: Diagnostics::default(),
            archive_images: images,
            loaded: Vec::new(),
            more_follows: !matches!(populate, Populate::None),
            opened: Rc::default(),
            pages: Vec::new(),
        };
        assemble::materialize_reader(&mut session, &[], false)?;
        session.graph.fig_kiwi_version = Some(fig_kiwi_version);
        session.graph.document_kind = JsString::from(kind.as_str());
        session.graph.fig_schema_deflated = Some(fig_schema_deflated);
        let pages = session.pages.clone();
        match populate {
            Populate::All => {
                for page in pages.iter().filter(|p| !p.internal_only) {
                    session.load_page(&page.id)?;
                }
            }
            Populate::FirstPage => {
                if let Some(page) = pages.iter().find(|p| !p.internal_only) {
                    session.more_follows = false;
                    session.load_page(&page.id)?;
                }
            }
            Populate::None => {}
        }
        session.loads_more(false);
        session.opened.set(true);
        Ok(session)
    }

    /// `session.loadPage(id)` into a graph no one has edited since it was opened.
    pub fn load_page(&mut self, id: &str) -> R<()> {
        self.load_page_with(id, false)
    }

    /// `session.loadPage(id)`. In an `edited` graph the page's new instances take what changed in
    /// their components since the file was opened.
    pub fn load_page_with(&mut self, id: &str, edited: bool) -> R<()> {
        if self.loaded.iter().any(|loaded| loaded == id) {
            return Ok(());
        }
        assemble::materialize_reader(self, &[id.to_owned()], edited)?;
        self.loaded.push(id.to_owned());
        Ok(())
    }

    /// Whether further pages are loaded in a row, which keeps what they are read from at hand.
    pub fn loads_more(&mut self, follows: bool) {
        self.more_follows = follows;
        if !follows {
            self.reader.rest();
        }
    }

    /// The reader diagnostics so far.
    pub fn diagnostics(&self) -> &[Value] {
        &self.diagnostics.list
    }

    /// `session.graphPageId(sourcePageId)`.
    pub fn graph_page_id(&self, source_page_id: &str) -> Option<JsString> {
        let state = self.state.as_ref()?;
        if !self.pages.iter().any(|p| p.id == source_page_id) {
            return None;
        }
        state.sources.get(&JsString::from(source_page_id)).cloned()
    }

    /// `session.checkpoint()`.
    pub fn checkpoint(&self) -> R<Checkpoint> {
        let Some(state) = &self.state else {
            return Err("Error: session has no state".to_owned());
        };
        let mut components = Vec::new();
        for (id, component) in &state.components {
            components.push((id.clone(), checkpoint_component(component)?));
        }
        Ok(Checkpoint {
            next_imported_id: state.mint.borrow().next,
            sources: state
                .sources
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            component_ids: state
                .component_ids
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            saved_size_node_ids: state.saved_size_nodes.iter().cloned().collect(),
            loaded_page_ids: self.loaded.clone(),
            components,
        })
    }
}

/// A graph to stand in until the first read builds the real one.
fn placeholder_graph() -> R<Graph> {
    crate::ids::imported_graph(None, HashSet::new(), Rc::default()).map(|(graph, _)| graph)
}
