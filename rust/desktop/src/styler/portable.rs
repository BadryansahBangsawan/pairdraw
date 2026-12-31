//! The hidden page outside macOS, as `macos` in `styler.rs`, over the webview in `webview_host`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::Value;
use wry::{WebView, WebViewBuilder};

use super::{STYLER_TIMEOUT, StylerError, StylerOutput};
use crate::webview_host::{Host, wait_a_moment};

const STYLER_BUNDLE_JS: &str = include_str!("../../assets/styler.bundle.js");

/// Fields drop in order: the page before the window it lies in.
struct StylerInstance {
    webview: WebView,
    _host: Host,
    responses: Rc<RefCell<HashMap<u64, String>>>,
    next_id: u64,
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
        wait_a_moment();
    }
}

fn create_instance() -> Result<StylerInstance, StylerError> {
    let failed = |error: String| StylerError {
        too_large: false,
        message: format!("Failed to create hidden styler webview: {error}"),
    };
    let host = Host::hidden(1000.0, 800.0).map_err(failed)?;
    let responses: Rc<RefCell<HashMap<u64, String>>> = Rc::new(RefCell::new(HashMap::new()));
    let ipc_responses = Rc::clone(&responses);
    let builder = WebViewBuilder::new()
        .with_incognito(true)
        // Nobody sees this page: the keyboard stays with the window. Windows moves it here unless told otherwise.
        .with_focused(false)
        .with_html(styler_html())
        .with_ipc_handler(move |request| {
            let body = request.body();
            if let Ok(parsed) = super::read_response(body)
                && let Some(id) = parsed.get("id").and_then(Value::as_u64)
            {
                ipc_responses.borrow_mut().insert(id, body.clone());
            }
        });
    let webview = host.build(builder).map_err(failed)?;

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
        _host: host,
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
