//! The agents' calls on their way to a document. Calls run on the window's thread, one at a time, but none holds it
//! while it waits: a call that lacks something ([`core_editor::later`]) is taken back, and runs again when that is
//! here. The calls of one session keep their order; another session, or `list_documents` of a caller without one, is
//! answered meanwhile.

use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use crate::browser::PAGE_ANSWER;
use core_editor::later::Later;
use pairdraw_mcp_host::IMAGE_ORDER;
use pairdraw_mcp_server::{DISCONNECTED_MESSAGE, ToolCallReply, ToolCallRequest};
use serde_json::Value;
use tokio::sync::oneshot;

use super::{Shell, agents, dialogs, windows};

/// How often waiting calls are looked at. A dialog of the system delivers no events of the app, but its timers fire.
const LOOK_AGAIN: Duration = Duration::from_millis(30);

/// How long a call waits for one thing before it makes do without it; an app call has 20 seconds in all.
const PATIENCE: Duration = Duration::from_secs(15);

/// How long it waits when the person may have to answer first: the system, or with a click in the browser's page.
const PATIENCE_FOR_A_PERSON: Duration = Duration::from_secs(60);

/// How long it waits for an image service. A request ends after 180 seconds by itself and says so, which comes first
/// here. The caller has 120 seconds, and is told then that the edit may still come: what was paid for is placed.
const PATIENCE_FOR_AN_IMAGE: Duration = Duration::from_secs(190);

/// How long it waits for the page of the built-in browser. Every question to a page has an end of its own, the last after
/// 70 seconds, and says what went wrong, which comes first here.
const PATIENCE_FOR_A_PAGE: Duration = Duration::from_secs(75);

/// How often a call runs again; what it lacks shows step by step: its layers, then their icons, then their fonts.
const MOST_RUNS: usize = 6;

/// One call, from its arrival to its answer.
pub(crate) struct Call {
    pub(crate) request: ToolCallRequest,
    pub(crate) later: Later,
    /// What the panel of agents knows of it, once it started.
    pub(crate) running: Option<agents::Running>,
    pub(crate) started: bool,
    /// The document and the page it went to first.
    pub(crate) went_to: Option<(String, String)>,
    /// The file it waits for, as long as that takes: the answer says what is on the disk.
    pub(crate) writes: Option<crate::mcp::Writes>,
    runs: usize,
    since: Instant,
    /// The window it runs in, which stays its window.
    shell: Option<Weak<RefCell<Shell>>>,
    reply: oneshot::Sender<ToolCallReply>,
}

thread_local! {
    static CALLS: RefCell<VecDeque<Call>> = const { RefCell::new(VecDeque::new()) };
    static AT_WORK: Cell<bool> = const { Cell::new(false) };
    static CLOCK: RefCell<slint::Timer> = RefCell::default();
}

/// Whose turn a call waits for; `None` for one that waits for nobody.
fn line(request: &ToolCallRequest) -> Option<String> {
    let args = &request.args;
    let session = args
        .get("agent")
        .and_then(|agent| agent.get("session"))
        .or_else(|| args.get("session"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    (!session.is_empty() || request.command != "list_documents").then(|| session.to_owned())
}

pub(super) fn arrived(request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
    CALLS.with_borrow_mut(|calls| {
        calls.push_back(Call {
            request,
            later: Later::default(),
            running: None,
            started: false,
            went_to: None,
            writes: None,
            runs: 0,
            since: Instant::now(),
            shell: None,
            reply,
        });
    });
}

/// The server stopped: nobody hears the answers.
pub(super) fn forget() {
    CALLS.with_borrow_mut(VecDeque::clear);
}

/// Looks at the calls from here on, until none waits and no dialog is open.
pub(super) fn keep_looking() {
    CLOCK.with_borrow(|clock| {
        if !clock.running() {
            clock.start(slint::TimerMode::Repeated, LOOK_AGAIN, || {
                if dialogs::dialog_open() {
                    crate::web_fonts::deliver();
                }
                super::services::drain_mcp_ui_requests();
                if CALLS.with_borrow(VecDeque::is_empty) && !dialogs::dialog_open() {
                    CLOCK.with_borrow(slint::Timer::stop);
                }
            });
        }
    });
}

/// Runs every call whose turn it is. `owner` runs the server.
pub(super) fn run(owner: &Rc<RefCell<Shell>>) {
    if AT_WORK.replace(true) {
        return;
    }
    let mut waits: HashSet<String> = HashSet::new();
    let mut held = VecDeque::new();
    while let Some(mut call) = CALLS.with_borrow_mut(VecDeque::pop_front) {
        let line = line(&call.request);
        let blocked = line.as_ref().is_some_and(|line| waits.contains(line));
        if blocked || !call.is_ready() {
            waits.extend(line);
            held.push_back(call);
            continue;
        }
        match call.run(owner) {
            Some(reply) => {
                let _ = call.reply.send(reply);
            }
            None => {
                waits.extend(line);
                held.push_back(call);
            }
        }
    }
    let waiting = !held.is_empty();
    CALLS.with_borrow_mut(|calls| *calls = held);
    AT_WORK.set(false);
    if waiting {
        keep_looking();
    }
}

impl Call {
    fn is_ready(&mut self) -> bool {
        if let Some(writes) = &self.writes {
            // While a dialog of the system is open nothing else takes in what was written.
            if let Some(shell) = self.shell.as_ref().and_then(Weak::upgrade)
                && let Ok(mut shell) = shell.try_borrow_mut()
            {
                shell.take_in_saves();
            }
            return self.request.is_cancelled() || writes.is_over();
        }
        if self.request.is_cancelled() || self.later.is_ready() {
            return true;
        }
        let patience = if self.later.is_running(IMAGE_ORDER) {
            PATIENCE_FOR_AN_IMAGE
        } else if self.later.is_running(PAGE_ANSWER) {
            PATIENCE_FOR_A_PAGE
        } else if crate::mcp::asks_for_a_key(&self.request)
            || crate::mcp::asks_for_an_element(&self.request)
        {
            PATIENCE_FOR_A_PERSON
        } else {
            PATIENCE
        };
        let gives_up = self.since.elapsed() > patience;
        if gives_up {
            self.later.give_up();
        }
        gives_up
    }

    /// Its answer, or `None` while it waits.
    fn run(&mut self, owner: &Rc<RefCell<Shell>>) -> Option<ToolCallReply> {
        // The window in front answers for its own documents; without windows nobody does.
        let shell = match self.shell.as_ref().and_then(Weak::upgrade) {
            Some(shell) => shell,
            None => match windows::automation_target() {
                Some(window) => window.shell,
                None if !windows::available() => Rc::clone(owner),
                None => return Some(ToolCallReply::err(DISCONNECTED_MESSAGE)),
            },
        };
        // A timer can fire while the window is at work.
        let mut free = shell.try_borrow_mut().ok()?;
        self.shell = Some(Rc::downgrade(&shell));
        self.runs += 1;
        if self.runs == MOST_RUNS {
            self.later.run_last();
        }
        let mut bridge = std::mem::take(&mut free.services_ui.mcp.bridge);
        let reply = bridge.run_call(&mut free, self);
        free.services_ui.mcp.bridge = bridge;
        if reply.is_none() {
            self.since = Instant::now();
            self.later.start(|| {
                let _ = slint::invoke_from_event_loop(super::services::drain_mcp_ui_requests);
            });
        }
        reply
    }
}
