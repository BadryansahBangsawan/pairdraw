//! The webview seam (`window.ts` replaces the Tauri `invoke`/`listen` calls with this trait).
//!
//! The built-in browser is a wry child webview (ADR-018) that shows one remote page and shares
//! nothing with the editor. Everything the app asks of it goes through [`Webview`]: navigation
//! and window moves, one page script evaluation, a screenshot, subscriptions to window events,
//! and the page-load deadline timer. U7's wry webview implements this trait; the parity harness
//! implements it with scripted replies.

use serde_json::Value;

use crate::act::BrowserActInput;

/// The `browser:*` events the browser window reports to the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebviewChannel {
    Page,
    Closed,
}

impl WebviewChannel {
    pub fn event_name(self) -> &'static str {
        match self {
            Self::Page => "browser:page",
            Self::Closed => "browser:closed",
        }
    }
}

/// One page script the editor asks the webview to run.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptRequest {
    ReadElement { selector: String },
    ReadOutline,
    Act(BrowserActInput),
    MarkElement { selector: String },
    CapturePage,
    CaptureElement,
    PageText,
}

/// What [`Webview::ask`] asks: what [`Webview::evaluate`] or [`Webview::screenshot`] would.
#[derive(Clone, Debug, PartialEq)]
pub enum PageQuestion {
    Script(ScriptRequest),
    Picture(String),
}

/// Looks for the answer of the page and does not wait for it. Not to be asked again once the answer came.
pub type PageAnswer = Box<dyn FnMut() -> Option<Result<Value, String>>>;

/// The webview seam: the built-in browser window U7 implements with wry.
///
/// - `evaluate` and `screenshot` return the raw reply the `browser_*` command would hand the
///   editor (normally a string), because the editor checks its shape.
/// - `listen` registers a handler for `browser:page` reports (the payload is
///   `{url, title}`) or `browser:closed` (payload `null`) and returns the unsubscribe.
/// - `schedule` arms a deadline timer and returns its clear function.
pub trait Webview {
    /// Opens `url` in the browser window, or moves the open one there.
    fn open(&self, url: &str) -> Result<(), String>;
    /// Loads another address in the open window.
    fn navigate(&self, url: &str) -> Result<(), String>;
    fn back(&self) -> Result<(), String>;
    fn forward(&self) -> Result<(), String>;
    fn reload(&self) -> Result<(), String>;
    /// Zoom in percent; the window keeps it across navigations.
    fn set_zoom(&self, percent: f64) -> Result<(), String>;
    /// Emulates a device by resizing the window's content; zero restores the desktop size.
    fn set_device(&self, width: f64, height: f64) -> Result<(), String>;
    fn close(&self) -> Result<(), String>;
    /// Runs one page script and returns the command's reply.
    fn evaluate(&self, request: &ScriptRequest) -> Result<Value, String>;
    /// Lets the person pick an element of the page, and says whether they are done. It does not wait for them, so it is
    /// asked again until they are; then `CaptureElement` and a screenshot of an element take what they picked. A webview
    /// with scripted replies is done at once.
    fn pick(&self) -> bool {
        true
    }
    /// Nobody waits for what the person picks any more.
    fn end_pick(&self) {}
    /// Captures PNG bytes as base64 text (`browser_screenshot`).
    fn screenshot(&self, kind: &str) -> Result<Value, String>;
    /// Asks the page something and does not wait. The answer comes while the thread of the window goes on with its events;
    /// a webview with scripted replies has it at once.
    fn ask(&self, question: PageQuestion) -> PageAnswer {
        let answer = match &question {
            PageQuestion::Script(request) => self.evaluate(request),
            PageQuestion::Picture(kind) => self.screenshot(kind),
        };
        Box::new(move || Some(answer.clone()))
    }
    /// Subscribes to one window event; returns the unsubscribe function.
    fn listen(
        &self,
        channel: WebviewChannel,
        handler: Box<dyn FnMut(Value) + 'static>,
    ) -> Result<Box<dyn FnOnce()>, String>;
    /// Schedules `on_time` after `ms` milliseconds; returns the clear function.
    fn schedule(&self, ms: f64, on_time: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()>;
    /// Whether the window has stopped loading, where it can say. A page that fails to load sends no
    /// event of its own.
    fn at_rest(&self) -> Option<bool> {
        None
    }
    /// Delivers any queued window events to their subscribers. A webview whose events arrive on
    /// its own loop overrides this; the parity fake delivers events synchronously.
    fn pump(&self) {}
}
