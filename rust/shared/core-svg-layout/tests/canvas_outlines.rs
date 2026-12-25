//! The outlines the canvas builds, in the SVG export: a text layer inside a boolean, and a frame
//! that masks with its stroke. The expected markup is what the TS CLI exports for the same layers.

use std::cell::RefCell;
use std::rc::Rc;

use core_font_host::FontHost;
use core_svg_export::SvgExportOptions;
use core_svg_layout::render_nodes_to_laid_out_svg;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, decode_node_patch};

const BLACK: &str =
    r#"[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"opacity":1,"visible":true}]"#;

fn empty_graph() -> (Graph, JsString) {
    let mut counter = 0u64;
    let graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("0:{counter}")
    })))
    .expect("graph");
    let page = graph.get_pages(false)[0].clone();
    (graph, page)
}

fn add(graph: &mut Graph, parent: &JsString, kind: &str, props: &str) -> JsString {
    let patch = decode_node_patch(props).expect("the patch reads");
    graph.create_node(kind, parent, &patch).expect("a node")
}

fn svg(graph: &Graph, page: &JsString, id: JsString) -> String {
    let mut host = FontHost::new().expect("the bundled fonts load");
    host.load_bundled("Inter", "Bold").expect("the file reads");
    render_nodes_to_laid_out_svg(graph, page, &[id], &SvgExportOptions::default(), &host)
        .expect("exports")
        .expect("markup")
}

#[test]
fn a_text_layer_cuts_its_letters_out_of_a_boolean() {
    let (mut graph, page) = empty_graph();
    let boolean = add(
        &mut graph,
        &page,
        "BOOLEAN_OPERATION",
        &format!(
            r#"{{"booleanOperation":"SUBTRACT","x":20,"y":20,"width":200,"height":80,
            "fills":{BLACK}}}"#
        ),
    );
    add(
        &mut graph,
        &boolean,
        "RECTANGLE",
        &format!(r#"{{"x":0,"y":0,"width":200,"height":80,"fills":{BLACK}}}"#),
    );
    add(
        &mut graph,
        &boolean,
        "TEXT",
        &format!(
            r#"{{"x":20,"y":15,"width":160,"height":50,"text":"I","fontSize":40,
            "fontFamily":"Inter","fontWeight":700,"textAutoResize":"NONE","fills":{BLACK}}}"#
        ),
    );
    let markup = svg(&graph, &page, boolean);
    assert!(
        markup.contains("M200 0L0 0L0 80L200 80L200 0ZM28.178253 53.351562L28.178253 24.25L22.173386 24.25L22.173386 53.351562L28.178253 53.351562Z"),
        "{markup}"
    );
}

#[test]
fn a_frame_masks_with_its_stroke() {
    let (mut graph, page) = empty_graph();
    let group = add(
        &mut graph,
        &page,
        "FRAME",
        r#"{"x":20,"y":20,"width":300,"height":200,"fills":[]}"#,
    );
    let stroke = BLACK.replace(
        "\"visible\"",
        "\"weight\":20,\"align\":\"OUTSIDE\",\"visible\"",
    );
    add(
        &mut graph,
        &group,
        "FRAME",
        &format!(
            r#"{{"x":40,"y":40,"width":120,"height":80,"fills":{BLACK},
            "strokes":{stroke},"strokeWeight":20,"strokeAlign":"OUTSIDE","isMask":true,
            "maskType":"VECTOR"}}"#
        ),
    );
    add(
        &mut graph,
        &group,
        "RECTANGLE",
        &format!(r#"{{"x":0,"y":0,"width":300,"height":200,"fills":{BLACK}}}"#),
    );
    let markup = svg(&graph, &page, group);
    assert!(
        markup.contains("M140 -20L-20 -20L-20 100L140 100L140 -20ZM120 0L0 0L0 80L120 80L120 0Z"),
        "{markup}"
    );
}
