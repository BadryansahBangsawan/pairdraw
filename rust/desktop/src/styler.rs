//! Hidden `wry` OS webview styler service for HTML/JSX/Tailwind paste & code import.
//!
//! Runs the unchanged TS browser styler (`packages/dom-css/src/browser.ts` + `tailwindcss/index.css`)
//! bundled into `assets/styler.bundle.js` (rebuilt and checked with `scripts/build-styler.sh`).
//! On macOS, one borderless `NSWindow` that is never shown (`orderOut`, `alphaValue = 0`,
//! `ignoresMouseEvents = true`) hosts a single reused `WKWebView` (`with_visible(false)`).
//!
//! Headless `dom-css-import` remains the styler for CLI/MCP, which have no GUI webview.

#[cfg(not(target_os = "macos"))]
mod portable;

use std::time::Duration;

use serde_json::{Value, json};

/// Maximum time to wait for webview initialization or a single styling request.
const STYLER_TIMEOUT: Duration = Duration::from_secs(15);

/// Result of styling HTML/JSX/code-HTML through the hidden webview.
pub struct StylerOutput {
    pub document: Value,
    pub report: Option<Value>,
}

/// Error returned by the hidden webview styler.
#[derive(Debug, Clone)]
pub struct StylerError {
    pub too_large: bool,
    pub message: String,
}

impl std::fmt::Display for StylerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// Styles copied web HTML (matching `src/app/code/html-styler.ts`).
pub fn style_html(
    html: &str,
    css_text: Option<&str>,
    tailwind: bool,
) -> Result<StylerOutput, StylerError> {
    let req = json!({
        "mode": "html",
        "html": html,
        "cssText": css_text,
        "tailwind": tailwind,
    });
    run_request(req)
}

/// Styles pasted JSX/TSX source with Tailwind (matching `src/app/code/code-styler.ts` `jsxDocument`).
pub fn style_jsx(
    code: &str,
    tokens_css: Option<&str>,
    css_text: Option<&str>,
    tailwind: bool,
) -> Result<StylerOutput, StylerError> {
    let req = json!({
        "mode": "jsx",
        "code": code,
        "tokensCss": tokens_css,
        "cssText": css_text,
        "tailwind": tailwind,
    });
    run_request(req)
}

/// Styles pasted HTML code source with Tailwind (matching `src/app/code/code-styler.ts` `htmlDocument`).
pub fn style_code_html(
    code: &str,
    tokens_css: Option<&str>,
    css_text: Option<&str>,
    tailwind: bool,
) -> Result<StylerOutput, StylerError> {
    let req = json!({
        "mode": "code-html",
        "code": code,
        "tokensCss": tokens_css,
        "cssText": css_text,
        "tailwind": tailwind,
    });
    run_request(req)
}

/// Tears down the hidden webview and its host window, if initialized.
pub fn shutdown_styler() {
    #[cfg(target_os = "macos")]
    macos::shutdown();
    #[cfg(not(target_os = "macos"))]
    portable::shutdown();
}

/// How deep an answer may nest and still be read: the 512 elements an HTML parser nests, each an
/// object in an array, and what stands around them. Code can build deeper trees, and what reads and
/// walks an answer does so on the stack.
const MAX_ANSWER_NESTING: usize = 2 * 512 + 16;

/// A styled page nests deeper than `serde_json` reads unasked.
fn read_response(body: &str) -> Result<Value, String> {
    let (mut depth, mut quoted, mut escaped) = (0_usize, false, false);
    for byte in body.bytes() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = quoted,
            b'"' => quoted = !quoted,
            b'{' | b'[' if !quoted => depth += 1,
            b'}' | b']' if !quoted => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > MAX_ANSWER_NESTING {
            return Err("the layers nest too deep".to_owned());
        }
    }
    let mut reader = serde_json::Deserializer::from_str(body);
    reader.disable_recursion_limit();
    serde::Deserialize::deserialize(&mut reader).map_err(|error| error.to_string())
}

fn run_request(req: Value) -> Result<StylerOutput, StylerError> {
    #[cfg(target_os = "macos")]
    {
        macos::run_request(req)
    }
    #[cfg(not(target_os = "macos"))]
    {
        portable::run_request(req)
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::ptr::NonNull;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly as _};
    use objc2_app_kit::{NSBackingStoreType, NSView, NSWindow, NSWindowStyleMask};
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use raw_window_handle::{
        AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle,
    };
    use serde_json::Value;
    use wry::{WebView, WebViewBuilder};

    use super::{STYLER_TIMEOUT, StylerError, StylerOutput};
    use crate::run_loop;

    const STYLER_BUNDLE_JS: &str = include_str!("../assets/styler.bundle.js");

    struct HiddenWindowHost {
        window: Retained<NSWindow>,
        content_view: Retained<NSView>,
    }

    impl HasWindowHandle for HiddenWindowHost {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let ptr = Retained::as_ptr(&self.content_view).cast_mut().cast();
            let non_null = NonNull::new(ptr).ok_or(HandleError::Unavailable)?;
            let handle = AppKitWindowHandle::new(non_null);
            // Safety: `self.content_view` is kept alive by `self.window` for at least `&self`.
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(handle)) })
        }
    }

    struct StylerInstance {
        webview: WebView,
        host: HiddenWindowHost,
        responses: Rc<RefCell<HashMap<u64, String>>>,
        next_id: u64,
    }

    impl Drop for StylerInstance {
        fn drop(&mut self) {
            self.host.window.orderOut(None);
            self.host.window.close();
        }
    }

    thread_local! {
        static STYLER: RefCell<Option<StylerInstance>> = const { RefCell::new(None) };
    }

    fn styler_html() -> String {
        // Prevent any literal `</script` inside the minified bundle from closing the tag early.
        let safe_js = STYLER_BUNDLE_JS.replace("</script", "<\\/script");
        format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"></head><body><script>\
window.onerror = function(msg, src, line, col) {{ if (window.ipc) window.ipc.postMessage(JSON.stringify({{ id: 0, ok: false, error: msg + ' @ ' + line + ':' + col }})); }};\
window.requestAnimationFrame = function(cb) {{ return setTimeout(function() {{ cb(performance.now()); }}, 0); }};\
window.cancelAnimationFrame = function(id) {{ clearTimeout(id); }};\
</script><script>{safe_js}</script></body></html>"
        )
    }

    fn wait_for_response(
        responses: &Rc<RefCell<HashMap<u64, String>>>,
        id: u64,
        timeout: Duration,
        context: &str,
    ) -> Result<String, StylerError> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(body) = responses.borrow_mut().remove(&id) {
                return Ok(body);
            }
            if Instant::now() >= deadline {
                return Err(StylerError {
                    too_large: false,
                    message: format!(
                        "Webview styler timed out after {}s ({context}).",
                        timeout.as_secs()
                    ),
                });
            }
            run_loop::turn();
        }
    }

    fn create_instance() -> Result<StylerInstance, StylerError> {
        let mtm = MainThreadMarker::new().ok_or_else(|| StylerError {
            too_large: false,
            message: "Webview styler must run on the main thread.".to_owned(),
        })?;
        let rect = CGRect::new(
            CGPoint::new(-20_000.0, -20_000.0),
            CGSize::new(1000.0, 800.0),
        );
        // Safety: main-thread AppKit construction for an offscreen hidden host window.
        let window = unsafe {
            let win = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            );
            win.setReleasedWhenClosed(false);
            win.setAlphaValue(0.0);
            win.setIgnoresMouseEvents(true);
            win.orderOut(None);
            win
        };
        let content_view = window.contentView().ok_or_else(|| StylerError {
            too_large: false,
            message: "Hidden styler NSWindow has no content view.".to_owned(),
        })?;
        let host = HiddenWindowHost {
            window,
            content_view,
        };
        let responses: Rc<RefCell<HashMap<u64, String>>> = Rc::new(RefCell::new(HashMap::new()));
        let ipc_responses = Rc::clone(&responses);
        let webview = WebViewBuilder::new()
            .with_visible(false)
            .with_bounds(wry::Rect {
                position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(0.0, 0.0)),
                size: wry::dpi::Size::Logical(wry::dpi::LogicalSize::new(1000.0, 800.0)),
            })
            .with_incognito(true)
            .with_html(styler_html())
            .with_ipc_handler(move |request| {
                let body = request.body();
                if let Ok(parsed) = super::read_response(body)
                    && let Some(id) = parsed.get("id").and_then(Value::as_u64)
                {
                    ipc_responses.borrow_mut().insert(id, body.clone());
                }
            })
            .build_as_child(&host)
            .map_err(|error| StylerError {
                too_large: false,
                message: format!("Failed to create hidden styler webview: {error}"),
            })?;

        let ready_body = wait_for_response(&responses, 0, STYLER_TIMEOUT, "initialization")?;
        let ready_json: Value = serde_json::from_str(&ready_body).map_err(|error| StylerError {
            too_large: false,
            message: format!("Invalid styler ready payload: {error}"),
        })?;
        if ready_json.get("ok").and_then(Value::as_bool) != Some(true) {
            let reason = ready_json
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("unknown error");
            return Err(StylerError {
                too_large: false,
                message: format!("Styler webview failed to initialize: {reason}"),
            });
        }

        Ok(StylerInstance {
            webview,
            host,
            responses,
            next_id: 1,
        })
    }

    pub fn run_request(mut req: Value) -> Result<StylerOutput, StylerError> {
        STYLER.with(|slot| {
            let mut guard = slot.borrow_mut();
            if guard.is_none() {
                *guard = Some(create_instance()?);
            }
            let instance = guard.as_mut().expect("just initialized");
            let id = instance.next_id;
            instance.next_id += 1;
            if let Some(obj) = req.as_object_mut() {
                obj.insert("id".to_owned(), Value::from(id));
            }
            let req_json = serde_json::to_string(&req).map_err(|error| StylerError {
                too_large: false,
                message: format!("Failed to serialize styler request: {error}"),
            })?;
            let script = format!("window.__pairdrawStyler.run({req_json});");
            instance
                .webview
                .evaluate_script(&script)
                .map_err(|error| StylerError {
                    too_large: false,
                    message: format!("Failed to run styler script: {error}"),
                })?;
            let body = wait_for_response(&instance.responses, id, STYLER_TIMEOUT, "style")?;
            let parsed: Value = super::read_response(&body).map_err(|error| StylerError {
                too_large: false,
                message: format!("Invalid styler response JSON: {error}"),
            })?;
            if parsed.get("ok").and_then(Value::as_bool) != Some(true) {
                let too_large = parsed
                    .get("tooLarge")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let message = parsed
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("webview styling failed")
                    .to_owned();
                return Err(StylerError { too_large, message });
            }
            let document = parsed.get("document").cloned().ok_or_else(|| StylerError {
                too_large: false,
                message: "Styler response missing document field.".to_owned(),
            })?;
            let report = parsed.get("report").cloned();
            Ok(StylerOutput { document, report })
        })
    }

    pub fn shutdown() {
        STYLER.with(|slot| {
            let _ = slot.borrow_mut().take();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::read_response;

    #[test]
    fn an_answer_is_read_as_deep_as_a_page_nests_and_no_deeper() {
        let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(read_response(&nested(1024)).is_ok());
        assert!(read_response(&nested(100_000)).is_err());
        let words = format!(r#"["a \" {}"]"#, "[".repeat(2000));
        assert!(
            read_response(&words).is_ok(),
            "brackets in a text do not nest"
        );
    }
}
