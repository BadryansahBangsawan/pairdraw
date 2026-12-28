//! Runs a recorded command as a person does, without an original to fall back to.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use serde_json::Value;

/// A folder of one command, removed with it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("recorded-{}-{next}", std::process::id()));
        std::fs::create_dir_all(&path).expect("mkdir");
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The running app of a case: it answers each request with the next recorded reply and keeps what
/// it was asked.
struct App {
    port: u16,
    requests: Arc<Mutex<Vec<Value>>>,
    ended: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl App {
    fn start(replies: &[Value], discovery: &Path) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("address").port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let ended = Arc::new(AtomicBool::new(false));
        let thread = std::thread::spawn({
            let replies = replies.to_vec();
            let (requests, ended) = (Arc::clone(&requests), Arc::clone(&ended));
            move || {
                let mut replies = replies.into_iter();
                for stream in listener.incoming() {
                    if ended.load(Ordering::SeqCst) {
                        return;
                    }
                    let request = answer(&stream.expect("a request"), replies.next());
                    requests.lock().expect("requests").push(request);
                }
            }
        });
        let info = serde_json::json!({
            "pid": std::process::id(),
            "socketPath": null,
            "httpPort": port,
            "authRequired": true,
            "authToken": "recorded",
            "version": "0.22.5",
            "startedAt": "2026-01-01T00:00:00.000Z",
        });
        std::fs::write(discovery, info.to_string()).expect("write");
        Self {
            port,
            requests,
            ended,
            thread: Some(thread),
        }
    }
}

impl App {
    /// Ends the app and says what it was asked.
    fn end(mut self) -> Vec<Value> {
        self.stop();
        std::mem::take(&mut *self.requests.lock().expect("requests"))
    }

    fn stop(&mut self) {
        self.ended.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.stop();
    }
}

fn answer(mut stream: &TcpStream, reply: Option<Value>) -> Value {
    let mut reader = BufReader::new(stream);
    let (mut length, mut authorized) = (0, false);
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).expect("a header");
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(text) = line.strip_prefix("Content-Length: ") {
            length = text.parse().expect("a length");
        }
        authorized |= line == "Authorization: Bearer recorded";
    }
    assert!(authorized, "the request carries the token");
    let mut body = vec![0; length];
    reader.read_exact(&mut body).expect("a body");
    let reply = reply.unwrap_or_else(
        || serde_json::json!({ "status": 500, "body": { "error": "no reply left" } }),
    );
    let status = reply["status"].as_u64().unwrap_or(200);
    let text = reply["body"].to_string();
    let head = format!(
        "HTTP/1.1 {status} Recorded\r\nContent-Length: {}\r\n\r\n",
        text.len()
    );
    stream.write_all(head.as_bytes()).expect("a head");
    stream.write_all(text.as_bytes()).expect("an answer");
    serde_json::from_slice(&body).expect("a JSON request")
}

/// The text with what a process makes anew left out: the IDs and times of comments, and the random
/// part of each layer ID (`12:3`).
fn without_session(text: &str) -> String {
    let comment = regex::Regex::new(r"\b[cr]_[0-9a-f]{16}\b").expect("a pattern");
    let time = regex::Regex::new(r"\b\d{4}-\d\d-\d\dT[\d:.]+Z").expect("a pattern");
    let text = comment.replace_all(text, "{comment}");
    let text = &*time.replace_all(&text, "{now}");
    let digits =
        |text: &str| text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let mut shown = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(|c: char| c.is_ascii_digit()) {
        shown.push_str(&rest[..at]);
        rest = &rest[at..];
        let session = digits(rest);
        let local = rest[session..].strip_prefix(':').map_or(0, digits);
        shown.push_str(if local > 0 {
            "{session}"
        } else {
            &rest[..session]
        });
        rest = &rest[session..];
        if local > 0 {
            shown.push_str(&rest[..=local]);
            rest = &rest[local + 1..];
        }
    }
    shown + rest
}

/// The text with the case's folder as `{out}` and paths as the recording writes them. Windows gives
/// a path a drive and `\\` between its steps, twice in JSON.
fn recorded_paths(text: &str, out: &str, windows: bool) -> String {
    if !windows {
        return text.replace(out, "{out}");
    }
    let back = out.replace('/', "\\");
    let text = text
        .replace(&back.replace('\\', "\\\\"), "{out}")
        .replace(&back, "{out}")
        .replace(out, "{out}");
    // `/work` is where the recorded app keeps its documents.
    let work = regex::Regex::new(r"\b[A-Za-z]:[\\/]+work\b").expect("a pattern");
    let path = regex::Regex::new(r#"(?:\{out\}|/work)[^\s"']+"#).expect("a pattern");
    let step = regex::Regex::new(r#"\\+(.)"#).expect("a pattern");
    let text = work.replace_all(&text, "/work");
    path.replace_all(&text, |path: &regex::Captures<'_>| {
        step.replace_all(&path[0], "/$1").into_owned()
    })
    .into_owned()
}

#[test]
fn a_path_of_windows_reads_as_the_recording() {
    let out = "D:/t/tmp/recorded-1-0";
    let shown = |text: &str| recorded_paths(text, out, true);
    assert_eq!(shown(r"to D:\t\tmp\recorded-1-0"), "to {out}");
    assert_eq!(
        shown(r"\\ D:\t\tmp\recorded-1-0\a\b.png (1 KB)"),
        r"\\ {out}/a/b.png (1 KB)"
    );
    assert_eq!(
        shown(r#"{"output": "D:\\t\\tmp\\recorded-1-0\\a.fig"}"#),
        r#"{"output": "{out}/a.fig"}"#
    );
    assert_eq!(shown(r#""D:\\work\\a.fig""#), r#""/work/a.fig""#);
    assert_eq!(shown("D:/work/a.fig"), "/work/a.fig");
}

/// Runs the case and says how it differs from the recording.
pub fn replay(case: &Value) -> Result<(), String> {
    let root = env!("CARGO_MANIFEST_DIR");
    let folder = Folder::new();
    // With `/` on Windows too, so it can stand in the JSON a command reads.
    let out = folder.0.to_string_lossy().into_owned();
    let out = if cfg!(windows) {
        out.replace('\\', "/")
    } else {
        out
    };
    let args: Vec<String> = case["args"]
        .as_array()
        .expect("arguments")
        .iter()
        .map(|arg| arg.as_str().expect("an argument").replace("{out}", &out))
        .collect();
    let discovery = folder.0.join("mcp.json");
    let app = case["app"]
        .as_array()
        .map(|replies| App::start(replies, &discovery));
    let mut child = Command::new(env!("CARGO_BIN_EXE_pairdraw"))
        .args(&args)
        .current_dir(root)
        .env("HOME", &folder.0)
        .env("NO_COLOR", "1")
        .env("PAIRDRAW_RUST_ONLY", "1")
        .env("PAIRDRAW_MCP_DISCOVERY_PATH", &discovery)
        .env(
            "PAIRDRAW_RUST_FONT_RESPONSES",
            format!("{root}/../parity/fonts/responses"),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run pairdraw");
    let stdin = case["stdin"].as_str().unwrap_or_default();
    let stdin = stdin.replace("{out}", &out);
    // A command that reads no input may be gone before it is written.
    let _ = child
        .stdin
        .take()
        .expect("piped")
        .write_all(stdin.as_bytes());
    let output = child.wait_with_output().expect("the command ends");
    let minted = case["minted"] == true;
    let said = |bytes: &[u8]| {
        let text = recorded_paths(&String::from_utf8_lossy(bytes), &out, cfg!(windows));
        if minted { without_session(&text) } else { text }
    };
    let shown = |status: Option<i64>, stdout: &str, stderr: &str| {
        format!("exit {status:?}\n--- stdout\n{stdout}\n--- stderr\n{stderr}")
    };
    let expected = shown(
        case["status"].as_i64(),
        case["stdout"].as_str().expect("stdout"),
        case["stderr"].as_str().unwrap_or_default(),
    );
    let got = shown(
        output.status.code().map(i64::from),
        &said(&output.stdout),
        &case["stderr"]
            .as_str()
            .map_or_else(String::new, |_| said(&output.stderr)),
    );
    let requests: Vec<Value> = app
        .map_or_else(Vec::new, App::end)
        .iter()
        .map(|request| recorded_paths(&request.to_string(), &out, cfg!(windows)))
        .map(|request| serde_json::from_str(&request).expect("a request"))
        .collect();
    let recorded = case["requests"].as_array().cloned().unwrap_or_default();
    let files = case["files"].as_object().into_iter().flatten();
    let changed: Vec<String> = files
        .filter_map(|(name, text)| {
            let written = std::fs::read(folder.0.join(name)).unwrap_or_default();
            let written = String::from_utf8_lossy(&written);
            (text.as_str() != Some(&*written))
                .then(|| format!("--- {name} expected\n{text}\n--- {name} got\n{written}"))
        })
        .collect();
    if expected == got && recorded == requests && changed.is_empty() {
        return Ok(());
    }
    let sent = |requests: &[Value]| {
        let lines: Vec<String> = requests.iter().map(Value::to_string).collect();
        lines.join("\n")
    };
    let expected = format!("{expected}\n--- requests\n{}", sent(&recorded));
    let got = format!("{got}\n--- requests\n{}", sent(&requests));
    Err(format!(
        "pairdraw {}\n=== expected\n{expected}\n=== got\n{got}\n{}",
        args.join(" "),
        changed.join("\n")
    ))
}
