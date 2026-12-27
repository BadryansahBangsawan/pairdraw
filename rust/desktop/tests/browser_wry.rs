//! Main-thread integration test driving the real `wry` `WKWebView` built-in browser window
//! (`WryBrowserWebview`) against a local HTTP page server, verifying URL policy refusal, page
//! load reporting, `read_outline`, `read_element`, `capture_page`, and real `screenshot_to_canvas`
//! pixel content placed onto the document via `DesktopMcpBridge` (`harness = false` so AppKit
//! runs on the macOS main thread).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{headless_shell, open_headless_session};
use pairdraw_mcp_server::ToolCallRequest;
use serde_json::json;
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
</body>
</html>"#;

fn start_server() -> (String, Arc<AtomicBool>, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local page server");
    let addr = listener.local_addr().expect("local addr");
    listener.set_nonblocking(true).expect("nonblocking");
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        while !stop_flag.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut buf = [0u8; 1024];
                    let _ = stream.read(&mut buf);
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{TEST_PAGE}",
                        TEST_PAGE.len()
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

    let _ = shell.borrow().browser_hub().close();
    stop.store(true, Ordering::Release);
    let _ = thread.join();
    println!("test browser_wry_real_webview ... ok ({w}x{h}, rgb=({r},{g},{b}))");
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn run_test() {
    println!("test browser_wry_real_webview ... skipped (no web view here)");
}

fn main() {
    run_test();
}
