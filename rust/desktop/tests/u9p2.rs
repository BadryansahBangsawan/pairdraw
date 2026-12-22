//! The Design panel header's layer type menu (`LayerTypeMenu.vue`) and the question before a main
//! component turns back into a frame (`ComponentToFrameDialog.vue`), with undo.

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::{
    App, MainWindow, Modifiers, Panels, PointerKind, U9P2, headless_app, headless_shell,
    headless_window,
};
use slint::{ComponentHandle as _, Model as _};

fn press(window: &MainWindow, label: &str, role: AccessibleRole) {
    ElementHandle::find_by_accessible_label(window, label)
        .find(|el| el.accessible_role() == Some(role))
        .unwrap_or_else(|| panic!("no {role:?} named {label}"))
        .invoke_accessible_default_action();
}

fn selected_type(app: &App) -> String {
    app.editor
        .state
        .selected_ids
        .first()
        .and_then(|id| app.document.graph().node(id))
        .and_then(|node| node.type_.value())
        .map_or("", |t| t.as_str())
        .to_owned()
}

fn rows(ui: &U9P2) -> Vec<(String, bool, bool)> {
    ui.get_layer_type_items()
        .iter()
        .map(|r| (r.value.to_string(), r.enabled, r.current))
        .collect()
}

fn row(value: &str, enabled: bool, current: bool) -> (String, bool, bool) {
    (value.to_owned(), enabled, current)
}

#[test]
fn layer_type_menu_and_component_to_frame() {
    let dir = std::env::temp_dir().join(format!("pairdraw-u9p2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");
    let window = headless_window().expect("window");
    let shell = headless_shell().expect("shell");
    let app = headless_app().expect("app");
    let ui = window.global::<U9P2>();
    window
        .global::<Panels>()
        .invoke_choose_view("design".into());

    let drag = |tool: &str, from: (f64, f64), to: (f64, f64)| {
        let mut shell = shell.borrow_mut();
        let none = Modifiers::default();
        shell.choose_tool(tool);
        shell.canvas_pointer(PointerKind::Down, from.0, from.1, 0, none);
        shell.canvas_pointer(PointerKind::Move, to.0, to.1, 0, none);
        shell.canvas_pointer(PointerKind::Up, to.0, to.1, 0, none);
        shell.choose_tool("SELECT");
    };

    // A rectangle has no menu.
    drag("RECTANGLE", (700.0, 500.0), (780.0, 560.0));
    assert!(!ui.get_layer_type_shown());

    // A frame: the menu opens from the header, with its own type checked.
    drag("FRAME", (420.0, 140.0), (640.0, 380.0));
    assert!(ui.get_layer_type_shown());
    press(&window, "Layer type", AccessibleRole::Button);
    assert!(ui.get_layer_type_open());
    let open_rows = rows(&ui);
    assert_eq!(open_rows[0], row("SECTION", true, false));
    assert_eq!(open_rows[1], row("FRAME", true, true));
    assert_eq!(open_rows[2].0, "GROUP");

    // Escape closes it and keeps the selection.
    assert!(shell.borrow_mut().escape_or_deselect());
    assert!(!ui.get_layer_type_open());
    assert_eq!(selected_type(&app.borrow()), "FRAME");

    // The layer's own type only closes the menu.
    let changes = app.borrow().editor.undo.changes();
    press(&window, "Layer type", AccessibleRole::Button);
    press(&window, "Frame", AccessibleRole::ListItem);
    assert!(!ui.get_layer_type_open());
    assert_eq!(app.borrow().editor.undo.changes(), changes);

    // Frame to section, and back with undo.
    press(&window, "Layer type", AccessibleRole::Button);
    press(&window, "Section", AccessibleRole::ListItem);
    assert_eq!(selected_type(&app.borrow()), "SECTION");
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert_eq!(selected_type(&app.borrow()), "FRAME");

    // A component asks first; Cancel changes nothing.
    assert!(shell.borrow_mut().dispatch("selection.createComponent"));
    assert_eq!(selected_type(&app.borrow()), "COMPONENT");
    press(&window, "Layer type", AccessibleRole::Button);
    assert_eq!(
        rows(&ui),
        [row("COMPONENT", true, true), row("FRAME", true, false)]
    );
    press(&window, "Frame", AccessibleRole::ListItem);
    assert!(ui.get_to_frame_open());
    assert_eq!(
        ui.get_to_frame_description(),
        "The main component becomes a frame. It has no instances to detach."
    );
    press(&window, "Cancel", AccessibleRole::Button);
    assert!(!ui.get_to_frame_open());
    assert_eq!(selected_type(&app.borrow()), "COMPONENT");

    // The menu command asks the same question, which counts the instances.
    let main = app.borrow().editor.state.selected_ids.clone();
    assert!(shell.borrow_mut().dispatch("selection.createInstance"));
    app.borrow_mut().editor.set_selected_ids(main);
    shell.borrow_mut().refresh_panels(true);
    assert!(shell.borrow_mut().dispatch("selection.convertToFrame"));
    assert!(ui.get_to_frame_open());
    assert!(ui.get_to_frame_description().ends_with("Instances: 1."));
    press(&window, "Convert to frame", AccessibleRole::Button);
    assert!(!ui.get_to_frame_open());
    assert_eq!(selected_type(&app.borrow()), "FRAME");
    let instances = |app: &App| {
        app.document
            .graph()
            .nodes()
            .filter(|n| n.type_.value().is_some_and(|t| t.as_str() == "INSTANCE"))
            .count()
    };
    assert_eq!(instances(&app.borrow()), 0);
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert_eq!(instances(&app.borrow()), 1);

    let _ = std::fs::remove_dir_all(&dir);
}
