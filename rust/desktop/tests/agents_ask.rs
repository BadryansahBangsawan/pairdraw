//! `ask_person` in a real window: the card at the layer, the answers, the line behind it and what
//! ends a question. Alone in its file: the questions are one desk for the whole process.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::shell::agents::{forget_everyone, questions};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    AgentsUi, MainWindow, headless_shell, headless_window, open_headless_session,
};
use pairdraw_mcp_server::ask::{QuestionHost, Questions};
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest, ToolHost};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, Model as _};
use tokio::sync::oneshot;
use ui_theme::theme::AppTheme;

/// The server's side: the questions of the app, and no tools.
struct Asked;

impl ToolHost for Asked {
    fn dispatch(&self, _: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        let _ = reply.send(ToolCallReply::ok(json!({})));
    }

    fn questions(&self) -> Option<Arc<Questions>> {
        Some(questions())
    }
}

fn request(command: &str, args: Value) -> ToolCallRequest {
    ToolCallRequest {
        command: command.to_owned(),
        args,
        cancelled: Arc::new(AtomicBool::new(false)),
    }
}

struct Server {
    runtime: tokio::runtime::Runtime,
    host: QuestionHost,
}

impl Server {
    fn send(&self, command: &str, args: Value) -> ToolCallReply {
        self.runtime.block_on(async {
            let (sender, reply) = oneshot::channel();
            self.host.dispatch(request(command, args), sender);
            reply.await.expect("a reply")
        })
    }

    fn asks(&self, session: &str, ask: Value) -> String {
        let reply = self.send(
            "ask_open",
            json!({ "agent": { "session": session }, "ask": ask }),
        );
        assert!(reply.ok, "{:?}", reply.error);
        shows();
        reply.result.expect("a result")["question_id"]
            .as_str()
            .expect("an id")
            .to_owned()
    }

    fn reads(&self, session: &str, id: &str) -> Value {
        let args =
            json!({ "agent": { "session": session }, "question_id": id, "ms": 0, "last": true });
        self.send("ask_wait", args).result.expect("an answer")
    }
}

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn ui<T>(look: impl FnOnce(AgentsUi<'_>) -> T) -> T {
    look(window().global::<AgentsUi>())
}

/// The event the desk sends to the window's thread.
fn shows() {
    headless_shell().expect("shell").borrow().refresh_agents();
}

#[test]
fn a_question_is_asked_at_its_layer_and_each_answer_reaches_the_agent() {
    forget_everyone();
    open_headless_session(None, 1440.0, 900.0, AppTheme::Light, LocalStorage::memory())
        .expect("open");
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow_mut().dispatch("new"));
    let mut bridge = DesktopMcpBridge::default();
    let mut desk = |command: &str, args: Value| {
        bridge.handle_request(&mut shell.borrow_mut(), request(command, args))
    };
    desk(
        "agent_session_opened",
        json!({ "session": "a", "kind": "mcp", "client": "claude-code" }),
    );
    desk(
        "agent_session_opened",
        json!({ "session": "b", "kind": "mcp", "client": "gemini-cli-mcp-client" }),
    );
    let drawn = desk(
        "tool",
        json!({
            "name": "render",
            "args": { "jsx": "<Frame name=\"Total\" w={200} h={100} bg=\"#1F3D2E\" />", "x": 300, "y": 200 },
            "agent": { "session": "a", "kind": "mcp", "client": "claude-code" }
        }),
    );
    let layer = drawn.result.expect("a result")["id"]
        .as_str()
        .expect("an id")
        .to_owned();

    let server = Server {
        runtime: tokio::runtime::Runtime::new().expect("a runtime"),
        host: QuestionHost::new(Arc::new(Asked)),
    };
    let first = server.asks(
        "a",
        json!({
            "question": "How should <b>the total</b> look?",
            "id": layer,
            "choices": [
                { "label": "One line", "svg": "<svg viewBox=\"0 0 4 4\"><rect width=\"4\" height=\"4\" fill=\"#fff\"/></svg>" },
                { "label": "As it is", "layer_id": layer },
                { "label": "None" }
            ]
        }),
    );
    let second = server.asks(
        "b",
        json!({ "question": "And the colour?", "choices": [{ "label": "Red" }, { "label": "Blue" }] }),
    );
    ui(|ui| {
        // The words are shown as they came, never read as markup.
        assert_eq!(ui.get_question(), "How should <b>the total</b> look?");
        assert_eq!(
            (
                ui.get_question_agent().as_str(),
                ui.get_question_name().as_str()
            ),
            ("claude", "Claude Code")
        );
        let choices: Vec<(String, bool)> = ui
            .get_choices()
            .iter()
            .map(|one| (one.label.to_string(), one.has_picture))
            .collect();
        assert_eq!(
            choices,
            [
                ("One line".to_owned(), true),
                ("As it is".to_owned(), true),
                ("None".to_owned(), false)
            ]
        );
        assert!(ui.get_question_placed());
        assert_eq!((ui.get_question_x(), ui.get_question_y()), (524.0, 200.0));
        assert_eq!(ui.get_next_text(), "1 more from Gemini");
        assert_eq!(
            (ui.get_island().as_str(), ui.get_island_title().as_str()),
            ("wait", "Claude Code is waiting")
        );
        ui.invoke_turn_to_question();
        assert!(ui.get_answering());
        // The card, the pointer and the canvas share one camera.
        let app = pairdraw_desktop::headless_app().expect("app");
        let view = app.borrow().viewport;
        let frame = window().global::<pairdraw_desktop::Frame>().get_pan_x();
        assert_eq!(f64::from(frame), view.pan_x);
        if let Ok(folder) = std::env::var("AGENT_SHOTS") {
            let png = pairdraw_desktop::snapshot_headless_with_overlays(1.0).expect("a picture");
            std::fs::write(format!("{folder}/question.png"), png).expect("is written");
        }
        ui.invoke_answer(0);
        assert_eq!(ui.get_question(), "And the colour?");
        assert!(!ui.get_answering(), "the next one does not take the keys");
        assert!(!ui.get_question_placed());
        ui.invoke_answer_text("Green".into());
        assert_eq!(
            (ui.get_question_id().as_str(), ui.get_island().as_str()),
            ("", "work")
        );
    });
    assert_eq!(server.reads("a", &first)["label"], "One line");
    assert_eq!(server.reads("b", &second)["text"], "Green");

    // "It stops" is kept, and tells the agent so.
    ui(|ui| ui.invoke_choose_wait(false));
    assert!(!ui(|ui| ui.get_wait_decides()) || ui(|ui| ui.get_question_id()).is_empty());
    let storage = |key: &str| shell.borrow().workspace.borrow().storage.get(key);
    assert_eq!(
        storage("pairdraw:agents:on-silence").as_deref(),
        Some("stop")
    );

    // The document of the question closes.
    let third = server.asks(
        "a",
        json!({ "question": "Still there?", "choices": [{ "label": "Yes" }, { "label": "No" }] }),
    );
    let said: Vec<String> = ui(|ui| {
        ui.get_said()
            .iter()
            .map(|one| one.answer.to_string())
            .collect()
    });
    assert_eq!(said, ["One line"], "what was answered about this document");
    let tab = shell
        .borrow()
        .workspace
        .borrow()
        .registry
        .active_tab_id()
        .to_owned();
    shell.borrow().workspace.borrow_mut().remove_tab(&tab);
    assert_eq!(server.reads("a", &third)["answer"], "file_closed");

    // Switched off in Settings.
    shell
        .borrow()
        .workspace
        .borrow_mut()
        .storage
        .set("pairdraw:agents:ask-on-canvas", "false");
    shell.borrow().agent_settings_changed();
    let refused = server.asks(
        "b",
        json!({ "question": "Hello?", "choices": [{ "label": "Yes" }, { "label": "No" }] }),
    );
    assert_eq!(server.reads("b", &refused)["answer"], "switched_off");
}
