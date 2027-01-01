//! Local HTTP stub server for `route:` steps in flows (ADR-006, F23), reusing the local TCP
//! server pattern of `page_server.rs`. Every outbound request through `desktop_media::http` is
//! forwarded via real `UreqHttp` to `http://127.0.0.1:<port>/`, which matches the recorded route
//! wildcard pattern and responds with the configured status, content-type, and body bytes.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use base64::Engine as _;
use desktop_media::http::{HttpClient, HttpError, HttpRequest, RawResponse, UreqHttp};
use pairdraw_mcp_host::HttpClientSource;

/// One recorded `route:` rule (`ts/interpreter.ts:runRoute`).
#[derive(Clone, Debug)]
pub struct RouteRule {
    pub url_pattern: String,
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
}

/// Wildcard URL matcher supporting `**` (any chars) and `*` (non-`/` chars).
pub fn url_matches_pattern(pattern: &str, url: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let u: Vec<char> = url.chars().collect();
    let (pn, un) = (p.len(), u.len());
    let mut dp = vec![vec![false; un + 1]; pn + 1];
    dp[0][0] = true;
    let mut i = 0;
    while i < pn {
        if i + 1 < pn && p[i] == '*' && p[i + 1] == '*' {
            dp[i + 2][0] = dp[i][0];
            for j in 1..=un {
                dp[i + 2][j] = dp[i][j] || dp[i + 2][j - 1];
            }
            i += 2;
        } else if p[i] == '*' {
            for j in 1..=un {
                dp[i + 1][j] =
                    dp[i][j - 1] && u[j - 1] != '/' || dp[i + 1][j - 1] && u[j - 1] != '/';
            }
            dp[i + 1][0] = dp[i][0];
            i += 1;
        } else {
            for j in 1..=un {
                dp[i + 1][j] = dp[i][j - 1] && p[i] == u[j - 1];
            }
            i += 1;
        }
    }
    dp[pn][un]
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Running local TCP server fulfilling `route:` rules over real loopback HTTP.
pub struct LocalMediaServer {
    port: u16,
    rules: Arc<Mutex<Vec<RouteRule>>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl LocalMediaServer {
    pub fn start() -> Result<Self, String> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|e| format!("bind media server: {e}"))?;
        let addr = listener
            .local_addr()
            .map_err(|e| format!("media server addr: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("media server nonblocking: {e}"))?;
        let rules: Arc<Mutex<Vec<RouteRule>>> = Arc::new(Mutex::new(Vec::new()));
        let rules_flag = Arc::clone(&rules);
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
                        let mut raw = Vec::new();
                        let mut buf = [0u8; 4096];
                        loop {
                            match stream.read(&mut buf) {
                                Ok(0) => break,
                                Ok(n) => {
                                    raw.extend_from_slice(&buf[..n]);
                                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n")
                                    {
                                        let head = String::from_utf8_lossy(&raw[..pos]);
                                        let content_len = head
                                            .lines()
                                            .find_map(|l| {
                                                let (k, v) = l.split_once(':')?;
                                                if k.trim().eq_ignore_ascii_case("content-length") {
                                                    v.trim().parse::<usize>().ok()
                                                } else {
                                                    None
                                                }
                                            })
                                            .unwrap_or(0);
                                        if raw.len() >= pos + 4 + content_len {
                                            break;
                                        }
                                    }
                                }
                                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                    std::thread::sleep(Duration::from_millis(2));
                                }
                                Err(_) => break,
                            }
                        }
                        let req_text = String::from_utf8_lossy(&raw);
                        let path = req_text
                            .lines()
                            .next()
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or("");
                        let target_url = path
                            .strip_prefix("/__route?url=")
                            .map(percent_decode)
                            .unwrap_or_default();
                        let matched = rules_flag.lock().ok().and_then(|list| {
                            list.iter()
                                .rev()
                                .find(|r| url_matches_pattern(&r.url_pattern, &target_url))
                                .cloned()
                        });
                        if let Some(rule) = matched {
                            let head = format!(
                                "HTTP/1.1 {} OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                rule.status,
                                rule.content_type,
                                rule.body.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(&rule.body);
                        } else {
                            let msg = format!("No stub route matched {target_url}");
                            let head = format!(
                                "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                msg.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(msg.as_bytes());
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            port: addr.port(),
            rules,
            stop,
            handle: Some(handle),
        })
    }

    pub fn add_route(
        &self,
        url_pattern: &str,
        status: u16,
        content_type: &str,
        body: Option<&str>,
        body_base64: Option<&str>,
    ) -> Result<(), String> {
        let bytes = if let Some(b64) = body_base64 {
            base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|e| format!("route bodyBase64 decode: {e}"))?
        } else {
            body.unwrap_or("").as_bytes().to_vec()
        };
        let mut list = self
            .rules
            .lock()
            .map_err(|_| "route rules mutex poisoned".to_owned())?;
        list.push(RouteRule {
            url_pattern: url_pattern.to_owned(),
            status,
            content_type: content_type.to_owned(),
            body: bytes,
        });
        Ok(())
    }

    pub fn http_source(&self) -> Arc<dyn HttpClientSource> {
        Arc::new(LocalMediaHttpSource { port: self.port })
    }
}

impl Drop for LocalMediaServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

struct LocalMediaHttpSource {
    port: u16,
}

impl HttpClientSource for LocalMediaHttpSource {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(LocalMediaHttpClient {
            port: self.port,
            inner: UreqHttp::new(),
        })
    }
}

struct LocalMediaHttpClient {
    port: u16,
    inner: UreqHttp,
}

impl HttpClient for LocalMediaHttpClient {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        let original_url = request.url.clone();
        let mut redirected = request.clone();
        redirected.url = format!(
            "http://127.0.0.1:{}/__route?url={}",
            self.port,
            percent_encode(&request.url)
        );
        let mut resp = self.inner.fetch(&redirected)?;
        resp.url = original_url;
        Ok(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_url_matching() {
        assert!(url_matches_pattern(
            "https://api.openai.com/v1/images/**",
            "https://api.openai.com/v1/images/edits"
        ));
        assert!(url_matches_pattern(
            "https://api.pexels.com/**",
            "https://api.pexels.com/v1/curated?per_page=24&page=1"
        ));
        assert!(url_matches_pattern(
            "https://cdn.recraft.ai/mock.svg",
            "https://cdn.recraft.ai/mock.svg"
        ));
        assert!(!url_matches_pattern(
            "https://cdn.recraft.ai/mock.svg",
            "https://cdn.recraft.ai/other.svg"
        ));
    }
}
