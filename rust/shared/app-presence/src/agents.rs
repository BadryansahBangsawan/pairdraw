//! Who is connected and what each one does: one entry per MCP session.

use serde_json::Value;

use crate::brand::{Brand, display_name};
use crate::tools::{Work, call_kind};
use crate::{Point, Rect};

/// How long after its last call an agent rests (`MCP_AGENT_IDLE_MS`).
pub const REST_AFTER_MS: f64 = 20_000.0;
/// How long after its last call a silent session is forgotten (`MCP_AGENT_GONE_MS`): a client
/// that crashed says no goodbye.
pub const GONE_AFTER_MS: f64 = 600_000.0;

/// What an agent does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Planning,
    Drawing,
    Writing,
    Reading,
    /// Puts a picture in the document.
    Placing,
    /// Between two calls.
    Thinking,
    /// Its question waits for the person.
    WaitingForAnswer,
    Resting,
    Disconnected,
}

impl State {
    fn of(work: Work) -> State {
        match work {
            Work::Reads => State::Reading,
            Work::Draws => State::Drawing,
            Work::Writes => State::Writing,
            Work::Plans => State::Planning,
            Work::Places => State::Placing,
            Work::Asks => State::WaitingForAnswer,
        }
    }

    /// Whether the agent is on the canvas with a pointer that says what it does.
    pub fn is_working(self) -> bool {
        !matches!(self, State::Resting | State::Disconnected)
    }
}

/// Where an agent works: the page, the layers and where its pointer goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub page: String,
    pub layers: Vec<String>,
    pub pointer: Point,
}

/// Where an agent that touched `layers` (id, page, bounds on the canvas) shows itself: on the
/// page of the first one, at the top left corner of those on that page.
pub fn placement(layers: &[(String, String, Rect)]) -> Option<Place> {
    let (_, page, first) = layers.first()?;
    let mut pointer = Point {
        x: first.x,
        y: first.y,
    };
    let mut ids = Vec::new();
    for (id, on, bounds) in layers {
        if on == page {
            pointer.x = pointer.x.min(bounds.x);
            pointer.y = pointer.y.min(bounds.y);
            ids.push(id.clone());
        }
    }
    Some(Place {
        page: page.clone(),
        layers: ids,
        pointer,
    })
}

/// One agent: an MCP session.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub session: String,
    pub brand: Brand,
    /// Its brand's name or the one its client gives, numbered from the second one on.
    pub name: String,
    pub state: State,
    /// When it got into that state.
    pub since: f64,
    /// The open document its last call was for.
    pub document: Option<String>,
    pub place: Option<Place>,
    /// Its changes to the document so far.
    pub steps_done: usize,
    /// How many it said it will make, when it said so.
    pub steps_planned: Option<usize>,
    base: String,
    number: usize,
    seen: f64,
    calls: Vec<(u64, State)>,
}

/// Everyone who is connected, in the order they came.
#[derive(Default)]
pub struct Agents {
    list: Vec<Agent>,
    next_call: u64,
}

impl Agents {
    pub fn list(&self) -> &[Agent] {
        &self.list
    }

    pub fn get(&self, session: &str) -> Option<&Agent> {
        self.list.iter().find(|agent| agent.session == session)
    }

    /// A client connected. When it is the same client as one that left, it takes that one's name
    /// and place in the list; the answer is the session it takes over.
    pub fn opened(&mut self, session: &str, client: &str, now: f64) -> Option<String> {
        if self.get(session).is_some() {
            return None;
        }
        let base = display_name(client);
        let left = self
            .list
            .iter()
            .position(|agent| agent.state == State::Disconnected && agent.base == base);
        let number = match left {
            Some(at) => self.list[at].number,
            None => (1..)
                .find(|number| {
                    !self
                        .list
                        .iter()
                        .any(|agent| agent.base == base && agent.number == *number)
                })
                .unwrap_or(1),
        };
        let agent = Agent {
            session: session.to_owned(),
            brand: Brand::of(client),
            name: if number > 1 {
                format!("{base} {number}")
            } else {
                base.clone()
            },
            state: State::Resting,
            since: now,
            document: None,
            place: None,
            steps_done: 0,
            steps_planned: None,
            base,
            number,
            seen: now,
            calls: Vec::new(),
        };
        match left {
            Some(at) => Some(std::mem::replace(&mut self.list[at], agent).session),
            None => {
                self.list.push(agent);
                None
            }
        }
    }

    /// A session started a tool call for `document`. The answer names the call for
    /// [`Agents::call_finished`]. A session that was not announced is opened.
    pub fn call_started(
        &mut self,
        session: &str,
        client: &str,
        document: Option<&str>,
        tool: &str,
        args: &Value,
        now: f64,
    ) -> u64 {
        self.opened(session, client, now);
        self.next_call += 1;
        let call = self.next_call;
        if let Some(agent) = self.find(session) {
            let state = call_kind(tool, args).map_or(State::Thinking, |(work, _)| State::of(work));
            agent.calls.push((call, state));
            if let Some(document) = document
                && agent.document.as_deref() != Some(document)
            {
                agent.document = Some(document.to_owned());
                agent.place = None;
            }
            agent.settle(now);
        }
        call
    }

    /// The call ended. `changed` when it changed the document; `place` where it worked, `None`
    /// to stay where it was.
    pub fn call_finished(
        &mut self,
        session: &str,
        call: u64,
        changed: bool,
        place: Option<Place>,
        now: f64,
    ) {
        let Some(agent) = self.find(session) else {
            return;
        };
        let running = agent.calls.len();
        agent.calls.retain(|(id, _)| *id != call);
        if agent.calls.len() == running {
            return;
        }
        if changed {
            agent.steps_done += 1;
        }
        if place.is_some() {
            agent.place = place;
        }
        agent.settle(now);
    }

    /// How many steps the agent is going to make; `None` when it does not say.
    pub fn planned(&mut self, session: &str, steps: Option<usize>) {
        if let Some(agent) = self.find(session) {
            agent.steps_planned = steps;
        }
    }

    /// The client went away. The entry stays, as "left", until it comes back or is forgotten.
    pub fn closed(&mut self, session: &str, now: f64) {
        if let Some(agent) = self.find(session) {
            agent.calls.clear();
            agent.enter(State::Disconnected, now);
            agent.seen = now;
        }
    }

    /// The person put the entry of an agent that left away.
    pub fn forget(&mut self, session: &str) {
        self.list
            .retain(|agent| agent.session != session || agent.state != State::Disconnected);
    }

    /// Lets agents rest and forgets silent ones. Whether anything changed.
    pub fn tick(&mut self, now: f64) -> bool {
        let before = self.list.len();
        self.list
            .retain(|agent| !agent.calls.is_empty() || now - agent.seen < GONE_AFTER_MS);
        let mut changed = self.list.len() != before;
        for agent in &mut self.list {
            if agent.state == State::Thinking
                && agent.calls.is_empty()
                && now - agent.seen >= REST_AFTER_MS
            {
                agent.enter(State::Resting, now);
                changed = true;
            }
        }
        changed
    }

    /// How long until [`Agents::tick`] has something to do; `None` when nothing is due.
    pub fn next_tick(&self, now: f64) -> Option<f64> {
        self.list
            .iter()
            .filter(|agent| agent.calls.is_empty())
            .map(|agent| {
                let after = if agent.state == State::Thinking {
                    REST_AFTER_MS
                } else {
                    GONE_AFTER_MS
                };
                (agent.seen + after - now).max(0.0)
            })
            .reduce(f64::min)
    }

    fn find(&mut self, session: &str) -> Option<&mut Agent> {
        self.list.iter_mut().find(|agent| agent.session == session)
    }
}

impl Agent {
    /// The state its running calls give it: a question that waits comes first, then the call that
    /// started last.
    fn settle(&mut self, now: f64) {
        self.seen = now;
        let asks = self
            .calls
            .iter()
            .any(|(_, state)| *state == State::WaitingForAnswer);
        let state = if asks {
            State::WaitingForAnswer
        } else {
            self.calls
                .last()
                .map_or(State::Thinking, |(_, state)| *state)
        };
        self.enter(state, now);
    }

    fn enter(&mut self, state: State, now: f64) {
        if self.state != state {
            self.state = state;
            self.since = now;
        }
    }
}
