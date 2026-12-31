//! A session steps through its own changes only.

mod common;

use app_agent_steps::{History, Stepped, What};
use common::*;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::json;

#[derive(Default)]
struct Shared {
    history: History,
}

impl Shared {
    fn call<T>(
        &mut self,
        doc: &mut Document,
        session: &str,
        edit: impl FnOnce(&mut Graph) -> T,
    ) -> (u64, T) {
        let since = doc.editor.undo.last_id();
        let (step, made) = doc.agent_call(session, "batch_update", json!({}), edit);
        self.history.made(session, &doc.editor, since);
        (step.expect("a step"), made)
    }

    fn undo(&mut self, doc: &mut Document, session: &str) -> Result<Stepped, String> {
        self.history
            .undo(&mut doc.log, &mut doc.editor, &mut doc.g, session)
    }

    fn redo(&mut self, doc: &mut Document, session: &str) -> Result<Stepped, String> {
        self.history
            .redo(&mut doc.log, &mut doc.editor, &mut doc.g, session)
    }
}

fn layers_named(doc: &Document) -> Vec<String> {
    let page = doc.node(&doc.page()).clone();
    let children = page.child_ids.value().cloned().unwrap_or_default();
    children.iter().map(|id| name(doc.node(id))).collect()
}

fn makes(doc: &Document, called: &'static str) -> impl FnOnce(&mut Graph) -> JsString + 'static {
    let page = doc.page();
    move |g: &mut Graph| make(g, "FRAME", &page, called)
}

#[test]
fn a_change_undone_before_somebody_went_on_comes_back_where_it_was() {
    let mut doc = Document::new();
    let mut shared = Shared::default();
    let edit = makes(&doc, "One");
    let (one, _) = shared.call(&mut doc, "a", edit);
    let edit = makes(&doc, "Two");
    shared.call(&mut doc, "a", edit);
    let edit = makes(&doc, "Three");
    shared.call(&mut doc, "b", edit);
    for _ in 0..2 {
        let undone = shared.undo(&mut doc, "a").expect("undoes");
        assert!(undone.label.is_some() && undone.kept.is_empty());
    }
    assert_eq!(layers_named(&doc), ["Three"]);
    assert_eq!(shared.undo(&mut doc, "a"), Ok(Stepped::default()));
    // What b makes now takes the ordinary way back from the history.
    let edit = makes(&doc, "Four");
    shared.call(&mut doc, "b", edit);
    let step = doc.log.step(one).expect("the step");
    assert!(step.is_undone(&doc.editor));
    for _ in 0..2 {
        assert!(shared.redo(&mut doc, "a").expect("again").label.is_some());
    }
    assert_eq!(layers_named(&doc), ["One", "Two", "Three", "Four"]);
    let step = doc.log.step(one).expect("the step");
    assert!(!step.is_undone(&doc.editor));
    assert_eq!(shared.redo(&mut doc, "a"), Ok(Stepped::default()));
}

/// An undone step stays undone in the list of the agent once a new change took its way back.
#[test]
fn an_undone_step_does_not_count_as_there_when_its_way_back_is_gone() {
    let mut doc = Document::new();
    let edit = makes(&doc, "One");
    let (one, _) = doc.agent(edit);
    doc.editor.undo_or_redo(&mut doc.g, false).expect("undoes");
    let edit = makes(&doc, "Two");
    doc.person(edit);
    let step = doc.log.step(one).expect("the step");
    assert!(step.is_undone(&doc.editor));
}

#[test]
fn what_another_session_changed_since_stays_and_is_told() {
    let mut doc = Document::new();
    let mut shared = Shared::default();
    let page = doc.page();
    let card = doc.person(|g| make(g, "FRAME", &page, "Card"));
    shared.call(&mut doc, "a", |g| {
        set_opacity(g, &card, 0.5);
        set_x(g, &card, 10.0);
    });
    shared.call(&mut doc, "b", |g| set_opacity(g, &card, 0.9));
    let undone = shared.undo(&mut doc, "a").expect("undoes");
    assert_eq!(undone.kept.len(), 1);
    assert_eq!(undone.kept[0].what, What::Property("opacity"));
    let node = doc.node(&card);
    assert_eq!((number(&node.opacity), number(&node.x)), (0.9, 0.0));
    // Below that is the person's card.
    let refused = shared.undo(&mut doc, "a").expect_err("not the person's");
    assert!(refused.contains("made in the editor"), "{refused}");
    assert_eq!(layers_named(&doc), ["Card"]);
}
