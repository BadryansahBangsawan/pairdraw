//! What an agent's call may do to the window: nothing it waits for holds the thread the window runs on, and no script
//! or design of an agent ends the app. The calls come over the app's own server, and the test turns the event loop as
//! the app does, on a stack as large as the one a Mac gives its window.

use std::cell::RefCell;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{self, AtomicU8};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use app_browser::webview::{ScriptRequest, Webview, WebviewChannel};
use core_editor::nesting::deepest;
use core_web_font::{
    FetchError, FetchInit, FetchResponse, RecordedFontFetch, UreqFetch, WebFontFetch,
};
use desktop_media::http::{HttpClient, HttpError, HttpRequest, RawResponse, UreqHttp};
use desktop_services::credentials::{BackendError, CredentialBackend, CredentialStore};
use i_slint_backend_testing::mock_elapsed_time;
use pairdraw_desktop::document::Document;
use pairdraw_desktop::services::DynCredentialBackend;
use pairdraw_desktop::shell::dialogs::{dialog_open, keeps_out};
use pairdraw_desktop::shell::{FilePicker, NoFilePicker, Shell};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    U7, U8, headless_app, headless_shell, headless_window, open_headless_session, web_fonts,
};
use pairdraw_mcp_host::HttpClientSource;
use scene_graph::types::{JsString, decode_node_patch};
use serde_json::{Value, json};
use slint::ComponentHandle as _;
use slint::winit_030::winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};
use ui_theme::theme::AppTheme;
use web_capture::clipboard::encode_web_capture_clipboard;

#[path = "../../mcp/host/tests/support/reference.rs"]
mod reference;

/// The least a Mac gives the thread of the window.
const STACK: usize = 8 << 20;

/// How long the window may stand still.
const STILL: Duration = Duration::from_secs(1);

type Reply = Receiver<Value>;

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

/// The app with an empty document and its server.
struct Desk {
    port: u16,
    token: String,
    folder: PathBuf,
    /// The longest turn of the event loop so far.
    longest: RefCell<Duration>,
}

impl Desk {
    fn open(name: &str) -> Self {
        Self::with_font(name, "Inter")
    }

    fn with_font(name: &str, font: &str) -> Self {
        let folder = PathBuf::from(format!("/tmp/pd-calls-{}-{name}", std::process::id()));
        let folder = if cfg!(unix) {
            folder
        } else {
            std::env::temp_dir().join(name)
        };
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join("board.pen");
        let title = format!(
            r##"{{"type":"text","id":"title","name":"Title","x":0,"y":0,"content":"Hamburgefonstiv","fontFamily":"{font}","fontSize":40,"fill":"#000000"}}"##
        );
        std::fs::write(
            &path,
            format!(r#"{{"version":"2.8","children":[{title}]}}"#),
        )
        .expect("a document");
        open_headless_session(
            Some(&path.to_string_lossy()),
            1280.0,
            800.0,
            AppTheme::Dark,
            LocalStorage::memory(),
        )
        .expect("session");
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a port")
            .port();
        let window = shell();
        let mut shell = window.borrow_mut();
        let mcp = &mut shell.services_ui.mcp;
        mcp.port_override = Some(port);
        mcp.socket_override = Some(folder.join("mcp.sock"));
        mcp.discovery_override = Some(folder.join("mcp.json"));
        mcp.with_tcp = true;
        shell.start_local_mcp_server().expect("the server");
        let mcp = &shell.services_ui.mcp;
        let token = mcp.server.as_ref().and_then(|one| one.auth_token.clone());
        drop(shell);
        let desk = Self {
            port,
            token: token.expect("a token"),
            folder,
            longest: RefCell::default(),
        };
        // The window has been drawn when the first agent comes.
        for _ in 0..20 {
            desk.turn();
        }
        desk.longest.take();
        desk
    }

    fn send(&self, command: &str, args: &Value) -> Reply {
        let (port, token) = (self.port, self.token.clone());
        let body = json!({ "command": command, "args": args }).to_string();
        let (sender, reply) = channel();
        std::thread::spawn(move || {
            let _ = sender.send(post(port, &token, &body));
        });
        // Calls of one caller arrive in the order they are made.
        std::thread::sleep(Duration::from_millis(50));
        reply
    }

    /// A tool of the agent `session`.
    fn tool(&self, session: &str, name: &str, args: &Value) -> Reply {
        let agent = json!({ "session": session, "kind": "mcp", "client": "a-client" });
        self.send(
            "tool",
            &json!({ "name": name, "args": args, "agent": agent }),
        )
    }

    /// Turns the event loop once.
    fn turn(&self) {
        let started = Instant::now();
        slint::quit_event_loop().expect("an event loop");
        slint::run_event_loop_until_quit().expect("the event loop turns");
        web_fonts::deliver();
        mock_elapsed_time(Duration::from_millis(5));
        let took = started.elapsed();
        let longest = *self.longest.borrow();
        *self.longest.borrow_mut() = longest.max(took);
        std::thread::sleep(Duration::from_millis(2));
    }

    fn answer(&self, reply: &Reply, within: Duration) -> Option<Value> {
        let started = Instant::now();
        while started.elapsed() < within {
            self.turn();
            if let Ok(reply) = reply.try_recv() {
                return Some(reply);
            }
        }
        None
    }

    fn answers(&self, reply: &Reply) -> Value {
        self.answer(reply, Duration::from_secs(100))
            .expect("an answer")
    }

    /// Turns the event loop until `done`.
    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(100), "{what}");
            self.turn();
        }
    }

    fn never_stood_still(&self) {
        let longest = *self.longest.borrow();
        assert!(longest < STILL, "the window stood still for {longest:?}");
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        shell().borrow_mut().stop_local_mcp_server();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn post(port: u16, token: &str, body: &str) -> Value {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the server");
    write!(
        stream,
        "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("a request");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("a response");
    let body = answer.split_once("\r\n\r\n").expect("a body").1;
    serde_json::from_str(body).unwrap_or_else(|_| panic!("no JSON: {body}"))
}

fn error_of(reply: &Value) -> String {
    reply["error"].as_str().unwrap_or_default().to_owned()
}

fn layers() -> usize {
    let app = headless_app().expect("app");
    app.borrow().document.graph().nodes().len()
}

fn steps() -> usize {
    let app = headless_app().expect("app");
    let app = app.borrow();
    (0..)
        .take_while(|depth| app.editor.undo.peek_undo(f64::from(*depth)).is_some())
        .count()
}

// -- the web --------------------------------------------------------------------------------------

/// The recorded providers behind a door, with the thread and the address of every request.
#[derive(Default)]
struct Net {
    asked: Mutex<Vec<(ThreadId, String)>>,
    shut: Mutex<bool>,
    /// What the shut door keeps out: every address with this in it.
    keeps_out: Mutex<&'static str>,
    opened: Condvar,
}

struct Line(Arc<Net>, RecordedFontFetch);

impl WebFontFetch for Line {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        let thread = std::thread::current();
        let request = (thread.id(), url.to_owned());
        self.0.asked.lock().expect("asked").push(request);
        let mut shut = self.0.shut.lock().expect("door");
        let kept = url
            .to_lowercase()
            .contains(*self.0.keeps_out.lock().expect("door"));
        while *shut && kept && thread.name() != Some(WINDOW) {
            shut = self.0.opened.wait(shut).expect("door");
        }
        drop(shut);
        self.1.fetch(url, init)
    }
}

impl Net {
    fn shut(&self, shut: bool) {
        *self.shut.lock().expect("door") = shut;
        self.opened.notify_all();
    }
}

fn new_web(make: impl Fn() -> Box<dyn WebFontFetch> + Send + Sync + 'static) {
    core_font_host::reset_web_font_config_for_tests();
    core_font_host::reset_process_fonts();
    web_fonts::reset_for_tests();
    core_web_font::configure_process_fetch_made(make);
    core_font_host::FontHost::choose_online_font_providers(&[]);
}

fn recorded() -> Arc<Net> {
    let net = Arc::new(Net::default());
    let line = Arc::clone(&net);
    new_web(move || {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/fonts/responses");
        let recording = RecordedFontFetch::new(root).expect("the recording");
        Box::new(Line(Arc::clone(&line), recording))
    });
    net
}

/// The app's own client, whose every address is a server that takes the connection and never answers.
struct Silent(UreqFetch, u16);

impl WebFontFetch for Silent {
    fn fetch(&mut self, _: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.0.fetch(&format!("http://127.0.0.1:{}/", self.1), init)
    }

    fn set_download_deadline(&mut self, deadline: Option<Instant>) {
        self.0.set_download_deadline(deadline);
    }
}

fn is_loaded(family: &str) -> bool {
    let host = core_font_host::process_host().expect("fonts");
    let host = host.borrow();
    host.is_family_loaded(family)
}

// -- the scenes -----------------------------------------------------------------------------------

/// A network that takes connections and never answers holds the call that needs it, and nothing else.
fn a_silent_network_does_not_hold_the_window() {
    let silent = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = silent.local_addr().expect("an address").port();
    let taken = Arc::new(Mutex::new(Vec::new()));
    let connections = Arc::clone(&taken);
    std::thread::spawn(move || {
        for stream in silent.incoming() {
            connections.lock().expect("connections").push(stream);
        }
    });
    new_web(move || Box::new(Silent(UreqFetch::new(), port)));
    let desk = Desk::open("silent");
    let render = desk.tool("a", "render", &json!({ "jsx": "<Frame w={10} h={10} />" }));
    desk.until("the lists are asked for", || {
        !taken.lock().expect("connections").is_empty()
    });
    let list = desk.send("list_documents", &json!({}));
    let listed = desk.answer(&list, Duration::from_secs(3));
    assert!(listed.is_some_and(|reply| reply["ok"] == true));
    assert!(render.try_recv().is_err(), "it waits for the lists");
    let rendered = desk.answers(&render);
    assert_eq!(rendered["ok"], true, "{rendered}");
    desk.never_stood_still();
}

/// A call waits for its font, answers with it, and leaves one step; the next call of the same agent comes after it, one
/// of another agent before it.
fn a_call_waits_for_its_font_and_keeps_its_place() {
    let net = recorded();
    let desk = Desk::open("font");
    let first = desk.tool("a", "render", &json!({ "jsx": "<Frame w={10} h={10} />" }));
    assert_eq!(desk.answers(&first)["ok"], true);
    let (before, count) = (steps(), layers());
    net.shut(true);
    let jsx = r#"<Text name="Galada" font="Galada" size={40}>Hamburgefonstiv</Text>"#;
    let text = desk.tool("a", "render", &json!({ "jsx": jsx }));
    desk.until("the font is asked for", || {
        let asked = net.asked.lock().expect("asked");
        asked
            .iter()
            .any(|(_, url)| url.to_lowercase().contains("galada"))
    });
    let next = desk.tool(
        "a",
        "render",
        &json!({ "jsx": "<Frame name=\"Next\" w={10} h={10} />" }),
    );
    let other = desk.tool("b", "render", &json!({ "jsx": "<Frame w={10} h={10} />" }));
    let other = desk.answer(&other, Duration::from_secs(5));
    assert!(other.is_some_and(|reply| reply["ok"] == true));
    assert!(text.try_recv().is_err() && next.try_recv().is_err());
    assert_eq!((steps(), layers()), (before + 1, count + 1));
    net.shut(false);
    let text = desk.answers(&text);
    assert!(is_loaded("Galada"), "there when the call answers");
    assert_eq!(desk.answers(&next)["ok"], true);
    assert_eq!((steps(), layers()), (before + 3, count + 3));
    let app = headless_app().expect("app");
    let app = app.borrow();
    let texts = app.document.graph().nodes().filter(|node| {
        let name = node.name.value().map(|name| name.spelled());
        name.as_deref() == Some("Galada")
    });
    assert_eq!(texts.count(), 1, "{text}");
    let here = std::thread::current().id();
    let asked = net.asked.lock().expect("asked");
    assert!(asked.iter().all(|(thread, _)| *thread != here));
    drop(asked);
    drop(app);
    desk.never_stood_still();
}

/// A call that is done does not run a second time for a font the document around it asks for.
fn a_call_is_not_done_twice_for_a_font_of_the_document() {
    let net = recorded();
    *net.keeps_out.lock().expect("door") = "galada";
    net.shut(true);
    let desk = Desk::with_font("twice", "Galada");
    let read = desk.tool("a", "find_nodes", &json!({ "name": "Title" }));
    assert_eq!(desk.answers(&read)["ok"], true, "the lists are here");
    let (before, count) = (steps(), layers());
    let jsx = json!({ "jsx": "<Frame name=\"Once\" w={10} h={10} />" });
    let once = desk.tool("a", "render", &jsx);
    let reply = desk.answer(&once, Duration::from_secs(5));
    net.shut(false);
    let reply = reply.unwrap_or_else(|| desk.answers(&once));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!((steps(), layers()), (before + 1, count + 1));
}

/// A dialog of the system that stays open until the agent has its answer.
struct Dialog(Rc<Desk>);

thread_local! {
    static SEEN: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

impl FilePicker for Dialog {
    fn dialog(&self) -> Option<Box<dyn FilePicker>> {
        Some(Box::new(Dialog(Rc::clone(&self.0))))
    }

    fn pick_open(&mut self) -> Option<String> {
        let asked = [
            self.0.send("list_documents", &json!({})),
            self.0
                .tool("a", "render", &json!({ "jsx": "<Frame w={10} h={10} />" })),
        ];
        // The loop of the dialog fires the app's timers and delivers none of its events.
        for reply in asked {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(10) {
                mock_elapsed_time(Duration::from_millis(16));
                std::thread::sleep(Duration::from_millis(5));
                if let Ok(reply) = reply.try_recv() {
                    SEEN.with_borrow_mut(|seen| seen.push(reply));
                    break;
                }
            }
        }
        None
    }

    fn pick_save(&mut self, _: &str) -> Option<String> {
        None
    }
}

fn calls_are_answered_while_a_dialog_is_open() {
    let _net = recorded();
    let desk = Rc::new(Desk::open("dialog"));
    let count = layers();
    shell().borrow_mut().file_picker = Box::new(Dialog(Rc::clone(&desk)));
    shell().borrow_mut().dispatch("open");
    for _ in 0..5 {
        desk.turn();
    }
    let seen = SEEN.take();
    assert_eq!(
        seen.len(),
        2,
        "answered while the dialog was open: {seen:?}"
    );
    assert!(seen.iter().all(|reply| reply["ok"] == true), "{seen:?}");
    assert_eq!(layers(), count + 1);
    shell().borrow_mut().file_picker = Box::new(NoFilePicker);
}

static HEARD: Mutex<Vec<Value>> = Mutex::new(Vec::new());

/// A keyring that holds whoever reads it until it is unlocked, with every account it was asked for.
#[derive(Clone, Default)]
struct Keyring(Arc<Lock>);

#[derive(Default)]
struct Lock {
    asked: Mutex<Vec<String>>,
    window_asked: Mutex<bool>,
    open: Mutex<bool>,
    opened: Condvar,
}

impl CredentialBackend for Keyring {
    fn read(&self, account: &str) -> Result<Option<String>, BackendError> {
        let lock = &self.0;
        lock.asked.lock().expect("asked").push(account.to_owned());
        let window = std::thread::current().name() == Some(WINDOW);
        *lock.window_asked.lock().expect("asked") |= window;
        let mut open = lock.open.lock().expect("a lock");
        while !*open && !window {
            open = lock.opened.wait(open).expect("a lock");
        }
        Ok(None)
    }

    fn write(&self, _: &str, _: &str) -> Result<(), BackendError> {
        Ok(())
    }

    fn remove(&self, _: &str) -> Result<(), BackendError> {
        Ok(())
    }
}

/// Only a tool that uses a key asks for it, and only its own session waits until the store has answered.
fn a_locked_keyring_does_not_hold_the_window() {
    let _net = recorded();
    let desk = Desk::open("keyring");
    let keyring = Keyring::default();
    let backend = DynCredentialBackend(Box::new(keyring.clone()));
    let store = Arc::new(Mutex::new(CredentialStore::new(backend)));
    shell().borrow().workspace.borrow_mut().credential_store = store;
    let asked = || keyring.0.asked.lock().expect("asked").clone();

    let drawn =
        desk.answers(&desk.tool("a", "render", &json!({ "jsx": "<Frame w={10} h={10} />" })));
    assert_eq!(drawn["ok"], true, "{drawn}");
    assert!(asked().is_empty(), "a render needs no key: {:?}", asked());

    let photo = json!({ "action": "stock_photo", "requests": r#"[{"id":"0:1","query":"a cat"}]"# });
    let photo = desk.tool("a", "image_ai", &photo);
    desk.until("the store is asked", || !asked().is_empty());
    let listed = desk.answer(
        &desk.send("list_documents", &json!({})),
        Duration::from_secs(5),
    );
    assert!(listed.is_some_and(|reply| reply["ok"] == true));
    assert!(photo.try_recv().is_err(), "it waits for the keyring");
    assert_eq!(asked().len(), 1);
    desk.never_stood_still();

    *keyring.0.open.lock().expect("a lock") = true;
    keyring.0.opened.notify_all();
    let reply = desk.answers(&photo);
    assert!(error_of(&reply).contains("stock photo service"), "{reply}");
    let accounts = [
        "v1:pexels:default:api-key",
        "v1:unsplash:default:access-key",
    ];
    assert_eq!(asked(), accounts);
}

/// The person vectorizes a picture while the keyring is locked: the window does not wait for the key.
fn a_locked_keyring_does_not_hold_the_person() {
    let _net = recorded();
    let desk = Desk::open("vectorize");
    let made = desk.tool("a", "render", &json!({ "jsx": "<Frame w={10} h={10} />" }));
    let id = desk.answers(&made)["result"]["id"].clone();
    let fill = json!({ "id": id, "image_data": PICTURE });
    let filled = desk.answers(&desk.tool("a", "set_image_fill", &fill));
    assert_eq!(filled["ok"], true, "{filled}");
    let keyring = Keyring::default();
    let backend = DynCredentialBackend(Box::new(keyring.clone()));
    let store = Arc::new(Mutex::new(CredentialStore::new(backend)));
    shell().borrow().workspace.borrow_mut().credential_store = store;
    let id = id.as_str().expect("an id");
    shell().borrow_mut().run_vectorize_node(&id.into());
    let started = Instant::now();
    while keyring.0.asked.lock().expect("asked").is_empty() {
        assert!(started.elapsed() < Duration::from_secs(10), "nobody asked");
        desk.turn();
    }
    *keyring.0.open.lock().expect("a lock") = true;
    keyring.0.opened.notify_all();
    assert!(!*keyring.0.window_asked.lock().expect("asked"));
}

/// The photo picker opens at once and asks for the keys beside the window. Until they are known it says it searches.
fn a_locked_keyring_does_not_hold_the_photo_picker() {
    let _net = recorded();
    let desk = Desk::open("photos");
    let keyring = Keyring::default();
    let backend = DynCredentialBackend(Box::new(keyring.clone()));
    let store = Arc::new(Mutex::new(CredentialStore::new(backend)));
    shell().borrow().workspace.borrow_mut().credential_store = store;
    let window = headless_window().expect("window");
    let photos = window.global::<U8>();
    shell().borrow_mut().open_photo_picker(0.0, 0.0);
    let asked = || keyring.0.asked.lock().expect("asked").len();
    desk.until("the store is asked", || asked() > 0);
    assert!(!*keyring.0.window_asked.lock().expect("asked"));
    assert!(photos.get_photo_open());
    assert!(
        photos.get_photo_loading() && photos.get_photo_has_key(),
        "it does not say yet that a key is missing"
    );
    *keyring.0.open.lock().expect("a lock") = true;
    keyring.0.opened.notify_all();
    desk.until("the picker asks for a key", || {
        !photos.get_photo_has_key() && !photos.get_photo_loading()
    });
    assert_eq!(asked(), 2, "one question for each service");
    photos.invoke_photo_close();
}

const PICTURE: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

/// A store with a key for every service.
struct Keys;

impl CredentialBackend for Keys {
    fn read(&self, _: &str) -> Result<Option<String>, BackendError> {
        Ok(Some("sk-test".to_owned()))
    }

    fn write(&self, _: &str, _: &str) -> Result<(), BackendError> {
        Ok(())
    }

    fn remove(&self, _: &str) -> Result<(), BackendError> {
        Ok(())
    }
}

/// An image service on this computer that counts what is ordered and delivers when its door opens.
#[derive(Clone)]
struct ImageService(u16, Arc<Orders>);

#[derive(Default)]
struct Orders {
    count: Mutex<usize>,
    open: Mutex<bool>,
    opened: Condvar,
}

impl ImageService {
    fn start() -> Self {
        let door = TcpListener::bind("127.0.0.1:0").expect("a listener");
        let service = Self(
            door.local_addr().expect("an address").port(),
            Arc::default(),
        );
        let orders = Arc::clone(&service.1);
        std::thread::spawn(move || {
            for stream in door.incoming().flatten() {
                let orders = Arc::clone(&orders);
                std::thread::spawn(move || orders.take(stream));
            }
        });
        service
    }

    fn orders(&self) -> usize {
        *self.1.count.lock().expect("a count")
    }

    fn deliver(&self, open: bool) {
        *self.1.open.lock().expect("a door") = open;
        self.1.opened.notify_all();
    }
}

impl Orders {
    fn take(&self, mut stream: TcpStream) {
        let mut heard = Vec::new();
        let mut part = [0; 4096];
        while !heard.ends_with(b"}") {
            let count = stream.read(&mut part).expect("an order");
            heard.extend_from_slice(&part[..count]);
        }
        *self.count.lock().expect("a count") += 1;
        let open = self.open.lock().expect("a door");
        // Whoever waits for it on the window's thread cannot open the door.
        let limit = Duration::from_secs(10);
        let _open = self.opened.wait_timeout_while(open, limit, |open| !*open);
        let body = json!({ "data": [{ "b64_json": PICTURE }] }).to_string();
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
    }
}

impl HttpClientSource for ImageService {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(Ordering(self.0))
    }
}

/// The app's own client, whose every address is the service.
struct Ordering(u16);

impl HttpClient for Ordering {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        let mut request = request.clone();
        request.url = format!("http://127.0.0.1:{}/", self.0);
        UreqHttp::new().fetch(&request)
    }
}

/// A picture an agent orders holds nobody but its session, is ordered once whatever becomes of it, and goes where it
/// was ordered for, as one step.
fn a_picture_is_ordered_once_and_holds_no_window() {
    let _net = recorded();
    let desk = Desk::open("order");
    let service = ImageService::start();
    let store = CredentialStore::new(DynCredentialBackend(Box::new(Keys)));
    let shell = shell();
    shell.borrow().workspace.borrow_mut().credential_store = Arc::new(Mutex::new(store));
    shell.borrow_mut().set_media_http(Arc::new(service.clone()));
    let order = json!({ "action": "generate", "prompt": "a cup" });
    let turn_until_ordered = |call: &Reply, count: usize| {
        let started = Instant::now();
        while service.orders() < count && started.elapsed() < Duration::from_secs(20) {
            desk.turn();
            if let Ok(reply) = call.try_recv() {
                panic!("answered before it was delivered: {reply}");
            }
        }
        assert_eq!(service.orders(), count);
    };
    let front = || {
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        workspace.registry.active_tab().map(|tab| tab.id.clone())
    };

    let (before, count) = (steps(), layers());
    let board = front().expect("the document");
    let picture = desk.tool("a", "image_ai", &order);
    turn_until_ordered(&picture, 1);
    let listed = desk.send("list_documents", &json!({}));
    let listed = desk.answer(&listed, Duration::from_secs(3));
    assert!(listed.is_some_and(|reply| reply["ok"] == true));
    assert!(picture.try_recv().is_err(), "it waits for the service");
    // The person works on elsewhere meanwhile.
    shell.borrow_mut().new_tab();
    assert_ne!(front().as_ref(), Some(&board));
    service.deliver(true);
    let picture = desk.answers(&picture);
    assert_eq!(picture["ok"], true, "{picture}");
    shell.borrow_mut().select_tab(&board);
    assert_eq!((steps(), layers()), (before + 1, count + 1));
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!((steps(), layers()), (before, count));

    // The document it was ordered for is gone.
    service.deliver(false);
    let picture = desk.tool("a", "image_ai", &order);
    turn_until_ordered(&picture, 2);
    let workspace = Rc::clone(&shell.borrow().workspace);
    workspace.borrow_mut().new_design().expect("a design");
    workspace.borrow_mut().remove_tab(&board);
    let count = layers();
    service.deliver(true);
    let picture = desk.answers(&picture);
    let gone = format!("Document \"{board}\" not found");
    assert_eq!(error_of(&picture), gone);
    assert_eq!(layers(), count);

    // Nobody listens any more.
    service.deliver(false);
    let unheard = desk.tool("b", "image_ai", &order);
    turn_until_ordered(&unheard, 3);
    shell.borrow_mut().stop_local_mcp_server();
    service.deliver(true);
    for _ in 0..200 {
        desk.turn();
    }
    assert_eq!((service.orders(), layers()), (3, count));
    desk.never_stood_still();
}

/// A dialog that holds the thread it is asked on until the agent has its answer, as those of Linux do.
#[derive(Clone)]
struct Holding(u16, String);

impl FilePicker for Holding {
    fn dialog(&self) -> Option<Box<dyn FilePicker>> {
        Some(Box::new(self.clone()))
    }

    fn elsewhere(&self, _: rfd::FileDialog) -> Option<Box<dyn FilePicker + Send>> {
        Some(Box::new(self.clone()))
    }

    fn pick_open(&mut self) -> Option<String> {
        let agent = json!({ "session": "a", "kind": "mcp", "client": "a-client" });
        let render = json!({ "name": "render", "args": { "jsx": "<Frame w={10} h={10} />" }, "agent": agent });
        for (command, args) in [("list_documents", json!({})), ("tool", render)] {
            let body = json!({ "command": command, "args": args }).to_string();
            let reply = post(self.0, &self.1, &body);
            HEARD.lock().expect("heard").push(reply);
        }
        None
    }

    fn pick_save(&mut self, _: &str) -> Option<String> {
        None
    }
}

fn a_dialog_that_holds_its_thread_holds_no_call() {
    let _net = recorded();
    let desk = Desk::open("holding");
    let count = layers();
    shell().borrow_mut().file_picker = Box::new(Holding(desk.port, desk.token.clone()));
    shell().borrow_mut().dispatch("open");
    let press = WindowEvent::MouseInput {
        device_id: DeviceId::dummy(),
        state: ElementState::Pressed,
        button: MouseButton::Left,
    };
    assert!(keeps_out(&press) && keeps_out(&WindowEvent::CloseRequested));
    assert!(!keeps_out(&WindowEvent::RedrawRequested));
    let started = Instant::now();
    while dialog_open() && started.elapsed() < Duration::from_secs(20) {
        desk.turn();
    }
    let heard = std::mem::take(&mut *HEARD.lock().expect("heard"));
    assert!(!dialog_open(), "the answer of the dialog came");
    assert!(!keeps_out(&press));
    assert_eq!(heard.len(), 2);
    assert!(heard.iter().all(|reply| reply["ok"] == true), "{heard:?}");
    assert_eq!(layers(), count + 1);
    desk.never_stood_still();
    shell().borrow_mut().file_picker = Box::new(NoFilePicker);
}

/// The time of a render grows with its layers, not with their square, also when one row lays all of them out.
fn a_row_of_many_layers_is_laid_out_once() {
    let _net = recorded();
    let desk = Desk::open("row");
    let row = |count: usize| {
        let jsx = format!(
            "<Frame flex=\"row\" wrap w={{2000}} gap={{4}}>{{Array.from({{ length: {count} }}, (_, i) => <Rectangle key={{i}} w={{10}} h={{10}} />)}}</Frame>"
        );
        let before = layers();
        let started = Instant::now();
        let reply = desk.answers(&desk.tool("a", "render", &json!({ "jsx": jsx })));
        let took = started.elapsed();
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(layers(), before + count + 1);
        println!(
            "{count} layers in a row: {took:?}, still for {:?}",
            desk.longest.take()
        );
        took
    };
    row(100);
    let (few, many) = (row(1000), row(8000));
    assert!(
        many < few * 24,
        "8 times the layers: {few:?}, then {many:?}"
    );
}

/// Neither a script that never ends nor one that calls itself for ever takes the window or the app with it.
fn no_script_of_an_agent_ends_or_holds_the_app() {
    let _net = recorded();
    let desk = Desk::open("scripts");
    let count = layers();
    let deep = "(() => { const f = (n) => f(n + 1) + 1; return f(0); })()";
    let reply = desk.answers(&desk.tool("a", "render", &json!({ "jsx": deep })));
    assert!(error_of(&reply).contains("call stack"), "{reply}");
    let started = Instant::now();
    let endless = "(() => { while (true) {} })()";
    let reply = desk.answers(&desk.tool("a", "render", &json!({ "jsx": endless })));
    assert!(error_of(&reply).contains("time limit"), "{reply}");
    assert!(started.elapsed() < Duration::from_secs(15));
    assert_eq!(layers(), count);
    desk.never_stood_still();
}

fn nested(count: usize) -> String {
    format!(
        "(() => {{ let e = <Rectangle w={{10}} h={{10}} />; for (let i = 1; i < {count}; i++) e = <Frame>{{e}}</Frame>; return e; }})()"
    )
}

/// A design nested deeper than the app can lay out and draw is refused before anything changes, also in steps.
fn a_design_nested_too_deep_is_refused() {
    let _net = recorded();
    let desk = Desk::open("deep");
    let count = layers();
    let reply = desk.answers(&desk.tool("a", "render", &json!({ "jsx": nested(5000) })));
    assert!(error_of(&reply).contains("nested"), "{reply}");
    assert_eq!(layers(), count);
    let (open, close) = ("<g>".repeat(3000), "</g>".repeat(3000));
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9">{open}<rect width="5" height="5"/>{close}</svg>"#
    );
    let started = Instant::now();
    let import = json!({ "format": "svg", "source": svg });
    let reply = desk.answers(&desk.tool("a", "import", &import));
    assert!(error_of(&reply).contains("nested"), "{reply}");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "it was read first"
    );
    // The deepest one that is taken is drawn, saved, opened again and undone.
    let reply = desk.answers(&desk.tool("a", "render", &json!({ "jsx": nested(400) })));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(layers(), count + 400);
    pairdraw_desktop::render_viewport_png().expect("a picture");
    let app = headless_app().expect("app");
    for name in ["deep.pen", "deep.fig"] {
        let path = desk.folder.join(name).to_string_lossy().into_owned();
        app.borrow_mut().save_to(&path).expect("saved");
        pairdraw_desktop::App::open(&path, 1280.0, 800.0, None).expect("opened again");
    }
    let mut parent = reply["result"]["id"].clone();
    while let Some(child) = {
        let app = app.borrow();
        let id = parent.as_str().expect("an id");
        let children = app.document.graph().get_children(&id.into());
        children.first().map(|id| json!(id.spelled()))
    } {
        parent = child;
    }
    let deepest = {
        let app = app.borrow();
        let graph = app.document.graph();
        let id = parent.as_str().expect("an id");
        let node = graph.node(&id.into()).expect("the deepest");
        node.parent_id.value().cloned().flatten().expect("a frame")
    };
    let more = json!({ "jsx": nested(5), "parent_id": deepest.spelled() });
    let reply = desk.answers(&desk.tool("a", "render", &more));
    assert!(error_of(&reply).contains("nested"), "{reply}");
    assert_eq!(layers(), count + 400);
    shell().borrow_mut().dispatch("edit.undo");
    assert_eq!(layers(), count);
}

/// What a call that fails half way did is taken back: its layers, the one they were to replace, its step and the mark
/// of an unsaved document.
fn a_call_that_fails_leaves_the_document_as_it_was() {
    let _net = recorded();
    let desk = Desk::open("fails");
    let texts = |name: &str| {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let named = app.document.graph().nodes().filter(|node| {
            let own = node.name.value().map(|own| own.spelled());
            own.as_deref() == Some(name)
        });
        named.map(|node| format!("{node:?}")).collect::<Vec<_>>()
    };
    let read = desk.answers(&desk.tool("a", "find_nodes", &json!({ "name": "Title" })));
    let id = read["result"]["nodes"][0]["id"].clone();
    assert!(id.is_string(), "{read}");
    let state = || {
        let unsaved = headless_app().expect("app").borrow().has_unsaved_changes();
        (layers(), steps(), unsaved, texts("Title"))
    };
    let before = state();
    let jsx = "(() => { let e = <Rectangle w={10} h={10} />; for (let i = 1; i < 140; i++) e = <Frame flex=\"col\">{e}</Frame>; return e; })()";
    for args in [
        json!({ "jsx": jsx }),
        json!({ "jsx": jsx, "replace_id": id }),
    ] {
        let reply = desk.answers(&desk.tool("a", "render", &args));
        assert!(error_of(&reply).contains("auto-layout"), "{reply}");
        assert_eq!(state(), before, "{args}");
    }
    let good = json!({ "jsx": "<Frame w={10} h={10} />", "replace_id": id });
    assert_eq!(desk.answers(&desk.tool("a", "render", &good))["ok"], true);
    assert_eq!((layers(), steps()), (before.0, before.1 + 1));
}

/// What the browser hands over of an element that holds others in one another, `levels` in all.
fn captured(levels: usize, version: u32) -> String {
    capture_of(levels, version, "static")
}

fn capture_of(levels: usize, version: u32, position: &str) -> String {
    let mut root = Value::Null;
    for level in 0..levels {
        let side = format!("{}px", 100 + level);
        let color = format!("rgb({}, 0, 0)", level % 256);
        let style = json!({ "display": "block", "position": position, "width": side, "height": side, "padding-top": "1px", "background-color": color });
        let children: Vec<Value> = (!root.is_null()).then_some(root).into_iter().collect();
        root = json!({ "type": "element", "tagName": "div", "attrs": {}, "computedStyle": style, "children": children });
    }
    let capture = json!({
        "format": "pairdraw/web-capture", "version": version, "scope": "element",
        "source": { "url": "https://example.com/", "title": "Deep" },
        "capturedAt": "2026-01-01T00:00:00.000Z",
        "viewport": { "width": 800, "height": 600, "devicePixelRatio": 1 },
        "root": root, "fonts": [], "truncated": false,
    });
    encode_web_capture_clipboard(&capture).html
}

/// The browser window shows a page that is captured as `html`.
fn shows(html: String) {
    let shell = shell();
    let shell = shell.borrow();
    let browser = shell.browser_hub();
    browser.set_webview(Rc::new(Page(html)));
    browser.state.borrow_mut().open = true;
}

/// A page in the browser window, and what it is captured as.
struct Page(String);

impl Webview for Page {
    fn open(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn navigate(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn back(&self) -> Result<(), String> {
        Ok(())
    }
    fn forward(&self) -> Result<(), String> {
        Ok(())
    }
    fn reload(&self) -> Result<(), String> {
        Ok(())
    }
    fn set_zoom(&self, _: f64) -> Result<(), String> {
        Ok(())
    }
    fn set_device(&self, _: f64, _: f64) -> Result<(), String> {
        Ok(())
    }
    fn close(&self) -> Result<(), String> {
        Ok(())
    }
    fn evaluate(&self, _: &ScriptRequest) -> Result<Value, String> {
        Ok(json!(self.0))
    }
    fn screenshot(&self, _: &str) -> Result<Value, String> {
        Ok(json!(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
        ))
    }
    fn listen(
        &self,
        _: WebviewChannel,
        _: Box<dyn FnMut(Value) + 'static>,
    ) -> Result<Box<dyn FnOnce()>, String> {
        Ok(Box::new(|| {}))
    }
    fn schedule(&self, _: f64, _: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()> {
        Box::new(|| {})
    }
}

/// Every tool that makes or moves layers keeps to the same depth, not only `render`.
fn no_tool_nests_layers_deeper_than_400() {
    let _net = recorded();
    let desk = Desk::open("levels");
    shows(captured(40, 1));
    let ask = |name: &str, args: Value| desk.answers(&desk.tool("a", name, &args));
    let ok = |name: &str, args: Value| {
        let reply = ask(name, args.clone());
        assert_eq!(reply["ok"], true, "{name} {args}: {reply}");
        reply["result"].clone()
    };
    let frames = "(() => { let e = <Frame w={10} h={10} />; for (let i = 1; i < 400; i++) e = <Frame>{e}</Frame>; return e; })()";
    let deep = ok("render", json!({ "jsx": frames }))["id"].clone();
    let jsx = "<Frame name=\"Card\" w={9} h={9}><Rectangle w={5} h={5} /></Frame>";
    let card = ok("render", json!({ "jsx": jsx }))["id"].clone();
    let (parent, count) = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let graph = app.document.graph();
        let mut parent = scene_graph::types::JsString::from(deep.as_str().expect("an id"));
        // The lowest frame.
        for _ in 0..399 {
            parent = graph.get_children(&parent)[0].clone();
        }
        (parent.spelled(), layers())
    };
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><g><rect width="5" height="5"/><rect width="3" height="5"/></g></svg>"#;
    let html = r#"<div style="width:9px;height:9px"><div style="width:5px;height:5px;background:red"></div></div>"#;
    let mut taken = Vec::new();
    for (name, args) in [
        ("render", json!({ "jsx": jsx, "parent_id": parent })),
        ("reparent_node", json!({ "id": card, "parent_id": parent })),
        ("reparent_node", json!({ "id": deep, "parent_id": card })),
        (
            "import",
            json!({ "format": "svg", "source": svg, "parent_id": parent }),
        ),
        (
            "import",
            json!({ "format": "code", "source": html, "parent_id": parent }),
        ),
        ("group_nodes", json!({ "ids": [deep, card] })),
        ("browser", json!({ "action": "element" })),
        (
            "browser",
            json!({ "action": "screenshot_to_canvas", "kind": "visible" }),
        ),
    ] {
        // A call that is taken back leaves nothing selected, and the browser imports into what is.
        ok("selection", json!({ "action": "set", "ids": [parent] }));
        let reply = ask(name, args.clone());
        if !error_of(&reply).contains("400 is the most") || layers() != count {
            let app = headless_app().expect("app");
            let levels = deepest(app.borrow().document.graph().nodes());
            taken.push(format!("{levels} levels: {name} {args}: {reply}"));
        }
    }
    assert!(taken.is_empty(), "{taken:#?}");
    // Where there is room they go on.
    ok("selection", json!({ "action": "set", "ids": [card] }));
    ok("browser", json!({ "action": "element" }));
    assert!(layers() > count + 30, "{}", layers());
    desk.never_stood_still();
}

/// The layers a script makes are worked out beside the window.
fn a_long_script_does_not_hold_the_window() {
    let _net = recorded();
    let desk = Desk::open("long");
    let jsx = "(() => { const end = Date.now() + 3000; while (Date.now() < end) {} return <Frame w={10} h={10} />; })()";
    let render = desk.tool("a", "render", &json!({ "jsx": jsx }));
    let list = desk.send("list_documents", &json!({}));
    let listed = desk.answer(&list, Duration::from_secs(2));
    assert!(listed.is_some_and(|reply| reply["ok"] == true));
    assert!(render.try_recv().is_err(), "the script still runs");
    assert_eq!(desk.answers(&render)["ok"], true);
    desk.never_stood_still();
}

/// An address of this computer or its network is not asked for a picture.
fn a_picture_is_not_fetched_from_this_computer() {
    let _net = recorded();
    let desk = Desk::open("picture");
    let secret = TcpListener::bind("127.0.0.1:0").expect("a listener");
    secret.set_nonblocking(true).expect("not blocking");
    let port = secret.local_addr().expect("an address").port();
    let made = desk.tool("a", "render", &json!({ "jsx": "<Frame w={10} h={10} />" }));
    let id = desk.answers(&made)["result"]["id"].clone();
    for host in ["127.0.0.1", "localhost", "[::1]", "0.0.0.0"] {
        let url = format!("http://{host}:{port}/a.png");
        let fill = desk.tool("a", "set_image_fill", &json!({ "id": id, "url": url }));
        let reply = desk.answers(&fill);
        assert!(error_of(&reply).contains("image_data"), "{host}: {reply}");
    }
    assert!(secret.accept().is_err(), "nobody came");
    desk.never_stood_still();
}

/// Layers that no two bytes of the file repeat much of, so making the file takes its time.
fn crowd(count: usize) {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    let page = app.page_id.clone();
    let mut seed = 0x9e37_79b9_u32;
    for _ in 0..count {
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            f64::from(seed) / f64::from(u32::MAX)
        };
        let patch = json!({
            "name": format!("{:x}", (next() * 1e12) as u64),
            "x": next() * 9e3,
            "y": next() * 9e3,
            "width": next() * 90.0 + 1.0,
            "height": next() * 90.0 + 1.0,
        });
        let patch = decode_node_patch(&patch.to_string()).expect("a patch");
        let graph = app.document.graph_mut();
        let _ = graph.create_node("RECTANGLE", &page, &patch);
    }
}

/// How many layers the first page of the file has.
fn layers_in(path: &Path) -> usize {
    let document = Document::open(&path.to_string_lossy()).expect("a whole file");
    let page = document.first_page().expect("a page");
    document.graph().get_children(&page).len()
}

fn on_page() -> usize {
    let app = headless_app().expect("app");
    let app = app.borrow();
    app.document.graph().get_children(&app.page_id).len()
}

fn unsaved() -> bool {
    let app = headless_app().expect("app");
    let app = app.borrow();
    app.has_unsaved_changes()
}

fn is_saving() -> bool {
    let app = headless_app().expect("app");
    shell().borrow().is_saving(&app)
}

/// An agent's save is made and written beside the window, once, and answered when it is on the disk. What another
/// agent changes meanwhile is not in it, and stays to be saved.
fn a_save_does_not_hold_the_window() {
    let _net = recorded();
    let desk = Desk::open("save");
    crowd(6_000);
    let count = on_page();
    let path = desk.folder.join("Big.fig");
    let saves = json!({ "action": "save", "path": path });
    let frame = json!({ "jsx": "<Frame w={10} h={10} />" });
    let save = desk.tool("a", "document", &saves);
    let own = desk.tool("a", "render", &frame);
    desk.until("the window waited for the file", || {
        assert!(save.try_recv().is_err(), "the window waited for the file");
        is_saving()
    });
    assert_eq!(desk.answers(&desk.tool("b", "render", &frame))["ok"], true);
    let reply = desk.answers(&save);
    assert_eq!(reply["result"]["saved"], true, "{reply}");
    assert_eq!(layers_in(&path), count, "one moment, written once");
    assert_eq!(desk.answers(&own)["ok"], true, "after its save");
    assert_eq!(on_page(), count + 2);
    assert!(unsaved(), "what came meanwhile is not lost");

    let save = desk.tool("b", "document", &json!({ "action": "save" }));
    assert_eq!(desk.answers(&save)["ok"], true);
    assert_eq!(layers_in(&path), count + 2);
    assert!(!unsaved());
}

/// The agent hears of a file that could not be written, and nothing counts as saved.
fn a_save_that_fails_is_told() {
    let _net = recorded();
    let desk = Desk::open("fails");
    let made = desk.tool("a", "render", &json!({ "jsx": "<Frame w={10} h={10} />" }));
    assert_eq!(desk.answers(&made)["ok"], true);
    // Its folder is a file.
    let path = desk.folder.join("board.pen").join("Work.fig");
    let save = desk.tool("a", "document", &json!({ "action": "save", "path": path }));
    let reply = desk.answers(&save);
    assert!(
        reply["ok"] == false && !error_of(&reply).is_empty(),
        "{reply}"
    );
    assert!(unsaved());
    let path = desk.folder.join("board.pen").join("New.fig");
    let new = desk.tool("a", "document", &json!({ "action": "new", "path": path }));
    let reply = desk.answers(&new);
    assert!(
        reply["ok"] == false && !error_of(&reply).is_empty(),
        "{reply}"
    );
}

/// A document that closes with its changes closes once they are written, those made meanwhile too.
fn a_close_waits_for_its_file() {
    let _net = recorded();
    let desk = Desk::open("close");
    let path = desk.folder.join("New.fig");
    let new = desk.tool("a", "document", &json!({ "action": "new", "path": path }));
    let reply = desk.answers(&new);
    assert_eq!(reply["result"]["created"], true, "{reply}");
    assert!(path.exists() && !unsaved());
    let id = reply["result"]["target"]["documentId"].clone();
    crowd(6_000);
    let made = desk.tool("a", "render", &json!({ "jsx": "<Frame w={10} h={10} />" }));
    assert_eq!(desk.answers(&made)["ok"], true);
    let count = on_page();
    let tabs = || shell().borrow().workspace.borrow().document_tabs().len();
    let open = tabs();
    let close = json!({ "action": "close", "unsaved": "save", "document_id": id });
    let close = desk.tool("a", "document", &close);
    desk.until("the window waited for the file", || {
        assert!(close.try_recv().is_err(), "the window waited for the file");
        is_saving()
    });
    // The person draws while the file is being made.
    let app = headless_app().expect("app");
    let drawn = app.borrow_mut().add_rectangle(0.0, 0.0, 10.0, 10.0);
    drawn.expect("a rectangle");
    drop(app);
    let reply = desk.answers(&close);
    assert_eq!(reply["result"]["closed"], true, "{reply}");
    assert_eq!(tabs(), open - 1);
    assert_eq!(
        layers_in(&path),
        count + 1,
        "with what came during the save"
    );
}

// -- two agents, the documentation and a long text, through the whole app ------------------------------

impl Desk {
    /// Undo or redo of the agent `session`: whether it did anything.
    fn steps(&self, session: &str, command: &str) -> bool {
        let agent = json!({ "session": session, "kind": "mcp", "client": "a-client" });
        let reply = self.answers(&self.send(command, &json!({ "agent": agent })));
        assert_eq!(reply["ok"], true, "{reply}");
        reply["result"]["applied"] == true
    }

    /// What `tool` answers the agent "a".
    fn result(&self, tool: &str, args: &Value) -> Value {
        let mut reply = self.answers(&self.tool("a", tool, args));
        assert_eq!(reply["ok"], true, "{tool} {args}: {reply}");
        reply["result"].take()
    }
}

/// The names of the layers on the page in front, or in a file.
fn names(document: &Document, page: &JsString) -> Vec<String> {
    let graph = document.graph();
    let layers = graph.get_children(page);
    layers
        .iter()
        .filter_map(|id| graph.node(id)?.name.value().map(ToString::to_string))
        .collect()
}

/// Two agents work at once and each takes back its own work, whichever call came first; the file holds the rest.
fn two_agents_take_back_their_own_work() {
    let _net = recorded();
    let desk = Desk::open("two");
    let frame = |name: &str, x: i32| json!({ "jsx": format!("<Frame name=\"{name}\" w={{50}} h={{50}} />"), "x": x, "y": 300 });
    let there = || {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let mut names = names(&app.document, &app.page_id);
        names.sort();
        names
    };
    // The calls of both are waiting together.
    let calls: Vec<Reply> = [
        ("a", "A1", 0),
        ("b", "B1", 100),
        ("a", "A2", 200),
        ("b", "B2", 300),
    ]
    .into_iter()
    .map(|(session, name, x)| desk.tool(session, "render", &frame(name, x)))
    .collect();
    for call in &calls {
        assert_eq!(desk.answers(call)["ok"], true);
    }
    assert_eq!(there(), ["A1", "A2", "B1", "B2", "Title"]);
    assert!(desk.steps("a", "undo"));
    assert_eq!(
        there(),
        ["A1", "B1", "B2", "Title"],
        "not the last step, but its own last"
    );
    assert!(desk.steps("a", "undo"));
    assert!(!desk.steps("a", "undo"), "nothing of its own is left");
    assert_eq!(there(), ["B1", "B2", "Title"]);
    assert!(desk.steps("b", "undo"));
    assert!(desk.steps("a", "redo"));
    assert_eq!(there(), ["A1", "B1", "Title"]);
    assert!(desk.steps("b", "redo"));
    assert!(!desk.steps("b", "redo"));
    let path = desk.folder.join("Two.fig");
    desk.result("document", &json!({ "action": "save", "path": path }));
    let file = Document::open(&path.to_string_lossy()).expect("a whole file");
    let page = file.first_page().expect("a page");
    let mut saved = names(&file, &page);
    saved.sort();
    assert_eq!(saved, ["A1", "B1", "B2", "Title"]);
}

/// Each example of the authoring reference becomes layers in the window, with its variables and modes, and all of it
/// comes back from the file.
fn the_examples_of_the_documentation_come_back_from_their_file() {
    static NEXT: AtomicU8 = AtomicU8::new(1);
    // `main.rs` gives the app a random source before it opens a document.
    scene_graph::scene::uuid::use_random_uuids(|| {
        [NEXT.fetch_add(1, atomic::Ordering::Relaxed); 16]
    });
    let _net = recorded();
    let desk = Desk::open("reference");
    // Its own, so that it may close it.
    desk.result("document", &json!({ "action": "new" }));
    // "Create the named variables before running a variable-bound example."
    for (collection, values) in [
        ("Space", &[("Space/small", 8), ("Space/medium", 16)][..]),
        (
            "Type",
            &[
                ("Type/body", 12),
                ("Type/body-leading", 18),
                ("Type/body-tracking", 1),
            ][..],
        ),
    ] {
        let made = desk.result(
            "variables",
            &json!({ "action": "create_collection", "name": collection }),
        );
        for (name, value) in values {
            desk.result(
                "variables",
                &json!({ "action": "create", "name": name, "type": "FLOAT",
                "collection_id": made["id"], "value": value.to_string() }),
            );
        }
    }
    let examples = reference::blocks();
    assert!(examples.len() >= 6, "{}", examples.len());
    let drawn: Vec<Value> = examples
        .iter()
        .enumerate()
        .map(|(at, jsx)| {
            let made = desk.result(
                "render",
                &json!({ "jsx": jsx, "x": 0, "y": 1000 * (at + 1) }),
            );
            assert!(made["id"].is_string(), "{made}\nin: {jsx}");
            made["id"].clone()
        })
        .collect();
    let looks = || {
        let layers: Vec<Value> = drawn
            .iter()
            .map(|id| {
                let node = desk.result("get_node", &json!({ "id": id }));
                let code = desk.result("get_code", &json!({ "format": "jsx", "id": id }));
                json!([node, code["jsx"]])
            })
            .collect();
        let variables = desk.result("variables", &json!({ "action": "list" }));
        let collections = desk.result("variables", &json!({ "action": "list_collections" }));
        json!([layers, variables, collections])
    };
    let before = looks();
    let text = before.to_string();
    for part in [
        "Theme",
        "Light",
        "Dark",
        "Surface",
        "Ink",
        "mode={dark}",
        "Space/small",
        "boundVariables",
    ] {
        assert!(text.contains(part), "no {part} in {text}");
    }
    let path = desk.folder.join("Reference.fig");
    desk.result("document", &json!({ "action": "save", "path": path }));
    desk.result("document", &json!({ "action": "close" }));
    desk.result("document", &json!({ "action": "open", "path": path }));
    same("", &before, &looks());
}

/// What a `.fig` file says of a layer, a variable and a mode that said nothing about it.
const SAID_BY_THE_FILE: [&str; 3] = ["layoutDirection", "scopes", "sortPosition"];
/// The same in the JSX of a text.
const FEATURES: &str = " fontFeatures={{ liga: true, calt: true }}";

/// Fails at the first difference. A `.fig` file holds its numbers in 32 bits, so that is how they are compared.
fn same(at: &str, before: &Value, after: &Value) {
    match (before, after) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in a {
                let found = b.get(key).unwrap_or(&Value::Null);
                same(&format!("{at}.{key}"), value, found);
            }
            let new = b
                .keys()
                .find(|key| !a.contains_key(*key) && !SAID_BY_THE_FILE.contains(&key.as_str()));
            assert_eq!(new, None, "{at} says more: {after}");
        }
        (Value::String(a), Value::String(b)) => {
            assert_eq!(*a, b.replace(FEATURES, ""), "{at}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{at}: {before} then {after}");
            for (place, (a, b)) in a.iter().zip(b).enumerate() {
                same(&format!("{at}[{place}]"), a, b);
            }
        }
        (Value::Number(a), Value::Number(b)) => {
            #[expect(clippy::cast_possible_truncation, reason = "as the file does")]
            let bits =
                |number: &serde_json::Number| number.as_f64().map(|one| (one as f32).to_bits());
            assert_eq!(bits(a), bits(b), "{at}: {a} then {b}");
        }
        _ => assert_eq!(before, after, "{at}"),
    }
}

/// A captured page that cannot be read is told, to the agent and in the browser's panel, and not as imported.
fn a_page_that_cannot_be_read_is_told() {
    let _net = recorded();
    let desk = Desk::open("captured");
    let count = layers();
    let window = headless_window().expect("window");
    let imports = || {
        window.global::<U7>().invoke_import_page();
        let panel = window.global::<U7>();
        (panel.get_notice_tone(), panel.get_notice_text().to_string())
    };
    let unreadable = "<!--(pairdraw-web-capture)?(/pairdraw-web-capture)-->".to_owned();
    for (html, why) in [
        (
            unreadable,
            "The copied web capture could not be read. Capture the page again.",
        ),
        (
            captured(2, 2),
            "The copied web capture is from a newer capture extension. Update Pairdraw to paste it.",
        ),
    ] {
        shows(html);
        let reply = desk.answers(&desk.tool("a", "browser", &json!({ "action": "element" })));
        assert_eq!(error_of(&reply), why, "{reply}");
        assert_eq!(imports(), (2, why.to_owned()));
        assert_eq!(layers(), count);
    }
    shows(captured(2, 1));
    assert_eq!(imports(), (0, String::new()));
    assert_eq!(layers(), count + 2);
}

/// As deep as a capture may be, it comes in whole.
fn a_page_as_deep_as_a_capture_holds_comes_in() {
    let _net = recorded();
    let desk = Desk::open("whole");
    let count = layers();
    shows(capture_of(257, 1, "absolute"));
    let reply = desk.answers(&desk.tool("a", "browser", &json!({ "action": "element" })));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(layers(), count + 257);
    // Deeper elements are left out, and the person hears of it.
    shows(capture_of(258, 1, "absolute"));
    let window = headless_window().expect("window");
    let panel = window.global::<U7>();
    panel.invoke_import_page();
    let left_out = "The page was too large to capture whole, so part of it was left out.";
    assert_eq!(panel.get_notice_text(), left_out);
    assert_eq!(panel.get_notice_tone(), 1);
    assert_eq!(layers(), count + 514);
    // The layout has a limit of its own, and says so.
    shows(captured(257, 1));
    let reply = desk.answers(&desk.tool("a", "browser", &json!({ "action": "element" })));
    let why = "Layers nest more than 128 auto-layout frames deep";
    assert!(error_of(&reply).contains(why), "{reply}");
    assert_eq!(layers(), count + 514);
}

const WINDOW: &str = "window";

#[test]
fn calls_of_agents() {
    let scenes: [(&str, fn()); 23] = [
        ("silent", a_silent_network_does_not_hold_the_window),
        ("font", a_call_waits_for_its_font_and_keeps_its_place),
        ("twice", a_call_is_not_done_twice_for_a_font_of_the_document),
        ("dialog", calls_are_answered_while_a_dialog_is_open),
        ("holding", a_dialog_that_holds_its_thread_holds_no_call),
        ("keyring", a_locked_keyring_does_not_hold_the_window),
        ("vectorize", a_locked_keyring_does_not_hold_the_person),
        ("photos", a_locked_keyring_does_not_hold_the_photo_picker),
        ("order", a_picture_is_ordered_once_and_holds_no_window),
        ("row", a_row_of_many_layers_is_laid_out_once),
        ("scripts", no_script_of_an_agent_ends_or_holds_the_app),
        ("deep", a_design_nested_too_deep_is_refused),
        ("fails", a_call_that_fails_leaves_the_document_as_it_was),
        ("levels", no_tool_nests_layers_deeper_than_400),
        ("captured", a_page_that_cannot_be_read_is_told),
        ("whole", a_page_as_deep_as_a_capture_holds_comes_in),
        ("long", a_long_script_does_not_hold_the_window),
        ("picture", a_picture_is_not_fetched_from_this_computer),
        ("write", a_save_does_not_hold_the_window),
        ("write fails", a_save_that_fails_is_told),
        ("write, close", a_close_waits_for_its_file),
        ("two agents", two_agents_take_back_their_own_work),
        (
            "reference",
            the_examples_of_the_documentation_come_back_from_their_file,
        ),
    ];
    let only = std::env::var("CALLS_ONLY").unwrap_or_default();
    let window = std::thread::Builder::new()
        .name(WINDOW.to_owned())
        .stack_size(STACK)
        .spawn(move || {
            pairdraw_mcp_host::configure_product_fonts().expect("fonts");
            scenes
                .iter()
                .filter(|(name, _)| name.contains(&only))
                .filter(|(_, scene)| std::panic::catch_unwind(scene).is_err())
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
        });
    let failed = window.expect("a thread").join().expect("the window lives");
    assert!(failed.is_empty(), "failed: {failed:#?}");
}
