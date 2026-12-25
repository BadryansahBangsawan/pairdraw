//! Playback shows a copy; going back there is one undo step.

mod common;

use app_agent_steps::{Moment, Playback, back_to};
use common::*;
use scene_graph::scene::reading_copy::ReadingCopy;
use std::time::Duration;

fn open(doc: &mut Document) -> Playback {
    let mut copy = ReadingCopy::start(&doc.g);
    while !copy.take(&doc.g, Duration::from_millis(5)) {}
    Playback::open(&mut doc.log, &doc.g, copy)
}

#[test]
fn every_moment_is_the_document_as_it_was_and_the_open_one_is_not_touched() {
    let mut doc = Document::new();
    let page = doc.page();
    let mut moments = vec![(Moment::Start, doc.layers())];
    let (step, card) = doc.agent(|g| make(g, "FRAME", &page, "Card"));
    moments.push((Moment::Step(step), doc.layers()));
    doc.person(|g| rename(g, &card, "Mine"));
    let (step, inner) = doc.agent(|g| make(g, "RECTANGLE", &card, "Inner"));
    moments.push((Moment::Step(step), doc.layers()));
    let (step, ()) = doc.agent(|g| g.reparent_node(&inner, &page).expect("moves"));
    moments.push((Moment::Step(step), doc.layers()));
    let (step, ()) = doc.agent(|g| g.delete_node(&card).expect("deletes"));
    moments.push((Moment::Step(step), doc.layers()));
    // Edits after the last step belong to now, not to that step.
    doc.person(|g| set_x(g, &inner, 5.0));
    moments.push((Moment::Now, doc.layers()));

    let (now, changes) = (doc.layers(), doc.editor.undo.changes());
    let mut playback = open(&mut doc);
    for from in 0..moments.len() {
        for to in 0..moments.len() {
            for at in [from, to] {
                playback.show(&doc.log, moments[at].0).expect("a moment");
                assert!(
                    layers(playback.graph()) == moments[at].1,
                    "from {from} to {to}"
                );
            }
        }
    }
    assert!(doc.layers() == now);
    assert_eq!(doc.editor.undo.changes(), changes);
}

#[test]
fn playback_goes_on_when_the_agent_works_meanwhile() {
    let mut doc = Document::new();
    let page = doc.page();
    let (first, card) = doc.agent(|g| make(g, "FRAME", &page, "Card"));
    let mut playback = open(&mut doc);
    let (later, ()) = doc.agent(|g| set_x(g, &card, 9.0));
    playback
        .show(&doc.log, Moment::Step(later))
        .expect("a moment");
    assert!(layers(playback.graph()) == doc.layers());
    let changed = playback
        .show(&doc.log, Moment::Step(first))
        .expect("a moment");
    assert_eq!(changed, [card]);
    assert_eq!(playback.show(&doc.log, Moment::Step(999)), None);
}

#[test]
fn back_to_here_is_one_undo_step() {
    let mut doc = Document::new();
    let page = doc.page();
    let (step, card) = doc.agent(|g| make(g, "FRAME", &page, "Card"));
    let then = doc.layers();
    doc.agent(|g| {
        make(g, "RECTANGLE", &card, "Inner");
        set_opacity(g, &card, 0.5);
    });
    doc.person(|g| g.delete_node(&card).expect("deletes"));
    let now = doc.layers();
    let moment = Moment::Step(step);
    let back = |doc: &mut Document| {
        back_to(
            &mut doc.log,
            &mut doc.editor,
            &mut doc.g,
            moment,
            "Back to here",
        )
        .expect("goes back")
    };
    assert!(back(&mut doc));
    assert!(doc.layers() == then);
    assert!(!back(&mut doc), "it is there already");
    doc.editor.undo_or_redo(&mut doc.g, false).expect("undoes");
    assert!(doc.layers() == now);
}
