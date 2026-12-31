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
    render(layers, &RenderOptions::default()).0
}

/// How many layouts a render asks for, and where the layer was at each of them.
fn render(layers: usize, place: &RenderOptions) -> (usize, Vec<f64>) {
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
    let mut seen = Vec::new();
    let mut fresh = |graph: &mut Graph| {
        count += 1;
        let page = graph.get_pages(true)[0].clone();
        let made = graph.get_children(&page).first().cloned();
        let at = made.and_then(|id| graph.node(&id)?.x.value().copied());
        seen.extend(at);
        Ok(())
    };
    let options = RenderOptions {
        defer_layout: true,
        ..place.clone()
    };
    render_roots_fresh(&NoLayout, &mut graph, &tree, &options, &mut fresh).expect("a render");
    (count, seen)
}

/// Each layout goes over the whole row, so one per layer makes the time grow with the square of the layers.
#[test]
fn more_layers_ask_for_no_more_layouts() {
    assert_eq!(layouts(200), layouts(2));
}

/// A layer is laid out before it gets the place it is asked for. What a layout changes is marked as edited, and copied to the
/// instances of the component that the layer is in; a place given first would take that mark away.
#[test]
fn a_layer_is_laid_out_before_it_is_placed() {
    let place = RenderOptions {
        x: Some(40.0),
        ..RenderOptions::default()
    };
    assert_eq!(render(2, &place).1, [0.0]);
    assert_eq!(render(200, &place).0, render(2, &place).0);
}
