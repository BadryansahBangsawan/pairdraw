//! Component instances and connectors follow the edits of a person's own hands, one undo takes an
//! edit back whole, and a save keeps what they became. Every case runs in a file opened page by
//! page and in a new document, against what the TS editor and its writer give
//! (`parity/fixtures/save-parts.json`).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::mock_elapsed_time;
use pairdraw_desktop::document::Document;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, MainWindow, Panels, headless_app, headless_shell, headless_window, open_headless_session,
};
use scene_graph::scene::Graph;
use scene_graph::types::{
    ConnectorEndpoint, ConnectorLineType, ConnectorMagnet, JsString, NodePatch, SceneNode, Vector,
    decode_node_patch,
};
use serde_json::Value;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, SharedString};

type R<T> = Result<T, String>;

const GREY: &str = r#""fills":[{"type":"SOLID","color":{"r":0.5,"g":0.5,"b":0.5,"a":1},"opacity":1,"visible":true}]"#;

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn front() -> Rc<RefCell<App>> {
    headless_app().expect("app")
}

fn with<T>(run: impl FnOnce(&mut App) -> T) -> T {
    run(&mut front().borrow_mut())
}

fn run(id: &str) {
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow_mut().dispatch(id), "{id} did not run");
    mock_elapsed_time(Duration::from_millis(20));
}

fn send(event: WindowEvent) {
    window().window().dispatch_event(event);
    mock_elapsed_time(Duration::from_millis(1));
}

fn js(text: &str) -> JsString {
    JsString::from(text)
}

// -- the document ---------------------------------------------------------------------------------

fn patch(json: &str) -> NodePatch {
    decode_node_patch(&format!("{{{json}}}")).expect("patch")
}

/// The document of `save-parts.fig` without its second page, made by hand.
struct Maker<'a> {
    graph: &'a mut Graph,
    page: JsString,
}

impl Maker<'_> {
    fn make(
        &mut self,
        kind: &str,
        parent: &JsString,
        name: &str,
        at: [f64; 4],
        more: &str,
    ) -> R<JsString> {
        let [x, y, width, height] = at;
        let comma = if more.is_empty() { "" } else { "," };
        let fields = format!(
            r#""name":"{name}","x":{x},"y":{y},"width":{width},"height":{height},{GREY}{comma}{more}"#
        );
        self.graph.create_node(kind, parent, &patch(&fields))
    }

    fn place(
        &mut self,
        component: &JsString,
        parent: &JsString,
        name: &str,
        at: [f64; 2],
    ) -> R<JsString> {
        let place = patch(&format!(r#""x":{},"y":{}"#, at[0], at[1]));
        let id = self
            .graph
            .create_instance(component, parent, &place)?
            .ok_or("no instance")?;
        self.graph
            .update_node(&id, patch(&format!(r#""name":"{name}""#)))?;
        Ok(id)
    }

    fn connect(
        &mut self,
        name: &str,
        [start, end]: [ConnectorEndpoint; 2],
        line: Option<ConnectorLineType>,
        text: Option<&str>,
    ) -> R<JsString> {
        let page = self.page.clone();
        let name = patch(&format!(r#""name":"{name}""#));
        let text = text.map(js);
        self.graph
            .create_connector(&page, start, end, line, None, None, text.as_ref(), name)
    }

    fn all(&mut self) -> R<()> {
        let page = self.page.clone();
        let star = self.make("COMPONENT", &page, "Star", [0.0, 400.0, 20.0, 20.0], "")?;
        self.make("RECTANGLE", &star, "Star dot", [2.0, 2.0, 10.0, 10.0], "")?;
        let heart = self.make("COMPONENT", &page, "Heart", [40.0, 400.0, 20.0, 20.0], "")?;
        self.make("RECTANGLE", &heart, "Heart dot", [4.0, 4.0, 12.0, 12.0], "")?;
        let main = self.make("COMPONENT", &page, "Main", [0.0, 0.0, 100.0, 60.0], "")?;
        self.make("RECTANGLE", &main, "Back", [0.0, 0.0, 100.0, 60.0], "")?;
        let go = r#""text":"Go","textAutoResize":"NONE""#;
        self.make("TEXT", &main, "Label", [10.0, 20.0, 40.0, 20.0], go)?;
        self.place(&star, &main, "Icon", [70.0, 10.0])?;
        self.place(&main, &page, "Copy", [0.0, 100.0])?;
        self.place(&main, &page, "Overridden", [0.0, 200.0])?;
        let label = find(self.graph, "Overridden/Label");
        self.graph.update_node(&label, patch(r#""text":"Mine""#))?;
        self.graph.record_instance_override(&label, &[js("text")])?;
        self.place(&main, &page, "Swapped", [0.0, 300.0])?;
        let flow = r#""layoutMode":"VERTICAL","itemSpacing":10,"primaryAxisSizing":"HUG","counterAxisSizing":"HUG""#;
        let stack = self.make("FRAME", &page, "Stack", [200.0, 400.0, 60.0, 50.0], flow)?;
        self.make("RECTANGLE", &stack, "One", [0.0, 0.0, 60.0, 20.0], "")?;
        self.make("RECTANGLE", &stack, "Two", [0.0, 30.0, 60.0, 20.0], "")?;
        let p = self.make("RECTANGLE", &page, "P", [300.0, 0.0, 50.0, 50.0], "")?;
        let q = self.make("RECTANGLE", &page, "Q", [600.0, 0.0, 50.0, 50.0], "")?;
        let r = self.make("RECTANGLE", &page, "R", [600.0, 500.0, 50.0, 50.0], "")?;
        let elbowed = Some(ConnectorLineType::Elbowed);
        self.connect("Plain", [on(&p), on(&q)], None, None)?;
        self.connect("Said", [on(&q), on(&r)], None, Some("Yes"))?;
        self.connect("Bent", [on(&p), on(&r)], elbowed, None)?;
        let kept = self.connect("Kept", [on(&p), on(&r)], elbowed, None)?;
        let bend =
            r#""connectorControlPoints":[{"position":{"x":200,"y":200},"direction":"VERTICAL"}]"#;
        self.graph.update_node(&kept, patch(bend))?;
        self.graph.layout_connector(&kept, false, false)?;
        self.connect(
            "Loose",
            [free(420.0, 420.0), free(520.0, 450.0)],
            None,
            None,
        )?;
        Ok(())
    }
}

fn on(layer: &JsString) -> ConnectorEndpoint {
    ConnectorEndpoint {
        magnet: ConnectorMagnet::Auto,
        node_id: Some(layer.clone()),
        position: Vector { x: 0.0, y: 0.0 },
    }
}

fn free(x: f64, y: f64) -> ConnectorEndpoint {
    ConnectorEndpoint {
        magnet: ConnectorMagnet::None,
        node_id: None,
        position: Vector { x, y },
    }
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../parity/fixtures")
        .join(name)
}

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("pairdraw-save-parts-{}", std::process::id()))
}

/// The document in front: the file, its first page read, or a new one with the same layers.
fn open(kind: &str) {
    let source = temp_dir().join("save-parts.fig");
    std::fs::copy(fixture("save-parts.fig"), &source).expect("copy");
    open_headless_session(
        Some(&source.to_string_lossy()),
        1600.0,
        1600.0,
        ui_theme::theme::AppTheme::Dark,
        LocalStorage::memory(),
    )
    .expect("open");
    if kind == "new" {
        run("new");
        with(|app| {
            let page = app.page_id.clone();
            let graph = app.document.graph_mut();
            Maker { graph, page }.all().expect("layers");
            let settled = app.editor.follow_edits(app.document.graph_mut());
            settled.expect("settled");
        });
    }
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    with(|app| {
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (300.0, 90.0, 1.0);
        app.sync_view();
        app.dirty = true;
        app.editor.undo.clear();
    });
    mock_elapsed_time(Duration::from_millis(50));
}

// -- reading it -----------------------------------------------------------------------------------

fn child(graph: &Graph, parent: &JsString, name: &str) -> Option<JsString> {
    graph.get_children(parent).into_iter().find(|id| {
        let name_of = |node: &SceneNode| node.name.value().map(|name| name.spelled());
        graph.node(id).and_then(name_of).as_deref() == Some(name)
    })
}

/// The layer at a path of names on the first page.
fn find(graph: &Graph, path: &str) -> JsString {
    path.split('/')
        .fold(graph.get_pages(false)[0].clone(), |at, name| {
            child(graph, &at, name).unwrap_or_else(|| panic!("no layer {path}"))
        })
}

fn layer(path: &str) -> JsString {
    with(|app| find(app.document.graph(), path))
}

fn number(value: f64) -> f64 {
    (value * 100.0).round() / 100.0 + 0.0
}

fn end(end: Option<&Option<ConnectorEndpoint>>) -> String {
    end.and_then(Option::as_ref).map_or("-".into(), |end| {
        let on = if end.node_id.is_some() { "@" } else { "" };
        format!("{},{}{on}", number(end.position.x), number(end.position.y))
    })
}

fn below(graph: &Graph, id: &JsString, path: &str, out: &mut Vec<String>) {
    let children = graph.get_children(id);
    let name = |id: &JsString| {
        graph
            .node(id)
            .and_then(|n| n.name.value().map(|n| n.spelled()))
    };
    if children.len() > 1 && !path.is_empty() {
        let names: Vec<String> = children.iter().filter_map(name).collect();
        out.push(format!("{path} holds {}", names.join(", ")));
    }
    for child in &children {
        let node = graph.node(child).expect("layer");
        let kind = node.type_.value().map(|k| k.as_str()).unwrap_or_default();
        let at = |field: &scene_graph::types::Field<f64>| {
            number(field.value().copied().unwrap_or(f64::NAN))
        };
        let path = format!("{path}/{}", name(child).unwrap_or_default());
        if kind == "CONNECTOR" {
            let points = node
                .connector_control_points
                .value()
                .map_or(String::new(), |all| {
                    all.iter()
                        .map(|p| format!(" {},{}", number(p.position.x), number(p.position.y)))
                        .collect()
                });
            let (start, stop) = (node.connector_start.value(), node.connector_end.value());
            out.push(format!(
                "{path} CONNECTOR {} {}{points}",
                end(start),
                end(stop)
            ));
            line_and_label(graph, child, &path, out);
            continue;
        }
        let mut line = format!(
            "{path} {kind} {},{} {}x{}",
            at(&node.x),
            at(&node.y),
            at(&node.width),
            at(&node.height)
        );
        if kind == "TEXT" {
            let text = node.text.value().map(|t| t.spelled()).unwrap_or_default();
            line.push_str(&format!(" \"{text}\""));
        }
        if kind == "INSTANCE" {
            let main = node.component_id.value().cloned().flatten();
            line.push_str(&format!(
                " of {}",
                main.and_then(|id| name(&id)).unwrap_or_default()
            ));
        }
        out.push(line);
        below(graph, child, &path, out);
    }
}

/// A labelled connector's box follows its label's font, so its line and label are read on the
/// canvas.
fn line_and_label(graph: &Graph, connector: &JsString, path: &str, out: &mut Vec<String>) {
    for id in graph.get_children(connector) {
        let node = graph.node(&id).expect("sublayer");
        let (x, y) = graph.absolute_position_of(node);
        let size = |field: &scene_graph::types::Field<f64>| field.value().copied().unwrap_or(0.0);
        let (width, height) = (size(&node.width), size(&node.height));
        let text = node.text.value().map(|t| t.spelled()).unwrap_or_default();
        if child(graph, connector, "Line").as_ref() == Some(&id) {
            out.push(format!(
                "{path}/Line {},{} {}x{}",
                number(x),
                number(y),
                number(width),
                number(height)
            ));
        } else if !text.is_empty() {
            let (x, y) = (number(x + width / 2.0), number(y + height / 2.0));
            out.push(format!("{path}/Label centre {x},{y} \"{text}\""));
        }
    }
}

fn readout(graph: &Graph) -> Vec<String> {
    let mut out = Vec::new();
    for page in graph.get_pages(false) {
        below(graph, &page, "", &mut out);
    }
    out
}

fn shown() -> Vec<String> {
    with(|app| readout(app.document.graph()))
}

/// The lines only one of the two has, as `diff` marks them.
fn change(before: &[String], after: &[String]) -> Vec<String> {
    let only = |a: &[String], b: &[String], mark: &str| {
        let mut left = b.to_vec();
        a.iter()
            .filter(|line| match left.iter().position(|other| other == *line) {
                Some(at) => {
                    left.swap_remove(at);
                    false
                }
                None => true,
            })
            .map(|line| format!("{mark} {line}"))
            .collect::<Vec<_>>()
    };
    let mut lines = [only(before, after, "-"), only(after, before, "+")].concat();
    lines.sort();
    lines
}

// -- the edits ------------------------------------------------------------------------------------

fn select(paths: &[&str]) {
    let ids = paths.iter().map(|path| layer(path)).collect();
    with(|app| app.editor.set_selected_ids(ids));
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().refresh_panels(true);
    mock_elapsed_time(Duration::from_millis(20));
}

fn field(path: &str, id: &str, value: &str) {
    select(&[path]);
    window()
        .global::<Panels>()
        .invoke_field(id.into(), value.into());
    mock_elapsed_time(Duration::from_millis(20));
}

fn retype(path: &str, text: &str) {
    let id = layer(path);
    with(|app| {
        let App {
            document,
            editor,
            input,
            ..
        } = app;
        input.start_text_editing(editor, document.graph(), &id);
    });
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().refresh_canvas_ui();
    shell.borrow_mut().text_edited(text, text.len(), text.len());
    with(|app| app.commit_text()).expect("commit");
}

/// A drag in steps, as a hand moves.
fn drag(from: (f64, f64), by: (f64, f64)) {
    let at = |part: f64| {
        let (x, y) = with(|app| {
            app.viewport
                .canvas_to_screen(from.0 + by.0 * part, from.1 + by.1 * part)
        });
        let window = window();
        LogicalPosition::new(
            window.get_canvas_x() + x as f32,
            window.get_canvas_y() + y as f32,
        )
    };
    let button = PointerEventButton::Left;
    send(WindowEvent::PointerMoved { position: at(0.0) });
    send(WindowEvent::PointerPressed {
        position: at(0.0),
        button,
    });
    for step in 1..=5 {
        let position = at(f64::from(step) / 5.0);
        send(WindowEvent::PointerMoved { position });
    }
    send(WindowEvent::PointerReleased {
        position: at(1.0),
        button,
    });
    mock_elapsed_time(Duration::from_millis(20));
}

/// Shift with an arrow key: ten at a time.
fn nudge(path: &str, key: Key, times: usize) {
    select(&[path]);
    window().invoke_focus_canvas();
    let hold = |key: Key| {
        send(WindowEvent::KeyPressed {
            text: SharedString::from(key),
        });
    };
    let let_go = |key: Key| {
        send(WindowEvent::KeyReleased {
            text: SharedString::from(key),
        });
    };
    hold(Key::Shift);
    for _ in 0..times {
        hold(key);
        let_go(key);
    }
    let_go(Key::Shift);
    // The step is recorded once the keys pause.
    mock_elapsed_time(Duration::from_millis(1000));
}

fn swap(instance: &str, component: &str) {
    let (instance, component) = (layer(instance), layer(component));
    with(|app| {
        let App {
            document, editor, ..
        } = app;
        let swapped = editor.swap_instance(document.graph_mut(), &instance, &component);
        assert_eq!(swapped, Ok(true));
    });
}

/// A name of `save-parts.json` and the hand that makes the edit.
const EDITS: [(&str, fn()); 13] = [
    ("main", || field("Main/Back", "width", "80")),
    ("label", || retype("Main/Label", "Stop")),
    ("nested", || field("Star/Star dot", "width", "16")),
    ("added", || {
        select(&["Main/Back"]);
        run("selection.duplicate");
    }),
    ("gone", || {
        select(&["Main/Back"]);
        run("selection.delete");
    }),
    ("swap", || swap("Swapped/Icon", "Heart")),
    ("drag", || drag((625.0, 25.0), (0.0, 130.0))),
    ("nudge", || nudge("R", Key::RightArrow, 6)),
    ("size", || field("P", "width", "90")),
    ("loose", || nudge("Loose", Key::DownArrow, 5)),
    ("dragLoose", || drag((470.0, 435.0), (40.0, 30.0))),
    ("align", || {
        select(&["Loose", "R"]);
        run("arrange.align-top");
    }),
    ("stack", || {
        select(&["Stack/One"]);
        run("selection.duplicate");
    }),
];

fn lines(value: &Value) -> Vec<String> {
    let all = value.as_array().expect("lines");
    all.iter()
        .map(|line| line.as_str().expect("line").to_owned())
        .collect()
}

/// The file as it opens again, each page shown once.
fn reopened(path: &str) -> Vec<String> {
    let mut app = App::open(path, 1280.0, 800.0, None).expect("open again");
    for page in app.document.graph().get_pages(false) {
        app.switch_page(&page).expect("show");
    }
    readout(app.document.graph())
}

fn check(kind: &str, name: &str, edit: fn(), expected: &Value) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut same = |what: &str, got: Vec<String>, wanted: Vec<String>| {
        if got != wanted {
            let lines = change(&wanted, &got).join("\n    ");
            wrong.push(format!(
                "{kind} {name}, {what} (- TS, + here):\n    {lines}"
            ));
        }
    };
    open(kind);
    let before = shown();
    same(
        "before",
        change(&lines(&expected["before"]), &before),
        vec![],
    );
    edit();
    let after = shown();
    same(
        "edited",
        change(&before, &after),
        lines(&expected[name]["edited"]),
    );
    run("edit.undo");
    same("undone", change(&before, &shown()), vec![]);
    let more = with(|app| app.editor.undo.can_undo());
    same(
        "one step",
        vec![format!("more to undo: {more}")],
        vec!["more to undo: false".into()],
    );
    run("edit.redo");
    same("redone", change(&after, &shown()), vec![]);
    let path = temp_dir().join(format!("{kind}-{name}.fig"));
    let path = path.to_string_lossy();
    with(|app| app.save_to(&path)).expect("save");
    let edited = lines(&expected["before"]);
    let mut wanted: Vec<String> = edited;
    for step in ["edited", "saved"] {
        for line in lines(&expected[name][step]) {
            let (mark, line) = line.split_at(2);
            if mark == "+ " {
                wanted.push(line.to_owned());
            } else if let Some(at) = wanted.iter().position(|other| other == line) {
                wanted.remove(at);
            }
        }
    }
    same("opened again", change(&wanted, &reopened(&path)), vec![]);
    // The file itself holds the route the canvas showed, before anything routes it again.
    let mut file = Document::open(&path).expect("read the file");
    file.load_all_pages().expect("pages");
    let routes = |lines: Vec<String>| -> Vec<String> {
        let of_a_route = |line: &String| line.contains(" CONNECTOR ") || line.contains("/Line ");
        lines.into_iter().filter(of_a_route).collect()
    };
    let (seen, held) = (routes(reopened(&path)), routes(readout(file.graph())));
    same("routes in the file", change(&seen, &held), vec![]);
    wrong
}

/// A folder that takes no new file: the file in it stays as it was, the document stays unsaved,
/// and the next save that works has every edit.
#[cfg(unix)]
#[test]
fn a_save_that_fails_leaves_the_old_file_whole() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = temp_dir().join("refused");
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("kept.fig");
    std::fs::copy(fixture("save-parts.fig"), &path).expect("copy");
    let old = std::fs::read(&path).expect("read");
    let name = path.to_string_lossy();
    let mut app = App::open(&name, 1280.0, 800.0, None).expect("open");
    app.add_rectangle(4000.0, 4000.0, 120.0, 80.0)
        .expect("draw");
    let allow = |mode: u32| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&dir, mode).expect("mode");
    };
    allow(0o555);
    let refused = app.save_to(&name);
    allow(0o755);
    assert!(refused.is_err(), "the folder takes no file");
    assert!(std::fs::read(&path).expect("read") == old, "the same bytes");
    let files = std::fs::read_dir(&dir).expect("list").count();
    assert_eq!(files, 1, "nothing half written stays beside it");
    assert!(app.has_unsaved_changes(), "still unsaved");
    app.save_to(&name).expect("save");
    assert!(!app.has_unsaved_changes());
    let before = App::open(
        &fixture("save-parts.fig").to_string_lossy(),
        1280.0,
        800.0,
        None,
    );
    let before = readout(before.expect("open").document.graph());
    let again = App::open(&name, 1280.0, 800.0, None).expect("open again");
    let added = change(&before, &readout(again.document.graph()));
    assert_eq!(added, ["+ /Rectangle 1 RECTANGLE 4000,4000 120x80"]);
}

#[test]
fn instances_and_connectors_follow_an_edit_and_are_saved() {
    std::fs::create_dir_all(temp_dir()).expect("dir");
    let expected = std::fs::read_to_string(fixture("save-parts.json")).expect("expected");
    let expected: Value = serde_json::from_str(&expected).expect("json");
    let only = std::env::var("SAVE_PARTS_ONLY").unwrap_or_default();
    let mut failed = Vec::new();
    let mut cases = 0;
    for kind in ["opened", "new"] {
        for (name, edit) in EDITS {
            if !format!("{kind} {name}").contains(&only) {
                continue;
            }
            cases += 1;
            let result = std::panic::catch_unwind(|| check(kind, name, edit, &expected[kind]));
            let wrong = result.unwrap_or_else(|_| vec!["it stopped".into()]);
            let verdict = if wrong.is_empty() { "ok" } else { "FAILED" };
            println!("{kind} {name}: {verdict}");
            wrong.iter().for_each(|line| println!("  {line}"));
            if !wrong.is_empty() {
                failed.push(format!("{kind} {name}"));
            }
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {cases} failed: {failed:#?}",
        failed.len()
    );
}
