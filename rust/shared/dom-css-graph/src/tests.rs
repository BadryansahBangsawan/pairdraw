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
