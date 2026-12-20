//! Commands for the open browser window (`src/app/browser/tools.ts`).
//!
//! They are app commands, like listing documents: the MCP package only forwards them. None of
//! them is a raw CDP session, and none of them opens a window. The toolbar does that. A closed
//! window is an error here, before any call. A reading is text, not a layer.

use base64::Engine as _;
use serde_json::{Map, Value};

use crate::act::BrowserActInput;
use crate::import::import_browser_capture;
use crate::js::utf16_len;
use crate::read::{
    BROWSER_ELEMENT_MISSING, BROWSER_SELECTOR_LIMIT, BROWSER_SELECTOR_TOO_LONG,
    accept_element_reading, accept_page_outline,
};
use crate::shot::{BrowserCanvas, place_browser_screenshot};
use crate::url::{BrowserUrlPolicy, BrowserUrlRejection, browser_url_policy};

pub const BROWSER_TOOL_COMMANDS: [&str; 6] = [
    "browser_load_page",
    "browser_screenshot",
    "browser_element",
    "browser_screenshot_to_canvas",
    "browser_read_element",
    "browser_read_outline",
];

pub const BROWSER_DESKTOP_ONLY: &str = "The browser window is desktop only.";
pub const BROWSER_WINDOW_CLOSED: &str = "The browser window is not open.";
pub const BROWSER_SHOT_KIND: &str = "The screenshot must be the view, the page, or an element.";

const URL_EMPTY: &str = "Type an address to open.";
const URL_SCHEME: &str = "The browser opens http and https addresses only.";
const URL_INVALID: &str = "That address is not a page the browser can open.";

/// What one tool call may do. `command` is the tool command as given (the TS command union),
/// with whichever argument its command reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserToolCall {
    pub command: String,
    pub url: Option<String>,
    pub selector: Option<String>,
    pub kind: Option<String>,
}

impl BrowserToolCall {
    /// The call as the JSON object `browserToolCall` returns (`{command, url|selector|kind}`).
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("command".into(), Value::String(self.command.clone()));
        if let Some(url) = &self.url {
            map.insert("url".into(), Value::String(url.clone()));
        }
        if let Some(selector) = &self.selector {
            map.insert("selector".into(), Value::String(selector.clone()));
        }
        if let Some(kind) = &self.kind {
            map.insert("kind".into(), Value::String(kind.clone()));
        }
        Value::Object(map)
    }
}

pub fn is_browser_tool_command(command: &str) -> bool {
    BROWSER_TOOL_COMMANDS.contains(&command)
}

fn shot_kind(value: Option<&Value>) -> Option<String> {
    let Value::String(text) = value? else {
        return None;
    };
    match text.as_str() {
        "visible" | "full" | "element" => Some(text.clone()),
        _ => None,
    }
}

/// What one tool call may do. `desktop` is this build; `open` is the window session. Both have
/// to hold, or the call stops. Loading a page normalizes the address and does not create the
/// window.
pub fn browser_tool_call(
    command: &str,
    args: &Value,
    desktop: bool,
    open: bool,
) -> Result<BrowserToolCall, String> {
    if !desktop {
        return Err(BROWSER_DESKTOP_ONLY.to_owned());
    }
    if !open {
        return Err(BROWSER_WINDOW_CLOSED.to_owned());
    }
    let empty = Map::new();
    let record = args.as_object().unwrap_or(&empty);
    if command == "browser_load_page" {
        let input = match record.get("url") {
            Some(Value::String(text)) => text.as_str(),
            _ => "",
        };
        return match browser_url_policy(input) {
            BrowserUrlPolicy::Ok { url } => Ok(BrowserToolCall {
                command: command.to_owned(),
                url: Some(url),
                selector: None,
                kind: None,
            }),
            BrowserUrlPolicy::Err { reason, .. } => Err(match reason {
                BrowserUrlRejection::Empty => URL_EMPTY.to_owned(),
                BrowserUrlRejection::Scheme => URL_SCHEME.to_owned(),
                BrowserUrlRejection::Invalid => URL_INVALID.to_owned(),
            }),
        };
    }
    if command == "browser_element" || command == "browser_read_outline" {
        return Ok(BrowserToolCall {
            command: command.to_owned(),
            url: None,
            selector: None,
            kind: None,
        });
    }
    if command == "browser_read_element" {
        let selector = match record.get("selector") {
            Some(Value::String(text)) => text.clone(),
            _ => String::new(),
        };
        if selector.is_empty() {
            return Err(BROWSER_ELEMENT_MISSING.to_owned());
        }
        if utf16_len(&selector) > BROWSER_SELECTOR_LIMIT {
            return Err(BROWSER_SELECTOR_TOO_LONG.to_owned());
        }
        return Ok(BrowserToolCall {
            command: command.to_owned(),
            url: None,
            selector: Some(selector),
            kind: None,
        });
    }
    let Some(kind) = shot_kind(record.get("kind")) else {
        return Err(BROWSER_SHOT_KIND.to_owned());
    };
    Ok(BrowserToolCall {
        command: command.to_owned(),
        url: None,
        selector: None,
        kind: Some(kind),
    })
}

/// The window moves the caller needs. Tests pass fakes; the app passes the webview commands.
pub trait BrowserToolActions {
    fn navigate(&mut self, url: Option<&str>) -> Result<(), String>;
    fn screenshot(&mut self, kind: Option<&str>) -> Result<Vec<u8>, String>;
    fn capture_element(&mut self) -> Result<String, String>;
    fn read_element(&mut self, selector: Option<&str>) -> Result<String, String>;
    fn read_outline(&mut self) -> Result<String, String>;
}

fn shot_name(kind: Option<&str>) -> &'static str {
    match kind {
        Some("visible") => "View",
        Some("full") => "Page",
        Some("element") => "Element",
        _ => "undefined",
    }
}

/// Runs a call the policy already accepted. A cancel or a bad capture rejects with that sentence.
pub fn run_browser_tool(
    canvas: &mut dyn BrowserCanvas,
    call: &BrowserToolCall,
    actions: &mut dyn BrowserToolActions,
) -> Result<Value, String> {
    if call.command == "browser_load_page" {
        actions.navigate(call.url.as_deref())?;
        let mut map = Map::new();
        map.insert("loaded".into(), Value::Bool(true));
        if let Some(url) = &call.url {
            map.insert("url".into(), Value::String(url.clone()));
        }
        return Ok(Value::Object(map));
    }
    if call.command == "browser_screenshot" {
        let png = actions.screenshot(call.kind.as_deref())?;
        if png.len() < 8 {
            return Err("The page returned no picture".to_owned());
        }
        let mut map = Map::new();
        map.insert(
            "base64".into(),
            Value::String(base64::engine::general_purpose::STANDARD.encode(&png)),
        );
        map.insert("mimeType".into(), Value::String("image/png".to_owned()));
        return Ok(Value::Object(map));
    }
    if call.command == "browser_read_element" {
        let raw = actions.read_element(call.selector.as_deref())?;
        return accept_element_reading(&raw);
    }
    if call.command == "browser_read_outline" {
        let raw = actions.read_outline()?;
        return accept_page_outline(&raw);
    }
    if call.command == "browser_element" {
        let html = actions.capture_element()?;
        if !import_browser_capture(canvas, &html)? {
            return Err("The page returned no capture".to_owned());
        }
        let mut map = Map::new();
        map.insert("imported".into(), Value::Bool(true));
        return Ok(Value::Object(map));
    }
    let png = actions.screenshot(call.kind.as_deref())?;
    place_browser_screenshot(canvas, &png, shot_name(call.kind.as_deref()))?;
    let mut map = Map::new();
    map.insert("placed".into(), Value::Bool(true));
    Ok(Value::Object(map))
}

/// Reads a scripted `BrowserActInput` from JSON (`act.result` / `act.input` ops).
pub fn act_input_from_json(value: &Value) -> BrowserActInput {
    let number = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let text = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    BrowserActInput {
        kind: text("kind"),
        selector: text("selector"),
        text: text("text"),
        key: text("key"),
        dx: number("dx"),
        dy: number("dy"),
    }
}

/// The JSON a `BrowserActInput` spreads into `browser_act` args.
pub fn act_input_to_json(input: &BrowserActInput) -> Value {
    let mut map = Map::new();
    map.insert("kind".into(), Value::String(input.kind.clone()));
    map.insert("selector".into(), Value::String(input.selector.clone()));
    map.insert("text".into(), Value::String(input.text.clone()));
    map.insert("key".into(), Value::String(input.key.clone()));
    map.insert("dx".into(), crate::js::number_json(input.dx));
    map.insert("dy".into(), crate::js::number_json(input.dy));
    Value::Object(map)
}
