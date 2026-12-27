//! The Scale tool's drag (`canvas/scale/input.ts`). The numbers are those of
//! `packages/vue/tests/canvas/scale/input.test.ts`, and of the TS editor for the cases it lacks.

use std::cell::RefCell;
use std::rc::Rc;

use canvas_input::gesture::Gesture;
use core_editor::Editor;
use core_editor::canvas_input::Pointer;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{Effect, Field, JsString, SceneNode, decode_node_patch};

const STROKE: &str = r#""strokes":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"weight":2,"opacity":1,"visible":true,"align":"CENTER"}]"#;

struct Stage {
    editor: Editor,
    graph: Graph,
    gesture: Gesture,
}

impl Stage {
    fn new(tool: &'static str) -> Stage {
        let mut next = 0u64;
        let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        let graph = Graph::new(ids).expect("graph");
        let mut editor = Editor::new(&graph).expect("editor");
        editor.set_active_tool(tool);
        Stage {
            editor,
            graph,
            gesture: Gesture::new(),
        }
    }

    fn add(&mut self, kind: &str, parent: Option<&JsString>, fields: &str) -> JsString {
        let parent = parent.unwrap_or(&self.editor.state.current_page_id);
        let patch = decode_node_patch(&format!("{{{fields}}}")).expect("fields");
        self.graph.create_node(kind, parent, &patch).expect("node")
    }

    fn select(&mut self, ids: &[&JsString]) {
        let ids: Vec<JsString> = ids.iter().copied().cloned().collect();
        self.editor
            .select(&self.graph, &ids, false)
            .expect("select");
    }

    fn press(&mut self, (x, y): (f64, f64)) -> bool {
        self.gesture
            .press(&mut self.editor, &mut self.graph, at(x, y))
            .expect("press")
    }

    fn move_to(&mut self, (x, y): (f64, f64), alt: bool) {
        let pointer = Pointer { alt, ..at(x, y) };
        self.gesture
            .move_to(&mut self.editor, &mut self.graph, pointer)
            .expect("move");
    }

    fn release(&mut self) {
        self.gesture
            .release(&mut self.editor, &mut self.graph)
            .expect("release");
    }

    fn drag(&mut self, from: (f64, f64), path: &[(f64, f64)], alt: bool) {
        self.press(from);
        for point in path {
            self.move_to(*point, alt);
        }
        self.release();
    }

    fn hover(&mut self, (x, y): (f64, f64)) -> Option<String> {
        self.gesture
            .hover(&mut self.editor, &mut self.graph, &at(x, y))
            .expect("hover");
        self.gesture.cursor.clone()
    }

    fn undo(&mut self) {
        self.editor
            .undo_or_redo(&mut self.graph, false)
            .expect("undo");
    }

    fn node(&self, id: &JsString) -> &SceneNode {
        self.graph.node(id).expect("node")
    }

    fn bounds(&self, id: &JsString) -> [f64; 4] {
        let b = self.graph.axis_aligned_world_bounds(self.node(id));
        [b.x, b.y, b.width, b.height].map(rounded)
    }

    fn weight(&self, id: &JsString) -> f64 {
        self.node(id).strokes.value().expect("strokes")[0].weight
    }
}

fn at(x: f64, y: f64) -> Pointer {
    Pointer {
        cx: x,
        cy: y,
        sx: x,
        sy: y,
        ..Pointer::default()
    }
}

fn num(field: &Field<f64>) -> f64 {
    field.value().copied().expect("number")
}

fn rounded(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// A frame with a stroke and a text, its corner dragged to twice its size with `tool`.
fn doubled_frame(tool: &'static str) -> (Stage, JsString, JsString) {
    let mut stage = Stage::new(tool);
    let frame = stage.add(
        "FRAME",
        None,
        &format!(r#""x":100,"y":100,"width":200,"height":100,"cornerRadius":8,{STROKE}"#),
    );
    let text = stage.add(
        "TEXT",
        Some(&frame),
        r#""x":20,"y":20,"width":100,"height":24,"text":"Hello","fontSize":16"#,
    );
    stage.select(&[&frame]);
    stage.drag((300.0, 200.0), &[(400.0, 250.0), (500.0, 300.0)], false);
    (stage, frame, text)
}

#[test]
fn the_scale_tool_grows_the_text_and_the_stroke_with_the_frame() {
    let (mut stage, frame, text) = doubled_frame("SCALE");
    assert_eq!(stage.bounds(&frame), [100.0, 100.0, 400.0, 200.0]);
    assert_eq!(num(&stage.node(&text).font_size), 32.0);
    assert_eq!(stage.weight(&frame), 4.0);
    assert_eq!(num(&stage.node(&frame).corner_radius), 16.0);
    assert_eq!(stage.bounds(&text), [140.0, 140.0, 200.0, 48.0]);
    stage.undo();
    assert_eq!(stage.bounds(&frame), [100.0, 100.0, 200.0, 100.0]);
    assert_eq!(num(&stage.node(&text).font_size), 16.0);
    assert_eq!(stage.weight(&frame), 2.0);
    assert!(!stage.editor.undo.can_undo(), "the drag is one step");
}

#[test]
fn the_move_tool_leaves_the_text_and_the_stroke_as_they_are() {
    let (stage, frame, text) = doubled_frame("SELECT");
    assert_eq!(stage.bounds(&frame), [100.0, 100.0, 400.0, 200.0]);
    assert_eq!(num(&stage.node(&text).font_size), 16.0);
    assert_eq!(stage.weight(&frame), 2.0);
    assert_eq!(num(&stage.node(&frame).corner_radius), 8.0);
}

const SHADOW: &str = r#""effects":[{"type":"DROP_SHADOW","color":{"r":0,"g":0,"b":0,"a":1},"offset":{"x":1,"y":3},"radius":4,"spread":1,"visible":true,"blendMode":"NORMAL"}]"#;
const LABEL: &str = r#""text":"Hi","fontSize":16,"textAutoResize":"NONE""#;

/// The scenes of `scale_drag.json`, with the Scale tool on: the layers it lists, selected or not.
fn scene(name: &str) -> (Stage, Vec<JsString>) {
    let mut stage = Stage::new("SCALE");
    let layers = match name {
        "turned" => {
            let outer = stage.add(
                "FRAME",
                None,
                r#""x":50,"y":60,"width":400,"height":300,"rotation":15"#,
            );
            let frame = stage.add(
                "FRAME",
                Some(&outer),
                &format!(
                    r#""x":100,"y":80,"width":120,"height":80,"rotation":30,"cornerRadius":8,{STROKE},{SHADOW}"#
                ),
            );
            let text = stage.add(
                "TEXT",
                Some(&frame),
                &format!(r#""x":10,"y":10,"width":60,"height":24,{LABEL}"#),
            );
            stage.select(&[&frame]);
            vec![frame, text]
        }
        "flipped" => {
            let layer = stage.add(
                "RECTANGLE",
                None,
                &format!(
                    r#""x":50,"y":60,"width":120,"height":80,"rotation":20,"flipX":true,{STROKE}"#
                ),
            );
            stage.select(&[&layer]);
            vec![layer]
        }
        "several" => {
            let turned = stage.add(
                "RECTANGLE",
                None,
                &format!(r#""x":10,"y":20,"width":100,"height":50,"rotation":30,{STROKE}"#),
            );
            let text = stage.add(
                "TEXT",
                None,
                &format!(r#""x":200,"y":100,"width":80,"height":24,{LABEL}"#),
            );
            let locked = stage.add(
                "RECTANGLE",
                None,
                r#""x":400,"y":300,"width":80,"height":24,"locked":true"#,
            );
            stage.select(&[&turned, &text, &locked]);
            vec![turned, text, locked]
        }
        "stack" => {
            let frame = stage.add(
                "FRAME",
                None,
                r#""x":50,"y":60,"width":200,"height":100,"layoutMode":"HORIZONTAL","itemSpacing":10,"paddingLeft":12,"paddingTop":8,"paddingRight":12,"paddingBottom":8"#,
            );
            let first = stage.add("RECTANGLE", Some(&frame), r#""width":40,"height":30"#);
            let second = stage.add(
                "RECTANGLE",
                Some(&frame),
                r#""width":50,"height":30,"cornerRadius":4"#,
            );
            stage.select(&[&frame]);
            vec![frame, first, second]
        }
        other => panic!("no scene {other}"),
    };
    (stage, layers)
}

/// What a scale changes, in the order `scale_drag.json` lists it.
fn values(stage: &Stage, layers: &[JsString]) -> Vec<Vec<f64>> {
    let layer = |id: &JsString| {
        let node = stage.node(id);
        let weight = node.strokes.value().and_then(|strokes| strokes.first());
        let radius = node.effects.value().and_then(|effects| effects.first());
        vec![
            num(&node.x),
            num(&node.y),
            num(&node.width),
            num(&node.height),
            num(&node.rotation),
            num(&node.font_size),
            num(&node.corner_radius),
            weight.map_or(0.0, |stroke| stroke.weight),
            match radius {
                Some(Effect::ShadowEffect(shadow)) => shadow.radius,
                _ => 0.0,
            },
            num(&node.item_spacing),
            num(&node.padding_left),
        ]
    };
    layers.iter().map(layer).collect()
}

fn listed(value: &serde_json::Value) -> Vec<Vec<f64>> {
    serde_json::from_value(value.clone()).expect("rows of numbers")
}

/// The angle a resize cursor is turned by.
fn turned(cursor: Option<&str>) -> Option<&str> {
    cursor?.split_once("rotate(")?.1.split(')').next()
}

/// Every handle, with and without Alt, on a turned layer in a turned frame, a flipped one, several
/// layers with a locked one among them, and an auto layout frame: as the TS editor leaves them.
#[test]
fn every_handle_scales_as_in_the_ts_editor() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("scale_drag.json")).expect("json");
    let cases = cases.as_object().expect("cases");
    assert_eq!(cases.len(), 4 * 8 * 2);
    for (name, case) in cases {
        let (mut stage, layers) = scene(name.split(' ').next().expect("scene"));
        let alt = name.ends_with(" alt");
        let press: (f64, f64) = serde_json::from_value(case["press"].clone()).expect("point");
        let angle = case["cursor"].as_str();
        assert_eq!(
            turned(stage.hover(press).as_deref()),
            angle,
            "{name}: hover"
        );
        assert!(stage.press(press), "{name}: press");
        assert_eq!(stage.gesture.drag_kind(), Some("scale"), "{name}");
        assert_eq!(
            turned(stage.gesture.cursor.as_deref()),
            angle,
            "{name}: held"
        );
        stage.move_to((press.0 + 13.0, press.1 + 7.0), alt);
        stage.move_to((press.0 + 37.0, press.1 - 21.0), alt);
        assert!(!stage.editor.view.transforming, "{name}");
        stage.release();
        assert_eq!(values(&stage, &layers), listed(&case["after"]), "{name}");
        stage.undo();
        assert_eq!(
            values(&stage, &layers),
            listed(&case["undone"]),
            "{name}: undone"
        );
        assert!(!stage.editor.undo.can_undo(), "{name}: one step");
    }
}

fn plain(stage: &mut Stage, fields: &str) -> JsString {
    let layer = stage.add("RECTANGLE", None, &format!("{fields},{STROKE}"));
    stage.select(&[&layer]);
    layer
}

#[test]
fn a_drag_past_the_opposite_corner_stops_at_the_smallest_factor() {
    let mut stage = Stage::new("SCALE");
    let layer = plain(&mut stage, r#""x":0,"y":0,"width":400,"height":200"#);
    stage.drag((400.0, 200.0), &[(1.0, 1.0)], false);
    assert_eq!(stage.bounds(&layer), [0.0, 0.0, 4.0, 2.0]);
    assert_eq!(stage.weight(&layer), 0.02);
}

#[test]
fn a_line_scales_along_its_length() {
    let mut stage = Stage::new("SCALE");
    let line = stage.add(
        "LINE",
        None,
        &format!(r#""x":0,"y":300,"width":100,"height":0,{STROKE}"#),
    );
    stage.select(&[&line]);
    stage.drag((103.0, 300.0), &[(153.0, 330.0)], false);
    assert_eq!(num(&stage.node(&line).width), 150.0);
    assert_eq!(num(&stage.node(&line).height), 0.0);
    assert_eq!(stage.weight(&line), 3.0);
}

#[test]
fn escape_puts_everything_back() {
    let mut stage = Stage::new("SCALE");
    let layer = plain(&mut stage, r#""x":10,"y":10,"width":100,"height":50"#);
    stage.press((110.0, 60.0));
    stage.move_to((210.0, 60.0), false);
    assert_eq!(stage.bounds(&layer), [10.0, 10.0, 200.0, 100.0]);
    assert_eq!(stage.gesture.held_corner(), Some((210.0, 60.0)));
    let taken = stage
        .gesture
        .key_down(&mut stage.editor, &mut stage.graph, "Escape");
    assert_eq!(taken, Ok(true));
    assert_eq!(stage.gesture.drag_kind(), None);
    assert_eq!(stage.gesture.cursor, None);
    assert_eq!(stage.bounds(&layer), [10.0, 10.0, 100.0, 50.0]);
    assert_eq!(stage.weight(&layer), 2.0);
    // The pointer that is still down changes nothing any more.
    stage.move_to((310.0, 60.0), false);
    stage.release();
    assert_eq!(stage.bounds(&layer), [10.0, 10.0, 100.0, 50.0]);
    assert!(!stage.editor.undo.can_undo());
}

#[test]
fn a_press_away_from_the_handles_moves_or_turns_the_layer() {
    let mut stage = Stage::new("SCALE");
    let fill = r#""fills":[{"type":"SOLID","color":{"r":1,"g":0,"b":0,"a":1},"opacity":1,"visible":true}]"#;
    let layer = plain(
        &mut stage,
        &format!(r#""x":100,"y":100,"width":100,"height":50,{fill}"#),
    );
    assert_eq!(stage.hover((150.0, 125.0)), None);
    stage.press((150.0, 125.0));
    assert_eq!(stage.gesture.drag_kind(), Some("move"));
    stage.release();
    stage.press((209.0, 159.0));
    assert_eq!(stage.gesture.drag_kind(), Some("rotate"));
    stage.release();
    assert_eq!(stage.bounds(&layer), [100.0, 100.0, 100.0, 50.0]);
}

/// A section, a locked layer outside the box and a read-only document: their handles do nothing.
#[test]
fn a_handle_that_cannot_scale_does_nothing() {
    let mut stage = Stage::new("SCALE");
    let section = stage.add("SECTION", None, r#""width":100,"height":50"#);
    stage.select(&[&section]);
    assert_eq!(stage.hover((100.0, 50.0)), None);
    assert!(!stage.press((100.0, 50.0)));
    assert_eq!(stage.gesture.drag_kind(), None);
    assert_eq!(stage.editor.state.selected_ids, [section]);

    let mut stage = Stage::new("SCALE");
    let free = plain(&mut stage, r#""width":100,"height":50"#);
    let locked = plain(
        &mut stage,
        r#""x":200,"y":100,"width":100,"height":50,"locked":true"#,
    );
    stage.select(&[&free, &locked]);
    assert!(!stage.press((300.0, 150.0)));
    assert_eq!(stage.gesture.drag_kind(), None);

    stage.select(&[&free]);
    stage
        .editor
        .set_read_only(&mut stage.graph, true, None)
        .expect("read-only");
    stage.editor.view.active_tool = "SCALE";
    assert!(!stage.press((100.0, 50.0)));
    assert_eq!(stage.hover((100.0, 50.0)), None);
}

/// Away from the scale handles a press is the Move tool's: padding is dragged, and a right press
/// on a handle scales as a left one does.
#[test]
fn padding_is_dragged_with_the_scale_tool_too() {
    let mut stage = Stage::new("SCALE");
    let frame = stage.add(
        "FRAME",
        None,
        r#""x":100,"y":100,"width":240,"height":240,"layoutMode":"VERTICAL","paddingLeft":40,"paddingTop":40"#,
    );
    stage.add(
        "RECTANGLE",
        Some(&frame),
        r#""x":40,"y":40,"width":100,"height":60"#,
    );
    stage.select(&[&frame]);
    stage.press((220.0, 120.0));
    assert_eq!(stage.gesture.drag_kind(), Some("auto-layout"));
    stage.move_to((220.0, 130.0), false);
    stage.release();
    assert_ne!(num(&stage.node(&frame).padding_top), 40.0);
    assert_eq!(num(&stage.node(&frame).width), 240.0);

    let pointer = Pointer {
        button: 2,
        ..at(340.0, 340.0)
    };
    let pressed = stage
        .gesture
        .press(&mut stage.editor, &mut stage.graph, pointer);
    assert_eq!(pressed, Ok(true));
    assert_eq!(stage.gesture.drag_kind(), Some("scale"));
}
