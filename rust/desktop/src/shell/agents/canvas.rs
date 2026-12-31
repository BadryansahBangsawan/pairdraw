//! Agents on the canvas: their pointers and trails, the layers they work at, the mark at the edge
//! for one out of view, and following one.

use app_presence::agents::State;
use app_presence::follow::{View, edge_arrow, view_showing};
use app_presence::stage::{Drawn, Scene, Target, Wake};
use app_presence::{Point, Rect};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};
use slint::ComponentHandle as _;

use super::{With, crew, is_busy, now, update, words};
use crate::shell::Shell;
use crate::{AgentEdgeData, AgentMarkData, AgentOutlineData, AgentsUi, App, MainWindow};

/// More outlines than this say nothing.
const MAX_OUTLINES: usize = 12;
/// The mark at the edge stands this far inside the free canvas.
const EDGE_INSET: f64 = 34.0;
/// The switch "Agent trails on the canvas" of Settings.
const TRAILS_KEY: &str = "pairdraw:agents:trails";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Outline {
    bounds: Rect,
    radius: f64,
}

/// Where a session works in a document.
#[derive(Clone, Debug)]
pub(super) struct Spot {
    session: String,
    page: JsString,
    /// Where its pointer goes: the lower right corner of the layer it finished.
    at: Point,
    from: Option<Point>,
    outlines: Vec<Outline>,
    /// Its pointer is still on the way: the layers are dashed until it arrives.
    heading: bool,
    /// The frame it works in.
    place: String,
}

fn number(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

fn name_of(node: &SceneNode) -> String {
    node.name
        .value()
        .map(ToString::to_string)
        .unwrap_or_default()
}

fn is_page(node: &SceneNode) -> bool {
    node.type_
        .value()
        .is_some_and(|kind| matches!(kind.as_str(), "CANVAS" | "DOCUMENT"))
}

/// The outermost frame a layer is in, itself when it is one.
fn frame_name(graph: &Graph, id: &JsString) -> String {
    let mut name = String::new();
    let mut at = graph.node(id);
    while let Some(node) = at.filter(|node| !is_page(node)) {
        name = name_of(node);
        at = node
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|parent| graph.node(parent));
    }
    name
}

/// Where a session that worked on `layers` stands; `None` when none of them is in the document.
pub(super) fn spot(graph: &mut Graph, session: &str, layers: &[JsString]) -> Option<Spot> {
    let first = layers
        .iter()
        .find(|id| graph.node(id).is_some_and(|node| !is_page(node)))?
        .clone();
    let page = graph.page_of(&first)?;
    let mut outlines = Vec::new();
    for id in layers {
        if outlines.len() == MAX_OUTLINES {
            break;
        }
        if graph.node(id).is_none_or(is_page) || graph.page_of(id).as_ref() != Some(&page) {
            continue;
        }
        let [x, y, width, height] = graph.get_absolute_bounds(id);
        let radius = graph
            .node(id)
            .map_or(0.0, |node| number(&node.corner_radius));
        outlines.push(Outline {
            bounds: Rect {
                x,
                y,
                width,
                height,
            },
            radius,
        });
    }
    let last = outlines.last()?.bounds;
    Some(Spot {
        session: session.to_owned(),
        page,
        at: Point {
            x: last.x + last.width,
            y: last.y + last.height,
        },
        from: None,
        outlines,
        heading: false,
        place: frame_name(graph, &first),
    })
}

impl super::DocAgents {
    /// A session went on to `spot`; the answer is the frame it is in. A call that touched nothing
    /// leaves it where it was.
    pub(super) fn goes_to(&mut self, spot: Option<Spot>, animate: bool) -> Option<String> {
        let mut spot = spot?;
        let before = self
            .spots
            .iter()
            .position(|one| one.session == spot.session)
            .map(|at| self.spots.remove(at));
        if let Some(before) = before.filter(|before| before.page == spot.page) {
            spot.from = if before.at == spot.at {
                before.from
            } else {
                Some(before.at)
            };
            spot.heading = animate && before.at != spot.at;
        }
        let place = spot.place.clone();
        self.spots.push(spot);
        Some(place)
    }

    pub(super) fn clear_spots(&mut self) {
        self.spots.clear();
    }

    /// The one pointer of a playback goes on from where the step before left it.
    pub(super) fn set_spot(&mut self, spot: Option<Spot>, animate: bool) {
        match spot {
            Some(spot) => {
                self.spots.retain(|one| one.session == spot.session);
                self.goes_to(Some(spot), animate);
            }
            None => self.spots.clear(),
        }
    }
}

fn view_of(app: &App) -> View {
    View {
        pan: Point {
            x: app.viewport.pan_x,
            y: app.viewport.pan_y,
        },
        zoom: app.viewport.zoom,
    }
}

impl Shell {
    /// What the panels leave free of the pane in front, in its own pixels.
    fn free_area(&self, app: &App) -> Rect {
        let taken = self.visible_insets(app);
        Rect {
            x: taken.left,
            y: taken.top,
            width: (app.viewport.width - taken.left - taken.right).max(1.0),
            height: (app.viewport.height - taken.top - taken.bottom).max(1.0),
        }
    }

    fn shows_trails(&self) -> bool {
        self.workspace.borrow().storage.get(TRAILS_KEY).as_deref() != Some("false")
    }

    /// The pointers, trails and outlines of the page in front, from where each glide is now.
    pub(super) fn show_marks(&self, window: &MainWindow) {
        let ui = window.global::<AgentsUi>();
        let Some(app) = self.app() else {
            update(&ui.get_marks(), Vec::new(), |rows| ui.set_marks(rows));
            update(&ui.get_outlines(), Vec::new(), |rows| ui.set_outlines(rows));
            update(&ui.get_edges(), Vec::new(), |rows| ui.set_edges(rows));
            return;
        };
        let Ok(mut app) = app.try_borrow_mut() else {
            return;
        };
        let page = app.page_id.clone();
        let zoom = app.viewport.zoom;
        let agents = &mut app.agents;
        // Only sessions that are still known have a pointer.
        crew(|crew| {
            agents
                .spots
                .retain(|spot| crew.agents.get(&spot.session).is_some());
        });
        let targets = agents
            .spots
            .iter()
            .filter(|spot| spot.page == page)
            .map(|spot| Target {
                id: spot.session.clone(),
                word: String::new(),
                at: spot.at,
            })
            .collect();
        let drawn = agents.stage.show(targets, self.agents_scene(zoom));
        drop(app);
        self.draw_marks(window, &drawn);
        self.plan_agent_frame();
        self.show_edges(window);
    }

    fn agents_scene(&self, zoom: f64) -> Scene {
        Scene {
            now: now(),
            animate: self.animates(),
            floats: false,
            visible: true,
            zoom,
        }
    }

    fn draw_marks(&self, window: &MainWindow, drawn: &Drawn) {
        let Some(app) = self.app() else { return };
        let Ok(mut app) = app.try_borrow_mut() else {
            return;
        };
        let trails = self.shows_trails();
        let replays = app.replay.is_some();
        let page = app.page_id.clone();
        let arrived = app.agents.stage.wake() != Some(Wake::Frame);
        let mut marks = Vec::new();
        let mut outlines = Vec::new();
        for spot in &mut app.agents.spots {
            if spot.page != page {
                continue;
            }
            if arrived {
                spot.heading = false;
            }
            let Some((agent, paused)) = crew(|crew| {
                let agent = crew.agents.get(&spot.session)?.clone();
                Some((agent, crew.paused.contains(&spot.session)))
            }) else {
                continue;
            };
            let at = drawn
                .cursors
                .iter()
                .find(|cursor| cursor.id == spot.session)
                .map_or(spot.at, |cursor| cursor.at);
            let lost = agent.state == State::Disconnected;
            let resting = !replays && (agent.state == State::Resting || paused);
            let brand = words::brand_id(agent.brand);
            let trail = spot.from.filter(|_| trails && !resting);
            marks.push(AgentMarkData {
                session: spot.session.as_str().into(),
                agent: brand.into(),
                name: agent.name.as_str().into(),
                work: if replays {
                    ""
                } else {
                    words::work(agent.state)
                }
                .into(),
                thinking: !replays && agent.state == State::Thinking && !paused,
                resting,
                lost,
                x: at.x as f32,
                y: at.y as f32,
                trail: trail.is_some(),
                from_x: trail.map_or(0.0, |from| from.x as f32),
                from_y: trail.map_or(0.0, |from| from.y as f32),
            });
            if resting || !trails {
                continue;
            }
            let writing = agent.state == State::Writing && !replays;
            outlines.extend(spot.outlines.iter().map(|outline| AgentOutlineData {
                agent: brand.into(),
                x: outline.bounds.x as f32,
                y: outline.bounds.y as f32,
                width: outline.bounds.width as f32,
                height: outline.bounds.height as f32,
                radius: outline.radius as f32,
                planned: spot.heading || lost,
                writing,
                lost,
            }));
        }
        let ui = window.global::<AgentsUi>();
        update(&ui.get_marks(), marks, |rows| ui.set_marks(rows));
        update(&ui.get_outlines(), outlines, |rows| ui.set_outlines(rows));
    }

    /// Agents that work on this page, out of view.
    fn show_edges(&self, window: &MainWindow) {
        let ui = window.global::<AgentsUi>();
        let mut edges = Vec::new();
        if let Some(app) = self.app()
            && let Ok(app) = app.try_borrow()
            && !app.agents.spots.is_empty()
            && app.replay.is_none()
        {
            let area = self.free_area(&app);
            let view = view_of(&app);
            let canvas = app.active_canvas();
            for spot in &app.agents.spots {
                if spot.page != app.page_id {
                    continue;
                }
                let Some(arrow) = edge_arrow(spot.at, view, area, EDGE_INSET) else {
                    continue;
                };
                let Some(agent) = crew(|crew| crew.agents.get(&spot.session).cloned())
                    .filter(|agent| is_busy(agent.state))
                else {
                    continue;
                };
                edges.push(AgentEdgeData {
                    session: spot.session.as_str().into(),
                    agent: words::brand_id(agent.brand).into(),
                    name: agent.name.as_str().into(),
                    place: spot.place.as_str().into(),
                    x: window.get_canvas_x() + (canvas.x + arrow.at.x) as f32,
                    y: window.get_canvas_y() + (canvas.y + arrow.at.y) as f32,
                    angle: arrow.angle.to_degrees() as f32,
                });
            }
        }
        update(&ui.get_edges(), edges, |rows| ui.set_edges(rows));
    }

    /// The next frame of a glide. Nothing moves while a person drags: it goes on afterwards, and
    /// the time in between is not made up for.
    fn plan_agent_frame(&self) {
        let Some(app) = self.app() else { return };
        let Ok(app) = app.try_borrow() else { return };
        let state = self.agents.borrow();
        if app.agents.stage.wake() != Some(Wake::Frame) {
            state.frames.stop();
            return;
        }
        let wait = if app.input.dragging() { 120 } else { 16 };
        let weak = self.self_ref.clone();
        state.frames.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(wait),
            move || {
                if let Some(shell) = weak.upgrade()
                    && let Ok(shell) = shell.try_borrow()
                {
                    shell.agents_frame();
                }
            },
        );
    }

    /// One frame of the pointers' glides.
    pub fn agents_frame(&self) {
        let Some(window) = self.window() else { return };
        let Some(app) = self.app() else { return };
        let drawn = {
            let Ok(mut app) = app.try_borrow_mut() else {
                return;
            };
            if app.input.dragging() {
                None
            } else {
                let scene = self.agents_scene(app.viewport.zoom);
                Some(app.agents.stage.step(scene))
            }
        };
        if let Some(drawn) = drawn {
            self.draw_marks(&window, &drawn);
        }
        self.plan_agent_frame();
    }

    // --- Following ------------------------------------------------------------------------------

    /// The view goes after the followed agent when `session` is the one.
    pub(super) fn follow_agent(&mut self, session: &str) {
        let followed = self
            .with_app(|app| app.agents.follow.session() == Some(session) && app.replay.is_none())
            .unwrap_or(false);
        if followed {
            self.show_agent(session);
        }
    }

    /// Brings an agent of the document in front into the middle of the free canvas.
    fn show_agent(&mut self, session: &str) {
        let Some(app) = self.app() else { return };
        let glides = {
            let Ok(mut app) = app.try_borrow_mut() else {
                return;
            };
            let Some(spot) = app
                .agents
                .spots
                .iter()
                .find(|spot| spot.session == session)
                .cloned()
            else {
                return;
            };
            if spot.page != app.page_id && app.switch_page(&spot.page).is_err() {
                return;
            }
            let area = self.free_area(&app);
            let target = view_showing(spot.at, view_of(&app), area);
            let page = app.page_id.clone();
            app.agents.follow.moved_view(&page.spelled(), target);
            app.sync_view();
            app.editor.set_viewport_motion(self.animates());
            app.editor.animate_viewport(|editor| {
                editor.view.place.pan_x = target.pan.x;
                editor.view.place.pan_y = target.pan.y;
            });
            app.pull_editor_view();
            app.editor.set_viewport_motion(true);
            app.editor.is_viewport_tweening()
        };
        if glides {
            self.schedule_viewport_tween();
        }
        (self.redraw)();
        self.refresh_panes();
    }

    /// Follows an agent of the document in front.
    pub fn follow_session(&mut self, session: &str) {
        self.go_to_agents_document(session);
        let working = crew(|crew| {
            crew.agents
                .get(session)
                .is_some_and(|agent| is_busy(agent.state))
        });
        self.with_app(|app| {
            let (page, view) = (app.page_id.spelled(), view_of(app));
            app.agents.follow.start(session, working, &page, view);
        });
        self.agents.borrow_mut().chosen = session.to_owned();
        self.show_agent(session);
        self.refresh_agents();
    }

    /// Stops following and gives the view back as it was.
    pub fn stop_following(&mut self) {
        let back = self
            .with_app(|app| app.agents.follow.stop())
            .unwrap_or_default();
        self.go_back_to(back);
        self.refresh_agents();
    }

    fn go_back_to(&mut self, back: Option<View>) {
        let Some(back) = back else { return };
        let animate = self.animates();
        let glides = self
            .with_app(|app| {
                app.sync_view();
                app.editor.set_viewport_motion(animate);
                app.editor.animate_viewport(|editor| {
                    editor.view.place.pan_x = back.pan.x;
                    editor.view.place.pan_y = back.pan.y;
                    editor.view.place.zoom = back.zoom;
                });
                app.pull_editor_view();
                app.editor.set_viewport_motion(true);
                app.editor.is_viewport_tweening()
            })
            .unwrap_or(false);
        if glides {
            self.schedule_viewport_tween();
        }
        (self.redraw)();
        self.refresh_panes();
    }

    /// An agent rests or is gone: following it may end.
    pub(super) fn agent_changed(&mut self, session: &str, present: bool, working: bool) {
        let back = self
            .with_app(|app| app.agents.follow.agent_changed(session, present, working))
            .unwrap_or_default();
        self.go_back_to(back);
    }

    /// The view of the canvas is another one now: a move following did not make ends it, and the
    /// marks at the edge go along. Costs nothing without agents.
    pub(in crate::shell) fn agents_follow_camera(&self, window: &MainWindow) {
        let ended = {
            let Some(app) = self.app() else { return };
            let Ok(mut app) = app.try_borrow_mut() else {
                return;
            };
            if app.agents.spots.is_empty() {
                return;
            }
            let glides = app.editor.is_viewport_tweening();
            let (page, view) = (app.page_id.spelled(), view_of(&app));
            !glides && app.agents.follow.view_changed(&page, view)
        };
        self.show_edges(window);
        if ended {
            self.refresh_agents();
        }
    }

    /// Whom the view of the document in front follows.
    pub(in crate::shell) fn followed(&self) -> Option<String> {
        let app = self.app()?;
        let app = app.try_borrow().ok()?;
        app.agents.follow.session().map(ToOwned::to_owned)
    }

    /// Brings the document an agent works in to the front, when this window has it.
    pub(super) fn go_to_agents_document(&mut self, session: &str) {
        let key = crew(|crew| crew.seen.get(session).map(|seen| seen.document.clone()));
        let Some(key) = key.filter(|key| !key.is_empty() && *key != self.front_key()) else {
            return;
        };
        let tab = self.workspace.borrow().registry.local_document_id(&key);
        if let Some(tab) = tab {
            self.workspace.borrow_mut().switch_tab(&tab);
            self.after_tab_change();
        }
    }

    /// Flies to where an agent works.
    pub fn fly_to_agent(&mut self, session: &str) {
        self.go_to_agents_document(session);
        self.show_agent(session);
        self.agents.borrow_mut().chosen = session.to_owned();
        self.refresh_agents();
    }
}

pub(super) fn install(window: &MainWindow, with: &With) {
    let ui = window.global::<AgentsUi>();
    let run = with.clone();
    ui.on_follow(move |session| run(&|shell| shell.follow_session(&session)));
    let run = with.clone();
    ui.on_stop_following(move || run(&|shell| shell.stop_following()));
    let run = with.clone();
    ui.on_fly_to(move |session| run(&|shell| shell.fly_to_agent(&session)));
}

/// The lower left corner of the outermost frame around a layer.
pub(super) fn frame_corner(graph: &mut Graph, layer: &JsString) -> Option<(f64, f64)> {
    let mut top = layer.clone();
    loop {
        let node = graph.node(&top).filter(|node| !is_page(node))?;
        let Some(parent) = node.parent_id.value().cloned().flatten() else {
            break;
        };
        if graph.node(&parent).is_none_or(is_page) {
            break;
        }
        top = parent;
    }
    let [x, y, _, height] = graph.get_absolute_bounds(&top);
    Some((x, y + height))
}
