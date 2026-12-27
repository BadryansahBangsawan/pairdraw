//! The handles of text on a path sit around its lettering (`geometry/selection.ts`,
//! `selectionHandleRect`), where they are drawn, not around the layer's own box.

use std::cell::RefCell;
use std::rc::Rc;

use canvas_input::gesture::Gesture;
use core_editor::Editor;
use core_editor::canvas_input::Pointer;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::decode_node_patch;

const PATH_TEXT: &str = r#"{"x":100,"y":100,"width":100,"height":40,"text":"Round",
"textPathBox":{"x":0,"y":-60,"width":200,"height":65},
"textPathData":{"forward":true,"normalizedSize":{"x":400,"y":130},"tValue":0.5,"network":{
"vertices":[{"x":20,"y":90},{"x":360,"y":90}],
"segments":[{"start":0,"end":1,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}}],
"regions":[]}}}"#;

fn at(x: f64, y: f64) -> Pointer {
    Pointer {
        cx: x,
        cy: y,
        sx: x,
        sy: y,
        ..Pointer::default()
    }
}

#[test]
fn text_on_a_path_is_resized_by_the_corners_of_its_lettering() {
    let mut next = 0u64;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        next += 1;
        format!("0:{next}")
    }));
    let mut graph = Graph::new(ids).expect("graph");
    let mut editor = Editor::new(&graph).expect("editor");
    let page = editor.state.current_page_id.clone();
    let patch = decode_node_patch(PATH_TEXT).expect("fields");
    let id = graph.create_node("TEXT", &page, &patch).expect("text");
    editor
        .select(&graph, std::slice::from_ref(&id), false)
        .expect("select");

    let mut gesture = Gesture::new();
    let mut cursor = |x: f64, y: f64| {
        gesture
            .hover(&mut editor, &mut graph, &at(x, y))
            .expect("hover");
        gesture.cursor.clone()
    };
    let corner = cursor(300.0, 105.0).expect("a cursor over the corner of the lettering");
    assert!(corner.contains("svg"), "the resize cursor, not {corner}");
    assert_ne!(cursor(200.0, 140.0), Some(corner), "the layer's own corner");

    gesture
        .press(&mut editor, &mut graph, at(300.0, 105.0))
        .expect("press");
    gesture
        .move_to(&mut editor, &mut graph, at(350.0, 125.0))
        .expect("move");
    gesture.release(&mut editor, &mut graph).expect("release");
    let node = graph.node(&id).expect("text");
    let size = |value: Option<&f64>| value.copied().unwrap_or(0.0);
    assert_eq!(
        [size(node.width.value()), size(node.height.value())],
        [150.0, 60.0]
    );
}
