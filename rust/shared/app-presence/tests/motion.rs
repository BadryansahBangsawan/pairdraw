//! The pointers' motion against what `src/app/presence/cursor-motion.ts` drew, recorded by
//! `rust/parity/app-presence/record.ts`: every position, label, view and wake.

use app_presence::Point;
use app_presence::stage::{Scene, Stage, Target, ViewCenter, Wake};
use serde_json::Value;

fn number(value: &Value, field: &str) -> f64 {
    value[field].as_f64().expect("a number")
}

fn point(value: &Value) -> Point {
    Point {
        x: number(value, "x"),
        y: number(value, "y"),
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn draws_what_the_typescript_drew() {
    let scripts: Value =
        serde_json::from_str(include_str!("fixtures/motion.json")).expect("the recording");
    let mut rows_seen = 0;
    for (name, rows) in scripts.as_object().expect("scripts") {
        let mut stage = Stage::default();
        let mut scene = Scene {
            now: 0.0,
            animate: true,
            floats: true,
            visible: true,
            zoom: 1.0,
        };
        let mut view = Point::default();
        let mut cursors = Vec::new();
        for (at, row) in rows.as_array().expect("rows").iter().enumerate() {
            rows_seen += 1;
            let what = format!("{name}, row {at}");
            scene.now = number(row, "now");
            let op = &row["op"];
            let mut drawn = None;
            match op["op"].as_str() {
                None => drawn = Some(stage.step(scene)),
                Some("show") => {
                    let targets = op["targets"].as_array().expect("targets");
                    let targets = targets.iter().map(|target| Target {
                        id: target["id"].as_str().expect("an id").to_owned(),
                        word: "Writing".to_owned(),
                        at: point(target),
                    });
                    drawn = Some(stage.show(targets.collect(), scene));
                }
                Some("glide") => {
                    let from = ViewCenter {
                        at: view,
                        zoom: scene.zoom,
                    };
                    let to = ViewCenter {
                        at: point(op),
                        zoom: number(op, "zoom"),
                    };
                    if let Some(at_once) = stage.glide_view(from, to, scene) {
                        view = at_once.at;
                        scene.zoom = at_once.zoom;
                    }
                }
                Some("stop") => stage.stop_view(),
                Some("animate") => scene.animate = op["on"] == true,
                Some("visible") => scene.visible = op["on"] == true,
                Some("zoom") => scene.zoom = number(op, "zoom"),
                Some(other) => panic!("{what}: unknown op {other}"),
            }
            if let Some(drawn) = drawn {
                cursors = drawn.cursors;
                if let Some(moved) = drawn.view {
                    view = moved.at;
                    scene.zoom = moved.zoom;
                }
            }
            let expected = row["cursors"].as_array().expect("cursors");
            assert_eq!(cursors.len(), expected.len(), "{what}: how many");
            for (cursor, expected) in cursors.iter().zip(expected) {
                assert_eq!(Some(cursor.id.as_str()), expected["id"].as_str(), "{what}");
                assert_eq!(
                    cursor.status.as_deref(),
                    expected["status"].as_str(),
                    "{what}: label"
                );
                let at = point(expected);
                assert!(
                    near(cursor.at.x, at.x) && near(cursor.at.y, at.y),
                    "{what}: {:?} is not {at:?}",
                    cursor.at
                );
            }
            let expected = &row["view"];
            assert!(
                near(view.x, number(expected, "x"))
                    && near(view.y, number(expected, "y"))
                    && near(scene.zoom, number(expected, "zoom")),
                "{what}: view {view:?} at {} is not {expected}",
                scene.zoom
            );
            match (stage.wake(), &row["wake"]) {
                (None, Value::Null) => {}
                (Some(Wake::Frame), wake) if wake["frame"] == true => {}
                (Some(Wake::At(at)), wake) if wake["frame"] == false => {
                    assert!(
                        near(at, scene.now + number(wake, "after")),
                        "{what}: wakes at {at}"
                    );
                }
                (wake, expected) => panic!("{what}: wakes {wake:?}, not {expected}"),
            }
        }
    }
    assert!(rows_seen > 200, "the recording holds only {rows_seen} rows");
}

#[test]
fn a_pointer_that_does_not_float_asks_for_no_more_frames_once_it_arrived() {
    let mut stage = Stage::default();
    let mut scene = Scene {
        now: 0.0,
        animate: true,
        floats: false,
        visible: true,
        zoom: 1.0,
    };
    let at = |x: f64| {
        vec![Target {
            id: "a".to_owned(),
            word: String::new(),
            at: Point { x, y: 0.0 },
        }]
    };
    stage.show(at(0.0), scene);
    scene.now = 2000.0;
    stage.show(at(100.0), scene);
    assert_eq!(stage.wake(), Some(Wake::Frame));
    scene.now = 5000.0;
    let drawn = stage.step(scene);
    assert_eq!(drawn.cursors[0].at, Point { x: 100.0, y: 0.0 });
    assert_eq!(stage.wake(), None);
}
