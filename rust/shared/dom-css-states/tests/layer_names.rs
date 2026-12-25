//! `variantLayer` (`behaviours/states/layers.ts:73`) names a layer `sourceSceneNode?.name ??
//! tagName`: an empty name is a name, so its class is `component__layer` in TS.

use std::cell::RefCell;
use std::rc::Rc;

use dom_css_states::layers::{LayerNode, project_variant};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, decode_node_patch};

#[test]
fn a_layer_with_an_empty_name_keeps_it() {
    let mut n = 0;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        n += 1;
        format!("0:{n}")
    }));
    let mut g = Graph::new(ids).unwrap_or_else(|e| panic!("{e}"));
    let patch = |text: &str| decode_node_patch(text).unwrap_or_else(|e| panic!("{e}"));
    let card = g
        .create_node(
            "COMPONENT",
            &JsString::from("0:2"),
            &patch(r#"{"name":"Card"}"#),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    g.create_node(
        "FRAME",
        &card,
        &patch(r#"{"name":"","width":20,"height":20}"#),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let node = g.node(&card).unwrap_or_else(|| panic!("no component"));
    let variant = project_variant(&g, node)
        .unwrap_or_else(|e| panic!("{e}"))
        .unwrap_or_else(|| panic!("nothing projected"));
    let names: Vec<&str> = variant
        .children
        .iter()
        .filter_map(|child| match child {
            LayerNode::Element(layer) => Some(layer.name.as_str()),
            LayerNode::Text(_) => None,
        })
        .collect();
    assert_eq!(names, [""]);
}
