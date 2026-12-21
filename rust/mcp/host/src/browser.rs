//! The built-in browser MCP tool's app seam (`src/app/browser/tools.ts`, `handlers.ts`).
//!
//! The consolidated `browser` tool validates its action and forwards the app-side commands
//! (`browser_load_page`, `browser_screenshot`, ...), exactly like the TS MCP shim forwards them
//! over `/rpc`. [`BrowserApp`] is the app side: the desktop app implements it over
//! `app_browser` (`Webview`, `BrowserCanvas`, `BrowserEditor`, `node::command`), while the MCP
//! transcript harness replays the recording's fake RPC answers. [`run_window_command`] is the
//! shared implementation of the six window commands over `app_browser::window`.

use app_browser::shot::BrowserCanvas;
use app_browser::state::BrowserSessionState;
use app_browser::tools::{BrowserToolActions, browser_tool_call, run_browser_tool};
use app_browser::webview::Webview;
use app_browser::window::{
    capture_browser_element, navigate_browser_window, read_browser_element, read_browser_outline,
    screenshot_browser,
};
use serde_json::{Map, Value};

/// One app-side browser command reply (`/rpc` `{result, target}`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrowserReply {
    pub result: Value,
    pub target: Option<Value>,
}

/// The app side of the built-in browser commands.
///
/// Implementations must be a `Send` command proxy to the app (a channel/queue serviced by the
/// GUI thread), never an object holding the wry webview: `app_browser::Webview` is not `Send`
/// and the wry child webview (ADR-018) lives on the GUI thread, while the host runs tool calls
/// on the document actor thread. The proxy owns the `Webview`, `BrowserCanvas` and
/// `BrowserEditor` on the GUI/document side: the six window commands delegate to
/// [`run_window_command`] with a `BrowserCanvas` over the editor's image paste/web paste, and
/// `browser_snapshot` calls `app_browser::node::command::{create_browser_node,
/// refresh_browser_node}` with a `BrowserEditor` over the document, targeting the document's
/// page id/name.
pub trait BrowserApp: Send {
    /// Runs one `browser_*` command with the RPC arguments the TS shim sends.
    fn call(&mut self, command: &str, args: Value) -> Result<BrowserReply, String>;
}

struct WindowActions<'a> {
    webview: &'a dyn Webview,
    state: &'a mut BrowserSessionState,
}

impl BrowserToolActions for WindowActions<'_> {
    fn navigate(&mut self, url: Option<&str>) -> Result<(), String> {
        navigate_browser_window(self.webview, self.state, url.unwrap_or_default())
    }

    fn screenshot(&mut self, kind: Option<&str>) -> Result<Vec<u8>, String> {
        screenshot_browser(self.webview, kind.unwrap_or_default())
    }

    fn capture_element(&mut self) -> Result<String, String> {
        capture_browser_element(self.webview)
    }

    fn read_element(&mut self, selector: Option<&str>) -> Result<String, String> {
        read_browser_element(self.webview, selector.unwrap_or_default())
    }

    fn read_outline(&mut self) -> Result<String, String> {
        read_browser_outline(self.webview)
    }
}

/// Runs one of the six window commands (`browser_load_page`, `browser_screenshot`,
/// `browser_element`, `browser_read_element`, `browser_read_outline`,
/// `browser_screenshot_to_canvas`) over `app_browser`: the TS app path `browserToolCall` +
/// `runBrowserTool` (`src/app/browser/tools.ts`). `browser_snapshot` is the snapshot node
/// command, not a window command.
pub fn run_window_command(
    command: &str,
    args: &Value,
    desktop: bool,
    state: &mut BrowserSessionState,
    webview: &dyn Webview,
    canvas: &mut dyn BrowserCanvas,
) -> Result<Value, String> {
    let call = browser_tool_call(command, args, desktop, state.open)?;
    let mut actions = WindowActions { webview, state };
    run_browser_tool(canvas, &call, &mut actions)
}

/// `withTarget(body, res)` (`rust/parity/mcp/shim.ts`): the result body plus the RPC target
/// when the response carried one.
pub fn with_target(body: Map<String, Value>, target: Option<Value>) -> Map<String, Value> {
    let mut out = body;
    if let Some(target) = target
        && !matches!(target, Value::Null)
    {
        out.insert("target".into(), target);
    }
    out
}

/// `snapshotLayer(result)` (`shim.ts`): the snapshot layer id from the app command's result.
pub fn snapshot_layer(result: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(id) = result.get("id").and_then(Value::as_str)
        && !id.is_empty()
    {
        out.insert("id".into(), Value::String(id.to_owned()));
    }
    out
}
