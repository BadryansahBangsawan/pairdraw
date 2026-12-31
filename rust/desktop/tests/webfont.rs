//! Online fonts for the person at the window: a font a document needs is downloaded without
//! holding the window, drawn when it is here, and asked for only where the switches allow it. And
//! what is typed in a field of the panels stays with its document when another one comes to the
//! front.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use core_web_font::{FetchError, FetchInit, FetchResponse, RecordedFontFetch, WebFontFetch};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, Fonts, MainWindow, Panels, headless_app, headless_shell, headless_window,
    open_headless_session, web_fonts,
};
use pairdraw_mcp_server::ToolCallRequest;
use scene_graph::types::{JsString, NodePatch, SceneNode, decode_node_patch};
use serde_json::json;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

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

fn run(id: &str) {
    assert!(shell().borrow_mut().dispatch(id), "{id} did not run");
    shell().borrow_mut().finish_saves();
    wait(20);
}

// -- the documents --------------------------------------------------------------------------------

/// The canvas at 100%, the document's corner in its corner.
fn actual_size() {
    with(|app| {
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (0.0, 0.0, 1.0);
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

fn unsaved() -> bool {
    with(|app| app.has_unsaved_changes())
}

fn js(text: &str) -> JsString {
    JsString::from(text)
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

// -- the web --------------------------------------------------------------------------------------

/// The recorded providers, with every request noted, a door that can be shut and a cable that can
/// be pulled.
#[derive(Default)]
struct Net {
    asked: Mutex<Vec<(String, ThreadId)>>,
    shut: Mutex<bool>,
    opened: Condvar,
    broken: AtomicBool,
    /// Every answer takes a while; how many were asked for at a time, and most of them.
    far: AtomicBool,
    now: AtomicUsize,
    most: AtomicUsize,
}

/// The thread the app runs on.
const TEST: &str = "online_fonts_and_typed_fields";

struct Line(Arc<Net>, RecordedFontFetch);

impl WebFontFetch for Line {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.0
            .asked
            .lock()
            .expect("asked")
            .push((url.to_owned(), std::thread::current().id()));
        let mut shut = self.0.shut.lock().expect("door");
        // The thread that draws must not stand here at all; the scenes look at that themselves.
        while *shut && std::thread::current().name() != Some(TEST) {
            shut = self.0.opened.wait(shut).expect("door");
        }
        drop(shut);
        if self.0.broken.load(Ordering::Relaxed) {
            return Err(FetchError("no network".to_owned()));
        }
        if self.0.far.load(Ordering::Relaxed) {
            let now = self.0.now.fetch_add(1, Ordering::Relaxed) + 1;
            self.0.most.fetch_max(now, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(200));
            self.0.now.fetch_sub(1, Ordering::Relaxed);
        }
        self.1.fetch(url, init)
    }
}

impl Net {
    fn shut(&self, shut: bool) {
        *self.shut.lock().expect("door") = shut;
        self.opened.notify_all();
    }

    fn urls(&self) -> Vec<String> {
        let asked = self.asked.lock().expect("asked");
        asked.iter().map(|(url, _)| url.clone()).collect()
    }

    /// The requests made on the thread that draws.
    fn here(&self) -> usize {
        let here = std::thread::current().id();
        let asked = self.asked.lock().expect("asked");
        asked.iter().filter(|(_, thread)| *thread == here).count()
    }
}

/// A new web, and an app that has loaded no font yet.
fn online() -> Arc<Net> {
    core_font_host::reset_web_font_config_for_tests();
    core_font_host::reset_process_fonts();
    web_fonts::reset_for_tests();
    let net = Arc::new(Net::default());
    let line = Arc::clone(&net);
    core_web_font::configure_process_fetch_made(move || {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/fonts/responses");
        let recording = RecordedFontFetch::new(root).expect("the recording");
        Box::new(Line(Arc::clone(&line), recording))
    });
    // Every host takes the fetch configured now.
    core_font_host::FontHost::choose_online_font_providers(&[]);
    net
}

fn loaded(family: &str) -> bool {
    let host = core_font_host::process_host().expect("fonts");
    let host = host.borrow();
    host.is_family_loaded(family)
}

/// Runs the app until `done`, as its event loop does.
fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(20), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
        web_fonts::deliver();
        mock_elapsed_time(Duration::from_millis(5));
    }
}

/// Lets every download that was started end.
fn quiet(net: &Net) {
    let last = std::cell::Cell::new(usize::MAX);
    until("quiet", || {
        let now = net.urls().len();
        std::thread::sleep(Duration::from_millis(150));
        last.replace(now) == now
    });
}

// -- the documents --------------------------------------------------------------------------------

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("pairdraw-webfont-{}", std::process::id()))
}

fn text_json(id: &str, y: f64, family: &str, weight: &str, text: &str) -> String {
    format!(
        r##"{{"type":"text","id":"{id}","name":"{id}","x":100,"y":{y},"content":"{text}","fontFamily":"{family}","fontWeight":"{weight}","fontSize":40,"fill":"#000000"}}"##
    )
}

fn open_with(name: &str, children: &[String], storage: LocalStorage) -> PathBuf {
    std::fs::create_dir_all(temp_dir()).expect("dir");
    let path = temp_dir().join(format!("{name}.pen"));
    let document = format!(r#"{{"version":"2.8","children":[{}]}}"#, children.join(","));
    std::fs::write(&path, document).expect("write");
    open_headless_session(
        Some(&path.to_string_lossy()),
        1280.0,
        1500.0,
        ui_theme::theme::AppTheme::Dark,
        storage,
    )
    .expect("open");
    window().set_show_actions(true);
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    actual_size();
    path
}

fn open(name: &str, children: &[String]) -> PathBuf {
    open_with(name, children, LocalStorage::memory())
}

/// The layer of this name on the page in front.
fn named(name: &str) -> JsString {
    with(|app| {
        let graph = app.document.graph();
        graph
            .get_children(&app.page_id)
            .into_iter()
            .find(|id| {
                graph
                    .node(id)
                    .and_then(|node| node.name.value().map(JsString::spelled))
                    .as_deref()
                    == Some(name)
            })
            .unwrap_or_else(|| panic!("no layer {name}"))
    })
}

fn family_of(id: &JsString) -> String {
    node(id)
        .font_family
        .value()
        .map(JsString::spelled)
        .unwrap_or_default()
}

fn picture() -> Vec<u8> {
    pairdraw_desktop::render_viewport_png().expect("canvas")
}

fn issues() -> usize {
    window().global::<Fonts>().get_issues().row_count()
}

fn missing() -> String {
    window().global::<Fonts>().get_missing_label().to_string()
}

fn pick(family: &str) {
    let window = window();
    click(field("Font family"));
    let ui = window.global::<Fonts>();
    assert!(ui.get_open());
    ui.invoke_pick(family.into());
    wait(20);
}

const WORDS: &str = "Hamburgefonstiv";

// -- fonts ----------------------------------------------------------------------------------------

/// A document opens at once in a substitute, and takes its own font when it is here.
fn a_font_arrives_after_the_document() {
    let net = online();
    net.shut(true);
    let opening = Instant::now();
    let row = format!(
        r#"{{"type":"frame","id":"Row","name":"Row","x":100,"y":500,"layout":"horizontal","padding":10,"children":[{}]}}"#,
        text_json("Label", 0.0, "Geist", "400", WORDS)
    );
    let path = open(
        "arrives",
        &[text_json("Title", 100.0, "Geist", "400", WORDS), row],
    );
    let opened = opening.elapsed();
    let written = std::fs::read(&path).expect("file");
    let title = named("Title");
    select(&[&title]);
    until("the first request", || !net.urls().is_empty());
    assert!(
        opened < Duration::from_secs(10),
        "opening waited: {opened:?}"
    );
    let row = named("Row");
    let (substitute, width, around) = (picture(), size_of(&title).0, size_of(&row).0);
    assert!(!loaded("Geist"));
    assert_eq!(
        (issues(), missing().as_str()),
        (0, ""),
        "on its way is not missing"
    );
    // The document is edited and saved while the download hangs.
    let mark = rectangle(100.0, 300.0, &solid(1.0, 0.0, 0.0));
    select(&[&mark]);
    key(Key::Delete);
    run("edit.undo");
    run("save");
    assert!(!unsaved());
    let (steps, saved) = (steps_in(&front()), std::fs::read(&path).expect("file"));
    assert!(!written.is_empty());

    net.shut(false);
    until("Geist", || loaded("Geist"));
    wait(20);
    assert_eq!(net.here(), 0, "no request on the thread that draws");
    assert_ne!(picture(), substitute, "drawn in its own font");
    let host = with(|app| app.render.font_host()).expect("fonts");
    let measured = host.measure_text(&node(&title), None).expect("size");
    assert_ne!(size_of(&title).0, width, "and laid out in it");
    assert_eq!(size_of(&title).0, measured.width);
    assert_ne!(size_of(&row).0, around, "with the frame around it");
    assert_eq!((issues(), missing().as_str()), (0, ""));
    assert_eq!(steps_in(&front()), steps, "no undo step");
    assert!(!unsaved(), "nothing to save");
    wait(4000);
    assert_eq!(
        std::fs::read(&path).expect("file"),
        saved,
        "nothing was saved"
    );
    assert_eq!(window().get_toasts().row_count(), 0);
    // Letters the whole file holds need nothing more.
    let asked = net.urls().len();
    with(|app| {
        let page = app.page_id.clone();
        app.document
            .graph_mut()
            .update_node(&title, patch(r#"{"text":"Quizzical é"}"#))
            .expect("text");
        app.render
            .prepare(app.document.graph(), &page)
            .expect("fonts");
    });
    quiet(&net);
    assert_eq!(net.urls().len(), asked);
}

/// A request names a family and a style, never what the text says.
fn a_request_holds_nothing_of_the_text() {
    let net = online();
    open(
        "private",
        &[
            text_json("One", 100.0, "Geist", "400", "Confidential Ж"),
            text_json("Two", 200.0, "Galada", "400", "Confidential"),
        ],
    );
    until("both", || loaded("Geist") && loaded("Galada"));
    quiet(&net);
    for url in net.urls() {
        assert!(!url.contains("text="), "{url}");
        for part in ["Confidential", "%D0%96", "Ж"] {
            assert!(!url.contains(part), "{url}");
        }
    }
}

/// `Promise.all(faces.map(loadFont))`: families come side by side, and what tells of them once.
fn families_come_side_by_side() {
    let net = online();
    net.far.store(true, Ordering::Relaxed);
    open(
        "side-by-side",
        &[
            text_json("One", 100.0, "Geist", "400", WORDS),
            text_json("Two", 200.0, "Geist", "700", WORDS),
            text_json("Three", 300.0, "Galada", "400", WORDS),
        ],
    );
    until("both", || loaded("Geist") && loaded("Galada"));
    quiet(&net);
    assert!(net.most.load(Ordering::Relaxed) > 1, "one after the other");
    // A stylesheet is asked for once for each kind of file.
    let mut urls = net.urls();
    urls.retain(|url| !url.contains("/css2?"));
    urls.sort_unstable();
    let mut once = urls.clone();
    once.dedup();
    assert_eq!(urls, once, "asked twice for the same");
}

/// `setFamily`: the text changes once, when its new font is here.
fn a_chosen_family_is_set_when_it_is_here() {
    let net = online();
    open(
        "family",
        &[text_json("Title", 100.0, "Inter", "400", WORDS)],
    );
    let title = named("Title");
    select(&[&title]);
    net.shut(true);
    pick("Galada");
    assert_eq!(family_of(&title), "Inter", "not in a substitute");
    assert_eq!(steps_in(&front()), 0);
    net.shut(false);
    until("Galada", || family_of(&title) == "Galada");
    assert!(loaded("Galada"));
    assert_eq!(net.here(), 0);
    assert_eq!(steps_in(&front()), 1);
    assert_eq!((issues(), missing().as_str()), (0, ""));
    let host = with(|app| app.render.font_host()).expect("fonts");
    let measured = host.measure_text(&node(&title), None).expect("size");
    assert_eq!(size_of(&title).0, measured.width);
    run("edit.undo");
    assert_eq!(family_of(&title), "Inter");

    // A family no provider has is set all the same, and then it is missing.
    pick("Nobody Has This One");
    until("the family", || family_of(&title) == "Nobody Has This One");
    until("the notice", || issues() == 1);
    assert_eq!(missing(), "Missing font: Nobody Has This One");
}

/// The later of two choices for a text is the one it gets.
fn a_later_choice_wins() {
    let net = online();
    open("later", &[text_json("Title", 100.0, "Inter", "400", WORDS)]);
    let title = named("Title");
    select(&[&title]);
    net.shut(true);
    pick("Galada");
    pick("Geist");
    net.shut(false);
    until("Geist", || family_of(&title) == "Geist");
    quiet(&net);
    assert_eq!(family_of(&title), "Geist");
    assert_eq!(steps_in(&front()), 1);
}

/// `setFace`: the same for a style.
fn a_chosen_style_is_set_when_it_is_here() {
    let net = online();
    open(
        "style",
        &[text_json("Title", 100.0, "Aileron", "400", WORDS)],
    );
    let title = named("Title");
    select(&[&title]);
    quiet(&net);
    let weight = || node(&title).font_weight.value().copied();
    net.shut(true);
    let panels = window();
    let panels = panels.global::<Panels>();
    panels.invoke_open_menu("font-weight".into(), 100.0, 100.0, 100.0);
    let styles: Vec<slint::SharedString> = panels.get_menu_items().iter().collect();
    let bold = styles.iter().position(|style| style == "Bold Italic");
    let bold = bold.or_else(|| styles.iter().position(|style| style == "Bold"));
    panels.invoke_menu_pick(bold.unwrap_or_else(|| panic!("{styles:?}")) as i32);
    wait(20);
    assert_eq!(weight(), Some(400.0));
    net.shut(false);
    until("bold", || weight() == Some(700.0));
    assert_eq!(net.here(), 0);
    assert_eq!(steps_in(&front()), 1);
}

/// Pasted text in a font this computer lacks.
fn a_pasted_font_arrives() {
    let net = online();
    open("paste", &[text_json("Title", 100.0, "Inter", "400", WORDS)]);
    let title = named("Title");
    with(|app| {
        app.document
            .graph_mut()
            .update_node(&title, patch(r#"{"fontFamily":"JetBrains Mono"}"#))
            .expect("family");
    });
    select(&[&title]);
    run("copy");
    run("new");
    actual_size();
    run("paste");
    let pasted = with(|app| app.editor.state.selected_ids.clone());
    let [pasted] = pasted.as_slice() else {
        panic!("nothing pasted: {pasted:?}");
    };
    let steps = steps_in(&front());
    let before = picture();
    until("JetBrains Mono", || loaded("JetBrains Mono"));
    assert_eq!(net.here(), 0);
    assert_ne!(picture(), before);
    let host = with(|app| app.render.font_host()).expect("fonts");
    let measured = host.measure_text(&node(pasted), None).expect("size");
    assert_eq!(size_of(pasted).0, measured.width);
    assert_eq!(steps_in(&front()), steps);
}

/// Without a network the substitute stays, nothing hangs and nothing nags; Retry finds the font
/// once there is one.
fn without_a_network_the_substitute_stays() {
    let net = online();
    net.broken.store(true, Ordering::Relaxed);
    open(
        "offline",
        &[
            text_json("One", 100.0, "Geist", "400", WORDS),
            text_json("Two", 200.0, "Galada", "400", WORDS),
        ],
    );
    select(&[&named("One")]);
    until("the notice", || issues() == 2);
    assert_eq!(missing(), "Missing font: Geist");
    let asked = net.urls().len();
    wait(3000);
    quiet(&net);
    assert_eq!(net.urls().len(), asked, "it does not ask over and over");
    assert_eq!(window().get_toasts().row_count(), 0);
    assert_eq!(net.here(), 0);

    net.broken.store(false, Ordering::Relaxed);
    click(button("Retry fonts"));
    wait(50);
    until("both", || loaded("Geist") && loaded("Galada"));
    until("no notice", || issues() == 0);
    assert!(!window().global::<Fonts>().get_retrying());
    assert_eq!(net.here(), 0);
}

/// A text waits for the font of its script, and takes the size of the boxes it shows once that font
/// is known not to come.
fn a_script_whose_font_does_not_come_is_measured() {
    let net = online();
    net.broken.store(true, Ordering::Relaxed);
    open(
        "no-script",
        &[text_json("Thai", 100.0, "Inter", "400", "สวัสดีชาวโลก")],
    );
    let text = named("Thai");
    let host = with(|app| app.render.font_host()).expect("fonts");
    until("the size of the boxes", || {
        host.measure_text(&node(&text), None)
            .is_some_and(|size| size.width > 0.0 && size_of(&text).0 == size.width)
    });
    assert_eq!(net.here(), 0);
}

/// Online fonts off, or one provider off: it hears nothing, from the first document on.
fn a_switch_that_is_off_asks_nobody() {
    let net = online();
    let mut storage = LocalStorage::memory();
    storage.set("pairdraw:online-fonts-enabled", "false");
    open_with(
        "off",
        &[text_json("Title", 100.0, "Geist", "400", WORDS)],
        storage,
    );
    let title = named("Title");
    select(&[&title]);
    assert_eq!(issues(), 1, "it is missing");
    pick("Galada");
    assert_eq!(family_of(&title), "Galada");
    quiet(&net);
    assert_eq!(net.urls(), Vec::<String>::new());

    // Turned on, the document gets its font without a further action.
    shell().borrow_mut().settings_press("fonts.online");
    wait(20);
    until("Galada", || loaded("Galada"));
    until("no notice", || issues() == 0);

    // One provider off.
    let net = online();
    let mut storage = LocalStorage::memory();
    storage.set("pairdraw:font-providers", r#"{"google":false}"#);
    open_with(
        "google-off",
        &[text_json("Title", 100.0, "Geist", "400", WORDS)],
        storage,
    );
    until("Geist", || loaded("Geist"));
    select(&[&named("Title")]);
    click(field("Font family"));
    quiet(&net);
    let urls = net.urls();
    assert!(
        !urls.is_empty() && urls.iter().all(|url| !url.contains("google")),
        "{urls:?}"
    );

    // Turned off while a download runs: nothing more is asked and nothing arrives.
    let net = online();
    net.shut(true);
    open(
        "switched",
        &[text_json("Title", 100.0, "Geist", "400", WORDS)],
    );
    until("the first request", || !net.urls().is_empty());
    shell().borrow_mut().settings_press("fonts.online");
    wait(20);
    let asked = net.urls().len();
    net.shut(false);
    quiet(&net);
    assert_eq!(net.urls().len(), asked);
    assert!(!loaded("Geist"));
    assert_eq!(issues(), 1);
}

/// The families of the providers come into an open list.
fn the_font_list_fills_by_itself() {
    let net = online();
    open("list", &[text_json("Title", 100.0, "Inter", "400", WORDS)]);
    select(&[&named("Title")]);
    net.shut(true);
    click(field("Font family"));
    let ui = window();
    let ui = ui.global::<Fonts>();
    assert!(ui.get_open());
    let few = ui.get_total();
    ui.invoke_query_edited("gal".into());
    net.shut(false);
    let galada = || ui.get_rows().iter().any(|row| row.family == "Galada");
    until("Galada", galada);
    assert_eq!(net.here(), 0);
    ui.invoke_query_edited("".into());
    assert!(ui.get_total() > few);
}

/// An agent's call answers with the font, so it downloads it itself, as before.
fn an_agents_call_downloads_by_itself() {
    let net = online();
    open("agent", &[text_json("Title", 100.0, "Inter", "400", WORDS)]);
    let title = named("Title");
    let document = tab_of(&front());
    agent(
        "tool",
        json!({
            "document_id": document,
            "name": "set_font",
            "args": { "id": title.spelled(), "family": "Galada", "style": "Regular" },
            "agent": { "session": "s1", "kind": "mcp" }
        }),
    );
    assert!(loaded("Galada"), "there when the call answers");
    assert_eq!(family_of(&title), "Galada");
    assert!(net.here() > 0);
}

/// Replace fonts sets the new fonts when they are here, as one step.
fn replaced_fonts_are_set_when_they_are_here() {
    let net = online();
    open(
        "replace",
        &[
            text_json("One", 100.0, "Inter", "400", WORDS),
            text_json("Two", 200.0, "Inter", "400", WORDS),
        ],
    );
    let (one, two) = (named("One"), named("Two"));
    let ui = window();
    let ui = ui.global::<Fonts>();
    ui.invoke_open_replace();
    let row = ui.get_replace_rows().row_data(0).expect("row");
    if !row.chosen {
        ui.invoke_toggle_row(0);
    }
    ui.invoke_open_row_fonts(0, 100.0, 100.0);
    ui.invoke_pick("Galada".into());
    net.shut(true);
    ui.invoke_apply();
    assert!(!ui.get_replacing());
    assert_eq!(family_of(&one), "Inter");
    net.shut(false);
    until("Galada", || family_of(&one) == "Galada");
    assert_eq!(family_of(&two), "Galada");
    assert_eq!((steps_in(&front()), net.here()), (1, 0));
}

// -- fields that commit when the caret leaves -----------------------------------------------------

fn page_names(app: &Document) -> Vec<String> {
    let app = app.borrow();
    let graph = app.document.graph();
    graph
        .get_pages(false)
        .iter()
        .filter_map(|id| graph.node(id)?.name.value().map(JsString::spelled))
        .collect()
}

fn a_page_name_stays_in_its_document() {
    open("page-name", &[]);
    let (first, second, _) = beside();
    let of_second = (page_names(&second), steps_in(&second));
    let panels = window();
    let panels = panels.global::<Panels>();
    panels.invoke_choose_view("file".into());
    let page = with(|app| app.page_id.spelled());
    panels.invoke_page_rename_start(page.into());
    wait(20);
    select_all();
    type_text("Cover");
    run("next-tab");
    wait(100);
    assert_eq!(page_names(&first), ["Cover"]);
    assert_eq!(steps_in(&first), 1);
    assert_eq!((page_names(&second), steps_in(&second)), of_second);
}

fn a_layer_name_stays_in_its_document() {
    open("layer-name", &[]);
    let layer = rectangle(100.0, 100.0, &solid(1.0, 0.0, 0.0));
    let (first, second, other) = beside();
    let name = |app: &Document, id: &JsString| node_in(app, id).name.value().map(JsString::spelled);
    let of_second = (name(&second, &other), steps_in(&second));
    let panels = window();
    let panels = panels.global::<Panels>();
    panels.invoke_choose_view("file".into());
    wait(20);
    panels.invoke_layer_rename_start(layer.spelled().into());
    wait(20);
    select_all();
    type_text("Card");
    run("next-tab");
    wait(100);
    assert_eq!(name(&first, &layer).as_deref(), Some("Card"));
    assert_eq!(steps_in(&first), 1);
    assert_eq!((name(&second, &other), steps_in(&second)), of_second);
}

fn an_export_scale_stays_in_its_document() {
    open("export-scale", &[]);
    let png = r#"{"exportSettings":[{"scale":1,"format":"png"}]}"#;
    let layer = rectangle(100.0, 100.0, &solid(1.0, 0.0, 0.0));
    let (first, second, other) = beside();
    for (app, id) in [(&first, &layer), (&second, &other)] {
        let mut app = app.borrow_mut();
        let graph = app.document.graph_mut();
        graph.update_node(id, patch(png)).expect("export");
    }
    let scale = |app: &Document, id: &JsString| {
        node_in(app, id)
            .export_settings
            .value()
            .and_then(|all| all.first().map(|one| one.scale))
    };
    assert_eq!(scale(&second, &other), Some(1.0));
    let of_second = steps_in(&second);
    select(&[&layer]);
    click(field("Export scale"));
    select_all();
    type_text("3");
    run("next-tab");
    wait(100);
    assert_eq!(scale(&first, &layer), Some(3.0));
    assert_eq!(steps_in(&first), 1);
    assert_eq!(
        (scale(&second, &other), steps_in(&second)),
        (Some(1.0), of_second)
    );

    // Escape still leaves the value as it was, and a value typed later still counts.
    run("previous-tab");
    select(&[&layer]);
    click(field("Export scale"));
    select_all();
    type_text("4");
    key(Key::Escape);
    wait(50);
    assert_eq!(scale(&first, &layer), Some(3.0));
    click(field("Export scale"));
    select_all();
    type_text("2");
    key(Key::Return);
    wait(50);
    assert_eq!(scale(&first, &layer), Some(2.0));
}

fn a_style_description_stays_in_its_document() {
    open(
        "style-text",
        &[text_json("Title", 100.0, "Inter", "400", WORDS)],
    );
    let title = named("Title");
    let style_of = |app: &Document| {
        let app = app.borrow();
        let graph = app.document.graph();
        let id = graph
            .node(&title)?
            .text_style_id
            .value()
            .cloned()
            .flatten()?;
        let style = graph
            .nodes()
            .find(|node| node.source.value().and_then(|source| source.id.as_ref()) == Some(&id))?;
        let text = |value: Option<&JsString>| value.map(JsString::spelled).unwrap_or_default();
        Some((
            text(style.name.value()),
            text(style.symbol_description.value()),
        ))
    };
    select(&[&title]);
    with(|app| {
        let App {
            document, editor, ..
        } = app;
        editor
            .create_style_from_selection(document.graph_mut(), "text", &js("Heading"))
            .expect("style");
    });
    let (first, second, _) = beside();
    let of_second = steps_in(&second);
    let steps = steps_in(&first);
    select(&[&title]);
    click(button("Edit style"));
    click(field("Description"));
    type_text("For titles");
    run("next-tab");
    wait(100);
    assert_eq!(
        style_of(&first),
        Some(("Heading".to_owned(), "For titles".to_owned()))
    );
    assert_eq!(
        (steps_in(&first), steps_in(&second)),
        (steps + 1, of_second)
    );
}

/// The Design panel shows the page's colour whoever set it.
fn the_panel_follows_the_page_colour() {
    open("page-colour", &[]);
    let panels = window();
    let panels = panels.global::<Panels>();
    wait(20);
    let before = panels.get_page_hex();
    with(|app| {
        let blue = scene_graph::types::Color {
            r: 0.2,
            g: 0.4,
            b: 1.0,
            a: 1.0,
        };
        let App {
            document, editor, ..
        } = &mut *app;
        editor
            .set_page_color(document.graph_mut(), &blue)
            .expect("colour");
        app.dirty = true;
        assert_eq!(app.page_color().b, 1.0);
    });
    shell().borrow().refresh_panels(false);
    assert_ne!(panels.get_page_hex(), before);
    assert_eq!(panels.get_page_hex(), "3366FF");
}

#[test]
fn online_fonts_and_typed_fields() {
    // An agent's first call sets up fonts from the web; here nothing leaves the computer.
    pairdraw_mcp_host::configure_product_fonts().expect("fonts");
    core_font_host::reset_web_font_config_for_tests();
    let scenes: [(&str, fn()); 18] = [
        ("page name", a_page_name_stays_in_its_document),
        ("layer name", a_layer_name_stays_in_its_document),
        ("export scale", an_export_scale_stays_in_its_document),
        (
            "style description",
            a_style_description_stays_in_its_document,
        ),
        ("page colour", the_panel_follows_the_page_colour),
        ("arrives", a_font_arrives_after_the_document),
        ("private", a_request_holds_nothing_of_the_text),
        ("side by side", families_come_side_by_side),
        ("family", a_chosen_family_is_set_when_it_is_here),
        ("later", a_later_choice_wins),
        ("chosen style", a_chosen_style_is_set_when_it_is_here),
        ("paste", a_pasted_font_arrives),
        ("offline", without_a_network_the_substitute_stays),
        ("no-script", a_script_whose_font_does_not_come_is_measured),
        ("switch", a_switch_that_is_off_asks_nobody),
        ("list", the_font_list_fills_by_itself),
        ("replace", replaced_fonts_are_set_when_they_are_here),
        ("agent", an_agents_call_downloads_by_itself),
    ];
    let only = std::env::var("WEBFONT_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, scene)| std::panic::catch_unwind(scene).is_err())
        .map(|(name, _)| *name)
        .collect();
    core_font_host::reset_web_font_config_for_tests();
    let _ = std::fs::remove_dir_all(temp_dir());
    assert!(failed.is_empty(), "failed: {failed:#?}");
}
