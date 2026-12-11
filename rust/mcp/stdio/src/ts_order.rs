//! Rewrites outgoing JSON-RPC lines into the byte order the TypeScript SDK writes.
//!
//! The recorded transport cases compare response lines byte for byte. rmcp serializes an
//! `InitializeResult` capability map in request struct order (`prompts`, `resources`, `tools`) and
//! wraps each response as `{jsonrpc, id, result}`, while `@modelcontextprotocol/server` writes
//! `{"result": …, "jsonrpc": "2.0", "id": …}` with `tools`, `resources`, `prompts`. The values are
//! identical; this writer only fixes the key order so the bytes match the TS transcript.

use std::collections::VecDeque;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use serde_json::{Map, Value};
use tokio::io::AsyncWrite;

fn reorder_capabilities(map: &mut Map<String, Value>) {
    let ordered_keys = ["tools", "resources", "prompts"];
    let mut ordered = Map::new();
    for key in ordered_keys {
        if let Some(value) = map.remove(key) {
            ordered.insert(key.to_owned(), value);
        }
    }
    for (key, value) in std::mem::take(map) {
        ordered.insert(key, value);
    }
    *map = ordered;
}

/// Rebuild a response line as `{result|error, jsonrpc, id, …}` with TS capability order.
fn reorder_line(line: &str) -> Option<String> {
    let mut value: Value = serde_json::from_str(line).ok()?;
    let object = value.as_object_mut()?;
    let payload_key = if object.contains_key("result") {
        "result"
    } else if object.contains_key("error") {
        "error"
    } else {
        return None;
    };
    if payload_key == "result"
        && let Some(Value::Object(result)) = object.get_mut("result")
        && let Some(Value::Object(capabilities)) = result.get_mut("capabilities")
    {
        reorder_capabilities(capabilities);
    }
    let jsonrpc = object.remove("jsonrpc");
    let id = object.remove("id");
    let payload = object.remove(payload_key);
    let mut ordered = Map::new();
    // The TS SDK writes a success as `{result, jsonrpc, id}` and a JSON-RPC error as
    // `{jsonrpc, id, error}`; both keep the rest after that prefix.
    if payload_key == "result" {
        if let Some(payload) = payload {
            ordered.insert(payload_key.to_owned(), payload);
        }
        if let Some(jsonrpc) = jsonrpc {
            ordered.insert("jsonrpc".to_owned(), jsonrpc);
        }
        if let Some(id) = id {
            ordered.insert("id".to_owned(), id);
        }
    } else {
        if let Some(jsonrpc) = jsonrpc {
            ordered.insert("jsonrpc".to_owned(), jsonrpc);
        }
        if let Some(id) = id {
            ordered.insert("id".to_owned(), id);
        }
        if let Some(payload) = payload {
            ordered.insert(payload_key.to_owned(), payload);
        }
    }
    for (key, value) in std::mem::take(object) {
        ordered.insert(key, value);
    }
    serde_json::to_string(&Value::Object(ordered)).ok()
}

/// `AsyncWrite` wrapper that rewrites complete lines before they reach the inner writer.
pub struct TsOrderWriter<W> {
    inner: W,
    pending: Vec<u8>,
    ready: VecDeque<u8>,
    accepted: bool,
}

impl<W> TsOrderWriter<W> {
    pub fn new(inner: W) -> Self {
        Self {
            inner,
            pending: Vec::new(),
            ready: VecDeque::new(),
            accepted: false,
        }
    }

    fn take_complete_lines(&mut self) {
        while let Some(end) = self.pending.iter().position(|b| *b == b'\n') {
            let line = self.pending.drain(..=end).collect::<Vec<u8>>();
            let text = std::str::from_utf8(&line[..line.len() - 1]).ok();
            let rewritten = text.and_then(reorder_line);
            match rewritten {
                Some(rewritten) => self.ready.extend(rewritten.as_bytes()),
                None => self.ready.extend(line),
            }
            self.ready.push_back(b'\n');
        }
    }
}

fn write_ready<W: AsyncWrite + Unpin>(
    inner: &mut W,
    ready: &mut VecDeque<u8>,
    cx: &mut Context<'_>,
) -> Poll<io::Result<()>> {
    while !ready.is_empty() {
        let (front, _) = ready.as_slices();
        let polled = Pin::new(&mut *inner).poll_write(cx, front);
        match polled {
            Poll::Pending => return Poll::Pending,
            Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
            Poll::Ready(Ok(0)) => {
                return Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "failed to write reordered line",
                )));
            }
            Poll::Ready(Ok(written)) => {
                ready.drain(..written);
            }
        }
    }
    Poll::Ready(Ok(()))
}

impl<W: AsyncWrite + Unpin> AsyncWrite for TsOrderWriter<W> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if !this.accepted {
            this.pending.extend_from_slice(buf);
            this.accepted = true;
            this.take_complete_lines();
        }
        match write_ready(&mut this.inner, &mut this.ready, cx) {
            Poll::Ready(Ok(())) => {
                this.accepted = false;
                Poll::Ready(Ok(buf.len()))
            }
            other => {
                if let Poll::Ready(Err(err)) = other {
                    return Poll::Ready(Err(err));
                }
                Poll::Pending
            }
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if !this.pending.is_empty() {
            let pending = std::mem::take(&mut this.pending);
            this.ready.extend(pending);
        }
        match write_ready(&mut this.inner, &mut this.ready, cx) {
            Poll::Ready(Ok(())) => Pin::new(&mut this.inner).poll_flush(cx),
            other => other,
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if !this.pending.is_empty() {
            let pending = std::mem::take(&mut this.pending);
            this.ready.extend(pending);
        }
        match write_ready(&mut this.inner, &mut this.ready, cx) {
            Poll::Ready(Ok(())) => Pin::new(&mut this.inner).poll_shutdown(cx),
            Poll::Ready(Err(err)) => Poll::Ready(Err(err)),
            Poll::Pending => Poll::Pending,
        }
    }
}
