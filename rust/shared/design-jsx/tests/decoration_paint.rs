//! A text decoration paint with no helper is printed from its own fields.

use design_jsx::export::decoration::collect_decoration_props;
use design_jsx::values::node_value;
use js_value::{JsValue, ops};
use scene_graph::scene::defaults::create_default_node;
use scene_graph::scene::fields;
use scene_graph::types::{JsString, decode_node_patch};

/// The typed colour holds its keys as `a, b, g, r`; the web app writes `r, g, b, a`.
#[test]
fn a_decoration_paint_without_a_helper_prints_its_colour_as_the_web_app_does() {
    let patch = decode_node_patch(
        r#"{"textDecorationFills":[{"type":"IMAGE","color":{"r":0.1,"g":0.2,"b":0.3,"a":1},"opacity":1,"visible":true,"imageHash":"abcd"}]}"#,
    )
    .expect("a paint");
    let mut node =
        create_default_node(JsString::from("1:1"), "TEXT", &Default::default()).expect("a text");
    for field in patch.0 {
        fields::set(&mut node, field);
    }
    let style = node_value(&node).expect("a node");
    let mut props = Vec::new();
    collect_decoration_props(&style, &node, &mut props, "srgb").expect("props");
    let name = JsValue::String("textDecorationColor".encode_utf16().collect());
    let paint = props
        .iter()
        .find_map(|prop| match prop {
            JsValue::Array(pair) if pair.first() == Some(&name) => pair.get(1),
            _ => None,
        })
        .expect("a decoration colour");
    let color = ops::get(paint, "color").expect("a colour");
    let JsValue::Object(color) = color else {
        panic!("a colour is an object: {color:?}");
    };
    let keys: Vec<String> = color.keys().map(String::from_utf16_lossy).collect();
    assert_eq!(keys, ["r", "g", "b", "a"]);
}
