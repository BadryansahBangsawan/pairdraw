//! Edits that must not be lost or land in the wrong place: what is still being typed, dragged or
//! picked when another document comes to the front, the whole effect of a text edit and of its
//! undo, changes that count as unsaved, results of image services, and the online font switches.

#[path = "../src/u14_scene.rs"]
#[allow(dead_code)]
mod u14_scene;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use core_web_font::{FetchError, FetchInit, FetchResponse, ProviderId, WebFontFetch};
use desktop_media::http::{
    BodyError, HttpClient, HttpError, HttpRequest, RawResponse, ResponseBody,
};
use desktop_media::image_ai::types::ImageAIOrientation;
use desktop_media::vectorize::providers::VectorizeProviderId;
use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::shell::{QueuedFilePicker, Shell, handle_winit_ime};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, Fonts, MainWindow, Panels, U4, U8, U9, Vars, headless_app, headless_shell,
    headless_window, open_headless_session,
};
use pairdraw_mcp_host::HttpClientSource;
use pairdraw_mcp_server::ToolCallRequest;
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::{Field, JsString, NodePatch, Record, SceneNode, decode_node_patch};
use serde_json::json;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::winit_030::winit::event::Ime;
use slint::{ComponentHandle as _, LogicalPosition, Model as _};
use u14_scene::{Ids, Scene};

type Point = (f32, f32);
type Document = Rc<RefCell<App>>;

// -- the pointer and the keys ---------------------------------------------------------------------

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

fn front() -> Document {
    headless_app().expect("app")
}

fn with<T>(run: impl FnOnce(&mut App) -> T) -> T {
    run(&mut front().borrow_mut())
}

fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
}

fn send(event: WindowEvent) {
    window().window().dispatch_event(event);
    mock_elapsed_time(Duration::from_millis(1));
}

fn move_to((x, y): Point) {
    send(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn press((x, y): Point) {
    move_to((x, y));
    send(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
}

fn release((x, y): Point) {
    send(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
    wait(20);
}

fn click(at: Point) {
    press(at);
    release(at);
}

fn key(key: impl Into<slint::SharedString>) {
    let text = key.into();
    send(WindowEvent::KeyPressed { text: text.clone() });
    send(WindowEvent::KeyReleased { text });
    wait(10);
}

fn type_text(text: &str) {
    for letter in text.chars() {
        key(letter);
    }
}

fn select_all() {
    window().window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    key("a");
    window().window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
}

fn centers(label: &str, role: Option<AccessibleRole>) -> Vec<Point> {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .filter(|found| role.is_none() || found.accessible_role() == role)
        .map(|found| (found.absolute_position(), found.size()))
        .filter(|(_, size)| size.width > 0.0 && size.height > 0.0)
        .map(|(at, size)| (at.x + size.width / 2.0, at.y + size.height / 2.0))
        .collect()
}

fn center(label: &str) -> Point {
    let found = centers(label, None);
    *found
        .first()
        .unwrap_or_else(|| panic!("no control labelled {label:?}"))
}

/// The control with this label, not the text beside it.
fn field(label: &str) -> Point {
    let found = ElementHandle::find_by_accessible_label(&*window(), label).find(|found| {
        let role = found.accessible_role();
        !matches!(
            role,
            None | Some(AccessibleRole::None | AccessibleRole::Text)
        )
    });
    let found = found.unwrap_or_else(|| panic!("no field labelled {label:?}"));
    let (at, size) = (found.absolute_position(), found.size());
    (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn button(label: &str) -> Point {
    let found = centers(label, Some(AccessibleRole::Button));
    *found
        .first()
        .unwrap_or_else(|| panic!("no button labelled {label:?}"))
}

/// A point of the document in the window.
fn point(x: f64, y: f64) -> Point {
    let (x, y) = with(|app| app.viewport.canvas_to_screen(x, y));
    let window = window();
    (
        window.get_canvas_x() + x as f32,
        window.get_canvas_y() + y as f32,
    )
}

fn run(id: &str) {
    assert!(shell().borrow_mut().dispatch(id), "{id} did not run");
    shell().borrow_mut().finish_saves();
    wait(20);
}

// -- the documents --------------------------------------------------------------------------------

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("pairdraw-edfix-{}", std::process::id()))
}

fn open_with(name: &str, storage: LocalStorage) {
    std::fs::create_dir_all(temp_dir()).expect("dir");
    let path = temp_dir().join(format!("{name}.pen"));
    std::fs::write(&path, r#"{"version":"2.8","children":[]}"#).expect("write");
    open_session(Some(&path.to_string_lossy()), storage);
    actual_size();
}

fn open_session(path: Option<&str>, storage: LocalStorage) {
    open_headless_session(
        path,
        1600.0,
        1600.0,
        ui_theme::theme::AppTheme::Dark,
        storage,
    )
    .expect("open");
    window().set_show_actions(true);
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
}

/// A saved, empty document in front.
fn open(name: &str) {
    open_with(name, LocalStorage::memory());
}

/// The canvas at 100%, the document's corner beside the left panel and under the islands.
fn actual_size() {
    with(|app| {
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (300.0, 90.0, 1.0);
        app.sync_view();
        app.dirty = true;
    });
    wait(50);
}

/// A second document beside the one in front, with a layer selected in it. The first one is in
/// front again after it.
fn beside() -> (Document, Document, JsString) {
    let first = front();
    run("new");
    let second = front();
    assert!(!Rc::ptr_eq(&first, &second));
    actual_size();
    let other = rectangle(300.0, 300.0, &solid(0.0, 0.0, 1.0));
    select(&[&other]);
    run("previous-tab");
    assert!(Rc::ptr_eq(&first, &front()));
    (first, second, other)
}

fn patch(json: &str) -> NodePatch {
    decode_node_patch(json).expect("patch")
}

fn add(kind: &str, parent: &JsString, json: &str) -> JsString {
    let patch = patch(json);
    with(|app| {
        app.dirty = true;
        app.document
            .graph_mut()
            .create_node(kind, parent, &patch)
            .expect("layer")
    })
}

fn add_to_page(kind: &str, json: &str) -> JsString {
    let page = with(|app| app.page_id.clone());
    add(kind, &page, json)
}

fn solid(r: f64, g: f64, b: f64) -> String {
    format!(
        r#"[{{"type":"SOLID","color":{{"r":{r},"g":{g},"b":{b},"a":1}},"opacity":1,"visible":true}}]"#
    )
}

fn rectangle(x: f64, y: f64, fills: &str) -> JsString {
    add_to_page(
        "RECTANGLE",
        &format!(r#"{{"x":{x},"y":{y},"width":100,"height":80,"fills":{fills}}}"#),
    )
}

fn text_layer(x: f64, y: f64, text: &str) -> JsString {
    add_to_page(
        "TEXT",
        &format!(
            r#"{{"x":{x},"y":{y},"width":160,"height":24,"text":"{text}","fontSize":16,"fills":{}}}"#,
            solid(0.0, 0.0, 0.0)
        ),
    )
}

fn select(ids: &[&JsString]) {
    let ids: Vec<JsString> = ids.iter().map(|id| (*id).clone()).collect();
    with(|app| app.editor.set_selected_ids(ids));
    shell().borrow_mut().refresh_panels(true);
    wait(20);
}

fn node_in(app: &Document, id: &JsString) -> SceneNode {
    let app = app.borrow();
    app.document.graph().node(id).cloned().expect("layer")
}

fn node(id: &JsString) -> SceneNode {
    node_in(&front(), id)
}

fn x_in(app: &Document, id: &JsString) -> f64 {
    node_in(app, id).x.value().copied().expect("x")
}

fn text_of(id: &JsString) -> String {
    node(id).text.value().cloned().unwrap_or_default().spelled()
}

fn size_of(id: &JsString) -> (f64, f64) {
    let node = node(id);
    (
        node.width.value().copied().unwrap_or_default(),
        node.height.value().copied().unwrap_or_default(),
    )
}

fn steps_in(app: &Document) -> usize {
    let app = app.borrow();
    (0..)
        .take_while(|depth| app.editor.undo.peek_undo(f64::from(*depth)).is_some())
        .count()
}

fn children_of(app: &Document) -> usize {
    let app = app.borrow();
    app.document.graph().get_children(&app.page_id).len()
}

fn unsaved() -> bool {
    with(|app| app.has_unsaved_changes())
}

fn js(text: &str) -> JsString {
    JsString::from(text)
}

/// Starts typing in a layer, as a double click does.
fn start_typing(id: &JsString) {
    with(|app| {
        let App {
            document,
            editor,
            input,
            ..
        } = app;
        input.start_text_editing(editor, document.graph(), id);
        assert!(app.input.text.is_some(), "typing");
    });
    shell().borrow_mut().refresh_canvas_ui();
}

/// The text field reports what it holds, the caret at its end.
fn typed(text: &str) {
    shell()
        .borrow_mut()
        .text_edited(text, text.len(), text.len());
}

/// Types a whole new text into a layer and clicks away.
fn retype(id: &JsString, text: &str) {
    start_typing(id);
    typed(text);
    with(|app| app.commit_text().expect("commit"));
    wait(20);
}

fn components(name: &str) -> Ids {
    open(name);
    with(|app| Scene::components(app).map(|scene| scene.ids)).expect("scene")
}

/// The layer of an instance that came from the component's layer of this name.
fn inside(instance: &JsString, name: &str) -> JsString {
    with(|app| {
        let graph = app.document.graph();
        graph
            .get_children(instance)
            .into_iter()
            .find(|id| {
                graph
                    .node(id)
                    .and_then(|node| node.name.value().map(|name| name.spelled()))
                    .as_deref()
                    == Some(name)
            })
            .unwrap_or_else(|| panic!("no {name} in the instance"))
    })
}

/// What an edit of the component does to its instances.
fn sync(component: &JsString) {
    with(|app| app.document.graph_mut().sync_instances(component)).expect("sync");
}

// -- the whole effect of a text edit --------------------------------------------------------------

/// Review 5: text typed inside an instance is an override of it, and undo takes the override back.
fn text_typed_in_an_instance_stays() {
    let ids = components("override");
    let (button, copy) = (&ids["Button"], &ids["Button copy"]);
    let spare = inside(copy, "Spare");
    retype(&spare, "mine");
    sync(button);
    assert_eq!(text_of(&spare), "mine", "kept by a sync of the component");
    run("edit.undo");
    assert_eq!(text_of(&spare), "new");
    retype(&ids["Spare"], "later");
    sync(button);
    assert_eq!(text_of(&spare), "later", "it follows the component again");
    run("edit.undo");
    run("edit.redo");
    sync(button);
    assert_eq!(text_of(&spare), "later");
}

fn property(id: &JsString, name: &str) -> String {
    with(|app| {
        app.editor
            .instance_component_property_value(app.document.graph(), id, &js(name))
            .expect("property")
            .unwrap_or_default()
            .spelled()
    })
}

/// Review 5: text a component property drives writes that property.
fn text_of_a_property_writes_the_property() {
    let ids = components("property");
    let copy = &ids["Button copy"];
    let label = inside(copy, "Label");
    retype(&label, "Send");
    assert_eq!(property(copy, "1:1"), "Send");
    sync(&ids["Button"]);
    assert_eq!(text_of(&label), "Send");
    run("edit.undo");
    assert_eq!(
        (property(copy, "1:1"), text_of(&label)),
        ("Button".to_owned(), "Button".to_owned())
    );
    run("edit.redo");
    assert_eq!(
        (property(copy, "1:1"), text_of(&label)),
        ("Send".to_owned(), "Send".to_owned())
    );
    run("edit.undo");

    // In the component itself it is the property's default.
    let default = || {
        node(&ids["Button"])
            .component_property_definitions
            .value()
            .and_then(|all| all.iter().find(|one| one.id == js("1:1")).cloned())
            .expect("definition")
            .default_value
            .spelled()
    };
    retype(&ids["Label"], "Go");
    assert_eq!(default(), "Go");
    sync(&ids["Button"]);
    assert_eq!(text_of(&ids["Label"]), "Go");
    run("edit.undo");
    assert_eq!(
        (default(), text_of(&ids["Label"])),
        ("Button".to_owned(), "Button".to_owned())
    );
}

/// A text variable in the document, which this layer follows.
fn greeting(id: &JsString) {
    with(|app| {
        let graph = app.document.graph_mut();
        graph
            .add_collection(Collection {
                id: js("copy"),
                name: js("Copy"),
                modes: vec![Mode {
                    mode_id: js("one"),
                    name: js("Mode 1"),
                    condition: Field::Absent,
                    sort_position: Field::Absent,
                }],
                default_mode_id: js("one"),
                variable_ids: Vec::new(),
                deleted: Field::Absent,
                rest: Vec::new(),
            })
            .expect("collection");
        graph
            .add_variable(Variable {
                id: js("greeting"),
                name: js("greeting"),
                type_: VarType::String,
                collection_id: js("copy"),
                values_by_mode: Record(vec![(js("one"), VarValue::Str(js("Hi there")))]),
                description: js(""),
                hidden_from_publishing: false,
                deleted: Field::Absent,
                rest: Vec::new(),
            })
            .expect("variable");
        graph
            .update_node(id, patch(r#"{"boundVariables":{"text":"greeting"}}"#))
            .expect("bind");
    });
}

/// Review 5: typing over a text that follows a variable lets go of the variable.
fn text_of_a_variable_lets_go_of_it() {
    open("variable");
    let title = text_layer(100.0, 100.0, "Hi there");
    greeting(&title);
    let bound = || {
        node(&title)
            .bound_variables
            .value()
            .is_some_and(|all| all.0.iter().any(|(field, _)| *field == js("text")))
    };
    assert!(bound());
    retype(&title, "Bye");
    assert_eq!((text_of(&title).as_str(), bound()), ("Bye", false));
    run("edit.undo");
    assert_eq!((text_of(&title).as_str(), bound()), ("Hi there", true));
    run("edit.redo");
    assert_eq!((text_of(&title).as_str(), bound()), ("Bye", false));
}

/// Review 6: undo and redo of typing bring the style runs with them.
fn undo_of_typing_restores_the_bold_word() {
    open("runs");
    let title = add_to_page(
        "TEXT",
        &format!(
            r#"{{"x":100,"y":100,"width":200,"height":24,"text":"one two","fontSize":16,"fills":{},
            "styleRuns":[{{"start":4,"length":3,"style":{{"fontWeight":700}}}}]}}"#,
            solid(0.0, 0.0, 0.0)
        ),
    );
    let runs = || {
        let runs = node(&title).style_runs.value().cloned().unwrap_or_default();
        let runs: Vec<(f64, f64)> = runs.iter().map(|run| (run.start, run.length)).collect();
        (text_of(&title), runs)
    };
    let (before, after) = (
        ("one two".to_owned(), vec![(4.0, 3.0)]),
        ("XXone two".to_owned(), vec![(6.0, 3.0)]),
    );
    start_typing(&title);
    shell().borrow_mut().text_edited("XXone two", 2, 2);
    with(|app| app.commit_text().expect("commit"));
    assert_eq!(runs(), after);
    run("edit.undo");
    assert_eq!(runs(), before);
    run("edit.redo");
    assert_eq!(runs(), after);
}

/// A button as wide as its label.
fn hug_button() -> (JsString, JsString) {
    let frame = add_to_page(
        "FRAME",
        r#"{"x":100,"y":100,"width":80,"height":40,"layoutMode":"HORIZONTAL","primaryAxisSizing":"HUG","counterAxisSizing":"HUG","paddingLeft":10,"paddingRight":10,"paddingTop":10,"paddingBottom":10,"itemSpacing":8}"#,
    );
    let label = add(
        "TEXT",
        &frame,
        &format!(
            r#"{{"name":"Text of it","x":0,"y":0,"width":40,"height":20,"text":"Go","fontSize":16,"textAutoResize":"WIDTH_AND_HEIGHT","fills":{}}}"#,
            solid(0.0, 0.0, 0.0)
        ),
    );
    (frame, label)
}

/// Review 6: undo and redo of typing size the frame around the text too.
fn undo_of_typing_shrinks_the_button() {
    open("hug");
    let (frame, label) = hug_button();
    retype(&label, "Send");
    let sizes = || (size_of(&frame), size_of(&label));
    let short = sizes();
    retype(&label, "Send this to everybody");
    let long = sizes();
    assert!(long.0.0 > short.0.0 + 40.0, "{short:?} {long:?}");
    run("edit.undo");
    assert_eq!(sizes(), short);
    run("edit.redo");
    assert_eq!(sizes(), long);
}

/// Suspicion 1: commands and their undo measure text with the canvas's own fonts. In a new
/// document, before any other: reading a `.pen` leaves a measurer installed for the thread.
fn commands_measure_text_with_the_canvas_fonts() {
    open_session(None, LocalStorage::memory());
    run("new");
    actual_size();
    let row = add_to_page(
        "FRAME",
        r#"{"x":100,"y":100,"width":240,"height":200,"layoutMode":"HORIZONTAL","primaryAxisSizing":"FIXED","counterAxisSizing":"FIXED"}"#,
    );
    let mark = add(
        "RECTANGLE",
        &row,
        r#"{"x":0,"y":0,"width":180,"height":12}"#,
    );
    let words = add(
        "TEXT",
        &row,
        r#"{"x":180,"y":0,"width":60,"height":90,"text":"one two three four five","fontSize":16,"textAutoResize":"HEIGHT","layoutGrow":1}"#,
    );
    let as_drawn = || {
        with(|app| {
            let host = app.render.font_host().expect("fonts");
            let node = app.document.graph().node(&words).expect("text");
            let width = node.width.value().copied().unwrap_or_default();
            let size = host.measure_text(node, Some(width)).expect("measured");
            (width, size.height)
        })
    };
    select(&[&mark]);
    run("selection.delete");
    let wide = size_of(&words);
    assert_eq!(wide.0, 240.0);
    assert_eq!(wide, as_drawn(), "deleted");
    run("edit.undo");
    assert_eq!(size_of(&words).0, 60.0);
    assert_eq!(size_of(&words), as_drawn(), "back");
    run("edit.redo");
    assert_eq!(size_of(&words), wide, "deleted again");
}

/// Review 7: a composition left open in one text does not hold or fill the next one.
fn a_composition_ends_with_its_text() {
    open("compose");
    let (one, two) = (
        text_layer(100.0, 100.0, "first"),
        text_layer(100.0, 300.0, "second"),
    );
    start_typing(&one);
    typed("first");
    assert!(handle_winit_ime(
        &shell(),
        &Ime::Preedit("´".into(), Some((2, 2)))
    ));
    assert_eq!(text_of(&one), "first´");
    // A double click on the other text.
    click(point(120.0, 310.0));
    click(point(120.0, 310.0));
    let typing = with(|app| app.input.text.as_ref().map(|text| text.node_id.clone()));
    assert_eq!(typing.as_ref(), Some(&two), "typing in the second text");
    assert!(!with(|app| app.composing()));
    typed("second one");
    assert_eq!(text_of(&two), "second one");
    assert!(handle_winit_ime(
        &shell(),
        &Ime::Preedit("n".into(), Some((1, 1)))
    ));
    assert!(handle_winit_ime(&shell(), &Ime::Commit("né".into())));
    assert_eq!(text_of(&two), "second onené");
}

// -- what counts as a change ----------------------------------------------------------------------

/// Review 2.
fn a_comment_is_a_change() {
    open("comment");
    assert!(!unsaved());
    click(center("Comment"));
    click(point(200.0, 160.0));
    let u4 = window();
    let u4 = u4.global::<U4>();
    u4.invoke_comment_submit_draft("One".into());
    assert!(unsaved(), "a new comment");
    run("save");
    assert!(!unsaved());
    u4.invoke_comment_submit_reply(u4.get_comment_card_id(), "Two".into());
    assert!(unsaved(), "a reply");
}

/// Review 4: the hex field and the picker.
fn the_page_colour_is_a_change() {
    open("page-colour");
    let panels = window();
    let panels = panels.global::<Panels>();
    let blue = || with(|app| app.page_color().b);
    panels.invoke_field("page-hex:0".into(), "3366FF".into());
    assert_eq!(blue(), 1.0);
    assert!(unsaved(), "typed");
    run("save");
    assert!(!unsaved());
    panels.invoke_open_color("page".into(), 100.0);
    assert!(panels.get_picker_open());
    click(center("Saturation, Brightness"));
    assert_ne!(blue(), 1.0);
    assert!(unsaved(), "picked");
    panels.invoke_picker_close();
}

// -- image services -------------------------------------------------------------------------------

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(width, height);
    pixels
        .make_mut_slice()
        .fill(slint::Rgba8Pixel::new(30, 120, 220, 255));
    pairdraw_desktop::render::encode_rgba_png(pixels.as_bytes(), width, height).expect("png")
}

struct Bytes(Vec<u8>);

impl ResponseBody for Bytes {
    fn read_bounded(&mut self, _max: usize) -> Result<Vec<u8>, BodyError> {
        Ok(std::mem::take(&mut self.0))
    }
}

/// The image services, failing with these statuses first.
#[derive(Clone)]
struct Services(Arc<Mutex<Vec<u16>>>);

impl HttpClientSource for Services {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(self.clone())
    }
}

impl HttpClient for Services {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        let failure = self.0.lock().expect("failures").pop();
        let body = if failure.is_some() {
            r#"{"error":{"message":"not now"}}"#.to_owned()
        } else if request.url.ends_with(".svg") {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="20" height="20"><path d="M0 0H20V20H0Z" fill="#ff0000"/></svg>"##.to_owned()
        } else if request.url.contains("recraft.ai") {
            r#"{"data":[{"url":"https://img.recraft.ai/drawn.svg"}],"image":{"url":"https://img.recraft.ai/drawn.svg"}}"#.to_owned()
        } else {
            let image = base64::engine::general_purpose::STANDARD.encode(png(40, 20));
            format!(r#"{{"data":[{{"b64_json":"{image}"}}]}}"#)
        };
        Ok(RawResponse {
            status: failure.unwrap_or(200),
            status_text: String::new(),
            url: request.url.clone(),
            headers: Vec::new(),
            body: Box::new(Bytes(body.into_bytes())),
        })
    }
}

fn services() -> Arc<Mutex<Vec<u16>>> {
    let failures = Arc::new(Mutex::new(Vec::new()));
    let shell = shell();
    let mut shell = shell.borrow_mut();
    let store = shell.workspace.borrow().credential_store.clone();
    pairdraw_desktop::media::set_image_ai_key(&store, "openai", "test-key").expect("key");
    pairdraw_desktop::media::set_vectorize_key(&store, VectorizeProviderId::Recraft, "test-key")
        .expect("key");
    shell.set_media_sync(true);
    shell.set_media_http(Arc::new(Services(failures.clone())));
    failures
}

/// Review 3: a generated image is one undo step and a change.
fn a_generated_image_is_one_step() {
    open("image");
    services();
    let app = front();
    shell()
        .borrow_mut()
        .run_generate_image_layer("a red cup", ImageAIOrientation::Square, false);
    wait(20);
    assert_eq!(children_of(&app), 1);
    let placed = with(|app| app.editor.state.selected_ids.clone());
    let [placed] = placed.as_slice() else {
        panic!("the image is not selected: {placed:?}");
    };
    let image = node(placed);
    assert_eq!(size_of(placed), (40.0, 20.0));
    assert_eq!(image.name.value().expect("name").spelled(), "a red cup");
    assert!(unsaved());
    assert_eq!(steps_in(&app), 1);
    run("edit.undo");
    assert_eq!(children_of(&app), 0);
    run("edit.redo");
    assert_eq!(children_of(&app), 1);
}

/// Review 9: what a service sends goes to the document that asked for it.
fn a_result_goes_to_the_document_that_asked() {
    open("results");
    let failures = services();
    let (first, second, _) = beside();
    failures.lock().expect("failures").push(500);
    shell().borrow_mut().run_generate_svg("a star");
    wait(400);
    run("next-tab");
    let of_second = children_of(&second);
    click(button("Retry"));
    assert_eq!(children_of(&second), of_second, "nothing in the other one");
    assert_eq!(children_of(&first), 1);

    // The other one comes to the front while the service is still at work.
    run("previous-tab");
    let bytes = png(30, 30);
    let image = with(|app| {
        let hash = sg_images::compute_image_hash(&bytes);
        app.document
            .graph_mut()
            .set_image(JsString::from(hash.as_str()), bytes.clone());
        hash
    });
    let photo = rectangle(
        300.0,
        300.0,
        &format!(
            r#"[{{"type":"IMAGE","imageHash":"{image}","imageScaleMode":"FILL","color":{{"r":0,"g":0,"b":0,"a":0}},"opacity":1,"visible":true}}]"#
        ),
    );
    let of_first = children_of(&first);
    shell().borrow_mut().set_media_sync(false);
    shell().borrow_mut().run_vectorize_node(&photo);
    run("next-tab");
    for _ in 0..500 {
        window().global::<U8>().invoke_drain_events();
        if !shell().borrow().u8.borrow().running {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!shell().borrow().u8.borrow().running, "answered");
    assert_eq!(children_of(&second), of_second);
    assert_eq!(children_of(&first), of_first + 1);
}

// -- leaving a document ---------------------------------------------------------------------------

/// Review 8: the colour picker closes with its document, and what it picked is one step there.
fn the_picker_closes_with_its_document() {
    open("picker");
    let (a, b, c) = (
        rectangle(100.0, 100.0, &solid(1.0, 0.0, 0.0)),
        rectangle(100.0, 300.0, &solid(1.0, 0.0, 0.0)),
        rectangle(100.0, 500.0, &solid(0.0, 1.0, 0.0)),
    );
    let (first, second, other) = beside();
    let fills = |app: &Document, id: &JsString| node_in(app, id).fills.value().cloned();
    let blue = fills(&second, &other);
    select(&[&a, &b, &c]);
    let red = fills(&first, &a);
    let steps = steps_in(&first);
    // The colours of the selected layers stand behind the "..." menu of the properties.
    click(button("More actions"));
    wait(50);
    click(centers("Selection colors", Some(AccessibleRole::ListItem))[0]);
    wait(50);
    let panels = window();
    let panels = panels.global::<Panels>();
    let colors = panels.get_selection_colors();
    let row = colors.iter().position(|row| row.hex == "FF0000");
    let row = row.expect("red");
    click(centers("Selection colors", Some(AccessibleRole::Button))[row]);
    assert!(panels.get_picker_open());
    let (x, y) = center("Saturation, Brightness");
    click((x, y));
    let picked = fills(&first, &a);
    assert_ne!(picked, red);
    run("next-tab");
    assert!(!panels.get_picker_open(), "closed");
    assert_eq!(fills(&second, &other), blue);
    assert_eq!(steps_in(&first), steps + 1, "one step where it was picked");
    assert!(first.borrow().has_unsaved_changes());
    run("previous-tab");
    assert_eq!(fills(&first, &a), picked);
    run("edit.undo");
    assert_eq!(fills(&first, &a), red);
}

/// Review 10: a nudge is a step of the document it was made in.
fn a_nudge_stays_in_its_document() {
    open("nudge");
    let layer = rectangle(100.0, 100.0, &solid(1.0, 0.0, 0.0));
    let (first, second, _) = beside();
    let of_second = steps_in(&second);
    select(&[&layer]);
    click(point(150.0, 140.0));
    key(Key::RightArrow);
    assert_eq!(x_in(&first, &layer), 101.0);
    run("next-tab");
    wait(400);
    assert_eq!((steps_in(&first), steps_in(&second)), (1, of_second));
    assert!(first.borrow().has_unsaved_changes());
}

/// Review 10: typing in an instance's text property ends where it began.
fn a_typed_property_stays_in_its_document() {
    let ids = components("caption");
    let copy = ids["Button copy"].clone();
    let (first, second, _) = beside();
    let first_tab = tab_of(&first);
    let second_tab = tab_of(&second);
    let steps = steps_in(&first);
    select(&[&copy]);
    shell().borrow().refresh_u4();
    wait(20);
    click(field("Caption"));
    select_all();
    type_text("Save");
    shell().borrow_mut().select_tab(&second_tab);
    wait(400);
    assert!(!first.borrow().editor.undo.is_batching(), "the step ended");
    assert_eq!(steps_in(&first), steps + 1);
    assert!(first.borrow().has_unsaved_changes());
    shell().borrow_mut().select_tab(&first_tab);
    wait(20);
    assert_eq!(property(&copy, "1:1"), "Save");
    run("edit.undo");
    assert_eq!(property(&copy, "1:1"), "Button");
}

fn tab_of(app: &Document) -> String {
    let shell = shell();
    let shell = shell.borrow();
    let workspace = shell.workspace.borrow();
    workspace
        .registry
        .tabs()
        .iter()
        .map(|tab| tab.id.clone())
        .find(|id| {
            workspace
                .app_of(id)
                .is_some_and(|found| Rc::ptr_eq(&found, app))
        })
        .expect("tab")
}

/// Review 11: a drag held while the document leaves is put back.
fn a_held_drag_is_put_back() {
    open("drag");
    let layer = rectangle(100.0, 100.0, &solid(1.0, 0.0, 0.0));
    let (first, second, other) = beside();
    press(point(150.0, 140.0));
    move_to(point(180.0, 160.0));
    move_to(point(220.0, 190.0));
    assert!(x_in(&first, &layer) > 120.0, "it follows the pointer");
    run("next-tab");
    release((700.0, 700.0));
    assert_eq!(x_in(&first, &layer), 100.0);
    assert!(!first.borrow().input.dragging());
    assert_eq!(steps_in(&first), 0);
    assert_eq!(x_in(&second, &other), 300.0);
}

/// Typed text is kept as a step of the document that is left.
fn typed_text_is_kept_when_its_document_leaves() {
    open("typing");
    let title = text_layer(100.0, 100.0, "Title");
    let (first, _, _) = beside();
    start_typing(&title);
    typed("Titles");
    run("next-tab");
    assert!(first.borrow().input.text.is_none());
    assert_eq!(steps_in(&first), 1);
    assert!(first.borrow().has_unsaved_changes());
}

/// Suspicion 4: a sum typed in a number field belongs to the document it was typed in.
fn a_sum_in_a_number_field_stays_in_its_document() {
    open("sum");
    let layer = rectangle(100.0, 100.0, &solid(1.0, 0.0, 0.0));
    let (first, second, other) = beside();
    let of_second = steps_in(&second);
    select(&[&layer]);
    click(center("X Axis"));
    select_all();
    type_text("10+5");
    run("next-tab");
    wait(400);
    assert_eq!(x_in(&second, &other), 300.0);
    assert_eq!(x_in(&first, &layer), 15.0);
    assert_eq!((steps_in(&first), steps_in(&second)), (1, of_second));
}

// -- an agent in the document ---------------------------------------------------------------------

fn agent(command: &str, args: serde_json::Value) {
    let shell = shell();
    let mut shell = shell.borrow_mut();
    let reply = DesktopMcpBridge::default().handle_request(
        &mut shell,
        ToolCallRequest {
            command: command.to_owned(),
            args,
            cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        },
    );
    assert!(reply.ok, "{command}: {:?}", reply.error);
}

/// Suspicion 2: a page an agent opens shows the view that page was left at.
fn a_page_an_agent_opens_keeps_its_own_view() {
    open("pages");
    let one = with(|app| app.page_id.clone());
    let two = with(|app| {
        let App {
            document, editor, ..
        } = app;
        editor
            .add_page(document.graph_mut(), None)
            .expect("second page")
    });
    assert!(with(|app| app.switch_page(&two)).expect("switch"));
    let look = |x: f64, y: f64, zoom: f64| {
        with(|app| {
            (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (x, y, zoom);
            app.sync_view();
        });
    };
    let seen = || {
        with(|app| {
            let view = &app.viewport;
            (app.page_id.clone(), view.pan_x, view.pan_y, view.zoom)
        })
    };
    look(-40.0, -20.0, 0.5);
    assert!(with(|app| app.switch_page(&one)).expect("switch"));
    look(500.0, 300.0, 2.0);
    let document = tab_of(&front());
    agent(
        "tool",
        json!({
            "document_id": document,
            "name": "switch_page",
            "args": { "page": two.spelled() },
            "agent": { "session": "s1", "kind": "mcp" }
        }),
    );
    assert_eq!(seen(), (two, -40.0, -20.0, 0.5));
    assert!(with(|app| app.switch_page(&one)).expect("switch"));
    assert_eq!(seen(), (one, 500.0, 300.0, 2.0));
}

/// Review 8, 10 and 11 for an agent that brings another document to the front.
fn an_agent_that_changes_the_document_leaves_the_first_one_whole() {
    open("agent");
    let layer = rectangle(100.0, 100.0, &solid(1.0, 0.0, 0.0));
    let (first, second, _) = beside();
    let tab = tab_of(&second);
    press(point(150.0, 140.0));
    move_to(point(180.0, 160.0));
    move_to(point(220.0, 190.0));
    agent("activate_document", json!({ "document_id": tab }));
    release((700.0, 700.0));
    assert!(Rc::ptr_eq(&second, &front()));
    assert_eq!(x_in(&first, &layer), 100.0);

    run("previous-tab");
    select(&[&layer]);
    click(button("Fill"));
    let picker = || window().global::<Panels>().get_picker_open();
    assert!(picker());
    agent(
        "new_document",
        json!({ "agent": { "session": "s1", "kind": "mcp" } }),
    );
    assert!(!picker(), "closed");
}

// -- dialogs --------------------------------------------------------------------------------------

/// Second review 3: a question about one document is not answered into the next one.
fn a_dialog_of_a_document_closes_with_it() {
    open("dialogs");
    text_layer(100.0, 100.0, "Title");
    let tokens = temp_dir().join("tokens.json");
    std::fs::write(
        &tokens,
        r##"{"brand":{"$type":"color","$value":"#3366ff"}}"##,
    )
    .expect("write");
    beside();
    let main = window();

    main.global::<U9>().invoke_open_publish();
    assert!(main.global::<U9>().get_publish_open());
    run("next-tab");
    assert!(!main.global::<U9>().get_publish_open(), "publish");
    run("previous-tab");

    main.global::<Fonts>().invoke_open_replace();
    assert!(main.global::<Fonts>().get_replacing());
    run("next-tab");
    assert!(!main.global::<Fonts>().get_replacing(), "replace fonts");
    run("previous-tab");

    let mut picker = QueuedFilePicker::default();
    picker
        .token_files_queue
        .push_back(vec![tokens.to_string_lossy().into_owned()]);
    shell().borrow_mut().file_picker = Box::new(picker);
    main.global::<U4>().invoke_variables_open_dialog();
    main.global::<Vars>()
        .invoke_action("import".into(), "".into());
    assert!(main.global::<Vars>().get_import_open());
    run("next-tab");
    assert!(!main.global::<Vars>().get_import_open(), "tokens");
}

/// Second review 3: as in the web app, a prompt is answered for the document it was opened in.
fn a_prompt_keeps_its_document() {
    open("prompt");
    services();
    let (first, second, _) = beside();
    let of_second = children_of(&second);
    for (mode, made) in [("generate-image", 1), ("generate-svg", 2)] {
        shell().borrow_mut().open_image_ai_prompt(mode, None);
        shell().borrow().u8.borrow_mut().prompt_text = "a cup".to_owned();
        run("next-tab");
        shell().borrow_mut().submit_image_ai_prompt();
        wait(20);
        assert_eq!(children_of(&second), of_second, "{mode}");
        assert_eq!(children_of(&first), made, "{mode}");
        run("previous-tab");
    }
}

/// Second review 3: the question a paste asks belongs to the document it was pasted in.
fn a_paste_question_keeps_its_document() {
    open("paste-question");
    let title = text_layer(100.0, 100.0, "Hi there");
    greeting(&title);
    let (first, second, _) = beside();
    let (of_first, of_second) = (children_of(&first), children_of(&second));
    select(&[&title]);
    run("copy");
    run("next-tab");
    run("paste");
    assert!(window().get_import_open(), "the paste asks");
    run("previous-tab");
    shell().borrow_mut().answer_import_dialog(2);
    wait(20);
    assert_eq!(children_of(&first), of_first);
    assert_eq!(children_of(&second), of_second + 1);
}

// -- settings -------------------------------------------------------------------------------------

/// Second review 5: a reset reaches the open documents as the switch does.
fn a_reset_setting_reaches_open_documents() {
    open("reset");
    shell().borrow_mut().open_settings();
    let recovers = || format!("{:?}", front().borrow().services.recovery).contains("enabled: true");
    let saves = || front().borrow().services.autosave.autosave_enabled();
    for (id, on) in [
        ("recovery.enabled", &recovers as &dyn Fn() -> bool),
        ("files.autosave", &saves),
    ] {
        let default = on();
        shell().borrow_mut().settings_press(id);
        assert_ne!(on(), default, "{id} switched");
        shell().borrow_mut().settings_reset(id);
        assert_eq!(on(), default, "{id} reset");
    }
}

/// Where the knob of the first switch in Settings is, right after it was pressed and at rest.
fn knob_after_a_press() -> (f32, f32) {
    let switch = || {
        ElementHandle::find_by_accessible_label(&*window(), "Download missing fonts")
            .find(|found| found.accessible_role() == Some(AccessibleRole::Switch))
            .expect("switch")
    };
    let knob = || {
        switch()
            .query_descendants()
            .match_predicate(|part| part.size().width == 18.0)
            .find_first()
            .expect("knob")
            .absolute_position()
            .x
    };
    switch().invoke_accessible_default_action();
    mock_elapsed_time(Duration::from_millis(1));
    let at_once = knob();
    wait(400);
    (at_once, knob())
}

/// Second review 8: with animations off nothing slides.
fn animations_off_stops_every_animation() {
    open("motion");
    // Whatever the machine of this test asks for.
    shell().borrow().set_less_motion(false);
    shell().borrow_mut().open_settings();
    shell().borrow_mut().refresh_settings();
    shell().borrow_mut().show_settings_page(SettingsPage::Fonts);
    wait(200);
    let (at_once, rest) = knob_after_a_press();
    assert_ne!(at_once, rest, "it slides");
    let set = |value: &str| {
        let shell = shell();
        let shell = shell.borrow_mut();
        shell
            .workspace
            .borrow_mut()
            .set_preference(&["appearance", "animations"], json!(value));
        shell.refresh_settings();
    };
    set("off");
    wait(20);
    let (at_once, rest) = knob_after_a_press();
    assert_eq!(at_once, rest, "off");
    set("system");
}

// -- online fonts ---------------------------------------------------------------------------------

/// Counts what is asked of the web, and finds nothing.
struct Counted(Arc<AtomicUsize>);

impl WebFontFetch for Counted {
    fn fetch(&mut self, _url: &str, _init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(FetchResponse::new(404, Vec::new()))
    }
}

fn providers() -> Vec<ProviderId> {
    let host = core_font_host::process_host().expect("fonts");
    let host = host.borrow();
    host.enabled_online_font_providers()
}

/// How many requests looking for this family makes.
fn requests_for(family: &str) -> usize {
    let count = Arc::new(AtomicUsize::new(0));
    let host = core_font_host::process_host().expect("fonts");
    host.borrow_mut()
        .set_web_font_fetch(Some(Box::new(Counted(count.clone()))));
    // As an agent's call asks; for the person the window's thread leaves it to another.
    let _here = core_font_host::download_here();
    let _ = host.borrow_mut().load_font(family, "Regular", "");
    let _ = host.borrow().list_family_options();
    host.borrow_mut().set_web_font_fetch(None);
    count.load(Ordering::Relaxed)
}

fn the_font_switches_decide_what_is_asked() {
    use ProviderId::{Bunny, Fontsource, Google};
    core_font_host::reset_web_font_config_for_tests();
    open("fonts");
    assert_eq!(providers(), [Google, Fontsource]);
    shell().borrow_mut().open_settings();
    let on = |name: &str| {
        let id = format!("fonts.from.{name}");
        let rows = shell().borrow().settings_rows();
        rows.iter().find(|(row, ..)| *row == id).expect("row").2 == "true"
    };
    let press = |id: &str| shell().borrow_mut().settings_press(id);
    shell().borrow_mut().show_settings_page(SettingsPage::Fonts);
    wait(20);
    assert!(on("google") && on("fontsource"));
    assert!(
        !on("bunny") && !on("fontshare"),
        "off until they are turned on"
    );
    for gone in ["Refresh", "Clear cache"] {
        assert!(centers(gone, None).is_empty(), "{gone} has nothing to do");
    }
    assert!(requests_for("Lora") > 0, "on");

    press("fonts.from.google");
    assert_eq!(providers(), [Fontsource]);
    assert!(!on("google"));
    press("fonts.from.bunny");
    assert_eq!(providers(), [Fontsource, Bunny]);

    press("fonts.online");
    assert_eq!(providers(), []);
    assert_eq!(requests_for("Playfair Display"), 0, "off");
    // Every window and every agent has its own thread or shell and the same switches.
    assert_eq!(std::thread::spawn(providers).join().expect("thread"), []);
    // The first call of an agent sets its fonts up.
    core_font_host::FontHost::configure_web_fonts_from_env().expect("fonts");
    core_font_host::configure_process_fetch_offline();
    assert_eq!(providers(), [], "an agent's call keeps them off");
    press("fonts.online");
    assert_eq!(providers(), [Fontsource, Bunny]);

    // The next start reads what was chosen.
    core_font_host::reset_web_font_config_for_tests();
    let mut storage = LocalStorage::memory();
    storage.set("pairdraw:online-fonts-enabled", "false");
    open_with("fonts-off", storage);
    assert_eq!(providers(), []);
    core_font_host::reset_web_font_config_for_tests();
}

#[test]
fn edits_stay_whole_and_where_they_were_made() {
    // An agent's first call sets up fonts from the web; here nothing leaves the computer.
    pairdraw_mcp_host::configure_product_fonts().expect("fonts");
    core_font_host::reset_web_font_config_for_tests();
    let scenes: [(&str, fn()); 25] = [
        ("measure", commands_measure_text_with_the_canvas_fonts),
        ("instance text", text_typed_in_an_instance_stays),
        ("property text", text_of_a_property_writes_the_property),
        ("variable text", text_of_a_variable_lets_go_of_it),
        ("undo runs", undo_of_typing_restores_the_bold_word),
        ("undo layout", undo_of_typing_shrinks_the_button),
        ("composition", a_composition_ends_with_its_text),
        ("comment", a_comment_is_a_change),
        ("page colour", the_page_colour_is_a_change),
        ("image", a_generated_image_is_one_step),
        ("results", a_result_goes_to_the_document_that_asked),
        ("picker", the_picker_closes_with_its_document),
        ("nudge", a_nudge_stays_in_its_document),
        ("caption", a_typed_property_stays_in_its_document),
        ("drag", a_held_drag_is_put_back),
        ("typing", typed_text_is_kept_when_its_document_leaves),
        ("sum", a_sum_in_a_number_field_stays_in_its_document),
        ("agent page", a_page_an_agent_opens_keeps_its_own_view),
        (
            "agent document",
            an_agent_that_changes_the_document_leaves_the_first_one_whole,
        ),
        ("dialogs", a_dialog_of_a_document_closes_with_it),
        ("prompt", a_prompt_keeps_its_document),
        ("paste question", a_paste_question_keeps_its_document),
        ("reset", a_reset_setting_reaches_open_documents),
        ("motion", animations_off_stops_every_animation),
        // Last: it changes the fonts of the whole process.
        ("fonts", the_font_switches_decide_what_is_asked),
    ];
    let only = std::env::var("EDFIX_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, scene)| std::panic::catch_unwind(scene).is_err())
        .map(|(name, _)| *name)
        .collect();
    let _ = std::fs::remove_dir_all(temp_dir());
    assert!(failed.is_empty(), "failed: {failed:#?}");
}
