//! Built-in browser window (`app-browser` over `wry` child `WKWebView`, ADR-006/ADR-018),
//! canvas/editor adapters for screenshots, captures, and snapshot layers, and the `BrowserApp`
//! seam used by `pairdraw-mcp-host`.
//!
//! The browser window hosts a single remote page in its own separate `NSWindow` with a dedicated
//! persistent website data store (`pairdraw-browser`), no initialization scripts, no app IPC
//! grant, no popups, and an `http:`/`https:` navigation policy. Pure DOM scripts are reused
//! verbatim from `desktop/src/system/browser-*.js`.

mod asking;
#[cfg(not(target_os = "macos"))]
mod portable;
pub mod snapshot;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use app_browser::browser_node::PluginDataEntry as AppPluginDataEntry;
use app_browser::editor::{BrowserEditor, ImageNodeProps, NodePatch as AppNodePatch, NodeSnapshot};
use app_browser::node::command::create_browser_node;
use app_browser::node::failure::browser_node_failure_heading;
use app_browser::node::session::BrowserNodeOutcome;
use app_browser::shot::{BrowserCanvas, BrowserImageFile};
use app_browser::state::{BrowserSessionState, mark_closed, mark_load_failed, mark_page_loaded};
use app_browser::webview::{Webview, WebviewChannel};
use app_clipboard::NoticeLevel;
use app_editor_extras::place::files::PlacedFile;
pub use asking::PAGE_ANSWER;
pub(crate) use asking::PageOfCall;
use core_editor::later;
use pairdraw_mcp_host::{BrowserApp, BrowserReply, run_window_command};
use scene_graph::types::{
    Fill, JsString, NodeField, NodePatch, PluginDataEntry, SceneNode, Slot, decode_node_patch,
    encode_node_patch,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use snapshot::refresh_snapshot;

use crate::shell::canvas_input::drops::{bring_back, place_files};
use url::Url;

use crate::App;
use crate::clipboard::{DesktopClipboard, notice_text, run_paste_capture, too_deep_here};

/// On macOS, the browser window's own website data store: sixteen bytes, persistent, and not the editor's.
pub const BROWSER_DATA_STORE: [u8; 16] = *b"pairdraw-browser";

/// Default browser content size, restored when returning to the `desktop` device preset.
pub const DEFAULT_BROWSER_WIDTH: f64 = 1024.0;
pub const DEFAULT_BROWSER_HEIGHT: f64 = 768.0;

const CAPTURE_RUNTIME: &str = include_str!("../../../desktop/src/system/browser-capture.js");
const PICK_ELEMENT: &str = include_str!("../../../desktop/src/system/browser-pick.js");
const READ_PAGE: &str = include_str!("../../../desktop/src/system/browser-read.js");
const ACT_PAGE: &str = include_str!("../../../desktop/src/system/browser-act.js");
const MARK_PAGE: &str = include_str!("../../../desktop/src/system/browser-mark.js");

const CAPTURE_ERROR_PREFIX: &str = "pairdraw-capture-error:";
const PICK_CANCELLED: &str = "The pick was cancelled";
const CAPTURE_WAIT: Duration = Duration::from_secs(60);
const PICK_WAIT: Duration = Duration::from_secs(30);
const READ_WAIT: Duration = Duration::from_secs(10);
const ACT_WAIT: Duration = Duration::from_secs(10);
const MARK_WAIT: Duration = Duration::from_secs(10);
const PROBE_WAIT: Duration = Duration::from_secs(2);
const POLL_PAUSE: Duration = Duration::from_millis(100);
const CAPTURE_RESULT_LIMIT: usize = 8 * 1024 * 1024;
const PICK_RESULT_LIMIT: usize = 64 * 1024;
const SELECTOR_LIMIT: usize = 500;
const TEXT_LIMIT: usize = 2000;
const KEY_LIMIT: usize = 40;
const SCROLL_LIMIT: f64 = 10_000.0;
const PAGE_METRICS: &str = "JSON.stringify({width:document.documentElement.scrollWidth,height:document.documentElement.scrollHeight,viewWidth:innerWidth,viewHeight:innerHeight})";

/// Asks the page something; the answer comes later.
type AskPage<'a> = &'a dyn Fn(&str) -> Result<mpsc::Receiver<String>, String>;

/// The person picks an element of the page, for which they have [`PICK_WAIT`]. Nothing here waits for them: their click
/// reaches the page only while the app's event loop runs, so every look asks the page once more and comes back.
struct ElementPick {
    read: String,
    end: String,
    until: Instant,
    /// The page took the script that lets the person pick.
    begun: bool,
    asked: Option<mpsc::Receiver<String>>,
    ask_again: Instant,
    over: Option<Result<String, String>>,
}

impl ElementPick {
    fn begin(ask: AskPage<'_>) -> Self {
        let now = Instant::now();
        let mut pick = Self {
            read: String::new(),
            end: String::new(),
            until: now + PICK_WAIT,
            begun: false,
            asked: None,
            ask_again: now,
            over: None,
        };
        if let Err(error) = pick.put(ask) {
            pick.over = Some(Err(error));
        }
        pick
    }

    fn put(&mut self, ask: AskPage<'_>) -> Result<(), String> {
        let slot = slot_name()?;
        self.read = read_slot_script(&slot)?;
        self.end = end_pick_script(&slot)?;
        let script = start_script(&slot, &format!("{PICK_ELEMENT}\nreturn pickElement();"))?;
        self.asked = Some(ask(&script)?);
        Ok(())
    }

    /// Whether the pick is over.
    fn look(&mut self, ask: AskPage<'_>) -> bool {
        if self.over.is_none() {
            match self.chosen(ask) {
                Ok(Some(picked)) => self.over = Some(Ok(picked)),
                Ok(None) if Instant::now() < self.until => {}
                Ok(None) => self.stop(ask),
                Err(error) => {
                    self.stop(ask);
                    self.over = Some(Err(error));
                }
            }
        }
        self.over.is_some()
    }

    fn chosen(&mut self, ask: AskPage<'_>) -> Result<Option<String>, String> {
        let Some(asked) = &self.asked else {
            if Instant::now() >= self.ask_again {
                self.asked = Some(ask(&self.read)?);
            }
            return Ok(None);
        };
        let answer = match asked.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => {
                return Err("The page did not answer".to_owned());
            }
        };
        self.asked = None;
        let answer = serde_json::from_str::<String>(&answer)
            .map_err(|_| "The page returned nothing".to_owned())?;
        if !self.begun {
            self.begun = true;
            return Ok(None);
        }
        self.ask_again = Instant::now() + POLL_PAUSE;
        read_outcome(&answer, PICK_RESULT_LIMIT)
    }

    /// Ends a pick nobody made.
    fn stop(&mut self, ask: AskPage<'_>) {
        if self.over.is_none() {
            let _ = ask(&self.end);
            self.over = Some(Err("The pick timed out".to_owned()));
        }
    }

    /// The selector of what the person picked.
    fn selector(mut self, ask: AskPage<'_>) -> Result<String, String> {
        self.stop(ask);
        let picked = self
            .over
            .unwrap_or_else(|| Err(PICK_CANCELLED.to_owned()))?;
        picked_selector(&picked).map(str::to_owned)
    }
}

/// Whether a navigation may proceed (`http:`/`https:` with a non-empty host).
pub fn browser_navigation_allowed(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.host_str().is_some_and(|host| !host.is_empty())
}

/// Validates and parses an address the browser window may load.
pub fn browser_url(url: &str) -> Result<Url, String> {
    let parsed = Url::parse(url).map_err(|_| "The address is not a URL".to_owned())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("The browser opens http and https addresses only".to_owned());
    }
    if !browser_navigation_allowed(&parsed) {
        return Err("The address has no site".to_owned());
    }
    Ok(parsed)
}

/// What the editor is told when a page finishes loading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BrowserPageReportPayload {
    pub url: String,
    pub title: String,
}

/// Which part of the open page a screenshot captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind {
    Visible,
    Full,
    Element,
}

/// A rectangle in the webview, in its own points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The open document's laid-out size in points, plus its viewport height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSize {
    pub width: f64,
    pub height: f64,
    pub viewport: f64,
}

/// What one screenshot covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShotArea {
    Rect(ShotRect),
    Page(PageSize),
}

pub fn shot_kind(kind: &str) -> Result<ShotKind, String> {
    match kind {
        "visible" => Ok(ShotKind::Visible),
        "full" => Ok(ShotKind::Full),
        "element" => Ok(ShotKind::Element),
        _ => Err("The screenshot must be the view, the page, or an element.".to_owned()),
    }
}

pub fn in_points(rect: ShotRect, zoom: f64) -> ShotRect {
    ShotRect {
        x: rect.x * zoom,
        y: rect.y * zoom,
        width: rect.width * zoom,
        height: rect.height * zoom,
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn grown_frame(shown_width: f64, shown_height: f64, page: PageSize) -> (f64, f64, ShotRect) {
    let width = page.width.max(shown_width);
    let unused = (shown_height - page.viewport).max(0.0);
    let kept = ShotRect {
        x: 0.0,
        y: 0.0,
        width,
        height: page.height,
    };
    (width, page.height + unused, kept)
}

pub fn capped_document(width: f64, height: f64, viewport: f64) -> Result<PageSize, String> {
    if [width, height, viewport]
        .iter()
        .any(|value| !value.is_finite() || *value <= 0.0)
    {
        return Err("The page has no size".to_owned());
    }
    Ok(PageSize {
        width: width.clamp(1.0, 2048.0),
        height: height.clamp(1.0, 4096.0),
        viewport,
    })
}

pub fn capped_element(rect: ShotRect, view_width: f64) -> Result<ShotRect, String> {
    if !view_width.is_finite() || view_width <= 0.0 {
        return Err("The element has no size".to_owned());
    }
    if !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width <= 0.0
        || rect.height <= 0.0
    {
        return Err("The element has no size".to_owned());
    }
    let x = if rect.x.is_finite() {
        rect.x.max(0.0)
    } else {
        0.0
    };
    let y = if rect.y.is_finite() {
        rect.y.max(0.0)
    } else {
        0.0
    };
    Ok(ShotRect {
        x,
        y,
        width: rect.width.clamp(1.0, view_width),
        height: rect.height.clamp(1.0, 4096.0),
    })
}

fn capture_call(call: &str) -> String {
    format!("{CAPTURE_RUNTIME}\nreturn {call};")
}

fn capture_html(html: String) -> Result<String, String> {
    if let Some(error) = html.strip_prefix(CAPTURE_ERROR_PREFIX) {
        return Err(error.to_owned());
    }
    if html.is_empty() {
        return Err("The page returned no capture".to_owned());
    }
    Ok(html)
}

fn picked_selector(picked: &str) -> Result<&str, String> {
    if picked.is_empty() || picked == PICK_CANCELLED {
        Err(PICK_CANCELLED.to_owned())
    } else {
        Ok(picked)
    }
}

fn element_call(selector: &str) -> Result<String, String> {
    let quoted = serde_json::to_string(selector).map_err(|error| error.to_string())?;
    Ok(format!("__pairdrawCaptureElement({quoted})"))
}

fn read_script(request: &str) -> String {
    format!("(() => {{\nconst __pairdrawReadRequest = {request};\n{READ_PAGE}\n}})()")
}

fn act_script(request: &str) -> String {
    format!("(() => {{\nconst __pairdrawActRequest = {request};\n{ACT_PAGE}\n}})()")
}

fn mark_script(request: &str) -> String {
    format!("(() => {{\nconst __pairdrawMarkRequest = {request};\n{MARK_PAGE}\n}})()")
}

fn page_text_script() -> &'static str {
    r#"JSON.stringify({url:location.href,title:document.title,text:(document.body&&document.body.innerText)||""})"#
}

fn slot_name() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    let suffix: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("__pairdrawAwait{suffix}"))
}

fn start_script(slot: &str, body: &str) -> Result<String, String> {
    let slot = serde_json::to_string(slot).map_err(|error| error.to_string())?;
    Ok(format!(
        r#"(() => {{
const slot = {slot};
if (Object.prototype.hasOwnProperty.call(window, slot)) throw new Error("The page changed before it answered");
const parked = {{ state: "pending" }};
Object.defineProperty(window, slot, {{ value: parked, writable: false, configurable: true }});
const keep = (state) => Object.assign(parked, state);
(async () => {{
{body}
}})().then(
  (value) => keep(typeof value === "string" ? {{ state: "done", value }} : {{ state: "failed", error: "The page returned nothing" }}),
  (error) => keep({{ state: "failed", error: String((error && error.message) || error) }})
);
return "";
}})()"#
    ))
}

fn read_slot_script(slot: &str) -> Result<String, String> {
    let slot = serde_json::to_string(slot).map_err(|error| error.to_string())?;
    Ok(format!(
        r#"(() => {{
const slot = {slot};
const found = Object.getOwnPropertyDescriptor(window, slot);
if (!found) return JSON.stringify({{ state: "gone" }});
if (found.value.state !== "pending") delete window[slot];
return JSON.stringify(found.value);
}})()"#
    ))
}

fn delete_slot_script(slot: &str) -> Result<String, String> {
    let slot = serde_json::to_string(slot).map_err(|error| error.to_string())?;
    Ok(format!(
        r#"(() => {{
const slot = {slot};
delete window[slot];
return "";
}})()"#
    ))
}

/// Escape takes the overlay off the page, which would swallow the person's next click. A page that came since has none.
fn end_pick_script(slot: &str) -> Result<String, String> {
    let slot = serde_json::to_string(slot).map_err(|error| error.to_string())?;
    Ok(format!(
        r#"(() => {{
const slot = {slot};
if (Object.prototype.hasOwnProperty.call(window, slot)) {{
  window.dispatchEvent(new KeyboardEvent("keydown", {{ key: "Escape" }}));
  delete window[slot];
}}
return "";
}})()"#
    ))
}

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
enum SlotOutcome {
    Pending,
    Done { value: String },
    Failed { error: String },
    Gone,
}

fn read_outcome(reported: &str, limit: usize) -> Result<Option<String>, String> {
    if reported.len() > limit {
        return Err("The page returned too much".to_owned());
    }
    let slot: SlotOutcome =
        serde_json::from_str(reported).map_err(|_| "The page returned nothing".to_owned())?;
    match slot {
        SlotOutcome::Pending => Ok(None),
        SlotOutcome::Done { value } => Ok(Some(value)),
        SlotOutcome::Failed { error } => Err(error),
        SlotOutcome::Gone => Err("The page changed before it answered".to_owned()),
    }
}

fn selector_ok(selector: &str, required: bool) -> Result<(), String> {
    if required && selector.is_empty() {
        return Err("The element is not on the page".to_owned());
    }
    if selector.len() > SELECTOR_LIMIT {
        return Err("The selector is too long.".to_owned());
    }
    Ok(())
}

fn scroll_ok(dx: f64, dy: f64) -> Result<(), String> {
    if !dx.is_finite() || !dy.is_finite() || dx.abs() > SCROLL_LIMIT || dy.abs() > SCROLL_LIMIT {
        return Err("The scroll is too far.".to_owned());
    }
    Ok(())
}

/// Shared state of the built-in browser window owned by one `Shell`.
pub struct BrowserHub {
    pub state: Rc<RefCell<BrowserSessionState>>,
    pending_events: Rc<RefCell<Vec<(WebviewChannel, Value)>>>,
    webview: RefCell<Rc<dyn Webview>>,
    subscribers_installed: RefCell<bool>,
    page_stop: RefCell<Option<Box<dyn FnOnce()>>>,
    closed_stop: RefCell<Option<Box<dyn FnOnce()>>>,
    /// Since when the window rests though its page has not arrived.
    at_rest_since: Cell<Option<Instant>>,
    load_failed: Cell<bool>,
}

/// A load that starts leaves the window at rest for a moment.
const REST_BEFORE_FAILURE: Duration = Duration::from_millis(900);

impl Default for BrowserHub {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserHub {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Rc::new(RefCell::new(BrowserSessionState::default())),
            pending_events: Rc::new(RefCell::new(Vec::new())),
            webview: RefCell::new(default_webview()),
            subscribers_installed: RefCell::new(false),
            page_stop: RefCell::new(None),
            closed_stop: RefCell::new(None),
            at_rest_since: Cell::new(None),
            load_failed: Cell::new(false),
        }
    }

    /// Replaces the backing webview (used by headless flows and tests).
    pub fn set_webview(&self, webview: Rc<dyn Webview>) {
        *self.page_stop.borrow_mut() = None;
        *self.closed_stop.borrow_mut() = None;
        *self.subscribers_installed.borrow_mut() = false;
        self.pending_events.borrow_mut().clear();
        *self.webview.borrow_mut() = webview;
        self.ensure_listeners();
    }

    pub fn webview(&self) -> Rc<dyn Webview> {
        self.ensure_listeners();
        Rc::clone(&self.webview.borrow())
    }

    fn apply_event(state: &mut BrowserSessionState, channel: WebviewChannel, payload: &Value) {
        match channel {
            WebviewChannel::Page => {
                let url = payload
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let title = payload
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                mark_page_loaded(state, &app_browser::state::BrowserPageReport { url, title });
            }
            WebviewChannel::Closed => mark_closed(state),
        }
    }

    pub fn ensure_listeners(&self) {
        if *self.subscribers_installed.borrow() {
            return;
        }
        *self.subscribers_installed.borrow_mut() = true;
        let webview = Rc::clone(&self.webview.borrow());
        let page_state = Rc::clone(&self.state);
        let page_pending = Rc::clone(&self.pending_events);
        if let Ok(stop) = webview.listen(
            WebviewChannel::Page,
            Box::new(move |payload| {
                if let Ok(mut st) = page_state.try_borrow_mut() {
                    Self::apply_event(&mut st, WebviewChannel::Page, &payload);
                } else {
                    page_pending
                        .borrow_mut()
                        .push((WebviewChannel::Page, payload));
                }
            }),
        ) {
            *self.page_stop.borrow_mut() = Some(stop);
        }
        let closed_state = Rc::clone(&self.state);
        let closed_pending = Rc::clone(&self.pending_events);
        if let Ok(stop) = webview.listen(
            WebviewChannel::Closed,
            Box::new(move |payload| {
                if let Ok(mut st) = closed_state.try_borrow_mut() {
                    Self::apply_event(&mut st, WebviewChannel::Closed, &payload);
                } else {
                    closed_pending
                        .borrow_mut()
                        .push((WebviewChannel::Closed, payload));
                }
            }),
        ) {
            *self.closed_stop.borrow_mut() = Some(stop);
        }
    }

    /// Delivers queued window events and timers to the session state.
    pub fn pump(&self) {
        self.ensure_listeners();
        let pending = std::mem::take(&mut *self.pending_events.borrow_mut());
        if !pending.is_empty()
            && let Ok(mut st) = self.state.try_borrow_mut()
        {
            for (channel, payload) in pending {
                Self::apply_event(&mut st, channel, &payload);
            }
        }
        self.webview.borrow().pump();
        let pending_after = std::mem::take(&mut *self.pending_events.borrow_mut());
        if !pending_after.is_empty()
            && let Ok(mut st) = self.state.try_borrow_mut()
        {
            for (channel, payload) in pending_after {
                Self::apply_event(&mut st, channel, &payload);
            }
        }
        self.notice_failed_load();
    }

    /// The window rests and the page never came: the load failed.
    fn notice_failed_load(&self) {
        let rests = self.state.try_borrow().is_ok_and(|state| state.loading)
            && self.webview.borrow().at_rest() == Some(true);
        if !rests {
            self.at_rest_since.set(None);
            return;
        }
        let since = self.at_rest_since.get().unwrap_or_else(Instant::now);
        self.at_rest_since.set(Some(since));
        if since.elapsed() >= REST_BEFORE_FAILURE
            && let Ok(mut state) = self.state.try_borrow_mut()
        {
            mark_load_failed(&mut state);
            self.at_rest_since.set(None);
            self.load_failed.set(true);
        }
    }

    /// Whether a load failed since this was asked last.
    pub fn take_load_failed(&self) -> bool {
        self.load_failed.take()
    }

    /// Closes the browser window if open and clears session state.
    pub fn close(&self) -> Result<(), String> {
        let webview = self.webview();
        let res = app_browser::window::close_browser_window(webview.as_ref());
        self.pending_events.borrow_mut().clear();
        mark_closed(&mut self.state.borrow_mut());
        res
    }
}

/// Returns the platform webview.
#[cfg(target_os = "macos")]
fn default_webview() -> Rc<dyn Webview> {
    Rc::new(macos::WryBrowserWebview::new())
}

#[cfg(not(target_os = "macos"))]
fn default_webview() -> Rc<dyn Webview> {
    Rc::new(portable::PortableBrowserWebview::new())
}

/// Converts a `scene_graph` `PluginDataEntry` slice to `app_browser`'s shape.
pub fn to_app_plugin_data(entries: &[PluginDataEntry]) -> Vec<AppPluginDataEntry> {
    entries
        .iter()
        .map(|e| AppPluginDataEntry {
            plugin_id: e.plugin_id.spelled(),
            key: e.key.spelled(),
            value: e.value.spelled(),
        })
        .collect()
}

/// Converts `app_browser`'s `PluginDataEntry` slice back to `scene_graph`.
pub fn from_app_plugin_data(entries: &[AppPluginDataEntry]) -> Vec<PluginDataEntry> {
    entries
        .iter()
        .map(|e| PluginDataEntry {
            plugin_id: JsString::from(e.plugin_id.as_str()),
            key: JsString::from(e.key.as_str()),
            value: JsString::from(e.value.as_str()),
        })
        .collect()
}

fn fills_to_json(fills: &[Fill]) -> Vec<Value> {
    if fills.is_empty() {
        return Vec::new();
    }
    let encoded = encode_node_patch(&NodePatch(vec![NodeField::Fills(Slot::Value(
        fills.to_vec(),
    ))]));
    serde_json::from_str::<Value>(&encoded)
        .ok()
        .and_then(|v| v.get("fills").and_then(Value::as_array).cloned())
        .unwrap_or_default()
}

pub(crate) fn image_fills_patch(hash: &str) -> Result<Vec<NodeField>, String> {
    let payload = json!({
        "fills": [{
            "type": "IMAGE",
            "imageHash": hash,
            "imageScaleMode": "FILL",
            "color": { "r": 0.0, "g": 0.0, "b": 0.0, "a": 0.0 },
            "opacity": 1.0,
            "visible": true
        }]
    })
    .to_string();
    decode_node_patch(&payload)
        .map(|p| p.0)
        .map_err(|e| e.to_string())
}

fn is_importable_raster(mime: &str) -> bool {
    matches!(
        mime,
        "image/png" | "image/jpeg" | "image/webp" | "image/gif"
    )
}

/// `BrowserCanvas` over the real desktop `App` (image placement & web capture paste).
pub struct AppBrowserCanvas<'a> {
    pub app: &'a mut App,
    pub clipboard: &'a mut DesktopClipboard,
    /// What the person is told of a capture: an error when nothing came in.
    pub told: Option<(NoticeLevel, String)>,
}

impl BrowserCanvas for AppBrowserCanvas<'_> {
    fn place_image_files(
        &mut self,
        files: &[BrowserImageFile],
        cx: f64,
        cy: f64,
    ) -> Result<(), String> {
        if self.clipboard.of_agent
            && let Some(refused) = too_deep_here(self.app, 1)
        {
            return Err(refused);
        }
        let files: Vec<PlacedFile> = files
            .iter()
            .filter(|file| is_importable_raster(&file.mime_type))
            .map(|file| PlacedFile {
                name: file.name.clone(),
                type_: file.mime_type.clone(),
                bytes: file.bytes.clone(),
            })
            .collect();
        place_files(self.app, &files, cx, cy).map(|_| ())
    }

    fn paste_web_clipboard_html(&mut self, html: &str) -> Result<bool, String> {
        let (drawn, notices) = run_paste_capture(self.app, self.clipboard, html);
        if let Some(refused) = self.clipboard.refused.take() {
            return Err(refused);
        }
        if let Some(notice) = notices.first() {
            self.told = Some((notice.level, notice_text(notice)));
            // The shared paste says of a page it could not read that it dealt with it.
            if notice.level == NoticeLevel::Error {
                return Err(notice.message_en());
            }
        }
        if drawn {
            self.app.dirty = true;
        }
        Ok(drawn)
    }
}

/// `BrowserEditor` over the real desktop `App` (for creating/refreshing snapshot layers).
pub struct AppBrowserEditor<'a> {
    pub app: &'a mut App,
    pending_label: Option<String>,
}

impl<'a> AppBrowserEditor<'a> {
    pub fn new(app: &'a mut App) -> Self {
        Self {
            app,
            pending_label: None,
        }
    }
}

fn node_snapshot(node: &SceneNode) -> NodeSnapshot {
    let plugin_data = node
        .plugin_data
        .value()
        .map(|list| to_app_plugin_data(list))
        .unwrap_or_default();
    let fills = node
        .fills
        .value()
        .map(|list| fills_to_json(list))
        .unwrap_or_default();
    NodeSnapshot { plugin_data, fills }
}

impl BrowserEditor for AppBrowserEditor<'_> {
    fn node(&self, node_id: &str) -> Option<NodeSnapshot> {
        self.app
            .document
            .graph()
            .node(&JsString::from(node_id))
            .map(node_snapshot)
    }

    fn current_page_id(&self) -> String {
        self.app.editor.state.current_page_id.spelled()
    }

    fn record_edit(&mut self, label: &str) {
        self.pending_label = Some(label.to_owned());
    }

    fn store_image(&mut self, hash: &str, png: &[u8]) {
        self.app
            .document
            .graph_mut()
            .set_image(JsString::from(hash), png.to_vec());
    }

    fn create_image_node(&mut self, kind: &str, page_id: &str, props: ImageNodeProps) -> String {
        let mut obj = Map::new();
        obj.insert("name".into(), Value::String(props.name));
        obj.insert("x".into(), Value::from(props.x));
        obj.insert("y".into(), Value::from(props.y));
        obj.insert("width".into(), Value::from(props.width));
        obj.insert("height".into(), Value::from(props.height));
        obj.insert("fills".into(), Value::Array(props.fills));
        let patch = decode_node_patch(&Value::Object(obj).to_string()).unwrap_or_default();
        let mut fields = patch.0;
        fields.push(NodeField::Plugindata(Slot::Value(from_app_plugin_data(
            &props.plugin_data,
        ))));
        let full_patch = NodePatch(fields);
        let parent = JsString::from(page_id);
        let prev_selection = self.app.editor.state.selected_ids.clone();
        match self
            .app
            .document
            .graph_mut()
            .create_node(kind, &parent, &full_patch)
        {
            Ok(id) => {
                let undo_label = JsString::from(
                    self.pending_label
                        .take()
                        .unwrap_or_else(|| "Create browser snapshot".to_owned())
                        .as_str(),
                );
                let created_id = id.clone();
                let crate::App {
                    document, editor, ..
                } = self.app;
                let created = document.graph().node(&id).cloned();
                editor.push_undo_entry(
                    document.graph_mut(),
                    &undo_label,
                    move |ed, g| {
                        bring_back(g, created.as_slice())?;
                        ed.set_selected_ids(
                            created
                                .iter()
                                .filter_map(|node| node.id.value().cloned())
                                .collect(),
                        );
                        Ok(())
                    },
                    move |ed, g| {
                        let _ = g.delete_node(&created_id);
                        ed.set_selected_ids(prev_selection.clone());
                        Ok(())
                    },
                );
                self.app.dirty = true;
                id.spelled()
            }
            Err(_) => String::new(),
        }
    }

    fn update_node(&mut self, node_id: &str, patch: AppNodePatch) {
        let target = JsString::from(node_id);
        let mut obj = Map::new();
        if let Some(w) = patch.width {
            obj.insert("width".into(), Value::from(w));
        }
        if let Some(h) = patch.height {
            obj.insert("height".into(), Value::from(h));
        }
        if let Some(fills) = patch.fills {
            obj.insert("fills".into(), Value::Array(fills));
        }
        let mut fields = decode_node_patch(&Value::Object(obj).to_string())
            .map(|p| p.0)
            .unwrap_or_default();
        if let Some(plugin_data) = patch.plugin_data {
            fields.push(NodeField::Plugindata(Slot::Value(from_app_plugin_data(
                &plugin_data,
            ))));
        }
        let full_patch = NodePatch(fields);
        let label = JsString::from(
            self.pending_label
                .take()
                .unwrap_or_else(|| "Refresh browser snapshot".to_owned())
                .as_str(),
        );
        let crate::App {
            document, editor, ..
        } = self.app;
        if editor
            .update_node_with_undo(document.graph_mut(), &target, &full_patch, label)
            .is_ok()
        {
            self.app.dirty = true;
        }
    }

    fn update_plugin_data_with_undo(
        &mut self,
        node_id: &str,
        plugin_data: Vec<AppPluginDataEntry>,
        label: &str,
    ) {
        let target = JsString::from(node_id);
        let patch = NodePatch(vec![NodeField::Plugindata(Slot::Value(
            from_app_plugin_data(&plugin_data),
        ))]);
        let crate::App {
            document, editor, ..
        } = self.app;
        if editor
            .update_node_with_undo(document.graph_mut(), &target, &patch, JsString::from(label))
            .is_ok()
        {
            self.app.dirty = true;
        }
    }

    fn select(&mut self, ids: &[String]) {
        let selected: Vec<JsString> = ids.iter().map(|id| JsString::from(id.as_str())).collect();
        self.app.editor.set_selected_ids(selected);
        self.app.dirty = true;
    }
}

/// Thread-local dispatch context installed while `pairdraw-mcp-host` runs a `browser` tool call
/// on the UI thread, letting the `Send` [`DesktopBrowserApp`] proxy mutate the real `App` and
/// shared [`BrowserHub`] with zero `unsafe` and zero graph cloning.
pub struct ActiveBrowserDispatch {
    pub app: Rc<RefCell<App>>,
    pub browser: Rc<BrowserHub>,
    pub clipboard: Rc<RefCell<DesktopClipboard>>,
    pub target_json: Value,
    pub edited: Arc<AtomicBool>,
}

thread_local! {
    static ACTIVE_DISPATCH: RefCell<Option<ActiveBrowserDispatch>> = const { RefCell::new(None) };
}

/// RAII guard restoring the previous dispatch context on drop.
pub struct BrowserDispatchGuard {
    prev: Option<ActiveBrowserDispatch>,
}

impl BrowserDispatchGuard {
    pub fn enter(ctx: ActiveBrowserDispatch) -> Self {
        let prev = ACTIVE_DISPATCH.with(|slot| slot.borrow_mut().replace(ctx));
        Self { prev }
    }
}

impl Drop for BrowserDispatchGuard {
    fn drop(&mut self) {
        let prev = self.prev.take();
        ACTIVE_DISPATCH.with(|slot| {
            *slot.borrow_mut() = prev;
        });
    }
}

/// `pairdraw_mcp_host::BrowserApp` proxy backed by the window's active [`BrowserHub`] and `App`.
#[derive(Default)]
pub struct DesktopBrowserApp;

impl BrowserApp for DesktopBrowserApp {
    fn call(&mut self, command: &str, args: Value) -> Result<BrowserReply, String> {
        let ctx_opt = ACTIVE_DISPATCH.with(|slot| slot.borrow_mut().take());
        let Some(ctx) = ctx_opt else {
            return Err("The browser window is not open.".to_owned());
        };
        let outcome = run_desktop_browser_command(&ctx, command, &args);
        ACTIVE_DISPATCH.with(|slot| {
            *slot.borrow_mut() = Some(ctx);
        });
        outcome
    }
}

/// Whether a command waits for the person to click an element of the page.
fn picks_an_element(command: &str, args: &Value) -> bool {
    command == "browser_element"
        || matches!(
            command,
            "browser_screenshot" | "browser_screenshot_to_canvas"
        ) && args.get("kind").and_then(Value::as_str) == Some("element")
}

fn run_desktop_browser_command(
    ctx: &ActiveBrowserDispatch,
    command: &str,
    args: &Value,
) -> Result<BrowserReply, String> {
    let webview = PageOfCall(ctx.browser.webview());
    if command == "browser_snapshot" {
        let node_id = args
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty());
        let now_iso = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let outcome = {
            let mut app = ctx.app.borrow_mut();
            let mut editor = AppBrowserEditor::new(&mut app);
            match node_id {
                Some(id) => refresh_snapshot(&mut editor, id, &ctx.browser),
                None => {
                    let state = ctx.browser.state.borrow();
                    create_browser_node(&mut editor, &webview, &state, true, &now_iso)
                }
            }
        };
        return match outcome {
            BrowserNodeOutcome::Ok { id } => {
                ctx.edited.store(true, Ordering::Release);
                Ok(BrowserReply {
                    result: json!({ "id": id }),
                    target: Some(ctx.target_json.clone()),
                })
            }
            BrowserNodeOutcome::Err { error } => Err(browser_node_failure_heading(
                &error,
                &app_browser::node::failure::browser_node_failure_english(),
            )),
        };
    }

    if picks_an_element(command, args) && ctx.browser.state.borrow().open {
        if later::is_held() {
            let hub = Rc::clone(&ctx.browser);
            let picked = later::look_for("an element of the page".to_owned(), || {
                move || hub.webview().pick().then_some(())
            });
            if picked.is_none() && later::lacks() {
                return Err("The person has not picked an element yet".to_owned());
            }
        } else {
            webview.0.pick();
        }
    }

    let edits = matches!(command, "browser_element" | "browser_screenshot_to_canvas");
    let result = {
        let mut app = ctx.app.borrow_mut();
        let mut clipboard = ctx.clipboard.borrow_mut();
        let mut canvas = AppBrowserCanvas {
            app: &mut app,
            clipboard: &mut clipboard,
            told: None,
        };
        let mut state = ctx.browser.state.borrow_mut();
        run_window_command(command, args, true, &mut state, &webview, &mut canvas)?
    };
    if edits {
        ctx.edited.store(true, Ordering::Release);
    }
    Ok(BrowserReply {
        result,
        target: edits.then(|| ctx.target_json.clone()),
    })
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::ptr::NonNull;
    use std::rc::Rc;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use app_browser::act::BrowserActInput;
    use app_browser::webview::{PageAnswer, PageQuestion, ScriptRequest, Webview, WebviewChannel};
    use base64::Engine as _;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly as _};
    use objc2_app_kit::{
        NSBackingStoreType, NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSView, NSWindow,
        NSWindowStyleMask,
    };
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::{NSData, NSDictionary, NSError, NSString};
    use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};
    use raw_window_handle::{
        AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle,
    };
    use serde::Deserialize;
    use serde_json::{Value, json};
    use url::Url;
    use wry::WebViewBuilderExtDarwin as _;
    use wry::WebViewExtMacOS as _;
    use wry::{NewWindowResponse, PageLoadEvent, WebView as WryWebView, WebViewBuilder};

    use super::asking::{Title, a_moment, look, title_in};
    use super::{
        ACT_WAIT, BROWSER_DATA_STORE, CAPTURE_RESULT_LIMIT, CAPTURE_WAIT, DEFAULT_BROWSER_HEIGHT,
        DEFAULT_BROWSER_WIDTH, ElementPick, KEY_LIMIT, MARK_WAIT, PAGE_METRICS, PICK_CANCELLED,
        POLL_PAUSE, PROBE_WAIT, READ_WAIT, ShotArea, ShotKind, ShotRect, TEXT_LIMIT, act_script,
        browser_navigation_allowed, browser_url, capped_document, capped_element, capture_call,
        capture_html, delete_slot_script, element_call, grown_frame, in_points, mark_script,
        page_text_script, read_outcome, read_script, read_slot_script, scroll_ok, selector_ok,
        shot_kind, slot_name, start_script,
    };
    use crate::run_loop;

    struct BrowserWindowHost {
        window: Retained<NSWindow>,
        content_view: Retained<NSView>,
    }

    impl HasWindowHandle for BrowserWindowHost {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let ptr = Retained::as_ptr(&self.content_view).cast_mut().cast();
            let non_null = NonNull::new(ptr).ok_or(HandleError::Unavailable)?;
            let handle = AppKitWindowHandle::new(non_null);
            // SAFETY: `self.content_view` is kept alive by `self.window` for at least `&self`.
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(handle)) })
        }
    }

    struct BrowserInstance {
        webview: WryWebView,
        host: BrowserWindowHost,
        zoom: f64,
        desktop_size: Option<(f64, f64)>,
        last_bounds: (f64, f64),
    }

    impl Drop for BrowserInstance {
        fn drop(&mut self) {
            self.host.window.orderOut(None);
            self.host.window.close();
        }
    }

    struct ListenerEntry {
        id: u64,
        channel: WebviewChannel,
        handler: Box<dyn FnMut(Value) + 'static>,
    }

    struct TimerEntry {
        id: u64,
        fire_at: Instant,
        cb: Option<Box<dyn FnOnce() + 'static>>,
    }

    struct QueuedEvent {
        channel: WebviewChannel,
        payload: Value,
    }

    struct Inner {
        instance: Option<BrowserInstance>,
        listeners: Vec<ListenerEntry>,
        next_listener_id: u64,
        timers: Vec<TimerEntry>,
        next_timer_id: u64,
        events: VecDeque<QueuedEvent>,
        /// The question to a page that reported no title.
        title: Option<Title>,
        last_title: String,
    }

    #[derive(Clone)]
    pub struct WryBrowserWebview {
        inner: Rc<RefCell<Inner>>,
        pick: Rc<RefCell<Option<ElementPick>>>,
    }

    impl WryBrowserWebview {
        pub fn new() -> Self {
            Self {
                inner: Rc::new(RefCell::new(Inner {
                    instance: None,
                    listeners: Vec::new(),
                    next_listener_id: 1,
                    timers: Vec::new(),
                    next_timer_id: 1,
                    events: VecDeque::new(),
                    title: None,
                    last_title: String::new(),
                })),
                pick: Rc::default(),
            }
        }

        fn ensure_sync_bounds(&self) {
            let mut inner = self.inner.borrow_mut();
            let Some(inst) = inner.instance.as_mut() else {
                return;
            };
            let bounds = inst.host.content_view.bounds();
            let (w, h) = (bounds.size.width.max(1.0), bounds.size.height.max(1.0));
            if (w - inst.last_bounds.0).abs() > 0.5 || (h - inst.last_bounds.1).abs() > 0.5 {
                let _ = inst.webview.set_bounds(wry::Rect {
                    position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(0.0, 0.0)),
                    size: wry::dpi::Size::Logical(wry::dpi::LogicalSize::new(w, h)),
                });
                inst.last_bounds = (w, h);
            }
        }

        /// The event whose turn it is. A page that reported no title is asked for it, and its report waits for the answer
        /// while the window works on, until something newer is there to report.
        fn next_event(&self) -> Option<QueuedEvent> {
            let (untitled, newest) = {
                let inner = self.inner.borrow();
                let event = inner.events.front()?;
                let title = event.payload.get("title").and_then(Value::as_str);
                let untitled = inner.instance.is_some()
                    && event.channel == WebviewChannel::Page
                    && title.is_none_or(str::is_empty);
                (untitled, inner.events.len() == 1)
            };
            let asked = self.inner.borrow_mut().title.take();
            let mut title = None;
            if untitled {
                let ask = || Some(Box::pin(title_in(self.ask("document.title").ok()?)) as Title);
                if let Some(mut asked) = asked.or_else(ask) {
                    title = look(asked.as_mut());
                    if title.is_none() && newest {
                        self.inner.borrow_mut().title = Some(asked);
                        return None;
                    }
                }
            }
            let mut event = self.inner.borrow_mut().events.pop_front()?;
            if let (Some(title), Some(report)) = (title, event.payload.as_object_mut()) {
                report.insert("title".into(), Value::String(title));
            }
            Some(event)
        }

        fn dispatch_events(&self) {
            {
                let mut inner = self.inner.borrow_mut();
                if let Some(inst) = &inner.instance
                    && !inst.host.window.isVisible()
                {
                    inner.instance = None;
                    inner.last_title.clear();
                    inner.events.push_back(QueuedEvent {
                        channel: WebviewChannel::Closed,
                        payload: Value::Null,
                    });
                }
            }
            while let Some(event) = self.next_event() {
                // Take listeners matching the channel, invoke, then restore any still present.
                let mut to_call = Vec::new();
                {
                    let mut inner = self.inner.borrow_mut();
                    let ids: Vec<u64> = inner
                        .listeners
                        .iter()
                        .filter(|l| l.channel == event.channel)
                        .map(|l| l.id)
                        .collect();
                    for id in ids {
                        if let Some(pos) = inner.listeners.iter().position(|l| l.id == id) {
                            to_call.push(inner.listeners.remove(pos));
                        }
                    }
                }
                for mut entry in to_call {
                    (entry.handler)(event.payload.clone());
                    self.inner.borrow_mut().listeners.push(entry);
                }
            }
        }

        fn dispatch_timers(&self) {
            let now = Instant::now();
            let mut due = Vec::new();
            {
                let mut inner = self.inner.borrow_mut();
                let mut i = 0;
                while i < inner.timers.len() {
                    if inner.timers[i].fire_at <= now {
                        due.push(inner.timers.remove(i));
                    } else {
                        i += 1;
                    }
                }
            }
            for mut timer in due {
                if let Some(cb) = timer.cb.take() {
                    cb();
                }
            }
        }

        /// Asks the page something and does not wait for the answer.
        fn ask(&self, script: &str) -> Result<mpsc::Receiver<String>, String> {
            let (tx, rx) = mpsc::channel::<String>();
            let inner = self.inner.borrow();
            let inst = inner
                .instance
                .as_ref()
                .ok_or_else(|| "The browser window is not open".to_owned())?;
            inst.webview
                .evaluate_script_with_callback(script, move |value| {
                    let _ = tx.send(value);
                })
                .map_err(|error| error.to_string())?;
            Ok(rx)
        }

        async fn eval_text(
            &self,
            script: &str,
            timeout: Duration,
            expired: &str,
        ) -> Result<String, String> {
            let rx = self.ask(script)?;
            let deadline = Instant::now() + timeout;
            loop {
                match rx.try_recv() {
                    Ok(value) => {
                        return serde_json::from_str::<String>(&value)
                            .map_err(|_| "The page returned nothing".to_owned());
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        return Err("The page did not answer".to_owned());
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        if Instant::now() >= deadline {
                            return Err(expired.to_owned());
                        }
                        a_moment().await;
                    }
                }
            }
        }

        async fn eval_awaited(
            &self,
            body: &str,
            wait: Duration,
            expired: &str,
            limit: usize,
        ) -> Result<String, String> {
            let slot = slot_name()?;
            let read = read_slot_script(&slot)?;
            let start = start_script(&slot, body)?;
            let deadline = Instant::now() + wait;
            let _ = self.eval_text(&start, wait, expired).await?;
            let outcome = loop {
                if Instant::now() >= deadline {
                    break Err(expired.to_owned());
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                let reported = match self.eval_text(&read, remaining, expired).await {
                    Ok(r) => r,
                    Err(err) => break Err(err),
                };
                match read_outcome(&reported, limit) {
                    Ok(Some(value)) => break Ok(value),
                    Ok(None) => {
                        let sleep_until = Instant::now() + POLL_PAUSE;
                        while Instant::now() < sleep_until && Instant::now() < deadline {
                            a_moment().await;
                        }
                    }
                    Err(err) => break Err(err),
                }
            };
            if outcome.is_err()
                && let Ok(script) = delete_slot_script(&slot)
            {
                let _ = self
                    .eval_text(&script, Duration::from_secs(2), expired)
                    .await;
            }
            outcome
        }

        /// What the person picked, which is then used up.
        fn picked(&self) -> Result<String, String> {
            let pick = self.pick.borrow_mut().take();
            pick.ok_or_else(|| PICK_CANCELLED.to_owned())?
                .selector(&|script| self.ask(script))
        }

        async fn page_area(&self, kind: ShotKind, zoom: f64) -> Result<ShotArea, String> {
            let reported = self
                .eval_text(
                    PAGE_METRICS,
                    Duration::from_secs(10),
                    "The page did not answer in time.",
                )
                .await?;
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct PageMetrics {
                width: f64,
                height: f64,
                view_width: f64,
                view_height: f64,
            }
            let page: PageMetrics =
                serde_json::from_str(&reported).map_err(|_| "The page has no size".to_owned())?;
            if kind == ShotKind::Full {
                return Ok(ShotArea::Page(capped_document(
                    page.width * zoom,
                    page.height * zoom,
                    page.view_height * zoom,
                )?));
            }
            Ok(ShotArea::Rect(in_points(
                ShotRect {
                    x: 0.0,
                    y: 0.0,
                    width: page.view_width,
                    height: page.view_height,
                },
                zoom,
            )))
        }

        async fn element_rect(&self, zoom: f64) -> Result<ShotRect, String> {
            let selector = self.picked()?;
            let quoted = serde_json::to_string(&selector).map_err(|error| error.to_string())?;
            let script = format!(
                "(() => {{ const el = document.querySelector({quoted}); if (!el) return \"\"; el.scrollIntoView({{block:\"nearest\",inline:\"nearest\"}}); const r = el.getBoundingClientRect(); return JSON.stringify({{x:r.x,y:r.y,width:r.width,height:r.height,viewWidth:innerWidth}}); }})()"
            );
            let reported = self
                .eval_text(
                    &script,
                    Duration::from_secs(10),
                    "The page did not answer in time.",
                )
                .await?;
            if reported.is_empty() {
                return Err("The element is not on the page".to_owned());
            }
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct ElementBox {
                x: f64,
                y: f64,
                width: f64,
                height: f64,
                view_width: f64,
            }
            let view: ElementBox = serde_json::from_str(&reported)
                .map_err(|_| "The element has no size".to_owned())?;
            let rect = in_points(
                ShotRect {
                    x: view.x,
                    y: view.y,
                    width: view.width,
                    height: view.height,
                },
                zoom,
            );
            capped_element(rect, view.view_width * zoom)
        }

        async fn capture_png(&self, area: ShotArea) -> Result<Vec<u8>, String> {
            let mtm = MainThreadMarker::new()
                .ok_or_else(|| "The snapshot left the main thread".to_owned())?;
            let (tx, rx) = mpsc::channel::<Result<Vec<u8>, String>>();
            let wk: Retained<WKWebView> = {
                let inner = self.inner.borrow();
                let inst = inner
                    .instance
                    .as_ref()
                    .ok_or_else(|| "The browser window is not open".to_owned())?;
                Retained::into_super(inst.webview.webview())
            };
            // SAFETY: main-thread WKSnapshotConfiguration creation and snapshot scheduling.
            unsafe {
                let config = WKSnapshotConfiguration::new(mtm);
                let shown = wk.frame();
                let rect = match area {
                    ShotArea::Rect(rect) => rect,
                    ShotArea::Page(page) => {
                        let (width, height, kept) =
                            grown_frame(shown.size.width, shown.size.height, page);
                        let flipped = wk.superview().is_some_and(|parent| parent.isFlipped());
                        let top = if flipped {
                            shown.origin.y
                        } else {
                            shown.origin.y + shown.size.height - height
                        };
                        wk.setFrame(CGRect {
                            origin: CGPoint {
                                x: shown.origin.x,
                                y: top,
                            },
                            size: CGSize { width, height },
                        });
                        kept
                    }
                };
                config.setRect(CGRect {
                    origin: CGPoint {
                        x: rect.x,
                        y: rect.y,
                    },
                    size: CGSize {
                        width: rect.width,
                        height: rect.height,
                    },
                });
                let grown = matches!(area, ShotArea::Page(_)).then(|| wk.clone());
                let block = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
                    if let Some(view) = &grown {
                        view.setFrame(shown);
                    }
                    let _ = tx.send(read_image(image, error));
                });
                wk.takeSnapshotWithConfiguration_completionHandler(Some(&config), &block);
            }
            let deadline = Instant::now() + CAPTURE_WAIT;
            loop {
                match rx.try_recv() {
                    Ok(result) => return result,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        return Err("The page did not answer".to_owned());
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        if Instant::now() >= deadline {
                            return Err("The snapshot timed out".to_owned());
                        }
                        a_moment().await;
                    }
                }
            }
        }

        async fn run_act(&self, input: &BrowserActInput) -> Result<String, String> {
            match input.kind.as_str() {
                "click" => {
                    selector_ok(&input.selector, true)?;
                    self.eval_text(
                        &act_script(
                            &json!({ "kind": "click", "selector": input.selector }).to_string(),
                        ),
                        ACT_WAIT,
                        "The action timed out.",
                    )
                    .await
                }
                "type" => {
                    selector_ok(&input.selector, true)?;
                    if input.text.len() > TEXT_LIMIT {
                        return Err("The text is too long.".to_owned());
                    }
                    self.eval_text(
                        &act_script(
                            &json!({ "kind": "type", "selector": input.selector, "text": input.text })
                                .to_string(),
                        ),
                        ACT_WAIT,
                        "The action timed out.",
                    ).await
                }
                "key" => {
                    selector_ok(&input.selector, true)?;
                    if input.key.is_empty() {
                        return Err("The key is missing.".to_owned());
                    }
                    if input.key.len() > KEY_LIMIT {
                        return Err("The key is too long.".to_owned());
                    }
                    self.eval_text(
                        &act_script(
                            &json!({ "kind": "key", "selector": input.selector, "key": input.key })
                                .to_string(),
                        ),
                        ACT_WAIT,
                        "The action timed out.",
                    )
                    .await
                }
                "scroll" => {
                    selector_ok(&input.selector, true)?;
                    scroll_ok(input.dx, input.dy)?;
                    self.eval_text(
                        &act_script(
                            &json!({ "kind": "scroll", "selector": input.selector, "dx": input.dx, "dy": input.dy })
                                .to_string(),
                        ),
                        ACT_WAIT,
                        "The action timed out.",
                    ).await
                }
                "wait-selector" => {
                    selector_ok(&input.selector, true)?;
                    let script = act_script(
                        &json!({ "kind": "probe-selector", "selector": input.selector })
                            .to_string(),
                    );
                    let deadline = Instant::now() + ACT_WAIT;
                    loop {
                        if self
                            .eval_text(&script, PROBE_WAIT, "The action timed out.")
                            .await?
                            == "yes"
                        {
                            return Ok("{\"code\":\"ok\"}".to_owned());
                        }
                        if Instant::now() >= deadline {
                            return Err("The action timed out.".to_owned());
                        }
                        let pause_until = Instant::now() + POLL_PAUSE;
                        while Instant::now() < pause_until && Instant::now() < deadline {
                            a_moment().await;
                        }
                    }
                }
                "wait-navigation" => {
                    let script = act_script(&json!({ "kind": "probe-href" }).to_string());
                    let started = self
                        .eval_text(&script, PROBE_WAIT, "The action timed out.")
                        .await?;
                    let deadline = Instant::now() + ACT_WAIT;
                    loop {
                        if self
                            .eval_text(&script, PROBE_WAIT, "The action timed out.")
                            .await?
                            != started
                        {
                            return Ok("{\"code\":\"ok\"}".to_owned());
                        }
                        if Instant::now() >= deadline {
                            return Err("The action timed out.".to_owned());
                        }
                        let pause_until = Instant::now() + POLL_PAUSE;
                        while Instant::now() < pause_until && Instant::now() < deadline {
                            a_moment().await;
                        }
                    }
                }
                _ => Err("The action is not one the browser can run.".to_owned()),
            }
        }

        /// For who cannot come back later. The page's events run meanwhile, the app's own do not.
        fn wait_for<T>(&self, answer: impl Future<Output = T>) -> T {
            let mut answer = std::pin::pin!(answer);
            loop {
                match look(answer.as_mut()) {
                    Some(answer) => return answer,
                    None => run_loop::turn(),
                }
            }
        }

        async fn page_answer(&self, request: &ScriptRequest) -> Result<Value, String> {
            let text = match request {
                ScriptRequest::ReadElement { selector } => {
                    selector_ok(selector, true)?;
                    let req = json!({ "kind": "element", "selector": selector }).to_string();
                    self.eval_text(
                        &read_script(&req),
                        READ_WAIT,
                        "The page did not answer in time.",
                    )
                    .await?
                }
                ScriptRequest::ReadOutline => {
                    let req = json!({ "kind": "outline" }).to_string();
                    self.eval_text(
                        &read_script(&req),
                        READ_WAIT,
                        "The page did not answer in time.",
                    )
                    .await?
                }
                ScriptRequest::Act(input) => self.run_act(input).await?,
                ScriptRequest::MarkElement { selector } => {
                    selector_ok(selector, false)?;
                    let req = if selector.is_empty() {
                        json!({ "action": "clear" }).to_string()
                    } else {
                        json!({ "action": "show", "selector": selector }).to_string()
                    };
                    self.eval_text(
                        &mark_script(&req),
                        MARK_WAIT,
                        "The page did not answer in time.",
                    )
                    .await?
                }
                ScriptRequest::CapturePage => capture_html(
                    self.eval_awaited(
                        &capture_call("__pairdrawCapturePage()"),
                        CAPTURE_WAIT,
                        "The capture timed out",
                        CAPTURE_RESULT_LIMIT,
                    )
                    .await?,
                )?,
                ScriptRequest::CaptureElement => {
                    let selector = self.picked()?;
                    capture_html(
                        self.eval_awaited(
                            &capture_call(&element_call(&selector)?),
                            CAPTURE_WAIT,
                            "The capture timed out",
                            CAPTURE_RESULT_LIMIT,
                        )
                        .await?,
                    )?
                }
                ScriptRequest::PageText => {
                    self.eval_text(
                        page_text_script(),
                        READ_WAIT,
                        "The page did not answer in time.",
                    )
                    .await?
                }
            };
            Ok(Value::String(text))
        }

        async fn picture(&self, kind: &str) -> Result<Value, String> {
            let zoom = self
                .inner
                .borrow()
                .instance
                .as_ref()
                .ok_or_else(|| "The browser window is not open".to_owned())?
                .zoom;
            let zoom = if zoom.is_finite() && zoom > 0.0 {
                zoom
            } else {
                1.0
            };
            let area = match shot_kind(kind)? {
                ShotKind::Element => ShotArea::Rect(self.element_rect(zoom).await?),
                other => self.page_area(other, zoom).await?,
            };
            let bytes = self.capture_png(area).await?;
            Ok(Value::String(
                base64::engine::general_purpose::STANDARD.encode(bytes),
            ))
        }
    }

    impl Webview for WryBrowserWebview {
        fn open(&self, url: &str) -> Result<(), String> {
            let parsed = browser_url(url)?;
            {
                let inner = self.inner.borrow();
                if let Some(inst) = &inner.instance {
                    inst.webview
                        .load_url(parsed.as_str())
                        .map_err(|error| error.to_string())?;
                    inst.host.window.makeKeyAndOrderFront(None);
                    return Ok(());
                }
            }
            let mtm = MainThreadMarker::new()
                .ok_or_else(|| "The built-in browser must open on the main thread.".to_owned())?;
            let rect = CGRect::new(
                CGPoint::new(120.0, 120.0),
                CGSize::new(DEFAULT_BROWSER_WIDTH, DEFAULT_BROWSER_HEIGHT),
            );
            let style = NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Miniaturizable
                | NSWindowStyleMask::Resizable;
            // SAFETY: main-thread AppKit construction for the standalone browser window.
            let window = unsafe {
                let win = NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    rect,
                    style,
                    NSBackingStoreType::Buffered,
                    false,
                );
                win.setReleasedWhenClosed(false);
                win.setTitle(&NSString::from_str("Browser"));
                win.makeKeyAndOrderFront(None);
                win
            };
            let content_view = window
                .contentView()
                .ok_or_else(|| "Browser NSWindow has no content view.".to_owned())?;
            let host = BrowserWindowHost {
                window,
                content_view,
            };

            let inner_for_title = Rc::clone(&self.inner);
            let inner_for_load = Rc::clone(&self.inner);
            let webview = WebViewBuilder::new()
                .with_data_store_identifier(BROWSER_DATA_STORE)
                .with_url(parsed.as_str())
                .with_bounds(wry::Rect {
                    position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(0.0, 0.0)),
                    size: wry::dpi::Size::Logical(wry::dpi::LogicalSize::new(
                        DEFAULT_BROWSER_WIDTH,
                        DEFAULT_BROWSER_HEIGHT,
                    )),
                })
                .with_navigation_handler(|raw| {
                    Url::parse(&raw)
                        .map(|u| browser_navigation_allowed(&u))
                        .unwrap_or(false)
                })
                .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
                .with_document_title_changed_handler(move |title| {
                    inner_for_title.borrow_mut().last_title = title;
                })
                .with_on_page_load_handler(move |event, loaded_url| {
                    if matches!(event, PageLoadEvent::Finished) {
                        let mut inner = inner_for_load.borrow_mut();
                        if let Some(inst) = &inner.instance
                            && inst.zoom != 0.0
                            && (inst.zoom - 1.0).abs() > f64::EPSILON
                        {
                            let _ = inst.webview.zoom(inst.zoom);
                        }
                        let title = inner.last_title.clone();
                        inner.events.push_back(QueuedEvent {
                            channel: WebviewChannel::Page,
                            payload: json!({ "url": loaded_url, "title": title }),
                        });
                    }
                })
                .build_as_child(&host)
                .map_err(|error| error.to_string())?;

            self.inner.borrow_mut().instance = Some(BrowserInstance {
                webview,
                host,
                zoom: 1.0,
                desktop_size: None,
                last_bounds: (DEFAULT_BROWSER_WIDTH, DEFAULT_BROWSER_HEIGHT),
            });
            Ok(())
        }

        fn navigate(&self, url: &str) -> Result<(), String> {
            let parsed = browser_url(url)?;
            let inner = self.inner.borrow();
            let inst = inner
                .instance
                .as_ref()
                .ok_or_else(|| "The browser window is not open".to_owned())?;
            inst.webview
                .load_url(parsed.as_str())
                .map_err(|error| error.to_string())
        }

        fn back(&self) -> Result<(), String> {
            let inner = self.inner.borrow();
            let inst = inner
                .instance
                .as_ref()
                .ok_or_else(|| "The browser window is not open".to_owned())?;
            inst.webview
                .evaluate_script("history.back()")
                .map_err(|error| error.to_string())
        }

        fn forward(&self) -> Result<(), String> {
            let inner = self.inner.borrow();
            let inst = inner
                .instance
                .as_ref()
                .ok_or_else(|| "The browser window is not open".to_owned())?;
            inst.webview
                .evaluate_script("history.forward()")
                .map_err(|error| error.to_string())
        }

        fn reload(&self) -> Result<(), String> {
            let inner = self.inner.borrow();
            let inst = inner
                .instance
                .as_ref()
                .ok_or_else(|| "The browser window is not open".to_owned())?;
            inst.webview.reload().map_err(|error| error.to_string())
        }

        fn set_zoom(&self, percent: f64) -> Result<(), String> {
            let zoom = (percent / 100.0).clamp(0.25, 4.0);
            let mut inner = self.inner.borrow_mut();
            let inst = inner
                .instance
                .as_mut()
                .ok_or_else(|| "The browser window is not open".to_owned())?;
            inst.zoom = zoom;
            inst.webview.zoom(zoom).map_err(|error| error.to_string())
        }

        fn set_device(&self, width: f64, height: f64) -> Result<(), String> {
            let mut inner = self.inner.borrow_mut();
            let inst = inner
                .instance
                .as_mut()
                .ok_or_else(|| "The browser window is not open".to_owned())?;
            let (target_w, target_h) = if width > 0.0 && height > 0.0 {
                if inst.desktop_size.is_none() {
                    let bounds = inst.host.content_view.bounds();
                    inst.desktop_size = Some((bounds.size.width, bounds.size.height));
                }
                (width, height)
            } else {
                inst.desktop_size
                    .unwrap_or((DEFAULT_BROWSER_WIDTH, DEFAULT_BROWSER_HEIGHT))
            };
            inst.host
                .window
                .setContentSize(CGSize::new(target_w, target_h));
            inst.webview
                .set_bounds(wry::Rect {
                    position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(0.0, 0.0)),
                    size: wry::dpi::Size::Logical(wry::dpi::LogicalSize::new(target_w, target_h)),
                })
                .map_err(|error| error.to_string())?;
            inst.last_bounds = (target_w, target_h);
            Ok(())
        }

        fn close(&self) -> Result<(), String> {
            let mut inner = self.inner.borrow_mut();
            if inner.instance.take().is_none() {
                return Err("The browser window is not open".to_owned());
            }
            inner.last_title.clear();
            inner.events.push_back(QueuedEvent {
                channel: WebviewChannel::Closed,
                payload: Value::Null,
            });
            drop(inner);
            self.dispatch_events();
            Ok(())
        }

        fn evaluate(&self, request: &ScriptRequest) -> Result<Value, String> {
            self.wait_for(self.page_answer(request))
        }

        fn screenshot(&self, kind: &str) -> Result<Value, String> {
            self.wait_for(self.picture(kind))
        }

        fn ask(&self, question: PageQuestion) -> PageAnswer {
            let page = self.clone();
            let mut answer = Box::pin(async move {
                match question {
                    PageQuestion::Script(request) => page.page_answer(&request).await,
                    PageQuestion::Picture(kind) => page.picture(&kind).await,
                }
            });
            Box::new(move || look(answer.as_mut()))
        }

        fn pick(&self) -> bool {
            let ask = |script: &str| self.ask(script);
            let mut pick = self.pick.borrow_mut();
            pick.get_or_insert_with(|| ElementPick::begin(&ask))
                .look(&ask)
        }

        fn end_pick(&self) {
            if let Some(mut pick) = self.pick.borrow_mut().take() {
                pick.stop(&|script| self.ask(script));
            }
        }

        fn listen(
            &self,
            channel: WebviewChannel,
            handler: Box<dyn FnMut(Value) + 'static>,
        ) -> Result<Box<dyn FnOnce()>, String> {
            let mut inner = self.inner.borrow_mut();
            let id = inner.next_listener_id;
            inner.next_listener_id += 1;
            inner.listeners.push(ListenerEntry {
                id,
                channel,
                handler,
            });
            let inner_ref = Rc::clone(&self.inner);
            Ok(Box::new(move || {
                inner_ref.borrow_mut().listeners.retain(|l| l.id != id);
            }))
        }

        fn schedule(&self, ms: f64, on_time: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()> {
            let millis = if ms.is_finite() && ms > 0.0 {
                ms.round() as u64
            } else {
                0
            };
            let mut inner = self.inner.borrow_mut();
            let id = inner.next_timer_id;
            inner.next_timer_id += 1;
            inner.timers.push(TimerEntry {
                id,
                fire_at: Instant::now() + Duration::from_millis(millis),
                cb: Some(on_time),
            });
            let inner_ref = Rc::clone(&self.inner);
            Box::new(move || {
                inner_ref.borrow_mut().timers.retain(|t| t.id != id);
            })
        }

        fn at_rest(&self) -> Option<bool> {
            let inner = self.inner.borrow();
            let page: Retained<WKWebView> =
                Retained::into_super(inner.instance.as_ref()?.webview.webview());
            // SAFETY: read on the main thread, where the window lives.
            let loading = unsafe { page.isLoading() };
            // A page that is asked for its title has come.
            Some(!loading && inner.title.is_none())
        }

        fn pump(&self) {
            run_loop::turn();
            self.ensure_sync_bounds();
            self.dispatch_events();
            self.dispatch_timers();
        }
    }

    fn read_image(image: *mut NSImage, error: *mut NSError) -> Result<Vec<u8>, String> {
        if image.is_null() {
            if error.is_null() {
                return Err("The page returned no picture".to_owned());
            }
            // SAFETY: checked non-null NSError pointer from WKWebView completion handler.
            return Err(unsafe { &*error }.localizedDescription().to_string());
        }
        // SAFETY: checked non-null NSImage pointer from WKWebView completion handler.
        png_bytes(unsafe { &*image })
    }

    fn png_bytes(image: &NSImage) -> Result<Vec<u8>, String> {
        let bitmap = image
            .TIFFRepresentation()
            .and_then(|tiff| NSBitmapImageRep::imageRepWithData(&tiff))
            .ok_or_else(|| "The page returned no picture".to_owned())?;
        let properties = NSDictionary::new();
        // SAFETY: valid PNG file type and empty properties dictionary.
        let data = unsafe {
            bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &properties)
        }
        .ok_or_else(|| "The picture could not be saved as PNG".to_owned())?;
        let bytes = data_bytes(&data);
        if bytes.is_empty() {
            return Err("The picture could not be saved as PNG".to_owned());
        }
        Ok(bytes)
    }

    fn data_bytes(data: &NSData) -> Vec<u8> {
        let length = data.length();
        let mut bytes = vec![0u8; length];
        if length > 0
            && let Some(pointer) = NonNull::new(bytes.as_mut_ptr().cast())
        {
            // SAFETY: `bytes` has capacity and length `length`.
            unsafe { data.getBytes_length(pointer, length) };
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_browser::webview::ScriptRequest;

    /// A window that takes every address and says no more than whether it rests.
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

    #[test]
    fn a_window_that_rests_without_its_page_failed_to_load_it() {
        let hub = BrowserHub::new();
        let window = Rc::new(SilentWebview(Cell::new(false)));
        hub.set_webview(window.clone());
        app_browser::state::mark_navigating(&mut hub.state.borrow_mut(), "https://example.com/");
        let pass_and_pump = || {
            hub.pump();
            if let Some(since) = hub.at_rest_since.get() {
                hub.at_rest_since
                    .set(since.checked_sub(REST_BEFORE_FAILURE));
            }
            hub.pump();
        };
        pass_and_pump();
        assert!(hub.state.borrow().loading, "still on its way");
        window.0.set(true);
        hub.pump();
        assert!(hub.state.borrow().loading, "it may only be starting");
        pass_and_pump();
        assert!(!hub.state.borrow().loading);
        assert_eq!(
            hub.state.borrow().url.as_deref(),
            Some("https://example.com/")
        );
        assert!(hub.take_load_failed());
        pass_and_pump();
        assert!(!hub.take_load_failed(), "said once");
    }

    #[test]
    fn url_policy_matches_desktop_browser() {
        assert!(browser_url("https://example.com/").is_ok());
        assert!(browser_url("http://127.0.0.1:8080/page").is_ok());
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,hi",
            "pairdraw://room/1",
            "https://",
            "not a url",
        ] {
            assert!(browser_url(bad).is_err(), "{bad} should be refused");
        }
    }

    #[test]
    fn script_builders_quote_and_bound_inputs() {
        let req =
            json!({ "kind": "element", "selector": "a[href=\"x\"]});alert(1);//" }).to_string();
        let script = read_script(&req);
        assert!(script.contains(r#""selector":"a[href=\"x\"]});alert(1);//""#));
        assert!(capture_html("pairdraw-capture-error:boom".to_owned()) == Err("boom".to_owned()));
        assert!(picked_selector("").is_err());
        assert_eq!(picked_selector("main > h1"), Ok("main > h1"));
        assert!(selector_ok(&"a".repeat(SELECTOR_LIMIT + 1), true).is_err());
        assert!(scroll_ok(SCROLL_LIMIT + 1.0, 0.0).is_err());
        let slot = slot_name().expect("slot");
        assert!(slot.starts_with("__pairdrawAwait"));
        assert_eq!(read_outcome(r#"{"state":"pending"}"#, 64), Ok(None));
        assert_eq!(
            read_outcome(r#"{"state":"done","value":"ok"}"#, 64),
            Ok(Some("ok".to_owned()))
        );
        assert!(
            read_outcome(
                &format!("{{\"state\":\"done\",\"value\":\"{}\"}}", "x".repeat(128)),
                64
            )
            .is_err()
        );
    }

    #[test]
    fn screenshot_caps_match_tauri_browser() {
        assert_eq!(shot_kind("visible"), Ok(ShotKind::Visible));
        assert_eq!(shot_kind("full"), Ok(ShotKind::Full));
        assert_eq!(shot_kind("element"), Ok(ShotKind::Element));
        assert!(shot_kind("cdp").is_err());
        let huge = capped_document(9000.0, 9000.0, 700.0).expect("capped");
        assert_eq!((huge.width, huge.height), (2048.0, 4096.0));
        let el = capped_element(
            ShotRect {
                x: -10.0,
                y: -5.0,
                width: 1e6,
                height: 1e6,
            },
            1024.0,
        )
        .expect("capped");
        assert_eq!(
            (el.x, el.y, el.width, el.height),
            (0.0, 0.0, 1024.0, 4096.0)
        );
        let (w, h, kept) = grown_frame(
            1024.0,
            768.0,
            PageSize {
                width: 1024.0,
                height: 3000.0,
                viewport: 736.0,
            },
        );
        assert_eq!((w, h, kept.height), (1024.0, 3032.0, 3000.0));
    }
}
