//! After a turn of the wheel the window tells the pointer's place again. What is under it is looked up once for all
//! the turns that came in one go: with 10,000 layers each look took longer than the turns came apart.

use std::time::Duration;

use pairdraw_desktop::{MainWindow, headless_app, headless_window};
use scene_graph::types::JsString;

fn pointer_told(window: &MainWindow, x: f32, y: f32) {
    window.invoke_canvas_pointer(1, x, y, 0, false, false, false, false);
}

fn hovered() -> Option<JsString> {
    let app = headless_app().expect("app");
    let app = app.borrow();
    app.editor.view.hovered_node_id.clone()
}

fn pan(by: f64) {
    let app = headless_app().expect("app");
    app.borrow_mut().viewport.pan_x += by;
}

#[test]
fn turns_of_the_wheel_look_under_the_pointer_once() {
    let dir = std::env::temp_dir().join(format!("pairdraw-wheel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("doc.pen");
    std::fs::write(
        &file,
        r##"{"version":"2.8","children":[{"type":"rectangle","id":"r","x":0,"y":0,"width":100,"height":100,"fill":"#ff0000"}]}"##,
    )
    .expect("write");
    pairdraw_desktop::open_headless(&file.to_string_lossy(), 1280.0, 800.0).expect("open");
    let window = headless_window().expect("window");
    let (x, y) = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let (x, y) = app.viewport.canvas_to_screen(50.0, 50.0);
        (x as f32, y as f32)
    };
    pointer_told(&window, x, y);
    let layer = hovered();
    assert!(layer.is_some(), "a move looks at once");

    pan(5000.0);
    pointer_told(&window, x, y);
    pan(100.0);
    pointer_told(&window, x, y);
    assert_eq!(hovered(), layer, "the turns are not done yet");
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
    assert_eq!(hovered(), None, "nothing lies there any more");

    pan(-5100.0);
    pointer_told(&window, x, y);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
    assert_eq!(hovered(), layer, "the layer is back");
    let _ = std::fs::remove_dir_all(&dir);
}
