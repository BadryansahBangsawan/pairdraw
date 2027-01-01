//! Main-thread integration test driving the real `wry` `WKWebView` built-in browser window
//! (`WryBrowserWebview`) against a local HTTP page server, verifying URL policy refusal, page
//! load reporting, `read_outline`, `read_element`, `capture_page`, and real `screenshot_to_canvas`
//! pixel content placed onto the document via `DesktopMcpBridge` (`harness = false` so AppKit
//! runs on the macOS main thread).

use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use app_browser::webview::ScriptRequest;
use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::shell::windows::tick_services;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{headless_shell, headless_window, open_headless_session};
use pairdraw_mcp_server::ToolCallRequest;
use serde_json::json;
use slint::ComponentHandle as _;
use ui_theme::theme::AppTheme;

const TEST_PAGE: &str = r#"<!doctype html>
<html>
<head>
  <title>Wry Local Test</title>
  <style>
    html, body { margin: 0; padding: 0; background: #1e88e5; color: #ffffff; font-family: sans-serif; }
    h1 { margin: 24px; font-size: 32px; }
    button { margin: 0 24px; padding: 8px 16px; }
  </style>
</head>
<body>
  <h1 id="heading">Hello Pairdraw</h1>
  <button id="go">Action</button>
  <script>
    // A key on the button stands for a person who clicks the heading.
    document.getElementById('go').addEventListener('keydown', (event) => {
      // The page has its hands full and answers nobody.
      if (event.key === 'b') setTimeout(() => { for (const end = Date.now() + 3000; Date.now() < end; ) {} }, 100)
      // Its first question for a style takes long: the capture of an element.
      if (event.key === 'd') {
        const style = window.getComputedStyle
        window.getComputedStyle = (...of) => {
          window.getComputedStyle = style
          for (const end = Date.now() + 2500; Date.now() < end; ) {}
          return style.call(window, ...of)
        }
      }
      if (event.key !== 'c' && event.key !== 'd') return
      const box = document.getElementById('heading').getBoundingClientRect()
      window.dispatchEvent(new MouseEvent('click', { clientX: box.x + 8, clientY: box.y + 8, cancelable: true }))
    })
  </script>
</body>
</html>"#;

/// A page that has no title yet when it is loaded, and is busy then.
const UNTITLED_PAGE: &str = r#"<!doctype html>
<html><body><p>Untitled</p><script>
  addEventListener('load', () => setTimeout(() => {
    for (const end = Date.now() + 3000; Date.now() < end; ) {}
    document.title = 'Late'
  }))
</script></body></html>"#;

fn start_server() -> (String, Arc<AtomicBool>, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local page server");
    let addr = listener.local_addr().expect("local addr");
    listener.set_nonblocking(true).expect("nonblocking");
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        let mut unanswered = Vec::new();
        while !stop_flag.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    // Windows and macOS hand the listener's non-blocking mode on: a read before the request arrives would
                    // find nothing and answer at once, also for the slow page.
                    stream.set_nonblocking(false).expect("blocking");
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let mut buf = [0u8; 1024];
                    let _ = stream.read(&mut buf);
                    if buf.starts_with(b"GET /never") {
                        unanswered.push(stream);
                        continue;
                    }
                    if buf.starts_with(b"GET /slow") {
                        std::thread::sleep(Duration::from_millis(1500));
                    }
                    let page = if buf.starts_with(b"GET /untitled") {
                        UNTITLED_PAGE
                    } else {
                        TEST_PAGE
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                        page.len()
                    );
                    let _ = stream.write_all(resp.as_bytes());
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    (format!("http://127.0.0.1:{}/", addr.port()), stop, handle)
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn run_test() {
    let (url, stop, thread) = start_server();
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");

    // Blocked scheme refusal.
    shell
        .borrow_mut()
        .browser_submit_address("file:///etc/passwd");
    assert!(!shell.borrow().browser_hub().state.borrow().open);

    // Real WKWebView window open against local HTTP server.
    shell.borrow_mut().browser_submit_address(&url);
    assert!(shell.borrow().browser_hub().state.borrow().open);

    // Pump run loop until page load finishes.
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        shell.borrow_mut().browser_pump();
        let st = shell.borrow().browser_hub().state.borrow().clone();
        if !st.loading && st.title == "Wry Local Test" {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "WKWebView did not finish loading local page; state={st:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    // Exercise MCP `browser` actions against the real WKWebView.
    let mut bridge = DesktopMcpBridge::default();
    let read_outline = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "tool".to_owned(),
                args: json!({ "name": "browser", "args": { "action": "read_outline" } }),
                cancelled: Arc::new(AtomicBool::new(false)),
            },
        )
    };
    assert!(
        read_outline.ok,
        "read_outline failed: {:?}",
        read_outline.error
    );
    let outline_text = read_outline.result.unwrap().to_string();
    assert!(
        outline_text.contains("Hello Pairdraw"),
        "outline missing heading: {outline_text}"
    );

    let read_el = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "tool".to_owned(),
                args: json!({
                    "name": "browser",
                    "args": { "action": "read_element", "selector": "#heading" }
                }),
                cancelled: Arc::new(AtomicBool::new(false)),
            },
        )
    };
    assert!(read_el.ok, "read_element failed: {:?}", read_el.error);
    assert!(
        read_el
            .result
            .unwrap()
            .to_string()
            .contains("Hello Pairdraw")
    );

    let shot = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "tool".to_owned(),
                args: json!({
                    "name": "browser",
                    "args": { "action": "screenshot_to_canvas", "kind": "visible" }
                }),
                cancelled: Arc::new(AtomicBool::new(false)),
            },
        )
    };
    assert!(shot.ok, "screenshot_to_canvas failed: {:?}", shot.error);

    // Inspect actual stored PNG bytes from WKWebView: bottom-right corner must be the page's blue `#1e88e5`.
    let (w, h, r, g, b) = {
        let s = shell.borrow();
        let app_rc = s.workspace.borrow().active_app().expect("active app");
        let app = app_rc.borrow();
        let graph = app.document.graph();
        let png = graph
            .nodes()
            .find(|n| n.name.value().is_some_and(|name| name.spelled() == "View"))
            .and_then(|n| n.fills.value())
            .and_then(|fills| fills.first())
            .and_then(|f| f.image_hash.value())
            .and_then(|hash| graph.images.get(hash))
            .expect("View node with stored PNG bytes");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "not a PNG");
        let (_, rgba) = core_export::decode_raster(png).expect("decode captured PNG");
        let px = ((rgba.height - 2) * rgba.width + (rgba.width - 2)) as usize * 4;
        (
            rgba.width,
            rgba.height,
            rgba.data[px],
            rgba.data[px + 1],
            rgba.data[px + 2],
        )
    };
    assert!(
        w >= 500 && h >= 400,
        "unexpected WKWebView shot size: {w}x{h}"
    );
    assert!(
        r < 80 && g > 100 && b > 180,
        "expected blue #1e88e5 background pixel, got rgb({r},{g},{b})"
    );

    the_person_picks_an_element(&shell);
    a_busy_page_does_not_hold_the_window(&shell);
    a_busy_page_does_not_hold_the_person(&shell);
    a_snapshot_waits_for_its_page(&shell, &url);
    a_page_without_a_title_does_not_hold_the_window(&shell, &url);
    a_refused_page_is_said(&shell);

    let _ = shell.borrow().browser_hub().close();
    stop.store(true, Ordering::Release);
    let _ = thread.join();
    println!("test browser_wry_real_webview ... ok ({w}x{h}, rgb=({r},{g},{b}))");
}

/// One turn of the app: its page, its timers, its event loop and the agents' calls.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn turn() {
    tick_services(Instant::now());
    slint::quit_event_loop().expect("an event loop");
    slint::run_event_loop_until_quit().expect("the event loop turns");
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
    std::thread::sleep(Duration::from_millis(10));
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn turn_until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(20), "{what}");
        turn();
    }
}

/// Import element, an element's picture and an agent's call wait for the person's click. The click comes through the
/// app's event loop, so none of them may hold the window until then.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn the_person_picks_an_element(shell: &Rc<RefCell<Shell>>) {
    let page = shell.borrow().browser_hub().webview();
    let waits_for_click = || {
        page.evaluate(&ScriptRequest::ReadElement {
            selector: "[data-pairdraw-pick]".to_owned(),
        })
        .is_ok_and(|element| element.to_string().contains("div"))
    };
    let click = || {
        turn_until("the page lets the person pick", waits_for_click);
        press_in_page(shell, "c");
    };
    let layers = || {
        let app = pairdraw_desktop::headless_app().expect("app");
        app.borrow().document.graph().nodes().len()
    };
    let window = headless_window().expect("window");
    let ui = window.global::<pairdraw_desktop::U7>();
    let presses: [(&str, &dyn Fn()); 2] = [
        ("Import element", &|| ui.invoke_import_element()),
        ("the picture", &|| ui.invoke_place_shot("element".into())),
    ];
    for (name, press) in presses {
        let before = layers();
        let started = Instant::now();
        press();
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{name} held the window for {:?}",
            started.elapsed()
        );
        click();
        turn_until(name, || layers() > before);
        assert!(!waits_for_click(), "{name}: the page is free again");
    }

    // Pressed twice, the person still picks once.
    let before = layers();
    ui.invoke_place_shot("element".into());
    ui.invoke_place_shot("element".into());
    click();
    turn_until("one picture", || layers() > before);
    let after = layers();
    (0..20).for_each(|_| turn());
    assert_eq!(layers(), after);
    assert!(!waits_for_click());

    let desk = AgentDesk::open(shell);
    let before = layers();
    let picture = desk.browser(json!({ "action": "screenshot_to_canvas", "kind": "element" }));
    turn_until("the page lets the person pick", waits_for_click);
    let documents = desk.send(&json!({ "command": "list_documents", "args": {} }));
    let mut listed = None;
    turn_until("another call is answered meanwhile", || {
        listed = documents.try_recv().ok();
        listed.is_some()
    });
    assert!(picture.try_recv().is_err(), "the person has not clicked");
    click();
    let mut placed = None;
    turn_until("the agent's picture", || {
        placed = picture.try_recv().ok();
        placed.is_some()
    });
    let placed = placed.unwrap_or_default();
    assert!(placed.contains(r#""ok":true"#), "{placed}");
    assert_eq!(
        layers(),
        before + 1,
        "one picture, though the call ran twice"
    );
    shell.borrow_mut().stop_local_mcp_server();
}

/// What an agent asks the page waits for the page alone. The app goes on, and what the answer is for is done once.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn a_busy_page_does_not_hold_the_window(shell: &Rc<RefCell<Shell>>) {
    let app = pairdraw_desktop::headless_app().expect("app");
    let state = || steps_and_layers(&app);
    let desk = AgentDesk::open(shell);
    for (args, made) in [
        (json!({ "action": "read_outline" }), 0),
        (
            json!({ "action": "read_element", "selector": "#heading" }),
            0,
        ),
        (json!({ "action": "screenshot", "kind": "visible" }), 0),
        (
            json!({ "action": "screenshot_to_canvas", "kind": "visible" }),
            1,
        ),
        (json!({ "action": "snapshot" }), 1),
    ] {
        let (steps, layers) = state();
        press_in_page(shell, "b");
        std::thread::sleep(Duration::from_millis(300));
        let call = desk.browser(args.clone());
        let (asked, mut longest) = (Instant::now(), Duration::ZERO);
        let answer = loop {
            let turned = Instant::now();
            turn();
            longest = longest.max(turned.elapsed());
            if let Ok(answer) = call.try_recv() {
                break answer;
            }
            assert!(asked.elapsed() < Duration::from_secs(20), "{args}");
        };
        let took = asked.elapsed();
        assert!(
            took > Duration::from_secs(1),
            "{args}: a busy page, {took:?}"
        );
        assert!(answer.contains(r#""ok":true"#), "{args}: {answer}");
        assert!(
            longest < Duration::from_secs(1),
            "{args} held the window for {longest:?}"
        );
        assert_eq!(state(), (steps + made, layers + made), "{args}");
    }
    shell.borrow_mut().stop_local_mcp_server();
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn press_in_page(shell: &Rc<RefCell<Shell>>, key: &str) {
    let page = shell.borrow().browser_hub().webview();
    page.evaluate(&ScriptRequest::Act(app_browser::act::BrowserActInput {
        kind: "key".to_owned(),
        selector: "#go".to_owned(),
        text: String::new(),
        key: key.to_owned(),
        dx: 0.0,
        dy: 0.0,
    }))
    .expect("a key in the page");
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn steps_and_layers(app: &Rc<RefCell<pairdraw_desktop::App>>) -> (usize, usize) {
    let app = app.borrow();
    let steps = (0..).take_while(|depth| app.editor.undo.peek_undo(f64::from(*depth)).is_some());
    (steps.count(), app.document.graph().nodes().len())
}

/// Turns the app until `done` and says how long that took, and its longest turn.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn turns_until(what: &str, mut done: impl FnMut() -> bool) -> (Duration, Duration) {
    let (started, mut longest) = (Instant::now(), Duration::ZERO);
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(20), "{what}");
        let turned = Instant::now();
        turn();
        longest = longest.max(turned.elapsed());
    }
    (started.elapsed(), longest)
}

/// What the person asks the page waits for the page alone too, and comes into the document it was asked in.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn a_busy_page_does_not_hold_the_person(shell: &Rc<RefCell<Shell>>) {
    let page = shell.borrow().browser_hub().webview();
    let window = headless_window().expect("window");
    let ui = window.global::<pairdraw_desktop::U7>();
    let app = pairdraw_desktop::headless_app().expect("app");
    let presses: [(&str, &dyn Fn()); 4] = [
        ("Import page", &|| ui.invoke_import_page()),
        ("a picture", &|| ui.invoke_place_shot("visible".into())),
        ("a full picture", &|| ui.invoke_place_shot("full".into())),
        ("a picture for another tab", &|| {
            ui.invoke_place_shot("visible".into());
            shell.borrow_mut().dispatch("new");
        }),
    ];
    for (name, press) in presses {
        let (steps, layers) = steps_and_layers(&app);
        press_in_page(shell, "b");
        std::thread::sleep(Duration::from_millis(300));
        let pressed = Instant::now();
        press();
        let pressed = pressed.elapsed();
        let (took, longest) = turns_until(name, || steps_and_layers(&app).1 > layers);
        let held = longest.max(pressed);
        assert!(
            held < Duration::from_secs(1),
            "{name} held the window for {held:?}"
        );
        assert!(
            took > Duration::from_secs(1),
            "{name}: a busy page, {took:?}"
        );
        (0..20).for_each(|_| turn());
        assert_eq!(steps_and_layers(&app).0, steps + 1, "{name}: one step");
    }

    let app = pairdraw_desktop::headless_app().expect("app");
    let (steps, layers) = steps_and_layers(&app);
    ui.invoke_import_element();
    turn_until("the page lets the person pick", || {
        page.evaluate(&ScriptRequest::ReadElement {
            selector: "[data-pairdraw-pick]".to_owned(),
        })
        .is_ok_and(|element| element.to_string().contains("div"))
    });
    press_in_page(shell, "d");
    let (took, longest) = turns_until("the element", || steps_and_layers(&app).1 > layers);
    assert!(took > Duration::from_secs(1), "a slow capture, {took:?}");
    assert!(
        longest < Duration::from_secs(1),
        "the picked element held the window for {longest:?}"
    );
    assert_eq!(steps_and_layers(&app).0, steps + 1);

    let desk = AgentDesk::open(shell);
    let made = desk.browser(json!({ "action": "snapshot" }));
    turn_until("a snapshot", || made.try_recv().is_ok());
    shell.borrow_mut().stop_local_mcp_server();
    shell.borrow_mut().refresh_u7();
    let (steps, layers) = steps_and_layers(&app);
    press_in_page(shell, "b");
    std::thread::sleep(Duration::from_millis(300));
    let pressed = Instant::now();
    ui.invoke_node_refresh();
    let pressed = pressed.elapsed();
    let (took, longest) = turns_until("the refresh", || steps_and_layers(&app).0 > steps);
    let held = longest.max(pressed);
    assert!(
        held < Duration::from_secs(1),
        "Refresh held the window for {held:?}"
    );
    assert!(took > Duration::from_secs(1), "a busy page, {took:?}");
    assert!(!ui.get_node_refreshing() && ui.get_node_error().is_empty());
    assert_eq!(steps_and_layers(&app), (steps + 1, layers));
}

/// A snapshot whose page is not the one in the window: the window goes there, and the picture is taken once the page
/// has loaded, for the person as for an agent. A page that does not come leaves the snapshot after 10 seconds.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn a_snapshot_waits_for_its_page(shell: &Rc<RefCell<Shell>>, url: &str) {
    let window = headless_window().expect("window");
    let ui = window.global::<pairdraw_desktop::U7>();
    let slow = format!("{url}slow");
    let shown = |address: &str| {
        let state = shell.borrow().browser_hub().state.borrow().clone();
        !state.loading && state.url.as_deref() == Some(address)
    };
    let go = |address: &str| {
        shell.borrow_mut().browser_submit_address(address);
        turn_until(address, || shown(address));
    };
    let desk = AgentDesk::open(shell);
    let ask = |args: serde_json::Value| {
        let call = desk.browser(args);
        let mut answer = None;
        let (took, longest) = turns_until("an answer", || {
            answer = call.try_recv().ok();
            answer.is_some()
        });
        (answer.unwrap_or_default(), took, longest)
    };
    go(&slow);
    let (made, ..) = ask(json!({ "action": "snapshot" }));
    assert!(made.contains(r#""ok":true"#), "{made}");
    let app = pairdraw_desktop::headless_app().expect("app");
    let id = app.borrow().editor.state.selected_ids[0].spelled();
    let before = steps_and_layers(&app);

    go(url);
    let (answer, took, longest) = ask(json!({ "action": "snapshot", "id": id }));
    assert!(answer.contains(r#""ok":true"#), "{answer}");
    assert!(took > Duration::from_secs(1), "a slow page, {took:?}");
    assert!(longest < Duration::from_secs(1), "held for {longest:?}");
    assert!(shown(&slow), "the window shows the page of the snapshot");
    assert_eq!(steps_and_layers(&app), (before.0 + 1, before.1));

    go(url);
    shell.borrow_mut().refresh_u7();
    assert!(ui.get_node_visible());
    let refreshed = || {
        let pressed = Instant::now();
        ui.invoke_node_refresh();
        let pressed = pressed.elapsed();
        assert!(ui.get_node_refreshing(), "{}", ui.get_node_error());
        ui.invoke_node_refresh();
        let (took, longest) = turns_until("the refresh", || !ui.get_node_refreshing());
        assert!(longest.max(pressed) < Duration::from_secs(1), "{longest:?}");
        took
    };
    let took = refreshed();
    assert_eq!(ui.get_node_error(), "");
    let state = shell.borrow().browser_hub().state.borrow().clone();
    assert!(shown(&slow), "after {took:?}: {state:?}");
    assert!(took > Duration::from_secs(1), "{took:?}: {state:?}");
    assert_eq!(steps_and_layers(&app), (before.0 + 2, before.1));

    ui.invoke_node_commit_address(format!("{url}never").into());
    let before = steps_and_layers(&app);
    let took = refreshed();
    assert!(
        (Duration::from_secs(9)..Duration::from_secs(12)).contains(&took),
        "{took:?}"
    );
    assert!(ui.get_node_error().contains("did not finish loading"));
    assert_eq!(steps_and_layers(&app), before);
    shell.borrow_mut().stop_local_mcp_server();
}

/// A page that reported no title is asked for it, however busy it is, and the window works on meanwhile.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn a_page_without_a_title_does_not_hold_the_window(shell: &Rc<RefCell<Shell>>, url: &str) {
    let state = || shell.borrow().browser_hub().state.borrow().clone();
    shell.borrow_mut().browser_submit_address(url);
    turn_until("a page with a title", || {
        !state().loading && state().title == "Wry Local Test"
    });
    let address = format!("{url}untitled");
    let started = Instant::now();
    shell.borrow_mut().browser_submit_address(&address);
    let submitted = started.elapsed();
    let (_, longest) = turns_until("the page is reported with its title", || {
        !state().loading && state().title != "Wry Local Test"
    });
    let (took, longest) = (started.elapsed(), longest.max(submitted));
    assert!(
        longest < Duration::from_secs(1),
        "the title held the window for {longest:?}"
    );
    assert_eq!(state().title, "Late", "after {took:?}");
    assert!(took > Duration::from_secs(3), "a busy page, {took:?}");
    assert_eq!(state().url.as_deref(), Some(address.as_str()));
}

/// The app's own server, for the calls of an agent.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
struct AgentDesk {
    port: u16,
    token: String,
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
impl AgentDesk {
    fn open(shell: &Rc<RefCell<Shell>>) -> Self {
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .port();
        let folder = if cfg!(unix) {
            std::path::PathBuf::from(format!("/tmp/pd-pick-{}", std::process::id()))
        } else {
            std::env::temp_dir().join("pd-pick")
        };
        std::fs::create_dir_all(&folder).expect("a folder");
        let mut shell = shell.borrow_mut();
        let mcp = &mut shell.services_ui.mcp;
        mcp.port_override = Some(port);
        mcp.socket_override = Some(folder.join("mcp.sock"));
        mcp.discovery_override = Some(folder.join("mcp.json"));
        mcp.with_tcp = true;
        shell.start_local_mcp_server().expect("the server");
        let server = shell.services_ui.mcp.server.as_ref();
        let token = server.and_then(|server| server.auth_token.clone());
        Self {
            port,
            token: token.expect("a token"),
        }
    }

    fn browser(&self, args: serde_json::Value) -> std::sync::mpsc::Receiver<String> {
        self.send(&json!({ "command": "tool", "args": {
            "name": "browser",
            "args": args,
            "agent": { "session": "one", "kind": "mcp", "client": "a-client" },
        } }))
    }

    fn send(&self, body: &serde_json::Value) -> std::sync::mpsc::Receiver<String> {
        let (body, port, token) = (body.to_string(), self.port, self.token.clone());
        let (sender, reply) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("the server");
            write!(
                stream,
                "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .expect("a request");
            let mut answer = String::new();
            stream.read_to_string(&mut answer).expect("a response");
            let _ = sender.send(answer);
        });
        reply
    }
}

/// An address nothing listens on. A `WKWebView` reports nothing and stays blank, so the bar says it; WebKitGTK and
/// WebView2 put their own error page into the window.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn a_refused_page_is_said(shell: &Rc<RefCell<Shell>>) {
    let port = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .port();
    shell.borrow_mut().browser_toggle_toolbar();
    shell
        .borrow_mut()
        .browser_submit_address(&format!("http://127.0.0.1:{port}/"));
    let said = || {
        if cfg!(target_os = "macos") {
            let window = headless_window().expect("window");
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(
                &*window,
                "The page did not finish loading.",
            )
            .next()
            .is_some()
        } else {
            let hub = shell.borrow().browser_hub();
            let text = hub.webview().evaluate(&ScriptRequest::PageText);
            text.is_ok_and(|text| text.to_string().contains("127.0.0.1"))
        }
    };
    let started = Instant::now();
    while !said() {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "nothing says that the page did not come"
        );
        tick_services(Instant::now());
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn run_test() {
    println!("test browser_wry_real_webview ... skipped (no web view here)");
}

fn main() {
    run_test();
}
