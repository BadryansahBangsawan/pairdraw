//! `ask_person` as a client sees it: JSON-RPC lines in and out of a real handler, on a clock that
//! jumps ahead whenever everybody waits.

use std::sync::Arc;
use std::time::Duration;

use app_presence::questions::{OnSilence, Reply, Rules};
use pairdraw_mcp_manifest::policy::ToolPolicy;
use pairdraw_mcp_manifest::skill::AgentKind;
use pairdraw_mcp_server::ask::{QuestionHost, Questions, hold_for};
use pairdraw_mcp_server::{
    HostRpcCaller, MockToolHost, PairdrawMcpHandler, SerializedToolHost, ToolCallReply,
    ToolCallRequest, ToolHost,
};
use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{
    AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf,
};
use tokio::sync::oneshot;
use tokio::time::Instant;

/// The app: answers every tool call and, unless it is an old one, shows questions.
struct App {
    tools: MockToolHost,
    questions: Option<Arc<Questions>>,
}

impl ToolHost for App {
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        self.tools.dispatch(request, reply);
    }

    fn questions(&self) -> Option<Arc<Questions>> {
        self.questions.clone()
    }
}

struct Server {
    app: Arc<App>,
    host: Arc<dyn ToolHost>,
}

impl Server {
    fn new(questions: Option<Arc<Questions>>) -> Self {
        let app = Arc::new(App {
            tools: MockToolHost::new(|_| ToolCallReply::ok(json!({ "done": true }))),
            questions,
        });
        let queue = Arc::new(SerializedToolHost::new(Arc::clone(&app)));
        Server {
            app,
            host: Arc::new(QuestionHost::new(queue)),
        }
    }

    fn asking() -> (Self, Arc<Questions>) {
        let questions = Questions::new(Rules::default());
        (Server::new(Some(Arc::clone(&questions))), questions)
    }

    /// Connects a client by the name it gives.
    async fn client(&self, name: &str) -> Client {
        let handler = PairdrawMcpHandler::new(
            ToolPolicy::default(),
            None,
            uuid::Uuid::new_v4().to_string(),
            AgentKind::Mcp,
            Arc::new(HostRpcCaller::new(Arc::clone(&self.host))),
        );
        let (ours, theirs) = tokio::io::duplex(1 << 20);
        tokio::spawn(async move {
            if let Ok(running) = handler.serve(tokio::io::split(theirs)).await {
                let _ = running.waiting().await;
            }
        });
        let (read, write) = tokio::io::split(ours);
        let mut client = Client {
            write,
            lines: BufReader::new(read).lines(),
            next: 0,
            progress: 0,
        };
        let hello = json!({
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": name, "version": "1" }
        });
        let id = client.send("initialize", hello).await;
        client.answer(id).await;
        client
            .write(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
        client
    }
}

struct Client {
    write: WriteHalf<DuplexStream>,
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
    next: u64,
    /// Progress messages seen so far.
    progress: usize,
}

impl Client {
    async fn write(&mut self, message: Value) {
        let line = format!("{message}\n");
        self.write.write_all(line.as_bytes()).await.expect("writes");
    }

    async fn send(&mut self, method: &str, params: Value) -> u64 {
        self.next += 1;
        let id = self.next;
        self.write(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        id
    }

    async fn call(&mut self, tool: &str, args: Value) -> u64 {
        let params = json!({
            "name": tool,
            "arguments": args,
            "_meta": { "progressToken": "p" }
        });
        self.send("tools/call", params).await
    }

    /// Reads up to the answer of request `id`.
    async fn answer(&mut self, id: u64) -> Value {
        loop {
            let line = self
                .lines
                .next_line()
                .await
                .expect("reads")
                .expect("a line");
            let message: Value = serde_json::from_str(&line).expect("JSON");
            if message["method"] == "notifications/progress" {
                self.progress += 1;
                assert_eq!(message["params"]["progressToken"], "p");
                assert_eq!(
                    message["params"]["progress"].as_f64(),
                    Some(self.progress as f64)
                );
            } else if message["id"] == id {
                return message["result"].clone();
            }
        }
    }

    /// The JSON a tool answered with.
    async fn result(&mut self, id: u64) -> Value {
        let result = self.answer(id).await;
        assert_ne!(result["isError"], true, "{result}");
        serde_json::from_str(result["content"][0]["text"].as_str().expect("text")).expect("JSON")
    }

    async fn error(&mut self, id: u64) -> String {
        let result = self.answer(id).await;
        assert_eq!(result["isError"], true, "{result}");
        result["content"][0]["text"]
            .as_str()
            .expect("text")
            .to_owned()
    }
}

fn ask() -> Value {
    json!({
        "question": "Cards or a table?",
        "choices": [{ "label": "Cards" }, { "label": "Table", "layer_id": "1:2" }],
        "document_id": "doc-1"
    })
}

/// The id of the question on screen, once there is one.
async fn front(questions: &Questions) -> String {
    loop {
        if let Some(id) = questions.read(|desk, _| desk.front().map(|one| one.id.clone())) {
            return id;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

fn nothing_shown(questions: &Questions) -> bool {
    questions.read(|desk, _| desk.front().is_none())
}

#[tokio::test(start_paused = true)]
async fn each_ending_reaches_the_agent() {
    type End = fn(&Questions, &str);
    let ends: [(End, Value); 6] = [
        (
            |q, id| assert!(q.answer(id, Reply::Choice(1))),
            json!({"answer": "chosen", "choice": 2, "label": "Table"}),
        ),
        (
            |q, id| assert!(q.answer(id, Reply::Text("Both".to_owned()))),
            json!({"answer": "text", "text": "Both"}),
        ),
        (
            |q, id| assert!(q.answer(id, Reply::YouDecide)),
            json!({"answer": "you_decide"}),
        ),
        (
            |q, id| assert!(q.answer(id, Reply::Close)),
            json!({"answer": "dismissed"}),
        ),
        (
            |q, _| q.file_closed("doc-1"),
            json!({"answer": "file_closed"}),
        ),
        (
            |q, _| {
                q.set_rules(Rules {
                    enabled: false,
                    ..Rules::default()
                });
            },
            json!({"answer": "switched_off"}),
        ),
    ];
    for (end, expected) in ends {
        let (server, questions) = Server::asking();
        let mut client = server.client("claude-code").await;
        let call = client.call("ask_person", ask()).await;
        let id = front(&questions).await;
        end(&questions, &id);
        let answer = client.result(call).await;
        for (field, value) in expected.as_object().expect("fields") {
            assert_eq!(&answer[field], value, "{answer}");
        }
        assert!(nothing_shown(&questions));
    }
}

#[tokio::test(start_paused = true)]
async fn nobody_answers_for_five_minutes_in_one_call_kept_alive_by_progress() {
    for (on_silence, then) in [(OnSilence::Decide, "decide"), (OnSilence::Stop, "stop")] {
        let (server, questions) = Server::asking();
        questions.set_rules(Rules {
            on_silence,
            ..Rules::default()
        });
        let mut client = server.client("claude-code").await;
        let start = Instant::now();
        let call = client.call("ask_person", ask()).await;
        let answer = client.result(call).await;
        assert_eq!(
            (&answer["answer"], &answer["then"]),
            (&json!("no_answer"), &json!(then))
        );
        let took = start.elapsed().as_secs();
        assert!((300..302).contains(&took), "ended after {took} s");
        // One at the start and one every fifteen seconds.
        assert!(
            client.progress >= 19,
            "{} progress messages",
            client.progress
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_client_with_a_short_limit_gets_the_question_back_and_goes_on_waiting() {
    let (server, questions) = Server::asking();
    let mut client = server.client("codex-mcp-client").await;
    let start = Instant::now();
    let call = client.call("ask_person", ask()).await;
    let answer = client.result(call).await;
    assert_eq!(answer["answer"], "waiting");
    assert!(
        start.elapsed() < Duration::from_secs(55),
        "Codex gives up after 60 s"
    );
    let id = answer["question_id"].as_str().expect("an id").to_owned();

    // The agent takes its time; the question stays on screen.
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(front(&questions).await, id);
    client.progress = 0;
    let call = client
        .call("ask_person", json!({ "question_id": id }))
        .await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(questions.answer(&id, Reply::Choice(0)));
    assert_eq!(client.result(call).await["label"], "Cards");

    // It was handed out; asking again finds nothing.
    client.progress = 0;
    let call = client
        .call("ask_person", json!({ "question_id": id }))
        .await;
    assert!(client.error(call).await.contains("no question"));
}

#[tokio::test(start_paused = true)]
async fn a_question_its_agent_does_not_come_back_for_is_put_away() {
    let (server, questions) = Server::asking();
    let mut client = server.client("codex-mcp-client").await;
    let call = client.call("ask_person", ask()).await;
    assert_eq!(client.result(call).await["answer"], "waiting");
    tokio::time::sleep(Duration::from_secs(119)).await;
    assert!(!nothing_shown(&questions));
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(nothing_shown(&questions));
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_call_frees_the_slot_for_the_next_question() {
    let (server, questions) = Server::asking();
    let mut first = server.client("claude-code").await;
    let mut second = server.client("gemini-cli-mcp-client").await;
    let cancelled = first.call("ask_person", ask()).await;
    let one = front(&questions).await;
    let mut args = ask();
    args["question"] = json!("And the colour?");
    let waiting = second.call("ask_person", args).await;
    while questions.read(|desk, _| desk.behind().is_empty()) {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    first
        .write(json!({
            "jsonrpc": "2.0",
            "method": "notifications/cancelled",
            "params": { "requestId": cancelled }
        }))
        .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let two = front(&questions).await;
    assert_ne!(one, two);
    assert!(questions.read(|desk, _| desk.behind().is_empty()));
    assert!(questions.answer(&two, Reply::YouDecide));
    assert_eq!(second.result(waiting).await["answer"], "you_decide");
}

#[tokio::test(start_paused = true)]
async fn a_client_that_goes_away_frees_the_slot_and_the_app_hears_it() {
    let (server, questions) = Server::asking();
    let mut client = server.client("claude-code").await;
    client.call("ask_person", ask()).await;
    front(&questions).await;
    drop(client);
    // The library gives calls that still run five seconds after the client is gone.
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert!(nothing_shown(&questions));

    let calls = server.app.tools.recorded_calls();
    let commands: Vec<&str> = calls.iter().map(|call| call.command.as_str()).collect();
    assert_eq!(commands, ["agent_session_opened", "agent_session_closed"]);
    assert_eq!(calls[0].args["client"], "claude-code");
    assert_eq!(calls[0].args["session"], calls[1].args["session"]);
}

#[tokio::test(start_paused = true)]
async fn other_tools_keep_working_while_a_question_waits() {
    let (server, questions) = Server::asking();
    let mut client = server.client("claude-code").await;
    let question = client.call("ask_person", ask()).await;
    let id = front(&questions).await;
    let start = Instant::now();
    let read = client.call("describe", json!({ "id": "1:2" })).await;
    assert_eq!(client.result(read).await["done"], true);
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(questions.answer(&id, Reply::Choice(0)));
    assert_eq!(client.result(question).await["answer"], "chosen");
}

#[tokio::test(start_paused = true)]
async fn a_session_cannot_read_or_end_anothers_question() {
    let (server, questions) = Server::asking();
    let mut owner = server.client("claude-code").await;
    let mut other = server.client("claude-code").await;
    let call = owner.call("ask_person", ask()).await;
    let id = front(&questions).await;
    let theft = other.call("ask_person", json!({ "question_id": id })).await;
    assert!(other.error(theft).await.contains("no question"));
    assert_eq!(front(&questions).await, id);
    assert!(questions.answer(&id, Reply::Text("Secret".to_owned())));
    assert_eq!(owner.result(call).await["text"], "Secret");
}

#[tokio::test(start_paused = true)]
async fn a_question_that_cannot_be_shown_is_refused_with_the_reason() {
    let (server, questions) = Server::asking();
    let mut client = server.client("claude-code").await;
    for (args, reason) in [
        (json!({}), "Give a question"),
        (json!({"question": "Which?"}), "2 to 4 choices"),
        (
            json!({"question": "Which?", "choices": [{"label": "A"}, {}]}),
            "no label",
        ),
        (
            json!({"question": "Which?", "choices": [{"label": "A"}, {"label": "B", "html": "x"}]}),
            "html",
        ),
        (
            json!({"question": "Which?", "choices": [{"label": "A"}, {"label": "B", "svg": "<svg onload=\"x\"/>"}]}),
            "onload",
        ),
        (
            json!({"question": "x".repeat(501), "choices": [{"label": "A"}, {"label": "B"}]}),
            "500",
        ),
    ] {
        client.progress = 0;
        let call = client.call("ask_person", args).await;
        let error = client.error(call).await;
        assert!(error.contains(reason), "{error}");
    }
    assert!(nothing_shown(&questions));
}

#[tokio::test(start_paused = true)]
async fn an_app_without_questions_says_so() {
    let server = Server::new(None);
    let mut client = server.client("claude-code").await;
    let call = client.call("ask_person", ask()).await;
    assert!(client.error(call).await.contains("cannot show questions"));
}

#[test]
fn no_call_outlasts_its_clients_limit() {
    // The limits are cited at `hold_for`; a client nobody looked up counts as the strictest.
    for (client, limit) in [
        ("claude-code", 1800),
        ("gemini-cli-mcp-client", 600),
        ("codex-mcp-client", 60),
        ("cursor-vscode", 60),
        ("somebody-new", 60),
        ("", 60),
    ] {
        let hold = hold_for(client).as_secs();
        assert!(hold + 10 <= limit, "{client} waits {hold} s of {limit}");
    }
}

#[test]
fn a_client_that_may_only_read_the_selection_cannot_ask() {
    use pairdraw_mcp_manifest::list_tools_for_policy;
    use pairdraw_mcp_manifest::policy::ToolScope;
    use pairdraw_mcp_server::scope::enforce_rpc_scope;

    let policy = ToolPolicy {
        scope: ToolScope::Selection,
        ..ToolPolicy::default()
    };
    let listed = |policy: &ToolPolicy| {
        list_tools_for_policy(policy, true)
            .iter()
            .any(|tool| tool["name"] == "ask_person")
    };
    assert!(listed(&ToolPolicy::default()) && !listed(&policy));
    for command in ["ask_open", "ask_wait", "ask_cancel"] {
        assert!(enforce_rpc_scope(command, json!({}), ToolScope::Selection).is_err());
    }
}
