//! FX: the app graph keeps no delivered-event journal, and a typed width stays one undo step.

use pairdraw_desktop::{
    Modifiers, Panels, PointerKind, headless_app, headless_shell, headless_window,
};
use slint::ComponentHandle as _;

fn open_blank(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pairdraw-fx-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("doc.pen");
    std::fs::write(&file, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&file.to_string_lossy(), 1280.0, 800.0).expect("open");
    headless_window()
        .expect("window")
        .global::<Panels>()
        .invoke_choose_view("design".into());
    dir
}

fn drag_tool(tool: &str, x0: f64, y0: f64, x1: f64, y1: f64) {
    let shell = headless_shell().expect("shell");
    let mut shell = shell.borrow_mut();
    shell.choose_tool(tool);
    let mods = Modifiers::default();
    shell.canvas_pointer(PointerKind::Down, x0, y0, 0, mods);
    shell.canvas_pointer(PointerKind::Move, x1, y1, 0, mods);
    shell.canvas_pointer(PointerKind::Up, x1, y1, 0, mods);
    shell.choose_tool("SELECT");
}

fn width() -> f64 {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let id = &app.editor.state.selected_ids[0];
    let node = app.document.graph().node(id).expect("selected node");
    node.width.value().copied().expect("width")
}

fn steps() -> usize {
    let app = headless_app().expect("app");
    let app = app.borrow();
    (0..)
        .take_while(|depth| app.editor.undo.peek_undo(f64::from(*depth)).is_some())
        .count()
}

fn journal_stays_empty_over_drag_and_width_edit() {
    let dir = open_blank("journal");
    {
        let app = headless_app().expect("app");
        let mut app = app.borrow_mut();
        let drained = app.document.graph_mut().drain();
        assert!(
            drained.is_empty(),
            "open_journal: {} deliveries",
            drained.len()
        );
    }
    drag_tool("RECTANGLE", 100.0, 100.0, 300.0, 200.0);
    {
        let app = headless_app().expect("app");
        let mut app = app.borrow_mut();
        let drained = app.document.graph_mut().drain();
        assert!(
            drained.is_empty(),
            "create_journal: {} deliveries",
            drained.len()
        );
    }
    {
        let shell = headless_shell().expect("shell");
        let mut shell = shell.borrow_mut();
        let mods = Modifiers::default();
        shell.canvas_pointer(PointerKind::Down, 200.0, 150.0, 0, mods);
        for step in 1..=10 {
            shell.canvas_pointer(
                PointerKind::Move,
                200.0 + step as f64 * 6.0,
                150.0 + step as f64 * 3.0,
                0,
                mods,
            );
        }
        shell.canvas_pointer(PointerKind::Up, 260.0, 180.0, 0, mods);
    }
    {
        let app = headless_app().expect("app");
        let mut app = app.borrow_mut();
        let drained = app.document.graph_mut().drain();
        assert!(
            drained.is_empty(),
            "drag_journal: {} deliveries",
            drained.len()
        );
    }
    let window = headless_window().expect("window");
    window
        .global::<Panels>()
        .invoke_field("width".into(), "150".into());
    assert_eq!(width(), 150.0);
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    let drained = app.document.graph_mut().drain();
    assert!(
        drained.is_empty(),
        "width_journal: {} deliveries",
        drained.len()
    );
    drop(app);
    let _ = std::fs::remove_dir_all(dir);
}

fn typing_width_is_one_undo_step_and_same_document() {
    let dir = open_blank("width");
    drag_tool("RECTANGLE", 100.0, 100.0, 300.0, 200.0);
    let selected = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        app.editor.state.selected_ids[0].clone()
    };
    let before = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        app.document.graph().node(&selected).expect("node").clone()
    };
    let before_steps = steps();
    let window = headless_window().expect("window");
    window
        .global::<Panels>()
        .invoke_field("width".into(), "240".into());
    assert_eq!(width(), 240.0);
    let app = headless_app().expect("app");
    let app_ref = app.borrow();
    assert_eq!(
        app_ref
            .editor
            .undo
            .undo_label()
            .map(|label| String::from_utf16_lossy(&label.0))
            .as_deref(),
        Some("Change width")
    );
    drop(app_ref);
    assert_eq!(steps(), before_steps + 1, "one undo step");
    assert!(
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .dispatch("edit.undo")
    );
    let app = headless_app().expect("app");
    let app = app.borrow();
    let after_undo = app.document.graph().node(&selected).expect("node");
    assert_eq!(after_undo, &before, "undo restores the same node");
    assert_eq!(steps(), before_steps);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn fx3_journal_and_width_typing() {
    journal_stays_empty_over_drag_and_width_edit();
    typing_width_is_one_undo_step_and_same_document();
}
