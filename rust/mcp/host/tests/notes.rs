//! The `notes` tool on a document with notes a person left: who sees which, answering, marking
//! done, undo, and a server that shares only the selection.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use core_editor::Editor;
use js_value::JsValue;
use pairdraw_mcp_host::HostCallSession;
use pairdraw_mcp_server::ToolCallRequest;
use scene_graph::scene::Graph;
use scene_graph::scene::comments::NewCommentThread;
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
use serde_json::{Value, json};

struct Desk {
    session: HostCallSession,
    open: Option<(Editor, Graph)>,
}

impl Desk {
    /// A card with a note for each of `agents` (its id is `c_` and the agent's; `c_` for nobody).
    fn with_notes(agents: &[&str]) -> Self {
        let mut next = 0;
        let ids = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let mut graph = Graph::new(ids).expect("graph");
        let page = graph.get_pages(false)[0].clone();
        let card = NodePatch(vec![
            NodeField::Name(Slot::Value(JsString::from("Card"))),
            NodeField::Width(Slot::Value(200.0)),
            NodeField::Height(Slot::Value(100.0)),
        ]);
        let card = graph.create_node("FRAME", &page, &card).expect("card");
        let mut notes = Vec::new();
        for (at, agent) in agents.iter().enumerate() {
            let note = graph
                .create_comment_thread(
                    JsString::from(format!("c_{agent}").as_str()),
                    NewCommentThread {
                        page_id: page.clone(),
                        at: (10.0, 10.0),
                        node: Some(card.clone()),
                        region: None,
                        author: JsString::from("Coral Fox"),
                        author_color: None,
                        text: JsString::from(format!("Fix this, {agent}").as_str()),
                        now: JsString::from(format!("2026-01-01T00:00:0{at}.000Z").as_str()),
                    },
                )
                .expect("note");
            let JsValue::Object(mut note) = note else {
                panic!("a note is an object")
            };
            if !agent.is_empty() {
                note.insert("agent", JsValue::string(agent));
            }
            notes.push(JsValue::Object(note));
        }
        graph.write_comments(&notes).expect("writes");
        let editor = Editor::new(&graph).expect("editor");
        Desk {
            session: HostCallSession::new(),
            open: Some((editor, graph)),
        }
    }

    fn request(&mut self, command: &str, args: Value) -> Result<Value, String> {
        let request = ToolCallRequest {
            command: command.to_owned(),
            args,
            cancelled: Arc::new(AtomicBool::new(false)),
        };
        let (editor, graph) = self.open.take().expect("open");
        let (editor, graph, result) = self.session.execute_owned(editor, graph, &request, None);
        self.open = Some((editor, graph));
        if result.reply.ok {
            Ok(result.reply.result.unwrap_or(Value::Null))
        } else {
            Err(result.reply.error.unwrap_or_default())
        }
    }

    fn notes(&mut self, client: &str, args: Value) -> Result<Value, String> {
        let agent = json!({ "session": "s", "kind": "mcp", "client": client });
        self.request(
            "tool",
            json!({ "name": "notes", "args": args, "agent": agent }),
        )
    }

    fn listed(&mut self, client: &str, args: Value) -> Vec<String> {
        let mut args = args;
        args["action"] = json!("list");
        let found = self.notes(client, args).expect("lists");
        let notes = found["notes"].as_array().expect("notes");
        let ids = notes.iter().map(|note| note["id"].as_str().expect("id"));
        ids.map(str::to_owned).collect()
    }

    fn stored(&self) -> Vec<JsValue> {
        self.open.as_ref().expect("open").1.comment_threads()
    }
}

const EVERYONE: [&str; 5] = ["codex", "claude", "", "omp", "someone-new"];

#[test]
fn an_agent_is_given_its_own_notes_and_those_for_any() {
    let mut desk = Desk::with_notes(&EVERYONE);
    let none = json!({});
    assert_eq!(
        desk.listed("claude-code", none.clone()),
        ["c_claude", "c_someone-new"]
    );
    assert_eq!(
        desk.listed("codex-mcp-client", none.clone()),
        ["c_codex", "c_someone-new"]
    );
    assert_eq!(
        desk.listed("gemini-cli-mcp-client", none.clone()),
        ["c_someone-new"]
    );
    // A client Pairdraw does not know gets all that are for an agent.
    assert_eq!(
        desk.listed("my-own-agent", none),
        ["c_codex", "c_claude", "c_omp", "c_someone-new"]
    );
    assert_eq!(
        desk.listed("claude-code", json!({ "all": true })),
        ["c_codex", "c_claude", "c_", "c_omp", "c_someone-new"]
    );
    assert_eq!(
        desk.listed("claude-code", json!({ "page_id": "0:99" })),
        Vec::<String>::new()
    );
    assert!(!desk.session.is_dirty(), "a list is no step");
}

#[test]
fn a_list_says_that_there_are_notes_for_nobody_and_for_others() {
    let mut desk = Desk::with_notes(&["codex", "claude", ""]);
    let mut others = |client: &str, all: bool| {
        let args = json!({ "action": "list", "all": all });
        desk.notes(client, args).expect("lists")["others"].clone()
    };
    assert_eq!(others("claude-code", false), 2);
    assert_eq!(others("claude-code", true), Value::Null);
    let mut desk = Desk::with_notes(&["claude"]);
    let found = desk.notes("claude-code", json!({ "action": "list" }));
    assert_eq!(found.expect("lists").get("others"), None);
}

#[test]
fn a_note_says_what_it_is_about() {
    let mut desk = Desk::with_notes(&["claude"]);
    let found = desk
        .notes("claude-code", json!({ "action": "list" }))
        .expect("lists");
    let (_, graph) = desk.open.as_ref().expect("open");
    let page = graph.get_pages(false)[0].clone();
    let layer = graph
        .node(&page)
        .expect("page")
        .child_ids
        .value()
        .expect("ids")[0]
        .to_string();
    assert_eq!(
        found["notes"],
        json!([{
            "id": "c_claude",
            "text": "Fix this, claude",
            "author": "Coral Fox",
            "time": "2026-01-01T00:00:00.000Z",
            "for": "Claude Code",
            "layer_id": layer,
            "layer": "Card",
            "page_id": page.to_string(),
            "page": "Page 1",
            "state": "open",
            "replies": [],
        }])
    );
}

#[test]
fn a_reply_is_signed_by_the_agent_and_one_undo_takes_it_back() {
    let mut desk = Desk::with_notes(&["claude"]);
    let before = desk.stored();
    let note = desk
        .notes(
            "claude-code",
            json!({ "action": "reply", "note_id": "c_claude", "text": "Which red?" }),
        )
        .expect("replies");
    assert_eq!(note["state"], "answered");
    assert_eq!(note["replies"][0]["author"], "Claude Code");
    assert_eq!(note["replies"][0]["text"], "Which red?");
    assert_eq!(desk.listed("claude-code", json!({})), ["c_claude"]);

    let undone = desk.request("undo", json!({})).expect("undoes");
    assert_eq!(undone["applied"], true);
    assert_eq!(desk.stored(), before);
    assert_eq!(
        desk.request("undo", json!({})).expect("ok")["applied"],
        false
    );
}

#[test]
fn done_resolves_the_note_with_a_last_reply_as_one_step() {
    let mut desk = Desk::with_notes(&["claude", "codex"]);
    let before = desk.stored();
    let done = json!({ "action": "done", "note_id": "c_claude", "text": "It is red now" });
    let note = desk.notes("claude-code", done.clone()).expect("resolves");
    assert_eq!(note["state"], "done");
    assert_eq!(note["replies"][0]["text"], "It is red now");
    assert_eq!(
        desk.listed("claude-code", json!({ "all": true })),
        ["c_codex"]
    );
    assert_eq!(
        desk.notes("claude-code", done),
        Err("Note \"c_claude\" is done already.".to_owned())
    );

    desk.request("undo", json!({})).expect("undoes");
    assert_eq!(desk.stored(), before, "one undo takes back both");
    desk.request("redo", json!({})).expect("redoes");
    assert_eq!(
        desk.listed("claude-code", json!({ "all": true })),
        ["c_codex"]
    );
}

#[test]
fn a_call_that_cannot_work_says_why_and_writes_nothing() {
    let mut desk = Desk::with_notes(&["claude", "codex", ""]);
    let before = desk.stored();
    for (args, error) in [
        (
            json!({ "action": "reply", "note_id": "c_gone", "text": "Hi" }),
            "No note \"c_gone\" in this document. Call notes(action: \"list\") for the notes and their ids.",
        ),
        (
            json!({ "action": "done", "note_id": "c_codex" }),
            "Note \"c_codex\" is for Codex, not for you. Leave it to them.",
        ),
        (
            json!({ "action": "reply", "note_id": "c_claude", "text": "  " }),
            "Invalid arguments for notes:\n× Missing required argument \"text\"\n  → at text",
        ),
        (
            json!({ "action": "done" }),
            "Invalid arguments for notes:\n× Missing required argument \"note_id\"\n  → at note_id",
        ),
    ] {
        assert_eq!(desk.notes("claude-code", args), Err(error.to_owned()));
    }
    assert_eq!(desk.stored(), before);
    assert!(!desk.session.is_dirty());
    // One for nobody may be taken by whoever the person sends to it.
    let taken = json!({ "action": "done", "note_id": "c_" });
    assert!(desk.notes("claude-code", taken).is_ok());
}

#[test]
fn a_thread_an_agent_wrote_in_is_for_that_agent() {
    let mut desk = Desk::with_notes(&[""]);
    assert_eq!(
        desk.listed("omp-coding-agent", json!({})),
        Vec::<String>::new()
    );
    let reply = json!({ "action": "reply", "note_id": "c_", "text": "I can do this" });
    desk.notes("omp-coding-agent", reply).expect("replies");
    assert_eq!(desk.listed("omp-coding-agent", json!({})), ["c_"]);
    assert_eq!(desk.listed("claude-code", json!({})), Vec::<String>::new());
}

#[test]
fn while_only_the_selection_is_shared_no_note_is_read_or_changed() {
    let mut desk = Desk::with_notes(&["claude"]);
    let before = desk.stored();
    for args in [
        json!({ "action": "list", "all": true }),
        json!({ "action": "reply", "note_id": "c_claude", "text": "Hi" }),
        json!({ "action": "done", "note_id": "c_claude" }),
    ] {
        let agent = json!({ "session": "s", "kind": "mcp", "client": "claude-code" });
        let call = json!({ "name": "notes", "args": args, "agent": agent, "scope": "selection" });
        assert_eq!(
            desk.request("tool", call),
            Err("notes is unavailable while Pairdraw shares only the selection".to_owned())
        );
    }
    assert_eq!(desk.stored(), before);
}
