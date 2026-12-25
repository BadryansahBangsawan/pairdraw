//! What a line and a vector give a boolean (`makeBooleanSourcePath`, `canvas/boolean.ts`). The
//! expected paths are the ones TS writes for the same layers (`rust/parity/path-ops/capture.ts`,
//! the `boolean-line-*` and `boolean-vector-loose-*` cases).

use std::cell::RefCell;
use std::rc::Rc;

use core_skia_paths::{ShapeSource, from_svg, make_boolean_operation_path, to_svg};
use scene_graph::scene::Graph;
use scene_graph::types::{SceneNode, decode_node_patch};
use skia_safe::Path;

/// The square and the loose line of the vector cases, as the renderer builds them.
struct SquareWithLooseLine;

impl ShapeSource for SquareWithLooseLine {
    fn node_shape(&self, _node: &SceneNode) -> Option<Path> {
        from_svg("M0 0L60 0L60 60L0 60L0 0ZM60 0L150 30")
    }

    fn vector_paths(&self, _node: &SceneNode) -> Option<Vec<Path>> {
        Some(vec![
            from_svg("M0 0L60 0L60 60L0 60L0 0Z")?,
            from_svg("M60 0L150 30")?,
        ])
    }

    fn fill_geometry(&self, _node: &SceneNode) -> Option<Vec<Path>> {
        None
    }
}

/// The path of a union that holds one layer.
fn union_of(kind: &str, props: &str) -> String {
    let mut counter = 0u64;
    let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("0:{counter}")
    })))
    .expect("graph");
    let page = graph.get_pages(false)[0].clone();
    let patch = |json: &str| decode_node_patch(json).expect("the patch reads");
    let boolean = graph
        .create_node(
            "BOOLEAN_OPERATION",
            &page,
            &patch(r#"{"width":100,"height":60,"booleanOperation":"UNION"}"#),
        )
        .expect("boolean");
    graph
        .create_node(kind, &boolean, &patch(props))
        .expect("operand");
    let node = graph.node(&boolean).expect("boolean");
    make_boolean_operation_path(&SquareWithLooseLine, &graph, node)
        .map(|path| to_svg(&path))
        .expect("a path")
}

fn stroke(weight: u32, align: &str, cap: &str) -> String {
    format!(
        r#"[{{"type":"SOLID","color":{{"r":0,"g":0,"b":0,"a":1}},"opacity":1,"visible":true,
        "weight":{weight},"align":"{align}","cap":"{cap}"}}]"#
    )
}

fn line(cap: &str, width: u32, height: u32) -> String {
    let strokes = stroke(6, "CENTER", cap);
    union_of(
        "LINE",
        &format!(r#"{{"width":{width},"height":{height},"strokes":{strokes}}}"#),
    )
}

/// A line gives its shaft and its heads, the shaft stopped short of a triangle.
#[test]
fn a_line_gives_a_boolean_its_arrow_heads() {
    assert_eq!(
        line("ARROW_EQUILATERAL", 90, 40),
        "M27.109743 5.4828696L67.763916 23.551394L65.327087 29.034262L24.672911 10.965738L27.109743 5.4828696ZM1.2184154 -2.7414346L21.598238 25.270399L35.667286 -6.3849611L1.2184154 -2.7414346ZM91.218414 37.258564L70.838593 9.2467308L56.769543 40.902092L91.218414 37.258564Z"
    );
    assert_eq!(
        line("TRIANGLE_FILLED", 90, 40),
        "M29.851177 6.7012849L65.022484 22.332977L62.585655 27.815845L27.414345 12.184155L29.851177 6.7012849ZM32.592613 7.9197001L10.994374 -17.3507L-3.0746746 14.304661L30.155781 13.40257L32.592613 7.9197001ZM59.844219 26.597431L81.442459 51.867828L95.511505 20.212469L62.281048 21.114561L59.844219 26.597431Z"
    );
    assert_eq!(
        line("DIAMOND_FILLED", 90, 40),
        "M5.1782656 -4.2644539L89.695396 33.298714L87.258568 38.781586L2.7414348 1.2184154L5.1782656 -4.2644539ZM-11.86783 -8.5575438L10.994374 -17.3507L19.787531 5.5115051L-3.0746746 14.304661L-11.86783 -8.5575438ZM104.30466 43.074673L81.442459 51.867828L72.6493 29.005625L95.511505 20.212469L104.30466 43.074673Z"
    );
    assert_eq!(
        line("TRIANGLE_FILLED", 20, 0),
        "M3 -6L17 -6L17 0L3 0L3 -6ZM33 -6L3 -20.320509L3 14.320508L33 -3.5527137e-15L33 -6ZM-13 0L17 14.320508L17 -20.320509L-13 -6L-13 0Z"
    );
}

fn vector(align: &str) -> String {
    let at = |x: u32, y: u32| format!(r#"{{"x":{x},"y":{y}}}"#);
    let join = |start: u32, end: u32| {
        let still = at(0, 0);
        format!(r#"{{"start":{start},"end":{end},"tangentStart":{still},"tangentEnd":{still}}}"#)
    };
    let vertices = [at(0, 0), at(60, 0), at(60, 60), at(0, 60), at(150, 30)].join(",");
    let segments = [join(0, 1), join(1, 2), join(2, 3), join(3, 0), join(1, 4)].join(",");
    let strokes = stroke(8, align, "NONE");
    union_of(
        "VECTOR",
        &format!(
            r#"{{"width":150,"height":60,"fills":[],"strokes":{strokes},"vectorNetwork":{{
            "vertices":[{vertices}],"segments":[{segments}],
            "regions":[{{"windingRule":"NONZERO","loops":[[0,1,2,3]]}}]}}}}"#
        ),
    )
}

/// An inside or outside stroke follows its side on the regions and the centre line on the loose
/// segments.
#[test]
fn a_vector_strokes_its_loose_segments_on_their_centre_line() {
    assert_eq!(
        vector("INSIDE"),
        "M151.26491 26.205267L61.264912 -3.7947333L60 0L0 0L0 60L60 60L60 4.2163706L148.73509 33.794735L151.26491 26.205267ZM8 8L8 52L52 52L52 8L8 8Z"
    );
    assert_eq!(
        vector("OUTSIDE"),
        "M-8 -8L68 -8L68 -1.5497037L151.26491 26.205267L148.73509 33.794735L68 6.8830371L68 68L-8 68L-8 -8ZM60 0L58.735088 3.7947333L60 4.2163706L60 60L0 60L0 0L60 0Z"
    );
    assert_eq!(
        vector("CENTER"),
        "M0 -4L64 -4L64 64L-4 64L-4 -4L0 -4ZM0 4L0 0L4 0L4 60L0 60L0 56L60 56L60 60L56 60L56 0L60 0L60 4L0 4ZM61.264912 -3.7947333L151.26491 26.205267L148.73509 33.794735L58.735088 3.7947333L61.264912 -3.7947333Z"
    );
}
