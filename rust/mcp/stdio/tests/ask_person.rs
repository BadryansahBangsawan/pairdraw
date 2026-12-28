//! `ask_person` through the real `pairdraw-mcp` program: it asks over the app's socket, and when
//! the program is gone so is its question.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pairdraw_mcp_server::ask::Questions;
use pairdraw_mcp_server::ask::questions::{Desk, Reply, Rules};
use pairdraw_mcp_server::{
    MockToolHost, ServerConfig, ToolCallReply, ToolCallRequest, ToolHost, start_server,
};
use serde_json::{Value, json};
use tokio::sync::oneshot;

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

/// Starts the bridge, introduces the client and asks one question as request 2.
fn ask(discovery: &Path, root: &Path) -> Child {
    let mut child = Command::new(env!("CARGO_BIN_EXE_pairdraw-mcp"))
        .env("PAIRDRAW_MCP_DISCOVERY_PATH", discovery)
        .env("PAIRDRAW_MCP_ROOT", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("starts");
    let input = child.stdin.as_mut().expect("its input");
    for message in [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "claude-code", "version": "1"}
        }}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
            "name": "ask_person",
            "arguments": {"question": "Which?", "choices": [{"label": "A"}, {"label": "B"}]}
        }}),
    ] {
        writeln!(input, "{message}").expect("writes");
    }
    child
}

fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_through_the_bridge_is_answered_and_goes_with_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let discovery = dir.path().join("mcp.json");
    let questions = Questions::new(Rules::default());
    let app = Arc::new(App {
        tools: MockToolHost::new(|_| ToolCallReply::ok(json!({}))),
        questions: Arc::clone(&questions),
    });
    let mut config = ServerConfig::new(Arc::clone(&app) as Arc<dyn ToolHost>);
    config.socket_path = Some(dir.path().join("mcp.sock"));
    config.discovery_path = Some(discovery.clone());
    let server = start_server(config).await.expect("starts");

    let root = dir.path().to_path_buf();
    let work = tokio::task::spawn_blocking(move || {
        let front = || questions.read(|desk, _| desk.front().map(|one| one.id.clone()));

        let mut bridge = ask(&discovery, &root);
        let id = wait_for("question", front);
        assert!(questions.answer(&id, Reply::Text("Neither".to_owned())));
        let output = BufReader::new(bridge.stdout.take().expect("its output"));
        let answer = output
            .lines()
            .map(|line| serde_json::from_str::<Value>(&line.expect("a line")).expect("JSON"))
            .find(|message| message["id"] == 2)
            .expect("the answer");
        let text = answer["result"]["content"][0]["text"]
            .as_str()
            .expect("text");
        assert!(text.contains("Neither"), "{text}");
        // Its client closes the input: the program says goodbye and ends.
        drop(bridge.stdin.take());
        assert!(bridge.wait().expect("ends").success());

        // One that is killed says nothing; its question goes all the same.
        // It has to be waiting for the answer: a question that is only open yet keeps its place for
        // ten seconds, in case its caller comes. One that is waited for has more time than that.
        let mut bridge = ask(&discovery, &root);
        wait_for("question that is waited for", || {
            let left = questions.read(Desk::next_tick)?;
            (left > 10_000.0).then_some(())
        });
        bridge.kill().expect("is killed");
        bridge.wait().expect("ends");
        wait_for("free slot", || front().is_none().then_some(()));
    });
    work.await.expect("holds");

    let commands: Vec<String> = app
        .tools
        .recorded_calls()
        .into_iter()
        .map(|call| call.command)
        .collect();
    assert_eq!(
        commands,
        [
            "agent_session_opened",
            "agent_session_closed",
            "agent_session_opened"
        ]
    );
    server.close().await;
}
