//! Test-only replay of the 2026-12-11 fake-RPC browser seam the recorded `browser` transcripts
//! ran against (`rust/parity/mcp/record.ts:250-310`, `useRPC: true`). Shared by
//! `rust/mcp/host/tests/transcripts.rs` and `rust/mcp/stdio/tests/e2e_transcripts.rs`.

use pairdraw_mcp_host::{BrowserApp, BrowserReply};
use serde_json::{Value, json};

/// The 1x1 PNG the TS recorder's fake RPC answers `browser_screenshot` with
/// (`rust/parity/mcp/record.ts:292-298`, `TINY_PNG_BASE64`).
const TINY_PNG_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

/// What the TS recorder's fake RPC server answered each `browser_*` command
/// (`rust/parity/mcp/record.ts:250-310`): canned results where it had them and the `Oracle
/// Design` target on every response.
fn recording_browser_reply(command: &str) -> BrowserReply {
    let result = match command {
        "browser_load_page" => json!({
            "loaded": true,
            "url": "https://example.com",
            "title": "Example"
        }),
        "browser_screenshot" => json!({
            "base64": TINY_PNG_BASE64,
            "mimeType": "image/png"
        }),
        "browser_element" => json!({}),
        "browser_read_element" => json!({
            "tag": "button",
            "text": "Buy now",
            "styles": { "color": "#111111" }
        }),
        "browser_read_outline" => json!({
            "url": "https://example.com",
            "headings": ["Example Domain"]
        }),
        "browser_screenshot_to_canvas" => json!({}),
        "browser_snapshot" => json!({ "id": "snap:1" }),
        _ => json!({}),
    };
    BrowserReply {
        result,
        target: Some(json!({
            "documentId": "doc-1",
            "documentName": "Oracle Design",
            "pageId": "0:1",
            "pageName": "Page 1"
        })),
    }
}

/// Replays the fake RPC browser seam for the recorded `browser` transcripts: every command the
/// host forwards must equal the recording's `finalDump.rpcRequests` entry (command + arguments)
/// in order, and the reply is the recorder's scripted response.
pub struct RecordingBrowser {
    requests: Vec<Value>,
    next: usize,
}

impl RecordingBrowser {
    pub fn new(requests: Vec<Value>) -> Self {
        Self { requests, next: 0 }
    }
}

impl BrowserApp for RecordingBrowser {
    fn call(&mut self, command: &str, args: Value) -> Result<BrowserReply, String> {
        let sent = json!({ "command": command, "args": args });
        let recorded = self.requests.get(self.next);
        if recorded != Some(&sent) {
            return Err(format!(
                "browser RPC request mismatch: sent {sent}, recorded {recorded:?}"
            ));
        }
        self.next += 1;
        Ok(recording_browser_reply(command))
    }
}
