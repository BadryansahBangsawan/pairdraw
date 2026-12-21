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

    // The canvas region sits under the 44px top bar, right of the 266px left sidebar (as the
    // TS F02 canvas, 1014x756).
    assert_eq!(headless_canvas_region(), Some((266.0, 44.0, 1014.0, 756.0)));
    let app = headless_app().expect("app");
    assert_eq!(
        (app.borrow().viewport.width, app.borrow().viewport.height),
        (1014.0, 756.0)
    );

    // Accessible roles and labels of the flow-touchable controls (ADR-061, inventory §2.2/2.5).
    let window = headless_window().expect("window");
    let role = |label: &str| {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(&*window, label)
            .filter_map(|element| element.accessible_role())
            .find(|role| *role != AccessibleRole::None)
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
    // Edit › Copy is enabled in slice U6; a still-unported later-slice item stays disabled.
    assert!(
        shell
            .borrow_mut()
            .run_menu_path(&["Edit".into(), "Copy".into()])
            .is_ok(),
        "Edit › Copy runs in slice U6"
    );
    // Object › Create Component is enabled in slice U4; a still-unported later-slice item stays disabled.
    assert!(
        shell
            .borrow_mut()
            .run_menu_path(&["Object".into(), "Create Component".into()])
            .is_ok(),
        "Object › Create Component runs in slice U4"
    );
    shell
        .borrow_mut()
        .run_menu_path(&["Edit".into(), "Undo".into()])
        .expect("undo create component");
    assert!(
        shell
            .borrow_mut()
            .run_menu_path(&["File".into(), "Export Prototype as Video…".into()])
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

    // The design panel's controls carry their Vue roles and labels (ADR-061).
    let panels = window.global::<pairdraw_desktop::Panels>();
    panels.invoke_choose_view("design".into());
    assert_eq!(role("Width"), Some(AccessibleRole::Spinbox));
    assert_eq!(role("Height"), Some(AccessibleRole::Spinbox));
    assert_eq!(role("Blend mode"), Some(AccessibleRole::Combobox));
    panels.invoke_open_color("fill:0".into(), 400.0);
    assert_eq!(role("Color picker"), Some(AccessibleRole::Groupbox));
    assert_eq!(role("Hue"), Some(AccessibleRole::Slider));
    panels.invoke_picker_close();
    assert_eq!(role("Color picker"), None);

    // `usePagePaletteGroup`: recent pages, then "Go to page…" listing every page, the current
    // one disabled; choosing a page switches to it.
    let first_page = app.borrow().page_id.clone();
    panels.invoke_add_page();
    let second_page = app.borrow().page_id.clone();
    assert_ne!(first_page, second_page, "a new page is shown");
    shell.borrow_mut().open_palette();
    let rows = shell.borrow().palette_row_labels();
    assert_eq!(rows[0], (true, "Pages".to_owned(), false));
    assert!(!rows[1].0, "a recent page row");
    assert_eq!(rows[2], (false, "Go to page…".to_owned(), false));
    assert_eq!(
        window
            .get_palette_rows()
            .row_data(1)
            .expect("row")
            .description,
        "Recent"
    );
    shell.borrow_mut().palette_run(2);
    let rows = shell.borrow().palette_row_labels();
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows[2].2, "the current page is disabled: {rows:?}");
    assert_eq!(
        window
            .get_palette_rows()
            .row_data(2)
            .expect("row")
            .description,
        "Current page"
    );
    shell.borrow_mut().palette_run(1);
    assert!(!shell.borrow().palette_is_open());
    assert_eq!(
        app.borrow().page_id,
        first_page,
        "the palette switched pages"
    );

    // Layers panel: a frame around the rectangle (⌥⌘G) shows collapsed; expanding it lists the
    // rectangle one level in, and clicking that row selects it.
    panels.invoke_choose_view("layers".into());
    press("a", &[Key::Control]);
    press("g", &[Key::Control, Key::Alt]);
    let rows = || -> Vec<(String, i32, bool, bool)> {
        panels
            .get_layers()
            .iter()
            .map(|r| (r.id.to_string(), r.level, r.has_children, r.expanded))
            .collect()
    };
    let before = rows();
    assert_eq!(before.len(), 1, "{before:?}");
    assert!(before[0].2 && !before[0].3, "a collapsed frame: {before:?}");
    panels.invoke_layer_toggle_expand(before[0].0.as_str().into());
    let after = rows();
    assert_eq!(after.len(), 2, "{after:?}");
    assert_eq!((after[1].0.as_str(), after[1].1), ("r1", 2));
    panels.invoke_layer_click("r1".into(), false, false);
    let selected: Vec<String> = app
        .borrow()
        .editor
        .state
        .selected_ids
        .iter()
        .map(|id| id.spelled())
        .collect();
    assert_eq!(selected, ["r1"]);
    panels.invoke_layer_toggle_expand(before[0].0.as_str().into());
    assert_eq!(rows().len(), 1, "collapsed again");

    // Pages panel: deleting the second page leaves one.
    panels.invoke_delete_page(second_page.spelled().into());
    assert_eq!(panels.get_pages().row_count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
