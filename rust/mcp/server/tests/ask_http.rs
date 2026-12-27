//! `ask_person` over the app's real `/mcp` address: the answer starts at once, as a client that
//! gives up on a silent request needs, and a session that is closed takes its question along.

use std::sync::Arc;
use std::time::Duration;

use pairdraw_mcp_server::ask::Questions;
use pairdraw_mcp_server::ask::questions::{Reply, Rules};
use pairdraw_mcp_server::{
    MockToolHost, ServerConfig, ToolCallReply, ToolCallRequest, ToolHost, start_server,
};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::time::timeout;

const TOKEN: &str = "abcdefabcdefabcdefabcdefabcdefab";

struct App {
    tools: MockToolHost,
    questions: Arc<Questions>,
}

impl ToolHost for App {
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        self.tools.dispatch(request, reply);
    }

    fn questions(&self) -> Option<Arc<Questions>> {
        Some(Arc::clone(&self.questions))
    }
}

/// Sends one request and hands back the connection with the answer still coming in.
async fn send(port: u16, method: &str, session: &str, body: &str) -> TcpStream {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connects");
    let session = if session.is_empty() {
        String::new()
    } else {
        format!("mcp-session-id: {session}\r\n")
    };
    let request = format!(
        "{method} /mcp HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {TOKEN}\r\n\
         content-type: application/json\r\naccept: application/json, text/event-stream\r\n\
         {session}content-length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.expect("writes");
    stream
}

/// Reads until `mark` came in; everything read so far.
async fn read_until(stream: &mut TcpStream, mark: &str) -> String {
    let mut all = Vec::new();
    let mut part = [0; 4096];
    let read = async {
        loop {
            let count = stream.read(&mut part).await.expect("reads");
            all.extend_from_slice(&part[..count]);
            let text = String::from_utf8_lossy(&all).into_owned();
            if text.contains(mark) || count == 0 {
                return text;
            }
        }
    };
    let text = timeout(Duration::from_secs(5), read)
        .await
        .expect("in time");
    assert!(text.contains(mark), "no {mark} in {text}");
    text
}

async fn front(questions: &Questions) -> String {
    for _ in 0..500 {
        if let Some(id) = questions.read(|desk, _| desk.front().map(|one| one.id.clone())) {
            return id;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no question came");
}

#[tokio::test]
async fn the_answer_starts_at_once_and_a_closed_session_takes_its_question_along() {
    let dir = tempfile::tempdir().expect("a folder");
    let questions = Questions::new(Rules::default());
    let app = Arc::new(App {
        tools: MockToolHost::new(|_| ToolCallReply::ok(json!({}))),
        questions: Arc::clone(&questions),
    });
    let mut config = ServerConfig::new(app);
    config.socket_path = Some(dir.path().join("ask.sock"));
    config.discovery_path = Some(dir.path().join("ask.json"));
    config.with_tcp = true;
    config.http_port = 0;
    config.auth_token = Some(Some(TOKEN.to_owned()));
    let server = start_server(config).await.expect("starts");
    let port = server.http_port;

    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25",
        "capabilities": {},
        "clientInfo": {"name": "claude-code", "version": "1"}
    }});
    let mut stream = send(port, "POST", "", &hello.to_string()).await;
    let answer = read_until(&mut stream, "serverInfo").await;
    let session = answer
        .lines()
        .find_map(|line| line.strip_prefix("mcp-session-id: "))
        .expect("a session")
        .to_owned();
    let ready = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    send(port, "POST", &session, &ready.to_string()).await;

    let ask = |id: u64| {
        let call = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
            "name": "ask_person",
            "arguments": {"question": "Which?", "choices": [{"label": "A"}, {"label": "B"}]},
            "_meta": {"progressToken": id}
        }});
        call.to_string()
    };
    let mut stream = send(port, "POST", &session, &ask(2)).await;
    // Nobody has answered yet, and the client already hears something.
    read_until(&mut stream, "notifications/progress").await;
    let id = front(&questions).await;
    assert!(questions.answer(&id, Reply::Choice(1)));
    let answer = read_until(&mut stream, "\"id\":2").await;
    assert!(answer.contains("chosen"), "{answer}");

    let _waiting = send(port, "POST", &session, &ask(3)).await;
    front(&questions).await;
    // A client that hangs up before the answer may take its request back with it.
    let _closing = send(port, "DELETE", &session, "").await;
    let gone = async {
        while questions.read(|desk, _| desk.front().is_some()) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(Duration::from_secs(8), gone)
        .await
        .expect("the slot is free");
    server.close().await;
}
