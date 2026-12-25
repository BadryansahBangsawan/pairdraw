//! What counts as a step and what it says about itself.

mod common;

use app_agent_steps::Verb;
use common::*;
use serde_json::json;

#[test]
fn every_changing_call_is_a_step_with_its_name_place_and_time() {
    let mut doc = Document::new();
    let page = doc.page();
    let (step, checkout) = doc.agent(|g| {
        let frame = make(g, "FRAME", &page, "Checkout");
        make(g, "RECTANGLE", &frame, "Card");
        frame
    });
    let made = doc.log.step(step).expect("the step").clone();
    assert_eq!(made.name(), "Made the frame Checkout");
    assert_eq!((made.detail(), made.at), (None, 1000.0));
    assert_eq!(
        (made.session.as_str(), made.page.as_ref()),
        ("claude", Some(&page))
    );
    assert_eq!(made.layers[0], checkout);

    let place = json!({"action": "generate"});
    let (step, _) = doc.agent_call("gemini", "image_ai", place, |g| {
        make(g, "RECTANGLE", &checkout, "Photo");
        make(g, "RECTANGLE", &checkout, "Logo");
        make(g, "RECTANGLE", &checkout, "Map");
    });
    let placed = doc.log.step(step.expect("a step")).expect("the step");
    assert_eq!(
        (placed.name().as_str(), placed.detail()),
        ("Placed 3 items", Some("Checkout"))
    );

    let card = children(&doc.g, &checkout)[0].clone();
    let (moved, ()) = doc.agent(|g| set_x(g, &card, 40.0));
    let (changed, ()) = doc.agent(|g| set_opacity(g, &card, 0.5));
    let (removed, ()) = doc.agent(|g| g.delete_node(&card).expect("deletes"));
    let names: Vec<String> = [moved, changed, removed]
        .iter()
        .map(|id| doc.log.step(*id).expect("the step").name())
        .collect();
    assert_eq!(names, ["Moved Card", "Changed Card", "Removed Card"]);
    assert_eq!(
        doc.log.step(removed).expect("the step").detail(),
        Some("Checkout")
    );
}

#[test]
fn calls_that_neither_change_nor_read_layers_are_no_steps() {
    let mut doc = Document::new();
    let (step, ()) = doc.agent_call("claude", "fonts", json!({"action": "list"}), |_| {});
    assert_eq!(step, None);
    let (step, ()) = doc.agent_call("claude", "delete_node", json!({"id": "9:9"}), |_| {});
    assert_eq!(step, None);
    assert_eq!(doc.log.steps().count(), 0);
}

#[test]
fn a_run_of_readings_is_one_step() {
    let mut doc = Document::new();
    let page = doc.page();
    let (home, detail) = doc.person(|g| {
        (
            make(g, "FRAME", &page, "Home"),
            make(g, "FRAME", &page, "Detail"),
        )
    });
    let read = |doc: &mut Document, session: &str, id: &str| {
        doc.agent_call(session, "describe", json!({ "id": id }), |_| {})
            .0
    };
    let first = read(&mut doc, "claude", &home.to_string());
    assert_eq!(read(&mut doc, "claude", &detail.to_string()), first);
    // Its page is where it is, not a layer it read.
    assert_eq!(read(&mut doc, "claude", &page.to_string()), None);
    assert_ne!(read(&mut doc, "gemini", &home.to_string()), first);
    let steps: Vec<(String, Verb, bool)> = doc
        .log
        .steps()
        .map(|step| (step.name(), step.verb, step.changed))
        .collect();
    assert_eq!(
        steps,
        [
            ("Read Home and Detail".to_owned(), Verb::Read, false),
            ("Read the frame Home".to_owned(), Verb::Read, false)
        ]
    );
}

#[test]
fn what_the_person_does_between_two_calls_is_not_the_agents() {
    let mut doc = Document::new();
    let page = doc.page();
    let (_, card) = doc.agent(|g| make(g, "FRAME", &page, "Card"));
    doc.person(|g| rename(g, &card, "Mine"));
    let (step, other) = doc.agent(|g| make(g, "FRAME", &page, "Other"));
    let step = doc.log.step(step).expect("the step");
    assert_eq!(step.name(), "Made the frame Other");
    assert_eq!(
        (&step.layers, step.page.as_ref()),
        (&vec![other], Some(&page))
    );
}

#[test]
fn a_step_undone_in_the_history_says_so() {
    let mut doc = Document::new();
    let page = doc.page();
    let (step, _) = doc.agent(|g| make(g, "FRAME", &page, "Card"));
    let undone = |doc: &Document| doc.log.step(step).expect("the step").is_undone(&doc.editor);
    assert!(!undone(&doc));
    doc.editor.undo_or_redo(&mut doc.g, false).expect("undoes");
    assert!(undone(&doc));
    doc.editor.undo_or_redo(&mut doc.g, true).expect("redoes");
    assert!(!undone(&doc));
}
