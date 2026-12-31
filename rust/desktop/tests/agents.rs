//! Agents on the canvas, through the app's own MCP bridge into a real window: who is there, where
//! they work, following, pausing, taking steps back and playing them back.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::shell::agents::{forget_everyone, set_clock};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    AgentsUi, MainWindow, U4, headless_app, headless_shell, headless_window, open_headless_session,
    scroll_headless,
};
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, Model as _};
use ui_theme::theme::AppTheme;

struct Desk {
    bridge: DesktopMcpBridge,
    now: f64,
}

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn ui<T>(look: impl FnOnce(AgentsUi<'_>) -> T) -> T {
    look(window().global::<AgentsUi>())
}

impl Desk {
    /// A new document in a window, with a clock that stands still until [`Desk::pass`].
    fn open() -> Self {
        forget_everyone();
        set_clock(Some(1000.0));
        open_headless_session(None, 1440.0, 900.0, AppTheme::Light, LocalStorage::memory())
            .expect("open");
        let shell = headless_shell().expect("shell");
        // Whatever the machine of this test asks for.
        shell.borrow().set_less_motion(false);
        assert!(shell.borrow_mut().dispatch("new"));
        window().set_show_actions(true);
        mock_elapsed_time(Duration::from_millis(20));
        Desk {
            bridge: DesktopMcpBridge::default(),
            now: 1000.0,
        }
    }

    fn pass(&mut self, ms: f64) {
        self.now += ms;
        set_clock(Some(self.now));
        mock_elapsed_time(Duration::from_millis(ms as u64));
    }

    fn request(&mut self, command: &str, args: Value) -> ToolCallReply {
        let shell = headless_shell().expect("shell");
        let mut shell = shell.borrow_mut();
        self.bridge.handle_request(
            &mut shell,
            ToolCallRequest {
                command: command.to_owned(),
                args,
                cancelled: Arc::new(AtomicBool::new(false)),
            },
        )
    }

    fn comes(&mut self, session: &str, client: &str) {
        self.request(
            "agent_session_opened",
            json!({ "session": session, "kind": "mcp", "client": client }),
        );
    }

    fn call(&mut self, session: &str, tool: &str, args: Value) -> ToolCallReply {
        let agent = json!({ "session": session, "kind": "mcp", "client": "claude-code" });
        self.request(
            "tool",
            json!({ "name": tool, "args": args, "agent": agent }),
        )
    }

    /// The agent draws a frame at a place; its id.
    fn draws(&mut self, session: &str, name: &str, x: f64, y: f64) -> String {
        let jsx =
            format!("<Frame name=\"{name}\" w={{200}} h={{100}} bg=\"#1F3D2E\" rounded={{18}} />");
        let reply = self.call(session, "render", json!({ "jsx": jsx, "x": x, "y": y }));
        assert!(reply.ok, "{:?}", reply.error);
        let result = reply.result.expect("a result");
        result["id"].as_str().expect("an id").to_owned()
    }
}

/// With `AGENT_SHOTS` set, a picture of the window as it stands, for the eye.
fn shot(name: &str) {
    if let Ok(folder) = std::env::var("AGENT_SHOTS") {
        let png = pairdraw_desktop::snapshot_headless_with_overlays(1.0).expect("a picture");
        std::fs::write(format!("{folder}/{name}.png"), png).expect("is written");
    }
}

fn island() -> (String, String, String) {
    ui(|ui| {
        (
            ui.get_island().to_string(),
            ui.get_island_title().to_string(),
            ui.get_island_detail().to_string(),
        )
    })
}

fn lines() -> Vec<String> {
    ui(|ui| {
        ui.get_rows()
            .iter()
            .map(|row| format!("{}: {}", row.name, row.line))
            .collect()
    })
}

fn steps() -> Vec<String> {
    ui(|ui| {
        ui.get_steps()
            .iter()
            .map(|step| step.text.to_string())
            .collect()
    })
}

fn has_layer(name: &str) -> bool {
    let app = headless_app().expect("app");
    let app = app.borrow();
    app.graph()
        .nodes()
        .any(|node| node.name.value().is_some_and(|one| *one == *name))
}

fn view() -> (f64, f64, f64) {
    let app = headless_app().expect("app");
    let app = app.borrow();
    (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom)
}

fn an_agent_shows_where_it_works_and_each_step_can_be_taken_back() {
    let mut desk = Desk::open();
    assert_eq!(island().0, "");
    desk.comes("a", "claude-code");
    assert_eq!(lines(), ["Claude Code: Connected"]);
    assert_eq!(ui(|ui| ui.get_logos().row_count()), 1);

    desk.draws("a", "Checkout", 300.0, 200.0);
    assert_eq!(
        island(),
        (
            "work".to_owned(),
            "Claude Code is building Checkout".to_owned(),
            "Made the frame Checkout, 1 step".to_owned()
        )
    );
    assert_eq!(ui(|ui| ui.get_plan_total()), 0, "no total nobody gave");
    let mark = ui(|ui| ui.get_marks().row_data(0)).expect("a pointer");
    assert_eq!(
        (mark.agent.as_str(), mark.x, mark.y),
        ("claude", 500.0, 300.0)
    );
    assert!(mark.thinking && !mark.trail);
    let outline = ui(|ui| ui.get_outlines().row_data(0)).expect("an outline");
    assert_eq!(
        (outline.x, outline.width, outline.radius),
        (300.0, 200.0, 18.0)
    );

    desk.draws("a", "Detail", 700.0, 200.0);
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .choose_agent("a");
    assert_eq!(
        steps(),
        [
            "Thinking",
            "Made the frame Detail",
            "Made the frame Checkout"
        ]
    );

    headless_shell()
        .expect("shell")
        .borrow_mut()
        .show_panel_view("agents");
    shot("steps");
    let first = ui(|ui| ui.get_steps().row_data(2)).expect("the first step");
    assert!(first.can_undo);
    ui(|ui| ui.invoke_undo_step(first.id));
    assert!(!has_layer("Checkout") && has_layer("Detail"));
    assert!(ui(|ui| ui.get_steps().row_data(2)).is_some_and(|step| step.undone));
    // The person can take that back in turn.
    assert!(
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .dispatch("edit.undo")
    );
    assert!(has_layer("Checkout"));
    assert!(ui(|ui| ui.get_steps().row_data(2)).is_some_and(|step| step.can_undo));

    ui(|ui| ui.invoke_undo_all("a".into()));
    assert!(!has_layer("Checkout") && !has_layer("Detail"));
}

fn what_the_person_changed_stays_and_is_named() {
    let mut desk = Desk::open();
    let id = desk.draws("a", "Card", 300.0, 200.0);
    let reply = desk.call("a", "update_node", json!({ "id": id, "opacity": 0.5 }));
    assert!(reply.ok, "{:?}", reply.error);
    {
        let app = headless_app().expect("app");
        let mut app = app.borrow_mut();
        let field = scene_graph::types::NodeField::Opacity(scene_graph::types::Slot::Value(0.9));
        let id = scene_graph::types::JsString::from(id.as_str());
        app.document
            .graph_mut()
            .update_node(&id, scene_graph::types::NodePatch(vec![field]))
            .expect("changes");
    }
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .choose_agent("a");
    let step = ui(|ui| ui.get_steps().row_data(1)).expect("the change");
    assert_eq!(step.text, "Changed Card");
    ui(|ui| ui.invoke_undo_step(step.id));
    let toasts = window().get_toasts();
    let said: Vec<String> = toasts
        .iter()
        .map(|toast| toast.message.to_string())
        .collect();
    assert_eq!(said, ["Card stayed as is: changed since"]);
}

fn page_names() -> Vec<String> {
    let pages = window().global::<pairdraw_desktop::Panels>().get_pages();
    pages.iter().map(|page| page.name.to_string()).collect()
}

/// The page in front: the app's, the editor's and the canvas's are one, and it is in the document.
fn front_page() -> String {
    let app = headless_app().expect("app");
    let app = app.borrow();
    assert_eq!(app.page_id, app.editor.state.current_page_id);
    let page = app.graph().node(&app.page_id).expect("the page is there");
    page.name.value().expect("a name").to_string()
}

impl Desk {
    fn ok(&mut self, session: &str, tool: &str, args: Value) -> Value {
        let reply = self.call(session, tool, args.clone());
        assert!(reply.ok, "{tool} {args}: {:?}", reply.error);
        let result = reply.result.unwrap_or_default();
        assert!(result.get("error").is_none(), "{tool} {args}: {result}");
        result
    }

    fn history(&mut self, session: &str, command: &str) -> ToolCallReply {
        let agent = json!({ "session": session, "kind": "mcp", "client": "claude-code" });
        self.request(command, json!({ "agent": agent }))
    }

    /// The agent makes a page and goes there; its id.
    fn makes_page(&mut self, session: &str, name: &str) -> String {
        let made = self.ok(session, "page", json!({ "action": "create", "name": name }));
        self.ok(session, "page", json!({ "action": "switch", "page": name }));
        made["id"].as_str().expect("an id").to_owned()
    }
}

fn the_page_in_front_can_go_and_the_agent_works_on() {
    let mut desk = Desk::open();
    window().global::<pairdraw_desktop::Panels>().set_open(true);
    desk.draws("a", "Kept", 300.0, 200.0);

    // Undoing the step that made it: the page before it is in front again.
    desk.makes_page("a", "Second");
    assert_eq!(front_page(), "Second");
    let undone = desk.history("a", "undo");
    assert!(undone.ok, "{:?}", undone.error);
    assert_eq!(front_page(), "Page 1");
    assert_eq!(page_names(), ["Page 1"]);
    desk.ok("a", "page", json!({ "action": "list" }));
    desk.ok("a", "page", json!({ "action": "switch", "page": "Page 1" }));
    let redone = desk.history("a", "redo");
    assert!(redone.ok, "{:?}", redone.error);
    assert_eq!(redone.result.expect("an answer")["applied"], json!(true));
    assert_eq!(page_names(), ["Page 1", "Second"]);
    desk.ok("a", "page", json!({ "action": "switch", "page": "Second" }));

    // Another agent deletes it while it is in front.
    let second = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        app.page_id.to_string()
    };
    desk.ok("b", "delete_node", json!({ "id": second }));
    assert_eq!(front_page(), "Page 1");
    assert_eq!(page_names(), ["Page 1"]);
    desk.draws("a", "After", 600.0, 200.0);

    // A person deletes it, and takes back that a page was made.
    let shell = headless_shell().expect("shell");
    let third = desk.makes_page("a", "Third");
    window()
        .global::<pairdraw_desktop::Panels>()
        .invoke_delete_page(third.into());
    assert_eq!(front_page(), "Page 1");
    desk.draws("a", "Later", 900.0, 200.0);
    desk.makes_page("a", "Fourth");
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert_eq!(front_page(), "Page 1");
    desk.draws("a", "Last", 900.0, 500.0);

    // A split view beside it shows the page as well.
    let fourth = desk.makes_page("a", "Fourth");
    let app = headless_app().expect("app");
    let pane = app.borrow().pane_frames()[0].id.clone();
    assert!(
        app.borrow_mut()
            .split_pane(&pane, pairdraw_desktop::panes::SplitDirection::Horizontal)
            .expect("splits")
    );
    desk.ok("b", "delete_node", json!({ "id": fourth }));
    assert_eq!(front_page(), "Page 1");
    assert!(app.borrow_mut().activate_pane(&pane).expect("a pane"));
    assert_eq!(front_page(), "Page 1");

    assert!(has_layer("Kept") && has_layer("Last"));

    // Even without any page left the next one is where the work goes on.
    let only = app.borrow().page_id.to_string();
    drop(app);
    desk.ok("a", "delete_node", json!({ "id": only }));
    assert_eq!(page_names(), Vec::<String>::new());
    let nowhere = json!({ "type": "RECTANGLE", "x": 0, "y": 0, "width": 9, "height": 9 });
    let reply = desk.call("a", "create_shape", nowhere);
    assert!(reply.error.is_some(), "{:?}", reply.result);
    desk.ok("a", "page", json!({ "action": "create", "name": "New" }));
    assert_eq!(front_page(), "New");
    desk.draws("a", "On it", 300.0, 200.0);
}

fn opacity(id: &str) -> f64 {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let node = app.graph().node(&scene_graph::types::JsString::from(id));
    let opacity = node.and_then(|node| node.opacity.value().copied());
    opacity.expect("an opacity")
}

/// The person draws a rectangle.
fn person_draws(x: f64) {
    let app = headless_app().expect("app");
    app.borrow_mut()
        .add_rectangle(x, 700.0, 40.0, 40.0)
        .expect("draws");
}

fn layer_count() -> usize {
    headless_app().expect("app").borrow().graph().nodes().len()
}

impl Desk {
    /// Steps through the history and says whether anything happened.
    fn steps(&mut self, session: &str, command: &str) -> bool {
        let reply = self.history(session, command);
        assert!(reply.ok, "{command} of {session}: {:?}", reply.error);
        reply.result.expect("an answer")["applied"] == json!(true)
    }

    /// A step through the history that is refused, and changes nothing.
    fn refused(&mut self, session: &str, command: &str) -> String {
        let before = layer_count();
        let reply = self.history(session, command);
        assert!(!reply.ok, "{command} of {session}: {:?}", reply.result);
        assert_eq!(layer_count(), before);
        reply.error.unwrap_or_default()
    }
}

fn undo_and_redo_touch_only_the_steps_of_the_session() {
    let mut desk = Desk::open();
    desk.draws("a", "Alpha", 300.0, 200.0);
    desk.draws("b", "Beta", 600.0, 200.0);
    assert!(desk.steps("a", "undo"));
    assert!(!has_layer("Alpha") && has_layer("Beta"), "b's work stays");
    assert!(desk.steps("a", "redo"));
    assert!(has_layer("Alpha") && has_layer("Beta"));
    assert!(!desk.steps("a", "redo"), "once is enough");
    assert!(desk.steps("b", "undo"));
    assert!(has_layer("Alpha") && !has_layer("Beta"));
    assert!(!desk.steps("b", "undo"), "b did nothing else");
    assert!(desk.steps("a", "undo"));
    assert!(!has_layer("Alpha"));
    // What each took back comes back to each, whoever stepped last.
    assert!(desk.steps("b", "redo"));
    assert!(!has_layer("Alpha") && has_layer("Beta"));
    assert!(desk.steps("a", "redo"));
    assert!(has_layer("Alpha") && has_layer("Beta"));

    // A page of one, with work of the other after it.
    let page = desk.makes_page("a", "Second");
    let first = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        app.graph().get_pages(false)[0].to_string()
    };
    let agent = json!({ "session": "b", "kind": "mcp", "client": "claude-code" });
    let args = json!({ "jsx": "<Frame name=\"Aside\" w={50} h={50} />" });
    let request = json!({ "name": "render", "args": args, "page_id": first, "agent": agent });
    let drawn = desk.request("tool", request);
    assert!(drawn.ok, "{:?}", drawn.error);
    assert!(desk.steps("a", "undo"));
    assert_eq!(front_page(), "Page 1");
    assert!(has_layer("Aside"));
    assert!(desk.steps("a", "redo"));
    desk.ok("a", "page", json!({ "action": "switch", "page": page }));
    assert!(desk.steps("a", "undo"));

    // One changes what the other made: it stays as it is, and is named.
    let card = desk.draws("a", "Card", 900.0, 200.0);
    desk.ok("b", "update_node", json!({ "id": card, "opacity": 0.5 }));
    let said = desk.refused("a", "undo");
    assert!(said.contains("another agent"), "{said}");
    assert_eq!(opacity(&card), 0.5);
    assert!(desk.steps("b", "undo"));
    assert_eq!(opacity(&card), 1.0);
    desk.ok(
        "a",
        "update_node",
        json!({ "id": card, "opacity": 0.7, "name": "Named" }),
    );
    desk.ok("b", "update_node", json!({ "id": card, "opacity": 0.5 }));
    let half = desk.history("a", "undo").result.expect("an answer");
    assert_eq!(half["applied"], json!(true));
    assert_eq!(half["kept"][0]["id"], json!(card), "{half}");
    assert!(has_layer("Card") && !has_layer("Named"));
    assert_eq!(opacity(&card), 0.5);
}

fn no_agent_steps_through_the_work_of_the_person() {
    let mut desk = Desk::open();
    let shell = headless_shell().expect("shell");
    desk.draws("a", "Alpha", 300.0, 200.0);
    person_draws(300.0);
    for session in ["a", "b"] {
        let said = desk.refused(session, "undo");
        assert!(said.contains("was made in the editor"), "{said}");
    }
    // Neither below what another agent did after it.
    desk.draws("b", "Beta", 600.0, 200.0);
    let said = desk.refused("a", "undo");
    assert!(said.contains("was made in the editor"), "{said}");
    assert!(desk.steps("b", "undo"));
    assert!(has_layer("Alpha") && !has_layer("Beta"));

    // Its own change that the person undid is the agent's to redo, and no other.
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert!(!has_layer("Alpha"));
    assert!(desk.steps("a", "redo"));
    assert!(has_layer("Alpha"));
    let said = desk.refused("a", "redo");
    assert!(said.contains("was made in the editor"), "{said}");
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    desk.draws("b", "Gamma", 600.0, 500.0);
    assert!(!desk.steps("a", "undo"));
    assert!(!desk.steps("a", "redo"));
    assert!(!has_layer("Alpha") && has_layer("Gamma"));

    // After the person went on, there is nothing to redo.
    assert!(desk.steps("b", "undo"));
    person_draws(900.0);
    assert!(!desk.steps("b", "redo"));
    assert!(!has_layer("Gamma"));
}

fn the_command_line_steps_through_its_own_changes() {
    let mut desk = Desk::open();
    let agent = json!({ "session": "cli", "kind": "mcp", "client": "CLI" });
    let cli = |desk: &mut Desk, name: Option<&str>, command: &str| {
        let mut args = json!({ "agent": agent });
        if let Some(name) = name {
            args["name"] = json!("render");
            args["args"] = json!({ "jsx": format!("<Frame name=\"{name}\" w={{50}} h={{50}} />") });
        }
        desk.request(command, args)
    };
    assert!(cli(&mut desk, Some("Typed"), "tool").ok);
    let undone = cli(&mut desk, None, "undo");
    assert_eq!(undone.result.expect("an answer")["applied"], json!(true));
    assert!(!has_layer("Typed"));
    let redone = cli(&mut desk, None, "redo");
    assert_eq!(redone.result.expect("an answer")["applied"], json!(true));
    assert!(has_layer("Typed"));
    desk.draws("a", "Alpha", 300.0, 200.0);
    let refused = cli(&mut desk, None, "undo");
    assert!(!refused.ok, "{:?}", refused.result);
    assert!(has_layer("Alpha") && has_layer("Typed"));
    assert!(desk.steps("a", "undo"));
    assert!(!desk.steps("a", "undo"));
    assert!(has_layer("Typed"));
}

fn a_page_of_the_app_itself_is_not_switched_to() {
    use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
    let mut desk = Desk::open();
    let (first, hidden) = {
        let app = headless_app().expect("app");
        let mut app = app.borrow_mut();
        let first = app.page_id.to_string();
        let graph = app.document.graph_mut();
        let page = graph.add_page(&JsString::from("Internal Only Canvas"));
        let page = page.expect("a page");
        let field = NodeField::Internalonly(Slot::Value(true));
        graph
            .update_node(&page, NodePatch(vec![field]))
            .expect("changes");
        (first, page.to_string())
    };
    for page in ["Internal Only Canvas", &hidden] {
        let reply = desk.call("a", "page", json!({ "action": "switch", "page": page }));
        let said = reply.error.unwrap_or_default();
        let why = "is kept by the app for itself and cannot be shown";
        assert_eq!(said, format!("Page \"{page}\" {why}"));
        assert_eq!(front_page(), "Page 1");
    }
    desk.ok("a", "page", json!({ "action": "switch", "page": first }));
    desk.draws("a", "After", 600.0, 200.0);
}

fn without_a_document_an_agent_is_told_to_open_one() {
    let mut desk = Desk::open();
    let shell = headless_shell().expect("shell");
    let open = {
        let shell = shell.borrow();
        let tabs = shell.workspace.borrow().document_tabs();
        tabs.into_iter().map(|(id, _, _)| id).collect::<Vec<_>>()
    };
    let tabs = |shell: &std::cell::RefCell<pairdraw_desktop::shell::Shell>| {
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        workspace.registry.tabs().len()
    };
    shell.borrow().workspace.borrow_mut().show_home();
    // Home is in front of a document that is open.
    let jsx = json!({ "jsx": "<Frame name=\"Lost\" w={50} h={50} />" });
    let reply = desk.call("a", "render", jsx.clone());
    let said = reply.error.unwrap_or_default();
    assert!(said.contains("document_id"), "{said}");
    assert!(!said.contains("tab-"), "{said}");
    for id in open {
        shell.borrow().workspace.borrow_mut().remove_tab(&id);
    }
    shell.borrow().workspace.borrow_mut().show_home();
    let before = tabs(&shell);
    for (tool, args) in [("render", jsx), ("get_page_tree", json!({}))] {
        let reply = desk.call("a", tool, args);
        let said = reply.error.unwrap_or_default();
        let first = "No document is open. Open or create one first with the document tool: action \"open\" or \"new\".";
        assert_eq!(said, first, "{tool}");
        assert_eq!(tabs(&shell), before);
    }
}

/// A file of a megabyte, which opens behind the loading screen, and a place for drafts. It is read once
/// the answer says that the window has drawn.
fn a_file_on_its_way(
    path: &std::path::Path,
) -> (
    Rc<std::cell::Cell<bool>>,
    pairdraw_desktop::services::SharedDraftStore,
) {
    let store: Box<dyn desktop_services::drafts::DraftStore> =
        Box::new(desktop_services::drafts::MemoryDraftStore::new());
    let store = Rc::new(std::cell::RefCell::new(store));
    let drawn = Rc::new(std::cell::Cell::new(false));
    let shell = headless_shell().expect("shell");
    let mut shell = shell.borrow_mut();
    shell.workspace.borrow_mut().drafts = Some(Rc::clone(&store));
    shell.set_loading_screen(true);
    shell.read_after_first_picture(Rc::clone(&drawn));
    shell.open_path(&path.to_string_lossy());
    (drawn, store)
}

fn work_waits_for_a_file_that_is_still_loading() {
    let dir = std::env::temp_dir().join(format!("pairdraw-agents-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let large = dir.join("Large.pen");
    let pen = r#"{"version":"2.8","children":[{"type":"frame","id":"f","name":"Real","x":0,"y":0,"width":9,"height":9}]}"#;
    std::fs::write(&large, format!("{pen}{}", " ".repeat(1_100_000))).expect("writes");
    let broken = dir.join("Broken.fig");
    std::fs::write(&broken, vec![0_u8; 1_100_000]).expect("writes");

    for (path, opens) in [(&large, true), (&broken, false)] {
        let mut desk = Desk::open();
        let (drawn, drafts) = a_file_on_its_way(path);
        let jsx = json!({ "jsx": "<Frame name=\"Lost\" w={50} h={50} />" });
        let mut answers = vec![
            desk.call("a", "render", jsx),
            desk.call("a", "get_page_tree", json!({})),
            desk.request("open_file", json!({ "path": path })),
        ];
        let documents = desk.request("list_documents", json!({}));
        let shell = headless_shell().expect("shell");
        // Whatever else reaches the empty page behind the loading screen is not kept either.
        person_draws(300.0);
        shell.borrow_mut().advance_services_clock(120_000);
        mock_elapsed_time(Duration::from_millis(200));
        let kept = || drafts.borrow_mut().list().expect("drafts").len();
        assert_eq!(kept(), 0, "a draft of a page nobody made");
        answers.push(desk.history("a", "undo"));
        answers.push(desk.request("save_file", json!({ "path": dir.join("Copy.fig") })));
        // The person tries as well: to paste, to place an image and to save.
        let mut ran = vec!["paste", "place-image", "save", "save-as", "variables"];
        ran.retain(|id| shell.borrow_mut().dispatch(id));
        assert_eq!(ran, Vec::<&str>::new());

        let name = if opens { "Large" } else { "Broken" };
        for answer in answers {
            let said = answer.error.unwrap_or_default();
            assert!(
                said.contains(&format!("\"{name}\" is still loading")),
                "{said}"
            );
        }
        assert!(!dir.join("Copy.fig").exists());
        let documents = documents.result.expect("the documents")["documents"].clone();
        assert_eq!(documents.as_array().map(Vec::len), Some(1), "{documents}");
        assert_eq!(documents[0]["name"], json!(name));
        assert_eq!(documents[0]["path"], json!(path));
        assert_eq!(documents[0]["loading"], json!(true));
        assert_eq!(documents[0]["pages"], json!([]));

        drawn.set(true);
        for _ in 0..6 {
            mock_elapsed_time(Duration::from_millis(50));
        }
        shell.borrow_mut().advance_services_clock(120_000);
        assert_eq!(kept(), 0, "no draft stays behind");
        if opens {
            let after = desk.request("list_documents", json!({}));
            let after = after.result.expect("the documents")["documents"][0].clone();
            assert_eq!(
                after["id"], documents[0]["id"],
                "it keeps its name for agents"
            );
            assert_eq!(after["path"], json!(path));
            assert!(after.get("loading").is_none(), "{after}");
            assert!(has_layer("Real") && !has_layer("Lost"));
            desk.draws("a", "Late", 300.0, 200.0);
            assert!(has_layer("Late"));
        } else {
            assert!(headless_app().is_none(), "its tab is gone");
        }
        shell.borrow_mut().set_loading_screen(false);
    }
    std::fs::remove_dir_all(&dir).expect("removes");
}

fn pointers_glide_and_the_layer_is_dashed_until_they_arrive() {
    let mut desk = Desk::open();
    desk.draws("a", "One", 300.0, 200.0);
    desk.pass(2000.0);
    desk.draws("a", "Two", 300.0, 600.0);
    let mark = ui(|ui| ui.get_marks().row_data(0)).expect("a pointer");
    assert!(mark.trail && mark.y < 700.0, "it is on its way: {}", mark.y);
    assert!(ui(|ui| ui.get_outlines().row_data(0)).is_some_and(|one| one.planned));
    desk.pass(90.0);
    shot("glide");
    let halfway = ui(|ui| ui.get_marks().row_data(0)).expect("a pointer").y;
    assert!(halfway > 300.0 && halfway < 700.0, "{halfway}");
    desk.pass(200.0);
    assert_eq!(
        ui(|ui| ui.get_marks().row_data(0)).map(|one| one.y),
        Some(700.0)
    );
    assert!(ui(|ui| ui.get_outlines().row_data(0)).is_some_and(|one| !one.planned));

    // Twenty seconds later it rests: only its logo stays, and no outline.
    desk.pass(20_100.0);
    assert!(ui(|ui| ui.get_marks().row_data(0)).is_some_and(|one| one.resting));
    assert_eq!(ui(|ui| ui.get_outlines().row_count()), 0);
    assert_eq!(island().0, "");
    assert!(
        lines()[0].starts_with("Claude Code: Finished Two "),
        "{:?}",
        lines()
    );
}

fn with_reduced_motion_pointers_are_there_at_once() {
    let mut desk = Desk::open();
    desk.draws("a", "One", 300.0, 200.0);
    desk.pass(2000.0);
    headless_shell()
        .expect("shell")
        .borrow()
        .set_less_motion(true);
    desk.draws("a", "Two", 300.0, 600.0);
    let mark = ui(|ui| ui.get_marks().row_data(0)).expect("a pointer");
    assert_eq!(mark.y, 700.0);
    assert!(ui(|ui| ui.get_outlines().row_data(0)).is_some_and(|one| !one.planned));
}

fn following_keeps_the_agent_in_the_middle_until_the_person_pans() {
    let mut desk = Desk::open();
    headless_shell()
        .expect("shell")
        .borrow()
        .set_less_motion(true);
    desk.draws("a", "One", 300.0, 200.0);
    let before = view();
    ui(|ui| ui.invoke_follow("a".into()));
    assert_eq!(island().0, "follow");
    assert!(ui(|ui| ui.get_following()));
    desk.draws("a", "Far", 9000.0, 5000.0);
    let (x, y, zoom) = view();
    // The middle of what the panels leave free: 288 to 1144 and 78 to 818.
    let at = (9200.0 * zoom + x, 5100.0 * zoom + y);
    assert!(
        (at.0 - 716.0).abs() < 2.0 && (at.1 - 448.0).abs() < 2.0,
        "{at:?}"
    );
    assert_eq!(ui(|ui| ui.get_edges().row_count()), 0);
    shot("follow");

    ui(|ui| ui.invoke_stop_following());
    assert_eq!(view(), before, "Stop gives the view back");
    assert_eq!(
        ui(|ui| ui.get_edges().row_count()),
        1,
        "it is out of view now"
    );
    let edge = ui(|ui| ui.get_edges().row_data(0)).expect("the mark at the edge");
    assert_eq!(edge.place, "Far");
    shot("edge");

    ui(|ui| ui.invoke_follow("a".into()));
    desk.draws("a", "Farther", 12_000.0, 5000.0);
    assert_ne!(view(), before);
    key(slint::platform::Key::Escape);
    assert!(!ui(|ui| ui.get_following()), "Escape stops following");
    assert_eq!(view(), before, "and gives the view back");

    ui(|ui| ui.invoke_follow("a".into()));
    let followed = view();
    scroll_headless(700.0, 400.0, 0.0, 40.0, false, false, false).expect("scrolls");
    headless_shell().expect("shell").borrow().refresh_panes();
    assert_ne!(view(), followed);
    assert_eq!(island().0, "work", "the person took the canvas back");
    let kept = view();
    desk.draws("a", "Further", 20_000.0, 5000.0);
    assert_eq!(view(), kept);

    ui(|ui| ui.invoke_fly_to("a".into()));
    assert_ne!(view(), kept);
    assert_eq!(island().0, "work", "flying there is not following");
}

fn a_paused_agent_is_refused_until_it_may_go_on() {
    let mut desk = Desk::open();
    desk.draws("a", "One", 300.0, 200.0);
    ui(|ui| ui.invoke_pause("a".into()));
    let refused = desk.call(
        "a",
        "render",
        json!({ "jsx": "<Frame name=\"No\" w={9} h={9} />" }),
    );
    assert!(!refused.ok);
    assert!(refused.error.is_some_and(|why| why.contains("paused you")));
    assert!(!has_layer("No"));
    assert_eq!(lines(), ["Claude Code: Paused"]);
    // Another agent works on.
    desk.comes("b", "gemini-cli-mcp-client");
    desk.draws("b", "Two", 600.0, 200.0);
    ui(|ui| ui.invoke_pause("a".into()));
    desk.draws("a", "Three", 900.0, 200.0);

    ui(|ui| ui.invoke_pause_all());
    assert!(ui(|ui| ui.get_all_paused()));
    ui(|ui| ui.invoke_pause_all());
    assert!(!ui(|ui| ui.get_all_paused()));
}

fn an_agent_that_left_offers_its_work_to_keep_or_to_undo() {
    let mut desk = Desk::open();
    desk.comes("a", "claude-code");
    desk.draws("a", "One", 300.0, 200.0);
    desk.request("agent_session_closed", json!({ "session": "a" }));
    assert_eq!(island().1, "Claude Code left");
    assert!(ui(|ui| ui.get_marks().row_data(0)).is_some_and(|mark| mark.lost));
    assert_eq!(ui(|ui| ui.get_lost()), "a");
    assert_eq!(ui(|ui| ui.get_keep_text()), "Keep it");
    shot("left");
    ui(|ui| ui.invoke_keep("a".into()));
    assert_eq!(
        (island().0.as_str(), ui(|ui| ui.get_lost()).as_str()),
        ("", "")
    );
    assert!(has_layer("One"));

    // It comes back under the name it had.
    ui(|ui| ui.invoke_reconnect("a".into()));
    assert_eq!(ui(|ui| ui.get_plug()), 2);
    desk.comes("b", "claude-code");
    assert_eq!(ui(|ui| ui.get_plug()), 3);
    assert_eq!(ui(|ui| ui.get_rows().row_count()), 1);
    ui(|ui| ui.invoke_watch());
    assert_eq!(ui(|ui| ui.get_plug()), 0);
}

fn playback_shows_a_copy_and_back_to_here_is_one_undo_step() {
    let mut desk = Desk::open();
    desk.draws("a", "One", 300.0, 200.0);
    desk.pass(4000.0);
    desk.draws("a", "Two", 600.0, 200.0);
    desk.pass(4000.0);
    desk.draws("a", "Three", 300.0, 400.0);
    let picture = || {
        let app = headless_app().expect("app");
        app.borrow_mut().render_canvas_rgba().expect("draws").0
    };
    let now = picture();
    let revision = headless_app().expect("app").borrow().revision();

    ui(|ui| ui.invoke_play_back("a".into()));
    assert!(ui(|ui| ui.get_replay()));
    assert_eq!(island().0, "replay");
    assert_eq!(ui(|ui| ui.get_replay_steps().row_count()), 3);
    let first = picture();
    assert!(first != now, "the first step is another picture");
    shot("replay");
    ui(|ui| ui.invoke_replay_now(true));
    assert!(picture() == now, "now is the open document");
    ui(|ui| ui.invoke_replay_now(false));
    assert!(picture() == first);
    // It plays on by itself, a step at a time, and stops at the end.
    ui(|ui| ui.invoke_replay_toggle());
    for _ in 0..4 {
        desk.pass(1500.0);
    }
    assert_eq!(ui(|ui| ui.get_replay_at()), 2);
    assert!(!ui(|ui| ui.get_playing()));
    assert!(picture() == now);
    assert_eq!(headless_app().expect("app").borrow().revision(), revision);

    ui(|ui| ui.invoke_replay_show(0));
    ui(|ui| ui.invoke_replay_back());
    assert!(!ui(|ui| ui.get_replay()));
    assert!(has_layer("One") && !has_layer("Two") && !has_layer("Three"));
    assert!(
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .dispatch("edit.undo")
    );
    assert!(has_layer("Two") && has_layer("Three"));

    // A command for the document leaves playback first.
    ui(|ui| ui.invoke_play_back("a".into()));
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .dispatch("edit.selectAll");
    assert!(!ui(|ui| ui.get_replay()));
}

fn nothing_of_the_agents_moves_while_a_person_drags() {
    let mut desk = Desk::open();
    let mut at = 0.0;
    for (session, client) in [
        ("a", "claude-code"),
        ("b", "codex-mcp-client"),
        ("c", "cursor-vscode"),
    ] {
        desk.comes(session, client);
        desk.draws(session, session, 300.0 + at, 200.0);
        at += 250.0;
    }
    desk.pass(2000.0);
    let shell = headless_shell().expect("shell");
    // The person draws a rectangle; the button stays down.
    {
        use pairdraw_desktop::PointerKind;
        let mut shell = shell.borrow_mut();
        shell.set_tool("RECTANGLE");
        shell.canvas_pointer(PointerKind::Down, 700.0, 500.0, 0, Default::default());
        shell.canvas_pointer(PointerKind::Move, 740.0, 540.0, 0, Default::default());
    }
    for session in ["a", "b", "c"] {
        desk.draws(session, "More", 300.0, 700.0);
    }
    let places = || {
        ui(|ui| {
            ui.get_marks()
                .iter()
                .map(|mark| (mark.x, mark.y))
                .collect::<Vec<_>>()
        })
    };
    let held = places();
    desk.pass(100.0);
    assert_eq!(places(), held);
    shell.borrow_mut().canvas_pointer(
        pairdraw_desktop::PointerKind::Up,
        740.0,
        540.0,
        0,
        Default::default(),
    );
    desk.pass(130.0);
    desk.pass(500.0);
    assert!(
        places().iter().all(|place| *place == (500.0, 800.0)),
        "{:?}",
        places()
    );
}

fn a_port_that_is_taken_is_said_in_the_panel() {
    let _desk = Desk::open();
    let shell = headless_shell().expect("shell");
    let other = std::net::TcpListener::bind("127.0.0.1:0").expect("another app");
    let port = other.local_addr().expect("its address").port();
    let folder = std::env::temp_dir().join(format!("pairdraw-agents-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    {
        let mut shell = shell.borrow_mut();
        let mcp = &mut shell.services_ui.mcp;
        mcp.port_override = Some(port);
        mcp.socket_override = Some(folder.join("mcp.sock"));
        mcp.discovery_override = Some(folder.join("mcp.json"));
        assert!(shell.start_local_mcp_server().is_err());
    }
    assert_eq!(
        ui(|ui| ui.get_trouble()),
        format!("Another app already uses port {port}. Quit it, then try again.")
    );
    // The other app quits: "Try again" is enough.
    drop(other);
    ui(|ui| ui.invoke_try_again());
    assert_eq!(ui(|ui| ui.get_trouble()), "");
    shell.borrow_mut().stop_local_mcp_server();
    std::fs::remove_dir_all(&folder).expect("cleans up");
}

fn todays_layers_are_counted_by_brand_and_kept() {
    let mut desk = Desk::open();
    desk.comes("a", "claude-code");
    desk.comes("b", "claude-code");
    desk.comes("c", "codex-mcp-client");
    desk.draws("a", "One", 300.0, 200.0);
    desk.draws("b", "Two", 300.0, 200.0);
    desk.draws("c", "Three", 300.0, 200.0);
    let shares = ui(|ui| {
        ui.get_shares()
            .iter()
            .map(|one| (one.agent.to_string(), one.count))
            .collect::<Vec<_>>()
    });
    assert_eq!(ui(|ui| ui.get_today()), 3);
    assert_eq!(shares, [("claude".to_owned(), 2), ("codex".to_owned(), 1)]);
    let shell = headless_shell().expect("shell");
    let kept = shell
        .borrow()
        .workspace
        .borrow()
        .storage
        .get("pairdraw:agents:today");
    assert!(kept.is_some_and(|text| text.contains("[\"claude\",\"Claude Code\",2]")));
}

fn work_in_a_document_nobody_looks_at_is_news() {
    let mut desk = Desk::open();
    desk.draws("a", "One", 300.0, 200.0);
    let shell = headless_shell().expect("shell");
    let news = || shell.borrow().agents_news();
    assert_eq!(news(), None, "it was drawn before the person's eyes");
    assert_eq!(
        shell.borrow().connected_agents(),
        [("claude".to_owned(), "Claude Code".to_owned())]
    );
    let first = shell
        .borrow()
        .workspace
        .borrow()
        .registry
        .active_tab_id()
        .to_owned();
    assert!(shell.borrow_mut().dispatch("new"));
    desk.draws("a", "Two", 600.0, 200.0);
    assert_eq!(
        news(),
        Some(("1 new layer since you left".to_owned(), "claude".to_owned()))
    );
    shell.borrow_mut().play_back_news();
    assert_eq!(
        shell.borrow().workspace.borrow().registry.active_tab_id(),
        first
    );
    assert!(ui(|ui| ui.get_replay()));
    assert_eq!(news(), None);
}

fn key(key: impl Into<slint::SharedString>) {
    let text = key.into();
    let window = window();
    for event in [
        slint::platform::WindowEvent::KeyPressed { text: text.clone() },
        slint::platform::WindowEvent::KeyReleased { text },
    ] {
        window.window().dispatch_event(event);
    }
    mock_elapsed_time(Duration::from_millis(20));
}

fn playback_is_driven_by_the_keys() {
    let mut desk = Desk::open();
    for (name, x) in [("One", 300.0), ("Two", 600.0), ("Three", 900.0)] {
        desk.draws("a", name, x, 200.0);
    }
    window()
        .window()
        .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
    ui(|ui| ui.invoke_play_back("a".into()));
    mock_elapsed_time(Duration::from_millis(20));
    let at = || ui(|ui| (ui.get_replay_at(), ui.get_playing()));
    assert_eq!(at(), (0, true));
    key(" ");
    assert_eq!(at(), (0, false));
    key(slint::platform::Key::RightArrow);
    assert_eq!(at().0, 1);
    key(slint::platform::Key::End);
    assert_eq!(at().0, 2);
    key(slint::platform::Key::LeftArrow);
    assert_eq!(at().0, 1);
    // A letter that picks a tool does nothing here.
    key("r");
    assert!(ui(|ui| ui.get_replay()));
    key(slint::platform::Key::Escape);
    assert!(!ui(|ui| ui.get_replay()));
}

fn it_all_fits_a_small_dark_window() {
    let mut desk = Desk::open();
    open_headless_session(None, 900.0, 600.0, AppTheme::Dark, LocalStorage::memory())
        .expect("open");
    assert!(
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .dispatch("new")
    );
    window().set_show_actions(true);
    desk.bridge = DesktopMcpBridge::default();
    let long = "A frame with a name that is far longer than any island or panel has room for";
    desk.comes("a", "claude-code");
    desk.comes("b", "codex-mcp-client");
    desk.draws("b", "Detail", 120.0, 120.0);
    for at in 0..9 {
        desk.draws(
            "a",
            &format!("{long} {at}"),
            380.0,
            100.0 + f64::from(at) * 20.0,
        );
    }
    desk.pass(500.0);
    shot("small-work");
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .choose_agent("a");
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .show_panel_view("agents");
    window()
        .global::<pairdraw_desktop::Frame>()
        .set_left_over(true);
    shot("small-panel");
    ui(|ui| ui.invoke_play_back("a".into()));
    desk.pass(500.0);
    shot("small-replay");
    ui(|ui| ui.invoke_replay_close());
    ui(|ui| ui.invoke_open_plug());
    desk.pass(300.0);
    shot("small-plug");
    ui(|ui| ui.invoke_close_plug());
}

/// The time a drag takes with and without three agents at work, for the lane's report; it says
/// nothing of the graphics card. `AGENT_COST=1` runs it.
fn three_agents_cost_a_drag_nothing() {
    if std::env::var("AGENT_COST").is_err() {
        return;
    }
    let mut costs = Vec::new();
    for agents in [0, 3, 0, 3] {
        let mut desk = Desk::open();
        for at in 0..agents {
            let session = format!("s{at}");
            desk.draws(&session, &session, 300.0 + 220.0 * f64::from(at), 200.0);
        }
        desk.pass(1000.0);
        let shell = headless_shell().expect("shell");
        shell.borrow_mut().set_tool("RECTANGLE");
        let point = |kind, x: f64, y: f64| {
            shell
                .borrow_mut()
                .canvas_pointer(kind, x, y, 0, Default::default());
        };
        point(pairdraw_desktop::PointerKind::Down, 400.0, 450.0);
        let mut taken: Vec<f64> = (0..300)
            .map(|step| {
                let at = 410.0 + f64::from(step);
                let start = std::time::Instant::now();
                point(
                    pairdraw_desktop::PointerKind::Move,
                    at,
                    450.0 + f64::from(step % 90),
                );
                shell.borrow().refresh_panes();
                slint::platform::update_timers_and_animations();
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        point(pairdraw_desktop::PointerKind::Up, 700.0, 500.0);
        taken.sort_by(f64::total_cmp);
        eprintln!(
            "COST {agents} agents: a move of the pointer {:.3} ms in the middle, {:.3} ms at p95",
            taken[150], taken[285]
        );
        costs.push(taken[150]);
    }
    let (without, with) = (costs[0].min(costs[2]), costs[1].min(costs[3]));
    assert!(
        with < without + 1.0,
        "{with} ms with agents, {without} ms without"
    );
}

/// The rows of the notes list: the agent's logo, the line under the note, and its replies.
fn note_rows() -> Vec<(String, String, i32)> {
    let rows = window().global::<U4>().get_comment_threads();
    rows.iter()
        .map(|row| {
            (
                row.agent.to_string(),
                row.status.to_string(),
                row.reply_count,
            )
        })
        .collect()
}

fn pins() -> usize {
    window().global::<U4>().get_comment_pins().row_count()
}

fn a_note_left_with_the_button_reaches_its_agent_and_its_answer_shows() {
    let mut desk = Desk::open();
    desk.comes("a", "claude-code");
    let card = desk.draws("a", "Card", 300.0, 200.0);
    {
        let app = headless_app().expect("app");
        let id = scene_graph::types::JsString::from(card.as_str());
        app.borrow_mut().editor.set_selected_ids(vec![id]);
        let shell = headless_shell().expect("shell");
        shell.borrow().refresh_panels(true);
        shell.borrow().follow_selection_bar();
    }
    desk.pass(50.0);
    let window = window();
    ElementHandle::find_by_accessible_label(&*window, "Note for agent")
        .next()
        .expect("the button of the selection bar")
        .invoke_accessible_default_action();
    let u4 = window.global::<U4>();
    assert!(u4.get_comment_draft_open(), "the button opens a note");
    // Nobody chose an agent: it is for the one that is connected.
    assert_eq!(u4.get_comment_agent(), "claude");
    u4.invoke_comment_submit_draft("Make it green".into());
    assert_eq!(
        note_rows(),
        [("claude".to_owned(), "For Claude Code".to_owned(), 0)]
    );
    assert_eq!(pins(), 1);

    // It reaches Claude Code and nobody else.
    let list = json!({ "action": "list" });
    let found = desk.call("a", "notes", list.clone());
    let note = found.result.expect("notes")["notes"][0].clone();
    assert_eq!(note["text"], "Make it green");
    assert_eq!(note["layer_id"], card.as_str());
    assert_eq!(note["state"], "open");
    let codex = json!({ "session": "c", "kind": "mcp", "client": "codex-mcp-client" });
    let others = desk.request(
        "tool",
        json!({ "name": "notes", "args": list, "agent": codex }),
    );
    assert_eq!(others.result.expect("notes")["notes"], json!([]));

    // Its answer is in the list at once.
    let id = note["id"].as_str().expect("an id");
    let reply = json!({ "action": "reply", "note_id": id, "text": "On it" });
    assert!(desk.call("a", "notes", reply).ok);
    let answered = note_rows();
    assert_eq!((answered[0].0.as_str(), answered[0].2), ("claude", 1));
    assert!(answered[0].1.starts_with("Answered"), "{answered:?}");

    // Done takes it off the list and the canvas, and one undo brings it back.
    let done = json!({ "action": "done", "note_id": id, "text": "It is green" });
    assert!(desk.call("a", "notes", done).ok);
    assert_eq!((note_rows().len(), pins()), (0, 0));
    let undo = || {
        let shell = headless_shell().expect("shell");
        assert!(shell.borrow_mut().dispatch("edit.undo"));
    };
    undo();
    assert_eq!((note_rows()[0].2, pins()), (1, 1));
    // The next takes back the first answer alone: what the person wrote since stays.
    u4.invoke_comment_submit_reply(id.into(), "Thanks".into());
    assert_eq!(note_rows()[0].2, 2);
    undo();
    assert_eq!(note_rows()[0].2, 1);
    assert!(has_layer("Card"), "each answer is a step of its own");

    // The list of steps names an answer, and takes it back too.
    let reply = json!({ "action": "reply", "note_id": id, "text": "Anything else?" });
    assert!(desk.call("a", "notes", reply).ok);
    assert_eq!(note_rows()[0].2, 2);
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .choose_agent("a");
    let step = ui(|ui| ui.get_steps().row_data(1)).expect("the step");
    assert_eq!(
        (step.text.as_str(), step.can_undo),
        ("Answered a note", true)
    );
    ui(|ui| ui.invoke_undo_step(step.id));
    assert_eq!(note_rows()[0].2, 1);
}

/// One test, because Slint keeps to the thread it started on; every scene runs, and the failed
/// ones are named.
#[test]
fn agents_on_the_canvas() {
    let scenes: &[(&str, fn())] = &[
        (
            "an_agent_shows_where_it_works_and_each_step_can_be_taken_back",
            an_agent_shows_where_it_works_and_each_step_can_be_taken_back,
        ),
        (
            "what_the_person_changed_stays_and_is_named",
            what_the_person_changed_stays_and_is_named,
        ),
        (
            "pointers_glide_and_the_layer_is_dashed_until_they_arrive",
            pointers_glide_and_the_layer_is_dashed_until_they_arrive,
        ),
        (
            "with_reduced_motion_pointers_are_there_at_once",
            with_reduced_motion_pointers_are_there_at_once,
        ),
        (
            "the_page_in_front_can_go_and_the_agent_works_on",
            the_page_in_front_can_go_and_the_agent_works_on,
        ),
        (
            "undo_and_redo_touch_only_the_steps_of_the_session",
            undo_and_redo_touch_only_the_steps_of_the_session,
        ),
        (
            "no_agent_steps_through_the_work_of_the_person",
            no_agent_steps_through_the_work_of_the_person,
        ),
        (
            "the_command_line_steps_through_its_own_changes",
            the_command_line_steps_through_its_own_changes,
        ),
        (
            "a_page_of_the_app_itself_is_not_switched_to",
            a_page_of_the_app_itself_is_not_switched_to,
        ),
        (
            "without_a_document_an_agent_is_told_to_open_one",
            without_a_document_an_agent_is_told_to_open_one,
        ),
        (
            "work_waits_for_a_file_that_is_still_loading",
            work_waits_for_a_file_that_is_still_loading,
        ),
        (
            "following_keeps_the_agent_in_the_middle_until_the_person_pans",
            following_keeps_the_agent_in_the_middle_until_the_person_pans,
        ),
        (
            "a_paused_agent_is_refused_until_it_may_go_on",
            a_paused_agent_is_refused_until_it_may_go_on,
        ),
        (
            "an_agent_that_left_offers_its_work_to_keep_or_to_undo",
            an_agent_that_left_offers_its_work_to_keep_or_to_undo,
        ),
        (
            "playback_shows_a_copy_and_back_to_here_is_one_undo_step",
            playback_shows_a_copy_and_back_to_here_is_one_undo_step,
        ),
        (
            "nothing_of_the_agents_moves_while_a_person_drags",
            nothing_of_the_agents_moves_while_a_person_drags,
        ),
        (
            "a_port_that_is_taken_is_said_in_the_panel",
            a_port_that_is_taken_is_said_in_the_panel,
        ),
        (
            "todays_layers_are_counted_by_brand_and_kept",
            todays_layers_are_counted_by_brand_and_kept,
        ),
        (
            "playback_is_driven_by_the_keys",
            playback_is_driven_by_the_keys,
        ),
        (
            "it_all_fits_a_small_dark_window",
            it_all_fits_a_small_dark_window,
        ),
        (
            "three_agents_cost_a_drag_nothing",
            three_agents_cost_a_drag_nothing,
        ),
        (
            "work_in_a_document_nobody_looks_at_is_news",
            work_in_a_document_nobody_looks_at_is_news,
        ),
        (
            "a_note_left_with_the_button_reaches_its_agent_and_its_answer_shows",
            a_note_left_with_the_button_reaches_its_agent_and_its_answer_shows,
        ),
    ];
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, scene)| {
            eprintln!("scene {name}");
            std::panic::catch_unwind(*scene).is_err()
        })
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(failed, Vec::<&str>::new());
}
