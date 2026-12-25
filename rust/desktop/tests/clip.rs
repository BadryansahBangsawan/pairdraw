//! Copied layers reach other windows and the next start through the system clipboard: the layers
//! themselves are on it, a paste that cannot read them says so, SVG and Mermaid land in the target
//! as one undo step, and the import question does what each answer says.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use app_clipboard::ClipboardCommand;
use i_slint_backend_testing::mock_elapsed_time;
use pairdraw_desktop::clipboard::{DesktopClipboard, DesktopOsClipboard, MemoryOsClipboard};
use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, Frame, MainWindow, headless_app, headless_shell, headless_window, open_headless_session,
};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{read_collection, read_variable};
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::value::Val;
use scene_graph::types::{Color, Field, JsString, Record, SceneNode, decode_node_patch};
use serde_json::Value;
use slint::{ComponentHandle as _, Model as _};

// -- the session ----------------------------------------------------------------------------------

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

fn with<T>(run: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    run(&mut app)
}

fn js(text: &str) -> JsString {
    JsString::from(text)
}

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("pairdraw-clip-{}", std::process::id()))
}

/// Another start of the app with an empty document: only the system clipboard is carried over.
fn another_start(name: &str) {
    let os: Box<dyn DesktopOsClipboard> = match headless_shell() {
        Some(shell) => std::mem::replace(
            &mut shell.borrow_mut().u6.os_clipboard,
            Box::new(MemoryOsClipboard::new()),
        ),
        None => Box::new(MemoryOsClipboard::new()),
    };
    let path = temp_dir().join(format!("{name}.pen"));
    std::fs::write(&path, r#"{"version":"2.8","children":[]}"#).expect("write");
    open_headless_session(
        Some(&path.to_string_lossy()),
        1280.0,
        900.0,
        ui_theme::theme::AppTheme::Dark,
        LocalStorage::memory(),
    )
    .expect("open");
    // The window is on screen, and its view fitted, before a person pastes into it.
    mock_elapsed_time(Duration::from_millis(20));
    let shell = shell();
    let mut shell = shell.borrow_mut();
    shell.u6.os_clipboard = os;
    shell.u6.clipboard = DesktopClipboard::new();
}

fn first_start(name: &str) {
    if let Some(shell) = headless_shell() {
        shell.borrow_mut().u6.os_clipboard = Box::new(MemoryOsClipboard::new());
    }
    another_start(name);
}

fn clipboard(command: ClipboardCommand) {
    shell().borrow_mut().run_clipboard(command, None);
    mock_elapsed_time(Duration::from_millis(20));
}

fn paste_text(text: &str) {
    let shell = shell();
    (shell.borrow_mut().u6.os_clipboard)
        .write_text(text)
        .expect("clipboard");
    clipboard(ClipboardCommand::Paste);
}

fn clipboard_html() -> String {
    let shell = shell();
    let mut shell = shell.borrow_mut();
    (shell.u6.os_clipboard.read_text())
        .expect("clipboard")
        .unwrap_or_default()
}

fn dispatch(command: &str) {
    shell().borrow_mut().dispatch(command);
    mock_elapsed_time(Duration::from_millis(20));
}

fn toasts() -> Vec<String> {
    (window().get_toasts().iter())
        .map(|toast| toast.message.to_string())
        .collect()
}

// -- the document ---------------------------------------------------------------------------------

fn page() -> JsString {
    with(|app| app.page_id.clone())
}

fn add(kind: &str, parent: &JsString, json: &str) -> JsString {
    let patch = decode_node_patch(json).expect("patch");
    with(|app| {
        app.dirty = true;
        (app.document.graph_mut())
            .create_node(kind, parent, &patch)
            .expect("layer")
    })
}

fn node(id: &JsString) -> SceneNode {
    with(|app| app.document.graph().node(id).cloned().expect("layer"))
}

/// The layers in a layer; shared styles are not among them.
fn children(id: &JsString) -> Vec<SceneNode> {
    with(|app| {
        let graph = app.document.graph();
        (graph.get_children(id).iter())
            .filter_map(|id| graph.node(id).cloned())
            .filter(|node| node.shared_style_type.value().is_none_or(Option::is_none))
            .collect()
    })
}

fn names(nodes: &[SceneNode]) -> Vec<String> {
    (nodes.iter())
        .map(|node| node.name.value().expect("name").spelled())
        .collect()
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().expect("id")
}

fn select(ids: &[&JsString]) {
    let ids = ids.iter().map(|id| (*id).clone()).collect();
    with(|app| app.editor.set_selected_ids(ids));
}

fn selected() -> Vec<JsString> {
    with(|app| app.editor.state.selected_ids.clone())
}

fn solid([r, g, b]: [f64; 3]) -> String {
    format!(
        r#"[{{"type":"SOLID","color":{{"r":{r},"g":{g},"b":{b},"a":1}},"opacity":1,"visible":true}}]"#
    )
}

fn frame(name: &str, x: f64, y: f64) -> JsString {
    let fills = solid(GRAY);
    add(
        "FRAME",
        &page(),
        &format!(r#"{{"name":"{name}","x":{x},"y":{y},"width":400,"height":300,"fills":{fills}}}"#),
    )
}

/// The colour a layer draws first, in whole percent.
fn colour(node: &SceneNode) -> [i64; 3] {
    let fill = node.fills.value().and_then(|fills| fills.first());
    let color = &fill.expect("fill").color;
    [color.r, color.g, color.b].map(|channel| (channel * 100.0).round() as i64)
}

const GRAY: [f64; 3] = [0.5, 0.5, 0.5];
const RED: [f64; 3] = [1.0, 0.0, 0.0];
const BLUE: [f64; 3] = [0.0, 0.0, 1.0];

/// A frame holding a red box and a text, selected.
fn card(name: &str) -> JsString {
    let card = frame(name, 40.0, 40.0);
    let fills = solid(RED);
    add(
        "RECTANGLE",
        &card,
        &format!(
            r#"{{"name":"Box","x":20,"y":30,"width":120,"height":80,"cornerRadius":9,"fills":{fills}}}"#
        ),
    );
    add(
        "TEXT",
        &card,
        &format!(
            r#"{{"name":"Title","x":20,"y":140,"width":200,"height":30,"text":"Hello there","fontSize":20,"fills":{fills}}}"#
        ),
    );
    select(&[&card]);
    card
}

fn assert_card(name: &str) {
    let roots = children(&page());
    assert_eq!(names(&roots), [name]);
    let inside = children(&id_of(&roots[0]));
    assert_eq!(names(&inside), ["Box", "Title"]);
    assert_eq!(colour(&inside[0]), [100, 0, 0]);
    let size = |node: &SceneNode| (node.width.value().copied(), node.height.value().copied());
    assert_eq!(size(&roots[0]), (Some(400.0), Some(300.0)));
    assert_eq!(size(&inside[0]), (Some(120.0), Some(80.0)));
    assert_eq!(
        inside[1].text.value().expect("text").spelled(),
        "Hello there"
    );
}

// -- 1. the system clipboard ----------------------------------------------------------------------

fn copied_layers_outlive_the_app() {
    first_start("copy");
    card("Card");
    clipboard(ClipboardCommand::Copy);
    another_start("copy-next");
    clipboard(ClipboardCommand::Paste);
    assert_card("Card");
    let html = clipboard_html();
    assert!(
        html.contains("(figma)") && html.contains("(figmeta)"),
        "the layers as Figma and the web app read them"
    );
    dispatch("edit.undo");
    assert!(children(&page()).is_empty(), "one undo step");
}

fn cut_layers_outlive_the_app() {
    first_start("cut");
    card("Card");
    clipboard(ClipboardCommand::Cut);
    assert!(children(&page()).is_empty());
    another_start("cut-next");
    clipboard(ClipboardCommand::Paste);
    assert_card("Card");
}

/// Two windows: each has its own memory, and they share the system clipboard.
fn the_newest_copy_is_pasted_in_a_window_that_copied_before() {
    first_start("window-one");
    card("Old");
    clipboard(ClipboardCommand::Copy);
    let first = std::mem::take(&mut shell().borrow_mut().u6.clipboard);
    another_start("window-two");
    card("New");
    clipboard(ClipboardCommand::Copy);
    another_start("window-one-again");
    shell().borrow_mut().u6.clipboard = first;
    clipboard(ClipboardCommand::Paste);
    assert_card("New");
}

fn a_paste_that_cannot_be_read_says_so() {
    first_start("unreadable");
    let html = "<span data-metadata=\"<!--(figmeta)e30=(/figmeta)-->\"></span><span data-buffer=\"<!--(figma)AAAA(/figma)-->\"></span>";
    (shell().borrow_mut().u6.os_clipboard)
        .write_html(html, "")
        .expect("clipboard");
    clipboard(ClipboardCommand::Paste);
    assert!(children(&page()).is_empty());
    let shown = toasts();
    assert!(
        (shown.iter()).any(|toast| toast == "Clipboard does not contain design data."),
        "{shown:?}"
    );
}

/// An image fill pasted in another window keeps its picture.
fn a_copied_image_keeps_its_picture() {
    first_start("image");
    let scenes = scenes();
    let (hash, bytes) = images(&scenes[1]).pop().expect("image");
    let name = hash.spelled();
    with(|app| {
        (app.document.graph_mut())
            .images
            .insert(hash.clone(), bytes.clone())
    });
    let photo = add(
        "RECTANGLE",
        &page(),
        &format!(
            r#"{{"name":"Photo","x":10,"y":10,"width":90,"height":60,"fills":[{{"type":"IMAGE","color":{{"r":0,"g":0,"b":0,"a":1}},"imageHash":"{name}","imageScaleMode":"FILL","opacity":1,"visible":true}}]}}"#
        ),
    );
    select(&[&photo]);
    clipboard(ClipboardCommand::Copy);
    another_start("image-next");
    clipboard(ClipboardCommand::Paste);
    let roots = children(&page());
    assert_eq!(names(&roots), ["Photo"]);
    let fill = &roots[0].fills.value().expect("fills")[0];
    assert_eq!(fill.image_hash.value(), Some(&hash));
    let kept = with(|app| app.document.graph().images.get(&hash).cloned());
    assert!(kept == Some(bytes), "its bytes came along");
}

// What the web app writes for the scenes of `fixtures/clipboard` (`web.ts` there made the files).

/// The random number of every copy in `web.ts`.
const PASTE_ID: f64 = 1_234_567.0;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/clipboard")
}

fn scenes() -> Vec<Value> {
    let text = std::fs::read_to_string(fixtures().join("scenes.json")).expect("scenes");
    serde_json::from_str(&text).expect("scenes")
}

fn images(scene: &Value) -> Vec<(JsString, Vec<u8>)> {
    let images = scene["images"].as_object().into_iter().flatten();
    images
        .map(|(hash, bytes)| {
            let units: Vec<u16> = bytes.as_str().expect("base64").encode_utf16().collect();
            let bytes = pen::images::decode_base64(&units).expect("base64");
            (js(hash), bytes)
        })
        .collect()
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn copy_of_scene(scene: &Value) -> String {
    let mut next = 0;
    let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        next += 1;
        format!("7:{next}")
    }));
    let mut graph = Graph::new(ids).expect("graph");
    graph.images.extend(images(scene));
    for value in list(&scene["collections"]) {
        let collection = Val::parse(&value.to_string()).and_then(read_collection);
        graph
            .add_collection(collection.expect("collection"))
            .expect("collection");
    }
    for value in list(&scene["variables"]) {
        let variable = Val::parse(&value.to_string()).and_then(read_variable);
        graph
            .add_variable(variable.expect("variable"))
            .expect("variable");
    }
    let mut made = std::collections::HashMap::new();
    made.insert("page", graph.get_pages(false)[0].clone());
    for step in list(&scene["steps"]) {
        let text = |key: &str| step[key].as_str();
        let parent = made[text("parent").expect("parent")].clone();
        let patch = decode_node_patch(&step["overrides"].to_string()).expect("patch");
        let id = match text("instanceOf") {
            Some(component) => (graph.create_instance(&made[component], &parent, &patch))
                .expect("instance")
                .expect("instance"),
            None => {
                (graph.create_node(text("type").expect("type"), &parent, &patch)).expect("layer")
            }
        };
        made.insert(text("node").expect("node"), id);
    }
    let selected: Vec<SceneNode> = list(&scene["select"])
        .map(|name| graph.node(&made[name.as_str().expect("name")]).cloned())
        .map(|node| node.expect("layer"))
        .collect();
    let snapshot = core_editor::e3::clipboard::capture_snapshot(&graph, &selected).expect("copy");
    let host = core_font_host::process_host().expect("fonts");
    for style in ["Regular", "Bold"] {
        host.borrow_mut()
            .load_bundled("Inter", style)
            .expect("font");
    }
    let (shape_text, digests) = core_export::fig_write_runtime(Some(host));
    core_editor::e9::build_figma_clipboard_html(
        &snapshot,
        &graph.document_color_space,
        scene["properties"] == true,
        PASTE_ID,
        Some(&*shape_text),
        &*digests,
    )
    .expect("clipboard")
}

/// Byte for byte what the web app's Copy writes: text with fonts, an image, a component and its
/// instance, variables and styles, a vector, an auto layout frame and copied properties.
fn a_copy_is_the_web_apps_byte_for_byte() {
    let mut different = Vec::new();
    for scene in scenes() {
        let name = scene["name"].as_str().expect("name");
        let ours = copy_of_scene(&scene);
        // Kept for `web.ts read`, which pastes them with the web app's own code.
        if let Ok(folder) = std::env::var("CLIP_WRITE") {
            std::fs::write(PathBuf::from(folder).join(format!("{name}.html")), &ours)
                .expect("write");
        }
        let web = std::fs::read_to_string(fixtures().join(format!("{name}.html"))).expect("web");
        if ours != web {
            different.push(name.to_owned());
        }
    }
    assert!(different.is_empty(), "not the web app's: {different:?}");
}

// -- 2. SVG and Mermaid ---------------------------------------------------------------------------

/// The middle of what the panels, the islands and the dock leave free of the canvas, where the
/// person looks.
fn free_middle() -> (f64, f64) {
    let window = window();
    let frame = window.global::<Frame>();
    (
        f64::from(frame.get_free_x() + frame.get_free_width() / 2.0 - window.get_canvas_x()),
        f64::from(frame.get_free_y() + frame.get_free_height() / 2.0 - window.get_canvas_y()),
    )
}

/// A copy whose own place a panel covers is brought to where it shows.
fn a_paste_under_a_panel_is_brought_into_view() {
    first_start("covered");
    let fills = solid(RED);
    let mark = add(
        "RECTANGLE",
        &page(),
        &format!(r#"{{"name":"Mark","x":0,"y":0,"width":100,"height":100,"fills":{fills}}}"#),
    );
    select(&[&mark]);
    clipboard(ClipboardCommand::Copy);
    // The layer stands 60 to 160 from the window's left edge, all of it under the left panel.
    with(|app| {
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (60.0, 300.0, 1.0);
        app.sync_view();
    });
    clipboard(ClipboardCommand::Paste);
    let pasted = node(&selected()[0]);
    let at = |field: &Field<f64>| field.value().copied().expect("number");
    let shown = (at(&pasted.x) + 50.0 + 60.0, at(&pasted.y) + 50.0 + 300.0);
    let middle = free_middle();
    assert!(
        (shown.0 - middle.0).abs() < 1.0 && (shown.1 - middle.1).abs() < 1.0,
        "{shown:?} is not {middle:?}"
    );
}

/// Pastes `text` with a frame selected: one layer set in its middle, gone after one undo and back
/// after a redo.
fn pastes_into_the_frame(text: &str) {
    let target = frame("Target", 100.0, 60.0);
    select(&[&target]);
    paste_text(text);
    let made = children(&target);
    assert!(!made.is_empty(), "in the selected frame");
    assert_eq!(names(&children(&page())), ["Target"]);
    let mut bounds = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for node in (made.iter()).filter(|node| node.type_.value().unwrap().as_str() != "CONNECTOR") {
        let at = |field: &Field<f64>| field.value().copied().expect("number");
        let (x, y, w, h) = (at(&node.x), at(&node.y), at(&node.width), at(&node.height));
        bounds = [
            bounds[0].min(x),
            bounds[1].min(y),
            bounds[2].max(x + w),
            bounds[3].max(y + h),
        ];
    }
    // The middle of the free canvas, in the frame's own coordinates.
    let (width, height) = free_middle();
    let middle = with(|app| {
        (
            (width - app.viewport.pan_x) / app.viewport.zoom - 100.0,
            (height - app.viewport.pan_y) / app.viewport.zoom - 60.0,
        )
    });
    let centre = ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0);
    assert!(
        (centre.0 - middle.0).abs() < 1.0 && (centre.1 - middle.1).abs() < 1.0,
        "{centre:?} is not {middle:?}"
    );
    let ids: Vec<JsString> = made.iter().map(id_of).collect();
    assert_eq!(selected(), ids);
    dispatch("edit.undo");
    assert!(children(&target).is_empty(), "undo takes the paste back");
    assert_eq!(selected(), std::slice::from_ref(&target));
    dispatch("edit.redo");
    assert_eq!(names(&children(&target)), names(&made), "redo");
}

fn a_pasted_svg_is_one_undo_step_in_the_target() {
    first_start("svg");
    pastes_into_the_frame(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40" viewBox="0 0 80 40"><rect width="80" height="40" fill="#ff0000"/></svg>"##,
    );
}

fn a_pasted_flowchart_is_one_undo_step_in_the_target() {
    first_start("mermaid");
    pastes_into_the_frame("flowchart TD\n  A[Start] --> B[End]\n");
}

// -- 3. the import question -----------------------------------------------------------------------

/// A collection "Theme" with one colour "brand", and a colour style "Brand".
fn theme(id: &str, color: [f64; 3]) -> JsString {
    let variable = js(&format!("VariableID:{id}:2"));
    let collection = js(&format!("VariableCollectionId:{id}:1"));
    let [r, g, b] = color;
    with(|app| {
        let graph = app.document.graph_mut();
        graph
            .add_collection(Collection {
                id: collection.clone(),
                name: js("Theme"),
                modes: vec![Mode {
                    mode_id: js(&format!("{id}:0")),
                    name: js("Mode 1"),
                    condition: Field::Absent,
                    sort_position: Field::Absent,
                }],
                default_mode_id: js(&format!("{id}:0")),
                variable_ids: Vec::new(),
                deleted: Field::Absent,
                rest: Vec::new(),
            })
            .expect("collection");
        graph
            .add_variable(Variable {
                id: variable.clone(),
                name: js("brand"),
                type_: VarType::Color,
                collection_id: collection,
                values_by_mode: Record(vec![(
                    js(&format!("{id}:0")),
                    VarValue::Color(Color { r, g, b, a: 1.0 }),
                )]),
                description: js(""),
                hidden_from_publishing: false,
                deleted: Field::Absent,
                rest: Vec::new(),
            })
            .expect("variable");
    });
    let fills = solid(color);
    let source = format!(
        r#"{{"drawio":null,"editedFields":[],"fig":{{"componentPropAssignments":[],"derivedSymbolData":[],"derivedSymbolDataLayoutVersion":null,"layout":null,"rawNodeFields":{{}},"rawSize":null,"rawTransform":null,"symbolOverrides":[],"uniformScaleFactor":null}},"format":null,"id":"S:{id}","orderKey":null}}"#
    );
    add(
        "RECTANGLE",
        &page(),
        &format!(
            r#"{{"name":"Brand","visible":false,"sharedStyleType":"FILL","source":{source},"fills":{fills}}}"#
        ),
    );
    variable
}

fn styles() -> Vec<String> {
    with(|app| {
        (app.document.graph().nodes())
            .filter(|node| node.shared_style_type.value().is_some_and(Option::is_some))
            .map(|node| node.name.value().expect("name").spelled())
            .collect()
    })
}

fn style_of(node: &SceneNode) -> Option<String> {
    let link = node.fill_style_id.value().cloned().flatten()?;
    with(|app| {
        (app.document.graph().nodes())
            .find(|style| {
                let source = style.source.value().and_then(|source| source.id.as_ref());
                source == Some(&link)
            })
            .map(|style| style.name.value().expect("name").spelled())
    })
}

fn collections() -> Vec<String> {
    with(|app| {
        (app.document.graph().vars().collections().values())
            .map(|collection| collection.name.spelled())
            .collect()
    })
}

/// The variable a layer's first fill follows, by the name of its collection.
fn follows(node: &SceneNode) -> Option<String> {
    let bound = node.bound_variables.value()?;
    let (_, id) = bound
        .0
        .iter()
        .find(|(key, _)| key.spelled() == "fills/0/color")?;
    let id = id.clone();
    with(|app| {
        let vars = app.document.graph().vars();
        let variable = vars.variables().get(&id)?;
        let collection = vars.collections().get(&variable.collection_id)?;
        Some(collection.name.spelled())
    })
}

/// The colour in the middle of a layer of the page, as the canvas draws it.
fn drawn(node: &SceneNode) -> [u8; 3] {
    let at = |field: &Field<f64>| field.value().copied().expect("number");
    let middle = (
        at(&node.x) + at(&node.width) / 2.0,
        at(&node.y) + at(&node.height) / 2.0,
    );
    with(|app| {
        app.editor.clear_selection();
        let (x, y) = app.viewport.canvas_to_screen(middle.0, middle.1);
        let (pixels, width, _) = app.render_canvas_rgba().expect("raster");
        let index = (y.round() as usize * width as usize + x.round() as usize) * 4;
        [pixels[index], pixels[index + 1], pixels[index + 2]]
    })
}

/// A box that follows red "brand" and one with the red style "Brand" are copied to a document with
/// blue ones, and `answer` is given.
fn paste_themed(name: &str, answer: impl FnOnce(&mut Shell)) -> [SceneNode; 2] {
    first_start(name);
    let variable = theme("70", RED);
    let fills = solid(RED);
    let themed = add(
        "RECTANGLE",
        &page(),
        &format!(
            r#"{{"name":"Themed","x":10,"y":10,"width":50,"height":50,"fills":{fills},"boundVariables":{{"fills/0/color":"{}"}}}}"#,
            variable.spelled()
        ),
    );
    let styled = add(
        "RECTANGLE",
        &page(),
        &format!(
            r#"{{"name":"Styled","x":90,"y":10,"width":50,"height":50,"fills":{fills},"fillStyleId":"S:70"}}"#
        ),
    );
    select(&[&themed, &styled]);
    clipboard(ClipboardCommand::Copy);
    dispatch("new");
    theme("80", BLUE);
    clipboard(ClipboardCommand::Paste);
    let shell = shell();
    let mut shell = shell.borrow_mut();
    assert!(shell.u6.import_open, "the app asks");
    let conflicts: Vec<&str> = (shell.u6.import_conflicts.iter())
        .map(|conflict| conflict.name.as_str())
        .collect();
    assert_eq!(conflicts, ["Theme", "Brand"]);
    answer(&mut shell);
    drop(shell);
    let roots = children(&page());
    assert_eq!(names(&roots), ["Themed", "Styled"]);
    [roots[0].clone(), roots[1].clone()]
}

fn pasted_as_is_it_keeps_its_colour_and_follows_nothing() {
    let [pasted, styled] = paste_themed("as-is", |shell| shell.answer_import_dialog(1));
    assert_eq!(colour(&pasted), [100, 0, 0]);
    assert_eq!(follows(&pasted), None);
    assert_eq!(collections(), ["Theme"]);
    assert_eq!((colour(&styled), style_of(&styled)), ([100, 0, 0], None));
    assert_eq!(styles(), ["Brand"]);
    dispatch("edit.undo");
    assert!(children(&page()).is_empty());
}

fn imported_it_follows_the_collection_of_the_same_name() {
    let [pasted, styled] = paste_themed("reuse", |shell| shell.answer_import_dialog(2));
    assert_eq!(collections(), ["Theme"]);
    assert_eq!(follows(&pasted).as_deref(), Some("Theme"));
    // It keeps the colour it was copied with until this document's changes, as
    // `keepPastedBoundPaints` has it; a style it reuses gives its own at once.
    assert_eq!(drawn(&pasted), [255, 0, 0]);
    assert_eq!(styles(), ["Brand"]);
    assert_eq!(style_of(&styled).as_deref(), Some("Brand"));
    assert_eq!(drawn(&styled), [0, 0, 255]);
}

fn added_renamed_it_brings_its_own_collection() {
    let [pasted, styled] = paste_themed("renamed", |shell| {
        let ids: Vec<String> = (shell.u6.import_conflicts.iter())
            .map(|conflict| conflict.id.clone())
            .collect();
        for id in ids {
            shell.set_import_conflict_resolution(&id, "add-renamed");
        }
        shell.answer_import_dialog(2);
    });
    assert_eq!(collections(), ["Theme", "Theme 2"]);
    assert_eq!(follows(&pasted).as_deref(), Some("Theme 2"));
    assert_eq!(drawn(&pasted), [255, 0, 0]);
    assert_eq!(style_of(&styled).as_deref(), Some("Brand 2"));
    assert_eq!(drawn(&styled), [255, 0, 0]);
    dispatch("edit.undo");
    assert!(children(&page()).is_empty());
    assert_eq!(collections(), ["Theme"], "one undo takes all of it back");
    assert_eq!(styles(), ["Brand"]);
}

/// An instance brings its component once, however often it is pasted.
fn an_instance_brings_its_component_once() {
    first_start("component");
    let fills = solid(RED);
    let component = add(
        "COMPONENT",
        &page(),
        &format!(r#"{{"name":"Button","x":10,"y":10,"width":100,"height":40,"fills":{fills}}}"#),
    );
    let instance = place(&component);
    select(&[&instance]);
    clipboard(ClipboardCommand::Copy);
    dispatch("new");
    let count = |kind: &str| {
        with(|app| {
            (app.document.graph().nodes())
                .filter(|node| {
                    node.type_
                        .value()
                        .is_some_and(|type_| type_.as_str() == kind)
                })
                .count()
        })
    };
    clipboard(ClipboardCommand::Paste);
    assert_eq!((count("COMPONENT"), count("INSTANCE")), (1, 1));
    with(|app| app.editor.clear_selection());
    clipboard(ClipboardCommand::Paste);
    assert_eq!((count("COMPONENT"), count("INSTANCE")), (1, 2));
}

fn place(component: &JsString) -> JsString {
    let at = decode_node_patch(r#"{"x":200,"y":10}"#).expect("patch");
    let page = page();
    with(|app| {
        (app.document.graph_mut())
            .create_instance(component, &page, &at)
            .expect("instance")
            .expect("instance")
    })
}

// -- 4. copied properties -------------------------------------------------------------------------

fn copied_properties_do_not_paste_as_layers() {
    first_start("properties");
    card("Card");
    dispatch("copy-properties");
    assert!(!clipboard_html().is_empty(), "properties were copied");
    clipboard(ClipboardCommand::Paste);
    assert_card("Card");
    // Nor in another window, which has only the system clipboard.
    another_start("properties-next");
    clipboard(ClipboardCommand::Paste);
    assert!(children(&page()).is_empty());
    assert!(toasts().is_empty(), "{:?}", toasts());
}

// -- 5. Cut inside an instance --------------------------------------------------------------------

fn cut_in_an_instance_hides_the_layer() {
    first_start("instance");
    let component = add(
        "COMPONENT",
        &page(),
        r#"{"name":"Button","x":10,"y":10,"width":100,"height":40}"#,
    );
    let fills = solid(RED);
    add(
        "RECTANGLE",
        &component,
        &format!(r#"{{"name":"Mark","x":4,"y":4,"width":20,"height":20,"fills":{fills}}}"#),
    );
    let instance = place(&component);
    let mark = id_of(&children(&instance)[0]);
    select(&[&mark]);
    clipboard(ClipboardCommand::Cut);
    assert!(!clipboard_html().is_empty(), "the layer was copied");
    assert_eq!(node(&mark).visible.value(), Some(&false), "hidden");
    assert!(selected().is_empty(), "nothing stays selected after Cut");
    clipboard(ClipboardCommand::Paste);
    assert_eq!(
        names(&children(&page())),
        ["Button", "Button", "Mark"],
        "and it is on the clipboard"
    );
    dispatch("edit.undo");
    dispatch("edit.undo");
    assert_eq!(node(&mark).visible.value(), Some(&true), "undo shows it");
}

// -- all of it ------------------------------------------------------------------------------------

/// Slint's testing platform belongs to one thread, so the scenes run one after another in a single
/// test; every failing one is named.
#[test]
fn copied_layers_reach_other_windows() {
    std::fs::create_dir_all(temp_dir()).expect("dir");
    let scenes: &[(&str, fn())] = &[
        ("copy", copied_layers_outlive_the_app),
        ("cut", cut_layers_outlive_the_app),
        (
            "two windows",
            the_newest_copy_is_pasted_in_a_window_that_copied_before,
        ),
        ("image", a_copied_image_keeps_its_picture),
        ("bytes", a_copy_is_the_web_apps_byte_for_byte),
        ("unreadable", a_paste_that_cannot_be_read_says_so),
        ("svg", a_pasted_svg_is_one_undo_step_in_the_target),
        ("mermaid", a_pasted_flowchart_is_one_undo_step_in_the_target),
        ("covered", a_paste_under_a_panel_is_brought_into_view),
        (
            "as is",
            pasted_as_is_it_keeps_its_colour_and_follows_nothing,
        ),
        ("reuse", imported_it_follows_the_collection_of_the_same_name),
        ("renamed", added_renamed_it_brings_its_own_collection),
        ("component", an_instance_brings_its_component_once),
        ("properties", copied_properties_do_not_paste_as_layers),
        ("instance", cut_in_an_instance_hides_the_layer),
    ];
    let only = std::env::var("CLIP_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, scene)| std::panic::catch_unwind(scene).is_err())
        .map(|(name, _)| *name)
        .collect();
    std::fs::remove_dir_all(temp_dir()).expect("clean");
    assert!(failed.is_empty(), "failed: {failed:#?}");
}
