//! The running app over its automation `/rpc` (`packages/cli/src/app/`): the discovery file names
//! its socket, port and token, and every command is one request.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::citty::{Ctx, Error};
use crate::cmds::{Page, fmt_list, plain, requested_page};
use crate::jsjson;
use crate::rpc::entity;
use crate::{Out, fsx};

/// The folder and file the app's MCP server writes, by the same rules.
#[allow(dead_code)]
#[path = "../../mcp/server/src/paths.rs"]
mod paths;

const TIMEOUT: Duration = Duration::from_secs(30);
/// For commands that open or write a whole document, and tools that take long: past the app's own
/// deadline for them, so its answer is read rather than given up on.
const LONG_TIMEOUT: Duration = Duration::from_secs(135);

const NOT_RUNNING: &str =
    "Could not read MCP discovery file.\nIs the app running? Start it with: bun run tauri dev";

struct Discovery {
    socket: Option<String>,
    port: u16,
    token: Option<String>,
}

/// The folder of the discovery file cannot be made: the error names the first folder missing.
fn no_folder(error: &std::io::Error) -> Error {
    let named = std::env::var("PAIRDRAW_MCP_DISCOVERY_PATH").unwrap_or_default();
    let folders = Path::new(named.trim()).ancestors().skip(1);
    let missing = folders.take_while(|folder| !folder.exists()).last();
    let missing = missing.map(|folder| folder.to_string_lossy());
    let message = missing.and_then(|folder| fsx::message(error, "mkdir", &folder));
    plain(message.unwrap_or_else(|| error.to_string()))
}

/// `readDiscoveryFile`: none for a missing or damaged file, or one a dead process left.
fn discovery() -> Result<Discovery, Error> {
    let not_running = || plain(NOT_RUNNING);
    let path = paths::get_discovery_path().map_err(|error| no_folder(&error))?;
    let text = std::fs::read_to_string(path).map_err(|_| not_running())?;
    let info: Value = serde_json::from_str(&text).map_err(|_| not_running())?;
    parse_discovery(&info)
        .filter(|(pid, _)| is_alive(*pid))
        .map(|(_, info)| info)
        .ok_or_else(not_running)
}

fn parse_discovery(info: &Value) -> Option<(i32, Discovery)> {
    let text = |name: &str| match info.get(name)? {
        Value::Null => Some(None),
        Value::String(text) => Some(Some(text.clone())),
        _ => None,
    };
    info["authRequired"].as_bool()?;
    info["version"].as_str()?;
    info["startedAt"].as_str()?;
    let pid = i32::try_from(info["pid"].as_i64()?).ok()?;
    let socket = text("socketPath")?;
    if pid < 1 || socket.as_ref().is_some_and(String::is_empty) {
        return None;
    }
    let info = Discovery {
        socket,
        port: u16::try_from(info["httpPort"].as_u64()?).ok()?,
        token: text("authToken")?,
    };
    Some((pid, info))
}

#[cfg(unix)]
fn is_alive(pid: i32) -> bool {
    rustix::process::Pid::from_raw(pid)
        .is_some_and(|pid| rustix::process::test_kill_process(pid) != Err(rustix::io::Errno::SRCH))
}

#[cfg(not(unix))]
fn is_alive(_: i32) -> bool {
    true
}

/// Why a request got no answer to read.
enum Failure {
    /// Nothing listens there, so another address or a newer discovery file may do.
    Refused(String),
    Unauthorized,
    Other(String),
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Refused(message) | Failure::Other(message) => plain(message),
            Failure::Unauthorized => {
                plain("Unauthorized: the auth token in the MCP discovery file may be stale")
            }
        }
    }
}

trait Stream: Read + Write {
    fn wait_at_most(&self, time: Duration) -> std::io::Result<()>;
}

impl Stream for TcpStream {
    fn wait_at_most(&self, time: Duration) -> std::io::Result<()> {
        self.set_read_timeout(Some(time))?;
        self.set_write_timeout(Some(time))
    }
}

#[cfg(unix)]
impl Stream for std::os::unix::net::UnixStream {
    fn wait_at_most(&self, time: Duration) -> std::io::Result<()> {
        self.set_read_timeout(Some(time))?;
        self.set_write_timeout(Some(time))
    }
}

fn connect(info: &Discovery, tcp: bool, timeout: Duration) -> Result<Box<dyn Stream>, Failure> {
    let refused = |error: &std::io::Error, address: &str| {
        let code = match error.kind() {
            ErrorKind::ConnectionRefused => "ECONNREFUSED",
            ErrorKind::NotFound => "ENOENT",
            _ => return Failure::Other(format!("connect {address}: {error}")),
        };
        Failure::Refused(format!("connect {code} {address}"))
    };
    #[cfg(unix)]
    if let Some(path) = info.socket.as_ref().filter(|_| !tcp) {
        return std::os::unix::net::UnixStream::connect(path)
            .map(|stream| Box::new(stream) as Box<dyn Stream>)
            .map_err(|error| refused(&error, path));
    }
    let _ = tcp;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, info.port));
    TcpStream::connect_timeout(&address, timeout)
        .map(|stream| Box::new(stream) as Box<dyn Stream>)
        .map_err(|error| refused(&error, &address.to_string()))
}

/// Posts `body` to `/rpc` and reads the status and the JSON answer.
fn post(
    info: &Discovery,
    body: &str,
    tcp: bool,
    timeout: Duration,
) -> Result<(u16, Value), Failure> {
    let deadline = Instant::now() + timeout;
    let mut stream = connect(info, tcp, timeout)?;
    let late = || {
        let seconds = timeout.as_secs();
        Failure::Other(format!("RPC request timed out after {seconds}s"))
    };
    let lost = |error: std::io::Error| match error.kind() {
        ErrorKind::WouldBlock | ErrorKind::TimedOut => late(),
        _ => Failure::Other(error.to_string()),
    };
    let authorization = info.token.as_deref().filter(|token| !token.is_empty());
    let authorization = authorization
        .map(|token| format!("Authorization: Bearer {token}\r\n"))
        .unwrap_or_default();
    let head = format!(
        "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\n{authorization}Content-Length: {}\r\nConnection: close\r\n\r\n",
        info.port,
        body.len()
    );
    stream.wait_at_most(timeout).map_err(lost)?;
    stream.write_all(head.as_bytes()).map_err(lost)?;
    stream.write_all(body.as_bytes()).map_err(lost)?;
    let mut answer = Vec::new();
    let mut part = vec![0; 64 * 1024];
    loop {
        if let Some(answer) = read_answer(&answer, false) {
            return answer.map_err(Failure::Other);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(late());
        }
        stream.wait_at_most(left).map_err(lost)?;
        match stream.read(&mut part) {
            Ok(0) => break,
            Ok(read) => answer.extend_from_slice(&part[..read]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(lost(error)),
        }
    }
    read_answer(&answer, true)
        .unwrap_or_else(|| Err("socket hang up".to_owned()))
        .map_err(Failure::Other)
}

/// The status and body of an HTTP answer, or `None` while more of it has to come.
fn read_answer(bytes: &[u8], ended: bool) -> Option<Result<(u16, Value), String>> {
    let head_end = bytes.windows(4).position(|four| four == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&bytes[..head_end]);
    let rest = &bytes[head_end + 4..];
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split(' ').nth(1)?.parse::<u16>().ok();
    let header = |name: &str| {
        lines.clone().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    };
    let body = if header("transfer-encoding").is_some_and(|value| value.contains("chunked")) {
        unchunk(rest)?
    } else {
        match header("content-length").and_then(|length| length.parse::<usize>().ok()) {
            Some(length) => rest.get(..length)?.to_vec(),
            None if ended => rest.to_vec(),
            None => return None,
        }
    };
    let Some(status) = status else {
        return Some(Err("Parse Error: Expected HTTP/".to_owned()));
    };
    let text = String::from_utf8_lossy(&body);
    let value = jsjson::parse(&text).unwrap_or_else(|_| Value::String(text.into_owned()));
    Some(Ok((status, value)))
}

fn unchunk(mut bytes: &[u8]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let line = bytes.windows(2).position(|two| two == b"\r\n")?;
        let size = String::from_utf8_lossy(&bytes[..line]);
        let size = size.split(';').next().unwrap_or_default().trim().to_owned();
        let size = usize::from_str_radix(&size, 16).ok()?;
        if size == 0 {
            return Some(body);
        }
        body.extend_from_slice(bytes.get(line + 2..line + 2 + size)?);
        bytes = bytes.get(line + 2 + size + 2..)?;
    }
}

/// One command's answer: `result`, and the document it ran against as `target`.
fn send(info: &Discovery, command: &str, args: &Value, tcp: bool) -> Result<Value, Failure> {
    let long = matches!(command, "open_file" | "save_file")
        || (command == "tool" && args["name"] == "export_video");
    let body = jsjson::compact(&json!({ "command": command, "args": args }));
    let timeout = if long { LONG_TIMEOUT } else { TIMEOUT };
    let (status, answer) = post(info, &body, tcp, timeout)?;
    if status == 401 {
        return Err(Failure::Unauthorized);
    }
    let error = |fallback: String| {
        let said = answer["error"].as_str().map(ToOwned::to_owned);
        Failure::Other(said.unwrap_or(fallback))
    };
    if status >= 400 {
        return Err(error(format!("RPC failed: HTTP {status}")));
    }
    if answer["ok"] == false {
        return Err(error("RPC failed".to_owned()));
    }
    Ok(answer)
}

fn send_or_fall_back(info: &Discovery, command: &str, args: &Value) -> Result<Value, Failure> {
    match send(info, command, args, false) {
        Err(Failure::Refused(_)) if cfg!(unix) && info.socket.is_some() && info.port > 0 => {
            send(info, command, args, true)
        }
        answer => answer,
    }
}

/// `processAgent`: commands are separate processes, so one id stands for all of them unless
/// `PAIRDRAW_SESSION` names an agent.
fn agent() -> Value {
    let named = std::env::var("PAIRDRAW_SESSION").unwrap_or_default();
    let named = named.trim_matches(crate::cmds::js_space);
    let fits = !named.is_empty() && named.encode_utf16().count() <= 128;
    json!({ "session": if fits { named } else { "cli" }, "kind": "mcp", "client": "CLI" })
}

fn answer(command: &str, mut args: Map<String, Value>) -> Result<Value, Error> {
    args.entry("agent").or_insert_with(agent);
    let args = Value::Object(args);
    match send_or_fall_back(&discovery()?, command, &args) {
        Err(Failure::Refused(_) | Failure::Unauthorized) => {
            Ok(send_or_fall_back(&discovery()?, command, &args)?)
        }
        answer => Ok(answer?),
    }
}

/// `rpc(command, args)`: what the app answers the command with.
pub fn rpc(command: &str, args: Map<String, Value>) -> Result<Value, Error> {
    Ok(answer(command, args)?["result"].take())
}

/// `appTargetRPCArgs`: the document and page `--document-id` and `--page-id` name.
pub fn target(ctx: &Ctx) -> Map<String, Value> {
    let mut target = Map::new();
    for (flag, name) in [("document-id", "document_id"), ("page-id", "page_id")] {
        if let Some(id) = ctx.some(flag) {
            target.insert(name.to_owned(), Value::String(id));
        }
    }
    target
}

/// `appPageTargetRPCArgs`: [`target`], with the page `--page` names looked up in its document. The
/// document is named then too, so switching tabs meanwhile does not move the command.
pub fn page_target(ctx: &Ctx) -> Result<Map<String, Value>, Error> {
    let Some(Page::Name(name)) = requested_page(ctx)? else {
        return Ok(target(ctx));
    };
    let documents = rpc("list_documents", Map::new())?;
    let asked = ctx.some("document-id");
    let document = crate::rpc::items(&documents["documents"])
        .iter()
        .find(|document| match &asked {
            Some(id) => document["id"] == id.as_str(),
            None => document["active"] == true,
        })
        .ok_or_else(|| {
            plain(asked.as_ref().map_or_else(
                || "No active document.".to_owned(),
                |id| format!("Document \"{id}\" not found."),
            ))
        })?;
    let pages = crate::rpc::items(&document["pages"]);
    let Some(page) = pages.iter().find(|page| page["name"] == name.as_str()) else {
        let names: Vec<String> = pages
            .iter()
            .map(|page| format!("\"{}\"", page["name"].as_str().unwrap_or_default()))
            .collect();
        let names = if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        };
        return Err(plain(format!(
            "Page \"{name}\" not found. Available pages: {names}."
        )));
    };
    let mut target = Map::new();
    target.insert("document_id".to_owned(), document["id"].clone());
    target.insert("page_id".to_owned(), page["id"].clone());
    Ok(target)
}

/// `runAppCommand`: sends one command and prints the whole answer with `--json`, otherwise
/// `message` of its result and the document it ran against.
pub fn run_command(
    ctx: &Ctx,
    out: &mut Out,
    command: &str,
    args: Map<String, Value>,
    message: impl FnOnce(&Value) -> String,
) -> Result<(), Error> {
    let answer = answer(command, args)?;
    let target = answer.get("target").filter(|target| target.is_object());
    if ctx.flag("json") {
        let mut shown = Map::new();
        if let Some(result) = answer.get("result") {
            shown.insert("result".to_owned(), result.clone());
        }
        if let Some(target) = target {
            shown.insert("target".to_owned(), target.clone());
        }
        out.json(&Value::Object(shown));
        return Ok(());
    }
    let details = target.map_or_else(Vec::new, |target| {
        let text = |name: &str| target[name].as_str().unwrap_or_default();
        let document = entity("document", text("documentName"), text("documentId"));
        let page = format!("{} ({})", text("pageName"), text("pageId"));
        let mut details = vec![("document".to_owned(), document), ("page".to_owned(), page)];
        if !text("path").is_empty() {
            details.push(("path".to_owned(), text("path").to_owned()));
        }
        details
    });
    out.line("");
    out.line(&fmt_list(&[(message(&answer["result"]), details)], true));
    out.line("");
    Ok(())
}
