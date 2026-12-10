//! The S2 readers of `scene_graph::scene` (hit testing, bounds, group fits) on a small tree.
//! Expected values were checked with `rust/parity/scene-graph/spatial.ts` under node.

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, decode_node_patch};

fn counter() -> IdGen {
    let mut n = 0;
    Rc::new(RefCell::new(move |_: &Graph| {
        n += 1;
        format!("0:{n}")
    }))
}

fn id(text: &str) -> JsString {
    JsString::from(text)
}

fn ok<T>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|e| panic!("{e}"))
}

/// A frame "0:3" holding a rectangle "0:4" and a group "0:5" around a rectangle "0:6".
fn tree() -> Graph {
    let mut g = ok(Graph::new(counter()));
    for (kind, parent, fields) in [
        ("FRAME", "0:2", r#"{"width":100,"height":100}"#),
        (
            "RECTANGLE",
            "0:3",
            r#"{"x":10,"y":10,"width":20,"height":20}"#,
        ),
        ("GROUP", "0:3", r#"{"x":0,"y":0,"width":5,"height":5}"#),
        (
            "RECTANGLE",
            "0:5",
            r#"{"x":40,"y":50,"width":10,"height":20}"#,
        ),
    ] {
        let fields = ok(decode_node_patch(fields));
        ok(g.create_node(kind, &id(parent), &fields));
    }
    g.drain();
    g
}

#[test]
fn hits_the_layer_under_the_point() {
    let mut g = tree();
    assert_eq!(ok(g.hit_test_deep(15.0, 15.0, None, 0.0)), Some(id("0:4")));
    assert_eq!(ok(g.hit_test(90.0, 90.0, None)), None);
    assert!(g.is_open_container(&id("0:3")));
    let rect = Bounds {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 100.0,
    };
    assert_eq!(
        g.hit_test_deep_in_rect(&rect, &id("0:2")),
        vec![id("0:4"), id("0:6")]
    );
}

#[test]
fn fits_a_group_to_its_layers_and_undoes_it() {
    let mut g = tree();
    let mut fits = 0.0;
    let fit = ok(g.fit_enclosing_groups(&[id("0:5")], &mut fits));
    assert_eq!(fits, 1.0);
    let group = g
        .node(&id("0:5"))
        .map(|n| (n.x.value().copied(), n.width.value().copied()));
    assert_eq!(group, Some((Some(40.0), Some(10.0))));
    let child = g.node(&id("0:6")).and_then(|n| n.x.value().copied());
    assert_eq!(child, Some(0.0));
    let Some(fit) = fit else {
        panic!("the group moved, so there is a fit")
    };
    ok(g.undo_group_fit(&fit));
    let group = g.node(&id("0:5")).and_then(|n| n.width.value().copied());
    assert_eq!(group, Some(5.0));
}
