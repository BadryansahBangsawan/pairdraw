//! The Agents tab and the island: who is there, what each one did, taking steps back, pausing.

use app_agent_steps::{Kept, Step, What, undo_steps};
use app_presence::agents::State;
use slint::ComponentHandle as _;

use super::{With, crew, is_busy, update, words};
use crate::shell::language::{fill, native, tr_count};
use crate::shell::{Shell, ToastTone};
use crate::{AgentRowData, AgentShareData, AgentStepData, AgentsUi, App, MainWindow};

/// Steps the list shows; the oldest are left out of it, never out of the undo of all.
const MAX_ROWS: usize = 300;

/// What the island is about, the more pressing first.
#[derive(Default)]
struct Island {
    kind: &'static str,
    session: String,
    title: String,
    detail: String,
}

impl Shell {
    pub(super) fn show_panel(&self, window: &MainWindow) {
        let ui = window.global::<AgentsUi>();
        let chosen = {
            let mut state = self.agents.borrow_mut();
            if crew(|crew| crew.agents.get(&state.chosen).is_none()) {
                state.chosen.clear();
            }
            state.chosen.clone()
        };
        let key = self.front_key();
        let rows: Vec<AgentRowData> = crew(|crew| {
            let list = crew.agents.list();
            list.iter()
                .map(|agent| {
                    let seen = crew.seen.get(&agent.session).cloned().unwrap_or_default();
                    let paused = crew.paused.contains(&agent.session);
                    AgentRowData {
                        session: agent.session.as_str().into(),
                        agent: words::brand_id(agent.brand).into(),
                        name: agent.name.as_str().into(),
                        place: seen.place.as_str().into(),
                        line: words::line(agent, &seen.place, paused, seen.at).into(),
                        state: words::state(agent, paused).into(),
                        working: is_busy(agent.state) && agent.state != State::WaitingForAnswer,
                        waiting: agent.state == State::WaitingForAnswer,
                        lost: agent.state == State::Disconnected,
                        paused,
                        steps: agent.steps_done > 0 && seen.document == key,
                    }
                })
                .collect()
        });
        ui.set_any_working(rows.iter().any(|row| row.working || row.waiting));
        ui.set_all_paused(
            rows.iter().any(|row| row.working)
                && rows.iter().filter(|row| row.working).all(|row| row.paused),
        );
        let logos = rows
            .iter()
            .filter(|row| !row.lost)
            .take(3)
            .cloned()
            .collect();
        update(&ui.get_logos(), logos, |rows| ui.set_logos(rows));
        update(&ui.get_rows(), rows, |rows| ui.set_rows(rows));
        self.show_steps(&ui, &chosen);
        self.show_today(&ui);
        self.show_lost(&ui);
        self.show_trouble(&ui);
    }

    fn show_steps(&self, ui: &AgentsUi<'_>, chosen: &str) {
        ui.set_chosen(chosen.into());
        let agent = crew(|crew| crew.agents.get(chosen).cloned());
        let Some(agent) = agent else {
            update(&ui.get_steps(), Vec::new(), |rows| ui.set_steps(rows));
            ui.set_undo_all_text("".into());
            return;
        };
        ui.set_chosen_agent(words::brand_id(agent.brand).into());
        ui.set_steps_title(fill(native("agentDid"), &[("name", &agent.name)]).into());
        let mut rows = Vec::new();
        let mut undoable = false;
        let mut ends: Option<(f64, f64)> = None;
        if let Some(app) = self.app()
            && let Ok(app) = app.try_borrow()
        {
            let steps = app.agents.log.steps().rev();
            for step in steps.filter(|step| step.session == chosen) {
                let undone = step.is_undone(&app.editor);
                let can_undo = step.changed && !undone;
                undoable |= can_undo;
                ends = Some((step.at, ends.map_or(step.at, |(_, last)| last)));
                if rows.len() < MAX_ROWS {
                    rows.push(AgentStepData {
                        id: step.id.to_string().into(),
                        kind: words::step_kind(step).into(),
                        text: words::step(step).into(),
                        detail: words::step_detail(step).into(),
                        time: "".into(),
                        can_undo,
                        undone,
                    });
                }
            }
        }
        if is_busy(agent.state) {
            let place = crew(|crew| crew.seen.get(chosen).map(|seen| seen.place.clone()));
            let place = place.unwrap_or_default();
            let detail = if place.is_empty() {
                native("agentNow").to_owned()
            } else {
                format!("{place}, {}", native("agentNow"))
            };
            let paused = crew(|crew| crew.paused.contains(chosen));
            rows.insert(
                0,
                AgentStepData {
                    kind: "now".into(),
                    text: words::state(&agent, paused).into(),
                    detail: detail.into(),
                    ..AgentStepData::default()
                },
            );
        }
        ui.set_steps_span(
            ends.map_or_else(String::new, |(first, last)| words::span(last - first))
                .into(),
        );
        ui.set_undo_all_text(if undoable { native("agentUndoAll") } else { "" }.into());
        update(&ui.get_steps(), rows, |rows| ui.set_steps(rows));
    }

    fn show_today(&self, ui: &AgentsUi<'_>) {
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        let counts = crew(|crew| {
            if crew.today.day == day {
                crew.today.counts.clone()
            } else {
                Vec::new()
            }
        });
        let total: usize = counts.iter().map(|one| one.2).sum();
        let mut from = 0.0;
        let shares = counts
            .into_iter()
            .map(|(agent, name, count)| {
                let share = count as f32 / total.max(1) as f32;
                let data = AgentShareData {
                    agent: agent.into(),
                    name: name.into(),
                    count: i32::try_from(count).unwrap_or(i32::MAX),
                    from,
                    share,
                };
                from += share;
                data
            })
            .collect();
        ui.set_today(i32::try_from(total).unwrap_or(i32::MAX));
        update(&ui.get_shares(), shares, |rows| ui.set_shares(rows));
    }

    /// An agent that dropped out with steps in this document: keep them or undo them.
    fn show_lost(&self, ui: &AgentsUi<'_>) {
        let lost: Vec<String> = crew(|crew| {
            let list = crew.agents.list().iter();
            list.filter(|agent| {
                agent.state == State::Disconnected && !crew.settled.contains(&agent.session)
            })
            .map(|agent| agent.session.clone())
            .collect()
        });
        let found = lost.into_iter().find_map(|session| {
            let count = self.undoable(&session).len();
            (count > 0).then_some((session, count))
        });
        let (session, count) = found.unwrap_or_default();
        ui.set_lost(session.into());
        let (keep, undo) = if count == 1 {
            (native("agentKeepOne"), native("agentUndoIt"))
        } else {
            (native("agentKeep"), native("agentUndoThem"))
        };
        ui.set_keep_text(fill(keep, &[("count", &count.to_string())]).into());
        ui.set_undo_lost_text(undo.into());
    }

    fn show_trouble(&self, ui: &AgentsUi<'_>) {
        let mcp = &self.services_ui.mcp;
        let why = mcp.failure.as_ref().map(|failure| failure.1.clone());
        ui.set_trouble(why.unwrap_or_default().into());
        ui.set_trouble_busy(mcp.restarting);
    }

    /// The steps of a session in the document in front that are still in it.
    fn undoable(&self, session: &str) -> Vec<u64> {
        let Some(app) = self.app() else {
            return Vec::new();
        };
        let Ok(app) = app.try_borrow() else {
            return Vec::new();
        };
        app.agents
            .log
            .steps()
            .filter(|step| step.session == session && step.changed && !step.is_undone(&app.editor))
            .map(|step| step.id)
            .collect()
    }

    pub(super) fn show_island(&self, window: &MainWindow) {
        let ui = window.global::<AgentsUi>();
        let island = self.island();
        let agent = crew(|crew| crew.agents.get(&island.session).cloned());
        ui.set_island(island.kind.into());
        ui.set_island_session(island.session.as_str().into());
        ui.set_island_title(island.title.into());
        ui.set_island_detail(island.detail.into());
        let brand = agent
            .as_ref()
            .map_or("", |agent| words::brand_id(agent.brand));
        ui.set_island_agent(brand.into());
        ui.set_island_paused(crew(|crew| crew.paused.contains(&island.session)));
        let plan = agent.and_then(|agent| Some((agent.steps_done, agent.steps_planned?)));
        let (done, total) = plan.unwrap_or_default();
        ui.set_plan_done(i32::try_from(done).unwrap_or(0));
        ui.set_plan_total(i32::try_from(total).unwrap_or(0));
        let followed = self.followed();
        ui.set_following(followed.is_some());
        let brand = crew(|crew| {
            let agent = crew.agents.get(followed.as_deref()?)?;
            Some(words::brand_id(agent.brand))
        });
        ui.set_followed_agent(brand.unwrap_or_default().into());
    }

    fn island(&self) -> Island {
        if let Some(island) = self.replay_island() {
            return Island {
                kind: "replay",
                session: island.0,
                title: native("replayTitle").to_owned(),
                detail: island.1,
            };
        }
        if let Some((session, name)) = super::question::asking() {
            return Island {
                kind: "wait",
                session,
                title: fill(native("agentIsWaiting"), &[("name", &name)]),
                detail: String::new(),
            };
        }
        if let Some(session) = self.followed()
            && let Some(name) = crew(|crew| crew.agents.get(&session).map(|one| one.name.clone()))
        {
            return Island {
                kind: "follow",
                session,
                title: fill(native("agentFollowing"), &[("name", &name)]),
                detail: native("agentFollowHint").to_owned(),
            };
        }
        let working = crew(|crew| {
            let list = crew.agents.list().iter();
            // The one that called last.
            let agent = list
                .filter(|agent| is_busy(agent.state))
                .max_by(|a, b| {
                    let at = |one: &str| crew.seen.get(one).map_or(0.0, |seen| seen.at);
                    at(&a.session).total_cmp(&at(&b.session))
                })?
                .clone();
            let seen = crew.seen.get(&agent.session).cloned().unwrap_or_default();
            let paused = crew.paused.contains(&agent.session);
            Some((agent, seen, paused))
        });
        if let Some((agent, seen, paused)) = working {
            let last = self.last_step(&agent.session);
            let count = (agent.steps_done > 0).then(|| words::steps(agent.steps_done));
            let detail = if paused {
                native("statePaused").to_owned()
            } else {
                last.into_iter().chain(count).collect::<Vec<_>>().join(", ")
            };
            return Island {
                kind: "work",
                title: words::headline(&agent, &seen.place),
                session: agent.session,
                detail,
            };
        }
        let left = crew(|crew| {
            let list = crew.agents.list().iter();
            list.filter(|agent| {
                agent.state == State::Disconnected
                    && agent.steps_done > 0
                    && !crew.settled.contains(&agent.session)
            })
            .map(|agent| (agent.session.clone(), agent.name.clone()))
            .next_back()
        });
        left.map_or_else(Island::default, |(session, name)| Island {
            kind: "left",
            session,
            title: fill(native("agentLeft"), &[("name", &name)]),
            detail: String::new(),
        })
    }

    fn last_step(&self, session: &str) -> Option<String> {
        let app = self.app()?;
        let app = app.try_borrow().ok()?;
        let mut steps = app.agents.log.steps().rev();
        steps
            .find(|step| step.session == session && step.changed)
            .map(words::step)
    }

    // --- What a person does ---------------------------------------------------------------------

    /// Opens one of the left panel's tabs.
    pub fn show_panel_view(&mut self, view: &str) {
        self.choose_panel_view(view);
    }

    /// Opens the steps of a session, or closes them.
    pub fn choose_agent(&mut self, session: &str) {
        self.agents.borrow_mut().chosen = session.to_owned();
        self.refresh_agents();
    }

    /// Takes steps back; what somebody changed since stays, and is named.
    pub fn undo_agent_steps(&mut self, ids: &[u64]) {
        let undone = self.with_app(|app| {
            let label = {
                let mut chosen = ids.iter().filter_map(|id| app.agents.log.step(*id));
                match (ids.len(), chosen.next()) {
                    (1, Some(step)) => undo_label(step),
                    _ => native("agentUndoAll").to_owned(),
                }
            };
            let App {
                agents,
                editor,
                document,
                ..
            } = app;
            undo_steps(&mut agents.log, editor, document.graph_mut(), ids, &label)
        });
        match undone {
            Some(Ok(undone)) => {
                if undone.changed {
                    self.after_panel_edit();
                }
                if !undone.kept.is_empty() {
                    self.toast(&kept_text(&undone.kept), ToastTone::Default);
                }
            }
            Some(Err(error)) => self.toast(&error, ToastTone::Error),
            None => {}
        }
        self.refresh_agents();
    }

    /// Takes back all a session did in this document.
    pub fn undo_agent(&mut self, session: &str) {
        let ids = self.undoable(session);
        self.undo_agent_steps(&ids);
        crew(|crew| crew.settled.insert(session.to_owned()));
        self.refresh_agents();
    }

    /// The work of an agent that left stays.
    pub fn keep_agents_work(&mut self, session: &str) {
        crew(|crew| crew.settled.insert(session.to_owned()));
        self.refresh_agents();
    }

    /// Pauses an agent, or lets it go on: its calls are refused with the reason meanwhile.
    pub fn pause_agent(&mut self, session: &str) {
        crew(|crew| {
            if !crew.paused.remove(session) {
                crew.paused.insert(session.to_owned());
            }
        });
        self.refresh_agents();
    }

    pub fn pause_all_agents(&mut self) {
        crew(|crew| {
            let working: Vec<String> = crew
                .agents
                .list()
                .iter()
                .filter(|agent| is_busy(agent.state))
                .map(|agent| agent.session.clone())
                .collect();
            if working.iter().all(|session| crew.paused.contains(session)) {
                crew.paused.clear();
            } else {
                crew.paused.extend(working);
            }
        });
        self.refresh_agents();
    }

    fn copy_agents_trouble(&mut self) {
        let detail = self.services_ui.mcp.failure.as_ref();
        let Some(detail) = detail.map(|failure| format!("{}\n{}", failure.1, failure.2)) else {
            return;
        };
        if !crate::shell::copy_to_clipboard(&detail) {
            return;
        }
        let Some(window) = self.window() else { return };
        window.global::<AgentsUi>().set_trouble_copied(true);
        let weak = window.as_weak();
        self.agents.borrow().trouble_copied.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(1500),
            move || {
                if let Some(window) = weak.upgrade() {
                    window.global::<AgentsUi>().set_trouble_copied(false);
                }
            },
        );
    }
}

fn undo_label(step: &Step) -> String {
    fill(native("agentUndoStep"), &[("step", &words::step(step))])
}

/// What stayed, by the names of at most two layers: "Card and Title stayed: they were changed since".
fn kept_text(kept: &[Kept]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for one in kept {
        let name = one.name.trim();
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    let gone = kept.iter().all(|one| one.what == What::Deleted);
    let what = match names.as_slice() {
        [one] => (*one).to_owned(),
        [one, two] => fill(native("andTwo"), &[("a", one), ("b", two)]),
        _ => tr_count(
            "native",
            "agentLayers",
            names.len().max(1),
            "1 layer",
            "{count} layers",
        ),
    };
    let text = if gone {
        native("undoGone")
    } else {
        native("undoKept")
    };
    fill(text, &[("name", &what)])
}

pub(super) fn install(window: &MainWindow, with: &With) {
    let ui = window.global::<AgentsUi>();
    let run = with.clone();
    ui.on_choose(move |session| run(&|shell| shell.choose_agent(&session)));
    let run = with.clone();
    ui.on_undo_step(move |id| {
        if let Ok(id) = id.parse::<u64>() {
            run(&|shell| shell.undo_agent_steps(&[id]));
        }
    });
    let run = with.clone();
    ui.on_undo_all(move |session| run(&|shell| shell.undo_agent(&session)));
    let run = with.clone();
    ui.on_keep(move |session| run(&|shell| shell.keep_agents_work(&session)));
    let run = with.clone();
    ui.on_pause(move |session| run(&|shell| shell.pause_agent(&session)));
    let run = with.clone();
    ui.on_pause_all(move || run(&|shell| shell.pause_all_agents()));
    let run = with.clone();
    ui.on_try_again(move || {
        run(&|shell| {
            shell.mcp_restart_server();
            shell.refresh_agents();
        });
    });
    let run = with.clone();
    ui.on_copy_trouble(move || run(&|shell| shell.copy_agents_trouble()));
}
