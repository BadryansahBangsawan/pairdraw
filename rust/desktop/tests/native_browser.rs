//! Native acceptance: `tests/e2e/native/browser.spec.ts` — the cases of the real wry WebView that
//! still need a live macOS main-thread WebView (`tests/browser_wry.rs` runs with `harness = false`
//! and cannot be reused from a default-harness integration test). The headless parts are proven
//! by `rust/desktop/tests/browser_wry.rs:65`, `rust/desktop/tests/mcp.rs:543` and the unit tests
//! in `rust/desktop/src/browser.rs:1930`.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use app_browser::webview::{ScriptRequest, Webview, WebviewChannel};
use pairdraw_desktop::shell::windows::tick_services;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{headless_shell, headless_window, open_headless_session};
use serde_json::Value;
use ui_theme::theme::AppTheme;

const FAILED: &str = "The page did not finish loading.";

/// A browser window that takes every address, never reports a page, and rests when told to.
struct SilentWebview(Cell<bool>);

impl Webview for SilentWebview {
    fn open(&self, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn navigate(&self, _url: &str) -> Result<(), String> {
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
    fn set_zoom(&self, _percent: f64) -> Result<(), String> {
        Ok(())
    }
    fn set_device(&self, _width: f64, _height: f64) -> Result<(), String> {
        Ok(())
    }
    fn close(&self) -> Result<(), String> {
        Ok(())
    }
    fn evaluate(&self, _request: &ScriptRequest) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn screenshot(&self, _kind: &str) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn listen(
        &self,
        _channel: WebviewChannel,
        _handler: Box<dyn FnMut(Value) + 'static>,
    ) -> Result<Box<dyn FnOnce()>, String> {
        Ok(Box::new(|| {}))
    }
    fn schedule(&self, _ms: f64, _on_time: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()> {
        Box::new(|| {})
    }
    fn at_rest(&self) -> Option<bool> {
        Some(self.0.get())
    }
}

fn on_screen(words: &str) -> bool {
    let window = headless_window().expect("window");
    i_slint_backend_testing::ElementHandle::find_by_accessible_label(&*window, words)
        .next()
        .is_some()
}

/// The app's own turns, as its timer gives them, until `done` or for `seconds`.
fn turns(seconds: f64, done: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed().as_secs_f64() < seconds {
        tick_services(Instant::now());
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// What the person reads under the address when a page does not come.
#[test]
fn a_page_that_fails_to_load_is_said_in_the_browser_bar() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow_mut().dispatch("new"));
    let page = Rc::new(SilentWebview(Cell::new(false)));
    shell.borrow().browser_hub().set_webview(page.clone());
    shell.borrow_mut().browser_toggle_toolbar();
    shell
        .borrow_mut()
        .browser_submit_address("https://unreachable.invalid/");
    assert!(
        !turns(1.5, || on_screen(FAILED)),
        "said while the page is still on its way"
    );
    assert!(on_screen("Loading…"));
    page.0.set(true);
    assert!(turns(10.0, || on_screen(FAILED)), "nothing is said");
    assert!(!on_screen("Loading…"));
}

#[test]
#[ignore = "missing: live wry WebView act (browser_act click), full-page and element screenshots across zoom, and CSP-off page capture (needs the macOS main-thread WKWebView harness in tests/browser_wry.rs)"]
fn live_webview_act_full_element_and_csp_capture() {
    // TS `browser.spec.ts`:
    // - browser_open + browser_page_text sees {url,title,text} and browser_act click changes text;
    // - browser_screenshot visible/full/element at 125% zoom, view restored afterwards;
    // - browser_capture_page reads the page under `script-src 'none';
    //   require-trusted-types-for 'script'`.
    // The trait methods exist (`rust/desktop/src/browser.rs:1765-1795`); the wry implementations
    // run only on the macOS main thread, which a default-harness test on a worker thread cannot use.
    assert!(pairdraw_desktop::browser::browser_url("file:///etc/hosts").is_err());
}
