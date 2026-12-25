//! Variables an agent made or changed go back like layers do.

mod common;

use app_agent_steps::{Moment, Playback, What, back_to, undo_steps};
use common::*;
use scene_graph::scene::Graph;
use scene_graph::scene::reading_copy::ReadingCopy;
use scene_graph::scene::variables::VarType;
use scene_graph::types::JsString;
use std::time::Duration;

fn variable(g: &mut Graph, collection: &JsString, name: &str) -> JsString {
    g.create_variable(name.into(), VarType::Float, collection.clone(), None)
        .expect("a variable")
}

fn rename_variable(g: &mut Graph, id: &JsString, name: &str) {
    let mut one = g.vars().variables()[id].clone();
    one.name = name.into();
    g.add_variable(one).expect("replaces");
}

fn names(g: &Graph) -> Vec<String> {
    let all = g.vars().variables().values();
    all.map(|one| one.name.to_string()).collect()
}

#[test]
fn made_and_changed_variables_go_back_and_the_persons_stay() {
    let mut doc = Document::new();
    let (space, size) = doc.person(|g| {
        let theme = g.create_collection("Theme".into()).expect("a collection");
        (variable(g, &theme, "space"), variable(g, &theme, "size"))
    });
    let theme = doc.g.vars().variables()[&space].collection_id.clone();
    let (step, _) = doc.agent(|g| {
        rename_variable(g, &space, "gap");
        rename_variable(g, &size, "big");
        variable(g, &theme, "new")
    });
    doc.person(|g| rename_variable(g, &size, "mine"));
    let undone =
        undo_steps(&mut doc.log, &mut doc.editor, &mut doc.g, &[step], "Undo").expect("undoes");
    assert_eq!(names(&doc.g), ["space", "mine"]);
    assert_eq!(undone.kept.len(), 1, "{undone:?}");
    assert_eq!(
        (&undone.kept[0].what, undone.kept[0].name.as_str()),
        (&What::Variable, "mine")
    );
    assert_eq!(doc.g.vars().collections()[&theme].variable_ids.len(), 2);
}

#[test]
fn a_made_variable_the_person_changed_keeps_the_whole_change() {
    let mut doc = Document::new();
    let theme = doc.person(|g| g.create_collection("Theme".into()).expect("a collection"));
    let (step, made) = doc.agent(|g| variable(g, &theme, "new"));
    doc.person(|g| rename_variable(g, &made, "mine"));
    let undone =
        undo_steps(&mut doc.log, &mut doc.editor, &mut doc.g, &[step], "Undo").expect("undoes");
    assert_eq!(names(&doc.g), ["mine"]);
    assert!(!undone.changed && !undone.kept.is_empty());
}

#[test]
fn variables_play_back_and_come_back_too() {
    let mut doc = Document::new();
    let theme = doc.person(|g| g.create_collection("Theme".into()).expect("a collection"));
    let (step, made) = doc.agent(|g| variable(g, &theme, "one"));
    doc.agent(|g| rename_variable(g, &made, "two"));
    let mut copy = ReadingCopy::start(&doc.g);
    while !copy.take(&doc.g, Duration::from_millis(5)) {}
    let mut playback = Playback::open(&mut doc.log, &doc.g, copy);
    for (moment, expected) in [
        (Moment::Start, vec![]),
        (Moment::Step(step), vec!["one"]),
        (Moment::Now, vec!["two"]),
    ] {
        playback.show(&doc.log, moment).expect("a moment");
        assert_eq!(names(playback.graph()), expected);
    }
    let moment = Moment::Step(step);
    assert!(back_to(&mut doc.log, &mut doc.editor, &mut doc.g, moment, "Back").expect("goes back"));
    assert_eq!(names(&doc.g), ["one"]);
    doc.editor.undo_or_redo(&mut doc.g, false).expect("undoes");
    assert_eq!(names(&doc.g), ["two"]);
}
