use std::rc::Rc;

use scene_graph::scene::fields;
use scene_graph::types::{
    Field, JsString, NodeField, NodeType, SceneNode, SceneNodeTextTruncation, Slot, TextAutoResize,
    TextCase, TextDirection,
};

use super::*;

fn text_node(content: &str, size: f64) -> SceneNode {
    let mut node = fields::empty_node();
    fields::set(&mut node, NodeField::Type(Slot::Value(NodeType::Text)));
    node.text = Field::Value(JsString::from(content));
    node.font_size = Field::Value(size);
    node.font_family = Field::Value(JsString::from("Inter"));
    node.font_weight = Field::Value(400.0);
    node.width = Field::Value(200.0);
    node.text_auto_resize = Field::Value(TextAutoResize::None);
    node
}

fn host() -> FontHost {
    FontHost::new().expect("the bundled fonts read")
}

#[test]
fn measures_bundled_inter_text() {
    let measured = host()
        .measure_text(&text_node("Hello", 14.0), None)
        .expect("text in a loaded face measures");
    assert!(measured.width > 0.0, "width {measured:?}");
    assert!(measured.height > 0.0, "height {measured:?}");
    // Inter's line at 14 with auto leading rounds to a whole pixel.
    assert_eq!(measured.height, measured.height.round(), "{measured:?}");
}

#[test]
fn a_family_with_no_loaded_face_keeps_the_estimate() {
    let mut unknown = text_node("Hello", 14.0);
    unknown.font_family = Field::Value(JsString::from("No Such Family"));
    assert!(
        host().measure_text(&unknown, None).is_none(),
        "a face that is not loaded measures nothing, as isNodeFontLoaded answers"
    );
}

#[test]
fn a_style_that_is_not_loaded_keeps_the_estimate_until_its_file_loads() {
    let mut bold = text_node("Hello", 14.0);
    bold.font_weight = Field::Value(700.0);
    let mut host = host();
    assert!(host.measure_text(&bold, None).is_none());
    assert!(host.load_bundled("Inter", "Bold").expect("the file reads"));
    assert!(host.measure_text(&bold, None).is_some());
}

#[test]
fn measurement_is_stable_across_builds() {
    let node = text_node("Hello", 14.0);
    let first = host().measure_text(&node, None).expect("measures");
    let second = host().measure_text(&node, None).expect("measures");
    assert_eq!(first, second);
}

#[test]
fn wraps_at_the_max_width() {
    let host = host();
    let text = "The quick brown fox jumps over the lazy dog";
    let natural = host
        .measure_text(&text_node(text, 14.0), None)
        .expect("measures");
    let narrow = host
        .measure_text(&text_node(text, 14.0), Some(50.0))
        .expect("measures");
    assert!(narrow.height > natural.height, "{narrow:?} vs {natural:?}");
    assert!(narrow.width <= 50.0, "{narrow:?}");
}

#[test]
fn lays_out_a_weight_from_the_catalog() {
    let mut host = host();
    host.load_bundled("Inter", "Bold").expect("the file reads");
    let mut bold = text_node("Hello", 14.0);
    bold.font_weight = Field::Value(700.0);
    let regular = host
        .measure_text(&text_node("Hello", 14.0), None)
        .expect("measures");
    let bold = host.measure_text(&bold, None).expect("measures");
    assert!(bold.width > regular.width, "{bold:?} vs {regular:?}");
}

#[test]
fn shaped_lines_follow_the_paragraph_lines() {
    let host = host();
    let lines = host
        .shaped_lines(&text_node("ab\ncd", 14.0))
        .expect("shapes");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0].text_range_first, 0);
    assert!(lines[0].runs.iter().any(|run| run.glyphs.len() >= 2));
    assert!(lines[1].baseline > lines[0].baseline);
    assert_eq!(lines[1].runs[0].utf8_starts[0], 3);
}

#[test]
fn shaped_runs_carry_utf8_offsets() {
    let host = host();
    let lines = host.shaped_lines(&text_node("éa", 14.0)).expect("shapes");
    let starts: Vec<usize> = lines[0]
        .runs
        .iter()
        .flat_map(|run| run.utf8_starts.iter().copied())
        .collect();
    assert!(starts.contains(&0) && starts.contains(&2), "{starts:?}");
}

#[test]
fn cases_the_shown_text() {
    let mut node = text_node("Hello world", 14.0);
    node.text_case = Field::Value(TextCase::Upper);
    assert_eq!(shown_text(&node), "HELLO WORLD");
    node.text_case = Field::Value(TextCase::Title);
    assert_eq!(shown_text(&node), "Hello World");
    node.text_case = Field::Value(TextCase::Lower);
    assert_eq!(shown_text(&node), "hello world");
}

#[test]
fn truncates_to_the_lines_a_fixed_height_holds() {
    let mut node = text_node("one\ntwo\nthree\nfour", 14.0);
    node.text_truncation = Field::Value(SceneNodeTextTruncation::Ending);
    node.height = Field::Value(40.0);
    let measured = host().measure_text(&node, None).expect("measures");
    let single = host()
        .measure_text(&text_node("one", 14.0), None)
        .expect("measures");
    assert!(measured.height < single.height * 4.0, "{measured:?}");
}

#[test]
fn measures_a_right_to_left_text() {
    let mut node = text_node("سلام", 14.0);
    node.font_family = Field::Value(JsString::from("Noto Naskh Arabic"));
    node.text_direction = Field::Value(TextDirection::Rtl);
    let mut host = host();
    assert!(
        host.measure_text(&node, None).is_none(),
        "the Arabic face is not loaded at start"
    );
    assert!(
        host.load_bundled("Noto Naskh Arabic", "Regular")
            .expect("the file reads")
    );
    let measured = host.measure_text(&node, None).expect("measures");
    assert!(measured.width > 0.0 && measured.height > 0.0);
}

#[test]
fn a_non_text_layer_measures_nothing() {
    let mut node = text_node("Hello", 14.0);
    fields::set(&mut node, NodeField::Type(Slot::Value(NodeType::Frame)));
    assert!(host().measure_text(&node, None).is_none());
}

#[test]
fn empty_text_measures_nothing() {
    assert!(host().measure_text(&text_node("", 14.0), None).is_none());
}

#[test]
fn installs_as_the_layout_measurer() {
    use core_text::measure;
    let host = Rc::new(host());
    assert!(measure::current().is_none());
    let guard = host.install();
    assert!(measure::current().is_some());
    drop(guard);
    assert!(measure::current().is_none());
}
