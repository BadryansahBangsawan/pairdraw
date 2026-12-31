//! Agents on the canvas (milestone R3): the window's side of `app-presence` (who is there, their
//! pointers, following, questions) and `app-agent-steps` (what they did, undo, playback).
//!
//! Who is connected belongs to the app and is one [`Crew`]; what they did in a document belongs to
//! that document ([`DocAgents`] in `App`); what a person looks at belongs to the window
//! ([`AgentsState`] in `Shell`). `mcp.rs` tells this module of every call, before and after.

mod canvas;
mod panel;
mod plug;
mod question;
mod replay;
mod words;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use app_agent_steps::{Call, History, StepLog};
use app_presence::agents::{Agents, State};
use app_presence::follow::Follow;
use app_presence::stage::Stage;
use app_presence::tools::touched_layers;
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest};
use scene_graph::types::JsString;
use serde_json::{Value, json};
use slint::{ModelRc, VecModel};

use super::Shell;
use crate::{App, MainWindow};

pub use question::questions;
pub use replay::Replay;

/// Everyone who is connected, for all windows.
#[derive(Default)]
struct Crew {
    agents: Agents,
    seen: HashMap<String, Seen>,
    paused: HashSet<String>,
    /// Agents that left and whose work the person decided to keep.
    settled: HashSet<String>,
    today: Today,
    /// What was drawn in a document nobody looked at since: its session and how many layers.
    unseen: HashMap<String, (String, usize)>,
}

/// What the panel says of a session beside what the engine knows.
#[derive(Clone, Default)]
struct Seen {
    /// The frame it worked in last.
    place: String,
    /// The calendar time of its last call.
    at: f64,
    /// The document it worked in, by [`Shell::document_key`].
    document: String,
}

/// The layers drawn today, by brand; kept over a restart.
#[derive(Clone, Default)]
struct Today {
    day: String,
    counts: Vec<(String, String, usize)>,
}

/// What a paused agent is told; for the agent, so in English.
const PAUSED: &str =
    "The person paused you in Pairdraw. Stop here and wait until they tell you to go on.";
const TODAY_KEY: &str = "pairdraw:agents:today";

/// What agents did in one document, and where they stand on its canvas.
#[derive(Default)]
pub struct DocAgents {
    pub log: StepLog,
    pub history: History,
    follow: Follow,
    stage: Stage,
    spots: Vec<canvas::Spot>,
}

/// What this window shows of them.
#[derive(Default)]
pub(super) struct AgentsState {
    /// The session whose steps are open.
    chosen: String,
    /// Glides of the pointers, a frame at a time.
    frames: slint::Timer,
    /// The next rest of an agent, or the next second of a question.
    clock: slint::Timer,
    /// The pictures of the question on screen, by its id.
    pictures: (String, Vec<Option<slint::Image>>),
    trouble_copied: slint::Timer,
    plug: plug::PlugState,
    replay_timer: slint::Timer,
}

thread_local! {
    static CREW: RefCell<Crew> = RefCell::default();
    static STARTED: Instant = Instant::now();
    static CLOCK: Cell<Option<f64>> = const { Cell::new(None) };
    /// What the document `key` is called in MCP answers.
    static SHOWN_AS: RefCell<HashMap<String, String>> = RefCell::default();
    /// The call that runs, between [`Shell::agent_calls`] and its end.
    static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };
}

pub(crate) struct Running {
    session: String,
    call: u64,
    tool: String,
    args: Value,
}

/// Milliseconds since the app started; the clock of everything here.
fn now() -> f64 {
    CLOCK
        .get()
        .unwrap_or_else(|| STARTED.with(|started| started.elapsed().as_secs_f64() * 1000.0))
}

/// Milliseconds of the calendar.
fn wall() -> f64 {
    chrono::Local::now().timestamp_millis() as f64
}

/// Gives the agents another clock, for a test; `None` gives the real one back.
pub fn set_clock(at: Option<f64>) {
    CLOCK.set(at);
}

/// Forgets everyone, for a test that starts over in the same process.
pub fn forget_everyone() {
    CREW.with(|crew| *crew.borrow_mut() = Crew::default());
}

fn crew<T>(look: impl FnOnce(&mut Crew) -> T) -> T {
    CREW.with(|crew| look(&mut crew.borrow_mut()))
}

/// Writes `rows` into the model a list shows, keeping its rows (and the one under the pointer)
/// while their number stays.
fn update<T: Clone + PartialEq + 'static>(
    current: &ModelRc<T>,
    rows: Vec<T>,
    set: impl FnOnce(ModelRc<T>),
) {
    use slint::Model as _;
    if current.row_count() != rows.len() {
        set(ModelRc::new(VecModel::from(rows)));
        return;
    }
    for (at, row) in rows.into_iter().enumerate() {
        if current.row_data(at).as_ref() != Some(&row) {
            current.set_row_data(at, row);
        }
    }
}

/// The session and the client's name of a call, as the MCP server sends them.
fn caller(args: &Value) -> Option<(String, String)> {
    let agent = args.get("agent")?;
    let session = agent
        .get("session")?
        .as_str()
        .filter(|one| !one.is_empty())?;
    if session == "anonymous" {
        return None;
    }
    let client = agent.get("client").and_then(Value::as_str).unwrap_or("");
    // The command line tool of the app itself is no agent.
    (client != "CLI").then(|| (session.to_owned(), client.to_owned()))
}

/// The MCP tool of a request and its arguments.
fn tool_of(request: &ToolCallRequest) -> (String, Value) {
    match request.command.as_str() {
        "tool" => (
            request
                .args
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            request.args.get("args").cloned().unwrap_or(json!({})),
        ),
        action @ ("undo" | "redo") => ("history".to_owned(), json!({ "action": action })),
        other => (other.to_owned(), request.args.clone()),
    }
}

/// The call that runs waits: another one runs meanwhile.
pub(crate) fn pause_call() -> Option<Running> {
    RUNNING.with(|running| running.borrow_mut().take())
}

/// The call goes on.
pub(crate) fn resume_call(call: Option<Running>) {
    RUNNING.with(|running| *running.borrow_mut() = call);
}

/// `DocAgents` before a call runs: what happened since the last one was not an agent's. The answer
/// is the undo step on top, for [`Shell::agent_worked`].
pub(crate) fn before_call(app: &mut App) -> Option<u64> {
    if RUNNING.with(|running| running.borrow().is_some()) {
        let App {
            agents, document, ..
        } = app;
        agents.log.begin(document.graph());
    }
    app.editor.undo.peek_undo(0.0).map(|entry| entry.id)
}

impl Shell {
    /// The name of a document that no other window's has.
    fn document_key(&self, tab: &str) -> String {
        self.workspace.borrow().registry.window_document_id(tab)
    }

    fn front_key(&self) -> String {
        let tab = self.workspace.borrow().registry.active_tab_id().to_owned();
        self.document_key(&tab)
    }

    /// An agent calls. The answer is what it is told instead when the person paused it.
    pub(crate) fn agent_calls(&mut self, request: &ToolCallRequest) -> Option<ToolCallReply> {
        RUNNING.with(|running| *running.borrow_mut() = None);
        match request.command.as_str() {
            "agent_session_opened" => {
                let session = request.args.get("session").and_then(Value::as_str);
                let client = request.args.get("client").and_then(Value::as_str);
                if let (Some(session), Some(client)) = (session, client) {
                    self.agent_came(session, client);
                }
                return None;
            }
            "agent_session_closed" => {
                if let Some(session) = request.args.get("session").and_then(Value::as_str) {
                    crew(|crew| {
                        crew.agents.closed(session, now());
                        crew.paused.remove(session);
                        if let Some(seen) = crew.seen.get_mut(session) {
                            seen.at = wall();
                        }
                    });
                    self.refresh_agents();
                }
                return None;
            }
            _ => {}
        }
        let (session, client) = caller(&request.args)?;
        let known = crew(|crew| crew.agents.get(&session).is_some());
        if !known {
            self.agent_came(&session, &client);
        }
        if crew(|crew| crew.paused.contains(&session)) {
            return Some(ToolCallReply::err(PAUSED));
        }
        let (tool, args) = tool_of(request);
        let call = crew(|crew| {
            crew.agents
                .call_started(&session, &client, None, &tool, &args, now())
        });
        RUNNING.with(|running| {
            *running.borrow_mut() = Some(Running {
                session,
                call,
                tool,
                args,
            });
        });
        None
    }

    fn agent_came(&mut self, session: &str, client: &str) {
        let took_over = crew(|crew| {
            let took_over = crew.agents.opened(session, client, now());
            if let Some(before) = &took_over {
                crew.settled.remove(before);
                if let Some(seen) = crew.seen.remove(before) {
                    crew.seen.insert(session.to_owned(), seen);
                }
            }
            crew.seen.entry(session.to_owned()).or_default();
            took_over
        });
        if let Some(before) = took_over
            && self.agents.borrow().chosen == before
        {
            session.clone_into(&mut self.agents.borrow_mut().chosen);
        }
        self.plugged_in(session);
        self.refresh_agents();
    }

    /// The call ran on the document `tab`: its step, its place on the canvas, and what it drew.
    /// `top` is the undo step that was on top before it.
    pub(crate) fn agent_worked(
        &mut self,
        app: &Rc<RefCell<App>>,
        tab: &str,
        reply: &ToolCallReply,
        top: Option<u64>,
    ) {
        let Some(running) = RUNNING.with(|running| running.borrow_mut().take()) else {
            return;
        };
        let key = self.document_key(tab);
        let animate = self.animates();
        let (place, drawn) = {
            let Ok(mut app) = app.try_borrow_mut() else {
                return;
            };
            let entry = app.editor.undo.peek_undo(0.0).map(|entry| entry.id);
            let App {
                agents, document, ..
            } = &mut *app;
            let step = agents.log.finish(
                document.graph(),
                Call {
                    session: &running.session,
                    tool: &running.tool,
                    args: &running.args,
                    result: reply.result.as_ref(),
                    at: wall(),
                },
                entry.filter(|_| entry != top),
            );
            let step = step.and_then(|id| agents.log.step(id));
            let (ids, drawn) = match step {
                Some(step) => (
                    step.layers
                        .iter()
                        .take(step.subject.count.max(1))
                        .cloned()
                        .collect(),
                    Some((step.changed, step.made())),
                ),
                None => (
                    touched_layers(&running.tool, &running.args, reply.result.as_ref())
                        .iter()
                        .map(|id| JsString::from(id.as_str()))
                        .collect::<Vec<_>>(),
                    None,
                ),
            };
            let spot = canvas::spot(document.graph_mut(), &running.session, &ids);
            (agents.goes_to(spot, animate), drawn)
        };
        let (changed, made) = drawn.unwrap_or_default();
        let brand = crew(|crew| {
            crew.agents
                .call_finished(&running.session, running.call, changed, None, now());
            let seen = crew.seen.entry(running.session.clone()).or_default();
            seen.at = wall();
            seen.document.clone_from(&key);
            if let Some(place) = place {
                seen.place = place;
            }
            crew.agents
                .get(&running.session)
                .map(|agent| (words::brand_id(agent.brand).to_owned(), agent.name.clone()))
        });
        if made > 0
            && let Some((brand, name)) = brand
        {
            self.count_today(brand, name, made);
        }
        questions().works_in(&running.session, &key);
        if self.front_key() == key {
            self.follow_agent(&running.session);
        } else if made > 0 {
            crew(|crew| {
                let one = crew.unseen.entry(key).or_default();
                *one = (running.session.clone(), one.1 + made);
            });
        }
        self.refresh_agents();
    }

    /// A call that never reached a document: an answer of the app, or a refusal.
    pub(crate) fn agent_call_over(&mut self) {
        let Some(running) = RUNNING.with(|running| running.borrow_mut().take()) else {
            return;
        };
        crew(|crew| {
            crew.agents
                .call_finished(&running.session, running.call, false, None, now());
            crew.seen.entry(running.session).or_default().at = wall();
        });
        self.refresh_agents();
    }

    fn count_today(&mut self, brand: String, name: String, made: usize) {
        let today = crew(|crew| {
            let day = chrono::Local::now().format("%Y-%m-%d").to_string();
            if crew.today.day != day {
                crew.today = Today {
                    day,
                    counts: Vec::new(),
                };
            }
            // A second Claude Code counts as Claude Code.
            let counts = &mut crew.today.counts;
            match counts
                .iter_mut()
                .find(|one| one.0 == brand && (!brand.is_empty() || one.1 == name))
            {
                Some(one) => one.2 += made,
                None => counts.push((brand, name, made)),
            }
            crew.today.clone()
        });
        let counts: Vec<Value> = today
            .counts
            .iter()
            .map(|(brand, name, count)| json!([brand, name, count]))
            .collect();
        let kept = json!({ "day": today.day, "counts": counts }).to_string();
        self.workspace.borrow_mut().storage.set(TODAY_KEY, &kept);
    }

    /// Today's count from the last run.
    fn load_today(&self) {
        let Some(kept) = self
            .workspace
            .borrow()
            .storage
            .get(TODAY_KEY)
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return;
        };
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        if kept["day"].as_str() != Some(&day) {
            return;
        }
        let counts = kept["counts"].as_array().into_iter().flatten();
        let counts = counts
            .filter_map(|one| {
                Some((
                    one.get(0)?.as_str()?.to_owned(),
                    one.get(1)?.as_str()?.to_owned(),
                    usize::try_from(one.get(2)?.as_u64()?).ok()?,
                ))
            })
            .collect();
        crew(|crew| {
            if crew.today.counts.is_empty() {
                crew.today = Today { day, counts };
            }
        });
    }

    /// Everything the agents' parts show, in this window.
    pub fn refresh_agents(&self) {
        let Some(window) = self.window() else { return };
        let front = self.front_key();
        crew(|crew| crew.unseen.remove(&front));
        self.show_panel(&window);
        self.show_marks(&window);
        self.show_question(&window);
        self.show_island(&window);
        self.plan_agents_clock();
    }

    /// Settings, the language or the server changed.
    pub(super) fn agents_follow_settings(&self) {
        self.load_question_rules();
        self.show_plug();
        self.refresh_agents();
    }

    /// Wakes when an agent comes to rest, a question runs out or its time on screen goes on.
    fn plan_agents_clock(&self) {
        let rest = crew(|crew| crew.agents.next_tick(now()));
        let asked = questions()
            .read(|desk, _| desk.front().is_some())
            .then_some(1000.0);
        let Some(wait) = rest.into_iter().chain(asked).reduce(f64::min) else {
            self.agents.borrow().clock.stop();
            return;
        };
        let weak = self.self_ref.clone();
        let wait = std::time::Duration::from_secs_f64((wait / 1000.0).clamp(0.05, 600.0));
        self.agents
            .borrow()
            .clock
            .start(slint::TimerMode::SingleShot, wait, move || {
                if let Some(shell) = weak.upgrade()
                    && let Ok(mut shell) = shell.try_borrow_mut()
                {
                    shell.agents_tick();
                }
            });
    }

    /// Time went on: agents rest, silent ones are forgotten.
    pub fn agents_tick(&mut self) {
        let resting: Vec<(String, bool, bool)> = crew(|crew| {
            let before: Vec<String> = crew
                .agents
                .list()
                .iter()
                .map(|agent| agent.session.clone())
                .collect();
            crew.agents.tick(now());
            before
                .into_iter()
                .map(|session| {
                    let agent = crew.agents.get(&session);
                    let working = agent.is_some_and(|agent| agent.state.is_working());
                    (session, agent.is_some(), working)
                })
                .collect()
        });
        for (session, present, working) in resting {
            self.agent_changed(&session, present, working);
        }
        self.refresh_agents();
    }
}

/// What Home and Settings show of the agents.
impl Shell {
    /// The brand and the name of each agent that is connected now.
    pub fn connected_agents(&self) -> Vec<(String, String)> {
        crew(|crew| {
            let list = crew.agents.list().iter();
            list.filter(|agent| agent.state != State::Disconnected)
                .map(|agent| (words::brand_id(agent.brand).to_owned(), agent.name.clone()))
                .collect()
        })
    }

    /// The agent that works in the open file at `path`: its brand, and what it does there.
    pub fn agent_on_file(&self, path: &str) -> Option<(String, String)> {
        let working: Vec<(String, String, String)> = crew(|crew| {
            let list = crew.agents.list().iter();
            list.filter(|agent| is_busy(agent.state))
                .filter_map(|agent| {
                    let seen = crew.seen.get(&agent.session)?;
                    let paused = crew.paused.contains(&agent.session);
                    let line = words::line(agent, &seen.place, paused, seen.at);
                    let brand = words::brand_id(agent.brand).to_owned();
                    Some((seen.document.clone(), brand, line))
                })
                .collect()
        });
        let workspace = self.workspace.borrow();
        working.into_iter().find_map(|(key, brand, line)| {
            let app = workspace.app_of(&workspace.registry.local_document_id(&key)?)?;
            let here = app.try_borrow().ok()?.path.as_deref() == Some(path);
            here.then_some((brand, line))
        })
    }

    /// "14 new layers since you left", and the brand that drew the last of them.
    pub fn agents_news(&self) -> Option<(String, String)> {
        let (session, count) = crew(|crew| {
            let one = crew.unseen.values().max_by_key(|one| one.1)?;
            Some(one.clone())
        })?;
        let brand = crew(|crew| {
            let agent = crew.agents.get(&session)?;
            Some(words::brand_id(agent.brand).to_owned())
        });
        let text = super::language::tr_count(
            "native",
            "agentNews",
            count,
            "1 new layer since you left",
            "{count} new layers since you left",
        );
        Some((text, brand.unwrap_or_default()))
    }

    /// Opens the document of the news and plays back what happened there.
    pub fn play_back_news(&mut self) {
        let session = crew(|crew| {
            let one = crew.unseen.values().max_by_key(|one| one.1)?;
            Some(one.0.clone())
        });
        if let Some(session) = session {
            self.go_to_agents_document(&session);
            self.play_back(&session);
        }
    }
}

/// Whether the agent has work on the canvas to show: it works, waits or left.
fn is_busy(state: State) -> bool {
    state.is_working()
}

/// The document of a tab is gone: its questions end with it, under either of its names.
pub(crate) fn document_closed(key: &str) {
    questions().file_closed(key);
    let shown_as = SHOWN_AS.with(|names| names.borrow_mut().remove(key));
    if let Some(name) = shown_as {
        questions().file_closed(&name);
    }
}

/// Agents know the document `key` as `name`.
pub(crate) fn document_shown_as(key: String, name: &str) {
    SHOWN_AS.with(|names| names.borrow_mut().insert(key, name.to_owned()));
}

/// The commands that only look: they leave a playback on the canvas.
pub(super) fn leaves_playback_alone(id: &str) -> bool {
    id.starts_with("view.zoom")
        || id.starts_with("zoom")
        || id.starts_with("theme")
        || matches!(id, "quit" | "settings")
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with: With = Rc::new(move |act: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            act(&mut shell);
        }
    });
    panel::install(window, &with);
    canvas::install(window, &with);
    question::install(window, &with);
    replay::install(window, &with);
    plug::install(window, &with);
    let shell = shell.borrow();
    shell.load_today();
    shell.load_question_rules();
}

/// Runs something on the window's shell, from a press in the interface.
type With = Rc<dyn Fn(&dyn Fn(&mut Shell))>;
