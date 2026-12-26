//! Taking a step back leaves what the person did since.

mod common;

use app_agent_steps::{By, Call, Kept, Undone, What, undo_steps};
use common::*;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::comments::NewCommentThread;
use scene_graph::scene::extra::edit_comment_thread;
use scene_graph::types::{JsString, NodeField, Slot};
use serde_json::json;

fn undo(doc: &mut Document, ids: &[u64]) -> Undone {
    undo_steps(&mut doc.log, &mut doc.editor, &mut doc.g, ids, "Undo steps").expect("undoes")
}

fn kept(id: &JsString, name: &str, what: What) -> Kept {
    Kept {
        id: id.clone(),
        name: name.to_owned(),
        what,
        by: By::Person,
    }
}

/// A page with a card in it that the person made.
fn with_card() -> (Document, JsString, JsString) {
    let mut doc = Document::new();
    let page = doc.page();
    let card = doc.person(|g| make(g, "FRAME", &page, "Card"));
    (doc, page, card)
}

#[test]
fn an_earlier_step_goes_and_later_steps_and_edits_stay() {
    let (mut doc, _, card) = with_card();
    let (faded, ()) = doc.agent(|g| set_opacity(g, &card, 0.5));
    doc.agent(|g| rename(g, &card, "Agent's"));
    doc.person(|g| set_x(g, &card, 77.0));
    assert_eq!(
        undo(&mut doc, &[faded]),
        Undone {
            changed: true,
            kept: vec![]
        }
    );
    let node = doc.node(&card);
    assert_eq!(number(&node.opacity), 1.0);
    assert_eq!((name(node).as_str(), number(&node.x)), ("Agent's", 77.0));
    assert!(
        doc.log
            .step(faded)
            .expect("the step")
            .is_undone(&doc.editor)
    );
}

#[test]
fn the_persons_value_stays_where_both_changed_the_same_property_and_it_is_told() {
    let (mut doc, _, card) = with_card();
    let (step, ()) = doc.agent(|g| {
        set_opacity(g, &card, 0.5);
        set_x(g, &card, 10.0);
    });
    doc.person(|g| set_opacity(g, &card, 0.9));
    let undone = undo(&mut doc, &[step]);
    assert_eq!(
        undone.kept,
        [kept(&card, "Card", What::Property("opacity"))]
    );
    assert_eq!(number(&doc.node(&card).opacity), 0.9);
    assert_eq!(number(&doc.node(&card).x), 0.0);
}

#[test]
fn a_property_another_agent_changed_since_stays_under_its_name() {
    let (mut doc, _, card) = with_card();
    let (step, ()) = doc.agent(|g| set_opacity(g, &card, 0.5));
    doc.agent_call("gemini", "batch_update", json!({}), |g| {
        set_opacity(g, &card, 0.2)
    });
    let undone = undo(&mut doc, &[step]);
    assert!(!undone.changed);
    assert_eq!(undone.kept[0].by, By::Agent("gemini".to_owned()));
}

#[test]
fn undoing_is_one_step_the_person_can_undo() {
    let (mut doc, page, card) = with_card();
    let (one, ()) = doc.agent(|g| set_opacity(g, &card, 0.5));
    let (two, _) = doc.agent(|g| make(g, "FRAME", &page, "Second"));
    let before = doc.layers();
    undo(&mut doc, &[one, two]);
    assert_eq!(child_names(&doc.g, &page), ["Card"]);
    assert_eq!(
        doc.editor
            .undo
            .undo_label()
            .map(ToString::to_string)
            .as_deref(),
        Some("Undo steps")
    );
    doc.editor.undo_or_redo(&mut doc.g, false).expect("undoes");
    assert_eq!(doc.layers(), before);
    assert!(!doc.log.step(one).expect("the step").is_undone(&doc.editor));
    // And it can be taken back again.
    assert!(undo(&mut doc, &[one, two]).changed);
    // What is undone already is left out.
    assert_eq!(undo(&mut doc, &[one, two]), Undone::default());
}

#[test]
fn all_of_an_agents_steps_go_at_once_newest_first() {
    let (mut doc, page, card) = with_card();
    let start = doc.layers();
    let (one, ()) = doc.agent(|g| set_opacity(g, &card, 0.5));
    let (two, ()) = doc.agent(|g| set_opacity(g, &card, 0.7));
    let (three, inner) = doc.agent(|g| make(g, "RECTANGLE", &card, "Inner"));
    let (four, ()) = doc.agent(|g| g.reparent_node(&inner, &page).expect("moves"));
    let (five, ()) = doc.agent(|g| g.delete_node(&card).expect("deletes"));
    assert_eq!(undo(&mut doc, &[one, two, three, four, five]).kept, []);
    assert_eq!(doc.layers(), start);
}

#[test]
fn a_made_layer_the_person_worked_on_stays() {
    let (mut doc, page, _) = with_card();
    let (step, (frame, title, line)) = doc.agent(|g| {
        let frame = make(g, "FRAME", &page, "Form");
        let title = make(g, "RECTANGLE", &frame, "Title");
        let line = make(g, "RECTANGLE", &frame, "Line");
        (frame, title, line)
    });
    doc.person(|g| rename(g, &title, "My title"));
    let undone = undo(&mut doc, &[step]);
    assert_eq!(
        undone.kept,
        [
            kept(&frame, "Form", What::Layer),
            kept(&title, "My title", What::Layer)
        ]
    );
    assert_eq!(child_names(&doc.g, &frame), ["My title"]);
    assert!(doc.g.node(&line).is_none());
}

#[test]
fn a_made_frame_the_person_put_a_layer_in_stays_with_it() {
    let (mut doc, page, card) = with_card();
    let (step, frame) = doc.agent(|g| make(g, "FRAME", &page, "Form"));
    doc.person(|g| g.reparent_node(&card, &frame).expect("moves"));
    assert_eq!(
        undo(&mut doc, &[step]).kept,
        [kept(&frame, "Form", What::Layer)]
    );
    assert_eq!(child_names(&doc.g, &frame), ["Card"]);
}

#[test]
fn deleted_layers_come_back_where_they_were() {
    let (mut doc, page, card) = with_card();
    let (first, inner) = doc.person(|g| {
        let inner = make(g, "RECTANGLE", &card, "Inner");
        let last = make(g, "FRAME", &page, "Last");
        g.insert_child_at(&last, &page, 0.0).expect("orders");
        (last, inner)
    });
    let (step, ()) = doc.agent(|g| g.delete_node(&card).expect("deletes"));
    doc.person(|g| {
        make(g, "FRAME", &page, "New");
    });
    assert_eq!(undo(&mut doc, &[step]).kept, []);
    assert_eq!(child_names(&doc.g, &page), ["Last", "Card", "New"]);
    assert_eq!(children(&doc.g, &card), [inner]);

    let (step, ()) = doc.agent(|g| g.delete_node(&card).expect("deletes"));
    doc.person(|g| g.delete_node(&first).expect("deletes"));
    assert_eq!(undo(&mut doc, &[step]).kept, []);
    assert_eq!(child_names(&doc.g, &page), ["Card", "New"]);
}

#[test]
fn a_deleted_layer_whose_parent_is_gone_stays_deleted() {
    let (mut doc, _, card) = with_card();
    let inner = doc.person(|g| make(g, "RECTANGLE", &card, "Inner"));
    let (step, ()) = doc.agent(|g| g.delete_node(&inner).expect("deletes"));
    doc.person(|g| g.delete_node(&card).expect("deletes"));
    let undone = undo(&mut doc, &[step]);
    assert_eq!(undone.kept, [kept(&inner, "Inner", What::Deleted)]);
    assert!(!undone.changed);
}

#[test]
fn a_move_goes_back_unless_the_person_moved_it_on() {
    let (mut doc, page, card) = with_card();
    let (frame, other) = doc.person(|g| {
        (
            make(g, "FRAME", &page, "Frame"),
            make(g, "FRAME", &page, "Other"),
        )
    });
    let (step, ()) = doc.agent(|g| g.reparent_node(&card, &frame).expect("moves"));
    assert_eq!(undo(&mut doc, &[step]).kept, []);
    assert_eq!(child_names(&doc.g, &page), ["Card", "Frame", "Other"]);

    let (step, ()) = doc.agent(|g| g.reparent_node(&card, &frame).expect("moves"));
    doc.person(|g| g.reparent_node(&card, &other).expect("moves"));
    let undone = undo(&mut doc, &[step]);
    assert!(
        undone.kept.contains(&kept(&card, "Card", What::Place)),
        "{undone:?}"
    );
    assert_eq!(child_names(&doc.g, &other), ["Card"]);
}

#[test]
fn an_order_goes_back_around_what_the_person_added() {
    let (mut doc, page, card) = with_card();
    doc.person(|g| {
        make(g, "FRAME", &page, "B");
        make(g, "FRAME", &page, "C");
    });
    let (step, ()) = doc.agent(|g| g.insert_child_at(&card, &page, 2.0).expect("orders"));
    let after = child_names(&doc.g, &page);
    assert_ne!(after, ["Card", "B", "C"]);
    doc.person(|g| {
        make(g, "FRAME", &page, "New");
    });
    assert_eq!(undo(&mut doc, &[step]).kept, []);
    assert_eq!(child_names(&doc.g, &page), ["Card", "B", "C", "New"]);
}

#[test]
fn a_layer_the_person_deleted_stays_deleted() {
    let (mut doc, page, card) = with_card();
    let (step, ()) = doc.agent(|g| set_opacity(g, &card, 0.5));
    doc.person(|g| g.delete_node(&card).expect("deletes"));
    assert_eq!(undo(&mut doc, &[step]), Undone::default());
    assert!(children(&doc.g, &page).is_empty());
}

#[test]
fn the_document_is_whole_after_an_undo_over_the_persons_own_work() {
    let (mut doc, page, card) = with_card();
    let mut steps = Vec::new();
    for round in 0..12 {
        let (step, _) = doc.agent(|g| {
            let frame = make(g, "FRAME", &page, "Made");
            make(g, "RECTANGLE", &frame, "Inner");
            set(g, &card, NodeField::Rotation(Slot::Value(f64::from(round))));
            if round % 3 == 0 {
                g.reparent_node(&frame, &card).expect("moves");
            }
        });
        steps.push(step);
        let last = children(&doc.g, &page).last().expect("a layer").clone();
        doc.person(|g| match round % 4 {
            0 => rename(g, &last, "Mine"),
            1 => g.delete_node(&last).expect("deletes"),
            2 => g.insert_child_at(&last, &page, 0.0).expect("orders"),
            _ => set_x(g, &card, f64::from(round)),
        });
    }
    let some: Vec<u64> = steps.iter().copied().filter(|step| step % 3 != 1).collect();
    undo(&mut doc, &some);
    for (id, node) in doc.layers() {
        for child in node.child_ids.value().into_iter().flatten() {
            let child = doc.g.node(child).expect("a child that is there");
            assert_eq!(child.parent_id.value(), Some(&Some(id.clone())));
        }
        if let Some(Some(parent)) = node.parent_id.value() {
            let times = children(&doc.g, parent)
                .iter()
                .filter(|one| **one == id)
                .count();
            assert_eq!(times, 1, "{id} in its parent");
        }
    }
}

/// The replies of the only comment thread, by who wrote them.
fn who_replied(g: &Graph) -> Vec<String> {
    let threads = g.comment_threads();
    let Some(JsValue::Object(thread)) = threads.first() else {
        panic!("a thread")
    };
    let Some(JsValue::Array(replies)) = thread.get("replies") else {
        panic!("its replies")
    };
    replies
        .iter()
        .map(|reply| match reply {
            JsValue::Object(reply) => match reply.get("author") {
                Some(JsValue::String(author)) => String::from_utf16_lossy(author),
                _ => String::new(),
            },
            _ => String::new(),
        })
        .collect()
}

fn reply(g: &mut Graph, author: &str) {
    let threads = edit_comment_thread(&g.comment_threads(), "note", "2", |thread| {
        let JsValue::Object(mut thread) = thread.clone() else {
            panic!("a thread")
        };
        let mut reply = JsObject::new();
        reply.insert("id", JsValue::string(author));
        reply.insert("author", JsValue::string(author));
        if let Some(JsValue::Array(replies)) = thread.get_mut("replies") {
            replies.push(JsValue::Object(reply));
        }
        JsValue::Object(thread)
    });
    g.write_comments(&threads).expect("writes");
}

#[test]
fn an_answer_to_a_note_goes_and_the_persons_answers_stay() {
    let (mut doc, page, card) = with_card();
    let note = NewCommentThread {
        page_id: page,
        at: (5.0, 5.0),
        node: Some(card),
        region: None,
        author: JsString::from("Person"),
        author_color: None,
        text: JsString::from("Look"),
        now: JsString::from("1"),
    };
    let note = doc.g.create_comment_thread(JsString::from("note"), note);
    doc.g
        .write_comments(&[note.expect("a note")])
        .expect("writes");

    doc.log.begin(&doc.g);
    let before = doc.g.comment_threads();
    reply(&mut doc.g, "Agent");
    let pushed = doc
        .editor
        .push_comment_edit(&mut doc.g, "Agent: reply_to_comment", before);
    assert!(pushed);
    let entry = doc.editor.undo.peek_undo(0.0).map(|entry| entry.id);
    let call = Call {
        session: "claude",
        tool: "notes",
        args: &json!({ "action": "reply" }),
        result: None,
        at: 1.0,
    };
    let step = doc.log.finish(&doc.g, call, entry).expect("a step");
    reply(&mut doc.g, "Person");

    // The history of the document takes back the agent's answer alone, and makes it again.
    doc.editor.undo_or_redo(&mut doc.g, false).expect("undoes");
    assert_eq!(who_replied(&doc.g), ["Person"]);
    doc.editor.undo_or_redo(&mut doc.g, true).expect("redoes");
    assert_eq!(who_replied(&doc.g), ["Person", "Agent"]);

    // So does the list of steps, which has nothing to say about what stayed.
    assert_eq!(
        undo(&mut doc, &[step]),
        Undone {
            changed: true,
            kept: vec![]
        }
    );
    assert_eq!(who_replied(&doc.g), ["Person"]);
    doc.editor
        .undo_or_redo(&mut doc.g, false)
        .expect("undoes that");
    assert_eq!(who_replied(&doc.g), ["Person", "Agent"]);
}
