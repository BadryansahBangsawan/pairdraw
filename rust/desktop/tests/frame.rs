//! The frame of the window: the canvas fills it, the panels and islands float over it, fold away and come back, and
//! what they leave free is where "Fit" and split views go. Also the search for everything and what the window says.

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::services::RecoveryStoreHandle;
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    AlertUi, Frame, HomeUi, MainWindow, Panels, Panes, SettingsUi, ShortcutUi, Stage, StatesUi,
    headless_app, headless_shell, headless_window, open_headless_session,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _, SharedString};
use std::rc::Rc;
use std::time::Duration;
use ui_theme::messages::Translation;
use ui_theme::native_messages::native_message;
use ui_theme::theme::AppTheme;

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn wait(ms: u64) {
    mock_elapsed_time(Duration::from_millis(ms));
}

fn open_with(size: (f64, f64), storage: LocalStorage) {
    open_headless_session(None, size.0, size.1, AppTheme::Light, storage).expect("open");
    assert!(
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .dispatch("new")
    );
    window().set_show_actions(true);
    wait(20);
}

fn press(x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let window = window();
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    window.window().dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
}

fn move_to(x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    window()
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
}

fn release(x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    window()
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
    wait(20);
}

fn click(x: f32, y: f32) {
    press(x, y);
    release(x, y);
}

fn key(key: impl Into<SharedString>) {
    let text = key.into();
    let window = window();
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    wait(20);
}

/// The box of what shows under a name: x, y, width, height.
fn find(label: &str) -> Option<(f32, f32, f32, f32)> {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .map(|found| (found.absolute_position(), found.size()))
        .map(|(at, size)| (at.x, at.y, size.width, size.height))
        .find(|found| found.2 > 0.0 && found.3 > 0.0)
}

fn click_on(label: &str) {
    let (x, y, width, height) = find(label).unwrap_or_else(|| panic!("nothing named {label:?}"));
    click(x + width / 2.0, y + height / 2.0);
}

fn button_shown(label: &str) -> bool {
    ElementHandle::find_by_accessible_label(&*window(), label).any(|found| {
        found.accessible_role() == Some(AccessibleRole::Button) && found.size().width > 0.0
    })
}

const LANGUAGES: [&str; 10] = [
    "en", "de", "es", "fr", "id", "it", "ja", "pl", "ru", "zh-CN",
];

fn set_language(code: &str) {
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .set_language(code);
    wait(20);
}

/// What an own message says in a language.
fn said(key: &str, language: &str) -> String {
    let message = native_message(key).expect("a message");
    match message.translation(language) {
        Some(Translation::Text(text)) => (*text).to_owned(),
        Some(Translation::Plural(forms)) => forms
            .iter()
            .map(|(_, form)| (*form).to_owned())
            .max_by_key(|form| form.chars().count())
            .expect("a form"),
        None => message.english.to_owned(),
    }
}

/// What a message of the web app or an own one says in the language of the window.
fn words(namespace: &str, key: &str, language: &str) -> String {
    if namespace == "native" {
        return said(key, language);
    }
    pairdraw_desktop::shell::text(namespace, key).unwrap_or_else(|| panic!("no {namespace}.{key}"))
}

/// The texts that end in an ellipsis: one line, and less room than the words need.
fn cut_texts() -> Vec<String> {
    use i_slint_core::items::{ComplexText, Item as _, Orientation, TextOverflow, TextWrap};
    let window = window();
    let inner = i_slint_core::window::WindowInner::from_pub(window.window());
    let adapter = inner.window_adapter();
    let mut cut = Vec::new();
    let root = i_slint_core::item_tree::ItemRc::new_root(inner.component());
    root.visit_descendants(|item| {
        if let Some(text) = item.downcast::<ComplexText>() {
            let text = text.as_pin_ref();
            let width = item.geometry().width();
            if text.overflow() == TextOverflow::Elide
                && text.wrap() == TextWrap::NoWrap
                && item.is_visible()
                && !text.text().is_empty()
            {
                let words = text.layout_info(Orientation::Horizontal, -1.0, &adapter, item);
                if words.preferred > width + 0.5 {
                    cut.push(text.text().to_string());
                }
            }
        }
        std::ops::ControlFlow::<()>::Continue(())
    });
    cut
}

fn dispatch(id: &str) {
    assert!(
        headless_shell().expect("shell").borrow_mut().dispatch(id),
        "{id}"
    );
    wait(20);
}

/// Draws a layer with a tool, between two points of the window.
fn draw(tool: &'static str, from: (f32, f32), to: (f32, f32)) {
    headless_shell().expect("shell").borrow_mut().set_tool(tool);
    press(from.0, from.1);
    move_to((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    move_to(to.0, to.1);
    release(to.0, to.1);
}

fn layers() -> usize {
    let app = headless_app().expect("app");
    let app = app.borrow();
    app.document.graph().get_children(&app.page_id).len()
}

/// Where the page's layers lie in the window: left, top, right, bottom.
fn drawing() -> (f64, f64, f64, f64) {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let graph = app.document.graph();
    let mut found = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for id in graph.get_children(&app.page_id) {
        let bounds = graph.axis_aligned_world_bounds(graph.node(&id).expect("layer"));
        let from = app.viewport.canvas_to_screen(bounds.x, bounds.y);
        let to = (app.viewport).canvas_to_screen(bounds.x + bounds.width, bounds.y + bounds.height);
        found = (
            found.0.min(from.0),
            found.1.min(from.1),
            found.2.max(to.0),
            found.3.max(to.1),
        );
    }
    found
}

fn the_canvas_fills_the_window_and_the_floating_parts_keep_their_presses() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    let window = window();
    assert_eq!((window.get_canvas_x(), window.get_canvas_y()), (0.0, 0.0));
    assert_eq!(
        (window.get_canvas_width(), window.get_canvas_height()),
        (1440.0, 900.0)
    );
    // Just beside the left panel, between the islands and right above the dock: all of it is canvas.
    for (count, (x, y)) in [(292.0, 100.0), (420.0, 20.0), (700.0, 780.0)]
        .into_iter()
        .enumerate()
    {
        draw("RECTANGLE", (x, y), (x + 40.0, y + 30.0));
        assert_eq!(layers(), count + 1, "at {x}, {y}");
    }
    // On a panel, an island and the dock nothing is drawn.
    for (x, y) in [
        (140.0, 700.0),
        (1300.0, 700.0),
        (1300.0, 860.0),
        (720.0, 838.0),
    ] {
        draw("RECTANGLE", (x, y), (x + 5.0, y + 5.0));
        assert_eq!(layers(), 3, "at {x}, {y}");
    }
}

fn fit_uses_what_the_panels_leave_free() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    draw("FRAME", (300.0, 100.0), (1100.0, 700.0));
    dispatch("view.zoomFit");
    let inside = |left: f64, right: f64| {
        let (x, y, to_x, to_y) = drawing();
        assert!(
            x >= left && to_x <= right,
            "{x} to {to_x} in {left} to {right}"
        );
        assert!(y >= 78.0 && to_y <= 818.0, "{y} to {to_y}");
        assert!(
            ((x + to_x) / 2.0 - (left + right) / 2.0).abs() < 1.0,
            "in the middle"
        );
    };
    inside(288.0, 1144.0);
    // The drawing stays where it is when a panel folds away, and the next fit has its room.
    let before = drawing();
    dispatch("view-layers-panel");
    assert_eq!(drawing(), before);
    dispatch("view.zoomFit");
    inside(80.0, 1144.0);
    dispatch("view-properties-panel");
    dispatch("view.zoomSelection");
    inside(80.0, 1360.0);
}

fn each_panel_folds_away_and_comes_back_and_a_restart_keeps_it() {
    let storage = LocalStorage::memory();
    open_with((1440.0, 900.0), storage.clone());
    let frame = || {
        let window = window();
        let frame = window.global::<Frame>();
        (frame.get_left_shown(), frame.get_right_shown())
    };
    assert_eq!(frame(), (true, true));
    // Their keys, ⌥1 and ⌥2.
    let alt = |name: &str| {
        let shell = headless_shell().expect("shell");
        let event = ui_commands::KeyEvent {
            key: name.to_owned(),
            code: format!("Digit{name}"),
            alt_key: true,
            ..ui_commands::KeyEvent::default()
        };
        assert!(shell.borrow_mut().key_pressed(&event), "⌥{name}");
    };
    alt("2");
    assert_eq!(frame(), (true, false));
    alt("2");
    alt("1");
    assert_eq!(frame(), (false, true));
    // Its rail brings it back with the tab that was pressed.
    click_on("Assets");
    assert_eq!(frame(), (true, true));
    assert_eq!(window().global::<Panels>().get_view(), "assets");
    dispatch("view-properties-panel");
    assert_eq!(frame(), (true, false));
    click_on("Toggle properties panel");
    assert_eq!(frame(), (true, true));

    // The edge of the properties: wider to the left, never past its limits, folded below half.
    let (x, y, width, height) = find("Resize properties").expect("the edge");
    let (x, y) = (x + width / 2.0, y + height / 2.0);
    press(x, y);
    move_to(x - 60.0, y);
    assert_eq!(window().global::<Frame>().get_right_width(), 324.0);
    move_to(x - 900.0, y);
    assert_eq!(window().global::<Frame>().get_right_width(), 480.0);
    move_to(1436.0, y);
    assert!(!window().global::<Frame>().get_right_open());
    move_to(x - 36.0, y);
    release(x - 36.0, y);
    assert_eq!(window().global::<Frame>().get_right_width(), 300.0);
    assert_eq!(frame(), (true, true));

    dispatch("view-layers-panel");
    let stored = {
        let shell = headless_shell().expect("shell");
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        workspace
            .storage
            .get("pairdraw:editor-layout")
            .expect("stored")
    };
    let mut again = LocalStorage::memory();
    again.set("pairdraw:editor-layout", &stored);
    open_with((1440.0, 900.0), again);
    assert_eq!(frame(), (false, true), "{stored}");
    assert_eq!(window().global::<Frame>().get_right_width(), 300.0);
}

fn a_small_window_keeps_everything_inside_and_opens_the_panels_over_the_canvas() {
    open_with((900.0, 600.0), LocalStorage::memory());
    let frame = || window().global::<Frame>().get_left_shown();
    assert!(!frame(), "no panel stands beside the canvas");
    click_on("Layers");
    assert!(frame());
    let (x, y, width, height) = find("Layers and assets").expect("the panel");
    assert!(x >= 60.0 && y >= 60.0 && x + width <= 900.0 && y + height <= 600.0);
    // The same button folds it again, and nothing of this is the choice for a wide window.
    click(36.0, 204.0);
    assert!(!frame());
    assert!(window().global::<Frame>().get_left_open());
    click_on("Toggle properties panel");
    assert!(window().global::<Frame>().get_right_shown());
    key(Key::Escape);
    assert!(
        !window().global::<Frame>().get_right_shown(),
        "Escape folds what lies over the canvas"
    );
    // Every control of the frame ends inside the window.
    let preview = window().get_preview_label();
    for label in [
        "Home",
        "New file",
        preview.as_str(),
        "Export",
        "More",
        "Search or run",
        "100%",
        "Move",
        "Design",
        "Comment",
    ] {
        let (x, y, width, height) = find(label).unwrap_or_else(|| panic!("no {label}"));
        assert!(
            x >= 0.0 && y >= 0.0 && x + width <= 900.0 && y + height <= 600.0,
            "{label}: {x} {y} {width} {height}"
        );
    }
}

fn split_views_stand_between_the_panels() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    draw("RECTANGLE", (400.0, 200.0), (500.0, 300.0));
    let before = drawing();
    dispatch("view-split-right");
    let panes: Vec<_> = window().global::<Panes>().get_headers().iter().collect();
    assert_eq!(panes.len(), 2);
    assert!(panes[0].x >= 272.0 && panes[0].y == 78.0, "{panes:?}");
    assert!(panes[1].x + panes[1].width <= 1160.0, "{panes:?}");
    assert_eq!(
        panes[1].x - panes[0].x - panes[0].width,
        8.0,
        "a gap for the handle"
    );
    // The first view's drawing stayed where it was in the window.
    let app = headless_app().expect("app");
    let first = *app.borrow().pane_view("pane-1").expect("pane-1").1;
    assert_eq!(f64::from(panes[0].x) + first.pan_x, 0.0);
    assert!(before.0 > 0.0);
    // Folding a panel gives both views its room.
    dispatch("view-layers-panel");
    let wider: Vec<_> = window().global::<Panes>().get_headers().iter().collect();
    assert!(wider[0].x < 100.0 && wider[0].width > panes[0].width);
}

fn query(text: &str) -> Vec<(String, String, String)> {
    let shell = headless_shell().expect("shell");
    if !shell.borrow().palette_is_open() {
        shell.borrow_mut().open_palette();
    }
    shell.borrow_mut().palette_query_edited(text);
    shell.borrow().palette_found()
}

fn the_search_finds_commands_layers_and_notes_and_takes_a_value() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    draw("RECTANGLE", (400.0, 200.0), (500.0, 300.0));
    let app = headless_app().expect("app");
    let selected = app.borrow().editor.state.selected_ids[0].clone();
    // A layer by its name, and a command beside it.
    let found = query("rect");
    assert!(
        found
            .iter()
            .any(|row| row.0 == "Rectangle 1" && row.1.starts_with("find:")),
        "{found:?}"
    );
    assert!(query("zoom").iter().any(|row| row.0 == "Zoom in"));
    // The value in the words is the row's, and Enter applies it as one step.
    let found = query("round the corners, 20");
    assert_eq!(
        (found[0].0.as_str(), found[0].2.as_str()),
        ("Round the corners", "20")
    );
    window().invoke_palette_run_highlighted();
    wait(20);
    let radius = || {
        let app = app.borrow();
        let node = app.document.graph().node(&selected).expect("layer");
        node.corner_radius.value().copied()
    };
    assert_eq!(radius(), Some(20.0));
    dispatch("edit.undo");
    assert_eq!(radius().unwrap_or_default(), 0.0);
    // Without a selection there is nothing to round.
    headless_app()
        .expect("app")
        .borrow_mut()
        .editor
        .state
        .selected_ids
        .clear();
    assert!(
        query("round")
            .iter()
            .all(|row| !row.1.starts_with("value:"))
    );
    // A layer of the list is selected and shown.
    let found = query("rectangle 1");
    let at = found
        .iter()
        .position(|row| row.1.starts_with("find:"))
        .expect("the layer");
    let rows = window().get_palette_rows();
    let index = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| !row.header)
        .nth(at)
        .expect("its row")
        .0;
    window().invoke_palette_run_row(index as i32);
    wait(20);
    assert_eq!(
        app.borrow().editor.state.selected_ids,
        std::slice::from_ref(&selected)
    );
}

fn a_deleted_page_comes_back_with_the_undo_of_its_message() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    window().global::<Panels>().invoke_add_page();
    key(Key::Escape);
    let pages = || window().global::<Panels>().get_pages().row_count();
    assert_eq!(pages(), 2);
    let second = window()
        .global::<Panels>()
        .get_pages()
        .row_data(1)
        .expect("a page")
        .id;
    window().global::<Panels>().invoke_delete_page(second);
    wait(20);
    assert_eq!(pages(), 1);
    assert!(find("Deleted Page 2").is_some());
    click_on("Undo");
    assert_eq!(pages(), 2);
    assert!(find("Deleted Page 2").is_none());
}

fn an_empty_page_says_how_to_start_and_lets_a_drag_through() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    assert!(window().global::<StatesUi>().get_empty());
    let (x, y, width, height) = find("Draw a frame").expect("the hint");
    let middle = (x + width / 2.0, y + height / 2.0);
    draw("FRAME", middle, (middle.0 + 120.0, middle.1 + 120.0));
    assert_eq!(layers(), 1);
    assert!(!window().global::<StatesUi>().get_empty());
    assert!(find("Draw a frame").is_none());
}

fn a_damaged_file_says_so_and_closes() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    let folder = std::env::temp_dir().join(format!("pairdraw-frame-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = folder.join("Kopi Senja.fig");
    std::fs::write(&file, b"torn").expect("a file");
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .open_path(&file.to_string_lossy());
    wait(20);
    assert_eq!(
        window().global::<StatesUi>().get_damaged_title(),
        "Kopi Senja.fig is damaged"
    );
    assert!(button_shown("Show file"));
    click_on("Show file");
    assert!(find("Kopi Senja.fig is damaged").is_some());
    window().global::<StatesUi>().invoke_damaged_closed();
    wait(20);
    assert!(find("Kopi Senja.fig is damaged").is_none());
    std::fs::remove_dir_all(&folder).expect("cleaned up");
}

fn the_first_steps_go_on_as_the_person_does_them() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    let step = || window().global::<StatesUi>().get_learn_step();
    assert_eq!(step(), 0, "only the app's own windows teach");
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .start_learning();
    assert_eq!(step(), 1);
    draw("RECTANGLE", (400.0, 200.0), (500.0, 300.0));
    assert_eq!(step(), 2);
    draw("FRAME", (600.0, 200.0), (800.0, 500.0));
    assert_eq!(step(), 3);
    click_on("Skip the first steps");
    assert_eq!(step(), 0);
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .start_learning();
    assert_eq!(step(), 0, "put away for good");
}

/// Who starts from Phone draws inside its frame: that counts as much as a layer on the page itself.
fn the_first_steps_count_what_is_drawn_inside_a_frame() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    let step = || window().global::<StatesUi>().get_learn_step();
    draw("FRAME", (500.0, 150.0), (900.0, 650.0));
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .start_learning();
    assert_eq!(step(), 1);
    draw("RECTANGLE", (550.0, 200.0), (650.0, 300.0));
    assert_eq!(layers(), 1, "the box is in the frame");
    assert_eq!(step(), 3, "the box and the frame are there");
}

/// The first steps' hint, the card about an earlier app's work and the update's stand above one another.
/// What has no room waits; nothing covers anything, down to the smallest window.
fn the_cards_over_the_dock_do_not_cover_each_other() {
    // The card that names itself `label`, with its box.
    let card = |label: &str| {
        ElementHandle::find_by_accessible_label(&*window(), label)
            .filter(|found| found.accessible_role() == Some(AccessibleRole::Groupbox))
            .map(|found| (found.absolute_position(), found.size()))
            .map(|(at, size)| (at.x, at.y, size.width, size.height))
            .find(|found| found.3 > 0.0)
    };
    for size in [(640.0, 480.0), (900.0, 640.0), (1440.0, 900.0)] {
        for (update, earlier) in [(false, true), (true, false), (true, true)] {
            open_with(size, LocalStorage::memory());
            headless_shell()
                .expect("shell")
                .borrow_mut()
                .start_learning();
            let window = window();
            let states = window.global::<StatesUi>();
            if earlier {
                states.set_takeover_title("Bring your work from the beta?".into());
                states.set_takeover_detail(
                    "Its drafts, recovery copies and settings are on this computer.\nYou can also do this later.".into(),
                );
                states.set_takeover_main("Import".into());
                states.set_takeover_later("Not now".into());
            }
            if update {
                states.set_update_title("Version 1.2 is ready".into());
                states.set_update_detail("It installs when you restart.".into());
                states.set_update_main("Restart now".into());
                states.set_update_closable(true);
            }
            wait(20);
            let shown: Vec<_> = [
                "Draw a box",
                "Bring your work from the beta?",
                "Version 1.2 is ready",
            ]
            .into_iter()
            .filter_map(|label| Some((label, card(label)?)))
            .collect();
            let case = format!("{size:?}, update {update}, earlier {earlier}: {shown:?}");
            for (at, (_, a)) in shown.iter().enumerate() {
                assert!(a.1 >= 0.0 && a.1 + a.3 <= size.1 as f32, "outside {case}");
                for (_, b) in &shown[at + 1..] {
                    let apart = a.0 + a.2 <= b.0
                        || b.0 + b.2 <= a.0
                        || a.1 + a.3 <= b.1
                        || b.1 + b.3 <= a.1;
                    assert!(apart, "covered {case}");
                }
            }
            // The update's card is always there when there is one, else the other.
            let first = if update {
                "Version 1.2 is ready"
            } else {
                "Bring your work from the beta?"
            };
            assert!(shown.iter().any(|(label, _)| *label == first), "{case}");
            if size.1 >= 900.0 {
                assert_eq!(
                    shown.len(),
                    1 + usize::from(update) + usize::from(earlier),
                    "{case}"
                );
            }
        }
    }
}

fn the_first_steps_stand_beside_the_panels() {
    for width in [1600.0_f32, 1440.0, 1280.0, 1100.0, 900.0] {
        open_with((f64::from(width), 900.0), LocalStorage::memory());
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .start_learning();
        let window = window();
        let states = window.global::<StatesUi>();
        for tool in -1..7 {
            states.set_learn_at(tool);
            wait(20);
            let (x, _, w, _) = ElementHandle::find_by_accessible_label(&*window, "Draw a box")
                .map(|found| (found.absolute_position(), found.size()))
                .map(|(at, size)| (at.x, at.y, size.width, size.height))
                .max_by(|a, b| a.2.total_cmp(&b.2))
                .expect("the step");
            let frame = window.global::<Frame>();
            let left = if frame.get_left_shown() {
                16.0 + frame.get_left_width()
            } else {
                0.0
            };
            let right = if frame.get_right_shown() {
                width - 16.0 - frame.get_right_width()
            } else {
                width
            };
            assert!(
                x >= left && x + w <= right,
                "{width}, tool {tool}: {x} to {} in {left} to {right}",
                x + w
            );
        }
    }
}

fn the_dock_of_the_preview_goes_from_screen_to_screen() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    draw("FRAME", (900.0, 150.0), (1100.0, 500.0));
    draw("FRAME", (400.0, 150.0), (600.0, 500.0));
    dispatch("toggle-preview");
    let stage = || {
        let window = window();
        let stage = window.global::<Stage>();
        let names: Vec<String> = stage.get_frames().iter().map(Into::into).collect();
        (names, stage.get_at())
    };
    // As they lie, from left to right; the selected frame plays.
    assert_eq!(
        stage(),
        (vec!["Frame 2".to_owned(), "Frame 1".to_owned()], 0)
    );
    click_on("Next screen");
    assert_eq!(stage().1, 1);
    click_on("Frame 2");
    assert_eq!(stage().1, 0);
    click_on("Back to the editor");
    assert!(!headless_shell().expect("shell").borrow().playing());
}

/// The smallest window: 640 by 480, with the dock of Home and that of its picked files whole in every language.
fn the_smallest_window_holds_the_dock_of_home() {
    let (width, height) = (640.0_f32, 480.0_f32);
    for language in [
        "en", "de", "es", "fr", "id", "it", "ja", "pl", "ru", "zh-CN",
    ] {
        open_headless_session(
            None,
            f64::from(width),
            f64::from(height),
            AppTheme::Light,
            LocalStorage::memory(),
        )
        .expect("open");
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .set_language(language);
        let window = window();
        window.set_show_actions(true);
        wait(20);
        let home = window.global::<HomeUi>();
        for picked in [0, 1, 2] {
            home.set_selected_count(picked);
            wait(20);
            let label = if picked == 0 {
                let message = native_message("homeDock").expect("a message");
                match message.translation(language) {
                    Some(Translation::Text(text)) => SharedString::from(*text),
                    _ => message.english.into(),
                }
            } else {
                home.get_selection_label()
            };
            let docks: Vec<_> = ElementHandle::find_by_accessible_label(&*window, &label).collect();
            assert!(!docks.is_empty(), "{language} {picked}: {label:?}");
            for dock in docks {
                let (at, size) = (dock.absolute_position(), dock.size());
                assert!(
                    at.x >= 8.0 && at.x + size.width <= width - 8.0 && at.y + size.height <= height,
                    "{language}, {picked} picked: {at:?} {size:?}"
                );
            }
        }
        home.set_selected_count(0);
    }
    // The system keeps the window at least this large.
    let component = i_slint_core::window::WindowInner::from_pub(window().window()).component();
    let component = i_slint_core::item_tree::ItemTreeRc::borrow_pin(&component);
    let least = |orientation| component.as_ref().layout_info(orientation).min;
    assert_eq!(
        (
            least(i_slint_core::items::Orientation::Horizontal),
            least(i_slint_core::items::Orientation::Vertical)
        ),
        (width, height)
    );
}

/// The islands of the tabs and the buttons at the right keep apart, however many files are open.
fn many_tabs_end_before_the_buttons_at_the_right() {
    for size in [(640.0_f32, 480.0_f32), (900.0, 600.0), (1280.0, 800.0)] {
        open_with(
            (f64::from(size.0), f64::from(size.1)),
            LocalStorage::memory(),
        );
        for _ in 0..12 {
            dispatch("new");
        }
        let preview = window().get_preview_label();
        for home in [false, true] {
            if home {
                click_on("Home");
                assert!(window().get_show_home());
            }
            let next = if home { "Settings" } else { preview.as_str() };
            let button = find(next).unwrap_or_else(|| panic!("no {next}"));
            let plus = find("New file").expect("the button after the tabs");
            assert!(
                plus.0 + plus.2 + 8.0 <= button.0 && button.0 + button.2 <= size.0,
                "{size:?}, home {home}: + at {plus:?}, {next} at {button:?}"
            );
        }
    }
    // The gap after the house is one gap, not one for every file.
    let house = find("Home").expect("Home");
    let first = ElementHandle::find_by_accessible_label(&*window(), "Untitled")
        .filter(|tab| tab.accessible_role() == Some(AccessibleRole::Tab))
        .map(|tab| tab.absolute_position().x)
        .fold(f32::MAX, f32::min);
    assert!(
        first - (house.0 + house.2) < 16.0,
        "house {house:?}, first tab at {first}"
    );
}

/// Between two panels of a small window there is no room for the bar at the selection.
/// A screen reader reaches every tab, also the ones scrolled out of the island, and its press on one of
/// those brings that document to the front.
fn every_tab_is_named_and_can_be_pressed_when_scrolled_away() {
    open_with((640.0, 480.0), LocalStorage::memory());
    for _ in 0..6 {
        dispatch("new");
    }
    let tabs = || {
        let window = window();
        ElementHandle::find_by_accessible_label(&*window, "Untitled")
            .filter(|tab| tab.accessible_role() == Some(AccessibleRole::Tab))
            .collect::<Vec<_>>()
    };
    // The one `open_with` made and these.
    let open = 7;
    wait(400);
    let front = || {
        tabs()
            .iter()
            .position(|tab| tab.accessible_item_selected() == Some(true))
    };
    assert_eq!(tabs().len(), open, "every document is in the tree");
    assert_eq!(front(), Some(open - 1), "in the order of the row");
    // The newest is in sight, the first is scrolled away.
    tabs()[0].invoke_accessible_default_action();
    wait(400);
    assert_eq!(front(), Some(0));
    let house = find("Home").expect("Home");
    let at = tabs()[0].absolute_position();
    assert!(
        at.x >= house.0 + house.2 && at.y >= 0.0,
        "scrolled to it: {at:?}"
    );
    assert_eq!(tabs().len(), open, "the newest, now away, too");
}

/// A number typed for the zoom counts when the card around it is closed by a press beside it, in the
/// canvas's zoom menu and in the browser's card.
fn a_typed_zoom_is_kept_by_a_press_beside_its_card() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    let window = window();
    let zoom = window.global::<pairdraw_desktop::SH>();
    zoom.invoke_zoom_toggle();
    zoom.invoke_zoom_start_edit();
    wait(20);
    key("5");
    key("0");
    click(400.0, 300.0);
    assert!(!zoom.get_zoom_open(), "the menu closed");
    assert_eq!(zoom.get_zoom_percent(), 50);
    // Escape still gives the typed number up.
    zoom.invoke_zoom_toggle();
    zoom.invoke_zoom_start_edit();
    wait(20);
    key("7");
    key(Key::Escape);
    click(400.0, 300.0);
    assert_eq!(zoom.get_zoom_percent(), 50);

    headless_shell()
        .expect("shell")
        .borrow_mut()
        .browser_toggle_toolbar();
    wait(400);
    let browser = window.global::<pairdraw_desktop::U7>();
    let (x, y, w, h) = find("Zoom: 100%").expect("the browser's zoom field");
    click(x + w / 2.0, y + h / 2.0);
    key("6");
    key("0");
    click(100.0, 800.0);
    assert!(!browser.get_toolbar_open(), "the card closed");
    assert_eq!(browser.get_zoom_percent(), 60);
}

/// Someone who never opened the left panel meets the canvas on its own, as in the web app; what
/// they choose is kept.
fn a_new_user_starts_with_the_left_panel_closed() {
    let start = |storage: LocalStorage| {
        pairdraw_desktop::open_headless_first_run(1440.0, 900.0, AppTheme::Light, storage)
            .expect("open");
        window().global::<Frame>().get_left_open()
    };
    assert!(!start(LocalStorage::memory()), "nothing stored yet");
    let opened = serde_json::json!({ "workspace": { "layersOpen": true } }).to_string();
    let mut storage = LocalStorage::memory();
    storage.set(app_documents::preferences::STORAGE_KEY, &opened);
    assert!(start(storage), "it was opened before");
}

/// Shift+Tab goes back to the field before, and what is typed then stays out of the one left.
fn shift_tab_leaves_a_number_field() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    draw("RECTANGLE", (500.0, 300.0), (700.0, 500.0));
    let radius = || {
        ElementHandle::find_by_accessible_label(&*window(), "Radius")
            .find(|found| found.accessible_role() == Some(AccessibleRole::Spinbox))
            .expect("the radius")
    };
    let field = radius();
    let (at, size) = (field.absolute_position(), field.size());
    click(at.x + size.width / 2.0, at.y + size.height / 2.0);
    key("5");
    key(Key::Backtab);
    wait(20);
    assert_eq!(radius().accessible_value().as_deref(), Some("5"), "left");
    key("9");
    key(Key::Return);
    assert_eq!(radius().accessible_value().as_deref(), Some("5"));
}

/// A run of arrow keys on a slider is one step of undo, settled by Enter, as a drag is by letting go.
fn a_run_of_arrows_on_a_slider_is_one_undo_step() {
    open_with((1440.0, 900.0), LocalStorage::memory());
    draw("RECTANGLE", (500.0, 300.0), (700.0, 500.0));
    let radius = |role: AccessibleRole| {
        let found = ElementHandle::find_by_accessible_label(&*window(), "Radius")
            .find(|found| found.accessible_role() == Some(role));
        found.unwrap_or_else(|| panic!("no {role:?} for the radius"))
    };
    let value = || radius(AccessibleRole::Slider).accessible_value();
    assert_eq!(value().as_deref(), Some("0"));
    // From the number's field.
    let field = radius(AccessibleRole::Spinbox);
    let (at, size) = (field.absolute_position(), field.size());
    click(at.x + size.width / 2.0, at.y + size.height / 2.0);
    // On round the window until the arrows move the radius: the slider has the keyboard.
    for _ in 0..200 {
        key(Key::Tab);
        key(Key::RightArrow);
        if value().as_deref() != Some("0") {
            break;
        }
    }
    assert_eq!(value().as_deref(), Some("1"), "the slider was reached");
    for _ in 0..2 {
        key(Key::RightArrow);
    }
    assert_eq!(value().as_deref(), Some("3"), "the arrows move it at once");
    key(Key::Return);
    dispatch("edit.undo");
    wait(20);
    assert_eq!(value().as_deref(), Some("0"), "one step takes the run back");
}

fn the_selection_bar_stays_off_the_panels() {
    for (width, height) in [(640.0_f32, 480.0_f32), (900.0, 600.0)] {
        open_with(
            (f64::from(width), f64::from(height)),
            LocalStorage::memory(),
        );
        draw(
            "RECTANGLE",
            (width / 2.0 - 40.0, 220.0),
            (width / 2.0 + 40.0, 260.0),
        );
        wait(400);
        assert!(find("Selection").is_some(), "the bar without a panel");
        for (toggle, panel) in [
            ("Layers", "Layers and assets"),
            ("Toggle properties panel", "Properties"),
        ] {
            click_on(toggle);
            wait(400);
            let over = find(panel).unwrap_or_else(|| panic!("no {panel}"));
            let bars: Vec<_> = ElementHandle::find_by_accessible_label(&*window(), "Selection")
                .filter(|bar| bar.computed_opacity() > 0.0)
                .map(|bar| (bar.absolute_position().x, bar.size().width))
                .filter(|bar| bar.1 > 0.0)
                .collect();
            for (x, wide) in bars {
                assert!(
                    x + wide <= over.0 || x >= over.0 + over.2,
                    "{width}, {panel} at {over:?}: the bar at {x} {wide}"
                );
            }
            key(Key::Escape);
            wait(100);
        }
    }
}

/// Every control of Settings can be reached in the smallest window, in every language.
fn the_smallest_window_holds_the_controls_of_settings() {
    let mut outside = Vec::new();
    for language in LANGUAGES {
        // Higher than the smallest window, so that a page shows more rows.
        open_with((640.0, 2400.0), LocalStorage::memory());
        set_language(language);
        let heading = pairdraw_desktop::shell::text("settings", "title").expect("the title");
        for page in [
            SettingsPage::Look,
            SettingsPage::Canvas,
            SettingsPage::Shortcuts,
            SettingsPage::Files,
            SettingsPage::Fonts,
            SettingsPage::Images,
            SettingsPage::Assistants,
            SettingsPage::Log,
            SettingsPage::Toolbar,
            SettingsPage::Actions,
        ] {
            headless_shell()
                .expect("shell")
                .borrow_mut()
                .open_settings_at(page);
            wait(20);
            if page == SettingsPage::Images {
                (window().global::<SettingsUi>()).invoke_press("key.images".into());
                wait(20);
            }
            let settings = ElementHandle::find_by_accessible_label(&*window(), &heading)
                .find(|card| card.accessible_role() == Some(AccessibleRole::Groupbox))
                .expect("Settings");
            for role in [
                AccessibleRole::Button,
                AccessibleRole::RadioButton,
                AccessibleRole::Combobox,
                AccessibleRole::Switch,
                AccessibleRole::TextInput,
            ] {
                for control in settings
                    .query_descendants()
                    .match_accessible_role(role)
                    .find_all()
                {
                    let (at, size) = (control.absolute_position(), control.size());
                    // The page keeps 24 px free at the right.
                    if at.x + size.width > 596.0 {
                        let label = control.accessible_label().unwrap_or_default();
                        outside.push(format!(
                            "{language} {page:?} {label}: {}",
                            at.x + size.width
                        ));
                    }
                }
            }
        }
        // A command that waits for new keys, and one given keys that another has.
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .open_settings_at(SettingsPage::Shortcuts);
        wait(20);
        let keys = window();
        let keys = keys.global::<ShortcutUi>();
        let groups = keys.get_groups();
        let rows = groups.row_data(0).expect("a group").rows;
        let section = rows
            .iter()
            .find(|row| {
                row.combos.row_count() == 1 && ["Shift+S", "⇧S"].contains(&row.spoken.as_str())
            })
            .expect("Section");
        // The search brings its row to the top of the page.
        keys.invoke_query_edited(section.label.clone());
        wait(20);
        keys.invoke_record(section.id.clone());
        wait(20);
        let place = |label: &str| {
            let control = find(label).unwrap_or_else(|| panic!("{language}: no {label:?}"));
            (control.0, control.0 + control.2)
        };
        let cut = cut_texts();
        let press = said("pressKeys", language);
        let (left, right) = place(&format!("{}: {press}", section.label));
        if left < 304.0 || right > 596.0 || cut.contains(&section.label.to_string()) {
            outside.push(format!("{language} waits: {left} {right}"));
        }
        keys.invoke_pressed("k".into(), false, false, false, false);
        wait(20);
        let groups = keys.get_groups();
        let row = groups
            .iter()
            .find_map(|group| group.rows.iter().find(|row| row.taken))
            .expect("K is taken");
        let cut = cut_texts();
        for word in [&row.keep, &row.take] {
            let (left, right) = place(word);
            if left < 304.0 || right > 596.0 {
                outside.push(format!("{language} {word}: {left} {right}"));
            }
        }
        for word in [&row.label, &row.detail] {
            if cut.contains(&word.to_string()) {
                outside.push(format!("{language} {word} is cut"));
            }
        }
        keys.invoke_keep();
        keys.invoke_query_edited("".into());
        window().global::<SettingsUi>().invoke_close();
    }
    assert!(outside.is_empty(), "{outside:#?}");
}

/// What Settings does not scroll itself stays in Settings.
fn the_wheel_stops_at_settings() {
    open_with((1280.0, 800.0), LocalStorage::memory());
    let place = || {
        let app = headless_app().expect("app");
        let app = app.borrow();
        (app.viewport.pan_x, app.viewport.pan_y)
    };
    let turn = |x: f32, y: f32| {
        window()
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(x, y),
                delta_x: 0.0,
                delta_y: -120.0,
            });
        wait(50);
    };
    let before = place();
    turn(700.0, 20.0 + 400.0);
    assert_ne!(place(), before, "the wheel moves the canvas");
    let before = place();
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .open_settings_at(SettingsPage::Fonts);
    wait(20);
    // In the page, in the sidebar, and beside the card.
    for (x, y) in [(700.0, 400.0), (250.0, 600.0), (60.0, 400.0)] {
        turn(x, y);
        assert_eq!(place(), before, "the wheel at {x}, {y}");
    }
}

/// The format of an export shows whole beside the scale and the quality.
fn the_export_format_can_be_read() {
    open_with((1280.0, 800.0), LocalStorage::memory());
    draw("RECTANGLE", (600.0, 300.0), (700.0, 400.0));
    window()
        .global::<Panels>()
        .invoke_action("export-add".into());
    wait(20);
    for (format, name) in [
        ("jpg", "JPG"),
        ("webp", "WEBP"),
        ("png", "PNG"),
        ("svg", "SVG"),
        ("pdf", "PDF"),
        ("html", "HTML"),
    ] {
        window()
            .global::<Panels>()
            .invoke_action(format!("export-format:0:{format}").into());
        wait(20);
        let shown = ElementHandle::find_by_accessible_label(&*window(), "Export format")
            .next()
            .and_then(|field| field.accessible_value());
        assert_eq!(shown.as_deref(), Some(name));
        let cut = cut_texts();
        assert!(!cut.iter().any(|text| text == name), "{name} is cut");
    }
}

/// The box on an empty page and the rows of the page's panel show their words in every language.
fn an_empty_page_shows_its_words_in_every_language() {
    let mut wrong = Vec::new();
    for language in LANGUAGES {
        open_with((1280.0, 800.0), LocalStorage::memory());
        set_language(language);
        let cut = cut_texts();
        for key in [
            "emptyDrawFrame",
            "emptyOrPaste",
            "emptyAskAgent",
            "panelNothingToLookAt",
            "panelNoneYet",
        ] {
            let text = said(key, language);
            if cut.contains(&text) {
                wrong.push(format!("{language}: {text:?} is cut"));
            }
        }
        let middle = |key: &str| {
            let (x, _, width, _) = find(&said(key, language)).expect("the words");
            x + width / 2.0
        };
        let window = window();
        let frame = window.global::<Frame>();
        let free = frame.get_free_x() + frame.get_free_width() / 2.0;
        for key in ["emptyDrawFrame", "emptyAskAgent"] {
            if (middle(key) - free).abs() > 1.0 {
                wrong.push(format!("{language}: {key} at {}, not {free}", middle(key)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The buttons of a dialog show their words whole in every language: two of them can begin alike.
fn the_buttons_of_a_dialog_can_be_told_apart() {
    let rows: &[&[(&str, &str)]] = &[
        &[
            ("recovery", "discardRecovered"),
            ("recovery", "saveRecoveredAs"),
            ("recovery", "saveRecovered"),
        ],
        &[
            ("native", "discardChanges"),
            ("common", "cancel"),
            ("common", "save"),
        ],
        &[
            ("files", "discardChanges"),
            ("common", "cancel"),
            ("common", "save"),
        ],
        &[
            ("common", "cancel"),
            ("files", "pasteImportAsIs"),
            ("files", "pasteImportConfirm"),
        ],
        &[("native", "keepMine"), ("native", "loadTheirs")],
        &[("native", "deleteCopy"), ("native", "openCopy")],
        &[("native", "useThisFile"), ("native", "addBoth")],
        &[
            ("native", "saveElsewhere"),
            ("notifications", "canvasTryAgain"),
        ],
        &[("common", "cancel"), ("commands", "convertToFrame")],
        &[("common", "cancel"), ("native", "moveToTrash")],
        &[("common", "cancel"), ("native", "resetAll")],
        &[("common", "cancel"), ("rename", "title")],
        &[("panels", "cancel"), ("panels", "publishingLibrary")],
        &[("panels", "cancel"), ("panels", "publishLibrary")],
        &[("native", "later"), ("panels", "updateInstance")],
        &[
            ("native", "later"),
            ("panels", "updateInstance"),
            ("native", "updatePlaces"),
        ],
        &[("panels", "cancel"), ("native", "publishChanges")],
        &[("common", "cancel"), ("fonts", "replaceSelected")],
    ];
    let mut wrong = Vec::new();
    for language in LANGUAGES {
        open_with((1280.0, 800.0), LocalStorage::memory());
        set_language(language);
        let window = window();
        let alert = window.global::<AlertUi>();
        for row in rows {
            let words: Vec<String> = row
                .iter()
                .map(|(namespace, key)| words(namespace, key, language).replace("{count}", "12"))
                .collect();
            let (last, before) = words.split_last().expect("buttons");
            let aside = before.len().checked_sub(2).map_or("", |at| &before[at]);
            alert.set_aside_label(aside.into());
            alert.set_cancel_label(before.last().expect("a second button").into());
            alert.set_confirm_label(last.into());
            alert.set_open(true);
            wait(20);
            let cut = cut_texts();
            for word in &words {
                if cut.contains(word) {
                    wrong.push(format!("{language}: {word:?} of {words:?}"));
                }
                let (x, _, wide, _) = find(word).expect("the button");
                if x < 470.0 || x + wide > 810.0 {
                    wrong.push(format!("{language}: {word:?} at {x} {wide}"));
                }
            }
            alert.set_open(false);
            wait(20);
        }
        // The cards over the canvas: a newer version, and the work of an earlier Pairdraw.
        let states = window.global::<StatesUi>();
        let said = |namespace: &str, key: &str| words(namespace, key, language);
        for (namespace, key) in [
            ("updates", "install"),
            ("updates", "retry"),
            ("common", "cancel"),
            ("native", "updateRestart"),
        ] {
            states.set_update_title("Pairdraw".into());
            states.set_update_progress(-2.0);
            states.set_update_main(said(namespace, key).into());
            wait(20);
            let cut = cut_texts();
            for word in [said("native", "updateNews"), said(namespace, key)] {
                assert!(find(&word).is_some(), "{language}: {word:?} shows");
                if cut.contains(&word) {
                    wrong.push(format!("{language}: {word:?} on the card of an update"));
                }
            }
        }
        states.set_update_title("".into());
        states.set_takeover_title("Pairdraw".into());
        states.set_takeover_main(said("native", "takeoverImport").into());
        states.set_takeover_later(said("native", "takeoverNotNow").into());
        wait(20);
        let cut = cut_texts();
        for key in ["takeoverImport", "takeoverNotNow"] {
            let word = said("native", key);
            assert!(find(&word).is_some(), "{language}: {word:?} shows");
            if cut.contains(&word) {
                wrong.push(format!("{language}: {word:?} on the card of earlier work"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The offer of kept work has the keyboard from the start, though Home asks for it too.
fn kept_work_has_the_keyboard_over_home() {
    let store = |dir: &std::path::Path| {
        headless_shell()
            .expect("shell")
            .borrow()
            .workspace
            .borrow_mut()
            .recovery_store = RecoveryStoreHandle::with_dir(dir.to_path_buf());
    };
    let dir = std::env::temp_dir().join(format!("pairdraw-frame-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    open_with((1280.0, 800.0), LocalStorage::memory());
    store(&dir);
    dispatch("new");
    draw("RECTANGLE", (600.0, 300.0), (700.0, 400.0));
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .advance_services_clock(3500);

    open_headless_session(None, 1280.0, 800.0, AppTheme::Light, LocalStorage::memory())
        .expect("open");
    store(&dir);
    assert!(window().get_show_home());
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().open_at_start(None);
    assert!(shell.borrow().recovery_dialog_open(), "the offer is there");
    wait(20);
    // Home asked for the keyboard as the window opened, and in the app is heard after the offer.
    let home = window();
    let home = home.global::<HomeUi>();
    home.set_focus_request(home.get_focus_request() + 1);
    wait(20);
    // Tab goes to the first button of the offer, not to Home behind it.
    key(Key::Tab);
    let window = window();
    let inner = i_slint_core::window::WindowInner::from_pub(window.window());
    let item = inner.focus_item.borrow().upgrade().expect("a focus");
    let at = item.map_to_window(i_slint_core::lengths::LogicalPoint::default());
    assert!(
        (470.0..810.0).contains(&at.x) && (300.0..600.0).contains(&at.y),
        "the focus is at {at:?}"
    );
    key(Key::Escape);
    assert!(!shell.borrow().recovery_dialog_open(), "Escape closes it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// One test, because the testing backend and the window of a session belong to one thread.
#[test]
fn frame() {
    let only = std::env::var("FRAME_ONLY").unwrap_or_default();
    let cases: &[(&str, fn())] = &[
        (
            "the_buttons_of_a_dialog_can_be_told_apart",
            the_buttons_of_a_dialog_can_be_told_apart,
        ),
        (
            "kept_work_has_the_keyboard_over_home",
            kept_work_has_the_keyboard_over_home,
        ),
        (
            "many_tabs_end_before_the_buttons_at_the_right",
            many_tabs_end_before_the_buttons_at_the_right,
        ),
        (
            "every_tab_is_named_and_can_be_pressed_when_scrolled_away",
            every_tab_is_named_and_can_be_pressed_when_scrolled_away,
        ),
        (
            "a_typed_zoom_is_kept_by_a_press_beside_its_card",
            a_typed_zoom_is_kept_by_a_press_beside_its_card,
        ),
        (
            "a_new_user_starts_with_the_left_panel_closed",
            a_new_user_starts_with_the_left_panel_closed,
        ),
        (
            "shift_tab_leaves_a_number_field",
            shift_tab_leaves_a_number_field,
        ),
        (
            "a_run_of_arrows_on_a_slider_is_one_undo_step",
            a_run_of_arrows_on_a_slider_is_one_undo_step,
        ),
        (
            "the_selection_bar_stays_off_the_panels",
            the_selection_bar_stays_off_the_panels,
        ),
        (
            "the_smallest_window_holds_the_controls_of_settings",
            the_smallest_window_holds_the_controls_of_settings,
        ),
        ("the_wheel_stops_at_settings", the_wheel_stops_at_settings),
        (
            "the_export_format_can_be_read",
            the_export_format_can_be_read,
        ),
        (
            "an_empty_page_shows_its_words_in_every_language",
            an_empty_page_shows_its_words_in_every_language,
        ),
        (
            "the_smallest_window_holds_the_dock_of_home",
            the_smallest_window_holds_the_dock_of_home,
        ),
        (
            "the_canvas_fills_the_window_and_the_floating_parts_keep_their_presses",
            the_canvas_fills_the_window_and_the_floating_parts_keep_their_presses,
        ),
        (
            "fit_uses_what_the_panels_leave_free",
            fit_uses_what_the_panels_leave_free,
        ),
        (
            "each_panel_folds_away_and_comes_back_and_a_restart_keeps_it",
            each_panel_folds_away_and_comes_back_and_a_restart_keeps_it,
        ),
        (
            "a_small_window_keeps_everything_inside_and_opens_the_panels_over_the_canvas",
            a_small_window_keeps_everything_inside_and_opens_the_panels_over_the_canvas,
        ),
        (
            "split_views_stand_between_the_panels",
            split_views_stand_between_the_panels,
        ),
        (
            "the_search_finds_commands_layers_and_notes_and_takes_a_value",
            the_search_finds_commands_layers_and_notes_and_takes_a_value,
        ),
        (
            "a_deleted_page_comes_back_with_the_undo_of_its_message",
            a_deleted_page_comes_back_with_the_undo_of_its_message,
        ),
        (
            "an_empty_page_says_how_to_start_and_lets_a_drag_through",
            an_empty_page_says_how_to_start_and_lets_a_drag_through,
        ),
        (
            "a_damaged_file_says_so_and_closes",
            a_damaged_file_says_so_and_closes,
        ),
        (
            "the_first_steps_go_on_as_the_person_does_them",
            the_first_steps_go_on_as_the_person_does_them,
        ),
        (
            "the_first_steps_count_what_is_drawn_inside_a_frame",
            the_first_steps_count_what_is_drawn_inside_a_frame,
        ),
        (
            "the_cards_over_the_dock_do_not_cover_each_other",
            the_cards_over_the_dock_do_not_cover_each_other,
        ),
        (
            "the_first_steps_stand_beside_the_panels",
            the_first_steps_stand_beside_the_panels,
        ),
        (
            "the_dock_of_the_preview_goes_from_screen_to_screen",
            the_dock_of_the_preview_goes_from_screen_to_screen,
        ),
    ];
    let failed: Vec<&str> = cases
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, case)| std::panic::catch_unwind(case).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed: {failed:?}");
}
