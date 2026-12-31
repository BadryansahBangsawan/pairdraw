//! Built-in browser toolbar popover and Page snapshot Design panel section for `Shell`
//! (milestone 4, slice U7). Every label matches `packages/vue/src/i18n/messages/browser.ts`
//! (ADR-061).

use crate::shell::language::{fill as fill_slots, tr};
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

use app_browser::browser_node::read_browser_node;
use app_browser::import::import_browser_capture;
use app_browser::node::failure::{
    BrowserNodeFailureCopy, browser_node_failure_english, browser_node_failure_heading,
    code as failure_code,
};
use app_browser::node::panel::{
    browser_node_refreshed_time_in, open_browser_node_page, save_browser_node_address,
    save_browser_node_preset,
};
use app_browser::node::session::BrowserNodeOutcome;
use app_browser::shot::place_browser_screenshot;
use app_browser::state::{BROWSER_DEVICES, BrowserSessionState, set_device, set_zoom};
use app_browser::toolbar::{
    BrowserCaptureFailure, BrowserToolbarRefusal, browser_address_request, browser_capture_failure,
    browser_device_request, browser_zoom_request,
};
use app_browser::window::{
    capture_browser_element, capture_browser_page, close_browser_window, go_back, go_forward,
    open_browser_window, reload_browser_window, screenshot_browser, size_browser_window,
    zoom_browser_window,
};
use core_editor::later::{self, Later};
use slint::{ComponentHandle as _, SharedString};

use super::windows::when_free;
use super::{Shell, text_or};
use crate::browser::snapshot::refresh_snapshot;
use crate::browser::{
    AppBrowserCanvas, AppBrowserEditor, BrowserHub, PageOfCall, to_app_plugin_data,
};
use crate::{App, MainWindow, U7};

/// The browser card's zoom field: the value set last, else the window's own.
fn zoom_shown(draft: Option<&str>, zoom: i32) -> String {
    (draft.filter(|draft| !draft.is_empty())).map_or_else(|| zoom.to_string(), str::to_owned)
}

fn device_labels() -> [&'static str; 4] {
    [
        tr("panels", "framePresetCategoryDesktop", "Desktop"),
        tr("browser", "devicePhoneNarrow", "Phone, 390 by 844"),
        tr("browser", "devicePhoneWide", "Phone, 412 by 915"),
        tr("browser", "deviceTablet", "Tablet, 820 by 1180"),
    ]
}

fn device_index(id: &str) -> i32 {
    BROWSER_DEVICES.iter().position(|d| d.id == id).unwrap_or(0) as i32
}

fn device_label(id: &str) -> &'static str {
    let idx = device_index(id) as usize;
    device_labels().get(idx).copied().unwrap_or(tr(
        "panels",
        "framePresetCategoryDesktop",
        "Desktop",
    ))
}

fn device_id_at(index: i32) -> &'static str {
    let idx = index.clamp(0, (BROWSER_DEVICES.len() - 1) as i32) as usize;
    BROWSER_DEVICES[idx].id
}

fn refusal_text(reason: BrowserToolbarRefusal) -> &'static str {
    match reason {
        BrowserToolbarRefusal::Desktop => tr(
            "browser",
            "desktopOnly",
            "The built-in browser is part of the desktop app. It opens a page in its own window, which this browser tab cannot do.",
        ),
        BrowserToolbarRefusal::Empty => tr("browser", "emptyAddress", "Type an address to open."),
        BrowserToolbarRefusal::Scheme => tr(
            "browser",
            "schemeRefused",
            "The browser opens http and https addresses only.",
        ),
        BrowserToolbarRefusal::Invalid => tr(
            "browser",
            "invalidAddress",
            "That address is not a page the browser can open.",
        ),
    }
}

/// The sentences for a snapshot that failed.
fn failure_copy() -> BrowserNodeFailureCopy {
    let mut copy = browser_node_failure_english();
    for (key, sentence) in [
        ("desktopOnly", &mut copy.desktop_only),
        ("emptyAddress", &mut copy.empty_address),
        ("schemeRefused", &mut copy.scheme_refused),
        ("invalidAddress", &mut copy.invalid_address),
        ("snapshotWindowClosed", &mut copy.snapshot_window_closed),
        ("snapshotMissingLayer", &mut copy.snapshot_missing_layer),
        ("snapshotNotSnapshot", &mut copy.snapshot_not_snapshot),
        ("snapshotNoPicture", &mut copy.snapshot_no_picture),
        ("snapshotLoadTimeout", &mut copy.snapshot_load_timeout),
        (
            "snapshotAddressUncaptured",
            &mut copy.snapshot_address_uncaptured,
        ),
        ("snapshotFailed", &mut copy.snapshot_failed),
    ] {
        *sentence = text_or("browser", key, sentence);
    }
    copy
}

fn shot_label(kind: &str) -> &'static str {
    match kind {
        "visible" => tr("browser", "shotVisible", "Screenshot of the view"),
        "full" => tr("browser", "shotFull", "Screenshot of the page"),
        "element" => tr("browser", "shotElement", "Screenshot of an element"),
        _ => "Screenshot",
    }
}

/// `commandFailed`.
fn command_failed(error: &str) -> String {
    fill_slots(
        tr(
            "browser",
            "commandFailed",
            "The browser could not do that: {error}",
        ),
        &[("error", error)],
    )
}

fn capture_failure_text(err: &str) -> String {
    match browser_capture_failure(err) {
        BrowserCaptureFailure::Cancelled => {
            tr("browser", "pickCancelled", "The pick was cancelled.").to_owned()
        }
        BrowserCaptureFailure::Detail(detail) => command_failed(&detail),
    }
}

/// Shell-owned UI state for slice U7.
#[derive(Default)]
pub struct U7UiState {
    pub toolbar_open: bool,
    pub address_draft: String,
    pub zoom_draft: Option<String>,
    /// 0 = none, 1 = info/loading, 2 = error
    pub notice_tone: i32,
    pub notice_text: String,
    /// Snapshot section error state (per selected node).
    pub node_last_id: Option<String>,
    pub node_error: String,
    pub node_error_tone: i32,
    pub node_refreshing: bool,
    /// Counts the refreshes, so that only the last one speaks to the section.
    node_request: u32,
    /// What the element is for that the person picks in the page now.
    picks_for: Option<Asked>,
}

/// What the person asked of the page. The window works on until the page has answered.
struct Asked {
    /// The document it is for.
    app: Weak<RefCell<App>>,
    what: Wish,
    later: Later,
}

enum Wish {
    Import { picked: bool },
    Picture { kind: String },
    Refresh { id: String, request: u32 },
}

/// What came of it.
enum Answer {
    Html(Result<String, String>),
    Picture(Result<Vec<u8>, String>, String),
    Refreshed(BrowserNodeOutcome, String, u32),
}

/// How often the page is asked whether the person picked something, or whether it has an answer.
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// Goes on once the person picked an element. Meanwhile the window works on: their click comes through its event loop.
fn when_picked(shell: Weak<RefCell<Shell>>, hub: Weak<BrowserHub>) {
    slint::Timer::single_shot(LOOK_AGAIN, move || {
        let Some(page) = hub.upgrade().map(|hub| hub.webview()) else {
            return;
        };
        if page.pick() {
            when_free(shell, Shell::browser_picked);
        } else {
            when_picked(shell, hub);
        }
    });
}

/// Goes on once the page has answered.
fn when_answered(shell: Weak<RefCell<Shell>>, mut asked: Asked) {
    slint::Timer::single_shot(LOOK_AGAIN, move || {
        if asked.later.is_ready() {
            when_free(shell, |shell| shell.ask_page(asked));
        } else {
            when_answered(shell, asked);
        }
    });
}

/// Installs U7 `BrowserToolbar` and `BrowserNodeSection` callbacks.
pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let u7 = window.global::<U7>();
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade() {
            f(&mut shell.borrow_mut());
        }
    };
    {
        let with = with.clone();
        u7.on_toggle_toolbar(move || with(&|s| s.browser_toggle_toolbar()));
    }
    {
        let with = with.clone();
        u7.on_close_toolbar(move || with(&|s| s.browser_close_toolbar()));
    }
    {
        let with = with.clone();
        u7.on_address_edited(move |val| {
            with(&|s| {
                s.u7.borrow_mut().address_draft = val.to_string();
            });
        });
    }
    {
        let with = with.clone();
        u7.on_submit_address(move |val| with(&|s| s.browser_submit_address(&val)));
    }
    {
        let with = with.clone();
        u7.on_go_back(move || {
            with(&|s| {
                s.browser_run_window_op(go_back);
            });
        });
    }
    {
        let with = with.clone();
        u7.on_go_forward(move || {
            with(&|s| {
                s.browser_run_window_op(go_forward);
            });
        });
    }
    {
        let with = with.clone();
        u7.on_reload(move || {
            with(&|s| {
                s.browser_run_window_op(reload_browser_window);
            });
        });
    }
    {
        let with = with.clone();
        u7.on_close_window(move || {
            with(&|s| {
                s.browser_run_window_op(close_browser_window);
            });
        });
    }
    {
        let with = with.clone();
        u7.on_zoom_step(move |delta| with(&|s| s.browser_zoom_step(delta)));
    }
    {
        let with = with.clone();
        u7.on_zoom_commit(move |text| with(&|s| s.browser_zoom_commit(&text)));
    }
    {
        let with = with.clone();
        u7.on_select_device(move |idx| with(&|s| s.browser_select_device(idx)));
    }
    {
        let with = with.clone();
        u7.on_import_page(move || with(&|s| s.browser_import(false)));
    }
    {
        let with = with.clone();
        u7.on_import_element(move || with(&|s| s.browser_import(true)));
    }
    {
        let with = with.clone();
        u7.on_place_shot(move |kind| with(&|s| s.browser_place_shot(&kind)));
    }
    {
        let with = with.clone();
        u7.on_node_commit_address(move |url| with(&|s| s.browser_node_commit_address(&url)));
    }
    {
        let with = with.clone();
        u7.on_node_select_preset(move |idx| with(&|s| s.browser_node_select_preset(idx)));
    }
    {
        let with = with.clone();
        u7.on_node_refresh(move || with(&|s| s.browser_node_refresh()));
    }
    {
        let with = with.clone();
        u7.on_node_open_page(move || with(&|s| s.browser_node_open_page()));
    }
}

impl Shell {
    /// Returns the shared browser hub owned by this shell.
    pub fn browser_hub(&self) -> Rc<BrowserHub> {
        Rc::clone(&self.browser)
    }

    /// Closes the browser popover on Escape without clearing canvas selection.
    pub(super) fn escape_u7_overlay(&mut self) -> bool {
        if self.u7.borrow().toolbar_open {
            self.u7.borrow_mut().toolbar_open = false;
            self.refresh_u7();
            return true;
        }
        false
    }

    pub fn browser_toggle_toolbar(&mut self) {
        let now_open = {
            let mut st = self.u7.borrow_mut();
            st.toolbar_open = !st.toolbar_open;
            st.toolbar_open
        };
        if now_open {
            self.browser.pump();
            let mut st = self.u7.borrow_mut();
            if st.address_draft.is_empty()
                && let Some(url) = self.browser.state.borrow().url.clone()
            {
                st.address_draft = url;
            }
        }
        self.refresh_u7();
    }

    pub fn browser_close_toolbar(&mut self) {
        // A typed zoom is kept when the card closes, as the web app's `change` keeps it.
        let typed = (self.window()).map(|window| window.global::<U7>().get_zoom_text());
        if let Some(typed) = typed
            && typed.as_str() != self.shown_browser_zoom()
        {
            self.browser_zoom_commit(&typed);
        }
        self.u7.borrow_mut().toolbar_open = false;
        self.refresh_u7();
    }

    fn shown_browser_zoom(&self) -> String {
        let draft = self.u7.borrow().zoom_draft.clone();
        zoom_shown(draft.as_deref(), self.browser.state.borrow().zoom)
    }

    pub fn browser_pump(&mut self) {
        let before = self.browser.state.borrow().clone();
        self.browser.pump();
        self.browser_pumped(&before);
    }

    /// Shows what changed in the browser since `before`, after its page had a turn.
    pub(super) fn browser_pumped(&mut self, before: &BrowserSessionState) {
        let after = self.browser.state.borrow().clone();
        if self.browser.take_load_failed() {
            self.set_browser_notice(
                2,
                tr(
                    "browser",
                    "snapshotLoadTimeout",
                    "The page did not finish loading.",
                ),
            );
            self.refresh_u7();
        } else if *before != after {
            let mut st = self.u7.borrow_mut();
            if let Some(url) = after.url.clone() {
                st.address_draft = url;
            }
            if !after.loading
                && st.notice_tone == 1
                && st.notice_text == tr("panels", "loading", "Loading…")
            {
                st.notice_tone = 0;
                st.notice_text.clear();
            }
            drop(st);
            self.refresh_u7();
        }
    }

    fn set_browser_notice(&self, tone: i32, text: impl Into<String>) {
        let mut st = self.u7.borrow_mut();
        st.notice_tone = tone;
        st.notice_text = text.into();
    }

    pub fn browser_submit_address(&mut self, raw: &str) {
        self.u7.borrow_mut().address_draft = raw.to_owned();
        let request = match browser_address_request(raw, true) {
            Ok(url) => url,
            Err(reason) => {
                self.set_browser_notice(2, refusal_text(reason));
                self.refresh_u7();
                return;
            }
        };
        let webview = self.browser.webview();
        let opened = open_browser_window(
            webview.as_ref(),
            &mut self.browser.state.borrow_mut(),
            &request,
        );
        if let Err(err) = opened {
            self.set_browser_notice(2, command_failed(&err));
            self.refresh_u7();
            return;
        }
        let (device_id, zoom) = {
            let state = self.browser.state.borrow();
            (state.device.clone(), state.zoom)
        };
        self.u7.borrow_mut().address_draft = request;
        if let Ok(device) = browser_device_request(&device_id, true)
            && (device.width > 0 || device.height > 0)
            && let Err(err) = size_browser_window(
                webview.as_ref(),
                f64::from(device.width),
                f64::from(device.height),
            )
        {
            self.set_browser_notice(2, command_failed(&err));
            self.refresh_u7();
            return;
        }
        if zoom != 100
            && let Err(err) = zoom_browser_window(webview.as_ref(), f64::from(zoom))
        {
            self.set_browser_notice(2, command_failed(&err));
            self.refresh_u7();
            return;
        }
        self.browser.pump();
        if self.browser.state.borrow().loading {
            self.set_browser_notice(1, tr("panels", "loading", "Loading…"));
        } else {
            self.set_browser_notice(0, "");
        }
        self.refresh_u7();
    }

    fn browser_run_window_op(
        &mut self,
        op: impl FnOnce(&dyn app_browser::webview::Webview) -> Result<(), String>,
    ) {
        if !self.browser.state.borrow().open {
            return;
        }
        let webview = self.browser.webview();
        match op(webview.as_ref()) {
            Ok(()) => self.set_browser_notice(0, ""),
            Err(err) => {
                self.set_browser_notice(2, command_failed(&err));
            }
        }
        self.browser.pump();
        self.refresh_u7();
    }

    pub fn browser_zoom_step(&mut self, delta: i32) {
        let current = self.browser.state.borrow().zoom;
        self.browser_apply_zoom(f64::from(current + delta));
    }

    pub fn browser_zoom_commit(&mut self, text: &str) {
        let parsed = text.trim().parse::<f64>().unwrap_or(f64::NAN);
        self.browser_apply_zoom(parsed);
    }

    fn browser_apply_zoom(&mut self, percent: f64) {
        let clamped = match browser_zoom_request(percent, true) {
            Ok(v) => v,
            Err(reason) => {
                self.set_browser_notice(2, refusal_text(reason));
                self.refresh_u7();
                return;
            }
        };
        let open = self.browser.state.borrow().open;
        if open {
            let webview = self.browser.webview();
            if let Err(err) = zoom_browser_window(webview.as_ref(), f64::from(clamped)) {
                self.u7.borrow_mut().zoom_draft = None;
                self.set_browser_notice(2, command_failed(&err));
                self.refresh_u7();
                return;
            }
        }
        set_zoom(&mut self.browser.state.borrow_mut(), f64::from(clamped));
        self.u7.borrow_mut().zoom_draft = Some(clamped.to_string());
        self.set_browser_notice(0, "");
        self.refresh_u7();
    }

    pub fn browser_select_device(&mut self, idx: i32) {
        let id = device_id_at(idx);
        let device = match browser_device_request(id, true) {
            Ok(d) => d,
            Err(reason) => {
                self.set_browser_notice(2, refusal_text(reason));
                self.refresh_u7();
                return;
            }
        };
        let open = self.browser.state.borrow().open;
        if open {
            let webview = self.browser.webview();
            if let Err(err) = size_browser_window(
                webview.as_ref(),
                f64::from(device.width),
                f64::from(device.height),
            ) {
                self.set_browser_notice(2, command_failed(&err));
                self.refresh_u7();
                return;
            }
        }
        set_device(&mut self.browser.state.borrow_mut(), device.id);
        self.set_browser_notice(0, "");
        self.refresh_u7();
    }

    fn browser_import(&mut self, pick_element: bool) {
        if !self.browser.state.borrow().open {
            return;
        }
        let wish = Wish::Import {
            picked: pick_element,
        };
        if pick_element {
            self.browser_pick(wish);
        } else {
            self.ask_page_for(wish);
        }
    }

    fn asked(&self, what: Wish) -> Option<Asked> {
        Some(Asked {
            app: Rc::downgrade(&self.app()?),
            what,
            later: Later::default(),
        })
    }

    /// The person picks an element. What they pressed last is what it is for.
    fn browser_pick(&mut self, wish: Wish) {
        let Some(asked) = self.asked(wish) else {
            return;
        };
        let waits = self.u7.borrow_mut().picks_for.replace(asked).is_some();
        if !waits {
            when_picked(Weak::clone(&self.self_ref), Rc::downgrade(&self.browser));
        }
    }

    fn browser_picked(&mut self) {
        let asked = self.u7.borrow_mut().picks_for.take();
        if let Some(asked) = asked {
            self.ask_page(asked);
        }
    }

    fn ask_page_for(&mut self, wish: Wish) {
        if let Some(asked) = self.asked(wish) {
            self.ask_page(asked);
        }
    }

    /// Asks the page as the call of an agent does: once, and again here with what it answered.
    fn ask_page(&mut self, mut asked: Asked) {
        let Some(app) = asked.app.upgrade() else {
            self.forget(&asked.what);
            return;
        };
        let page = PageOfCall(self.browser.webview());
        let held = later::hold(std::mem::take(&mut asked.later));
        let answer = match &asked.what {
            Wish::Import { picked: true } => Answer::Html(capture_browser_element(&page)),
            Wish::Import { picked: false } => Answer::Html(capture_browser_page(&page)),
            Wish::Picture { kind } => {
                Answer::Picture(screenshot_browser(&page, kind), kind.clone())
            }
            Wish::Refresh { id, request } => {
                let mut app = app.borrow_mut();
                let mut editor = AppBrowserEditor::new(&mut app);
                let outcome = refresh_snapshot(&mut editor, id, &self.browser);
                Answer::Refreshed(outcome, id.clone(), *request)
            }
        };
        asked.later = held.end();
        if asked.later.lacks() {
            when_answered(Weak::clone(&self.self_ref), asked);
            return;
        }
        match answer {
            Answer::Html(html) => self.import_from_browser(&app, html),
            Answer::Picture(png, kind) => self.place_browser_shot(&app, png, &kind),
            Answer::Refreshed(outcome, id, request) => {
                self.snapshot_refreshed(&app, &outcome, &id, request);
            }
        }
    }

    /// The document was closed meanwhile. What the person picked for it is not for the next.
    fn forget(&self, wish: &Wish) {
        match wish {
            Wish::Import { picked: true } => self.browser.webview().end_pick(),
            Wish::Picture { kind } if kind == "element" => self.browser.webview().end_pick(),
            Wish::Refresh { request, .. } => {
                let mut st = self.u7.borrow_mut();
                if st.node_request == *request {
                    st.node_refreshing = false;
                }
            }
            _ => {}
        }
    }

    fn import_from_browser(&mut self, app: &Rc<RefCell<App>>, html: Result<String, String>) {
        let html = match html {
            Ok(h) => h,
            Err(err) => {
                self.set_browser_notice(2, capture_failure_text(&err));
                self.refresh_u7();
                return;
            }
        };
        let (placed, told) = {
            let mut app = app.borrow_mut();
            let mut canvas = AppBrowserCanvas {
                app: &mut app,
                clipboard: &mut self.u6.clipboard,
                told: None,
            };
            let placed = import_browser_capture(&mut canvas, &html);
            (placed, canvas.told)
        };
        match placed {
            Ok(true) => {
                // Part of a very large page is left out, which is no error.
                let left_out = told.map(|(_, text)| text).unwrap_or_default();
                self.set_browser_notice(i32::from(!left_out.is_empty()), left_out);
                self.after_panel_edit();
            }
            Ok(false) => {
                self.set_browser_notice(
                    2,
                    tr("browser", "importEmpty", "The page had nothing to import."),
                );
            }
            Err(err) => {
                let why = told.map(|(_, text)| text);
                self.set_browser_notice(2, why.unwrap_or_else(|| capture_failure_text(&err)));
            }
        }
        self.refresh_u7();
    }

    pub fn browser_place_shot(&mut self, kind: &str) {
        if !self.browser.state.borrow().open {
            return;
        }
        let wish = Wish::Picture {
            kind: kind.to_owned(),
        };
        if kind == "element" {
            self.browser_pick(wish);
        } else {
            self.ask_page_for(wish);
        }
    }

    fn place_browser_shot(
        &mut self,
        app: &Rc<RefCell<App>>,
        png: Result<Vec<u8>, String>,
        kind: &str,
    ) {
        let png = match png {
            Ok(bytes) => bytes,
            Err(err) => {
                self.set_browser_notice(2, capture_failure_text(&err));
                self.refresh_u7();
                return;
            }
        };
        let placed = {
            let mut app = app.borrow_mut();
            let mut canvas = AppBrowserCanvas {
                app: &mut app,
                clipboard: &mut self.u6.clipboard,
                told: None,
            };
            place_browser_screenshot(&mut canvas, &png, shot_label(kind))
        };
        match placed {
            Ok(()) => {
                self.set_browser_notice(0, "");
                self.after_panel_edit();
            }
            Err(err) => {
                self.set_browser_notice(2, capture_failure_text(&err));
            }
        }
        self.refresh_u7();
    }

    fn selected_browser_node_id(&self) -> Option<String> {
        let app_rc = self.app()?;
        let app = app_rc.borrow();
        if app.editor.state.selected_ids.len() != 1 {
            return None;
        }
        let id = &app.editor.state.selected_ids[0];
        let node = app.document.graph().node(id)?;
        let entries = node.plugin_data.value()?;
        read_browser_node(&to_app_plugin_data(entries))?;
        Some(id.spelled())
    }

    fn set_node_error(&self, tone: i32, text: String) {
        let mut st = self.u7.borrow_mut();
        st.node_error_tone = tone;
        st.node_error = text;
    }

    fn browser_node_commit_address(&mut self, url: &str) {
        let Some(id) = self.selected_browser_node_id() else {
            return;
        };
        let Some(app_rc) = self.app() else { return };
        let outcome = {
            let mut app = app_rc.borrow_mut();
            let mut editor = AppBrowserEditor::new(&mut app);
            save_browser_node_address(&mut editor, &id, url)
        };
        match outcome {
            Ok(()) => {
                self.set_node_error(0, String::new());
                self.after_panel_edit();
            }
            Err(error) => {
                let tone = if error == failure_code::DESKTOP_ONLY {
                    1
                } else {
                    2
                };
                self.set_node_error(tone, browser_node_failure_heading(error, &failure_copy()));
            }
        }
        self.refresh_u7();
    }

    fn browser_node_select_preset(&mut self, idx: i32) {
        let Some(id) = self.selected_browser_node_id() else {
            return;
        };
        let preset = device_id_at(idx);
        let Some(app_rc) = self.app() else { return };
        let webview = self.browser.webview();
        let outcome = {
            let mut app = app_rc.borrow_mut();
            let mut editor = AppBrowserEditor::new(&mut app);
            let mut state = self.browser.state.borrow_mut();
            save_browser_node_preset(&mut editor, &mut state, true, &id, preset, |w, h| {
                size_browser_window(webview.as_ref(), w, h)
            })
        };
        match outcome {
            Ok(()) => {
                self.set_node_error(0, String::new());
                self.after_panel_edit();
            }
            Err(error) => {
                self.set_node_error(2, browser_node_failure_heading(error, &failure_copy()));
            }
        }
        self.refresh_u7();
    }

    fn browser_node_refresh(&mut self) {
        if self.u7.borrow().node_refreshing {
            return;
        }
        let Some(id) = self.selected_browser_node_id() else {
            return;
        };
        let request = {
            let mut st = self.u7.borrow_mut();
            st.node_refreshing = true;
            st.node_error.clear();
            st.node_error_tone = 0;
            st.node_request += 1;
            st.node_request
        };
        self.refresh_u7();
        self.ask_page_for(Wish::Refresh { id, request });
    }

    fn snapshot_refreshed(
        &mut self,
        app: &Rc<RefCell<App>>,
        outcome: &BrowserNodeOutcome,
        id: &str,
        request: u32,
    ) {
        if matches!(outcome, BrowserNodeOutcome::Ok { .. }) {
            self.after_panel_edit();
        }
        // The section may show another snapshot by now, or a later refresh of this one.
        if self.u7.borrow().node_request == request {
            self.u7.borrow_mut().node_refreshing = false;
            let shown = self.app().is_some_and(|shown| Rc::ptr_eq(&shown, app))
                && self.selected_browser_node_id().as_deref() == Some(id);
            if let BrowserNodeOutcome::Err { error } = outcome
                && shown
            {
                let tone = if error == failure_code::DESKTOP_ONLY {
                    1
                } else {
                    2
                };
                self.set_node_error(tone, browser_node_failure_heading(error, &failure_copy()));
            }
        }
        self.refresh_u7();
    }

    fn browser_node_open_page(&mut self) {
        let Some(url) = self.app().and_then(|app_rc| {
            let app = app_rc.borrow();
            if app.editor.state.selected_ids.len() != 1 {
                return None;
            }
            let node = app
                .document
                .graph()
                .node(&app.editor.state.selected_ids[0])?;
            let entries = node.plugin_data.value()?;
            read_browser_node(&to_app_plugin_data(entries)).map(|r| r.url)
        }) else {
            return;
        };
        let webview = self.browser.webview();
        let outcome = {
            let mut state = self.browser.state.borrow_mut();
            open_browser_node_page(webview.as_ref(), &mut state, true, &url)
        };
        match outcome {
            Ok(()) => {
                self.set_node_error(0, String::new());
                self.u7.borrow_mut().address_draft = url;
            }
            Err(error) => {
                self.set_node_error(2, browser_node_failure_heading(error, &failure_copy()));
            }
        }
        self.browser.pump();
        self.refresh_u7();
    }

    /// Synchronises `U7` global properties from `BrowserSessionState` and the selected snapshot layer.
    pub fn refresh_u7(&self) {
        let Some(window) = self.window() else { return };
        let u7 = window.global::<U7>();
        let st = self.u7.borrow();
        let state = self.browser.state.borrow().clone();
        u7.set_toolbar_open(st.toolbar_open);
        u7.set_window_open(state.open);
        u7.set_loading(state.loading);
        let shown_addr = if !st.address_draft.is_empty() {
            st.address_draft.as_str()
        } else {
            state.url.as_deref().unwrap_or("")
        };
        u7.set_address(SharedString::from(shown_addr));
        u7.set_page_title(SharedString::from(state.title.as_str()));
        u7.set_zoom_percent(state.zoom);
        let zoom_text = zoom_shown(st.zoom_draft.as_deref(), state.zoom);
        u7.set_zoom_text(SharedString::from(zoom_text));
        u7.set_device_index(device_index(&state.device));
        u7.set_device_label(SharedString::from(device_label(&state.device)));
        u7.set_notice_tone(st.notice_tone);
        u7.set_notice_text(SharedString::from(st.notice_text.as_str()));
        let last_id = st.node_last_id.clone();
        let node_error = st.node_error.clone();
        let node_error_tone = st.node_error_tone;
        let node_refreshing = st.node_refreshing;
        drop(st);

        // Snapshot node section: O(1) guard so typing in non-snapshot layers stays fast.
        let snapshot = self.app().and_then(|app_rc| {
            let app = app_rc.borrow();
            if app.editor.state.selected_ids.len() != 1 {
                return None;
            }
            let id = &app.editor.state.selected_ids[0];
            let node = app.document.graph().node(id)?;
            let entries = node.plugin_data.value()?;
            if entries.is_empty() {
                return None;
            }
            let record = read_browser_node(&to_app_plugin_data(entries))?;
            Some((id.spelled(), record))
        });
        match snapshot {
            Some((id, record)) => {
                let (err, tone, refreshing) = if last_id.as_deref() == Some(id.as_str()) {
                    (node_error, node_error_tone, node_refreshing)
                } else {
                    let mut st = self.u7.borrow_mut();
                    st.node_last_id = Some(id);
                    st.node_error.clear();
                    st.node_error_tone = 0;
                    st.node_refreshing = false;
                    (String::new(), 0, false)
                };
                u7.set_node_visible(true);
                u7.set_node_url(SharedString::from(record.url));
                u7.set_node_preset_index(device_index(&record.preset));
                u7.set_node_preset_label(SharedString::from(device_label(&record.preset)));
                let language = sys_locale::get_locale().unwrap_or_else(|| "en-US".to_owned());
                let time = browser_node_refreshed_time_in(&record.refreshed_at, &language);
                u7.set_node_refreshed_label(SharedString::from(fill_slots(
                    tr("browser", "snapshotRefreshed", "Last refreshed {time}"),
                    &[("time", &time)],
                )));
                u7.set_node_refreshing(refreshing);
                u7.set_node_error(SharedString::from(err));
                u7.set_node_error_tone(tone);
            }
            None => {
                if last_id.is_some() {
                    let mut st = self.u7.borrow_mut();
                    st.node_last_id = None;
                    st.node_request += 1;
                    st.node_error.clear();
                    st.node_error_tone = 0;
                    st.node_refreshing = false;
                }
                u7.set_node_visible(false);
            }
        }
    }
}
