//! Native acceptance: `tests/e2e/native/browser.spec.ts` — the cases of the real wry WebView that
//! still need a live macOS main-thread WebView (`tests/browser_wry.rs` runs with `harness = false`
//! and cannot be reused from a default-harness integration test). The headless parts are proven
//! by `rust/desktop/tests/browser_wry.rs:65`, `rust/desktop/tests/mcp.rs:543` and the unit tests
//! in `rust/desktop/src/browser.rs:1930`.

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
