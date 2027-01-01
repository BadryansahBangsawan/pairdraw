//! Local HTTP page server started and stopped by `pairdraw-flows-rs` for `browser: true` flows
//! (F22), paired with an HTTP-backed `app_browser::webview::Webview`.

use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use app_browser::webview::{ScriptRequest, Webview, WebviewChannel};
use base64::Engine as _;
use serde_json::{Value, json};

const LOCAL_BROWSER_HTML: &str = r#"<!doctype html>
<html>
<head>
  <meta charset="utf-8" />
  <title>Local Browser Test</title>
  <style>
    html, body { margin: 0; padding: 0; background: #1e88e5; color: #fff; font-family: sans-serif; }
    h1 { margin: 24px; font-size: 28px; }
    button { margin: 0 24px; padding: 8px 16px; }
  </style>
</head>
<body>
  <h1 id="heading">Local Browser Test</h1>
  <button id="go">Action</button>
</body>
</html>"#;

const SHOT_PNG: &[u8] = include_bytes!("../../browser-shot.png");

/// Running local HTTP server serving `/` (HTML page) and `/shot.png` (matching PNG).
pub struct LocalPageServer {
    pub url: String,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl LocalPageServer {
    pub fn start() -> Result<Self, String> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|e| format!("bind page server: {e}"))?;
        let addr = listener
            .local_addr()
            .map_err(|e| format!("page server addr: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("page server nonblocking: {e}"))?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            while !stop_flag.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        // Windows and macOS hand the listener's non-blocking mode on: a read before the request arrives
                        // would find nothing.
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                        let mut buf = [0u8; 1024];
                        let n = stream.read(&mut buf).unwrap_or(0);
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let first = req.lines().next().unwrap_or("");
                        if first.contains(" /shot.png ") {
                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                SHOT_PNG.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(SHOT_PNG);
                        } else {
                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                LOCAL_BROWSER_HTML.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(LOCAL_BROWSER_HTML.as_bytes());
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            url: format!("http://127.0.0.1:{}/", addr.port()),
            stop,
            handle: Some(handle),
        })
    }
}

impl Drop for LocalPageServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// HTTP-backed `Webview` for headless flow F22 (fetches real HTML and PNG from `LocalPageServer`).
pub struct FlowLocalWebview {
    inner: RefCell<FlowWebviewState>,
}

#[derive(Default)]
struct FlowWebviewState {
    url: Option<String>,
    title: String,
    page_listeners: Vec<Box<dyn FnMut(Value)>>,
    closed_listeners: Vec<Box<dyn FnMut(Value)>>,
}

impl FlowLocalWebview {
    pub fn new() -> Self {
        Self {
            inner: RefCell::new(FlowWebviewState::default()),
        }
    }

    fn http_get(raw_url: &str) -> Result<Vec<u8>, String> {
        let parsed = pairdraw_desktop::browser::browser_url(raw_url)?;
        let host = parsed.host_str().unwrap_or("127.0.0.1");
        let port = parsed.port_or_known_default().unwrap_or(80);
        let path = parsed.path();
        let mut stream = TcpStream::connect((host, port)).map_err(|e| e.to_string())?;
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
        let req =
            format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
        stream
            .write_all(req.as_bytes())
            .map_err(|e| e.to_string())?;
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).map_err(|e| e.to_string())?;
        let split = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| "invalid HTTP response".to_owned())?;
        Ok(raw[split + 4..].to_vec())
    }

    fn emit_page(&self, url: String, title: String) {
        let payload = json!({ "url": url, "title": title });
        let mut listeners = std::mem::take(&mut self.inner.borrow_mut().page_listeners);
        for cb in &mut listeners {
            cb(payload.clone());
        }
        self.inner.borrow_mut().page_listeners = listeners;
    }
}

impl Default for FlowLocalWebview {
    fn default() -> Self {
        Self::new()
    }
}

impl Webview for FlowLocalWebview {
    fn open(&self, url: &str) -> Result<(), String> {
        let body = Self::http_get(url)?;
        let text = String::from_utf8_lossy(&body);
        let title = text
            .split_once("<title>")
            .and_then(|(_, rest)| rest.split_once("</title>"))
            .map(|(t, _)| t.to_owned())
            .unwrap_or_default();
        {
            let mut st = self.inner.borrow_mut();
            st.url = Some(url.to_owned());
            st.title = title.clone();
        }
        self.emit_page(url.to_owned(), title);
        Ok(())
    }

    fn navigate(&self, url: &str) -> Result<(), String> {
        self.open(url)
    }

    fn back(&self) -> Result<(), String> {
        Ok(())
    }

    fn forward(&self) -> Result<(), String> {
        Ok(())
    }

    fn reload(&self) -> Result<(), String> {
        let current = self.inner.borrow().url.clone();
        match current {
            Some(url) => self.open(&url),
            None => Err("The browser window is not open".to_owned()),
        }
    }

    fn set_zoom(&self, _percent: f64) -> Result<(), String> {
        Ok(())
    }

    fn set_device(&self, _width: f64, _height: f64) -> Result<(), String> {
        Ok(())
    }

    fn close(&self) -> Result<(), String> {
        self.inner.borrow_mut().url = None;
        let mut listeners = std::mem::take(&mut self.inner.borrow_mut().closed_listeners);
        for cb in &mut listeners {
            cb(Value::Null);
        }
        self.inner.borrow_mut().closed_listeners = listeners;
        Ok(())
    }

    fn evaluate(&self, request: &ScriptRequest) -> Result<Value, String> {
        let st = self.inner.borrow();
        let url = st.url.clone().unwrap_or_default();
        let title = st.title.clone();
        match request {
            ScriptRequest::ReadOutline => Ok(Value::String(
                json!({
                    "headings": [{ "level": 1, "text": title, "selector": "#heading" }],
                    "links": [],
                    "buttons": [{ "text": "Action", "selector": "#go" }],
                    "inputs": []
                })
                .to_string(),
            )),
            ScriptRequest::ReadElement { selector } => Ok(Value::String(
                json!({
                    "tag": "h1",
                    "role": "heading",
                    "text": title,
                    "box": { "x": 24, "y": 24, "width": 240, "height": 34 },
                    "selector": selector
                })
                .to_string(),
            )),
            ScriptRequest::PageText => Ok(Value::String(
                json!({ "url": url, "title": title, "text": title }).to_string(),
            )),
            _ => Err("unsupported in FlowLocalWebview".to_owned()),
        }
    }

    fn screenshot(&self, _kind: &str) -> Result<Value, String> {
        let base = self
            .inner
            .borrow()
            .url
            .clone()
            .ok_or_else(|| "The browser window is not open".to_owned())?;
        let origin = base
            .split_once('/')
            .and_then(|(scheme, rest)| {
                let host = rest.strip_prefix('/')?.split('/').next()?;
                Some(format!("{scheme}//{host}/shot.png"))
            })
            .ok_or_else(|| "invalid browser url".to_owned())?;
        let bytes = Self::http_get(&origin)?;
        Ok(Value::String(
            base64::engine::general_purpose::STANDARD.encode(bytes),
        ))
    }

    fn listen(
        &self,
        channel: WebviewChannel,
        handler: Box<dyn FnMut(Value) + 'static>,
    ) -> Result<Box<dyn FnOnce()>, String> {
        let mut st = self.inner.borrow_mut();
        match channel {
            WebviewChannel::Page => st.page_listeners.push(handler),
            WebviewChannel::Closed => st.closed_listeners.push(handler),
        }
        Ok(Box::new(|| {}))
    }

    fn schedule(&self, _ms: f64, _on_time: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()> {
        Box::new(|| {})
    }
}
