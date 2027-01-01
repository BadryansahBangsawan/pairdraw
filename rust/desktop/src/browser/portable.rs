//! The built-in browser outside macOS: the same window, rules and scripts as `macos` in `browser.rs`, over the
//! system's webview in `webview_host` (ADR-018).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use app_browser::act::BrowserActInput;
use app_browser::webview::{PageAnswer, PageQuestion, ScriptRequest, Webview, WebviewChannel};
use base64::Engine as _;
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;
use wry::{NewWindowResponse, PageLoadEvent, WebContext, WebView as WryWebView, WebViewBuilder};

use crate::webview_host::{Host, browser_data, pump, snapshot, wait_a_moment};

use super::asking::{Title, a_moment, look, title_in};
use super::{
    ACT_WAIT, CAPTURE_RESULT_LIMIT, CAPTURE_WAIT, DEFAULT_BROWSER_HEIGHT, DEFAULT_BROWSER_WIDTH,
    ElementPick, KEY_LIMIT, MARK_WAIT, PAGE_METRICS, PICK_CANCELLED, POLL_PAUSE, PROBE_WAIT,
    READ_WAIT, ShotArea, ShotKind, ShotRect, TEXT_LIMIT, act_script, browser_navigation_allowed,
    browser_url, capped_document, capped_element, capture_call, capture_html, delete_slot_script,
    element_call, in_points, mark_script, page_text_script, read_outcome, read_script,
    read_slot_script, scroll_ok, selector_ok, shot_kind, slot_name, start_script,
};

/// How often the browser's own events run while it is open; the app's event loop knows nothing of them.
const STEP: Duration = Duration::from_millis(8);

/// Fields drop in order: the page before the window it lies in.
struct BrowserInstance {
    webview: WryWebView,
    host: Host,
    /// Keeps the page's stored data in the browser's folder.
    _data: WebContext,
    /// Runs the window while the app does something else.
    _steps: slint::Timer,
    zoom: f64,
    desktop_size: Option<(f64, f64)>,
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
pub struct PortableBrowserWebview {
    inner: Rc<RefCell<Inner>>,
    pick: Rc<RefCell<Option<ElementPick>>>,
}

impl PortableBrowserWebview {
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
        if let Some(inst) = &self.inner.borrow().instance {
            inst.host.fit(&inst.webview);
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
        let mut gone = None;
        {
            let mut inner = self.inner.borrow_mut();
            if let Some(inst) = &inner.instance
                && !inst.host.is_open()
            {
                gone = inner.instance.take();
                inner.last_title.clear();
                inner.events.push_back(QueuedEvent {
                    channel: WebviewChannel::Closed,
                    payload: Value::Null,
                });
            }
        }
        // The window goes while nothing here is borrowed: its last events may still arrive.
        drop(gone);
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
        let view: ElementBox =
            serde_json::from_str(&reported).map_err(|_| "The element has no size".to_owned())?;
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
        let shot = {
            let inner = self.inner.borrow();
            let inst = inner
                .instance
                .as_ref()
                .ok_or_else(|| "The browser window is not open".to_owned())?;
            snapshot(&inst.webview, area)?
        };
        let deadline = Instant::now() + CAPTURE_WAIT;
        loop {
            if let Some(taken) = shot.look() {
                return taken;
            }
            if Instant::now() >= deadline {
                return Err("The snapshot timed out".to_owned());
            }
            // The page may report something meanwhile.
            a_moment().await;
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
                )
                .await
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
                    &json!({ "kind": "probe-selector", "selector": input.selector }).to_string(),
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
                None => wait_a_moment(),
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

impl Webview for PortableBrowserWebview {
    fn open(&self, url: &str) -> Result<(), String> {
        let parsed = browser_url(url)?;
        {
            let inner = self.inner.borrow();
            if let Some(inst) = &inner.instance {
                inst.webview
                    .load_url(parsed.as_str())
                    .map_err(|error| error.to_string())?;
                inst.host.show();
                return Ok(());
            }
        }
        let host = Host::window("Browser", DEFAULT_BROWSER_WIDTH, DEFAULT_BROWSER_HEIGHT)?;
        let mut data = WebContext::new(Some(browser_data()?));

        let inner_for_title = Rc::clone(&self.inner);
        let inner_for_load = Rc::clone(&self.inner);
        let builder = WebViewBuilder::new_with_web_context(&mut data)
            .with_url(parsed.as_str())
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
            });
        let webview = host.build(builder)?;
        let steps = slint::Timer::default();
        steps.start(slint::TimerMode::Repeated, STEP, pump);

        self.inner.borrow_mut().instance = Some(BrowserInstance {
            webview,
            host,
            _data: data,
            _steps: steps,
            zoom: 1.0,
            desktop_size: None,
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
                inst.desktop_size = Some(inst.host.size());
            }
            (width, height)
        } else {
            inst.desktop_size
                .unwrap_or((DEFAULT_BROWSER_WIDTH, DEFAULT_BROWSER_HEIGHT))
        };
        inst.host.resize(target_w, target_h);
        inst.host.fit(&inst.webview);
        Ok(())
    }

    fn close(&self) -> Result<(), String> {
        let mut inner = self.inner.borrow_mut();
        let gone = inner
            .instance
            .take()
            .ok_or_else(|| "The browser window is not open".to_owned())?;
        inner.last_title.clear();
        inner.events.push_back(QueuedEvent {
            channel: WebviewChannel::Closed,
            payload: Value::Null,
        });
        drop(inner);
        drop(gone);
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

    fn pump(&self) {
        pump();
        self.ensure_sync_bounds();
        self.dispatch_events();
        self.dispatch_timers();
    }
}
