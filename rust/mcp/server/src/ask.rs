//! The `ask_person` tool: an agent asks the person at the canvas and waits for the answer.
//!
//! The questions live in one [`Desk`] the app shows (`app-presence`). Asking takes three short
//! commands, `ask_open`, `ask_wait` and `ask_cancel`, which [`QuestionHost`] answers next to the
//! queue of tool calls, not in it: other tools keep working while a question waits, no command
//! comes near the RPC deadline, and the in-app server and the stdio bridge take the same way.
//!
//! How long one call may wait differs per client, see [`hold_for`]. A client that would give up
//! sooner than the person answers gets `waiting` with the question's id and calls again.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use app_presence::brand::Brand;
pub use app_presence::questions;
use app_presence::questions::{Ask, Choice, Desk, Picture, Reading, Reply, Rules};
use rmcp::model::{CallToolResult, ProgressNotificationParam, ProgressToken};
use rmcp::service::{RequestContext, RoleServer};
use serde_json::{Map, Value, json};
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

use crate::handler::RpcCaller;
use crate::host::{ToolCallReply, ToolCallRequest, ToolHost};
use crate::result::{fail_message, ok_json};

/// One `ask_wait`. Between two of them the client hears that the question still waits.
const SLICE: Duration = Duration::from_secs(15);
/// How long a question outlives the last `ask_wait` when its caller does not come back.
const GRACE: Duration = Duration::from_secs(10);
/// How long it waits for an agent that was told to call again.
const CALL_AGAIN: Duration = Duration::from_secs(120);

const NO_DESK: &str =
    "This Pairdraw cannot show questions. Pick what fits best and go on, or ask in your own chat.";
const NO_QUESTION: &str = "You have no question with this question_id. It ended, or nobody waited for its answer for too long.";

/// How long one call of a client may wait before it must answer.
///
/// - Claude Code ends a call only after 30 minutes without a message on stdio, 5 minutes on HTTP,
///   and progress counts (https://code.claude.com/docs/en/mcp).
/// - Gemini CLI waits 600 s by default
///   (https://github.com/google-gemini/gemini-cli/blob/main/docs/tools/mcp-server.md).
/// - Codex waits 60 s by default, `tool_timeout_sec`
///   (https://learn.chatgpt.com/docs/extend/mcp?surface=cli).
/// - Cursor waits 60 s; its editor lets progress extend that, its CLI does not
///   (https://forum.cursor.com/t/160548).
///
/// A client nobody looked up gets the shortest.
pub fn hold_for(client: &str) -> Duration {
    match Brand::of(client) {
        Brand::ClaudeCode | Brand::Gemini => Duration::from_secs(540),
        _ => Duration::from_secs(45),
    }
}

type Listener = Box<dyn Fn() + Send + Sync>;

/// The questions of the running app, shared by the server and the canvas that shows them.
pub struct Questions {
    desk: Mutex<Desk>,
    started: Instant,
    version: watch::Sender<u64>,
    listener: Mutex<Option<Listener>>,
    ticking: AtomicBool,
}

impl Questions {
    pub fn new(rules: Rules) -> Arc<Self> {
        let mut desk = Desk::default();
        desk.set_rules(rules, 0.0);
        Arc::new(Self {
            desk: Mutex::new(desk),
            started: Instant::now(),
            version: watch::Sender::new(0),
            listener: Mutex::new(None),
            ticking: AtomicBool::new(false),
        })
    }

    /// Calls `listener` after every change, on whichever thread made it: the app redraws there.
    pub fn on_change(&self, listener: impl Fn() + Send + Sync + 'static) {
        *self.listener.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(listener));
    }

    /// Looks at the questions, with the time on their clock: what to show, and what the person
    /// answered before.
    pub fn read<T>(&self, look: impl FnOnce(&Desk, f64) -> T) -> T {
        look(&self.lock(), self.now())
    }

    /// The person answered the question; false when it is gone or cannot take that answer.
    pub fn answer(&self, id: &str, reply: Reply) -> bool {
        self.change(|desk, now| desk.answer(id, reply, now))
    }

    pub fn set_rules(&self, rules: Rules) {
        self.change(|desk, now| desk.set_rules(rules, now));
    }

    pub fn file_closed(&self, document: &str) {
        self.change(|desk, now| desk.file_closed(document, now));
    }

    /// The app knows which document a session works in.
    pub fn works_in(&self, session: &str, document: &str) {
        self.change(|desk, _| desk.works_in(session, document));
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the desk, then wakes who waits and tells the app.
    fn change<T>(&self, change: impl FnOnce(&mut Desk, f64) -> T) -> T {
        let result = change(&mut self.lock(), self.now());
        self.version.send_modify(|version| *version += 1);
        if let Some(listener) = &*self.listener.lock().unwrap_or_else(PoisonError::into_inner) {
            listener();
        }
        result
    }

    /// Ends questions when their time runs out, for as long as there are any.
    fn keep_time(self: &Arc<Self>) {
        if self.ticking.swap(true, Ordering::SeqCst) {
            return;
        }
        let questions = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                let mut version = questions.version.subscribe();
                let next = questions.read(Desk::next_tick);
                let Some(next) = next else {
                    questions.ticking.store(false, Ordering::SeqCst);
                    // One that was opened just now saw the clock still running.
                    if questions.read(Desk::next_tick).is_none()
                        || questions.ticking.swap(true, Ordering::SeqCst)
                    {
                        return;
                    }
                    continue;
                };
                // A whole millisecond later than due, so the clock is past it.
                let due = Duration::from_secs_f64(next / 1000.0) + Duration::from_millis(1);
                tokio::select! {
                    () = tokio::time::sleep(due) => {
                        questions.change(|desk, now| desk.tick(now));
                    }
                    _ = version.changed() => {}
                }
            }
        });
    }

    fn open(self: &Arc<Self>, args: &Value) -> ToolCallReply {
        let Some(session) = session_of(args) else {
            return ToolCallReply::err("The question names no session");
        };
        let ask = match read_ask(args.get("ask").unwrap_or(&Value::Null)) {
            Ok(ask) => ask,
            Err(message) => return ToolCallReply::err(message),
        };
        let id = uuid::Uuid::new_v4().to_string();
        match self.change(|desk, now| desk.open(&id, session, ask, now, now + millis(GRACE))) {
            Ok(()) => {
                self.keep_time();
                ToolCallReply::ok(json!({ "question_id": id }))
            }
            Err(message) => ToolCallReply::err(message),
        }
    }

    /// Answers when the question ends or `ms` passed. When the caller goes away first, so does
    /// the question.
    async fn wait(self: Arc<Self>, args: Value, mut reply: oneshot::Sender<ToolCallReply>) {
        let (Some(session), Some(id)) = (session_of(&args), text(&args, "question_id")) else {
            let _ = reply.send(ToolCallReply::err(NO_QUESTION));
            return;
        };
        let ms = args.get("ms").and_then(Value::as_f64).unwrap_or(0.0);
        let slice = Duration::from_millis(ms.clamp(0.0, millis(SLICE)) as u64);
        // The last wait of a call: its agent needs time to call again.
        let grace = if args.get("last") == Some(&Value::Bool(true)) {
            CALL_AGAIN
        } else {
            GRACE
        };
        let until = Instant::now() + slice;
        loop {
            let mut version = self.version.subscribe();
            let left = until.saturating_duration_since(Instant::now());
            let now = self.now();
            let reading = self
                .lock()
                .read(id, session, now, now + millis(left) + millis(grace));
            let answer = match reading {
                None => Some(ToolCallReply::err(NO_QUESTION)),
                Some(Reading::Ended(ending)) => Some(ToolCallReply::ok(ending.to_json())),
                Some(Reading::Waiting { ahead }) if left.is_zero() => Some(ToolCallReply::ok(
                    json!({ "answer": "waiting", "ahead": ahead }),
                )),
                Some(Reading::Waiting { .. }) => None,
            };
            if let Some(answer) = answer {
                let _ = reply.send(answer);
                return;
            }
            tokio::select! {
                _ = version.changed() => {}
                () = tokio::time::sleep_until(until) => {}
                () = reply.closed() => {
                    self.change(|desk, now| desk.cancel(id, session, now));
                    return;
                }
            }
        }
    }

    fn cancel(&self, args: &Value) -> ToolCallReply {
        if let (Some(session), Some(id)) = (session_of(args), text(args, "question_id")) {
            self.change(|desk, now| desk.cancel(id, session, now));
        }
        ToolCallReply::ok(json!({}))
    }
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn text<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value.get(field).and_then(Value::as_str)
}

/// The session a command comes from, as `agent_object` of the handler writes it.
fn session_of(args: &Value) -> Option<&str> {
    text(args.get("agent")?, "session").filter(|session| !session.is_empty())
}

/// The question from the tool's arguments.
fn read_ask(args: &Value) -> Result<Ask, String> {
    let question =
        text(args, "question").ok_or("Give a question, or the question_id of one that waits.")?;
    let given = args.get("choices").and_then(Value::as_array);
    let mut choices = Vec::new();
    for choice in given.into_iter().flatten() {
        const FIELDS: [&str; 3] = ["label", "layer_id", "svg"];
        let fields = choice.as_object().ok_or("A choice must be an object.")?;
        if let Some(unknown) = fields.keys().find(|key| !FIELDS.contains(&key.as_str())) {
            return Err(format!(
                "Unknown field \"{unknown}\" in a choice. Accepted: label, layer_id, svg"
            ));
        }
        if fields.iter().any(|(_, value)| !value.is_string()) {
            return Err("The fields of a choice are text.".to_owned());
        }
        let picture = match (text(choice, "layer_id"), text(choice, "svg")) {
            (Some(_), Some(_)) => {
                return Err("Give a choice either layer_id or svg, not both.".to_owned());
            }
            (Some(id), None) => Some(Picture::Layer(id.to_owned())),
            (None, Some(svg)) => Some(Picture::Svg(svg.to_owned())),
            (None, None) => None,
        };
        choices.push(Choice {
            label: text(choice, "label").unwrap_or_default().to_owned(),
            picture,
        });
    }
    Ok(Ask {
        question: question.to_owned(),
        choices,
        document: text(args, "document_id").map(ToOwned::to_owned),
        layer: text(args, "id").map(ToOwned::to_owned),
    })
}

/// Answers the question commands beside the queue of `inner` and passes everything else on.
pub struct QuestionHost {
    inner: Arc<dyn ToolHost>,
}

impl QuestionHost {
    pub fn new(inner: Arc<dyn ToolHost>) -> Self {
        Self { inner }
    }
}

impl ToolHost for QuestionHost {
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        let questions = self.inner.questions();
        match (request.command.as_str(), questions) {
            ("ask_open", Some(questions)) => {
                let _ = reply.send(questions.open(&request.args));
            }
            ("ask_wait", Some(questions)) => {
                tokio::spawn(questions.wait(request.args, reply));
            }
            ("ask_cancel", Some(questions)) => {
                let _ = reply.send(questions.cancel(&request.args));
            }
            ("ask_open" | "ask_wait" | "ask_cancel", None) => {
                let _ = reply.send(ToolCallReply::err(NO_DESK));
            }
            (command, questions) => {
                if command == "agent_session_closed"
                    && let Some(questions) = questions
                    && let Some(session) = text(&request.args, "session")
                {
                    questions.change(|desk, now| desk.session_closed(session, now));
                }
                self.inner.dispatch(request, reply);
            }
        }
    }

    fn is_connected(&self) -> bool {
        self.inner.is_connected()
    }

    fn questions(&self) -> Option<Arc<Questions>> {
        self.inner.questions()
    }
}

/// Runs `ask_person` for one call of an agent.
pub(crate) async fn call(
    caller: &dyn RpcCaller,
    agent: Value,
    args: &Map<String, Value>,
    context: &RequestContext<RoleServer>,
) -> CallToolResult {
    let mut progress = Progress {
        context,
        token: context.meta.get_progress_token(),
        sent: 0.0,
    };
    let hold = hold_for(text(&agent, "client").unwrap_or_default());
    let question = Question {
        caller,
        agent,
        id: OnceLock::new(),
    };
    tokio::select! {
        result = question.ask(args, hold, &mut progress) => match result {
            Ok(answer) => ok_json(&answer, Some("ask_person")),
            Err(message) => fail_message(&message),
        },
        () = context.ct.cancelled() => {
            if let Some(id) = question.id.get() {
                let _ = question.send("ask_cancel", json!({ "question_id": id })).await;
            }
            fail_message("Request cancelled")
        }
    }
}

/// Tells the client that the question still waits. The first message makes an HTTP answer start at
/// once, the others keep the call alive.
struct Progress<'a> {
    context: &'a RequestContext<RoleServer>,
    token: Option<ProgressToken>,
    sent: f64,
}

impl Progress<'_> {
    async fn send(&mut self) {
        let Some(token) = &self.token else { return };
        self.sent += 1.0;
        let mut params = ProgressNotificationParam::new(token.clone(), self.sent);
        params.message = Some("Waiting for the person's answer".to_owned());
        let _ = self.context.peer.notify_progress(params).await;
    }
}

/// One call of `ask_person` on its way through the three commands.
struct Question<'a> {
    caller: &'a dyn RpcCaller,
    agent: Value,
    /// Its id once it is open.
    id: OnceLock<String>,
}

impl Question<'_> {
    async fn ask(
        &self,
        args: &Map<String, Value>,
        hold: Duration,
        progress: &mut Progress<'_>,
    ) -> Result<Value, String> {
        let until = Instant::now() + hold;
        progress.send().await;
        let id = match args.get("question_id").and_then(Value::as_str) {
            Some(id) => id.to_owned(),
            None => {
                let opened = self.send("ask_open", json!({ "ask": args })).await?;
                text(&opened, "question_id").unwrap_or_default().to_owned()
            }
        };
        let id = self.id.get_or_init(|| id);
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let last = left <= SLICE;
            let wait = json!({
                "question_id": id,
                "ms": millis(left.min(SLICE)),
                "last": last
            });
            let mut answer = self.send("ask_wait", wait).await?;
            if text(&answer, "answer") != Some("waiting") {
                return Ok(answer);
            }
            if last {
                if let Some(answer) = answer.as_object_mut() {
                    answer.insert("question_id".to_owned(), Value::String(id.clone()));
                    answer.insert(
                        "message".to_owned(),
                        Value::String(
                            "No answer yet. Call ask_person again now with only this question_id to go on waiting."
                                .to_owned(),
                        ),
                    );
                }
                return Ok(answer);
            }
            progress.send().await;
        }
    }

    async fn send(&self, command: &str, mut args: Value) -> Result<Value, String> {
        if let Some(args) = args.as_object_mut() {
            args.insert("agent".to_owned(), self.agent.clone());
        }
        let never = Arc::new(AtomicBool::new(false));
        let reply = self
            .caller
            .call_rpc(command.to_owned(), args, never)
            .await?;
        if reply.ok {
            Ok(reply.result.unwrap_or(Value::Null))
        } else {
            Err(reply.error.unwrap_or_else(|| NO_DESK.to_owned()))
        }
    }
}
