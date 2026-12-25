//! Text that grows in its row stays a text layer (`import/scene-graph.ts:538`: `flex-grow` is no
//! box property). Expected values come from the TS import (`rust/parity/dom-css/graph-async.ts`).

use std::cell::RefCell;
use std::rc::Rc;

use core_html_import::{Options, design_document_to_scene_graph};
use dom_css_import::{DesignDocument, DesignElement, DesignNode, StyleMap};
use scene_graph::scene::{Graph, IdGen};

fn element(tag: &str, style: &[(&str, &str)], children: Vec<DesignNode>) -> DesignNode {
    let mut map = StyleMap::new();
    for (key, value) in style {
        map.insert((*key).to_owned(), (*value).to_owned());
    }
    DesignNode::Element(Box::new(DesignElement {
        tag_name: tag.to_owned(),
        attrs: StyleMap::new(),
        children,
        inline_style: Some(map),
        computed_style: None,
    }))
}

/// Each layer below the page as `TYPE grow`, depth first.
fn layers(g: &Graph) -> Vec<String> {
    fn walk(g: &Graph, id: &scene_graph::types::JsString, out: &mut Vec<String>) {
        for child in g.get_children(id) {
            if let Some(node) = g.node(&child) {
                let kind = node.type_.value().map_or("", |t| t.as_str());
                let grow = node.layout_grow.value().copied().unwrap_or(f64::NAN);
                out.push(format!("{kind} {grow}"));
            }
            walk(g, &child, out);
        }
    }
    let mut out = Vec::new();
    for page in g.get_pages(false) {
        walk(g, &page, &mut out);
    }
    out
}

#[test]
fn a_growing_label_is_one_text_layer() {
    let label = element(
        "p",
        &[("flex-grow", "1")],
        vec![DesignNode::Text("Label".to_owned())],
    );
    let document = DesignDocument {
        children: vec![element(
            "div",
            &[("display", "flex"), ("width", "300px")],
            vec![label],
        )],
    };
    let mut n = 0;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        n += 1;
        format!("0:{n}")
    }));
    let g = design_document_to_scene_graph(&document, &Options::default(), ids)
        .unwrap_or_else(|e| panic!("{e}"));
    let all = layers(&g);
    assert!(
        all.ends_with(&["FRAME 0".to_owned(), "TEXT 1".to_owned()]),
        "{all:?}"
    );
}
