//! How often a render lays the graph out while it adds layers.

use std::cell::RefCell;
use std::rc::Rc;

use design_jsx::renderer::{NoLayout, RenderOptions, TreeChild, TreeNode, render_roots_fresh};
use js_value::JsValue;
use scene_graph::scene::Graph;

fn layer(kind: &str, children: Vec<TreeNode>) -> TreeNode {
    TreeNode {
        kind: kind.to_owned(),
        props: JsValue::Undefined,
        children: children
            .into_iter()
            .map(|child| TreeChild::Node(Box::new(child)))
            .collect(),
    }
}

fn layouts(layers: usize) -> usize {
    let mut last = 0;
    let ids = move |_: &Graph| {
        last += 1;
        format!("0:{last}")
    };
    let mut graph = Graph::new(Rc::new(RefCell::new(ids))).expect("a graph");
    graph.add_page(&"Page 1".into()).expect("a page");
    let row = (0..layers).map(|_| layer("rectangle", Vec::new()));
    let tree = layer("frame", row.collect());
    let mut count = 0;
    let mut fresh = |_: &mut Graph| {
        count += 1;
        Ok(())
    };
    let options = RenderOptions {
        defer_layout: true,
        ..RenderOptions::default()
    };
    render_roots_fresh(&NoLayout, &mut graph, &tree, &options, &mut fresh).expect("a render");
    count
}

/// Each layout goes over the whole row, so one per layer makes the time grow with the square of the layers.
#[test]
fn more_layers_ask_for_no_more_layouts() {
    assert_eq!(layouts(200), layouts(2));
}
