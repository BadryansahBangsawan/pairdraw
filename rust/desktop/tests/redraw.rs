//! The canvas shows a layer as it is after an edit, also when it keeps drawings of the layer: the
//! picture of a layer with a shadow, and the paths of a vector.

use pairdraw_desktop::{App, Modifiers, PointerKind, headless_app, headless_shell};
use scene_graph::types::{JsString, decode_node_patch};

fn with_app<T>(run: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    run(&mut app)
}

/// The colour of the canvas at a point of the screen.
fn colour(x: usize, y: usize) -> [u8; 3] {
    let (pixels, width, _) = with_app(|app| app.render_canvas_rgba().expect("raster"));
    let index = (y * width as usize + x) * 4;
    [pixels[index], pixels[index + 1], pixels[index + 2]]
}

fn update(id: &JsString, json: &str) {
    let patch = decode_node_patch(json).expect("patch");
    with_app(|app| {
        app.editor
            .update_node_with_undo(app.document.graph_mut(), id, &patch, JsString::from("Edit"))
            .expect("update");
    });
}

fn preview(id: &JsString, json: &str) {
    let patch = decode_node_patch(json).expect("patch");
    with_app(|app| {
        app.document
            .graph_mut()
            .update_node_preview(id, patch)
            .expect("preview");
    });
}

fn undo() {
    with_app(|app| {
        app.editor
            .undo_or_redo(app.document.graph_mut(), false)
            .expect("undo")
    });
}

fn solid(r: u8, g: u8, b: u8) -> String {
    format!(
        r#"{{"fills":[{{"type":"SOLID","color":{{"r":{},"g":{},"b":{},"a":1}},"opacity":1,"visible":true}}]}}"#,
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0
    )
}

#[test]
fn an_edit_is_drawn() {
    let dir = std::env::temp_dir().join(format!("pairdraw-redraw-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("doc.pen");
    std::fs::write(&file, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&file.to_string_lossy(), 1280.0, 800.0).expect("open");
    {
        let shell = headless_shell().expect("shell");
        let mut shell = shell.borrow_mut();
        shell.choose_tool("RECTANGLE");
        let mods = Modifiers::default();
        shell.canvas_pointer(PointerKind::Down, 300.0, 200.0, 0, mods);
        shell.canvas_pointer(PointerKind::Move, 400.0, 300.0, 0, mods);
        shell.canvas_pointer(PointerKind::Up, 400.0, 300.0, 0, mods);
        shell.choose_tool("SELECT");
    }
    let id = with_app(|app| app.editor.state.selected_ids[0].clone());
    update(
        &id,
        r#"{"effects":[{"type":"DROP_SHADOW","color":{"r":0,"g":0,"b":0,"a":0.25},"offset":{"x":0,"y":4},"radius":4,"spread":0,"visible":true,"blendMode":"NORMAL"}]}"#,
    );
    update(&id, &solid(255, 0, 0));
    assert_eq!(colour(350, 250), [255, 0, 0], "a layer with a shadow");
    update(&id, &solid(0, 0, 255));
    assert_eq!(colour(350, 250), [0, 0, 255], "its new fill");
    undo();
    assert_eq!(colour(350, 250), [255, 0, 0], "the fill after an undo");
    preview(&id, &solid(0, 255, 0));
    assert_eq!(
        colour(350, 250),
        [0, 255, 0],
        "the fill while it is dragged"
    );

    // A square path becomes a triangle: the lower right corner is empty then.
    update(&id, &solid(255, 0, 0));
    update(&id, r#"{"effects":[]}"#);
    let square = r#""vertices":[{"x":0,"y":0},{"x":100,"y":0},{"x":100,"y":100},{"x":0,"y":100}],"segments":[{"start":0,"end":1,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}},{"start":1,"end":2,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}},{"start":2,"end":3,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}},{"start":3,"end":0,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}}],"regions":[{"windingRule":"NONZERO","loops":[[0,1,2,3]]}]"#;
    update(
        &id,
        &format!(r#"{{"type":"VECTOR","vectorNetwork":{{{square}}}}}"#),
    );
    assert_eq!(colour(385, 285), [255, 0, 0], "the corner of the square");
    let triangle = square.replace(r#"{"x":100,"y":100}"#, r#"{"x":50,"y":50}"#);
    update(&id, &format!(r#"{{"vectorNetwork":{{{triangle}}}}}"#));
    assert_ne!(colour(385, 285), [255, 0, 0], "the corner is gone");
    assert_eq!(colour(320, 220), [255, 0, 0], "the rest is still there");
    let _ = std::fs::remove_dir_all(&dir);
}
