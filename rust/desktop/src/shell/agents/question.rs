//! The question an agent asks, at its layer on the canvas, and the person's answers.

use std::sync::{Arc, OnceLock};

use app_presence::questions::{Choice, DEFAULT_WAIT_MS, OnSilence, Picture, Reply, Rules};
use pairdraw_mcp_server::ask::Questions;
use scene_graph::types::JsString;
use slint::ComponentHandle as _;

use super::{With, crew, update, words};
use crate::shell::Shell;
use crate::shell::language::{fill, native, tr_count};
use crate::{AgentChoiceData, AgentSaidData, AgentsUi, App, MainWindow};

/// The switch "Ask me on the canvas" of Settings.
const ASK_KEY: &str = "pairdraw:agents:ask-on-canvas";
const SILENCE_KEY: &str = "pairdraw:agents:on-silence";
/// The longest side of a choice's picture, for a sharp one at twice the size it is shown.
const PICTURE_SIDE: f64 = 260.0;
/// Between the layer and the card beside it, in the document.
const BESIDE: f64 = 24.0;
const MAX_SAID: usize = 5;

/// The questions of all agents: one desk for the app, which the MCP server fills from its own
/// threads.
pub fn questions() -> Arc<Questions> {
    static DESK: OnceLock<Arc<Questions>> = OnceLock::new();
    Arc::clone(DESK.get_or_init(|| {
        let questions = Questions::new(Rules::default());
        questions.on_change(|| {
            let _ = slint::invoke_from_event_loop(refresh_all);
        });
        questions
    }))
}

/// A question came, ended or got another turn: every window shows it.
fn refresh_all() {
    for window in crate::shell::windows::all() {
        if let Ok(shell) = window.shell.try_borrow() {
            shell.refresh_agents();
        }
    }
}

/// The session whose question is on screen, and its name.
pub(super) fn asking() -> Option<(String, String)> {
    let session = questions().read(|desk, _| desk.front().map(|one| one.session.clone()))?;
    Some((session.clone(), name_of(&session)))
}

fn name_of(session: &str) -> String {
    crew(|crew| crew.agents.get(session).map(|agent| agent.name.clone()))
        .unwrap_or_else(|| native("agentSomeone").to_owned())
}

fn brand_of(session: &str) -> &'static str {
    crew(|crew| {
        crew.agents
            .get(session)
            .map(|agent| words::brand_id(agent.brand))
    })
    .unwrap_or_default()
}

/// The picture of a layer, small.
fn layer_picture(app: &mut App, id: &str) -> Option<slint::Image> {
    let id = JsString::from(id);
    let graph = app.document.graph_mut();
    let page = graph.page_of(&id)?;
    let [_, _, width, height] = graph.get_absolute_bounds(&id);
    let side = width.max(height);
    if side <= 0.0 {
        return None;
    }
    let options = pairdraw_renderer::export::RenderOptions {
        scale: (PICTURE_SIDE / side).clamp(0.01, 4.0),
        format: core_export::raster_format("png")?,
        quality: None,
        trim_transparent: false,
    };
    let png =
        core_export::render_nodes(graph, &page, Some(&id), std::slice::from_ref(&id), &options)
            .ok()??;
    crate::shell::thumbnails::decode(&png).map(slint::Image::from_rgba8)
}

impl Shell {
    pub(super) fn load_question_rules(&self) {
        let workspace = self.workspace.borrow();
        let on = |key: &str| workspace.storage.get(key);
        let rules = Rules {
            enabled: on(ASK_KEY).as_deref() != Some("false"),
            wait_ms: DEFAULT_WAIT_MS,
            on_silence: if on(SILENCE_KEY).as_deref() == Some("stop") {
                OnSilence::Stop
            } else {
                OnSilence::Decide
            },
        };
        let questions = questions();
        if questions.read(|desk, _| desk.rules()) != rules {
            questions.set_rules(rules);
        }
    }

    /// Settings changed what agents may show or ask (`AGENT_TRAILS_KEY`, `ASK_ON_CANVAS_KEY`).
    pub fn agent_settings_changed(&self) {
        self.load_question_rules();
        self.refresh_agents();
    }

    pub(super) fn show_question(&self, window: &MainWindow) {
        let ui = window.global::<AgentsUi>();
        let front = questions().read(|desk, now| {
            let one = desk.front()?;
            let said: Vec<(String, String)> = desk
                .said(one.ask.document.as_deref())
                .map(|said| (said.question.clone(), said.answer.clone()))
                .collect();
            let next = desk.behind().first().map(|one| one.session.clone());
            Some((
                one.clone(),
                now - one.asked_at,
                said,
                next,
                desk.behind().len(),
                desk.rules(),
            ))
        });
        let Some((question, asked, said, next, behind, rules)) = front else {
            if !ui.get_question_id().is_empty() {
                ui.set_question_id("".into());
                ui.set_answering(false);
                self.agents.borrow_mut().pictures = Default::default();
            }
            return;
        };
        let new = ui.get_question_id() != question.id.as_str();
        if new {
            let pictures = self.choice_pictures(&question.ask.choices);
            self.agents.borrow_mut().pictures = (question.id.clone(), pictures);
            ui.set_answering(false);
        }
        let choices = {
            let state = self.agents.borrow();
            let pictures = &state.pictures.1;
            let list = question.ask.choices.iter().enumerate();
            list.map(|(at, choice)| {
                let picture = pictures.get(at).cloned().flatten();
                AgentChoiceData {
                    label: choice.label.as_str().into(),
                    has_picture: picture.is_some(),
                    picture: picture.unwrap_or_default(),
                }
            })
            .collect()
        };
        let place = self.question_place(question.ask.layer.as_deref());
        ui.set_question_placed(place.is_some());
        let (x, y) = place.unwrap_or_default();
        ui.set_question_x(x as f32);
        ui.set_question_y(y as f32);
        ui.set_question(question.ask.question.as_str().into());
        ui.set_question_agent(brand_of(&question.session).into());
        ui.set_question_name(name_of(&question.session).into());
        update(&ui.get_choices(), choices, |rows| ui.set_choices(rows));
        ui.set_asked_for(words::since(asked).into());
        let minutes = ((rules.wait_ms / 60_000.0).round() as usize).max(1);
        ui.set_wait_text(fill(native("questionWait"), &[("count", &minutes.to_string())]).into());
        ui.set_wait_decides(rules.on_silence == OnSilence::Decide);
        let said = said
            .iter()
            .rev()
            .take(MAX_SAID)
            .map(|(question, answer)| AgentSaidData {
                question: question.as_str().into(),
                answer: answer.as_str().into(),
            });
        update(&ui.get_said(), said.collect(), |rows| ui.set_said(rows));
        ui.set_next_agent(next.as_deref().map_or("", brand_of).into());
        let more = next.map(|session| {
            let text = tr_count(
                "native",
                "questionMore",
                behind,
                "1 more from {name}",
                "{count} more, next {name}",
            );
            fill(&text, &[("name", &name_of(&session))])
        });
        ui.set_next_text(more.unwrap_or_default().into());
        // Last, so the card never shows with the words of the one before.
        ui.set_question_id(question.id.as_str().into());
    }

    fn choice_pictures(&self, choices: &[Choice]) -> Vec<Option<slint::Image>> {
        let app = self.app();
        choices
            .iter()
            .map(|choice| match &choice.picture {
                Some(Picture::Svg(svg)) => slint::Image::load_from_svg_data(svg.as_bytes()).ok(),
                Some(Picture::Layer(id)) => {
                    let app = app.as_ref()?;
                    let mut app = app.try_borrow_mut().ok()?;
                    let _measurer = app.render.font_host().map(|host| host.install());
                    layer_picture(&mut app, id)
                }
                None => None,
            })
            .collect()
    }

    /// Beside the layer it is about, when that is on the page in front.
    fn question_place(&self, layer: Option<&str>) -> Option<(f64, f64)> {
        let id = JsString::from(layer?);
        let app = self.app()?;
        let mut app = app.try_borrow_mut().ok()?;
        let page = app.page_id.clone();
        let graph = app.document.graph_mut();
        if graph.page_of(&id)? != page {
            return None;
        }
        let [x, y, width, _] = graph.get_absolute_bounds(&id);
        Some((x + width + BESIDE, y))
    }

    /// "Answer": the question comes into view, its card at the right opens and the field has the
    /// keys.
    pub fn turn_to_question(&mut self) {
        let front = questions().read(|desk, _| {
            let one = desk.front()?;
            Some((one.session.clone(), one.ask.layer.clone()))
        });
        let Some((session, layer)) = front else {
            return;
        };
        self.go_to_agents_document(&session);
        if let Some(layer) = layer {
            self.bring_layer_into_view(&layer);
        }
        self.refresh_agents();
        let Some(window) = self.window() else { return };
        let ui = window.global::<AgentsUi>();
        ui.set_answering(true);
        ui.set_answer_focus(ui.get_answer_focus() + 1);
    }

    fn bring_layer_into_view(&mut self, layer: &str) {
        let id = JsString::from(layer);
        let moved = self.with_app(|app| {
            let page = app.document.graph().page_of(&id)?;
            if page == app.page_id {
                return None;
            }
            app.switch_page(&page).ok()
        });
        if moved.flatten().is_some() {
            self.after_panel_edit();
        }
    }

    fn reply(&mut self, reply: Reply) {
        let id = questions().read(|desk, _| desk.front().map(|one| one.id.clone()));
        if let Some(id) = id {
            questions().answer(&id, reply);
        }
        self.refresh_agents();
    }

    /// The person answers the question on screen with one of its choices, from 0.
    pub fn choose_answer(&mut self, choice: usize) {
        self.reply(Reply::Choice(choice));
    }

    fn choose_silence(&mut self, decides: bool) {
        let kept = if decides { "decide" } else { "stop" };
        self.workspace.borrow_mut().storage.set(SILENCE_KEY, kept);
        self.load_question_rules();
        self.refresh_agents();
    }
}

pub(super) fn install(window: &MainWindow, with: &With) {
    let ui = window.global::<AgentsUi>();
    let run = with.clone();
    ui.on_turn_to_question(move || run(&|shell| shell.turn_to_question()));
    let run = with.clone();
    ui.on_answer(move |at| {
        if let Ok(at) = usize::try_from(at) {
            run(&|shell| shell.choose_answer(at));
        }
    });
    let run = with.clone();
    ui.on_answer_text(move |text| run(&|shell| shell.reply(Reply::Text(text.to_string()))));
    let run = with.clone();
    ui.on_let_it_decide(move || run(&|shell| shell.reply(Reply::YouDecide)));
    let run = with.clone();
    ui.on_close_question(move || run(&|shell| shell.reply(Reply::Close)));
    let run = with.clone();
    ui.on_choose_wait(move |decides| run(&|shell| shell.choose_silence(decides)));
}
