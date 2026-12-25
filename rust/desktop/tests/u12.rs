//! The shared controls, driven by pointer and key events on Slint's testing backend: tooltips,
//! number fields, reordering by drag, the resizable sidebar and the alignment grid.

use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    Comp, MainWindow, Modifiers, Num, Panels, PointerKind, Reorder, SideLayout, Tips, U4, Vars,
    headless_app, headless_shell, headless_window, open_headless_session, shell,
};
use scene_graph::types::{JsString, SceneNode};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::winit_030::winit::event::WindowEvent as WinitEvent;
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

const LEFT: PointerEventButton = PointerEventButton::Left;

fn open(name: &str) -> std::rc::Rc<MainWindow> {
    open_with(name, LocalStorage::memory())
}

fn open_with(name: &str, storage: LocalStorage) -> std::rc::Rc<MainWindow> {
    let dir = std::env::temp_dir().join(format!("pairdraw-u12-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join(format!("{name}.pen"));
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    open_headless_session(
        Some(&pen.to_string_lossy()),
        1280.0,
        800.0,
        ui_theme::theme::AppTheme::Dark,
        storage,
    )
    .expect("open");
    let window = headless_window().expect("window");
    window.set_show_actions(true);
    wait(50);
    window
}

/// Lets time pass in short steps, as the event loop sees it.
fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
    mock_elapsed_time(Duration::from_millis(ms % 10));
}

fn send(event: WindowEvent) {
    headless_window()
        .expect("window")
        .window()
        .dispatch_event(event);
    wait(1);
}

fn move_to(x: f32, y: f32) {
    send(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn press(x: f32, y: f32) {
    move_to(x, y);
    send(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button: LEFT,
    });
}

fn release(x: f32, y: f32) {
    send(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button: LEFT,
    });
}

fn click(x: f32, y: f32) {
    press(x, y);
    release(x, y);
    wait(20);
}

fn key(key: impl Into<slint::SharedString>) {
    let text = key.into();
    send(WindowEvent::KeyPressed { text: text.clone() });
    send(WindowEvent::KeyReleased { text });
}

fn key_with(modifier: Key, pressed: Key) {
    send(WindowEvent::KeyPressed {
        text: modifier.into(),
    });
    key(pressed);
    send(WindowEvent::KeyReleased {
        text: modifier.into(),
    });
}

/// The middle and the size of the first control with this label that takes up room.
fn find(label: &str) -> ((f32, f32), (f32, f32)) {
    let window = headless_window().expect("window");
    let found = ElementHandle::find_by_accessible_label(&*window, label)
        .find(|element| element.size().width > 0.0)
        .unwrap_or_else(|| panic!("no control labelled {label}"));
    let (at, size) = (found.absolute_position(), found.size());
    (
        (at.x + size.width / 2.0, at.y + size.height / 2.0),
        (size.width, size.height),
    )
}

fn center(label: &str) -> (f32, f32) {
    find(label).0
}

/// Shows a part of the properties that stands behind the "..." menu.
fn show_part(id: &str) {
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().toggle_part(id);
    wait(50);
}

/// The boxes of the controls with this label that are on screen: left, top, width, height.
fn boxes(label: &str) -> Vec<(f32, f32, f32, f32)> {
    let window = headless_window().expect("window");
    ElementHandle::find_by_accessible_label(&*window, label)
        .map(|found| {
            let (at, size) = (found.absolute_position(), found.size());
            (at.x, at.y, size.width, size.height)
        })
        .filter(|found| found.2 > 0.0 && found.1 > 125.0 && found.1 < 700.0)
        .collect()
}

/// Scrolls the Design panel until `count` controls with this label show.
fn scroll_to(label: &str, count: usize) -> Vec<(f32, f32, f32, f32)> {
    let window = headless_window().expect("window");
    let panels = window.global::<Panels>();
    for page in 0_u8..40 {
        panels.set_design_scroll(-60.0 * f32::from(page));
        wait(20);
        let found = boxes(label);
        if found.len() == count {
            return found;
        }
    }
    panic!("no {count} controls labelled {label}");
}

fn draw(tool: &str, (x0, y0): (f64, f64), (x1, y1): (f64, f64)) -> JsString {
    let shell = headless_shell().expect("shell");
    {
        let mut shell = shell.borrow_mut();
        shell.choose_tool(tool);
        let mods = Modifiers::default();
        shell.canvas_pointer(PointerKind::Down, x0, y0, 0, mods);
        shell.canvas_pointer(PointerKind::Move, x1, y1, 0, mods);
        shell.canvas_pointer(PointerKind::Up, x1, y1, 0, mods);
        shell.choose_tool("SELECT");
        shell.refresh_panels(true);
    }
    wait(20);
    selected()
}

fn selected() -> JsString {
    headless_app()
        .expect("app")
        .borrow()
        .editor
        .state
        .selected_ids[0]
        .clone()
}

fn node(id: &JsString) -> SceneNode {
    headless_app()
        .expect("app")
        .borrow()
        .document
        .graph()
        .node(id)
        .expect("node")
        .clone()
}

fn width(id: &JsString) -> f64 {
    node(id).width.value().copied().expect("width")
}

fn undo_label() -> Option<String> {
    headless_app()
        .expect("app")
        .borrow()
        .editor
        .undo
        .undo_label()
        .map(|label| String::from_utf16_lossy(&label.0))
}

/// How many steps undo has.
fn steps() -> usize {
    let app = headless_app().expect("app");
    let app = app.borrow();
    (0..)
        .take_while(|depth| app.editor.undo.peek_undo(f64::from(*depth)).is_some())
        .count()
}

fn undo() {
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .dispatch("edit.undo");
    wait(20);
}

fn tooltips_open_hop_and_close() {
    let window = open("tips");
    let tips = window.global::<Tips>();
    let (first, second) = (center("Home"), center("New file"));
    move_to(first.0, first.1);
    wait(380);
    assert!(!tips.get_open(), "a tooltip waits 400 ms");
    wait(40);
    assert!(tips.get_open());
    assert_eq!(tips.get_label(), "Home");

    // A neighbour's opens at once.
    move_to(second.0, second.1);
    wait(20);
    assert!(tips.get_open());
    assert_eq!(tips.get_label(), "New file");
    assert_eq!(tips.get_side(), "bottom");

    // Leaving closes it; after a while the next one waits again.
    move_to(700.0, 500.0);
    wait(20);
    assert!(!tips.get_open());
    wait(400);
    move_to(first.0, first.1);
    wait(200);
    assert!(!tips.get_open());
    wait(250);
    assert!(tips.get_open());

    // Escape, a scroll and the window losing the focus close it.
    key(Key::Escape);
    assert!(!tips.get_open());
    for event in [
        WinitEvent::Focused(false),
        WinitEvent::MouseWheel {
            device_id: slint::winit_030::winit::event::DeviceId::dummy(),
            delta: slint::winit_030::winit::event::MouseScrollDelta::LineDelta(0.0, 1.0),
            phase: slint::winit_030::winit::event::TouchPhase::Moved,
        },
    ] {
        move_to(700.0, 500.0);
        wait(400);
        move_to(first.0, first.1);
        wait(450);
        assert!(tips.get_open(), "before {event:?}");
        shell::tooltip_window_event(&window, &event);
        assert!(!tips.get_open(), "after {event:?}");
    }

    // A press closes it.
    move_to(700.0, 500.0);
    wait(400);
    move_to(first.0, first.1);
    wait(450);
    assert!(tips.get_open());
    press(first.0, first.1);
    assert!(!tips.get_open());
    move_to(700.0, 500.0);
    release(700.0, 500.0);

    // So does the control going away.
    wait(400);
    window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    draw("RECTANGLE", (100.0, 100.0), (200.0, 200.0));
    let remove = scroll_to("Remove fill", 1)[0];
    let remove = (remove.0 + remove.2 / 2.0, remove.1 + remove.3 / 2.0);
    move_to(remove.0, remove.1);
    wait(450);
    assert_eq!(tips.get_label(), "Remove fill");
    assert!(tips.get_open());
    key(Key::Delete);
    wait(400);
    assert!(!tips.get_open(), "the layer and its row are gone");
}

fn number_fields_scrub_step_and_restore() {
    let window = open("numbers");
    window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    let id = draw("RECTANGLE", (100.0, 100.0), (300.0, 200.0));
    assert_eq!(width(&id), 200.0);
    let before = steps();
    let ((x, y), _) = find("Width");

    // A drag previews each value and leaves one step.
    press(x, y);
    move_to(x + 2.0, y);
    assert!(!window.global::<Num>().get_scrubbing(), "2 px is a click");
    move_to(x + 4.0, y);
    assert!(window.global::<Num>().get_scrubbing());
    move_to(x + 14.0, y);
    assert_eq!(width(&id), 212.0, "the canvas follows the drag");
    move_to(x + 24.0, y);
    release(x + 24.0, y);
    wait(20);
    assert_eq!(width(&id), 222.0);
    assert_eq!(steps(), before + 1, "one step for the whole drag");
    undo();
    assert_eq!(width(&id), 200.0);
    assert_eq!(steps(), before);

    // Escape while dragging goes back and leaves no step.
    press(x, y);
    move_to(x + 4.0, y);
    move_to(x + 30.0, y);
    assert_eq!(width(&id), 230.0);
    key(Key::Escape);
    assert_eq!(width(&id), 200.0);
    move_to(x + 60.0, y);
    release(x + 60.0, y);
    assert_eq!(width(&id), 200.0);
    assert_eq!(steps(), before);

    // A click edits; the arrows step by 1, by 10 with Shift, by 0.1 with Alt.
    click(x, y);
    assert!(window.global::<Num>().get_editing());
    key(Key::UpArrow);
    assert_eq!(width(&id), 201.0);
    key_with(Key::Shift, Key::UpArrow);
    assert_eq!(width(&id), 211.0);
    key_with(Key::Alt, Key::DownArrow);
    assert_eq!(width(&id), 210.9);
    key(Key::DownArrow);
    key(Key::Return);
    assert_eq!(width(&id), 209.9);
    assert_eq!(steps(), before + 1, "one step for the whole edit");

    // Escape gives up the edit.
    click(x, y);
    key("5");
    assert_eq!(width(&id), 5.0, "a typed value previews");
    key(Key::Escape);
    assert_eq!(width(&id), 209.9);
    assert_eq!(steps(), before + 1);

    // An expression, then an entry that is no number.
    click(x, y);
    for part in ["1", "0", "0", "/", "4"] {
        key(part);
    }
    key(Key::Return);
    assert_eq!(width(&id), 25.0);
    click(x, y);
    key("x");
    key(Key::Return);
    assert_eq!(width(&id), 25.0);

    // Limits: opacity stops at 100 and 0.
    // The field, not the text over it.
    show_part("look");
    window.global::<Panels>().set_design_scroll(-200.0);
    wait(20);
    let field = boxes("Opacity")
        .into_iter()
        .find(|found| found.3 == 36.0)
        .expect("opacity field");
    let (ox, oy) = (field.0 + 40.0, field.1 + 14.0);
    press(ox, oy);
    move_to(ox + 4.0, oy);
    move_to(ox - 300.0, oy);
    release(ox - 300.0, oy);
    assert_eq!(node(&id).opacity.value().copied(), Some(0.0));
}

/// The steps of the flow `ui/UI07` and the widths its recording holds after each (`doc-1.json` to
/// `doc-4.json`).
fn a_width_scrubs_steps_and_undoes_as_recorded() {
    let window = open("ui07");
    let id = draw("RECTANGLE", (300.0, 120.0), (460.0, 220.0));
    window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    wait(500);
    assert_eq!(width(&id), 160.0);
    let (x, y) = center("Width");
    press(x, y);
    for step in 1_u8..=10 {
        move_to(x + f32::from(step) * 5.0, y);
    }
    release(x + 50.0, y);
    assert_eq!(width(&id), 210.0);
    click(x, y);
    key(Key::UpArrow);
    key(Key::UpArrow);
    key_with(Key::Shift, Key::UpArrow);
    key(Key::Return);
    assert_eq!(width(&id), 222.0);
    undo();
    assert_eq!(width(&id), 210.0);
}

fn fill_colors(id: &JsString) -> Vec<i64> {
    node(id)
        .fills
        .value()
        .expect("fills")
        .iter()
        .map(|fill| (fill.color.r * 255.0).round() as i64)
        .collect()
}

fn drag_row(from: (f32, f32), to: (f32, f32)) {
    press(from.0, from.1);
    move_to(from.0, from.1 + 6.0);
    move_to(from.0, from.1 + 10.0);
    move_to(to.0, to.1);
    wait(20);
}

fn rows_reorder_by_drag() {
    let window = open("reorder");
    let panels = window.global::<Panels>();
    panels.invoke_choose_view("design".into());
    let id = draw("RECTANGLE", (100.0, 100.0), (300.0, 200.0));
    panels.invoke_action("fill-add".into());
    panels.invoke_action("fill-add".into());
    for (index, hex) in ["100000", "200000", "300000"].iter().enumerate() {
        panels.invoke_field(format!("fill-hex:{index}").into(), (*hex).into());
    }
    wait(20);
    assert_eq!(fill_colors(&id), [16, 32, 48]);
    let before = steps();
    let middle = |b: &(f32, f32, f32, f32)| (b.0 + b.2 / 2.0, b.1 + b.3 / 2.0);
    let rows: Vec<(f32, f32)> = scroll_to("Remove fill", 3).iter().map(middle).collect();
    let reorder = window.global::<Reorder>();

    // Escape during the drag leaves the list alone.
    drag_row(rows[0], (rows[2].0, rows[2].1 + 30.0));
    assert_eq!(reorder.get_list(), "fill");
    key(Key::Escape);
    release(rows[2].0, rows[2].1 + 30.0);
    assert_eq!(fill_colors(&id), [16, 32, 48]);
    assert_eq!(steps(), before);

    drag_row(rows[0], (rows[2].0, rows[2].1 + 30.0));
    assert_eq!(reorder.get_source(), "0");
    assert_eq!(reorder.get_target(), "2");
    assert!(!reorder.get_before(), "the lower half drops after the row");
    release(rows[2].0, rows[2].1 + 30.0);
    wait(20);
    assert_eq!(fill_colors(&id), [32, 48, 16]);
    assert_eq!(undo_label().as_deref(), Some("Reorder fills"));
    assert_eq!(steps(), before + 1);
    undo();
    assert_eq!(fill_colors(&id), [16, 32, 48]);

    // A click on the row's own control still works.
    click(rows[2].0, rows[2].1);
    assert_eq!(fill_colors(&id), [16, 32]);

    // Strokes and effects run through the same row.
    for (list, label) in [("stroke", "Remove stroke"), ("effect", "Remove effect")] {
        panels.invoke_action(format!("{list}-add").into());
        panels.invoke_action(format!("{list}-add").into());
        wait(20);
        let rows: Vec<(f32, f32)> = scroll_to(label, 2).iter().map(middle).collect();
        drag_row(rows[0], (rows[1].0, rows[1].1 + 6.0));
        assert_eq!(reorder.get_list(), list);
        release(rows[1].0, rows[1].1 + 6.0);
        wait(20);
        assert_eq!(
            undo_label(),
            Some(format!("Reorder {list}s")),
            "{list}s move through the list edit"
        );
    }

    // Component properties.
    let component = draw("FRAME", (400.0, 100.0), (500.0, 200.0));
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .dispatch("selection.createComponent");
    wait(20);
    let comp = window.global::<Comp>();
    for index in [0, 1] {
        comp.invoke_open("create-property".into(), 200.0, 200.0, 24.0, 24.0);
        comp.invoke_menu_pick(index);
        comp.invoke_close_form();
    }
    wait(20);
    let names = |id: &JsString| -> Vec<String> {
        node(id)
            .component_property_definitions
            .value()
            .expect("definitions")
            .iter()
            .map(|d| d.type_.as_str().to_owned())
            .collect()
    };
    let component = if node(&component).type_.value().map(|t| t.as_str()) == Some("COMPONENT") {
        component
    } else {
        selected()
    };
    assert_eq!(names(&component), ["TEXT", "BOOLEAN"]);
    let labels: Vec<String> = comp
        .get_property_rows()
        .iter()
        .map(|row| format!("{}· {}", row.label, row.value))
        .collect();
    scroll_to(&labels[1], 1);
    let rows: Vec<(f32, f32)> = labels
        .iter()
        .map(|label| middle(&boxes(label)[0]))
        .collect();
    drag_row(rows[0], (rows[1].0, rows[1].1 + 6.0));
    release(rows[1].0, rows[1].1 + 6.0);
    wait(20);
    assert_eq!(names(&component), ["BOOLEAN", "TEXT"]);
    undo();
    assert_eq!(names(&component), ["TEXT", "BOOLEAN"]);

    // Variables.
    let vars = window.global::<Vars>();
    window.global::<U4>().invoke_variables_open_dialog();
    vars.invoke_action("add-collection".into(), "".into());
    for _ in 0..3 {
        vars.invoke_action("create".into(), "FLOAT".into());
        vars.invoke_field_cancel("cell".into());
    }
    wait(20);
    let ids = || -> Vec<String> {
        vars.get_rows()
            .iter()
            .filter(|row| !row.heading)
            .map(|row| row.id.to_string())
            .collect()
    };
    let order = ids();
    assert_eq!(order.len(), 3);
    let mut rows: Vec<(f32, f32)> = vars
        .get_rows()
        .iter()
        .filter(|row| !row.heading)
        .flat_map(|row| {
            ElementHandle::find_by_accessible_label(&*window, &row.description).collect::<Vec<_>>()
        })
        .map(|row| {
            let (at, size) = (row.absolute_position(), row.size());
            middle(&(at.x, at.y, size.width, size.height))
        })
        .collect();
    rows.sort_by(|a, b| a.1.total_cmp(&b.1));
    rows.dedup();
    assert_eq!(rows.len(), 3, "{rows:?}");
    let (from, to) = (rows[2], rows[0]);
    press(from.0, from.1);
    move_to(from.0, from.1 - 6.0);
    move_to(from.0, from.1 - 10.0);
    move_to(to.0, to.1 - 4.0);
    wait(20);
    assert_eq!(reorder.get_list(), "variable");
    assert!(reorder.get_before());
    release(to.0, to.1 - 4.0);
    wait(20);
    assert_eq!(
        ids(),
        [order[2].clone(), order[0].clone(), order[1].clone()]
    );
    assert_eq!(undo_label().as_deref(), Some("Reorder variables"));
}

fn the_sidebar_and_the_pages_split_resize() {
    let window = open("sidebar");
    let side = window.global::<SideLayout>();
    let panels = window.global::<Panels>();
    draw("RECTANGLE", (100.0, 100.0), (200.0, 200.0));
    let app = headless_app().expect("app");
    let pan = || app.borrow().viewport.pan_x;
    let start = pan();
    let ((x, _), (thick, _)) = find("Resize sidebar");
    // The edge of the card, 16 px from the window and 256 wide.
    assert_eq!((x, thick), (274.0, 8.0));
    let y = 400.0;
    press(x, y);
    move_to(x + 60.0, y);
    assert_eq!(side.get_sidebar_width(), 326.0);
    assert_eq!(
        pan(),
        start,
        "the canvas lies under the panel and does not move"
    );
    move_to(x + 500.0, y);
    assert_eq!(side.get_sidebar_width(), 490.0);
    move_to(170.0, y);
    assert_eq!(side.get_sidebar_width(), 210.0);
    assert!(panels.get_open());
    // Below half the smallest width it closes, and the same drag opens it again.
    move_to(60.0, y);
    assert!(!panels.get_open());
    move_to(328.0, y);
    assert!(panels.get_open());
    release(328.0, y);
    assert_eq!(side.get_sidebar_width(), 320.0);
    let stored = |key: &str| {
        headless_shell()
            .expect("shell")
            .borrow()
            .workspace
            .borrow()
            .storage
            .get(key)
            .unwrap_or_default()
    };
    assert_eq!(
        stored("pairdraw:editor-layout"),
        r#"{"layers":320,"chat":330}"#
    );

    // Another window closes and opens it, and the drawing stays.
    let pan_open = pan();
    let shell = headless_shell().expect("shell");
    for open in [false, true] {
        let mut shell = shell.borrow_mut();
        {
            let mut workspace = shell.workspace.borrow_mut();
            let mut value = workspace.preferences.preferences.clone();
            value["workspace"]["layersOpen"] = open.into();
            workspace
                .storage
                .set(app_documents::preferences::STORAGE_KEY, &value.to_string());
        }
        shell.reload_shared_settings();
        drop(shell);
        assert_eq!(panels.get_open(), open);
        assert_eq!(pan(), pan_open);
    }

    // At its narrowest the Design panel's controls still end inside the card.
    let handle = find("Resize properties").0.0;
    press(handle, y);
    move_to(handle + 60.0, y);
    release(handle + 60.0, y);
    let frame = window.global::<pairdraw_desktop::Frame>();
    assert_eq!(frame.get_right_width(), 240.0);
    let card = (1280.0 - 16.0 - 240.0, 1280.0 - 16.0);
    panels.invoke_action("fill-add".into());
    for part in ["place", "look"] {
        show_part(part);
    }
    for label in ["Rotation", "Width", "Opacity", "Remove fill"] {
        let mut seen = 0;
        for page in 0_u8..20 {
            panels.set_design_scroll(-60.0 * f32::from(page));
            wait(20);
            for (left, _, width, _) in boxes(label) {
                seen += 1;
                assert!(
                    left >= card.0 && left + width <= card.1,
                    "{label} spans {left} to {}",
                    left + width
                );
            }
        }
        assert!(seen > 0, "{label} never showed");
    }
    panels.set_design_scroll(0.0);

    // Pages and layers: 30% at first, 10 to 60.
    panels.invoke_choose_view("file".into());
    wait(20);
    assert_eq!(side.get_pages_share(), 30.0);
    let ((px, py), _) = find("Resize pages and layers");
    press(px, py);
    // One page takes less than its share: the drag starts where the handle stands.
    let start = side.get_pages_share();
    move_to(px, py + 50.0);
    let one = side.get_pages_share();
    move_to(px, py + 100.0);
    assert!(one < start && side.get_pages_share() > one + 5.0);
    move_to(px, py + 700.0);
    assert_eq!(side.get_pages_share(), 60.0);
    release(px, py + 700.0);
    let saved = stored("reka:layers-layout");
    assert!(saved.contains(r#""layout":[60,40]"#), "{saved}");

    // The next window opens as this one was left.
    let mut storage = LocalStorage::memory();
    storage.set("pairdraw:editor-layout", r#"{"layers":300,"chat":330}"#);
    storage.set("reka:layers-layout", &saved);
    let window = open_with("sidebar-again", storage);
    let side = window.global::<SideLayout>();
    assert_eq!(side.get_sidebar_width(), 300.0);
    assert_eq!(side.get_pages_share(), 60.0);
}

fn arrow_keys_move_in_the_alignment_grid() {
    let window = open("grid");
    let panels = window.global::<Panels>();
    panels.invoke_choose_view("design".into());
    let id = draw("FRAME", (100.0, 100.0), (300.0, 300.0));
    panels.invoke_action("flow:1".into());
    wait(20);
    let align = |id: &JsString| {
        let node = node(id);
        (
            node.primary_axis_align
                .value()
                .map(|a| a.as_str().to_owned()),
            node.counter_axis_align
                .value()
                .map(|a| a.as_str().to_owned()),
        )
    };
    show_part("layout");
    let first = scroll_to("Align top, Align left", 1)[0];
    click(first.0 + first.2 / 2.0, first.1 + first.3 / 2.0);
    assert_eq!(panels.get_layout_align_cell(), 0);
    // The keys move the focus alone; Enter chooses.
    key(Key::RightArrow);
    key(Key::DownArrow);
    assert_eq!(panels.get_layout_align_cell(), 0);
    key(Key::Return);
    wait(20);
    assert_eq!(panels.get_layout_align_cell(), 4);
    assert_eq!(
        align(&id),
        (Some("CENTER".to_owned()), Some("CENTER".to_owned()))
    );
    // The edges hold; End and Home go to the corners.
    key(Key::RightArrow);
    key(Key::RightArrow);
    key(" ");
    wait(20);
    assert_eq!(panels.get_layout_align_cell(), 5);
    key(Key::End);
    key(Key::Return);
    wait(20);
    assert_eq!(panels.get_layout_align_cell(), 8);
    key(Key::Home);
    key(Key::Return);
    wait(20);
    assert_eq!(panels.get_layout_align_cell(), 0);
}

/// One test, because Slint's testing backend belongs to one thread; each scenario opens its own
/// document, and all of them run so one failure does not hide the next.
#[test]
fn shared_controls_answer_the_pointer_and_the_keys() {
    let scenarios: [(&str, fn()); 6] = [
        ("tooltips_open_hop_and_close", tooltips_open_hop_and_close),
        (
            "number_fields_scrub_step_and_restore",
            number_fields_scrub_step_and_restore,
        ),
        (
            "a_width_scrubs_steps_and_undoes_as_recorded",
            a_width_scrubs_steps_and_undoes_as_recorded,
        ),
        ("rows_reorder_by_drag", rows_reorder_by_drag),
        (
            "the_sidebar_and_the_pages_split_resize",
            the_sidebar_and_the_pages_split_resize,
        ),
        (
            "arrow_keys_move_in_the_alignment_grid",
            arrow_keys_move_in_the_alignment_grid,
        ),
    ];
    let failed: Vec<&str> = scenarios
        .iter()
        .filter(|(_, run)| std::panic::catch_unwind(run).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed: {failed:?}");
}
