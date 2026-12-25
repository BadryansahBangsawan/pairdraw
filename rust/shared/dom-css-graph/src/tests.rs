//! Expected texts come from the TS driver under Node (`rust/parity/dom-css/graph.ts`).

use super::*;

fn run(script: &str) -> String {
    sg_script::run_graph_script_with(script, dom_css_ops).unwrap_or_default()
}

#[test]
fn border_widths_follow_the_first_visible_stroke() {
    let out = run(
        r#"[{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"strokes":[{"type":"SOLID","color":{"r":1,"g":0,"b":0,"a":1},"opacity":1,"visible":true,"weight":3,"align":"INSIDE"}]}},{"op":"borderWidths","id":"0:3"},{"op":"borderWidths","id":"0:2"}]"#,
    );
    assert!(
        out.starts_with(r#"{"results":[{"ok":"0:3"},{"ok":{"top":3,"right":3,"bottom":3,"left":3}},{"ok":{"top":0,"right":0,"bottom":0,"left":0}}]"#),
        "{out}"
    );
}

#[test]
fn an_unknown_node_is_an_invalid_op() {
    let out = run(r#"[{"op":"borderWidths","id":"nope"}]"#);
    assert!(
        out.starts_with(r#"{"results":[{"error":"InvalidOp: unknown node \"nope\""}]"#),
        "{out}"
    );
}

#[test]
fn text_case_maps_three_cases() {
    let out = run(
        r#"[{"op":"textCaseToCSS","value":"UPPER"},{"op":"textCaseToCSS","value":"TITLE"},{"op":"textCaseToCSS"}]"#,
    );
    assert!(
        out.starts_with(
            r#"{"results":[{"ok":"uppercase"},{"ok":"capitalize"},{"ok":{"$undefined":true}}]"#
        ),
        "{out}"
    );
}

/// A script with these operations gives `false` in TS: the copy holds `secondaryColor: undefined`,
/// which its original has not (`copyEffects`, `packages/scene-graph/src/copy.ts:136`).
#[test]
fn a_copy_of_a_noise_effect_without_a_second_colour_draws_its_own_layers() {
    use scene_graph::types::{JsString, NodePatch, decode_node_patch};
    let mut n = 0;
    let ids: scene_graph::scene::IdGen =
        std::rc::Rc::new(std::cell::RefCell::new(move |_: &Graph| {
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
    let noise = r#"{"effects":[{"type":"NOISE","visible":true,"color":{"r":0,"g":0,"b":0,"a":1},"noise":{"density":0.5,"noiseSize":{"x":1,"y":1},"noiseType":"MONOTONE"}}]}"#;
    g.create_node("RECTANGLE", &card, &patch(noise))
        .unwrap_or_else(|e| panic!("{e}"));
    g.create_instance(&card, &JsString::from("0:2"), &NodePatch::default())
        .unwrap_or_else(|e| panic!("{e}"));
    let node = |id: &str| {
        g.node(&JsString::from(id))
            .unwrap_or_else(|| panic!("no {id}"))
    };
    assert!(!drawn::draws_as_main(&g, node("0:5"), node("0:3")));
}
