//! A `.fig` keeps every page it was opened with, whichever of them were shown, and however the app
//! keeps it: a save, a save under another name, and the copy recovery, drafts and autosave write.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use app_editor_extras::fonts::document::DocumentFontInput;
use fig_session::Populate;
use pairdraw_desktop::App;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

fn temp_file(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!(
        "pairdraw-fig-pages-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join(name).to_string_lossy().into_owned()
}

fn fixture(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../parity/fixtures")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

fn open(path: &str) -> App {
    App::open(path, 1280.0, 800.0, None).expect("open")
}

fn below(graph: &Graph, id: &JsString, depth: usize, out: &mut Vec<String>) {
    for child in graph.get_children(id) {
        let node = graph.node(&child).expect("child");
        out.push(format!(
            "{depth} {:?} {}",
            node.type_.value(),
            node.name.value().map(|n| n.spelled()).unwrap_or_default()
        ));
        below(graph, &child, depth + 1, out);
    }
}

fn layers(graph: &Graph, page: &JsString) -> Vec<String> {
    let mut out = Vec::new();
    below(graph, page, 0, &mut out);
    out
}

/// What a file holds, read whole by the reader alone: the layers of each page, and its records.
struct Kept {
    pages: Vec<Vec<String>>,
    records: BTreeSet<String>,
}

fn kept(bytes: &[u8]) -> Kept {
    let (session, info) =
        core_editor::e9::open_session_with_info(bytes, Populate::All).expect("read back");
    let graph = &session.graph;
    Kept {
        pages: graph
            .get_pages(false)
            .iter()
            .map(|page| layers(graph, page))
            .collect(),
        records: info.record_ids.iter().map(ToString::to_string).collect(),
    }
}

fn read(path: &str) -> Vec<u8> {
    std::fs::read(path).expect("read")
}

const MULTI_PAGE: [&str; 2] = ["slots.fig", "variable-override-precedence.fig"];

#[test]
fn an_unedited_save_keeps_the_archive() {
    for name in MULTI_PAGE.into_iter().chain(["gold-preview.fig"]) {
        let before = kept(&read(&fixture(name)));
        let mut app = open(&fixture(name));
        let path = temp_file("copy.fig");
        app.save_to(&path).expect("save");
        let first = read(&path);
        let after = kept(&first);
        assert_eq!(after.pages, before.pages, "{name}");
        assert!(
            after.records == before.records,
            "{name}: every record stays"
        );

        // Under the name it has, nothing in the file changes.
        app.save_to(&path).expect("save again");
        assert!(read(&path) == first, "{name}: the same bytes");
        open(&path).save_to(&path).expect("save the copy");
        assert!(
            read(&path) == first,
            "{name}: the same bytes after a reopen"
        );
    }
}

#[test]
fn an_edit_on_the_first_page_keeps_the_others() {
    for name in MULTI_PAGE {
        let before = kept(&read(&fixture(name)));
        assert!(
            before.pages.len() > 1 && !before.pages[1].is_empty(),
            "{name}"
        );
        let mut app = open(&fixture(name));
        app.add_rectangle(4000.0, 4000.0, 120.0, 80.0)
            .expect("draw");
        let path = temp_file("edited.fig");
        app.save_to(&path).expect("save");
        let copy = app.export_recovery_fig_bytes().expect("recovery copy");
        for (what, bytes) in [("saved", read(&path)), ("recovery copy", copy)] {
            let after = kept(&bytes);
            assert_eq!(after.pages[1..], before.pages[1..], "{name} {what}");
            assert_eq!(
                after.pages[0].len(),
                before.pages[0].len() + 1,
                "{name} {what}: the new layer"
            );
        }
    }
}

/// The layers of the page in front, each of which has a size to be drawn at.
fn shown(app: &App) -> Vec<String> {
    let graph = app.document.graph();
    let mut pending = graph.get_children(&app.page_id);
    while let Some(id) = pending.pop() {
        let node = graph.node(&id).expect("layer");
        assert!(node.width.value().is_some_and(|width| *width > 0.0));
        assert!(node.height.value().is_some_and(|height| *height > 0.0));
        pending.extend(graph.get_children(&id));
    }
    layers(graph, &app.page_id)
}

fn second_page(app: &App) -> JsString {
    app.document.graph().get_pages(false)[1].clone()
}

#[test]
fn the_second_page_is_read_when_it_is_shown_and_saved_with_its_edits() {
    for name in MULTI_PAGE {
        let before = kept(&read(&fixture(name)));
        let mut app = open(&fixture(name));
        let page = second_page(&app);
        assert!(app.switch_page(&page).expect("switch"));
        assert_eq!(app.page_id, page);
        assert_eq!(shown(&app), before.pages[1], "{name}");
        assert!(
            !app.has_unsaved_changes(),
            "{name}: showing a page is no edit"
        );

        let path = temp_file("shown.fig");
        app.save_to(&path).expect("save");
        assert_eq!(kept(&read(&path)).pages, before.pages, "{name}: shown only");

        app.add_rectangle(4000.0, 4000.0, 120.0, 80.0)
            .expect("draw");
        app.save_to(&path).expect("save");
        let after = kept(&read(&path));
        assert_eq!(after.pages[0], before.pages[0], "{name}");
        assert_eq!(after.pages[1].len(), before.pages[1].len() + 1, "{name}");
        assert_eq!(after.pages[1][..before.pages[1].len()], before.pages[1]);

        let mut again = open(&path);
        assert!(again.switch_page(&page).expect("switch"));
        assert_eq!(shown(&again), after.pages[1], "{name}: opened again");
    }
}

/// The texts of a page's layers.
fn texts(graph: &Graph, page: &JsString) -> Vec<String> {
    let mut out = Vec::new();
    let mut pending = graph.get_children(page);
    while let Some(id) = pending.pop() {
        let node = graph.node(&id).expect("layer");
        out.extend(
            node.text
                .value()
                .map(|text| text.spelled())
                .filter(|text| !text.is_empty()),
        );
        pending.extend(graph.get_children(&id));
    }
    out
}

/// A page not shown yet is read into the document as it is edited: its instances take what changed
/// in their component. The expected layers are what `populateFigPage` and `exportFigFile` give.
#[test]
fn an_edited_component_reaches_a_page_not_shown_yet() {
    let source = fixture("component-pages.fig");
    let edit = |app: &mut App| {
        let graph = app.document.graph_mut();
        let text = NodeField::Text(Slot::Value(JsString::from("Changed")));
        graph
            .update_node(&JsString::from("5:8"), NodePatch(vec![text]))
            .expect("edit the label");
        graph
            .delete_node(&JsString::from("5:9"))
            .expect("delete the background");
    };
    let expected = |graph: &Graph, page: &JsString| {
        let instance = ["Button", "Label", "Icon", "Dot"];
        let names: Vec<String> = layers(graph, page)
            .iter()
            .map(|layer| layer.rsplit(' ').next().unwrap_or_default().to_owned())
            .collect();
        let wanted = [&instance[..], &instance[..], &["Wrap"], &instance[..]].concat();
        assert_eq!(names, wanted);
        assert_eq!(texts(graph, page), ["Changed", "Changed", "Changed"]);
    };
    let mut app = open(&source);
    let page = second_page(&app);
    edit(&mut app);
    app.switch_page(&page).expect("switch");
    expected(app.document.graph(), &page);

    // A save reads the page for the same reason.
    let mut app = open(&source);
    edit(&mut app);
    let path = temp_file("component.fig");
    app.save_to(&path).expect("save");
    let (whole, _) =
        core_editor::e9::open_session_with_info(&read(&path), Populate::All).expect("read back");
    expected(&whole.graph, &page);
    app.switch_page(&page).expect("switch");
    expected(app.document.graph(), &page);
}

#[test]
fn a_deleted_page_comes_back_with_the_layers_it_had() {
    let before = kept(&read(&fixture("slots.fig")));
    let mut app = open(&fixture("slots.fig"));
    let page = second_page(&app);
    app.delete_page(&page).expect("delete");
    let path = temp_file("deleted.fig");
    app.save_to(&path).expect("save");
    assert_eq!(kept(&read(&path)).pages, before.pages[..1]);
    let App {
        document, editor, ..
    } = &mut app;
    editor
        .undo_or_redo(document.graph_mut(), false)
        .expect("undo");
    app.save_to(&path).expect("save");
    assert_eq!(kept(&read(&path)).pages, before.pages);
}

#[test]
fn a_recovered_document_has_every_page() {
    let before = kept(&read(&fixture("slots.fig")));
    let mut app = open(&fixture("slots.fig"));
    app.add_rectangle(4000.0, 4000.0, 120.0, 80.0)
        .expect("draw");
    let copy = app.export_recovery_fig_bytes().expect("recovery copy");
    let mut back =
        App::open_recovery_bytes("copy", &copy, 1280.0, 800.0, None, true, true).expect("recover");
    let page = second_page(&back);
    back.switch_page(&page).expect("switch");
    assert_eq!(shown(&back), before.pages[1]);
    let path = temp_file("recovered.fig");
    back.save_to(&path).expect("save");
    let after = kept(&read(&path));
    assert_eq!(after.pages[1], before.pages[1]);
    assert_eq!(after.pages[0].len(), before.pages[0].len() + 1);
}

/// A `.pen` holds one page, on which the writer puts the layers of all of them, so they are all read
/// first.
#[test]
fn a_pen_copy_has_every_page() {
    let before = kept(&read(&fixture("variable-override-precedence.fig")));
    let mut app = open(&fixture("variable-override-precedence.fig"));
    let path = temp_file("copy.pen");
    app.save_to(&path).expect("save");
    let app = open(&path);
    let graph = app.document.graph();
    let top = |lines: &[String]| {
        let lines = lines.iter().filter(|line| line.starts_with("0 "));
        lines
            .map(|line| line.rsplit(' ').next().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    let pages = graph.get_pages(false);
    assert_eq!(pages.len(), 1, "a .pen holds one page");
    let written = [top(&before.pages[0]), top(&before.pages[1])].concat();
    assert_eq!(top(&layers(graph, &pages[0])), written);
}

#[test]
fn a_font_added_to_an_opened_file_is_saved_with_it() {
    let mut app = open(&fixture("slots.fig"));
    let font = read(&format!(
        "{}/ui/fonts/InstrumentSans-Variable.ttf",
        env!("CARGO_MANIFEST_DIR")
    ));
    let input = DocumentFontInput {
        data: font.clone(),
        family: None,
        style: None,
    };
    app.document.register_fonts([input]).expect("register");
    app.add_rectangle(4000.0, 4000.0, 120.0, 80.0)
        .expect("draw");
    let path = temp_file("font.fig");
    app.save_to(&path).expect("save");
    let carried = |app: &App| {
        let fonts = app.document.fonts.values();
        fonts.into_iter().map(|font| font.data).collect::<Vec<_>>()
    };
    let mut again = open(&path);
    assert_eq!(carried(&again), std::slice::from_ref(&font));
    again
        .add_rectangle(4200.0, 4000.0, 120.0, 80.0)
        .expect("draw");
    again.save_to(&path).expect("save");
    assert_eq!(carried(&open(&path)), [font], "once, after a second save");
}
