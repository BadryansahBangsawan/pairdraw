//! The commands the editor sends the browser window (`src/app/browser/window.ts`).
//!
//! Every move is a command to the webview seam and every report comes back as an event. A
//! refused address arrives as the webview's error string, which the caller shows; the session
//! keeps the address it had.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Map, Value};

use crate::act::{BROWSER_ACTION_TIMEOUT, BrowserActInput};
use crate::page_text::page_text_payload;
use crate::state::{
    BrowserPageReport, BrowserSessionState, mark_closed, mark_load_failed, mark_navigating,
    mark_page_loaded,
};
use crate::webview::{ScriptRequest, Webview, WebviewChannel};

/// Opens `url` in the browser window, or moves the open one there.
pub fn open_browser_window(
    webview: &dyn Webview,
    state: &mut BrowserSessionState,
    url: &str,
) -> Result<(), String> {
    mark_navigating(state, url);
    match webview.open(url) {
        Ok(()) => Ok(()),
        Err(error) => {
            mark_load_failed(state);
            Err(error)
        }
    }
}

/// Loads another address in the open window; the window reports the page it ends on.
pub fn navigate_browser_window(
    webview: &dyn Webview,
    state: &mut BrowserSessionState,
    url: &str,
) -> Result<(), String> {
    mark_navigating(state, url);
    match webview.navigate(url) {
        Ok(()) => Ok(()),
        Err(error) => {
            mark_load_failed(state);
            Err(error)
        }
    }
}

/// The page's history moves, which the window keeps and never reports.
pub fn go_back(webview: &dyn Webview) -> Result<(), String> {
    webview.back()
}

pub fn go_forward(webview: &dyn Webview) -> Result<(), String> {
    webview.forward()
}

pub fn reload_browser_window(webview: &dyn Webview) -> Result<(), String> {
    webview.reload()
}

/// Zoom in percent; the window keeps it across navigations.
pub fn zoom_browser_window(webview: &dyn Webview, percent: f64) -> Result<(), String> {
    webview.set_zoom(percent)
}

/// Emulates a device by resizing the window's content; width and height 0 restore the desktop
/// size.
pub fn size_browser_window(webview: &dyn Webview, width: f64, height: f64) -> Result<(), String> {
    webview.set_device(width, height)
}

pub fn close_browser_window(webview: &dyn Webview) -> Result<(), String> {
    webview.close()
}

fn reply_string(reply: Result<Value, String>, missing: &str) -> Result<String, String> {
    match reply? {
        Value::String(text) if !text.is_empty() => Ok(text),
        _ => Err(missing.to_owned()),
    }
}

/// Clipboard HTML of the open page. Rust reads the page and hands the envelope back; the page
/// cannot call this, and the editor imports the result with the web paste it already has.
pub fn capture_browser_page(webview: &dyn Webview) -> Result<String, String> {
    reply_string(
        webview.evaluate(&ScriptRequest::CapturePage),
        "The page returned no capture",
    )
}

/// Clipboard HTML of one element the user clicks in the open page. A cancel rejects.
pub fn capture_browser_element(webview: &dyn Webview) -> Result<String, String> {
    reply_string(
        webview.evaluate(&ScriptRequest::CaptureElement),
        "The page returned no capture",
    )
}

/// `toUint8Array` from `js-base64`: URL-safe characters become standard, everything outside the
/// base64 alphabet (padding included) is dropped, and the rest decodes in four-character groups.
pub fn js_base64_to_uint8_array(encoded: &str) -> Result<Vec<u8>, String> {
    let mut cleaned: Vec<u8> = Vec::with_capacity(encoded.len());
    for b in encoded.bytes() {
        let mapped = match b {
            b'-' => b'+',
            b'_' => b'/',
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'+' | b'/' => b,
            _ => continue,
        };
        cleaned.push(mapped);
    }
    if cleaned.len() % 4 == 1 {
        return Err(
            "The base64 input terminates with a single character, excluding padding (=)."
                .to_owned(),
        );
    }
    let value = |b: u8| -> u8 {
        match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            _ => 63,
        }
    };
    let mut out = Vec::with_capacity(cleaned.len() / 4 * 3 + 2);
    let chunks = cleaned.chunks(4);
    for chunk in chunks {
        match *chunk {
            [a, b, c, d] => {
                let bits = u32::from(value(a)) << 18
                    | u32::from(value(b)) << 12
                    | u32::from(value(c)) << 6
                    | u32::from(value(d));
                out.push((bits >> 16) as u8);
                out.push((bits >> 8) as u8);
                out.push(bits as u8);
            }
            [a, b, c] => {
                let bits = u32::from(value(a)) << 18
                    | u32::from(value(b)) << 12
                    | u32::from(value(c)) << 6;
                out.push((bits >> 16) as u8);
                out.push((bits >> 8) as u8);
            }
            [a, b] => {
                let bits = u32::from(value(a)) << 18 | u32::from(value(b)) << 12;
                out.push((bits >> 16) as u8);
            }
            _ => {}
        }
    }
    Ok(out)
}

/// PNG bytes of the open page. `element` waits for a click in that page.
pub fn screenshot_browser(webview: &dyn Webview, kind: &str) -> Result<Vec<u8>, String> {
    let encoded = webview.screenshot(kind)?;
    let Value::String(encoded) = encoded else {
        return Err("The page returned no picture".to_owned());
    };
    if encoded.is_empty() {
        return Err("The page returned no picture".to_owned());
    }
    let png = js_base64_to_uint8_array(&encoded)?;
    if png.len() < 8 {
        return Err("The page returned no picture".to_owned());
    }
    Ok(png)
}

/// The page's JSON for one selector. The caller checks it; this does not import a layer.
pub fn read_browser_element(webview: &dyn Webview, selector: &str) -> Result<String, String> {
    reply_string(
        webview.evaluate(&ScriptRequest::ReadElement {
            selector: selector.to_owned(),
        }),
        "The page returned nothing we can read.",
    )
}

/// The page's JSON outline. The caller checks it; this does not import a layer.
pub fn read_browser_outline(webview: &dyn Webview) -> Result<String, String> {
    reply_string(
        webview.evaluate(&ScriptRequest::ReadOutline),
        "The page returned nothing we can read.",
    )
}

/// Draws or removes the hover outline. An empty selector removes it. The caller decides when the
/// open page is the one the chip stored.
pub fn mark_browser_element(webview: &dyn Webview, selector: &str) -> Result<(), String> {
    reply_string(
        webview.evaluate(&ScriptRequest::MarkElement {
            selector: selector.to_owned(),
        }),
        "The page did not answer in time.",
    )?;
    Ok(())
}

/// Runs one page change. The caller checks the JSON; a refused change throws its sentence.
pub fn act_in_browser(webview: &dyn Webview, input: BrowserActInput) -> Result<String, String> {
    reply_string(
        webview.evaluate(&ScriptRequest::Act(input)),
        BROWSER_ACTION_TIMEOUT,
    )
}

/// Asks the desktop browser window for the open page's URL, title, and visible text.
pub fn read_browser_page_text(webview: &dyn Webview) -> Result<Value, String> {
    let reply = webview.evaluate(&ScriptRequest::PageText)?;
    Ok(page_text_payload(&reply))
}

/// The next `browser:page` report. The caller unsubscribes; this does not change session state.
pub struct BrowserSubscription {
    stop: Option<Box<dyn FnOnce()>>,
}

impl BrowserSubscription {
    pub fn stop(mut self) {
        if let Some(stop) = self.stop.take() {
            stop();
        }
    }
}

pub fn listen_for_browser_page(
    webview: &dyn Webview,
    handler: Box<dyn FnMut(Value) + 'static>,
) -> Result<BrowserSubscription, String> {
    let stop = webview.listen(WebviewChannel::Page, handler)?;
    Ok(BrowserSubscription { stop: Some(stop) })
}

fn report_from_payload(payload: &Value) -> BrowserPageReport {
    let read = |key: &str| {
        payload
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    BrowserPageReport {
        url: read("url"),
        title: read("title"),
    }
}

/// The two subscriptions `watchBrowserWindow` holds.
pub struct BrowserWindowWatch {
    page_stop: Option<Box<dyn FnOnce()>>,
    closed_stop: Option<Box<dyn FnOnce()>>,
}

impl BrowserWindowWatch {
    pub fn stop(&mut self) {
        if let Some(stop) = self.page_stop.take() {
            stop();
        }
        if let Some(stop) = self.closed_stop.take() {
            stop();
        }
    }
}

/// Follows the window for as long as the caller is mounted: the page it shows, and the window
/// going away however the user closed it. Returns the handle whose `stop` unsubscribes.
pub fn watch_browser_window(
    webview: &dyn Webview,
    state: Rc<RefCell<BrowserSessionState>>,
) -> Result<BrowserWindowWatch, String> {
    let page_state = Rc::clone(&state);
    let page = webview.listen(
        WebviewChannel::Page,
        Box::new(move |payload| {
            let report = report_from_payload(&payload);
            mark_page_loaded(&mut page_state.borrow_mut(), &report);
        }),
    );
    let closed_state = Rc::clone(&state);
    let closed = webview.listen(
        WebviewChannel::Closed,
        Box::new(move |_payload| {
            mark_closed(&mut closed_state.borrow_mut());
        }),
    );
    // `Promise.all([listen(...), listen(...)])` evaluates both listens; a failed second listen
    // leaves the first listener attached, and a failed first listen still attaches the second.
    match (page, closed) {
        (Ok(page_stop), Ok(closed_stop)) => Ok(BrowserWindowWatch {
            page_stop: Some(page_stop),
            closed_stop: Some(closed_stop),
        }),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error),
    }
}

/// `browserState` as JSON, in the object's key order (`open`, `url`, `title`, `loading`, `zoom`,
/// `device`).
pub fn state_json(state: &BrowserSessionState) -> Value {
    let mut map = Map::new();
    map.insert("open".into(), Value::Bool(state.open));
    map.insert(
        "url".into(),
        state
            .url
            .as_ref()
            .map_or(Value::Null, |url| Value::String(url.clone())),
    );
    map.insert("title".into(), Value::String(state.title.clone()));
    map.insert("loading".into(), Value::Bool(state.loading));
    map.insert("zoom".into(), Value::from(state.zoom));
    map.insert("device".into(), Value::String(state.device.clone()));
    Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decoding_matches_js_base64() {
        assert_eq!(js_base64_to_uint8_array("").as_deref(), Ok(&[][..]));
        assert_eq!(js_base64_to_uint8_array("AB").as_deref(), Ok(&[0u8][..]));
        assert_eq!(
            js_base64_to_uint8_array("ABC").as_deref(),
            Ok(&[0u8, 16][..])
        );
        assert_eq!(
            js_base64_to_uint8_array("AAAA!").as_deref(),
            Ok(&[0u8, 0, 0][..])
        );
        assert_eq!(
            js_base64_to_uint8_array("aGVsbG8=").as_deref(),
            Ok(&[104u8, 101, 108, 108, 111][..])
        );
        assert_eq!(
            js_base64_to_uint8_array("_-8=").as_deref(),
            Ok(&[255u8, 239][..])
        );
        assert!(js_base64_to_uint8_array("A").is_err());
    }
}
