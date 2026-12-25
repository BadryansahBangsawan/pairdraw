//! Playback: the document as it was after each step of an agent, on a copy the canvas draws in
//! place of the open one. Going back there is one undo step.

use std::time::Duration;

use app_agent_steps::{Moment, Playback, back_to};
use scene_graph::scene::Graph;
use scene_graph::scene::reading_copy::ReadingCopy;
use slint::ComponentHandle as _;

use super::{With, canvas, crew, update, words};
use crate::render::CanvasRender;
use crate::shell::language::native;
use crate::shell::{Shell, ToastTone};
use crate::{AgentNodeData, AgentStepData, AgentsUi, App, MainWindow};

/// The nodes the curve of the bar has room for.
const MAX_NODES: usize = 7;
/// How long a step stays on screen at the plain speed.
const STEP_MS: f64 = 1400.0;

/// The steps of one agent, played back over the document in front.
pub struct Replay {
    playback: Playback,
    render: CanvasRender,
    session: String,
    steps: Vec<u64>,
    at: usize,
    playing: bool,
    speed: i32,
    now: bool,
}

impl Replay {
    /// What the canvas draws while it plays.
    pub fn picture(&mut self) -> (&Graph, &mut CanvasRender) {
        (self.playback.graph(), &mut self.render)
    }
}

/// The steps the curve shows: all of them, or some at even distances with the one on screen.
fn nodes(count: usize, at: usize) -> Vec<usize> {
    if count <= MAX_NODES {
        return (0..count).collect();
    }
    let mut shown: Vec<usize> = (0..MAX_NODES)
        .map(|node| node * (count - 1) / (MAX_NODES - 1))
        .collect();
    if !shown.contains(&at) {
        // The nearest one gives way, never the first or the last.
        let near = (1..MAX_NODES - 1).min_by_key(|node| shown[*node].abs_diff(at));
        if let Some(near) = near {
            shown[near] = at;
        }
    }
    shown.sort_unstable();
    shown
}

impl Shell {
    /// Plays back what a session did in the document in front, from its first step.
    pub fn play_back(&mut self, session: &str) {
        let opened = self.with_app(|app| {
            let App {
                agents,
                document,
                page_id,
                ..
            } = &mut *app;
            let steps: Vec<u64> = agents
                .log
                .steps()
                .filter(|step| step.session == session)
                .map(|step| step.id)
                .collect();
            if steps.is_empty() {
                return Ok(false);
            }
            let graph = document.graph();
            let mut copy = ReadingCopy::start(graph);
            while !copy.take(graph, Duration::from_millis(50)) {}
            let playback = Playback::open(&mut agents.log, graph, copy);
            let mut render = CanvasRender::new();
            render.prepare(playback.graph(), page_id)?;
            agents.clear_spots();
            app.replay = Some(Box::new(Replay {
                playback,
                render,
                session: session.to_owned(),
                steps,
                at: 0,
                playing: true,
                speed: 1,
                now: false,
            }));
            Ok::<bool, String>(true)
        });
        match opened {
            Some(Ok(true)) => {
                self.choose_panel_view("agents");
                self.replay_show(0);
                self.replay_plays_on();
            }
            Some(Err(error)) => self.toast(&error, ToastTone::Error),
            _ => {}
        }
    }

    pub(super) fn replay_island(&self) -> Option<(String, String)> {
        let app = self.app()?;
        let app = app.try_borrow().ok()?;
        let replay = app.replay.as_ref()?;
        let at = |id: Option<&u64>| Some(words::time(app.agents.log.step(*id?)?.at));
        let (first, last) = (at(replay.steps.first())?, at(replay.steps.last())?);
        let range =
            crate::shell::language::fill(native("replayRange"), &[("from", &first), ("to", &last)]);
        Some((replay.session.clone(), range))
    }

    /// Whether the canvas plays an agent's steps back.
    pub fn replays(&self) -> bool {
        self.app()
            .is_some_and(|app| app.try_borrow().is_ok_and(|app| app.replay.is_some()))
    }

    /// Shows the document after the step at `at` of the list.
    pub fn replay_show(&mut self, at: i32) {
        let animate = self.animates();
        let shown = self.with_app(|app| {
            let App {
                agents,
                replay,
                document,
                page_id,
                dirty,
                ..
            } = &mut *app;
            let replay = replay.as_mut()?;
            let last = replay.steps.len().checked_sub(1)?;
            replay.at = usize::try_from(at).unwrap_or(0).min(last);
            replay.now = false;
            let id = replay.steps[replay.at];
            replay.playback.show(&agents.log, Moment::Step(id))?;
            replay.render.forget_document();
            *dirty = true;
            let step = agents.log.step(id)?;
            let layers: Vec<_> = step
                .layers
                .iter()
                .take(step.subject.count.max(1))
                .cloned()
                .collect();
            let page = step.page.clone();
            let session = replay.session.clone();
            let spot = canvas::spot(replay.playback.graph_mut(), &session, &layers);
            let _ = replay
                .render
                .prepare(replay.playback.graph(), page.as_ref().unwrap_or(page_id));
            agents.set_spot(spot, animate);
            let elsewhere =
                page.filter(|page| page != page_id && document.graph().node(page).is_some());
            Some(elsewhere)
        });
        match shown.flatten() {
            // A step that is not in the log any more: there is nothing left to play.
            None => self.stop_replay(),
            Some(page) => {
                if let Some(page) = page {
                    self.with_app(|app| {
                        let _ = app.switch_page(&page);
                    });
                }
            }
        }
        (self.redraw)();
        self.refresh_replay();
    }

    fn replay_now(&mut self, now: bool) {
        if !now {
            let at = self.with_app(|app| app.replay.as_ref().map(|replay| replay.at));
            if let Some(at) = at.flatten().and_then(|at| i32::try_from(at).ok()) {
                self.replay_show(at);
            }
            return;
        }
        self.with_app(|app| {
            if let Some(replay) = &mut app.replay {
                replay.playing = false;
                replay.now = true;
                replay.playback.show(&app.agents.log, Moment::Now);
                replay.render.forget_document();
                app.dirty = true;
            }
        });
        self.agents.borrow().replay_timer.stop();
        (self.redraw)();
        self.refresh_replay();
    }

    fn replay_toggle(&mut self) {
        let again = self.with_app(|app| {
            let replay = app.replay.as_mut()?;
            replay.playing = !replay.playing;
            // At the end it starts over.
            (replay.playing && replay.at + 1 == replay.steps.len()).then_some(())
        });
        if again.flatten().is_some() {
            self.replay_show(0);
        }
        self.replay_plays_on();
        self.refresh_replay();
    }

    fn replay_speed(&mut self) {
        self.with_app(|app| {
            if let Some(replay) = &mut app.replay {
                replay.speed = if replay.speed >= 4 {
                    1
                } else {
                    replay.speed * 2
                };
            }
        });
        self.replay_plays_on();
        self.refresh_replay();
    }

    /// The next step comes after its time, while it plays.
    fn replay_plays_on(&self) {
        let speed = self.with_app(|app| {
            let replay = app.replay.as_ref()?;
            replay.playing.then_some(replay.speed)
        });
        let state = self.agents.borrow();
        let Some(speed) = speed.flatten() else {
            state.replay_timer.stop();
            return;
        };
        let weak = self.self_ref.clone();
        state.replay_timer.start(
            slint::TimerMode::SingleShot,
            Duration::from_secs_f64(STEP_MS / 1000.0 / f64::from(speed.max(1))),
            move || {
                if let Some(shell) = weak.upgrade()
                    && let Ok(mut shell) = shell.try_borrow_mut()
                {
                    shell.replay_next();
                }
            },
        );
    }

    /// The next step, or the end of it.
    pub fn replay_next(&mut self) {
        let next = self.with_app(|app| {
            let replay = app.replay.as_mut()?;
            if replay.at + 1 >= replay.steps.len() {
                replay.playing = false;
                return None;
            }
            i32::try_from(replay.at + 1).ok()
        });
        match next.flatten() {
            Some(next) => {
                self.replay_show(next);
                self.replay_plays_on();
            }
            None => self.refresh_replay(),
        }
    }

    /// Leaves playback: the open document is on the canvas again, as it was.
    pub fn stop_replay(&mut self) {
        let was = self.with_app(|app| {
            app.agents.clear_spots();
            app.dirty = true;
            app.replay.take().is_some()
        });
        self.agents.borrow().replay_timer.stop();
        if was == Some(true) {
            (self.redraw)();
        }
        self.refresh_replay();
    }

    /// "Back to here": the document becomes what is on screen, as one undo step.
    pub fn replay_back(&mut self) {
        let went = self.with_app(|app| {
            let id = {
                let replay = app.replay.as_ref()?;
                *replay.steps.get(replay.at)?
            };
            let App {
                agents,
                editor,
                document,
                ..
            } = app;
            Some(back_to(
                &mut agents.log,
                editor,
                document.graph_mut(),
                Moment::Step(id),
                native("replayBack"),
            ))
        });
        match went.flatten() {
            Some(Ok(changed)) => {
                self.stop_replay();
                if changed {
                    self.after_panel_edit();
                    self.toast_undo(native("replayWentBack"));
                }
            }
            Some(Err(error)) => self.toast(&error, ToastTone::Error),
            None => {}
        }
        self.refresh_agents();
    }

    fn replay_pan(&mut self, x: f32, y: f32) {
        self.with_app(|app| app.pan(f64::from(x), f64::from(y)));
        (self.redraw)();
        self.refresh_panes();
    }

    fn refresh_replay(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<AgentsUi>();
        let Some(app) = self.app() else { return };
        {
            let Ok(app) = app.try_borrow() else { return };
            let Some(replay) = &app.replay else {
                ui.set_replay(false);
                drop(app);
                self.refresh_agents();
                return;
            };
            let log = &app.agents.log;
            let first = replay.steps.first().and_then(|id| log.step(*id));
            let start = first.map_or(0.0, |step| step.at);
            let rows: Vec<AgentStepData> = replay
                .steps
                .iter()
                .filter_map(|id| log.step(*id))
                .map(|step| AgentStepData {
                    id: step.id.to_string().into(),
                    kind: words::step_kind(step).into(),
                    text: words::step_short(step).into(),
                    detail: words::step(step).into(),
                    time: words::since(step.at - start).into(),
                    ..AgentStepData::default()
                })
                .collect();
            let nodes = nodes(rows.len(), replay.at)
                .into_iter()
                .map(|index| AgentNodeData {
                    index: i32::try_from(index).unwrap_or(0),
                    text: rows
                        .get(index)
                        .map(|row| row.text.clone())
                        .unwrap_or_default(),
                    passed: index < replay.at,
                    now: index == replay.at,
                })
                .collect();
            let last = replay.steps.last().and_then(|id| log.step(*id));
            ui.set_replay_span(words::span(last.map_or(start, |step| step.at) - start).into());
            let brand = crew(|crew| {
                crew.agents
                    .get(&replay.session)
                    .map(|agent| words::brand_id(agent.brand))
            });
            ui.set_replay_agent(brand.unwrap_or_default().into());
            update(&ui.get_replay_steps(), rows, |rows| {
                ui.set_replay_steps(rows)
            });
            update(&ui.get_nodes(), nodes, |rows| ui.set_nodes(rows));
            ui.set_replay_at(i32::try_from(replay.at).unwrap_or(0));
            ui.set_playing(replay.playing);
            ui.set_speed(replay.speed);
            ui.set_shows_now(replay.now);
            ui.set_can_go_back(!replay.now);
            ui.set_replay(true);
        }
        self.place_compare(&ui);
        self.refresh_agents();
    }

    /// "At this step" and "Now" stand under the frame the step is in.
    fn place_compare(&self, ui: &AgentsUi<'_>) {
        let at = self.with_app(|app| {
            let replay = app.replay.as_mut()?;
            let id = *replay.steps.get(replay.at)?;
            let layer = app.agents.log.step(id)?.layers.first()?.clone();
            canvas::frame_corner(replay.playback.graph_mut(), &layer)
        });
        if let Some((x, y)) = at.flatten() {
            ui.set_compare_x(x as f32);
            ui.set_compare_y(y as f32);
        }
    }
}

pub(super) fn install(window: &MainWindow, with: &With) {
    let ui = window.global::<AgentsUi>();
    let run = with.clone();
    ui.on_play_back(move |session| run(&|shell| shell.play_back(&session)));
    let run = with.clone();
    ui.on_replay_show(move |at| {
        run(&|shell| {
            shell.replay_show(at);
            shell.replay_plays_on();
        });
    });
    let run = with.clone();
    ui.on_replay_toggle(move || run(&|shell| shell.replay_toggle()));
    let run = with.clone();
    ui.on_replay_speed(move || run(&|shell| shell.replay_speed()));
    let run = with.clone();
    ui.on_replay_now(move |now| run(&|shell| shell.replay_now(now)));
    let run = with.clone();
    ui.on_replay_back(move || run(&|shell| shell.replay_back()));
    let run = with.clone();
    ui.on_replay_close(move || run(&|shell| shell.stop_replay()));
    let run = with.clone();
    ui.on_replay_pan(move |x, y| run(&|shell| shell.replay_pan(x, y)));
}

#[cfg(test)]
mod tests {
    use super::nodes;

    #[test]
    fn the_curve_shows_every_step_or_an_even_choice_with_the_one_on_screen() {
        assert_eq!(nodes(6, 2), [0, 1, 2, 3, 4, 5]);
        let many = nodes(500, 137);
        assert_eq!(many.len(), 7);
        assert!(many.contains(&137) && many.contains(&0) && many.contains(&499));
        assert!(many.is_sorted());
        for at in [0, 1, 498, 499] {
            assert!(nodes(500, at).contains(&at) && nodes(500, at).contains(&499));
        }
    }
}
