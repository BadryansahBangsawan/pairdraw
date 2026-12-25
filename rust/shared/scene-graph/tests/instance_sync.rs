//! What the first sync of an instance keeps of its copied layers, against `instances/sync.ts`.
//! Expected values come from the TS script driver (`rust/parity/scene-graph/instances.ts`).

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::fields::get;
use scene_graph::scene::values::value_text;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, NodePatch, decode_node_patch};

fn graph() -> Graph {
    let mut n = 0;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        n += 1;
        format!("0:{n}")
    }));
    Graph::new(ids).unwrap_or_else(|e| panic!("{e}"))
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

/// A field of a layer as marker JSON.
fn shown(g: &Graph, node: &str, field: &str) -> String {
    g.node(&id(node))
        .and_then(|n| get(n, field))
        .map_or_else(|| "absent".to_owned(), |f| value_text(&f))
}

fn edited(g: &Graph, node: &str) -> Vec<String> {
    g.node(&id(node))
        .and_then(|n| n.source.value())
        .map(|s| s.edited_fields.iter().map(ToString::to_string).collect())
        .unwrap_or_default()
}

/// Component `0:3` holding one layer `0:4`, and its instance `0:5` holding the copy `0:6`.
fn component_with(kind: &str, layer: &str) -> Graph {
    let mut g = graph();
    ok(g.create_node("COMPONENT", &id("0:2"), &patch(r#"{"name":"Card"}"#)));
    ok(g.create_node(kind, &id("0:3"), &patch(layer)));
    ok(g.create_instance(&id("0:3"), &id("0:2"), &NodePatch::default()));
    g
}

fn sync_after(g: &mut Graph, node: &str, changes: &str) {
    ok(g.update_node(&id(node), patch(changes)));
    ok(g.sync_instances(&id("0:3")));
}

#[test]
fn a_formatted_range_keeps_its_saved_glyphs_picture_and_path() {
    let mut g = component_with(
        "TEXT",
        r#"{"text":"hello world","width":80,"height":20,"styleRuns":[{"start":0,"length":5,"style":{"fontWeight":700}}],"derivedTextGlyphs":[{"commandsBlob":{"$bytes":[1,0,0,0,0,0,0,0,0]},"x":0,"y":0,"fontSize":12,"firstCharacter":0}],"textPicture":{"$bytes":[1,2,3]},"textPathData":{"forward":true,"network":{"regions":[],"segments":[{"end":1,"start":0,"tangentEnd":{"x":0,"y":0},"tangentStart":{"x":0,"y":0}}],"vertices":[{"x":0,"y":0},{"x":80,"y":0}]},"normalizedSize":{"x":80,"y":20},"tValue":0}}"#,
    );
    sync_after(&mut g, "0:3", r#"{"opacity":0.5}"#);
    assert!(shown(&g, "0:6", "derivedTextGlyphs").starts_with("[{"));
    assert_eq!(shown(&g, "0:6", "textPicture"), r#"{"$bytes":[1,2,3]}"#);
    assert!(shown(&g, "0:6", "textPathData").starts_with(r#"{"forward":true"#));
    assert_eq!(edited(&g, "0:6"), Vec::<String>::new());
}

#[test]
fn a_copy_of_a_formatted_text_keeps_its_own_height() {
    let mut g = component_with(
        "TEXT",
        r#"{"text":"Title","width":90,"height":20,"textAutoResize":"HEIGHT","styleRuns":[{"start":0,"length":4,"style":{"textDecoration":"UNDERLINE"}}]}"#,
    );
    sync_after(
        &mut g,
        "0:4",
        r#"{"text":"typed more words here that wrap","height":60}"#,
    );
    assert_eq!(
        shown(&g, "0:6", "text"),
        r#""typed more words here that wrap""#
    );
    assert_eq!(shown(&g, "0:6", "height"), "20");
    assert_eq!(edited(&g, "0:6"), ["text"]);
}

#[test]
fn a_layout_grid_without_a_colour_marks_the_copy_edited() {
    let mut g = component_with(
        "FRAME",
        r#"{"layoutGrids":[{"pattern":"GRID","sectionSize":8}]}"#,
    );
    assert_eq!(
        shown(&g, "0:6", "layoutGrids"),
        r#"[{"color":{"$undefined":true},"pattern":"GRID","sectionSize":8}]"#
    );
    sync_after(&mut g, "0:3", r#"{"opacity":0.5}"#);
    assert_eq!(edited(&g, "0:6"), ["layoutGrids"]);
}
