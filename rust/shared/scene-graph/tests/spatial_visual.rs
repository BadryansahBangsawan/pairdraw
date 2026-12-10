//! The S2 visual bounds and comment threads of `scene_graph::scene` on a small tree. Expected
//! values were checked with `rust/parity/scene-graph/spatial.ts` under node.

use std::cell::RefCell;
use std::rc::Rc;

use js_value::JsValue;
use scene_graph::scene::geometry::ancestor_turn::{UNTURNED, VisualBounds};
use scene_graph::scene::geometry::visual::{stroke_overflow, text_decoration_overflow};
use scene_graph::scene::plugin_data::schema::parse_json;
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

/// A turned, clipping frame "0:3" with a shadow, holding a flipped, stroked rectangle "0:4"; an
/// underlined text "0:5" whose lines overflow its box.
fn tree() -> Graph {
    let mut g = ok(Graph::new(counter()));
    for (kind, parent, fields) in [
        (
            "FRAME",
            "0:2",
            r#"{"x":10,"y":10,"width":100,"height":100,"rotation":30,"clipsContent":true,"effects":[{"type":"DROP_SHADOW","visible":true,"radius":4,"spread":2,"offset":{"x":3,"y":5},"color":{"r":0,"g":0,"b":0,"a":1}}]}"#,
        ),
        (
            "RECTANGLE",
            "0:3",
            r#"{"x":10,"y":10,"width":200,"height":20,"flipX":true,"strokes":[{"type":"SOLID","visible":true,"opacity":1,"color":{"r":0,"g":0,"b":0,"a":1},"weight":3,"align":"OUTSIDE"}]}"#,
        ),
        (
            "TEXT",
            "0:2",
            r#"{"x":300,"y":10,"width":50,"height":20,"textDecoration":"UNDERLINE","derivedTextHeight":40,"textAlignVertical":"CENTER"}"#,
        ),
    ] {
        let fields = ok(decode_node_patch(fields));
        ok(g.create_node(kind, &id(parent), &fields));
    }
    g.drain();
    g
}

#[test]
fn visual_bounds_turn_clip_and_reach_past_the_box() {
    let mut g = tree();
    let b = ok(g.compute_visual_bounds(&[id("0:3"), id("0:4")]));
    assert_eq!(
        (b.x, b.y, b.width, b.height),
        (
            -15.033320996790806,
            -15.033320996790806,
            236.59738560230096,
            155.8967690125038
        )
    );
    let rect = VisualBounds {
        min_x: 15.564064605510168,
        min_y: 102.35898384862244,
        max_x: 221.56406460551017,
        max_y: 128.35898384862244,
    };
    assert_eq!(ok(g.node_visual_bounds(&id("0:4"), UNTURNED)), Some(rect));
    let all = ok(g.compute_descendant_visual_bounds(&[id("0:3"), id("0:5"), id("nope")]));
    assert_eq!(
        all,
        Some(VisualBounds {
            min_x: -15.033320996790806,
            min_y: -15.033320996790806,
            max_x: 350.0,
            max_y: 140.863448015713,
        })
    );
    let text = g.node(&id("0:5")).map(text_decoration_overflow);
    assert_eq!(text, Some(8.42));
    let stroke = g.node(&id("0:4")).map(stroke_overflow);
    assert_eq!(stroke, Some(Ok(3.0)));
}

#[test]
fn comments_live_in_the_document_plugin_data() {
    let mut g = tree();
    assert_eq!(g.read_comments(), JsValue::Array(Vec::new()));
    let threads = r#"[{"id":"a","pageId":"0:1","x":"bad","createdAt":"2020","replies":[{"id":"r"}]},{"nope":1}]"#;
    let Some(JsValue::Array(threads)) = parse_json(&threads.encode_utf16().collect::<Vec<_>>())
    else {
        panic!("threads parse");
    };
    ok(g.write_comments(&threads));
    let expected = r#"[{"id":"a","pageId":"0:1","x":0,"y":0,"author":"","text":"","createdAt":"2020","updatedAt":"2020","resolved":false,"replies":[{"id":"r","author":"","text":"","createdAt":""}]}]"#;
    assert_eq!(
        Some(g.read_comments()),
        parse_json(&expected.encode_utf16().collect::<Vec<_>>())
    );
    let anchor = ok(g.comment_anchor(&id("0:2"), (20.0, 20.0), Some(&id("0:4"))));
    assert_eq!(anchor.node_id, Some(id("0:3")));
    assert_eq!(anchor.node_name, Some(id("Frame")));
    assert_eq!(
        (anchor.offset_x, anchor.offset_y),
        (-21.69872981077806, 28.30127018922193)
    );
    ok(g.write_comments(&[]));
    assert_eq!(g.read_comments(), JsValue::Array(Vec::new()));
}
