//! Checkpoints keep the image buffers the graph has, not copies of every bitmap
//! (`checkpoint.ts`: `const images = new Map(graph.images)`, restored as the same objects).

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::checkpoint::{capture_edit_checkpoint, capture_graph_checkpoint};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::JsString;

fn graph() -> Graph {
    let mut n = 0;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        n += 1;
        format!("0:{n}")
    }));
    Graph::new(ids).unwrap_or_else(|e| panic!("{e}"))
}

fn buffer(g: &Graph, hash: &JsString) -> Option<*const u8> {
    g.images.get(hash).map(|bytes| bytes.as_ptr())
}

#[test]
fn a_restored_image_is_the_buffer_the_graph_had() {
    let mut g = graph();
    let (kept, added) = (JsString::from("kept"), JsString::from("added"));
    g.set_image(kept.clone(), vec![7; 1024]);
    let before = buffer(&g, &kept);
    let checkpoint = capture_graph_checkpoint(&g);
    g.set_image(added.clone(), vec![8; 16]);
    g.delete_image(&kept);
    checkpoint.restore(&mut g).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(buffer(&g, &kept), before);
    assert_eq!(g.images.get(&kept), Some(&vec![7; 1024]));
    assert!(!g.images.contains_key(&added));

    let checkpoint = capture_edit_checkpoint(&mut g);
    checkpoint.restore(&mut g).unwrap_or_else(|e| panic!("{e}"));
    checkpoint.release(&mut g);
    assert_eq!(buffer(&g, &kept), before);
}
