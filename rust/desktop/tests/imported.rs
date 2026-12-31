//! Files of other formats that open as a design: draw.io diagrams, HTML pages and Mermaid flowcharts. They are read
//! beside the window, and nothing the person or an agent does writes them.

use std::cell::RefCell;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use i_slint_backend_testing::mock_elapsed_time;
use pairdraw_desktop::services::RecoveryStoreHandle;
use pairdraw_desktop::shell::{FilePicker, QueuedFilePicker, Shell};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    AlertUi, App, headless_app, headless_shell, headless_window, open_headless_session, web_fonts,
};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, Model as _};
use ui_theme::theme::AppTheme;

const DIAGRAM: &str = include_str!("../../parity/fixtures/order-flow.drawio");
const PAGE: &str = "<!doctype html><html><body style=\"margin:0\"><div id=\"card\" style=\"width:240px;height:120px;background:#dfe6ee\"><p>Hello page</p></div></body></html>";
const CHART: &str =
    "---\ntitle: Orders\n---\nflowchart TD\n  a[Hello chart] --> b{Paid?}\n  b -->|yes| c[Done]\n";
const XHTML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><html xmlns=\"http://www.w3.org/1999/xhtml\"><body><div style=\"width:240px;height:120px;background:#dfe6ee\"><p>Hello page</p></div></body></html>";

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

fn with<T>(run: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    run(&mut app)
}

/// A window with its own folder, recovery folder and settings.
fn start(name: &str) -> PathBuf {
    start_with(name, LocalStorage::memory())
}

fn start_with(name: &str, storage: LocalStorage) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("pairdraw-imported-{}", std::process::id()))
        .join(name);
    std::fs::create_dir_all(&dir).expect("dir");
    open_headless_session(None, 1280.0, 900.0, AppTheme::Dark, storage).expect("session");
    shell().borrow().workspace.borrow_mut().recovery_store =
        RecoveryStoreHandle::with_dir(dir.join("recovery"));
    dir
}

fn write(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write");
    path.to_string_lossy().into_owned()
}

/// Turns the event loop once.
fn turn() {
    slint::quit_event_loop().expect("an event loop");
    slint::run_event_loop_until_quit().expect("the event loop turns");
    web_fonts::deliver();
    mock_elapsed_time(Duration::from_millis(50));
    std::thread::sleep(Duration::from_millis(2));
}

fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(60), "{what}");
        turn();
    }
}

fn is_loading() -> bool {
    let shell = shell();
    let shell = shell.borrow();
    let workspace = shell.workspace.borrow();
    workspace.is_loading(workspace.registry.active_tab_id())
}

fn read_it() {
    until("the file is read", || !is_loading());
}

fn front_path() -> Option<String> {
    let shell = shell();
    let shell = shell.borrow();
    shell
        .workspace
        .borrow()
        .active_app()
        .and_then(|app| app.borrow().path.clone())
}

fn tabs() -> Vec<String> {
    let shell = shell();
    let shell = shell.borrow();
    let tabs = shell.workspace.borrow().document_tabs();
    tabs.into_iter().map(|(_, name, _)| name).collect()
}

fn toasts() -> Vec<String> {
    let window = headless_window().expect("window");
    window
        .get_toasts()
        .iter()
        .map(|toast| toast.message.to_string())
        .collect()
}

fn layer_names() -> Vec<String> {
    with(|app| {
        let graph = app.document.graph();
        graph
            .nodes()
            .filter_map(|node| node.name.value().map(|name| name.spelled()))
            .collect()
    })
}

fn has_text(text: &str) -> bool {
    with(|app| {
        let graph = app.document.graph();
        graph
            .nodes()
            .any(|node| node.text.value().is_some_and(|own| own.spelled() == text))
    })
}

fn draw() {
    with(|app| app.add_rectangle(300.0, 300.0, 40.0, 40.0)).expect("a rectangle");
}

fn picks(open: &[&str], save: &[&str]) {
    let mut picker = QueuedFilePicker::default();
    picker
        .open_queue
        .extend(open.iter().map(ToString::to_string));
    picker
        .save_queue
        .extend(save.iter().map(ToString::to_string));
    shell().borrow_mut().file_picker = Box::new(picker);
}

fn command(id: &str) {
    assert!(shell().borrow_mut().dispatch(id), "{id}");
    for _ in 0..3 {
        turn();
    }
}

fn recent() -> Vec<String> {
    let shell = shell();
    let shell = shell.borrow();
    let recent = shell.workspace.borrow().recent_documents();
    recent
        .iter()
        .filter_map(|document| document.path().map(str::to_owned))
        .collect()
}

type Names = Rc<RefCell<Vec<(String, Option<PathBuf>)>>>;

/// Keeps what the save dialog is asked with.
struct AskedNames(Names);

impl FilePicker for AskedNames {
    fn pick_open(&mut self) -> Option<String> {
        None
    }
    fn pick_save(&mut self, _name: &str) -> Option<String> {
        None
    }
    fn pick_save_document(&mut self, name: &str, folder: Option<&Path>) -> Option<String> {
        let folder = folder.map(Path::to_path_buf);
        self.0.borrow_mut().push((name.to_owned(), folder));
        None
    }
}

// -- an agent -------------------------------------------------------------------------------------

struct Server(u16, String);

impl Server {
    fn start(dir: &Path) -> Self {
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a port")
            .port();
        let window = shell();
        let mut shell = window.borrow_mut();
        let mcp = &mut shell.services_ui.mcp;
        mcp.port_override = Some(port);
        mcp.socket_override = Some(dir.join("mcp.sock"));
        mcp.discovery_override = Some(dir.join("mcp.json"));
        mcp.with_tcp = true;
        shell.start_local_mcp_server().expect("the server");
        let mcp = &shell.services_ui.mcp;
        let token = mcp.server.as_ref().and_then(|one| one.auth_token.clone());
        Self(port, token.expect("a token"))
    }

    fn send(&self, command: &str, args: &Value) -> Receiver<Value> {
        let (port, token) = (self.0, self.1.clone());
        let body = json!({ "command": command, "args": args }).to_string();
        let (sender, reply) = channel();
        std::thread::spawn(move || {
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
            let _ = sender.send(serde_json::from_str(body).expect("JSON"));
        });
        reply
    }

    fn ask(&self, command: &str, args: &Value) -> Value {
        let reply = self.send(command, args);
        let started = Instant::now();
        loop {
            turn();
            if let Ok(reply) = reply.try_recv() {
                return reply;
            }
            assert!(started.elapsed() < Duration::from_secs(60), "{command}");
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        shell().borrow_mut().stop_local_mcp_server();
    }
}

fn error_of(reply: &Value) -> String {
    reply["error"].as_str().unwrap_or_default().to_owned()
}

// -- the scenes -----------------------------------------------------------------------------------

/// Every ending opens from File > Open in a tab of its own, which waits while another thread reads.
fn every_ending_opens_in_a_tab_of_its_own() {
    let dir = start("open");
    let files = [
        ("Flow.drawio", DIAGRAM),
        ("Flow two.dio", DIAGRAM),
        ("Page.html", PAGE),
        ("Page two.HTM", PAGE),
        ("Page three.xhtml", XHTML),
        ("Chart.mmd", CHART),
        ("Chart two.MERMAID", CHART),
    ];
    for (count, (name, text)) in files.into_iter().enumerate() {
        let path = write(&dir, name, text);
        picks(&[&path], &[]);
        assert!(shell().borrow_mut().dispatch("open"));
        until("the tab is there", || tabs().len() == count + 1);
        read_it();
        assert_eq!(front_path().as_ref(), Some(&path), "{:?}", toasts());
        assert_eq!(tabs().last().map(String::as_str), name.split('.').next());
        for word in ["Hello page", "Hello chart"] {
            let holds = text.contains(word);
            assert_eq!(has_text(word), holds, "{name}: {:?}", layer_names());
        }
        assert!(with(|app| app.document.graph().nodes().len() > 3));
        assert!(!with(|app| app.has_unsaved_changes()), "{name}");
        assert_eq!(recent().first(), Some(&path));
        // Opened again, its tab comes forward.
        shell().borrow_mut().open_path(&path);
        assert_eq!(tabs().len(), count + 1);
    }
}

/// The window goes on while the file is read: the call that opens it comes back before.
fn the_file_is_read_beside_the_window() {
    let dir = start("beside");
    let row = "<div style=\"width:9px;height:9px;background:red\"></div>";
    let path = write(&dir, "Long.html", &row.repeat(2000));
    shell().borrow_mut().open_file(Path::new(&path));
    assert!(is_loading(), "read on the window's thread");
    assert_eq!(tabs(), ["Long"]);
    read_it();
    assert!(with(|app| app.document.graph().nodes().len() > 2000));

    // Closed before it is read, nothing comes back.
    let other = write(&dir, "Other.html", PAGE);
    shell().borrow_mut().open_file(Path::new(&other));
    let tab = shell()
        .borrow()
        .workspace
        .borrow()
        .registry
        .active_tab_id()
        .to_owned();
    shell().borrow_mut().close_tab(&tab);
    for _ in 0..40 {
        turn();
    }
    assert_eq!(tabs(), ["Long"]);
}

/// Edited and saved, the original is what it was, and the design has a file of its own.
fn the_original_is_never_written() {
    let dir = start("original");
    for (name, text, saved) in [
        ("Flow.drawio", DIAGRAM, "Flow.fig"),
        ("Page.html", PAGE, "Page.fig"),
        ("Page two.html", PAGE, "Page two.pen"),
        ("Chart.mmd", CHART, "Chart.fig"),
    ] {
        let path = write(&dir, name, text);
        shell().borrow_mut().open_path(&path);
        read_it();
        draw();
        // Autosave has nothing to write to, however long and whatever the window does.
        shell().borrow_mut().advance_services_clock(120_000);
        shell().borrow_mut().window_blur();
        shell().borrow_mut().flush_all_autosaves();
        assert_eq!(std::fs::read_to_string(&path).expect("read"), text);
        assert!(with(|app| app.has_unsaved_changes()));

        // The original named in the dialog is refused.
        picks(&[], &[&path]);
        command("save");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), text);
        assert!(with(|app| app.has_unsaved_changes()));

        let target = dir.join(saved).to_string_lossy().into_owned();
        picks(&[], &[&target]);
        command("save");
        assert_eq!(front_path().as_ref(), Some(&target), "{:?}", toasts());
        assert!(!with(|app| app.has_unsaved_changes()));
        // From here on it is a design like any other.
        draw();
        shell().borrow_mut().advance_services_clock(120_000);
        assert!(!with(|app| app.has_unsaved_changes()));
        assert_eq!(std::fs::read_to_string(&path).expect("read"), text);
        assert!(!recent().is_empty());
    }
}

/// Save offers a `.fig` of the same name in the folder of the original.
fn save_offers_a_name_beside_the_original() {
    let dir = start("names");
    for (name, text, offered) in [
        ("Flow.drawio", DIAGRAM, "Flow.fig"),
        ("Page.v2.html", PAGE, "Page.v2.fig"),
        ("Chart.mermaid", CHART, "Chart.fig"),
    ] {
        let path = write(&dir, name, text);
        shell().borrow_mut().open_path(&path);
        read_it();
        let asked = Rc::default();
        shell().borrow_mut().file_picker = Box::new(AskedNames(Rc::clone(&asked)));
        command("save");
        assert_eq!(*asked.borrow(), [(offered.to_owned(), Some(dir.clone()))]);
    }
}

/// A file that holds nothing, one of another kind under this name, and a page nested deeper than the app draws.
fn a_broken_file_says_so() {
    let dir = start("broken");
    let deep = 2_000;
    let nested = format!(
        "{}x{}",
        "<div style=\"padding:1px\">".repeat(deep),
        "</div>".repeat(deep)
    );
    let files = [
        ("Empty.html", ""),
        ("Empty.drawio", ""),
        ("Half.drawio", &DIAGRAM[..DIAGRAM.len() / 2]),
        ("Words.dio", "no diagram"),
        ("Hidden.html", "<!-- nothing --><script>let a</script>"),
        ("Nested.html", &nested),
        ("Empty.mmd", ""),
        ("Words.mermaid", "no diagram"),
        ("Sequence.mmd", "sequenceDiagram\n  A->>B: hello"),
        ("Half.mmd", "flowchart TD\n  a[never closed"),
    ];
    for (name, text) in files {
        let path = write(&dir, name, text);
        let started = Instant::now();
        shell().borrow_mut().open_path(&path);
        read_it();
        println!("took {:?}", started.elapsed());
        assert_eq!(tabs(), Vec::<String>::new(), "{name}");
        let told = toasts();
        let told = told.last().expect("a message");
        assert!(told.contains(name), "{name}: {told}");
        assert!(!told.contains(": Error: "), "{told}");
        assert!(recent().is_empty());
    }
}

/// Shapes in shapes past what the window has room for are refused; elements in elements that hold nothing do no harm.
fn a_deep_diagram_does_not_end_the_app() {
    let dir = start("deep");
    let deep = 1_000;
    let cells: String = (0..deep)
        .map(|at| {
            let parent = if at == 0 { "1".to_owned() } else { format!("c{}", at - 1) };
            format!("<mxCell id=\"c{at}\" value=\"a\" style=\"swimlane;container=1\" vertex=\"1\" parent=\"{parent}\"><mxGeometry width=\"9\" height=\"9\" as=\"geometry\"/></mxCell>")
        })
        .collect();
    let groups = format!(
        "<mxfile><diagram name=\"a\" id=\"a\"><mxGraphModel><root><mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/>{cells}</root></mxGraphModel></diagram></mxfile>"
    );
    let elements = format!(
        "{}{}",
        "<mxfile>".repeat(20_000),
        "</mxfile>".repeat(20_000)
    );
    let path = write(&dir, "Groups.drawio", &groups);
    shell().borrow_mut().open_path(&path);
    read_it();
    assert_eq!(tabs(), Vec::<String>::new());
    let told = toasts().join(" ");
    assert!(told.contains("nested 1000 deep"), "{told}");

    let path = write(&dir, "Elements.drawio", &elements);
    shell().borrow_mut().open_path(&path);
    read_it();
    assert_eq!(front_path(), Some(path), "{:?}", toasts());
}

/// A flowchart is read as the CLI reads it: its title names the page, and its nodes keep their labels.
fn a_flowchart_opens_with_its_title_and_labels() {
    let dir = start("mermaid");
    let path = write(&dir, "Flow.mmd", &format!("\u{feff}{CHART}"));
    shell().borrow_mut().open_file(Path::new(&path));
    assert!(is_loading(), "read on the window's thread");
    read_it();
    assert_eq!(front_path(), Some(path), "{:?}", toasts());
    assert!(
        has_text("Hello chart") && has_text("Done"),
        "{:?}",
        layer_names()
    );
    assert!(
        layer_names().contains(&"Orders".to_owned()),
        "{:?}",
        layer_names()
    );
}

/// The next start opens it again, from the file, and still does not write it.
fn it_comes_back_with_the_next_start() {
    let storage = LocalStorage::memory();
    let dir = start_with("session", storage.clone());
    shell().borrow_mut().restore_session();
    let path = write(&dir, "Page.html", PAGE);
    shell().borrow_mut().open_path(&path);
    read_it();
    shell().borrow_mut().request_quit();

    start_with("session", storage);
    assert_eq!(recent().as_slice(), std::slice::from_ref(&path));
    shell().borrow_mut().restore_session();
    until("the tab is back", || {
        front_path().as_ref() == Some(&path) && !is_loading()
    });
    assert!(has_text("Hello page"));
    draw();
    shell().borrow_mut().advance_services_clock(120_000);
    shell().borrow_mut().window_blur();
    assert_eq!(std::fs::read_to_string(&path).expect("read"), PAGE);
    assert!(with(|app| app.has_unsaved_changes()));
    // Closing asks, as nothing keeps the changes.
    let tab = shell()
        .borrow()
        .workspace
        .borrow()
        .registry
        .active_tab_id()
        .to_owned();
    shell().borrow_mut().close_tab(&tab);
    assert!(shell().borrow().unsaved_prompt_open());
}

/// What was not saved when the app ended is offered when the file is opened again.
fn unsaved_changes_come_back_after_a_crash() {
    let dir = start("crash");
    let path = write(&dir, "Page.html", PAGE);
    shell().borrow_mut().open_path(&path);
    read_it();
    draw();
    let drawn = with(|app| app.document.graph().nodes().len());
    shell().borrow_mut().flush_all_recovery_now();

    start("crash");
    shell().borrow_mut().open_path(&path);
    read_it();
    assert!(with(|app| app.document.graph().nodes().len()) < drawn);
    // Save cannot mean the original: it asks for a name.
    let target = dir.join("Page.fig").to_string_lossy().into_owned();
    picks(&[], &[&target]);
    let window = headless_window().expect("window");
    let question = window.global::<AlertUi>();
    assert!(question.get_open(), "the changes are offered");
    question.invoke_answer(0);
    until("it is saved", || front_path().as_ref() == Some(&target));
    assert_eq!(with(|app| app.document.graph().nodes().len()), drawn);
    assert_eq!(std::fs::read_to_string(&path).expect("read"), PAGE);
}

/// Another program may change or delete the original: the design stays as it is.
fn the_original_may_change_and_go() {
    let dir = start("changes");
    let path = write(&dir, "Page.html", PAGE);
    shell().borrow_mut().open_path(&path);
    read_it();
    std::fs::write(&path, "<p>Another page").expect("write");
    let tab = shell()
        .borrow()
        .workspace
        .borrow()
        .registry
        .active_tab_id()
        .to_owned();
    for _ in 0..200 {
        turn();
        shell().borrow_mut().tick_services(None);
    }
    shell().borrow_mut().check_outside_change(&tab, false);
    assert!(has_text("Hello page"));
    std::fs::remove_file(&path).expect("remove");
    for _ in 0..200 {
        turn();
        shell().borrow_mut().tick_services(None);
    }
    assert!(has_text("Hello page") && !with(|app| app.has_unsaved_changes()));
}

/// An agent opens one without holding the window, and saves it under a name of its own only.
fn an_agent_opens_and_saves_it_elsewhere() {
    let dir = start("agent");
    let server = Server::start(&dir);
    let path = write(&dir, "Page.html", PAGE);
    let broken = write(&dir, "Broken.drawio", "no diagram");
    let agent = json!({ "session": "a", "kind": "mcp", "client": "a-client" });

    let opened = server.ask("open_file", &json!({ "path": path, "agent": agent }));
    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(opened["result"]["target"]["path"], json!(path), "{opened}");
    assert!(has_text("Hello page"));
    let refused = error_of(&server.ask("open_file", &json!({ "path": broken, "agent": agent })));
    assert!(refused.contains("draw.io"), "{refused}");
    assert_eq!(tabs(), ["Page"]);

    draw();
    let saved = server.ask("save_file", &json!({ "agent": agent }));
    let wanted = dir.join("Page.fig").to_string_lossy().into_owned();
    // The web app names it with slashes on Windows too.
    let named = wanted.replace('\\', "/");
    assert!(error_of(&saved).contains(&named), "{saved}");
    let saved = server.ask("save_file", &json!({ "path": path, "agent": agent }));
    assert!(error_of(&saved).contains(&named), "{saved}");
    assert_eq!(std::fs::read_to_string(&path).expect("read"), PAGE);

    let saved = server.ask("save_file", &json!({ "path": wanted, "agent": agent }));
    assert_eq!(saved["ok"], true, "{saved}");
    assert!(Path::new(&wanted).exists());
    assert_eq!(front_path(), Some(wanted));
    assert_eq!(std::fs::read_to_string(&path).expect("read"), PAGE);

    // It owns what it opened, so it closes it without naming it.
    let closed = server.ask("close_file", &json!({ "agent": agent }));
    assert_eq!(closed["ok"], true, "{closed}");
}

#[test]
fn files_of_other_formats_open_and_are_never_written() {
    let scenes: [(&str, fn()); 11] = [
        ("open", every_ending_opens_in_a_tab_of_its_own),
        ("beside", the_file_is_read_beside_the_window),
        ("original", the_original_is_never_written),
        ("names", save_offers_a_name_beside_the_original),
        ("broken", a_broken_file_says_so),
        ("deep", a_deep_diagram_does_not_end_the_app),
        ("mermaid", a_flowchart_opens_with_its_title_and_labels),
        ("session", it_comes_back_with_the_next_start),
        ("crash", unsaved_changes_come_back_after_a_crash),
        ("changes", the_original_may_change_and_go),
        ("agent", an_agent_opens_and_saves_it_elsewhere),
    ];
    let only = std::env::var("IMPORTED_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, scene)| std::panic::catch_unwind(scene).is_err())
        .map(|(name, _)| *name)
        .collect();
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("pairdraw-imported-{}", std::process::id())),
    );
    assert!(failed.is_empty(), "failed: {failed:#?}");
}
