//! Input method composition on the canvas text editor, fed as winit `WindowEvent::Ime` values
//! through the window's winit filter body (`shell::handle_winit_ime`). A real input method is
//! not exercised: the events are synthesized.

use pairdraw_desktop::shell::handle_winit_ime;
use pairdraw_desktop::{Modifiers, PointerKind, headless_app, headless_shell, headless_window};
use slint::winit_030::winit::event::Ime;

fn layer_text() -> String {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let session = app.input.text.as_ref().expect("typing");
    let node = app.document.graph().node(&session.node_id).expect("layer");
    node.text
        .value()
        .map(|text| String::from_utf16_lossy(&text.0))
        .unwrap_or_default()
}

fn layer_runs() -> String {
    use scene_graph::types::{NodeField, NodePatch, Slot, encode_node_patch};
    let app = headless_app().expect("app");
    let app = app.borrow();
    let session = app.input.text.as_ref().expect("typing");
    let node = app.document.graph().node(&session.node_id).expect("layer");
    encode_node_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(
        node.style_runs.value().cloned().unwrap_or_default(),
    ))]))
}

fn bold(start: u32, length: u32) -> String {
    format!(
        r#"{{"styleRuns":[{{"length":{length},"start":{start},"style":{{"fontWeight":700}}}}]}}"#
    )
}

fn caret() -> (usize, usize) {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let session = app.input.text.as_ref().expect("typing");
    (session.cursor, session.anchor)
}

#[test]
fn composition_shows_inline_and_commits() {
    let dir = std::env::temp_dir().join(format!("pairdraw-ime-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");
    let shell = headless_shell().expect("shell");
    let window = headless_window().expect("window");

    // A text layer being typed: "ab", caret after "a".
    shell.borrow_mut().choose_tool("TEXT");
    for kind in [PointerKind::Move, PointerKind::Down, PointerKind::Up] {
        shell
            .borrow_mut()
            .canvas_pointer(kind, 600.0, 200.0, 0, Modifiers::default());
    }
    window.set_edit_text("ab".into());
    window.invoke_set_text_cursor(1, 1);
    shell.borrow_mut().text_edited("ab", 1, 1);
    assert_eq!((layer_text().as_str(), caret()), ("ab", (1, 1)));

    // The composition shows in the layer at the caret, with the caret after it; the field
    // reporting its own text meanwhile changes nothing.
    assert!(handle_winit_ime(
        &shell,
        &Ime::Preedit("ni".into(), Some((2, 2)))
    ));
    assert_eq!((layer_text().as_str(), caret()), ("anib", (3, 3)));
    shell.borrow_mut().text_edited("ab", 1, 1);
    assert_eq!(layer_text(), "anib");
    assert!(handle_winit_ime(
        &shell,
        &Ime::Preedit("你".into(), Some((3, 3)))
    ));
    assert_eq!((layer_text().as_str(), caret()), ("a你b", (2, 2)));
    assert!(headless_app().expect("app").borrow().composing());

    // The commit leaves its text, and the field takes it so typing goes on from there.
    assert!(handle_winit_ime(&shell, &Ime::Commit("你好".into())));
    assert_eq!((layer_text().as_str(), caret()), ("a你好b", (3, 3)));
    assert!(!headless_app().expect("app").borrow().composing());
    assert_eq!(window.get_edit_text().as_str(), "a你好b");

    // A composition over a range replaces it; an empty one puts the text back.
    shell.borrow_mut().text_edited("a你好b", 1, 7);
    assert_eq!(caret(), (1, 3));
    assert!(handle_winit_ime(&shell, &Ime::Preedit("x".into(), None)));
    assert_eq!(layer_text(), "axb");
    assert!(handle_winit_ime(&shell, &Ime::Preedit(String::new(), None)));
    assert_eq!((layer_text().as_str(), caret()), ("a你好b", (1, 3)));

    // Over a bold range the composition takes the style of the character before it, and a
    // cancelled one puts the runs back: the runs TS's `runsAfterTyping` gives.
    shell.borrow_mut().text_edited("a你好b", 7, 0);
    assert!(
        headless_app()
            .expect("app")
            .borrow_mut()
            .format_text(core_editor::e6::TextFormat::Bold)
            .expect("bold")
    );
    assert_eq!(layer_runs(), bold(0, 3));
    shell.borrow_mut().text_edited("a你好b", 4, 4);
    assert_eq!(caret(), (2, 2));
    assert!(handle_winit_ime(&shell, &Ime::Preedit("x".into(), None)));
    assert_eq!(
        (layer_text().as_str(), layer_runs()),
        ("a你x好b", bold(0, 4))
    );
    assert!(handle_winit_ime(&shell, &Ime::Preedit(String::new(), None)));
    assert_eq!(
        (layer_text().as_str(), layer_runs()),
        ("a你好b", bold(0, 3))
    );
    assert!(handle_winit_ime(&shell, &Ime::Preedit("x".into(), None)));
    assert!(handle_winit_ime(&shell, &Ime::Commit("xy".into())));
    assert_eq!(
        (layer_text().as_str(), layer_runs()),
        ("a你xy好b", bold(0, 5))
    );

    // The input method turning on or off is Slint's.
    assert!(!handle_winit_ime(&shell, &Ime::Enabled));
    assert!(!handle_winit_ime(&shell, &Ime::Disabled));
    // With no text being typed the events go on to Slint.
    assert!(shell.borrow_mut().canvas_key(&escape()));
    assert!(!handle_winit_ime(&shell, &Ime::Commit("z".into())));
}

fn escape() -> ui_commands::KeyEvent {
    ui_commands::KeyEvent {
        key: "Escape".into(),
        code: "Escape".into(),
        ..Default::default()
    }
}
