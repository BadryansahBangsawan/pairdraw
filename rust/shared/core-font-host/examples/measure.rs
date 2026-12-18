//! Measures the same text nodes the TS headless measurer does, for comparing counts by hand:
//! `bun /tmp/measure-truth.ts` prints the TS side.

use core_font_host::FontHost;
use scene_graph::scene::fields;
use scene_graph::types::{
    Field, JsString, NodeField, NodeType, SceneNode, SceneNodeTextTruncation, Slot, TextAutoResize,
    TextCase, TextLength, TextLengthUnit,
};

fn node(text: &str) -> SceneNode {
    let mut node = fields::empty_node();
    fields::set(&mut node, NodeField::Type(Slot::Value(NodeType::Text)));
    node.text = Field::Value(JsString::from(text));
    node.font_size = Field::Value(14.0);
    node.font_family = Field::Value(JsString::from("Inter"));
    node.font_weight = Field::Value(400.0);
    node.width = Field::Value(200.0);
    node.text_auto_resize = Field::Value(TextAutoResize::None);
    node
}

fn main() {
    let host = FontHost::new().expect("fonts");
    let mut cases: Vec<(&str, SceneNode, Option<f64>)> = Vec::new();
    cases.push(("hello", node("Hello"), None));
    cases.push((
        "wrap50",
        node("The quick brown fox jumps over the lazy dog"),
        Some(50.0),
    ));
    let mut bold = node("Hello");
    bold.font_weight = Field::Value(700.0);
    cases.push(("bold700", bold, None));
    let mut unknown = node("Hello");
    unknown.font_family = Field::Value(JsString::from("No Such Family"));
    cases.push(("unknown-family", unknown, None));
    let mut truncate = node("one\ntwo\nthree\nfour");
    truncate.text_truncation = Field::Value(SceneNodeTextTruncation::Ending);
    truncate.height = Field::Value(40.0);
    cases.push(("truncate-height", truncate, None));
    let mut line_height = node("one\ntwo\nthree");
    line_height.line_height = Field::Value(Some(TextLength {
        unit: TextLengthUnit::Pixels,
        value: 20.0,
    }));
    cases.push(("lineheight20", line_height, None));
    let mut auto = node("Hello world");
    auto.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    cases.push(("auto-width", auto, None));
    let mut auto_max = node("Hello world this is long");
    auto_max.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    auto_max.max_width = Field::Value(Some(40.0));
    cases.push(("auto-width-max", auto_max, None));
    let mut spacing = node("Hello");
    spacing.letter_spacing = Field::Value(TextLength {
        unit: TextLengthUnit::Percent,
        value: 10.0,
    });
    cases.push(("letterspacing", spacing, None));
    let mut upper = node("Hello World");
    upper.text_case = Field::Value(TextCase::Upper);
    cases.push(("upper", upper, None));
    let mut arabic = node("سلام");
    arabic.font_family = Field::Value(JsString::from("Noto Naskh Arabic"));
    arabic.text_direction = Field::Value(scene_graph::types::TextDirection::Rtl);
    cases.push(("arabic", arabic, None));
    let mut height_mode = node("The quick brown fox jumps over the lazy dog");
    height_mode.text_auto_resize = Field::Value(TextAutoResize::Height);
    height_mode.width = Field::Value(60.0);
    cases.push(("height-mode", height_mode, None));
    let mut max_lines = node("one two three four five six");
    max_lines.text_truncation = Field::Value(SceneNodeTextTruncation::Ending);
    max_lines.max_lines = Field::Value(Some(2.0));
    cases.push(("maxlines2", max_lines, None));
    let mut mixed = node("Ab neat");
    mixed.style_runs = Field::Value(vec![scene_graph::types::StyleRun {
        start: 0.0,
        length: 1.0,
        style: scene_graph::types::CharacterStyleOverride {
            font_size: Field::Value(30.0),
            ..Default::default()
        },
    }]);
    cases.push(("mixed-runs", mixed, None));
    let mut mixed_heights = node("one two three four five six seven");
    mixed_heights.width = Field::Value(40.0);
    mixed_heights.line_height = Field::Value(Some(TextLength {
        unit: TextLengthUnit::Percent,
        value: 100.0,
    }));
    mixed_heights.style_runs = Field::Value(vec![scene_graph::types::StyleRun {
        start: 2.0,
        length: 5.0,
        style: scene_graph::types::CharacterStyleOverride {
            line_height: Field::Value(Some(TextLength {
                unit: TextLengthUnit::Percent,
                value: 300.0,
            })),
            ..Default::default()
        },
    }]);
    cases.push(("mixed-lineheights", mixed_heights, None));
    let mut cap = node("Hello\nWorld");
    cap.leading_trim = Field::Value(scene_graph::types::LeadingTrim::CapHeight);
    cases.push(("cap-height", cap, None));
    let mut percent = node("one\ntwo");
    percent.line_height = Field::Value(Some(TextLength {
        unit: TextLengthUnit::Percent,
        value: 130.0,
    }));
    cases.push(("percent-130", percent, None));
    let mut fractional = node("Hello World");
    fractional.font_size = Field::Value(13.5);
    cases.push(("fractional-size", fractional, None));
    let mut justified = node("one two three four five");
    justified.text_align_horizontal =
        Field::Value(scene_graph::types::SceneNodeTextAlignHorizontal::Justified);
    justified.width = Field::Value(60.0);
    cases.push(("justified", justified, None));
    let mut center = node("Hello");
    center.text_align_horizontal =
        Field::Value(scene_graph::types::SceneNodeTextAlignHorizontal::Center);
    cases.push(("center", center, None));
    let mut features = node("1234");
    features.font_features = Field::Value(vec![scene_graph::types::FontFeature {
        tag: JsString::from("tnum"),
        enabled: true,
        key_order: scene_graph::types::KeyOrder::default(),
    }]);
    cases.push(("features", features, None));
    let mut variation = node("Hello");
    variation.font_variations = Field::Value(vec![scene_graph::types::FontVariation {
        axis: JsString::from("opsz"),
        value: 40.0,
    }]);
    variation.optical_size_from_font_size = Field::Value(true);
    cases.push(("variation-opsz", variation, None));
    cases.push(("trailing-newline", node("one\n"), None));
    let mut auto_small = node("Hi");
    auto_small.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    auto_small.width = Field::Value(0.0);
    cases.push(("auto-width-small", auto_small, None));
    let mut case_run = node("hello world");
    case_run.text_case = Field::Value(TextCase::Upper);
    case_run.style_runs = Field::Value(vec![scene_graph::types::StyleRun {
        start: 0.0,
        length: 5.0,
        style: scene_graph::types::CharacterStyleOverride {
            text_case: Field::Value(TextCase::Lower),
            ..Default::default()
        },
    }]);
    let mut item = node("Item 12");
    item.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    item.width = Field::Value(0.0);
    cases.push(("item12", item, None));
    cases.push(("independent-case-run", case_run, None));

    for (label, node, max_width) in cases {
        match host.measure_text(&node, max_width) {
            Some(size) => println!(
                "{label}: {{\"width\":{},\"height\":{}}}",
                size.width, size.height
            ),
            None => println!("{label}: null"),
        }
    }
}
