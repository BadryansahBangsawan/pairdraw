//! The icon picker, Insert icon and the Design panel's Icon section, over fixed replies of the icon
//! services: insert, swap, option, colour, reset, detach, failed search and retry, each with undo.

#[path = "../src/icon_stub.rs"]
mod icon_stub;

use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use icon_stub::{IconStub, Mode};
use pairdraw_desktop::{
    Icons, MainWindow, Paint, Panels, headless_app, headless_shell, headless_window,
};
use scene_graph::types::JsString;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

fn find(window: &MainWindow, label: &str, role: AccessibleRole) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(window, label)
        .find(|el| el.accessible_role() == Some(role))
}

fn press(window: &MainWindow, label: &str, role: AccessibleRole) {
    find(window, label, role)
        .unwrap_or_else(|| panic!("no {role:?} named {label}"))
        .invoke_accessible_default_action();
    settle();
}

fn send(window: &MainWindow, event: WindowEvent) {
    window.window().dispatch_event(event);
}

fn key(window: &MainWindow, text: impl Into<slint::SharedString>) {
    let text = text.into();
    send(window, WindowEvent::KeyPressed { text: text.clone() });
    send(window, WindowEvent::KeyReleased { text });
}

/// The pointer on the picker's saturation and brightness square, `x` and `y` from 0 to 1.
fn on_area(window: &MainWindow, x: f32, y: f32) -> LogicalPosition {
    let area = find(window, "Saturation, Brightness", AccessibleRole::Slider).expect("area");
    let (at, size) = (area.absolute_position(), area.size());
    LogicalPosition::new(at.x + size.width * x, at.y + size.height * y)
}

fn hold(window: &MainWindow, points: &[(f32, f32)]) {
    let button = PointerEventButton::Left;
    for (index, (x, y)) in points.iter().enumerate() {
        let position = on_area(window, *x, *y);
        send(window, WindowEvent::PointerMoved { position });
        if index == 0 {
            send(window, WindowEvent::PointerPressed { position, button });
        }
    }
}

fn let_go(window: &MainWindow, x: f32, y: f32) {
    let (position, button) = (on_area(window, x, y), PointerEventButton::Left);
    send(window, WindowEvent::PointerReleased { position, button });
}

/// The search delay and the answers after it.
fn settle() {
    mock_elapsed_time(Duration::from_millis(300));
    mock_elapsed_time(Duration::from_millis(1));
}

#[test]
fn insert_swap_draw_colour_reset_and_detach() {
    let dir = std::env::temp_dir().join(format!("pairdraw-icons-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 1600.0).expect("open");
    let window = headless_window().expect("window");
    let shell = headless_shell().expect("shell");
    let app = headless_app().expect("app");
    let ui = window.global::<Icons>();
    let stub = IconStub::new(Mode::Failed);
    shell.borrow_mut().set_media_sync(true);
    shell.borrow_mut().set_media_http(Arc::new(stub.clone()));

    let run = |id: &str| shell.borrow_mut().dispatch(id);
    let undo = || {
        assert!(run("edit.undo"));
        shell.borrow_mut().refresh_panels(true);
    };
    let redo = || {
        assert!(run("edit.redo"));
        shell.borrow_mut().refresh_panels(true);
    };
    let labels = || -> Vec<String> { ui.get_cells().iter().map(|c| c.label.to_string()).collect() };
    let search = |text: &str| {
        ui.set_query(text.into());
        ui.invoke_query_edited(text.into());
        settle();
    };
    let page = app.borrow().page_id.clone();
    let layers = || -> Vec<JsString> {
        app.borrow()
            .document
            .graph()
            .node(&page)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default()
    };
    let select = |ids: Vec<JsString>| app.borrow_mut().editor.set_selected_ids(ids);
    let icon = || -> (String, Option<js_value::JsValue>) {
        let id = layers().first().cloned().expect("icon frame");
        core_editor::e7::icons::frame_icon(app.borrow().document.graph(), &id).expect("icon")
    };
    let fill = || match icon().1 {
        Some(js_value::JsValue::Object(options)) => options.get("FILL").cloned(),
        _ => None,
    };
    let toasts = || -> Vec<String> {
        window
            .get_toasts()
            .iter()
            .map(|t| t.message.to_string())
            .collect()
    };

    // -- The picker: a hint first, then results with their sets; both ways to open it. In the dock it
    // shares the button of Place image, behind that button's mark.
    press(&window, "Place image… options", AccessibleRole::Button);
    press(&window, "Insert icon", AccessibleRole::ListItem);
    assert!(ui.get_inserting());
    assert_eq!(
        ui.get_empty_label(),
        "Type to search over 200,000 open-source icons"
    );
    assert!(shell.borrow_mut().escape_or_deselect());
    assert!(!ui.get_open());
    assert!(run("insert-icon"));
    assert!(ui.get_open());

    // A failed search says so, and the next one asks again.
    search("heart");
    assert!(labels().is_empty());
    assert_eq!(
        ui.get_empty_label(),
        "Icons could not be loaded. Check your connection."
    );
    *stub.mode.lock().expect("mode") = Mode::Empty;
    search("hear");
    assert_eq!(ui.get_empty_label(), "No icons found");
    *stub.mode.lock().expect("mode") = Mode::Ok;
    search("heart");
    assert_eq!(labels(), ["heart", "heart", "heart"]);
    assert_eq!(ui.get_footer_summary(), "3 results");
    assert!(ui.get_cells().iter().all(|cell| cell.drawn));

    // The set list narrows the search, and the set is kept for the next visit.
    press(&window, "Icon set", AccessibleRole::Combobox);
    ui.invoke_sets_query_edited("tabl".into());
    assert_eq!(ui.get_set_rows().row_count(), 2);
    ui.invoke_set_pick_highlighted();
    assert!(!ui.get_sets_open());
    assert_eq!(ui.get_set_name(), "Tabler Icons");
    assert_eq!(labels(), ["heart"]);
    search("");
    assert_eq!(ui.get_footer_summary(), "Tabler Icons · MIT · 5,900");
    press(&window, "Icon set", AccessibleRole::Combobox);
    ui.invoke_sets_query_edited("all icon".into());
    ui.invoke_set_pick_highlighted();
    assert_eq!(ui.get_set_name(), "All icon sets");

    // -- Insert, with undo and redo. The keys pick the first icon.
    search("home");
    ui.invoke_move(8);
    assert_eq!(ui.get_footer_label(), "home");
    let set = ui
        .get_cells()
        .iter()
        .position(|cell| cell.name == "material-symbols-rounded:home")
        .expect("material home");
    ui.invoke_pick(set as i32);
    settle();
    assert!(!ui.get_open());
    assert_eq!(icon().0, "material-symbols-rounded:home");
    assert_eq!(app.borrow().editor.state.selected_ids, layers());
    undo();
    assert!(layers().is_empty());
    redo();
    assert_eq!(layers().len(), 1);

    // -- The section shows what is selected.
    window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    select(layers());
    shell.borrow_mut().refresh_panels(true);
    settle();
    assert!(ui.get_show_section());
    assert_eq!(ui.get_name(), "home");
    assert_eq!(ui.get_set(), "Material Symbols Rounded");
    assert!(ui.get_preview_drawn());
    assert!(!ui.get_modified());

    // -- Options: a switch and a number.
    press(&window, "Filled", AccessibleRole::Switch);
    assert_eq!(fill(), Some(js_value::JsValue::Number(1.0)));
    let fields = window.global::<Panels>();
    fields.invoke_field("icon-option:wght".into(), "900".into());
    settle();
    let weight = |key: &str| match icon().1 {
        Some(js_value::JsValue::Object(options)) => options.get(key).cloned(),
        _ => None,
    };
    assert_eq!(
        weight("wght"),
        Some(js_value::JsValue::Number(700.0)),
        "the weight stops at the set's own range"
    );
    undo();
    undo();
    assert_ne!(fill(), Some(js_value::JsValue::Number(1.0)));

    // -- Swap: the picker opens on the icon's set and marks it.
    press(&window, "Swap icon", AccessibleRole::Button);
    assert!(ui.get_swapping());
    assert_eq!(ui.get_set_name(), "Material Symbols Rounded");
    assert!(ui.get_cells().iter().any(|cell| cell.selected));
    press(&window, "dark_mode", AccessibleRole::ListItem);
    assert_eq!(icon().0, "material-symbols-rounded:dark_mode");
    undo();
    assert_eq!(icon().0, "material-symbols-rounded:home");

    // -- Colour: a typed code is a step of its own, a drag in the picker is one step.
    fields.invoke_field("icon-color".into(), "ff0000".into());
    assert_eq!(ui.get_color_hex(), "FF0000");
    undo();
    assert_eq!(ui.get_color_hex(), "000000");
    press(&window, "Edit color", AccessibleRole::Button);
    assert!(fields.get_picker_open());
    let paint = window.global::<Paint>();
    assert!(!paint.get_tabs(), "a colour alone has no paint kinds");
    hold(&window, &[(0.9, 0.0), (0.5, 0.0)]);
    assert_eq!(ui.get_color_hex(), "FF8080", "the icon follows the drag");
    let_go(&window, 0.5, 0.0);
    // Escape in a drag puts back the colour from before it, and leaves the picker open.
    hold(&window, &[(0.2, 0.5), (0.3, 0.6)]);
    assert_ne!(ui.get_color_hex(), "FF8080");
    key(&window, Key::Escape);
    assert_eq!(ui.get_color_hex(), "FF8080");
    hold(&window, &[(0.4, 0.6)]);
    assert_eq!(ui.get_color_hex(), "FF8080", "until the press ends");
    let_go(&window, 0.4, 0.6);
    assert!(fields.get_picker_open());
    // The formats of a colour alone, and a number typed beside a slider.
    press(&window, "Color model", AccessibleRole::Combobox);
    let formats: Vec<String> = fields.get_menu_items().iter().map(Into::into).collect();
    assert_eq!(formats, ["Hex", "RGB", "HSL", "HSB"]);
    fields.invoke_menu_pick(2);
    assert_eq!(paint.get_format(), "hsl");
    fields.invoke_field("paint-slider:hue".into(), "120".into());
    assert_eq!(ui.get_color_hex(), "80FF80");
    // With no press held, Escape closes; all that was picked meanwhile is one step.
    key(&window, Key::Escape);
    assert!(!fields.get_picker_open());
    assert_eq!(ui.get_color_hex(), "80FF80");
    let newest = |app: &pairdraw_desktop::App| {
        let step = app.editor.undo.peek_undo(0.0);
        step.map(|step| step.label.spelled())
    };
    assert_eq!(newest(&app.borrow()).as_deref(), Some("Change icon color"));
    undo();
    assert_eq!(ui.get_color_hex(), "000000");
    // Undo with the picker open takes back what it picked, and the picker shows it.
    press(&window, "Edit color", AccessibleRole::Button);
    hold(&window, &[(0.9, 0.0), (1.0, 0.0)]);
    let_go(&window, 1.0, 0.0);
    assert_eq!(ui.get_color_hex(), "FF0000");
    undo();
    assert_eq!(ui.get_color_hex(), "000000");
    assert!(fields.get_picker_open() && paint.get_area_y() == 0.0);
    // A press still held as the picker closes is put back.
    hold(&window, &[(0.9, 0.0), (1.0, 0.0)]);
    fields.invoke_picker_close();
    let button = PointerEventButton::Left;
    let position = LogicalPosition::new(900.0, 900.0);
    send(&window, WindowEvent::PointerReleased { position, button });
    assert_eq!(ui.get_color_hex(), "000000");

    // -- An edited icon asks first; Reset draws it as it was placed.
    // Moving a path does not count as an edit; turning it does.
    let edit = || {
        let path = {
            let app = app.borrow();
            let frame = layers().first().cloned().expect("frame");
            app.document
                .graph()
                .node(&frame)
                .and_then(|frame| frame.child_ids.value()?.first().cloned())
                .expect("path")
        };
        select(vec![path]);
        shell.borrow_mut().refresh_panels(true);
        fields.invoke_field("rotation".into(), "30".into());
        select(layers());
        shell.borrow_mut().refresh_panels(true);
        settle();
    };
    edit();
    assert!(ui.get_modified());
    assert!(ui.get_preview_drawn());
    press(&window, "Filled", AccessibleRole::Switch);
    assert!(ui.get_asking());
    assert!(
        ui.get_ask_description()
            .starts_with("Changing how it is drawn")
    );
    press(&window, "Cancel", AccessibleRole::Button);
    assert!(!ui.get_asking());
    assert!(ui.get_modified());
    press(&window, "Filled", AccessibleRole::Switch);
    press(&window, "Redraw icon", AccessibleRole::Button);
    assert_eq!(fill(), Some(js_value::JsValue::Number(1.0)));
    assert!(!ui.get_modified());
    undo();
    assert!(ui.get_modified());
    press(
        &window,
        "Reset to the original icon",
        AccessibleRole::Button,
    );
    assert!(!ui.get_modified());
    assert_eq!(icon().0, "material-symbols-rounded:home");
    undo();
    assert!(ui.get_modified());

    // -- Detach: plain artwork, with undo.
    press(&window, "Detach icon", AccessibleRole::Button);
    assert!(!ui.get_show_section());
    undo();
    select(layers());
    shell.borrow_mut().refresh_panels(true);
    assert!(ui.get_show_section());

    // -- An icon that does not arrive leaves the design alone and says so.
    assert!(run("insert-icon"));
    assert_eq!(
        ui.get_groups().row_count(),
        2,
        "the icons in the file, then the recent ones"
    );
    // Gone before the search: an icon whose preview came is kept and would still insert.
    *stub.mode.lock().expect("mode") = Mode::Gone;
    search("star");
    ui.invoke_pick(1);
    settle();
    assert_eq!(layers().len(), 1);
    assert_eq!(toasts(), ["The icon could not be inserted."]);
    let _ = std::fs::remove_dir_all(&dir);
}
