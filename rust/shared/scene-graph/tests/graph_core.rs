//! The typed graph core (`scene_graph::scene`) against `graph.ts` behaviour, through its commands,
//! readers and journal. Expected values were checked with the TS graph under node.

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::{Delivery, Graph, IdGen, NodeEvent};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, decode_node_patch};

fn counter() -> IdGen {
    let mut n = 0;
    Rc::new(RefCell::new(move |_: &Graph| {
        n += 1;
        format!("0:{n}")
    }))
}

fn graph() -> Graph {
    let mut g = Graph::new(counter()).unwrap_or_else(|e| panic!("{e}"));
    g.drain();
    g
}

fn id(text: &str) -> JsString {
    JsString::from(text)
}

fn patch(text: &str) -> NodePatch {
    decode_node_patch(text).unwrap_or_else(|e| panic!("{e}"))
}

fn ok<T>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|e| panic!("{e}"))
}

fn x_of(g: &Graph, node: &str) -> Option<f64> {
    g.node(&id(node)).and_then(|n| n.x.value().copied())
}

#[test]
fn starts_with_a_root_and_a_page() {
    let g = graph();
    assert_eq!(g.root_id(), &id("0:1"));
    assert_eq!(g.get_pages(false), vec![id("0:2")]);
    let page = g.node(&id("0:2")).unwrap_or_else(|| panic!("no page"));
    assert_eq!(page.name.value(), Some(&id("Page 1")));
    assert_eq!(page.parent_id, Field::Value(Some(id("0:1"))));
}

#[test]
fn create_reports_the_parent_before_and_the_node_after() {
    let mut g = graph();
    let observer = g.observe_node_changes();
    let made = ok(g.create_node("RECTANGLE", &id("0:2"), &patch(r#"{"x":5}"#)));
    assert_eq!(made, id("0:3"));
    let kinds: Vec<String> = g
        .drain()
        .iter()
        .map(|(d, _)| match d {
            Delivery::Before { observer: o, node } => {
                assert_eq!(*o, observer);
                format!(
                    "before {}",
                    node.id.value().map(ToString::to_string).unwrap_or_default()
                )
            }
            Delivery::ObserverCreated { .. } => "observer created".into(),
            Delivery::Node(NodeEvent::Created(node)) => format!("created x={:?}", node.x.value()),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        ["before 0:2", "observer created", "created x=Some(5.0)"]
    );
    assert_eq!(g.get_children(&id("0:2")), vec![id("0:3")]);
}

#[test]
fn create_refuses_a_missing_parent_and_a_slice() {
    let mut g = graph();
    assert_eq!(
        g.create_node("FRAME", &id("nope"), &NodePatch::default()),
        Err("Error: Parent \"nope\" does not exist".into())
    );
    let slice = ok(g.create_node("SLICE", &id("0:2"), &NodePatch::default()));
    assert_eq!(
        g.create_node("FRAME", &slice, &NodePatch::default()),
        Err("Error: Cannot add a layer to a slice: a slice is an export region.".into())
    );
}

#[test]
fn update_drops_undefined_and_marks_edited_fields() {
    let mut g = graph();
    let rect = ok(g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default()));
    g.drain();
    ok(g.update_node(&rect, patch(r#"{"name":{"$undefined":true},"y":7,"x":3}"#)));
    let events = g.drain();
    let Some((Delivery::Node(NodeEvent::Updated(target, changes)), _)) = events.last() else {
        panic!("no update: {events:?}");
    };
    assert_eq!(target, &rect);
    let keys: Vec<&str> = changes.0.iter().map(NodeField::name).collect();
    assert_eq!(keys, ["y", "x"]);
    let marks: Vec<String> = g
        .take_source_marks()
        .iter()
        .map(|(_, f)| f.to_string())
        .collect();
    assert_eq!(marks, ["y", "x"]);
}

#[test]
fn a_page_cannot_hold_auto_layout() {
    let mut g = graph();
    assert_eq!(
        g.update_node(&id("0:2"), patch(r#"{"layoutMode":"VERTICAL"}"#)),
        Err("CanvasLayoutError: A page cannot hold auto layout (layoutMode was set on 0:2). Set auto layout on a frame inside the page.".into())
    );
}

#[test]
fn restore_removes_absent_fields() {
    let mut g = graph();
    let rect = ok(g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default()));
    ok(g.restore_node_properties(&rect, patch(r#"{"x":1}"#), &["opacity".to_owned()]));
    let node = g.node(&rect).unwrap_or_else(|| panic!("gone"));
    assert_eq!(node.opacity, Field::Absent);
    assert_eq!(node.x.value(), Some(&1.0));
}

#[test]
fn reparent_keeps_the_canvas_position() {
    let mut g = graph();
    let frame = ok(g.create_node("FRAME", &id("0:2"), &patch(r#"{"x":100,"y":50}"#)));
    let rect = ok(g.create_node("RECTANGLE", &id("0:2"), &patch(r#"{"x":130,"y":70}"#)));
    ok(g.reparent_node(&rect, &frame));
    assert_eq!(x_of(&g, &rect.to_string()), Some(30.0));
    assert_eq!(g.get_absolute_position(&rect), (130.0, 70.0));
}

#[test]
fn insert_takes_a_negative_index_as_splice_does() {
    let mut g = graph();
    let a = ok(g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default()));
    let b = ok(g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default()));
    let c = ok(g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default()));
    g.drain();
    ok(g.insert_child_at(&c, &id("0:2"), -1.0));
    assert_eq!(g.get_children(&id("0:2")), vec![a, c.clone(), b]);
    let reordered = g.drain().into_iter().find_map(|(d, _)| match d {
        Delivery::Node(NodeEvent::Reordered(_, _, at, _)) => Some(at),
        _ => None,
    });
    assert_eq!(reordered, Some(-1.0));
}

#[test]
fn delete_goes_children_first_and_leaves_the_cached_position() {
    let mut g = graph();
    let frame = ok(g.create_node("FRAME", &id("0:2"), &patch(r#"{"x":10}"#)));
    let child = ok(g.create_node("RECTANGLE", &frame, &NodePatch::default()));
    assert_eq!(g.get_absolute_position(&frame), (10.0, 0.0));
    g.drain();
    ok(g.delete_node(&frame));
    let deleted: Vec<JsString> = g
        .drain()
        .into_iter()
        .filter_map(|(d, _)| match d {
            Delivery::Node(NodeEvent::Deleted(id, _)) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(deleted, vec![child, frame.clone()]);
    assert_eq!(g.get_absolute_position(&frame), (10.0, 0.0));
}

#[test]
fn clone_copies_children_and_clears_the_status() {
    let mut g = graph();
    let frame = ok(g.create_node("FRAME", &id("0:2"), &patch(r#"{"status":"done"}"#)));
    ok(g.create_node("TEXT", &frame, &NodePatch::default()));
    let copy = ok(g.clone_tree(&frame, &id("0:2"), &patch(r#"{"x":40}"#)))
        .unwrap_or_else(|| panic!("no copy"));
    let node = g.node(&copy).unwrap_or_else(|| panic!("gone"));
    assert_eq!(node.status, Field::Value(None));
    assert_eq!(node.x.value(), Some(&40.0));
    let edited = node
        .source
        .value()
        .map(|s| s.edited_fields.clone())
        .unwrap_or_default();
    assert_eq!(edited, vec![id("status")]);
    assert_eq!(g.count_descendants(&copy), 1.0);
}

#[test]
fn a_preview_that_changes_nothing_is_not_applied() {
    let mut g = graph();
    let rect = ok(g.create_node("RECTANGLE", &id("0:2"), &patch(r#"{"x":5,"y":6}"#)));
    ok(g.update_node_position_preview(&rect, 5.0, 6.0));
    assert_eq!(g.position_preview_version(), 0.0);
    ok(g.update_node_position_preview(&rect, 9.0, 6.0));
    assert_eq!(g.position_preview_version(), 1.0);
    assert_eq!(x_of(&g, &rect.to_string()), Some(9.0));
}

#[test]
fn layout_publishes_its_updates_once_it_ends() {
    let mut g = graph();
    let rect = ok(g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default()));
    g.drain();
    ok(g.with_layout_mutations(|g| {
        g.update_node(&rect, patch(r#"{"x":1}"#))?;
        g.update_node(&rect, patch(r#"{"x":0,"y":2}"#))
    }));
    let updates: Vec<(String, bool)> = g
        .drain()
        .into_iter()
        .filter_map(|(d, flags)| match d {
            Delivery::Node(NodeEvent::Updated(_, changes)) => Some((
                changes
                    .0
                    .iter()
                    .map(NodeField::name)
                    .collect::<Vec<_>>()
                    .join(","),
                flags.layout,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(updates, [("y".to_owned(), true)]);
}

#[test]
fn buffered_events_go_out_after_the_action() {
    let mut g = graph();
    let made = ok(g.with_buffered_events(|g| {
        let made = g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default())?;
        g.update_node(&made, patch(r#"{"name":"later"}"#))?;
        Ok(made)
    }));
    let created = g.drain().into_iter().find_map(|(d, _)| match d {
        Delivery::Node(NodeEvent::Created(node)) => Some(node),
        _ => None,
    });
    let created = created.unwrap_or_else(|| panic!("no created event"));
    assert_eq!(created.id.value(), Some(&made));
    assert_eq!(created.name.value(), Some(&id("later")));
}

#[test]
fn events_sink_journals_nothing() {
    let seen = Rc::new(RefCell::new(0usize));
    let counted = Rc::clone(&seen);
    let sink: scene_graph::scene::Sink = Box::new(move |_: &Delivery, _| {
        *counted.borrow_mut() += 1;
        Ok(())
    });
    let mut g = Graph::with_events_sink(counter(), sink).unwrap_or_else(|e| panic!("{e}"));
    let start = *seen.borrow();
    let layer = ok(g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default()));
    ok(g.update_node(&layer, patch(r#"{"x":4}"#)));
    assert!(*seen.borrow() > start);
    assert!(g.drain().is_empty());
}

#[test]
fn outside_edits_pause_change_observers() {
    let mut g = graph();
    g.observe_node_changes();
    ok(g.run_outside_edits(|g| g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default())));
    let befores = g
        .drain()
        .iter()
        .filter(|(d, _)| matches!(d, Delivery::Before { .. }))
        .count();
    assert_eq!(befores, 0);
}

#[test]
fn a_generator_of_taken_ids_runs_out() {
    let mut g = graph();
    let taken: IdGen = Rc::new(RefCell::new(|g: &Graph| g.root_id().to_string()));
    let result = g.apply_imported_state_during(Some(taken), |g| {
        g.create_node("RECTANGLE", &id("0:2"), &NodePatch::default())
    });
    assert_eq!(
        result,
        Err("Error: The ID generator only returned IDs that are in use".into())
    );
}

#[test]
fn strokes_set_the_layer_line_fields() {
    let mut g = graph();
    let line = ok(g.create_node("LINE", &id("0:2"), &NodePatch::default()));
    let strokes = r#"{"strokes":[{"color":{"r":0,"g":0,"b":1,"a":1},"weight":2,"opacity":1,"visible":true,"align":"CENTER","type":"SOLID"}]}"#;
    ok(g.update_node(&line, patch(strokes)));
    let node = g.node(&line).unwrap_or_else(|| panic!("gone"));
    assert_eq!(node.stroke_weight.value(), Some(&2.0));
    let cap = node
        .strokes
        .value()
        .and_then(|s| s.first())
        .map(|s| s.cap.value().map(|c| c.as_str()));
    assert_eq!(cap, Some(Some("NONE")));
    assert!(matches!(node.fills, Field::Value(_)));
}

/// A file can nest thousands of layers, and each is placed against its parent's world matrix.
#[test]
fn deep_world_matrices_cost_their_depth_and_end_at_a_cycle() {
    let mut g = graph();
    let mut chain = vec![id("0:2")];
    for _ in 0..4000 {
        let parent = chain.last().cloned().unwrap_or_else(|| panic!("no parent"));
        chain.push(ok(g.create_node("FRAME", &parent, &patch(r#"{"x":1}"#))));
    }
    let world_x = |g: &Graph, node: &JsString| {
        let node = g.node(node).unwrap_or_else(|| panic!("no node"));
        g.world_matrix_of(node)[2]
    };
    let started = std::time::Instant::now();
    for (depth, node) in chain.iter().enumerate() {
        assert_eq!(world_x(&g, node), depth as f64);
    }
    let took = started.elapsed();
    assert!(took.as_secs() < 10, "{took:?}");

    // A layer that is its own ancestor, far down: each of the loop is counted once.
    let (top, bottom) = (chain[1].clone(), chain[100].clone());
    if let Some(node) = g.node_mut(&top) {
        node.parent_id = Field::Value(Some(bottom.clone()));
    }
    assert_eq!(world_x(&g, &bottom), 100.0);
}

/// A file of nested groups has each of them fitted once, however many are asked about.
#[test]
fn deep_groups_are_fitted_without_walking_up_from_each_again() {
    let mut g = graph();
    let mut groups = vec![ok(g.create_node(
        "GROUP",
        &id("0:2"),
        &NodePatch::default(),
    ))];
    for _ in 1..6000 {
        let parent = groups
            .last()
            .cloned()
            .unwrap_or_else(|| panic!("no parent"));
        groups.push(ok(g.create_node("GROUP", &parent, &NodePatch::default())));
    }
    let mut fits = 0.0;
    let started = std::time::Instant::now();
    ok(g.fit_enclosing_groups(&groups, &mut fits));
    let took = started.elapsed();
    // Innermost first: each is empty once the one in it is gone.
    assert_eq!(fits, 6000.0);
    assert!(groups.iter().all(|group| g.node(group).is_none()));
    assert!(took.as_secs() < 10, "{took:?}");
}
