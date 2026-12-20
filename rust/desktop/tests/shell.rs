//! The shell on Slint's testing backend: keys through the shortcut registry, the native menu's
//! items, the command palette and the toasts. One test, because the testing backend and the
//! headless session belong to one thread.

use pairdraw_desktop::shell::ToastTone;
use pairdraw_desktop::{headless_app, headless_canvas_region, headless_shell, headless_window};
use slint::ComponentHandle as _;
use slint::platform::{Key, WindowEvent};

fn press(text: &str, modifiers: &[Key]) {
    let window = headless_window().expect("window");
    for key in modifiers {
        window.window().dispatch_event(WindowEvent::KeyPressed {
            text: (*key).into(),
        });
    }
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.into() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: text.into() });
    for key in modifiers.iter().rev() {
        window.window().dispatch_event(WindowEvent::KeyReleased {
            text: (*key).into(),
        });
    }
}

fn zoom() -> f64 {
    headless_app().expect("app").borrow().viewport.zoom
}

#[test]
fn shell_drives_the_editor() {
    let dir = std::env::temp_dir().join(format!("pairdraw-shell-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(
        &pen,
        r##"{"version":"2.8","children":[{"type":"rectangle","id":"r1","x":0,"y":0,"width":100,"height":80,"fill":"#ff0000"}]}"##,
    )
    .expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");

    // The canvas region sits under the 44px top bar.
    assert_eq!(headless_canvas_region(), Some((0.0, 44.0, 1280.0, 756.0)));
    let app = headless_app().expect("app");
    assert_eq!(
        (app.borrow().viewport.width, app.borrow().viewport.height),
        (1280.0, 756.0)
    );

    // Accessible roles and labels of the flow-touchable controls (ADR-061, inventory §2.2/2.5).
    let window = headless_window().expect("window");
    let role = |label: &str| {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(&*window, label)
            .find_map(|element| element.accessible_role())
    };
    use i_slint_backend_testing::AccessibleRole;
    assert_eq!(role("Pairdraw"), Some(AccessibleRole::Image));
    assert_eq!(role("Notifications (F8)"), Some(AccessibleRole::Groupbox));

    // ⌘= and ⌘- (Slint's `Control` is ⌘ on macOS) zoom about the canvas centre.
    let start = zoom();
    press("=", &[Key::Control]);
    let zoomed_in = zoom();
    assert!(zoomed_in > start, "{start} -> {zoomed_in}");
    press("-", &[Key::Control]);
    assert!(zoom() < zoomed_in);
    // Shift+1 fits the page, Shift+2 zooms to the selection once there is one.
    app.borrow_mut().viewport.zoom = 7.0;
    press("!", &[Key::Shift]);
    assert!((zoom() - 7.0).abs() > 1e-6, "zoom to fit ran");
    press("a", &[Key::Control]);
    assert_eq!(
        app.borrow().editor.state.selected_ids.len(),
        1,
        "select all"
    );
    app.borrow_mut().viewport.zoom = 0.1;
    press("@", &[Key::Shift]);
    assert!((zoom() - 0.1).abs() > 1e-6, "zoom to selection ran");

    // The menu path a flow's `menu` step names runs the item.
    let shell = headless_shell().expect("shell");
    shell
        .borrow_mut()
        .run_menu_path(&["View".into(), "Zoom to 100%".into()])
        .expect("menu");
    assert!((zoom() - 1.0).abs() < 1e-9);
    assert!(
        shell
            .borrow_mut()
            .run_menu_path(&["Edit".into(), "Copy".into()])
            .is_err(),
        "a later slice's item stays disabled"
    );

    // ⌘K opens the palette; searching "zoom" keeps the View group's zoom items.
    press("k", &[Key::Control]);
    assert!(shell.borrow().palette_is_open());
    assert_eq!(role("Search commands"), Some(AccessibleRole::TextInput));
    assert_eq!(role("Close"), Some(AccessibleRole::Button));
    assert_eq!(role("Zoom in"), None, "rows wait for a query");
    shell.borrow_mut().palette_query_edited("zoom");
    let rows = shell.borrow().palette_row_labels();
    let labels: Vec<&str> = rows.iter().map(|(_, label, _)| label.as_str()).collect();
    assert_eq!(labels[0], "View");
    assert!(labels.contains(&"Zoom in"), "{labels:?}");
    assert!(labels.contains(&"Zoom to fit"), "{labels:?}");
    assert_eq!(role("Zoom in"), Some(AccessibleRole::ListItem));
    shell.borrow_mut().palette_query_edited("qqqqqq");
    assert!(shell.borrow().palette_row_labels().is_empty());
    // Enter runs the highlighted item and closes the palette.
    shell.borrow_mut().palette_query_edited("zoom in");
    app.borrow_mut().viewport.zoom = 1.0;
    window.invoke_palette_run_highlighted();
    assert!(!shell.borrow().palette_is_open());
    assert!(zoom() > 1.0, "zoom in ran from the palette");

    // Toasts: the same message adds to the count; five at most.
    shell
        .borrow_mut()
        .toast("Copied as PNG", ToastTone::Default);
    shell
        .borrow_mut()
        .toast("Copied as PNG", ToastTone::Default);
    let toasts = window.get_toasts();
    use slint::Model as _;
    assert_eq!(toasts.row_count(), 1);
    assert_eq!(toasts.row_data(0).expect("toast").count, 2);
    for index in 0..7 {
        shell
            .borrow_mut()
            .toast(&format!("m{index}"), ToastTone::Error);
    }
    assert_eq!(window.get_toasts().row_count(), 5);
    let _ = std::fs::remove_dir_all(&dir);
}
