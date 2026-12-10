//! The graph's variable tables (`scene_graph::scene::variables`) against `graph.ts` behaviour:
//! ids, mode copies, resolution through aliases, the variable checker and bound-paint colors.
//! Expected values were checked with the TS graph under node (`rust/parity/scene-graph/variables`).

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::variables::model::{read_value, read_variable};
use scene_graph::scene::variables::{VarType, VarValue};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, Val, decode_node_patch};

fn counter() -> IdGen {
    let mut n = 0;
    Rc::new(RefCell::new(move |_: &Graph| {
        n += 1;
        format!("0:{n}")
    }))
}

fn graph() -> Graph {
    let mut g = Graph::new(counter()).unwrap_or_else(|e| panic!("{e}"));
    g.drain();
    g
}

fn id(text: &str) -> JsString {
    JsString::from(text)
}

fn val(text: &str) -> Val {
    Val::parse(text).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn collections_modes_and_variables_take_graph_ids() {
    let mut g = graph();
    let c = g
        .create_collection(id("Colors"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(c, id("0:3"));
    assert_eq!(g.get_active_mode_id(&c), id("0:4"));
    let dark = g
        .create_mode(&c, id("Dark"), None)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(dark, Some(id("0:5")));
    let red = read_value(val(r#"{"r":1,"g":0,"b":0,"a":0.5}"#), "(value)")
        .unwrap_or_else(|e| panic!("{e}"));
    let v = g
        .create_variable(id("red"), VarType::Color, c.clone(), Some(red.clone()))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v, id("0:6"));
    assert_eq!(g.resolve_variable(&v, Some(&id("0:5")), None), Some(red));
    assert!(g.is_entity_id_taken(&id("0:4")));
}

#[test]
fn checker_errors_name_the_path() {
    assert_eq!(
        read_value(val(r#"{"expression":"FORMULA"}"#), "(value)")
            .err()
            .as_deref(),
        Some("InvalidVariable: (value): expected VariableValue")
    );
    assert_eq!(
        read_variable(val(r#"{"id":"x","name":"x"}"#))
            .err()
            .as_deref(),
        Some("InvalidVariable: (variable).type: missing")
    );
    assert_eq!(read_value(val("7"), "(value)"), Ok(VarValue::Num(7.0)));
}

#[test]
fn binding_a_color_records_the_applied_paint() {
    let mut g = graph();
    let c = g
        .create_collection(id("C"))
        .unwrap_or_else(|e| panic!("{e}"));
    let red = read_value(val(r#"{"r":1,"g":0,"b":0,"a":1}"#), "(value)")
        .unwrap_or_else(|e| panic!("{e}"));
    let v = g
        .create_variable(id("red"), VarType::Color, c, Some(red))
        .unwrap_or_else(|e| panic!("{e}"));
    let fills = decode_node_patch(
        r#"{"fills":[{"type":"SOLID","color":{"r":0,"g":0,"b":1,"a":1},"opacity":1,"visible":true}]}"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let rect = g
        .create_node("RECTANGLE", &id("0:2"), &fills)
        .unwrap_or_else(|e| panic!("{e}"));
    let err = g
        .bind_variable(&rect, "fills/1/color", &v)
        .err()
        .map(|e| e.to_string());
    assert_eq!(
        err.as_deref(),
        Some("Error: Index 1 out of range for fills (length 1)")
    );
    g.bind_variable(&rect, "fills/0/color", &v)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(g.paint_color_applied(&rect, &id("fills/0/color")));
}
