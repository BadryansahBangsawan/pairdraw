//! The Rust port of `rust/parity/app-browser/driver.ts`: the same JSON script, executed on
//! `rust/shared/app-browser`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use app_browser::act::{
    BrowserActInput, accept_act_result, act_error, browser_host, prepare_browser_act,
};
use app_browser::bridge::{
    BridgeFlags, NavigationHookSlot, NavigationSlot, PairdrawWindowApi, current_navigation_hook,
    expose_automation_requests, expose_chat_transport_override, expose_collaboration_actions,
    expose_shader_playback, install_navigation_hooks, set_pairdraw_open_file_handler,
    set_pairdraw_store, window_get_store,
};
use app_browser::browser_node::{
    PluginDataEntry, entries_json, try_iso_from_ms, with_browser_node,
};
use app_browser::editor::{BrowserEditor, ImageNodeProps, NodePatch, NodeSnapshot};
use app_browser::import::import_browser_capture;
use app_browser::js::{number_json, parse_json, stringify_json};
use app_browser::mark::ElementMarkActions;
use app_browser::mark::{ElementMark, MarkPage, apply_element_mark_hover, hover_element_mark};
use app_browser::node::apply::{create_browser_node_from_page, refresh_browser_node_from_page};
use app_browser::node::command::{browser_node_session, create_browser_node, refresh_browser_node};
use app_browser::node::failure::{
    BROWSER_NODE_FAILURE_KEYS, BrowserNodeFailureCopy, browser_node_failure_english,
    browser_node_failure_heading,
};
use app_browser::node::load::BrowserPageWait;
use app_browser::node::panel::{
    browser_node_refreshed_time, open_browser_node_page, save_browser_node_address,
    save_browser_node_preset,
};
use app_browser::node::picture::{
    browser_node_action_error, browser_node_address, browser_node_gate, browser_node_picture,
    browser_node_preset,
};
use app_browser::node::session::{
    BrowserNodeActions, BrowserNodeLoadWait, BrowserNodeOutcome, BrowserNodeRefreshActions,
    BrowserNodeSession,
};
use app_browser::page_text::page_text_payload;
use app_browser::read::{accept_element_reading, accept_page_outline};
use app_browser::shot::{BrowserCanvas, BrowserImageFile, place_browser_screenshot};
use app_browser::state::{
    BrowserDevice, BrowserSessionState, current_device, mark_closed, mark_load_failed,
    mark_navigating, mark_page_loaded, normalize_zoom, set_device, set_zoom,
};
use app_browser::toolbar::{
    browser_address_request, browser_capture_failure, browser_device_request, browser_zoom_request,
};
use app_browser::tools::{
    BrowserToolActions, BrowserToolCall, browser_tool_call, is_browser_tool_command,
    run_browser_tool,
};
use app_browser::url::{BrowserUrlPolicy, browser_display_url, browser_url_policy};
use app_browser::webview::{ScriptRequest, Webview, WebviewChannel};
use app_browser::window::{
    BrowserSubscription, BrowserWindowWatch, act_in_browser, capture_browser_element,
    capture_browser_page, close_browser_window, go_back, go_forward, js_base64_to_uint8_array,
    listen_for_browser_page, mark_browser_element, navigate_browser_window, open_browser_window,
    read_browser_element, read_browser_outline, read_browser_page_text, reload_browser_window,
    screenshot_browser, size_browser_window, state_json, watch_browser_window, zoom_browser_window,
};
use serde_json::{Map, Value};

const SCRIPT_ERROR: &str = r#"{"error":"invalid script"}"#;

fn text_of(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn text_or(value: Option<&Value>, fallback: &str) -> String {
    value.and_then(Value::as_str).unwrap_or(fallback).to_owned()
}

fn opt_text(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

fn bool_field(value: Option<&Value>, fallback: bool) -> bool {
    value.and_then(Value::as_bool).unwrap_or(fallback)
}

fn list_of(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    }
}

fn num(value: Option<&Value>) -> f64 {
    match value {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

fn number_or_null(value: f64) -> Value {
    if value.is_finite() {
        number_json(value)
    } else {
        Value::Null
    }
}

fn object(entries: Vec<(&str, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in entries {
        map.insert(key.to_owned(), value);
    }
    Value::Object(map)
}

fn str_value(text: &str) -> Value {
    Value::String(text.to_owned())
}

fn opt_value(text: Option<&String>) -> Value {
    text.map_or(Value::Null, |value| Value::String(value.clone()))
}

fn js_to_u8(value: &Value) -> u8 {
    let number = match value {
        Value::Null => 0.0,
        Value::Bool(flag) => {
            if *flag {
                1.0
            } else {
                0.0
            }
        }
        Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                0.0
            } else {
                trimmed.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        Value::Array(items) if items.is_empty() => 0.0,
        Value::Array(items) if items.len() == 1 => {
            let inner = items.first().unwrap_or(&Value::Null);
            match inner {
                Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
                Value::String(text) => text.trim().parse::<f64>().unwrap_or(f64::NAN),
                _ => f64::NAN,
            }
        }
        _ => f64::NAN,
    };
    if !number.is_finite() || number == 0.0 {
        return 0;
    }
    let modulo = number.trunc().rem_euclid(256.0);
    // The value is in 0..256 and whole.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "rem_euclid keeps the value in 0..256"
    )]
    let byte = modulo as u8;
    byte
}

fn bytes_from_list(value: Option<&Value>) -> Vec<u8> {
    list_of(value).iter().map(js_to_u8).collect()
}

fn bytes_from_base64(value: Option<&Value>) -> Result<Vec<u8>, String> {
    js_base64_to_uint8_array(&text_of(value))
}

/// `replySpec(value)` of the driver.
fn reply_spec(value: Option<&Value>) -> Result<Value, String> {
    let object = value.and_then(Value::as_object);
    if object
        .and_then(|o| o.get("ok"))
        .is_some_and(|ok| *ok == Value::Bool(false))
    {
        return Err(object
            .and_then(|o| o.get("error"))
            .and_then(Value::as_str)
            .unwrap_or("error")
            .to_owned());
    }
    Ok(object
        .and_then(|o| o.get("value"))
        .cloned()
        .unwrap_or(Value::Null))
}

fn bytes_json(bytes: &[u8]) -> Value {
    Value::Array(bytes.iter().map(|byte| Value::from(*byte)).collect())
}

// --- browser state --------------------------------------------------------------------------

fn reset_state(seed: Option<&Value>) -> BrowserSessionState {
    let s = seed.and_then(Value::as_object);
    BrowserSessionState {
        open: bool_field(s.and_then(|o| o.get("open")), false),
        url: s
            .and_then(|o| o.get("url"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        title: text_of(s.and_then(|o| o.get("title"))),
        loading: bool_field(s.and_then(|o| o.get("loading")), false),
        zoom: match s.and_then(|o| o.get("zoom")) {
            Some(Value::Number(number)) => {
                number.as_f64().filter(|n| n.is_finite()).map_or(100, |n| {
                    let truncated = n.trunc();
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "script state seed zoom is a small toolbar percent"
                    )]
                    {
                        truncated as i32
                    }
                })
            }
            _ => 100,
        },
        device: text_or(s.and_then(|o| o.get("device")), "desktop"),
    }
}

fn device_json(device: &BrowserDevice) -> Value {
    object(vec![
        ("id", str_value(device.id)),
        ("width", Value::from(device.width)),
        ("height", Value::from(device.height)),
    ])
}

fn run_state_steps(steps_value: Option<&Value>) -> Vec<Value> {
    let mut state = BrowserSessionState::default();
    let mut results = Vec::new();
    for raw in list_of(steps_value) {
        let step = raw.as_object();
        let kind = text_of(step.and_then(|o| o.get("op")));
        match kind.as_str() {
            "markNavigating" => {
                mark_navigating(&mut state, &text_of(step.and_then(|o| o.get("url"))));
                results.push(Value::Null);
            }
            "markPageLoaded" => {
                let report = app_browser::state::BrowserPageReport {
                    url: text_of(step.and_then(|o| o.get("url"))),
                    title: text_of(step.and_then(|o| o.get("title"))),
                };
                mark_page_loaded(&mut state, &report);
                results.push(Value::Null);
            }
            "markLoadFailed" => {
                mark_load_failed(&mut state);
                results.push(Value::Null);
            }
            "normalizeZoom" => {
                let zoom = normalize_zoom(num(step.and_then(|o| o.get("percent"))));
                results.push(number_json(f64::from(zoom)));
            }
            "setZoom" => {
                set_zoom(&mut state, num(step.and_then(|o| o.get("percent"))));
                results.push(Value::Null);
            }
            "setDevice" => {
                set_device(&mut state, &text_of(step.and_then(|o| o.get("id"))));
                results.push(Value::Null);
            }
            "currentDevice" => results.push(device_json(&current_device(&state))),
            "markClosed" => {
                mark_closed(&mut state);
                results.push(Value::Null);
            }
            "state" => results.push(state_json(&state)),
            "toolbarOpen" => results.push(Value::Bool(false)),
            _ => results.push(object(vec![(
                "error",
                Value::String(format!("unknown op {kind}")),
            )])),
        }
    }
    results
}

// --- fake webview ---------------------------------------------------------------------------

type Handler = Rc<RefCell<Box<dyn FnMut(Value) + 'static>>>;
type HandlerMap = HashMap<String, Vec<(u64, Handler)>>;
type CallbackSlot = Rc<RefCell<Option<Box<dyn FnOnce()>>>>;

struct FakeWebview {
    log: Rc<RefCell<Vec<Value>>>,
    replies: Vec<Value>,
    reply_index: Cell<usize>,
    listen_replies: Value,
    listen_events: Value,
    navigate_events: Vec<Value>,
    handlers: Rc<RefCell<HandlerMap>>,
    next_handler: Cell<u64>,
    timer_begin: Value,
}

fn channel_key(channel: WebviewChannel) -> &'static str {
    match channel {
        WebviewChannel::Page => "page",
        WebviewChannel::Closed => "closed",
    }
}

impl FakeWebview {
    fn new(script: &Value) -> Self {
        let replies = list_of(script.get("replies"));
        let listen_replies = script
            .get("listenReplies")
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        let listen_events = script
            .get("listenEvents")
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        let navigate_events = list_of(script.get("navigateEvents"));
        let timer_begin = script
            .get("timer")
            .and_then(|timer| timer.get("begin"))
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        Self {
            log: Rc::new(RefCell::new(Vec::new())),
            replies,
            reply_index: Cell::new(0),
            listen_replies,
            listen_events,
            navigate_events,
            handlers: Rc::new(RefCell::new(HashMap::new())),
            next_handler: Cell::new(1),
            timer_begin,
        }
    }

    fn push_log(&self, entry: Value) {
        self.log.borrow_mut().push(entry);
    }

    fn take_reply(&self) -> Value {
        let index = self.reply_index.get();
        if index < self.replies.len() {
            self.reply_index.set(index + 1);
            self.replies.get(index).cloned().unwrap_or(Value::Null)
        } else {
            object(vec![
                ("ok", Value::Bool(false)),
                ("error", str_value("no scripted reply")),
            ])
        }
    }

    fn command_reply(&self) -> Result<Value, String> {
        reply_spec(Some(&self.take_reply()))
    }

    fn emit(&self, channel: &str, payload: Value) {
        let list: Vec<Handler> = self
            .handlers
            .borrow()
            .get(channel)
            .map(|entries| {
                entries
                    .iter()
                    .map(|(_, handler)| Rc::clone(handler))
                    .collect()
            })
            .unwrap_or_default();
        for handler in list {
            handler.borrow_mut()(payload.clone());
        }
    }

    fn emit_page(&self, payload: Value) {
        self.emit("page", payload);
    }

    fn emit_closed(&self) {
        self.emit("closed", Value::Null);
    }
}

fn script_request_json(request: &ScriptRequest) -> Value {
    match request {
        ScriptRequest::ReadElement { selector } => object(vec![
            ("kind", str_value("readElement")),
            ("selector", Value::String(selector.clone())),
        ]),
        ScriptRequest::ReadOutline => object(vec![("kind", str_value("readOutline"))]),
        ScriptRequest::Act(input) => object(vec![
            ("kind", str_value("act")),
            (
                "input",
                object(vec![
                    ("kind", Value::String(input.kind.clone())),
                    ("selector", Value::String(input.selector.clone())),
                    ("text", Value::String(input.text.clone())),
                    ("key", Value::String(input.key.clone())),
                    ("dx", number_or_null(input.dx)),
                    ("dy", number_or_null(input.dy)),
                ]),
            ),
        ]),
        ScriptRequest::MarkElement { selector } => object(vec![
            ("kind", str_value("markElement")),
            ("selector", Value::String(selector.clone())),
        ]),
        ScriptRequest::CapturePage => object(vec![("kind", str_value("capturePage"))]),
        ScriptRequest::CaptureElement => object(vec![("kind", str_value("captureElement"))]),
        ScriptRequest::PageText => object(vec![("kind", str_value("pageText"))]),
    }
}

impl Webview for FakeWebview {
    fn open(&self, url: &str) -> Result<(), String> {
        self.push_log(object(vec![
            ("op", str_value("open")),
            ("url", str_value(url)),
        ]));
        self.command_reply().map(|_| ())
    }

    fn navigate(&self, url: &str) -> Result<(), String> {
        self.push_log(object(vec![
            ("op", str_value("navigate")),
            ("url", str_value(url)),
        ]));
        let spec = self.take_reply();
        for payload in &self.navigate_events {
            self.emit_page(payload.clone());
        }
        reply_spec(Some(&spec)).map(|_| ())
    }

    fn back(&self) -> Result<(), String> {
        self.push_log(object(vec![("op", str_value("back"))]));
        self.command_reply().map(|_| ())
    }

    fn forward(&self) -> Result<(), String> {
        self.push_log(object(vec![("op", str_value("forward"))]));
        self.command_reply().map(|_| ())
    }

    fn reload(&self) -> Result<(), String> {
        self.push_log(object(vec![("op", str_value("reload"))]));
        self.command_reply().map(|_| ())
    }

    fn set_zoom(&self, percent: f64) -> Result<(), String> {
        self.push_log(object(vec![
            ("op", str_value("setZoom")),
            ("percent", number_or_null(percent)),
        ]));
        self.command_reply().map(|_| ())
    }

    fn set_device(&self, width: f64, height: f64) -> Result<(), String> {
        self.push_log(object(vec![
            ("op", str_value("setDevice")),
            ("width", number_or_null(width)),
            ("height", number_or_null(height)),
        ]));
        self.command_reply().map(|_| ())
    }

    fn close(&self) -> Result<(), String> {
        self.push_log(object(vec![("op", str_value("close"))]));
        self.command_reply().map(|_| ())
    }

    fn evaluate(&self, request: &ScriptRequest) -> Result<Value, String> {
        self.push_log(object(vec![
            ("op", str_value("evaluate")),
            ("request", script_request_json(request)),
        ]));
        self.command_reply()
    }

    fn screenshot(&self, kind: &str) -> Result<Value, String> {
        self.push_log(object(vec![
            ("op", str_value("screenshot")),
            ("kind", str_value(kind)),
        ]));
        self.command_reply()
    }

    fn listen(
        &self,
        channel: WebviewChannel,
        handler: Box<dyn FnMut(Value) + 'static>,
    ) -> Result<Box<dyn FnOnce()>, String> {
        let channel_name = channel_key(channel);
        self.push_log(object(vec![
            ("op", str_value("listen")),
            ("channel", str_value(channel_name)),
        ]));
        let spec = self
            .listen_replies
            .get(channel_name)
            .cloned()
            .unwrap_or_else(|| object(vec![("ok", Value::Bool(true))]));
        let ok = !matches!(
            spec.as_object().and_then(|o| o.get("ok")),
            Some(Value::Bool(false))
        );
        if !ok {
            return Err(text_or(
                spec.as_object().and_then(|o| o.get("error")),
                "error",
            ));
        }
        let id = self.next_handler.get();
        self.next_handler.set(id + 1);
        let shared_handler: Handler = Rc::new(RefCell::new(handler));
        self.handlers
            .borrow_mut()
            .entry(channel_name.to_owned())
            .or_default()
            .push((id, Rc::clone(&shared_handler)));
        for payload in list_of(self.listen_events.get(channel_name)) {
            shared_handler.borrow_mut()(payload);
        }
        let handlers = Rc::clone(&self.handlers);
        let log = Rc::clone(&self.log);
        let name = channel_name.to_owned();
        Ok(Box::new(move || {
            log.borrow_mut().push(object(vec![
                ("op", str_value("unlisten")),
                ("channel", str_value(&name)),
            ]));
            if let Some(entries) = handlers.borrow_mut().get_mut(&name) {
                entries.retain(|(entry_id, _)| *entry_id != id);
            }
        }))
    }

    fn schedule(&self, ms: f64, on_time: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()> {
        let ms_value = if ms.is_finite() {
            number_json(ms)
        } else {
            Value::from(0)
        };
        self.push_log(object(vec![
            ("op", str_value("schedule")),
            ("ms", ms_value),
        ]));
        for payload in list_of(self.timer_begin.get("pagePayloads")) {
            self.emit_page(payload);
        }
        if bool_field(self.timer_begin.get("timeout"), false) {
            on_time();
        }
        let log = Rc::clone(&self.log);
        Box::new(move || {
            log.borrow_mut()
                .push(object(vec![("op", str_value("clear"))]));
        })
    }

    fn pump(&self) {}
}

// --- fake editor ----------------------------------------------------------------------------

fn plugin_entries_from_json(value: Option<&Value>) -> Vec<PluginDataEntry> {
    list_of(value)
        .iter()
        .map(|entry| {
            let entry = entry.as_object();
            PluginDataEntry {
                plugin_id: text_of(entry.and_then(|o| o.get("pluginId"))),
                key: text_of(entry.and_then(|o| o.get("key"))),
                value: text_of(entry.and_then(|o| o.get("value"))),
            }
        })
        .collect()
}

fn is_browser_entry(plugin_id: &str, key: &str) -> bool {
    (plugin_id == "pairdraw" || plugin_id == "open-pencil") && key == "browserNode"
}

fn raw_is_browser(raw: &Value) -> bool {
    let Some(object) = raw.as_object() else {
        return false;
    };
    is_browser_entry(
        &text_of(object.get("pluginId")),
        &text_of(object.get("key")),
    )
}

fn single_entry_json(entry: &PluginDataEntry) -> Value {
    match entries_json(std::slice::from_ref(entry)) {
        Value::Array(mut items) => items.remove(0),
        _ => Value::Null,
    }
}

/// The raw plugin-data JSON for typed entries after a write: non-browser entries keep the
/// document's original JSON (a scripted entry may hold any JSON value); written browser entries
/// are strings.
fn typed_to_raw(typed: &[PluginDataEntry], previous: &[Value]) -> Vec<Value> {
    let previous_others: Vec<Value> = previous
        .iter()
        .filter(|raw| !raw_is_browser(raw))
        .cloned()
        .collect();
    let mut cursor = 0usize;
    typed
        .iter()
        .map(|entry| {
            if is_browser_entry(&entry.plugin_id, &entry.key) {
                return single_entry_json(entry);
            }
            if let Some(raw) = previous_others.get(cursor) {
                let matches = raw.as_object().is_some_and(|object| {
                    text_of(object.get("pluginId")) == entry.plugin_id
                        && text_of(object.get("key")) == entry.key
                });
                if matches {
                    cursor += 1;
                    return raw.clone();
                }
            }
            single_entry_json(entry)
        })
        .collect()
}

struct FakeNode {
    id: String,
    snapshot: NodeSnapshot,
    raw_plugin: Vec<Value>,
}

struct FakeEditor {
    log: Rc<RefCell<Vec<Value>>>,
    nodes: Vec<FakeNode>,
    page_id: String,
    next_id: String,
}

impl FakeEditor {
    fn new(seed: Option<&Value>, log: Rc<RefCell<Vec<Value>>>) -> Self {
        let seed_obj = seed.and_then(Value::as_object);
        let mut nodes: Vec<FakeNode> = Vec::new();
        for raw in list_of(seed_obj.and_then(|s| s.get("nodes"))) {
            let entry = raw.as_object();
            let id = text_of(entry.and_then(|e| e.get("id")));
            let (plugin_data, raw_plugin) = if let Some(entries) = raw.as_object() {
                if let Some(raw_entries) = entries.get("pluginData") {
                    let raw_list = list_of(Some(raw_entries));
                    (
                        plugin_entries_from_json(Some(&Value::Array(raw_list.clone()))),
                        raw_list,
                    )
                } else if let Some(record) = entries.get("record") {
                    let extra_raw = list_of(entries.get("extraPluginData"));
                    let extra = plugin_entries_from_json(Some(&Value::Array(extra_raw.clone())));
                    let typed = with_browser_node(&extra, Some(record));
                    let raw_list = typed_to_raw(&typed, &extra_raw);
                    (typed, raw_list)
                } else {
                    (Vec::new(), Vec::new())
                }
            } else {
                (Vec::new(), Vec::new())
            };
            let fills = list_of(entry.and_then(|e| e.get("fills")));
            nodes.push(FakeNode {
                id,
                snapshot: NodeSnapshot { plugin_data, fills },
                raw_plugin,
            });
        }
        Self {
            log,
            nodes,
            page_id: text_or(seed_obj.and_then(|s| s.get("pageId")), "page-1"),
            next_id: text_or(seed_obj.and_then(|s| s.get("nextId")), "created-1"),
        }
    }

    fn snapshot_json(&self) -> Value {
        Value::Array(
            self.nodes
                .iter()
                .map(|node| {
                    object(vec![
                        ("id", Value::String(node.id.clone())),
                        ("pluginData", Value::Array(node.raw_plugin.clone())),
                        ("fills", Value::Array(node.snapshot.fills.clone())),
                    ])
                })
                .collect(),
        )
    }

    fn push_log(&self, entry: Value) {
        self.log.borrow_mut().push(entry);
    }

    fn node_mut(&mut self, node_id: &str) -> Option<&mut FakeNode> {
        self.nodes.iter_mut().find(|node| node.id == node_id)
    }
}

impl BrowserEditor for FakeEditor {
    fn node(&self, node_id: &str) -> Option<NodeSnapshot> {
        self.push_log(object(vec![
            ("op", str_value("getNode")),
            ("id", str_value(node_id)),
        ]));
        self.nodes
            .iter()
            .find(|node| node.id == node_id)
            .map(|node| node.snapshot.clone())
    }

    fn current_page_id(&self) -> String {
        self.push_log(object(vec![("op", str_value("currentPageId"))]));
        self.page_id.clone()
    }

    fn record_edit(&mut self, label: &str) {
        self.push_log(object(vec![
            ("op", str_value("recordEdit")),
            ("label", str_value(label)),
        ]));
    }

    fn store_image(&mut self, hash: &str, png: &[u8]) {
        self.push_log(object(vec![
            ("op", str_value("storeImage")),
            ("hash", str_value(hash)),
            ("bytes", bytes_json(png)),
        ]));
    }

    fn create_image_node(&mut self, kind: &str, page_id: &str, props: ImageNodeProps) -> String {
        let raw_plugin = typed_to_raw(&props.plugin_data, &[]);
        let props_json = object(vec![
            ("name", Value::String(props.name.clone())),
            ("x", number_json(props.x)),
            ("y", number_json(props.y)),
            ("width", number_json(props.width)),
            ("height", number_json(props.height)),
            ("fills", Value::Array(props.fills.clone())),
            ("pluginData", Value::Array(raw_plugin.clone())),
        ]);
        self.push_log(object(vec![
            ("op", str_value("createNode")),
            ("kind", str_value(kind)),
            ("parentId", str_value(page_id)),
            ("props", props_json),
        ]));
        let id = self.next_id.clone();
        self.nodes.push(FakeNode {
            id: id.clone(),
            snapshot: NodeSnapshot {
                plugin_data: props.plugin_data,
                fills: props.fills,
            },
            raw_plugin,
        });
        id
    }

    fn update_node(&mut self, node_id: &str, patch: NodePatch) {
        let previous: Vec<Value> = self
            .nodes
            .iter()
            .find(|node| node.id == node_id)
            .map(|node| node.raw_plugin.clone())
            .unwrap_or_default();
        let raw_plugin = patch
            .plugin_data
            .as_ref()
            .map(|plugin_data| typed_to_raw(plugin_data, &previous));
        let mut patch_map = Map::new();
        if let Some(width) = patch.width {
            patch_map.insert("width".into(), number_json(width));
        }
        if let Some(height) = patch.height {
            patch_map.insert("height".into(), number_json(height));
        }
        if let Some(fills) = &patch.fills {
            patch_map.insert("fills".into(), Value::Array(fills.clone()));
        }
        if let Some(raw) = &raw_plugin {
            patch_map.insert("pluginData".into(), Value::Array(raw.clone()));
        }
        self.push_log(object(vec![
            ("op", str_value("updateNode")),
            ("id", str_value(node_id)),
            ("patch", Value::Object(patch_map)),
        ]));
        if let Some(node) = self.node_mut(node_id) {
            if let Some(fills) = &patch.fills {
                node.snapshot.fills = fills.clone();
            }
            if let Some(plugin_data) = &patch.plugin_data {
                node.snapshot.plugin_data = plugin_data.clone();
            }
            if let Some(raw) = raw_plugin {
                node.raw_plugin = raw;
            }
        }
    }

    fn update_plugin_data_with_undo(
        &mut self,
        node_id: &str,
        plugin_data: Vec<PluginDataEntry>,
        label: &str,
    ) {
        let previous: Vec<Value> = self
            .nodes
            .iter()
            .find(|node| node.id == node_id)
            .map(|node| node.raw_plugin.clone())
            .unwrap_or_default();
        let raw_plugin = typed_to_raw(&plugin_data, &previous);
        self.push_log(object(vec![
            ("op", str_value("updateNodeWithUndo")),
            ("id", str_value(node_id)),
            (
                "changes",
                object(vec![("pluginData", Value::Array(raw_plugin.clone()))]),
            ),
            ("label", str_value(label)),
        ]));
        if let Some(node) = self.node_mut(node_id) {
            node.snapshot.plugin_data = plugin_data;
            node.raw_plugin = raw_plugin;
        }
    }

    fn select(&mut self, ids: &[String]) {
        self.push_log(object(vec![
            ("op", str_value("select")),
            (
                "ids",
                Value::Array(ids.iter().cloned().map(Value::String).collect()),
            ),
        ]));
    }
}

// --- fake canvas ----------------------------------------------------------------------------

struct FakeCanvas {
    log: Rc<RefCell<Vec<Value>>>,
    place_error: String,
    paste: Value,
}

impl FakeCanvas {
    fn new(script: &Value, log: Rc<RefCell<Vec<Value>>>) -> Self {
        Self {
            log,
            place_error: text_of(script.get("placeError")),
            paste: script
                .get("paste")
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new())),
        }
    }
}

impl BrowserCanvas for FakeCanvas {
    fn place_image_files(
        &mut self,
        files: &[BrowserImageFile],
        x: f64,
        y: f64,
    ) -> Result<(), String> {
        let entries: Vec<Value> = files
            .iter()
            .map(|file| {
                object(vec![
                    ("name", Value::String(file.name.clone())),
                    ("type", Value::String(file.mime_type.clone())),
                    ("bytes", bytes_json(&file.bytes)),
                ])
            })
            .collect();
        self.log.borrow_mut().push(object(vec![
            ("op", str_value("placeImageFiles")),
            ("files", Value::Array(entries)),
            ("x", number_json(x)),
            ("y", number_json(y)),
        ]));
        if !self.place_error.is_empty() {
            return Err(self.place_error.clone());
        }
        Ok(())
    }

    fn paste_web_clipboard_html(&mut self, html: &str) -> Result<bool, String> {
        self.log.borrow_mut().push(object(vec![
            ("op", str_value("pasteWebClipboardHTML")),
            ("html", str_value(html)),
        ]));
        if matches!(
            self.paste.as_object().and_then(|o| o.get("ok")),
            Some(Value::Bool(false))
        ) {
            return Err(text_or(
                self.paste.as_object().and_then(|o| o.get("error")),
                "edit failed",
            ));
        }
        Ok(bool_field(self.paste.get("value"), false))
    }
}

// --- actions --------------------------------------------------------------------------------

struct FakeNodeActions {
    log: Rc<RefCell<Vec<Value>>>,
    shot: Value,
    after_shot: Option<String>,
    seen: Option<String>,
}

impl FakeNodeActions {
    fn new(script: &Value, log: Rc<RefCell<Vec<Value>>>) -> Self {
        let spec = script.get("actions").and_then(Value::as_object);
        let shot = spec
            .and_then(|s| s.get("screenshot"))
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        let captured = spec
            .and_then(|s| s.get("capturedAddress"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        Self {
            log,
            shot,
            after_shot: spec
                .and_then(|s| s.get("afterShot"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            seen: captured,
        }
    }
}

impl BrowserNodeActions for FakeNodeActions {
    fn screenshot(&mut self) -> Result<Vec<u8>, String> {
        self.log
            .borrow_mut()
            .push(object(vec![("op", str_value("screenshot"))]));
        if let Some(after) = &self.after_shot {
            self.seen = Some(after.clone());
        }
        let shot = self.shot.clone();
        if matches!(
            shot.as_object().and_then(|o| o.get("ok")),
            Some(Value::Bool(false))
        ) {
            return Err(text_or(
                shot.as_object().and_then(|o| o.get("error")),
                "error",
            ));
        }
        let png_base64 = shot.as_object().and_then(|o| o.get("pngBase64"));
        if let Some(Value::String(encoded)) = png_base64 {
            return js_base64_to_uint8_array(encoded);
        }
        Ok(bytes_from_list(shot.as_object().and_then(|o| o.get("png"))))
    }

    fn captured_address(&mut self) -> Option<String> {
        self.log.borrow_mut().push(object(vec![
            ("op", str_value("capturedAddress")),
            ("value", opt_value(self.seen.as_ref())),
        ]));
        self.seen.clone()
    }
}

struct FakeLoadWait {
    log: Rc<RefCell<Vec<Value>>>,
    armed_spec: Value,
    done_spec: Value,
}

impl BrowserNodeLoadWait for FakeLoadWait {
    fn armed(&mut self) -> Result<(), String> {
        let armed = &self.armed_spec;
        if matches!(
            armed.as_object().and_then(|o| o.get("ok")),
            Some(Value::Bool(false))
        ) {
            return Err(text_or(
                armed.as_object().and_then(|o| o.get("error")),
                "error",
            ));
        }
        Ok(())
    }

    fn begin(&mut self) {
        self.log
            .borrow_mut()
            .push(object(vec![("op", str_value("begin"))]));
    }

    fn done(&mut self) -> Result<String, String> {
        let done = &self.done_spec;
        if matches!(
            done.as_object().and_then(|o| o.get("ok")),
            Some(Value::Bool(false))
        ) {
            return Err(text_or(
                done.as_object().and_then(|o| o.get("error")),
                "error",
            ));
        }
        Ok(text_of(done.as_object().and_then(|o| o.get("url"))))
    }

    fn cancel(&mut self) {
        self.log
            .borrow_mut()
            .push(object(vec![("op", str_value("cancel"))]));
    }
}

struct FakeRefreshActions<'a> {
    base: FakeNodeActions,
    log: Rc<RefCell<Vec<Value>>>,
    navigate_spec: Value,
    wait_spec: Option<Value>,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl FakeRefreshActions<'_> {
    fn new(script: &Value, log: Rc<RefCell<Vec<Value>>>) -> Self {
        let spec = script.get("actions").and_then(Value::as_object);
        Self {
            base: FakeNodeActions::new(script, Rc::clone(&log)),
            navigate_spec: spec
                .and_then(|s| s.get("navigate"))
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new())),
            wait_spec: spec.and_then(|s| s.get("wait")).cloned(),
            log,
            _marker: std::marker::PhantomData,
        }
    }
}

impl BrowserNodeActions for FakeRefreshActions<'_> {
    fn screenshot(&mut self) -> Result<Vec<u8>, String> {
        self.base.screenshot()
    }

    fn captured_address(&mut self) -> Option<String> {
        self.base.captured_address()
    }
}

impl<'a> BrowserNodeRefreshActions<'a> for FakeRefreshActions<'a> {
    fn navigate(&mut self, url: &str) -> Result<(), String> {
        self.log.borrow_mut().push(object(vec![
            ("op", str_value("navigate")),
            ("url", str_value(url)),
        ]));
        if matches!(
            self.navigate_spec.as_object().and_then(|o| o.get("ok")),
            Some(Value::Bool(false))
        ) {
            return Err(text_or(
                self.navigate_spec.as_object().and_then(|o| o.get("error")),
                "error",
            ));
        }
        Ok(())
    }

    fn wait_for_load(&mut self) -> Result<Box<dyn BrowserNodeLoadWait + 'a>, String> {
        self.log
            .borrow_mut()
            .push(object(vec![("op", str_value("waitForLoad"))]));
        let forbid = match &self.wait_spec {
            None => true,
            Some(Value::String(text)) => text == "forbid",
            Some(_) => false,
        };
        if forbid {
            return Err("refresh waited for a load without moving the page".to_owned());
        }
        let wait_spec = self.wait_spec.as_ref().and_then(Value::as_object);
        let armed = wait_spec
            .and_then(|s| s.get("armed"))
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        let done = wait_spec
            .and_then(|s| s.get("done"))
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        Ok(Box::new(FakeLoadWait {
            log: Rc::clone(&self.log),
            armed_spec: armed,
            done_spec: done,
        }))
    }
}

struct FakeToolActions {
    log: Rc<RefCell<Vec<Value>>>,
    spec: Value,
}

impl FakeToolActions {
    fn reply(&self, name: &str) -> Result<Value, String> {
        let value = self.spec.as_object().and_then(|s| s.get(name));
        reply_spec(value)
    }
}

impl BrowserToolActions for FakeToolActions {
    fn navigate(&mut self, url: Option<&str>) -> Result<(), String> {
        self.log.borrow_mut().push(object(vec![
            ("op", str_value("navigate")),
            ("url", opt_value(url.map(str::to_owned).as_ref())),
        ]));
        self.reply("navigate").map(|_| ())
    }

    fn screenshot(&mut self, kind: Option<&str>) -> Result<Vec<u8>, String> {
        self.log.borrow_mut().push(object(vec![
            ("op", str_value("screenshot")),
            ("kind", opt_value(kind.map(str::to_owned).as_ref())),
        ]));
        let reply = self.reply("screenshot")?;
        let value = reply.as_object();
        if let Some(Value::String(encoded)) = value.and_then(|o| o.get("pngBase64")) {
            return js_base64_to_uint8_array(encoded);
        }
        Ok(bytes_from_list(value.and_then(|o| o.get("png"))))
    }

    fn capture_element(&mut self) -> Result<String, String> {
        self.log
            .borrow_mut()
            .push(object(vec![("op", str_value("captureElement"))]));
        let reply = self.reply("captureElement")?;
        Ok(text_of(Some(&reply)))
    }

    fn read_element(&mut self, selector: Option<&str>) -> Result<String, String> {
        self.log.borrow_mut().push(object(vec![
            ("op", str_value("readElement")),
            ("selector", opt_value(selector.map(str::to_owned).as_ref())),
        ]));
        let reply = self.reply("readElement")?;
        Ok(text_of(Some(&reply)))
    }

    fn read_outline(&mut self) -> Result<String, String> {
        self.log
            .borrow_mut()
            .push(object(vec![("op", str_value("readOutline"))]));
        let reply = self.reply("readOutline")?;
        Ok(text_of(Some(&reply)))
    }
}

fn act_input_from_json(value: Option<&Value>) -> BrowserActInput {
    let o = value.and_then(Value::as_object);
    BrowserActInput {
        kind: text_of(o.and_then(|v| v.get("kind"))),
        selector: text_of(o.and_then(|v| v.get("selector"))),
        text: text_of(o.and_then(|v| v.get("text"))),
        key: text_of(o.and_then(|v| v.get("key"))),
        dx: num(o.and_then(|v| v.get("dx"))),
        dy: num(o.and_then(|v| v.get("dy"))),
    }
}

fn session_from(value: Option<&Value>) -> BrowserNodeSession {
    let s = value.and_then(Value::as_object);
    BrowserNodeSession {
        desktop: bool_field(s.and_then(|o| o.get("desktop")), false),
        open: bool_field(s.and_then(|o| o.get("open")), false),
        url: s
            .and_then(|o| o.get("url"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        preset: text_or(s.and_then(|o| o.get("preset")), "desktop"),
    }
}

fn outcome_json(outcome: &BrowserNodeOutcome) -> Value {
    outcome.to_json()
}

fn capture_value(result: Result<Value, String>) -> Value {
    match result {
        Ok(value) => object(vec![("ok", Value::Bool(true)), ("value", value)]),
        Err(error) => object(vec![
            ("ok", Value::Bool(false)),
            ("error", Value::String(error)),
        ]),
    }
}

fn capture_unit(result: Result<(), String>) -> Value {
    match result {
        Ok(()) => object(vec![("ok", Value::Bool(true))]),
        Err(error) => object(vec![
            ("ok", Value::Bool(false)),
            ("error", Value::String(error)),
        ]),
    }
}

/// `Number(value)` for the values a JSON script carries.
fn js_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(true)) => 1.0,
        Some(Value::Bool(false)) => 0.0,
        Some(Value::Number(number)) => number.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                0.0
            } else {
                trimmed.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        Some(Value::Array(items)) if items.is_empty() => 0.0,
        Some(Value::Array(items)) if items.len() == 1 => js_number(items.first()),
        Some(_) => f64::NAN,
    }
}

fn mark_from_json(value: Option<&Value>) -> Option<ElementMark> {
    match value {
        Some(Value::Object(map)) => Some(ElementMark {
            url: text_of(map.get("url")),
            selector: text_of(map.get("selector")),
        }),
        Some(Value::Array(_)) => Some(ElementMark {
            url: String::new(),
            selector: String::new(),
        }),
        _ => None,
    }
}

struct FakeMarkActions {
    log: Rc<RefCell<Vec<Value>>>,
    show_error: Option<String>,
    clear_error: Option<String>,
}

impl ElementMarkActions for FakeMarkActions {
    fn show(&mut self, selector: &str) -> Result<(), String> {
        self.log.borrow_mut().push(object(vec![
            ("op", str_value("show")),
            ("selector", str_value(selector)),
        ]));
        match &self.show_error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }

    fn clear(&mut self) -> Result<(), String> {
        self.log
            .borrow_mut()
            .push(object(vec![("op", str_value("clear"))]));
        match &self.clear_error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
}

fn arm_step(wait: &BrowserPageWait) -> (String, Option<String>) {
    match wait.armed_result() {
        None => ("pending".to_owned(), None),
        Some(Ok(())) => ("resolved".to_owned(), None),
        Some(Err(error)) => ("rejected".to_owned(), Some(error)),
    }
}

fn done_step(wait: &BrowserPageWait) -> (String, Option<String>, Option<String>) {
    match wait.done_result() {
        None => ("pending".to_owned(), None, None),
        Some(Ok(url)) => ("resolved".to_owned(), Some(url), None),
        Some(Err(error)) => ("rejected".to_owned(), None, Some(error)),
    }
}

fn run_wait_for_browser_page(script: &Value) -> Value {
    let deadline = num(script.get("deadlineMs"));
    let listen_spec = script.get("listen").and_then(Value::as_object);
    let listen_mode = text_or(listen_spec.and_then(|s| s.get("mode")), "ok");
    let listen_error = text_or(listen_spec.and_then(|s| s.get("error")), "listen failed");
    let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
    let unsubscribed = Rc::new(RefCell::new(false));
    let cleared = Rc::new(RefCell::new(false));
    let make_stop = {
        let log = Rc::clone(&log);
        let unsubscribed = Rc::clone(&unsubscribed);
        move || -> Box<dyn FnOnce()> {
            Box::new(move || {
                *unsubscribed.borrow_mut() = true;
                log.borrow_mut()
                    .push(object(vec![("op", str_value("unsubscribe"))]));
            })
        }
    };
    let wait = BrowserPageWait::new(deadline);
    let pending_stop: CallbackSlot = Rc::new(RefCell::new(None));
    match listen_mode.as_str() {
        "throw" | "reject" => wait.attach_listener(Err(listen_error)),
        "deferred" => {
            *pending_stop.borrow_mut() = Some(make_stop());
        }
        _ => wait.attach_listener(Ok(make_stop())),
    }
    let schedule_mode = text_or(script.get("schedule"), "manual");
    let timer_callback: CallbackSlot = Rc::new(RefCell::new(None));
    let mut results: Vec<Value> = Vec::new();
    for raw in list_of(script.get("steps")) {
        let step = raw.as_object();
        let kind = text_of(step.and_then(|o| o.get("op")));
        match kind.as_str() {
            "arm" => {
                let (armed, error) = arm_step(&wait);
                results.push(object(vec![
                    ("armed", Value::String(armed)),
                    ("error", error.map_or(Value::Null, Value::String)),
                ]));
            }
            "payload" => {
                let payload = step
                    .and_then(|o| o.get("payload"))
                    .cloned()
                    .unwrap_or(Value::Null);
                wait.on_payload(&payload);
            }
            "begin" => {
                let log = Rc::clone(&log);
                let cleared = Rc::clone(&cleared);
                let timer_callback = Rc::clone(&timer_callback);
                let mode = schedule_mode.clone();
                wait.begin_with(&mut |on_time| {
                    log.borrow_mut().push(object(vec![
                        ("op", str_value("schedule")),
                        ("ms", number_or_null(deadline)),
                    ]));
                    if mode == "sync" {
                        on_time();
                    } else {
                        *timer_callback.borrow_mut() = Some(on_time);
                    }
                    let log = Rc::clone(&log);
                    let cleared = Rc::clone(&cleared);
                    Box::new(move || {
                        *cleared.borrow_mut() = true;
                        log.borrow_mut()
                            .push(object(vec![("op", str_value("clear"))]));
                    })
                });
                results.push(Value::Null);
            }
            "done" => {
                let (done, value, error) = done_step(&wait);
                results.push(object(vec![
                    ("done", Value::String(done)),
                    ("value", value.map_or(Value::Null, Value::String)),
                    ("error", error.map_or(Value::Null, Value::String)),
                ]));
            }
            "cancel" => {
                wait.cancel();
                results.push(Value::Null);
            }
            "timeout" => {
                let callback = timer_callback.borrow_mut().take();
                if let Some(callback) = callback {
                    callback();
                }
                results.push(Value::Null);
            }
            "resolveListen" => {
                let stop = pending_stop.borrow_mut().take();
                if let Some(stop) = stop {
                    wait.attach_listener(Ok(stop));
                }
                results.push(Value::Null);
            }
            "rejectListen" => {
                let stop = pending_stop.borrow_mut().take();
                if stop.is_some() {
                    let error = text_or(step.and_then(|o| o.get("error")), "listen failed");
                    wait.attach_listener(Err(error));
                }
                results.push(Value::Null);
            }
            "state" => {
                let (armed, _) = arm_step(&wait);
                let (done, _, _) = done_step(&wait);
                results.push(object(vec![
                    ("unsubscribed", Value::Bool(*unsubscribed.borrow())),
                    ("cleared", Value::Bool(*cleared.borrow())),
                    ("armed", Value::String(armed)),
                    ("done", Value::String(done)),
                ]));
            }
            _ => results.push(object(vec![(
                "error",
                Value::String(format!("unknown op {kind}")),
            )])),
        }
    }
    let (armed, armed_error) = arm_step(&wait);
    let (done, done_value, done_error) = done_step(&wait);
    let mut outcomes = Map::new();
    outcomes.insert("armed".into(), Value::String(armed));
    outcomes.insert("done".into(), Value::String(done));
    if let Some(url) = done_value {
        outcomes.insert("doneValue".into(), Value::String(url));
    }
    let error = armed_error.or(done_error);
    if let Some(error) = error {
        outcomes.insert("error".into(), Value::String(error));
    }
    object(vec![
        ("results", Value::Array(results)),
        ("outcomes", Value::Object(outcomes)),
        ("log", Value::Array(log.borrow().clone())),
    ])
}

fn window_call_outcome(
    name: &str,
    script: &Value,
    webview: &FakeWebview,
    state: &mut BrowserSessionState,
) -> Value {
    match name {
        "open" => capture_unit(open_browser_window(
            webview,
            state,
            &text_of(script.get("url")),
        )),
        "navigate" => capture_unit(navigate_browser_window(
            webview,
            state,
            &text_of(script.get("url")),
        )),
        "back" => capture_unit(go_back(webview)),
        "forward" => capture_unit(go_forward(webview)),
        "reload" => capture_unit(reload_browser_window(webview)),
        "zoom" => capture_unit(zoom_browser_window(webview, num(script.get("percent")))),
        "size" => capture_unit(size_browser_window(
            webview,
            num(script.get("width")),
            num(script.get("height")),
        )),
        "close" => capture_unit(close_browser_window(webview)),
        "capturePage" => capture_value(capture_browser_page(webview).map(Value::String)),
        "captureElement" => capture_value(capture_browser_element(webview).map(Value::String)),
        "screenshot" => capture_value(
            screenshot_browser(webview, &text_of(script.get("kind")))
                .map(|bytes| bytes_json(&bytes)),
        ),
        "readElement" => capture_value(
            read_browser_element(webview, &text_of(script.get("selector"))).map(Value::String),
        ),
        "readOutline" => capture_value(read_browser_outline(webview).map(Value::String)),
        "markElement" => capture_unit(mark_browser_element(
            webview,
            &text_of(script.get("selector")),
        )),
        "act" => capture_value(
            act_in_browser(webview, act_input_from_json(script.get("input"))).map(Value::String),
        ),
        "readPageText" => capture_value(read_browser_page_text(webview)),
        _ => capture_value(Err(format!("unknown window call {name}"))),
    }
}

async fn run_script(script: &Value) -> Result<Value, String> {
    let op = text_of(script.get("op"));
    match op.as_str() {
        "urlPolicy" => {
            let input = text_of(script.get("input"));
            let policy = browser_url_policy(&input);
            Ok(match policy {
                BrowserUrlPolicy::Ok { url } => {
                    object(vec![("ok", Value::Bool(true)), ("url", Value::String(url))])
                }
                BrowserUrlPolicy::Err { reason, input } => object(vec![
                    ("ok", Value::Bool(false)),
                    ("reason", str_value(reason.as_str())),
                    ("input", Value::String(input)),
                ]),
            })
        }
        "displayURL" => Ok(Value::String(browser_display_url(&text_of(
            script.get("url"),
        )))),
        "state" => Ok(Value::Array(run_state_steps(script.get("steps")))),
        "pageTextPayload" => {
            let value = script.get("value").cloned().unwrap_or(Value::Null);
            Ok(page_text_payload(&value))
        }
        "acceptElementReading" => Ok(capture_value(accept_element_reading(&text_of(
            script.get("raw"),
        )))),
        "acceptPageOutline" => Ok(capture_value(accept_page_outline(&text_of(
            script.get("raw"),
        )))),
        "acceptActResult" => Ok(capture_value(
            accept_act_result(&text_of(script.get("raw"))).map(Value::String),
        )),
        "actError" => Ok(Value::String(
            act_error(&text_of(script.get("code"))).to_owned(),
        )),
        "prepareBrowserAct" => {
            let input = act_input_from_json(script.get("input"));
            Ok(prepare_browser_act(&input).map_or(Value::Null, str_value))
        }
        "browserHost" => {
            let url = script.get("url").and_then(Value::as_str);
            Ok(browser_host(url).map_or(Value::Null, Value::String))
        }
        "placeScreenshot" => {
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let mut canvas = FakeCanvas::new(script, Rc::clone(&log));
            let png = bytes_from_list(script.get("png"));
            let outcome = capture_unit(place_browser_screenshot(
                &mut canvas,
                &png,
                &text_of(script.get("name")),
            ));
            Ok(object(vec![
                ("outcome", outcome),
                ("log", Value::Array(log.borrow().clone())),
            ]))
        }
        "importCapture" => {
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let mut canvas = FakeCanvas::new(script, Rc::clone(&log));
            let outcome = capture_value(
                import_browser_capture(&mut canvas, &text_of(script.get("html"))).map(Value::Bool),
            );
            Ok(object(vec![
                ("outcome", outcome),
                ("log", Value::Array(log.borrow().clone())),
            ]))
        }
        "isToolCommand" => Ok(Value::Bool(is_browser_tool_command(&text_of(
            script.get("command"),
        )))),
        "toolCall" => {
            let args = script.get("args").cloned().unwrap_or(Value::Null);
            let result = browser_tool_call(
                &text_of(script.get("command")),
                &args,
                bool_field(script.get("desktop"), false),
                bool_field(script.get("open"), false),
            );
            Ok(match result {
                Ok(call) => object(vec![("ok", Value::Bool(true)), ("call", call.to_json())]),
                Err(error) => object(vec![
                    ("ok", Value::Bool(false)),
                    ("error", Value::String(error)),
                ]),
            })
        }
        "runTool" => {
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let mut canvas = FakeCanvas::new(script, Rc::clone(&log));
            let raw = script.get("call").and_then(Value::as_object);
            let call = BrowserToolCall {
                command: text_of(raw.and_then(|o| o.get("command"))),
                url: opt_text(raw.and_then(|o| o.get("url"))),
                selector: opt_text(raw.and_then(|o| o.get("selector"))),
                kind: opt_text(raw.and_then(|o| o.get("kind"))),
            };
            let mut actions = FakeToolActions {
                log: Rc::clone(&log),
                spec: script
                    .get("actions")
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new())),
            };
            let outcome = capture_value(run_browser_tool(&mut canvas, &call, &mut actions));
            Ok(object(vec![
                ("outcome", outcome),
                ("log", Value::Array(log.borrow().clone())),
            ]))
        }
        "markHover" => {
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let errors = script.get("actionError").and_then(Value::as_object);
            let mut actions = FakeMarkActions {
                log: Rc::clone(&log),
                show_error: errors
                    .and_then(|o| o.get("show"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                clear_error: errors
                    .and_then(|o| o.get("clear"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            };
            let mark = mark_from_json(script.get("mark"));
            let page_obj = script.get("page").and_then(Value::as_object);
            let page = MarkPage {
                open: bool_field(page_obj.and_then(|o| o.get("open")), false),
                url: page_obj
                    .and_then(|o| o.get("url"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            };
            let outcome = capture_unit(apply_element_mark_hover(
                mark.as_ref(),
                bool_field(script.get("on"), false),
                &page,
                &mut actions,
            ));
            Ok(object(vec![
                ("outcome", outcome),
                ("log", Value::Array(log.borrow().clone())),
            ]))
        }
        "hoverMark" => {
            let webview = FakeWebview::new(script);
            let state = reset_state(script.get("state"));
            let mark = mark_from_json(script.get("mark"));
            hover_element_mark(
                &state,
                &webview,
                true,
                mark.as_ref(),
                bool_field(script.get("on"), false),
            );
            Ok(object(vec![
                ("outcome", capture_unit(Ok(()))),
                ("log", Value::Array(webview.log.borrow().clone())),
                ("state", state_json(&state)),
            ]))
        }
        "toolbarAddress" => {
            let result = browser_address_request(
                &text_of(script.get("input")),
                bool_field(script.get("desktop"), false),
            );
            Ok(match result {
                Ok(value) => object(vec![
                    ("ok", Value::Bool(true)),
                    ("value", Value::String(value)),
                ]),
                Err(reason) => object(vec![
                    ("ok", Value::Bool(false)),
                    ("reason", str_value(reason.as_str())),
                ]),
            })
        }
        "toolbarZoom" => {
            let result = browser_zoom_request(
                num(script.get("percent")),
                bool_field(script.get("desktop"), false),
            );
            Ok(match result {
                Ok(value) => object(vec![
                    ("ok", Value::Bool(true)),
                    ("value", number_json(f64::from(value))),
                ]),
                Err(reason) => object(vec![
                    ("ok", Value::Bool(false)),
                    ("reason", str_value(reason.as_str())),
                ]),
            })
        }
        "toolbarDevice" => {
            let result = browser_device_request(
                &text_of(script.get("id")),
                bool_field(script.get("desktop"), false),
            );
            Ok(match result {
                Ok(device) => object(vec![
                    ("ok", Value::Bool(true)),
                    ("value", device_json(&device)),
                ]),
                Err(reason) => object(vec![
                    ("ok", Value::Bool(false)),
                    ("reason", str_value(reason.as_str())),
                ]),
            })
        }
        "captureFailure" => {
            let detail = text_of(script.get("detail"));
            Ok(match browser_capture_failure(&detail) {
                app_browser::toolbar::BrowserCaptureFailure::Cancelled => {
                    object(vec![("cancelled", Value::Bool(true))])
                }
                app_browser::toolbar::BrowserCaptureFailure::Detail(detail) => object(vec![
                    ("cancelled", Value::Bool(false)),
                    ("detail", Value::String(detail)),
                ]),
            })
        }
        "windowCall" => {
            let webview = FakeWebview::new(script);
            let mut state = reset_state(script.get("state"));
            let name = text_of(script.get("name"));
            let outcome = window_call_outcome(&name, script, &webview, &mut state);
            Ok(object(vec![
                ("outcome", outcome),
                ("log", Value::Array(webview.log.borrow().clone())),
                ("state", state_json(&state)),
            ]))
        }
        "listenPage" => {
            let webview = FakeWebview::new(script);
            let state = reset_state(script.get("state"));
            let received: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let received_handler = Rc::clone(&received);
            let handler: Box<dyn FnMut(Value) + 'static> = Box::new(move |payload| {
                received_handler
                    .borrow_mut()
                    .push(object(vec![("received", payload)]));
            });
            let (outcome, subscription): (Value, Option<BrowserSubscription>) =
                match listen_for_browser_page(&webview, handler) {
                    Ok(subscription) => (capture_unit(Ok(())), Some(subscription)),
                    Err(error) => (capture_unit(Err(error)), None),
                };
            for payload in list_of(script.get("payloads")) {
                webview.emit_page(payload);
            }
            if let Some(subscription) = subscription {
                subscription.stop();
            }
            for payload in list_of(script.get("afterStop")) {
                webview.emit_page(payload);
            }
            Ok(object(vec![
                ("outcome", outcome),
                ("received", Value::Array(received.borrow().clone())),
                ("log", Value::Array(webview.log.borrow().clone())),
                ("state", state_json(&state)),
            ]))
        }
        "watchWindow" => {
            let webview = FakeWebview::new(script);
            let state = Rc::new(RefCell::new(reset_state(script.get("state"))));
            let (outcome, mut watch): (Value, Option<BrowserWindowWatch>) =
                match watch_browser_window(&webview, Rc::clone(&state)) {
                    Ok(watch) => (capture_unit(Ok(())), Some(watch)),
                    Err(error) => (capture_unit(Err(error)), None),
                };
            let emit_event = |raw: &Value| {
                let event = raw.as_object();
                let channel = text_or(event.and_then(|o| o.get("channel")), "page");
                if channel == "closed" {
                    webview.emit_closed();
                } else {
                    let payload = event
                        .and_then(|o| o.get("payload"))
                        .cloned()
                        .unwrap_or(Value::Null);
                    webview.emit_page(payload);
                }
            };
            for raw in list_of(script.get("events")) {
                emit_event(&raw);
            }
            if let Some(watch) = &mut watch {
                watch.stop();
            }
            for raw in list_of(script.get("afterStop")) {
                emit_event(&raw);
            }
            Ok(object(vec![
                ("outcome", outcome),
                ("log", Value::Array(webview.log.borrow().clone())),
                ("state", state_json(&state.borrow())),
            ]))
        }
        "createFromPage" => {
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let mut editor = FakeEditor::new(script.get("editor"), Rc::clone(&log));
            let mut actions = FakeNodeActions::new(script, Rc::clone(&log));
            let session = session_from(script.get("session"));
            let outcome = create_browser_node_from_page(
                &mut editor,
                &session,
                &mut actions,
                &text_of(script.get("refreshedAt")),
            );
            Ok(object(vec![
                ("outcome", outcome_json(&outcome)),
                ("log", Value::Array(log.borrow().clone())),
                ("nodes", editor.snapshot_json()),
            ]))
        }
        "refreshFromPage" => {
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let mut editor = FakeEditor::new(script.get("editor"), Rc::clone(&log));
            let mut actions = FakeRefreshActions::new(script, Rc::clone(&log));
            let session = session_from(script.get("session"));
            let outcome = refresh_browser_node_from_page(
                &mut editor,
                &text_of(script.get("nodeId")),
                &session,
                &mut actions,
                &text_of(script.get("refreshedAt")),
            );
            Ok(object(vec![
                ("outcome", outcome_json(&outcome)),
                ("log", Value::Array(log.borrow().clone())),
                ("nodes", editor.snapshot_json()),
            ]))
        }
        "nodeFailureEnglish" => Ok(browser_node_failure_english().to_json()),
        "nodeFailureHeading" => {
            let mut copy: BrowserNodeFailureCopy = browser_node_failure_english();
            let overrides = script.get("overrides").and_then(Value::as_object);
            if let Some(overrides) = overrides {
                let known: Vec<&str> = BROWSER_NODE_FAILURE_KEYS
                    .iter()
                    .map(|(_, key)| *key)
                    .collect();
                for (key, value) in overrides {
                    if !known.contains(&key.as_str()) {
                        continue;
                    }
                    let Value::String(text) = value else {
                        continue;
                    };
                    match key.as_str() {
                        "desktopOnly" => copy.desktop_only = text.clone(),
                        "emptyAddress" => copy.empty_address = text.clone(),
                        "schemeRefused" => copy.scheme_refused = text.clone(),
                        "invalidAddress" => copy.invalid_address = text.clone(),
                        "snapshotWindowClosed" => copy.snapshot_window_closed = text.clone(),
                        "snapshotMissingLayer" => copy.snapshot_missing_layer = text.clone(),
                        "snapshotNotSnapshot" => copy.snapshot_not_snapshot = text.clone(),
                        "snapshotNoPicture" => copy.snapshot_no_picture = text.clone(),
                        "snapshotLoadTimeout" => copy.snapshot_load_timeout = text.clone(),
                        "snapshotAddressUncaptured" => {
                            copy.snapshot_address_uncaptured = text.clone();
                        }
                        "snapshotFailed" => copy.snapshot_failed = text.clone(),
                        _ => {}
                    }
                }
            }
            Ok(Value::String(browser_node_failure_heading(
                &text_of(script.get("code")),
                &copy,
            )))
        }
        "nodePicture" => {
            let png = if let Some(Value::String(encoded)) = script.get("pngBase64") {
                bytes_from_base64(Some(&Value::String(encoded.clone())))?
            } else {
                bytes_from_list(script.get("png"))
            };
            let result = browser_node_picture(
                &png,
                &text_of(script.get("url")),
                &text_of(script.get("preset")),
                &text_of(script.get("refreshedAt")),
            );
            Ok(match result {
                Ok(record) => object(vec![
                    ("ok", Value::Bool(true)),
                    ("record", record.to_json()),
                ]),
                Err(error) => object(vec![
                    ("ok", Value::Bool(false)),
                    ("error", str_value(error)),
                ]),
            })
        }
        "nodeAddress" => {
            let result = browser_node_address(&text_of(script.get("input")));
            Ok(match result {
                Ok(url) => object(vec![("ok", Value::Bool(true)), ("url", Value::String(url))]),
                Err(error) => object(vec![
                    ("ok", Value::Bool(false)),
                    ("error", str_value(error)),
                ]),
            })
        }
        "nodeGate" => {
            let session_obj = script.get("session").and_then(Value::as_object);
            let session = BrowserNodeSession {
                desktop: bool_field(session_obj.and_then(|o| o.get("desktop")), false),
                open: bool_field(session_obj.and_then(|o| o.get("open")), false),
                url: None,
                preset: "desktop".to_owned(),
            };
            Ok(browser_node_gate(&session).map_or(Value::Null, str_value))
        }
        "nodePreset" => Ok(Value::String(browser_node_preset(&text_of(
            script.get("preset"),
        )))),
        "nodeActionError" => Ok(str_value(browser_node_action_error(&text_of(
            script.get("message"),
        )))),
        "session" => {
            let state = reset_state(script.get("state"));
            Ok(browser_node_session(&state, true).to_json())
        }
        "saveAddress" => {
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let mut editor = FakeEditor::new(script.get("editor"), Rc::clone(&log));
            let outcome = match save_browser_node_address(
                &mut editor,
                &text_of(script.get("nodeId")),
                &text_of(script.get("draft")),
            ) {
                Ok(()) => object(vec![("ok", Value::Bool(true))]),
                Err(error) => object(vec![
                    ("ok", Value::Bool(false)),
                    ("error", str_value(error)),
                ]),
            };
            Ok(object(vec![
                ("outcome", outcome),
                ("log", Value::Array(log.borrow().clone())),
                ("nodes", editor.snapshot_json()),
            ]))
        }
        "savePreset" => {
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let mut state = reset_state(script.get("state"));
            let mut editor = FakeEditor::new(script.get("editor"), Rc::clone(&log));
            let resize_spec = script.get("resize").and_then(Value::as_object);
            let resize_log = Rc::clone(&log);
            let resize_ok = !matches!(
                resize_spec.and_then(|o| o.get("ok")),
                Some(Value::Bool(false))
            );
            let resize_error = text_or(resize_spec.and_then(|o| o.get("error")), "resize failed");
            let mut resize = |width: f64, height: f64| -> Result<(), String> {
                resize_log.borrow_mut().push(object(vec![
                    ("op", str_value("resize")),
                    ("width", number_json(width)),
                    ("height", number_json(height)),
                ]));
                if resize_ok {
                    Ok(())
                } else {
                    Err(resize_error.clone())
                }
            };
            let outcome = match save_browser_node_preset(
                &mut editor,
                &mut state,
                true,
                &text_of(script.get("nodeId")),
                &text_of(script.get("preset")),
                &mut resize,
            ) {
                Ok(()) => object(vec![("ok", Value::Bool(true))]),
                Err(error) => object(vec![
                    ("ok", Value::Bool(false)),
                    ("error", str_value(error)),
                ]),
            };
            Ok(object(vec![
                ("outcome", outcome),
                ("log", Value::Array(log.borrow().clone())),
                ("nodes", editor.snapshot_json()),
                ("state", state_json(&state)),
            ]))
        }
        "openNodePage" => {
            let webview = FakeWebview::new(script);
            let mut state = reset_state(script.get("state"));
            let outcome = match open_browser_node_page(
                &webview,
                &mut state,
                true,
                &text_of(script.get("url")),
            ) {
                Ok(()) => object(vec![("ok", Value::Bool(true))]),
                Err(error) => object(vec![
                    ("ok", Value::Bool(false)),
                    ("error", str_value(error)),
                ]),
            };
            Ok(object(vec![
                ("outcome", outcome),
                ("log", Value::Array(webview.log.borrow().clone())),
                ("state", state_json(&state)),
            ]))
        }
        "createNodeCommand" => {
            let webview = FakeWebview::new(script);
            let state = reset_state(script.get("state"));
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let mut editor = FakeEditor::new(script.get("editor"), Rc::clone(&log));
            let fixed = match script.get("nowMs") {
                Some(Value::Number(number)) => number.as_f64().filter(|n| n.is_finite()),
                _ => None,
            }
            .unwrap_or(0.0);
            let outcome = create_browser_node(
                &mut editor,
                &webview,
                &state,
                true,
                &try_iso_from_ms(fixed)?,
            );
            let mut combined = webview.log.borrow().clone();
            combined.extend(log.borrow().clone());
            Ok(object(vec![
                ("outcome", outcome_json(&outcome)),
                ("log", Value::Array(combined)),
                ("nodes", editor.snapshot_json()),
                ("state", state_json(&state)),
            ]))
        }
        "refreshNodeCommand" => {
            let webview = FakeWebview::new(script);
            let mut state = reset_state(script.get("state"));
            let log: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));
            let mut editor = FakeEditor::new(script.get("editor"), Rc::clone(&log));
            let fixed = match script.get("nowMs") {
                Some(Value::Number(number)) => number.as_f64().filter(|n| n.is_finite()),
                _ => None,
            }
            .unwrap_or(0.0);
            let outcome = refresh_browser_node(
                &mut editor,
                &text_of(script.get("nodeId")),
                &webview,
                &mut state,
                true,
                &try_iso_from_ms(fixed)?,
            );
            let mut combined = webview.log.borrow().clone();
            combined.extend(log.borrow().clone());
            Ok(object(vec![
                ("outcome", outcome_json(&outcome)),
                ("log", Value::Array(combined)),
                ("nodes", editor.snapshot_json()),
                ("state", state_json(&state)),
            ]))
        }
        "waitForBrowserPage" => Ok(run_wait_for_browser_page(script)),
        "refreshedTime" => Ok(Value::String(browser_node_refreshed_time(&text_of(
            script.get("iso"),
        )))),
        "bridgeHooks" => {
            let slot: NavigationSlot = Rc::new(RefCell::new(NavigationHookSlot::default()));
            let mut installed: Vec<u64> = Vec::new();
            let mut disposers: Vec<Box<dyn Fn()>> = Vec::new();
            let mut results: Vec<Value> = Vec::new();
            for raw in list_of(script.get("steps")) {
                let step = raw.as_object();
                let kind = text_of(step.and_then(|o| o.get("op")));
                match kind.as_str() {
                    "install" => {
                        let id = num(step.and_then(|o| o.get("id")));
                        disposers.push(install_navigation_hooks(&slot, id));
                        if let Some(token) = current_navigation_hook(&slot) {
                            installed.push(token);
                        }
                        results.push(Value::Null);
                    }
                    "dispose" => {
                        let index = num(step.and_then(|o| o.get("index")));
                        if index.is_finite() && index.fract() == 0.0 && index >= 0.0 {
                            #[expect(
                                clippy::cast_possible_truncation,
                                clippy::cast_sign_loss,
                                reason = "index checked finite, whole and non-negative"
                            )]
                            let index = index as usize;
                            if let Some(disposer) = disposers.get(index) {
                                disposer();
                            }
                        }
                        results.push(Value::Null);
                    }
                    "current" => {
                        let current = current_navigation_hook(&slot);
                        match current
                            .and_then(|token| installed.iter().position(|entry| *entry == token))
                        {
                            Some(index) => results.push(number_json(index as f64)),
                            None => results.push(Value::Null),
                        }
                    }
                    _ => results.push(object(vec![(
                        "error",
                        Value::String(format!("unknown op {kind}")),
                    )])),
                }
            }
            Ok(Value::Array(results))
        }
        "bridgeWindow" => {
            let api = Rc::new(RefCell::new(PairdrawWindowApi::default()));
            let slot: NavigationSlot = Rc::new(RefCell::new(NavigationHookSlot::default()));
            let flags = BridgeFlags {
                browser: true,
                dev: true,
                test: true,
                navigation_benchmark: false,
            };
            let mut disposers: Vec<Box<dyn Fn()>> = Vec::new();
            let mut results: Vec<Value> = Vec::new();
            let mut window_created = false;
            for raw in list_of(script.get("steps")) {
                let step = raw.as_object();
                let kind = text_of(step.and_then(|o| o.get("op")));
                match kind.as_str() {
                    "setOpenFile" => {
                        let id = js_number(step.and_then(|o| o.get("id")));
                        set_pairdraw_open_file_handler(&mut api.borrow_mut(), id);
                        window_created = true;
                        results.push(object(vec![("openFile", number_or_null(id))]));
                    }
                    "setChat" => {
                        let id = js_number(step.and_then(|o| o.get("id")));
                        expose_chat_transport_override(&mut api.borrow_mut(), id);
                        window_created = true;
                        results.push(object(vec![("chat", number_or_null(id))]));
                    }
                    "getStore" => {
                        if !window_created {
                            results.push(capture_value(Ok(Value::Null)));
                        } else {
                            let store = window_get_store(&api.borrow());
                            results.push(capture_value(store.map(number_json)));
                        }
                    }
                    "setStore" => {
                        let id = js_number(step.and_then(|o| o.get("id")));
                        let dispose = set_pairdraw_store(&mut api.borrow_mut(), &slot, flags, id);
                        disposers.push(dispose);
                        window_created = true;
                        results.push(object(vec![("disposer", str_value("function"))]));
                    }
                    "disposeStore" => {
                        let index = num(step.and_then(|o| o.get("index")));
                        if index.is_finite() && index.fract() == 0.0 && index >= 0.0 {
                            #[expect(
                                clippy::cast_possible_truncation,
                                clippy::cast_sign_loss,
                                reason = "index checked finite, whole and non-negative"
                            )]
                            let index = index as usize;
                            if let Some(disposer) = disposers.get(index) {
                                disposer();
                            }
                        }
                        results.push(Value::Null);
                    }
                    "setCollab" => {
                        let collab = js_number(step.and_then(|o| o.get("collabId")));
                        let join = js_number(step.and_then(|o| o.get("joinId")));
                        expose_collaboration_actions(&mut api.borrow_mut(), flags, collab, join);
                        window_created = true;
                        match api.borrow().test.collab {
                            Some((collab, join)) => results.push(object(vec![
                                ("has", Value::Bool(true)),
                                ("connect", number_or_null(join)),
                                ("disconnect", number_or_null(collab)),
                                ("updateCursor", number_or_null(collab)),
                                ("updateSelection", number_or_null(collab)),
                                ("setLocalName", number_or_null(collab)),
                                ("peerCount", Value::from(0)),
                                ("peerSelections", Value::Array(Vec::new())),
                                ("status", str_value("idle")),
                            ])),
                            None => results.push(object(vec![("has", Value::Bool(false))])),
                        }
                    }
                    "setAutomation" => {
                        let id = js_number(step.and_then(|o| o.get("id")));
                        expose_automation_requests(&mut api.borrow_mut(), flags, id);
                        window_created = true;
                        results.push(object(vec![(
                            "has",
                            Value::Bool(api.borrow().test.automation.is_some()),
                        )]));
                    }
                    "setShader" => {
                        let id = js_number(step.and_then(|o| o.get("id")));
                        let dispose = expose_shader_playback(&api, flags, id);
                        disposers.push(dispose);
                        window_created = true;
                        results.push(object(vec![(
                            "has",
                            Value::Bool(api.borrow().test.shader_playback.is_some()),
                        )]));
                    }
                    "hasShader" => {
                        results.push(object(vec![(
                            "has",
                            Value::Bool(api.borrow().test.shader_playback.is_some()),
                        )]));
                    }
                    _ => results.push(object(vec![(
                        "error",
                        Value::String(format!("unknown op {kind}")),
                    )])),
                }
            }
            Ok(Value::Array(results))
        }
        _ => Ok(object(vec![("error", str_value("unknown op"))])),
    }
}

pub async fn run_app_browser_script(script: String) -> Result<String, String> {
    let Some(parsed) = parse_json(&script) else {
        return Ok(SCRIPT_ERROR.to_owned());
    };
    if !parsed.is_object() {
        return Ok(SCRIPT_ERROR.to_owned());
    }
    match run_script(&parsed).await {
        Ok(result) => Ok(stringify_json(&result)),
        Err(error) => Ok(stringify_json(&object(vec![(
            "error",
            Value::String(error),
        )]))),
    }
}
