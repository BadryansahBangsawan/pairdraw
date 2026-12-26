//! The `notes` tool: the comments a person left for an agent, its answers, and marking them done.
//!
//! A note is a comment thread with the agent it is for (`agent`, a [`Brand::id`]). One without is
//! for the agent that wrote in it last, as the app's list says, else for nobody.

use app_presence::brand::{Brand, display_name};
use core_editor::e9::iso_now;
use js_value::{JsObject, JsValue};
use pairdraw_mcp_server::ToolCallReply;
use scene_graph::scene::Graph;
use scene_graph::scene::extra::edit_comment_thread;
use scene_graph::types::JsString;
use serde_json::{Map, Value, json};

use crate::host::random_hex;

/// The label of the undo step of an action, after the app's tool that does the same.
pub(crate) fn write_label(action: &str) -> Option<&'static str> {
    match action {
        "reply" => Some("Agent: reply_to_comment"),
        "done" => Some("Agent: resolve_comment"),
        _ => None,
    }
}

/// Whom a note is for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum For {
    Nobody,
    Brand(Brand),
    /// An agent this version does not know: any agent may take it.
    Any,
}

impl For {
    fn of(note: &JsValue) -> Self {
        const KNOWN: [Brand; 5] = [
            Brand::ClaudeCode,
            Brand::Codex,
            Brand::Gemini,
            Brand::Cursor,
            Brand::Omp,
        ];
        let named = text(note, "agent");
        if !named.is_empty() {
            return KNOWN
                .into_iter()
                .find(|brand| brand.id() == named)
                .map_or(For::Any, For::Brand);
        }
        live_replies(note)
            .rev()
            .chain([note])
            .map(|entry| Brand::of(&text(entry, "author")))
            .find(|brand| *brand != Brand::Other)
            .map_or(For::Nobody, For::Brand)
    }

    /// Whether the note waits for the agent `caller`. One Pairdraw does not know gets every note
    /// that is for an agent.
    fn reaches(&self, caller: Brand) -> bool {
        match self {
            For::Nobody => false,
            For::Any => true,
            For::Brand(brand) => caller == Brand::Other || *brand == caller,
        }
    }

    fn name(&self) -> Option<&'static str> {
        match self {
            For::Nobody => None,
            For::Any => Some("any agent"),
            For::Brand(brand) => brand.name(),
        }
    }
}

fn field<'v>(value: &'v JsValue, key: &str) -> Option<&'v JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn text(value: &JsValue, key: &str) -> String {
    match field(value, key) {
        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
        _ => String::new(),
    }
}

fn is(value: &JsValue, key: &str) -> bool {
    field(value, key) == Some(&JsValue::Bool(true))
}

/// The replies nobody deleted.
fn live_replies(note: &JsValue) -> impl DoubleEndedIterator<Item = &JsValue> {
    let replies: &[JsValue] = match field(note, "replies") {
        Some(JsValue::Array(replies)) => replies,
        _ => &[],
    };
    replies.iter().filter(|reply| !is(reply, "deleted"))
}

/// A note as the agent reads it.
fn describe(graph: &Graph, note: &JsValue) -> Value {
    // The name it has now, else the one it had when the note was left.
    let named = |id: &str, kept: &str| {
        let id = text(note, id);
        if id.is_empty() {
            return (Value::Null, Value::Null);
        }
        let now = graph
            .node(&JsString::from(id.as_str()))
            .and_then(|node| node.name.value())
            .map(JsString::spelled);
        let name = now.unwrap_or_else(|| text(note, kept));
        (Value::String(id), Value::String(name))
    };
    let (layer_id, layer) = named("nodeId", "nodeName");
    let (page_id, page) = named("pageId", "pageName");
    let answered = live_replies(note)
        .last()
        .is_some_and(|reply| Brand::of(&text(reply, "author")) != Brand::Other);
    let state = if is(note, "resolved") {
        "done"
    } else if answered {
        "answered"
    } else {
        "open"
    };
    let replies: Vec<Value> = live_replies(note)
        .map(|reply| {
            json!({
                "text": text(reply, "text"),
                "author": text(reply, "author"),
                "time": text(reply, "createdAt"),
            })
        })
        .collect();
    json!({
        "id": text(note, "id"),
        "text": text(note, "text"),
        "author": text(note, "author"),
        "time": text(note, "createdAt"),
        "for": For::of(note).name(),
        "layer_id": layer_id,
        "layer": layer,
        "page_id": page_id,
        "page": page,
        "state": state,
        "replies": replies,
    })
}

/// The open notes `caller` should work on, oldest first; with `all` those of the others too, else
/// how many of those there are.
fn list(graph: &Graph, caller: Brand, all: bool, page: Option<&str>) -> Value {
    let mut notes = graph.comment_threads();
    notes.retain(|note| {
        !is(note, "deleted")
            && !is(note, "resolved")
            && page.is_none_or(|page| text(note, "pageId") == page)
    });
    let open = notes.len();
    notes.retain(|note| all || For::of(note).reaches(caller));
    let others = open - notes.len();
    notes.sort_by_key(|note| text(note, "createdAt"));
    let notes: Vec<Value> = notes.iter().map(|note| describe(graph, note)).collect();
    if others == 0 {
        return json!({ "notes": notes });
    }
    json!({ "notes": notes, "others": others, "hint": "Notes for nobody or for another agent: all: true lists them." })
}

fn string(text: &str) -> JsValue {
    JsValue::String(text.encode_utf16().collect())
}

/// A reply signed by the agent, in the colour the canvas gives its brand.
fn signed(client: &str, message: &str, now: &str) -> JsValue {
    let mut reply = JsObject::new();
    reply.insert("id", string(&format!("r_{}", random_hex())));
    reply.insert("author", string(&display_name(client)));
    if let Some(color) = Brand::of(client).color() {
        let mut channels = JsObject::new();
        for (key, shift) in [("r", 16), ("g", 8), ("b", 0)] {
            let channel = f64::from((color >> shift) & 0xFF) / 255.0;
            channels.insert(key, JsValue::Number(channel));
        }
        channels.insert("a", JsValue::Number(1.0));
        reply.insert("authorColor", JsValue::Object(channels));
    }
    reply.insert("text", string(message));
    reply.insert("createdAt", string(now));
    JsValue::Object(reply)
}

/// Writes the agent's reply and whether the note is done; the answer is the note as it is now. A
/// reply opens a note that was done again (`replyToCommentThread`).
fn write(
    graph: &mut Graph,
    client: &str,
    id: &str,
    message: Option<&str>,
    done: bool,
) -> Result<Value, String> {
    let notes = graph.comment_threads();
    let find = |notes: &[JsValue]| {
        notes
            .iter()
            .find(|note| !is(note, "deleted") && text(note, "id") == id)
            .cloned()
    };
    let note = find(&notes).ok_or_else(|| {
        format!("No note \"{id}\" in this document. Call notes(action: \"list\") for the notes and their ids.")
    })?;
    let whom = For::of(&note);
    let caller = Brand::of(client);
    if whom != For::Nobody && !whom.reaches(caller) {
        return Err(format!(
            "Note \"{id}\" is for {}, not for you. Leave it to them.",
            whom.name().unwrap_or("another agent")
        ));
    }
    if done && is(&note, "resolved") {
        return Err(format!("Note \"{id}\" is done already."));
    }
    let now = iso_now();
    let reply = message.map(|message| signed(client, message, &now));
    let notes = edit_comment_thread(&notes, id, &now, |note| {
        let JsValue::Object(fields) = note else {
            return note.clone();
        };
        let mut fields = fields.clone();
        if let Some(reply) = &reply {
            let mut replies = match fields.get("replies") {
                Some(JsValue::Array(replies)) => replies.clone(),
                _ => Vec::new(),
            };
            replies.push(reply.clone());
            fields.insert("replies", JsValue::Array(replies));
        }
        let resolved_at = if done { string(&now) } else { JsValue::Null };
        fields.insert("resolved", JsValue::Bool(done));
        fields.insert("resolvedAt", resolved_at);
        JsValue::Object(fields)
    });
    graph
        .write_comments(&notes)
        .map_err(|error| error.to_string())?;
    find(&graph.comment_threads())
        .map(|note| describe(graph, &note))
        .ok_or_else(|| format!("Note \"{id}\" could not be written."))
}

/// Runs a call whose arguments fit the schema. `client` is the name the calling agent gave.
pub(crate) fn run(graph: &mut Graph, args: &Map<String, Value>, client: &str) -> ToolCallReply {
    let given = |key: &str| {
        let value = args.get(key).and_then(Value::as_str).map(str::trim);
        value.filter(|value| !value.is_empty())
    };
    let missing = |key: &str| {
        ToolCallReply::err(format!(
            "Invalid arguments for notes:\n× Missing required argument \"{key}\"\n  → at {key}"
        ))
    };
    let action = given("action").unwrap_or_default();
    if action == "list" {
        let all = args.get("all") == Some(&Value::Bool(true));
        return ToolCallReply::ok(list(graph, Brand::of(client), all, given("page_id")));
    }
    let Some(id) = given("note_id") else {
        return missing("note_id");
    };
    let message = given("text");
    if action == "reply" && message.is_none() {
        return missing("text");
    }
    match write(graph, client, id, message, action == "done") {
        Ok(note) => ToolCallReply::ok(note),
        Err(error) => ToolCallReply::err(error),
    }
}
