//! Fonts, board layers, export settings, the code panel, the design memory and the design check,
//! used as a person does: with the pointer and the keys, and undone one step at a time.

#[path = "../src/u17_scene.rs"]
mod u17_scene;

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::shell::design_check::finish_design_check;
use pairdraw_desktop::{
    App, Boards, Code, DesignCheck, Fonts, Frame, MainWindow, Memory, Paint, Panels, U4,
};
use scene_graph::types::{JsString, SceneNode};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _, SharedString};
use u17_scene::Scene;

use AccessibleRole::{Button, Checkbox, Combobox, ListItem, RadioButton, Switch, Tab, TextInput};

/// The search delay and whatever answers after it.
fn settle() {
    mock_elapsed_time(Duration::from_millis(300));
    mock_elapsed_time(Duration::from_millis(1));
}

/// A new document in a window tall enough for a whole panel.
fn open(name: &str) -> Scene {
    let dir = std::env::temp_dir().join(format!("pairdraw-u17-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 2400.0).expect("open");
    pairdraw_desktop::install_system_fonts();
    let scene = Scene::open().expect("scene");
    scene.shell.borrow_mut().set_media_sync(true);
    settle();
    scene
}

fn find(window: &MainWindow, label: &str, role: AccessibleRole) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(window, label)
        .find(|el| el.accessible_role() == Some(role))
}

fn get(window: &MainWindow, label: &str, role: AccessibleRole) -> ElementHandle {
    find(window, label, role).unwrap_or_else(|| panic!("no {role:?} named {label}"))
}

fn centre(el: &ElementHandle) -> LogicalPosition {
    let (at, size) = (el.absolute_position(), el.size());
    LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn move_to(window: &MainWindow, position: LogicalPosition) {
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    settle();
}

fn click_at(window: &MainWindow, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    move_to(window, position);
    window
        .window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

fn click(window: &MainWindow, label: &str, role: AccessibleRole) {
    click_at(window, centre(&get(window, label, role)));
}

fn key(window: &MainWindow, text: impl Into<SharedString>) {
    let text = text.into();
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    settle();
}

fn write(window: &MainWindow, text: &str) {
    for letter in text.chars() {
        key(window, letter);
    }
}

fn node(scene: &Scene, id: &JsString) -> SceneNode {
    let app = scene.app.borrow();
    app.document.graph().node(id).cloned().expect("layer")
}

fn undo(scene: &Scene) {
    assert!(scene.shell.borrow_mut().dispatch("edit.undo"));
    scene.shell.borrow_mut().refresh_panels(true);
    settle();
}

fn undo_steps(scene: &Scene) -> u64 {
    scene.app.borrow().editor.undo.changes()
}

/// Opens the menu of a field and clicks the option with this name.
fn choose(window: &MainWindow, field: &str, role: AccessibleRole, option: &str) {
    click(window, field, role);
    let panels = window.global::<Panels>();
    assert!(panels.get_menu_open(), "the menu of {field}");
    click(window, option, ListItem);
    assert!(!panels.get_menu_open());
}

/// Shows a part of the properties that stands behind the "..." menu.
fn show_part(scene: &Scene, id: &str) {
    scene.shell.borrow_mut().toggle_part(id);
    settle();
}

/// The dock's Code mode.
fn open_code(window: &MainWindow) {
    window.global::<Frame>().invoke_choose_mode("code".into());
    settle();
}

/// Chooses from the "..." menu at the head of the properties.
fn choose_more(window: &MainWindow, option: &str) {
    click(window, "More actions", Button);
    click(window, option, ListItem);
}

fn family(scene: &Scene, id: &JsString) -> String {
    node(scene, id)
        .font_family
        .value()
        .map(JsString::spelled)
        .unwrap_or_default()
}

fn opentype_features_and_styles_of_a_text() {
    let scene = open("features");
    let window = &*scene.window;
    let id = scene.text("Inter").expect("text");
    settle();
    show_part(&scene, "text");
    let feature = |tag: &str| {
        node(&scene, &id)
            .font_features
            .value()
            .and_then(|features| features.iter().find(|f| f.tag.spelled() == tag).cloned())
            .map(|feature| feature.enabled)
    };

    let ui = window.global::<Fonts>();
    let labels: Vec<String> = ui.get_common().iter().map(|f| f.label.into()).collect();
    assert_eq!(labels.len(), 3, "{labels:?}");
    assert_eq!(feature("LIGA"), None);
    let liga = ui
        .get_common()
        .iter()
        .find(|f| f.tag == "LIGA")
        .expect("LIGA");
    click(window, &liga.label, Switch);
    assert_eq!(feature("LIGA"), Some(false));
    undo(&scene);
    assert_eq!(feature("LIGA"), None, "one undo step");

    // The font's own features are behind their button.
    let own = ui
        .get_own()
        .iter()
        .find(|f| f.tag == "TNUM")
        .expect("Inter has tabular figures");
    assert!(find(window, &own.label, Switch).is_none());
    click(window, "More font features", Button);
    click(window, &own.label, Switch);
    assert_eq!(feature("TNUM"), Some(false));

    // The styles are the font's own.
    let before = undo_steps(&scene);
    choose(window, "Font weight", Combobox, "Bold");
    assert_eq!(node(&scene, &id).font_weight.value(), Some(&700.0));
    assert_eq!(undo_steps(&scene), before + 1);

    // A bare number keeps the unit the text has.
    let spacing = || {
        node(&scene, &id)
            .letter_spacing
            .value()
            .map(|l| (l.unit.as_str(), l.value))
    };
    let panels = window.global::<Panels>();
    panels.invoke_field("letter-spacing".into(), "5".into());
    assert_eq!(spacing(), Some(("PERCENT", 5.0)));
    assert_eq!(panels.get_letter_spacing(), "5");
    panels.invoke_field("letter-spacing".into(), "3px".into());
    panels.invoke_field("letter-spacing".into(), "4".into());
    assert_eq!(spacing(), Some(("PIXELS", 4.0)));
}

/// A font the system has and the app does not bring.
const SYSTEM_FONT: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else if cfg!(windows) {
    "Consolas"
} else {
    "DejaVu Sans Mono"
};

fn the_font_list_by_keyboard() {
    let scene = open("font-list");
    let window = &*scene.window;
    let id = scene.text("Inter").expect("text");
    settle();
    let ui = window.global::<Fonts>();
    click(window, "Font family", Combobox);
    assert!(ui.get_open());
    let first = ui.get_highlighted();
    key(window, Key::DownArrow);
    assert_eq!(ui.get_highlighted(), first + 1);
    key(window, Key::UpArrow);
    assert_eq!(ui.get_highlighted(), first);

    write(window, "zzqqxx");
    assert_eq!(ui.get_total(), 0);
    assert!(find(window, "No fonts found", AccessibleRole::Text).is_some());
    for _ in 0.."zzqqxx".len() {
        key(window, Key::Backspace);
    }
    write(window, &SYSTEM_FONT.to_lowercase());
    assert_eq!(
        ui.get_rows().row_data(0).expect("a match").family,
        SYSTEM_FONT
    );
    key(window, Key::Return);
    assert!(!ui.get_open());
    assert_eq!(family(&scene, &id), SYSTEM_FONT);
    undo(&scene);
    assert_eq!(family(&scene, &id), "Inter", "one undo step");

    click(window, "Font family", Combobox);
    key(window, Key::Escape);
    assert!(!ui.get_open());
    click(window, "Font family", Combobox);
    click(window, "Replace fonts", Button);
    assert!(!ui.get_open());
    assert!(ui.get_replacing());
}

fn a_missing_font_is_told_and_replaced() {
    let scene = open("missing");
    let window = &*scene.window;
    let first = scene.text("Missing Test Sans").expect("text");
    let second = scene.text("Missing Test Sans").expect("text");
    settle();
    let ui = window.global::<Fonts>();
    assert_eq!(ui.get_missing_label(), "Missing font: Missing Test Sans");
    let png = pairdraw_desktop::render_viewport_png().expect("canvas");
    let (_, image) = core_export::decode_raster(&png).expect("png");
    let inked = image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0].abs_diff(image.data[0]) > 90)
        .count();
    assert!(inked > 200, "the text draws in a substitute: {inked}");
    assert_eq!(ui.get_issues().row_count(), 1);

    click(window, "Show font issues", Button);
    assert!(ui.get_issues_open());
    assert_eq!(
        ui.get_issues().row_data(0).expect("issue").layers,
        "2 affected layers"
    );
    click(window, "Select layers", Button);
    assert_eq!(
        scene.app.borrow().editor.state.selected_ids,
        [first.clone(), second.clone()]
    );
    click(window, "Retry fonts", Button);
    assert!(!ui.get_retrying());
    assert_eq!(ui.get_issues().row_count(), 1, "still not installed");

    click(window, "Replace fonts", Button);
    let rows = ui.get_replace_rows();
    assert_eq!(rows.row_count(), 1);
    let row = rows.row_data(0).expect("row");
    assert!(row.missing && row.chosen);
    assert_eq!(row.family, "Inter");
    // Nothing chosen: the dialog says so and stays.
    click(window, &row.name, Checkbox);
    click(window, "Replace selected", Button);
    assert!(ui.get_replacing());
    assert!(ui.get_needs_choice());
    click(window, &row.name, Checkbox);
    click(window, "Replace with", Combobox);
    write(window, &SYSTEM_FONT.to_lowercase());
    key(window, Key::Return);
    let before = undo_steps(&scene);
    click(window, "Replace selected", Button);
    assert!(!ui.get_replacing());
    assert_eq!(family(&scene, &first), SYSTEM_FONT);
    assert_eq!(family(&scene, &second), SYSTEM_FONT);
    assert_eq!(undo_steps(&scene), before + 1);
    assert_eq!(ui.get_issues().row_count(), 0);
    undo(&scene);
    assert_eq!(family(&scene, &first), "Missing Test Sans");
}

fn sticky_shape_and_connector_controls() {
    let scene = open("boards");
    let window = &*scene.window;
    let ui = window.global::<Boards>();
    let sticky = {
        let mut app = scene.app.borrow_mut();
        let page = app.page_id.clone();
        let pairdraw_desktop::App {
            document, editor, ..
        } = &mut *app;
        editor
            .create_sticky_note(document.graph_mut(), &page, 560.0, 260.0)
            .expect("sticky")
    };
    scene.select(vec![sticky.clone()]);
    settle();
    let fill = |id: &JsString| format!("{:?}", node(&scene, id).fills);
    let before = fill(&sticky);
    // A note has a shadow, so the canvas keeps its picture until the note changes.
    let shown = || {
        let mut app = scene.app.borrow_mut();
        app.render_viewport_rgba().expect("canvas").0
    };
    let first = shown();
    let other = ui
        .get_colors()
        .iter()
        .find(|swatch| !swatch.chosen)
        .expect("another colour");
    click(window, &other.label, RadioButton);
    assert_ne!(fill(&sticky), before);
    assert!(shown() != first, "the canvas shows the new colour");
    undo(&scene);
    assert_eq!(fill(&sticky), before, "one undo step");
    assert!(shown() == first, "the canvas shows the first colour again");
    let author = ui.get_author();
    click(window, &ui.get_author_label(), Switch);
    assert_eq!(ui.get_author(), !author);

    let shape = scene.shape().expect("shape");
    settle();
    let kind = || format!("{:?}", node(&scene, &shape).shape_with_text_type);
    let square = kind();
    click(window, &ui.get_title(), Combobox);
    assert!(ui.get_picking());
    write(window, "diamond");
    key(window, Key::Return);
    assert!(!ui.get_picking());
    assert_ne!(kind(), square);
    undo(&scene);
    assert_eq!(kind(), square);
    click(window, &ui.get_dashed_label(), Button);
    assert!(ui.get_dashed());

    // The Typography section is the label's.
    let panels = window.global::<Panels>();
    assert!(panels.get_show_typography());
    let label = {
        let app = scene.app.borrow();
        let graph = app.document.graph();
        let shape = graph.node(&shape).expect("shape");
        shape.child_ids.value().expect("children")[0].clone()
    };
    let size = || node(&scene, &label).font_size.value().copied();
    let before = size();
    panels.invoke_field("font-size".into(), "31".into());
    assert_eq!(size(), Some(31.0));
    assert_eq!(panels.get_font_size(), "31");
    undo(&scene);
    assert_eq!(size(), before, "one undo step");
    let alignment = || {
        let text = node(&scene, &label);
        format!("{:?} {:?}", text.text_align_horizontal, text.text_case)
    };
    let before = alignment();
    panels.invoke_action("text-align:2".into());
    assert!(alignment().contains("Right"), "{}", alignment());
    undo(&scene);
    assert_eq!(alignment(), before);

    let drawn = scene.connector().expect("connector");
    settle();
    assert!(!panels.get_show_position() && !panels.get_show_fill());
    let cap = || format!("{:?}", node(&scene, &drawn).connector_start_cap);
    let plain = cap();
    choose(window, &ui.get_start_label(), Combobox, "Circle arrow");
    assert_ne!(cap(), plain);
    undo(&scene);
    assert_eq!(cap(), plain);
    choose(window, &ui.get_route_label(), Combobox, "Straight");
    assert_eq!(ui.get_route().value, "Straight");
}

fn export_scales_and_mixed_settings() {
    let scene = open("export");
    let window = &*scene.window;
    let panels = window.global::<Panels>();
    let card = scene.card().expect("card");
    settle();
    let scale = || {
        node(&scene, &card)
            .export_settings
            .value()
            .and_then(|settings| settings.first().cloned())
            .map(|setting| setting.scale)
    };
    show_part(&scene, "exports");
    click(window, "Add export", Button);
    assert_eq!(panels.get_exports().row_count(), 1);
    let first = format!("{:?}", scale());
    choose(window, "Export scale", Button, "3x");
    let third = format!("{:?}", scale());
    assert_ne!(third, first);
    undo(&scene);
    assert_eq!(format!("{:?}", scale()), first);

    // A typed scale.
    click(window, "Export scale", TextInput);
    for _ in 0..4 {
        key(window, Key::Backspace);
    }
    write(window, "2.5");
    key(window, Key::Return);
    assert_eq!(panels.get_exports().row_data(0).expect("row").scale, "2.5x");

    // Another layer without settings: the two differ.
    let other = scene
        .add(
            "RECTANGLE",
            None,
            &json!({ "x": 20, "y": 20, "width": 50, "height": 50 }),
        )
        .expect("rectangle");
    scene.select(vec![card.clone(), other]);
    settle();
    assert!(!panels.get_export_mixed().is_empty());
    assert_eq!(panels.get_export_target_name(), "2 layers");
}

fn the_code_panel_shows_code_in_four_forms() {
    let scene = open("code");
    let window = &*scene.window;
    let code = window.global::<Code>();
    scene.card().expect("card");
    settle();
    open_code(window);
    let text = || window.global::<Panels>().get_code_text().to_string();
    click(window, "HTML", RadioButton);
    assert!(text().contains("<div"), "{}", text());
    assert!(text().contains("<style"));
    assert!(code.get_lines() > 5);
    assert_eq!(code.get_numbers().row_data(0).expect("line").number, 1);
    let kinds: std::collections::BTreeSet<i32> = code.get_runs().iter().map(|r| r.kind).collect();
    assert!(kinds.len() > 3, "coloured: {kinds:?}");
    assert!(!code.get_components());
    choose_more(window, "Vue");
    assert!(text().contains("<template>"));
    assert!(code.get_components());
    choose(window, &code.get_icons_label(), Combobox, "Lucide");
    assert_eq!(code.get_icons(), "Lucide");
    choose(window, "Source", Combobox, "Design JSX");
    assert!(text().contains("<Frame"), "{}", text());
    choose_more(window, "React");
    assert!(code.get_components());
    scene.select(Vec::new());
    settle();
    assert!(!code.get_empty_label().is_empty());
}

fn memory(scene: &Scene) -> Value {
    core_editor::Editor::design_memory(scene.app.borrow().document.graph())
        .map(|memory| app_collab_extras::from_js(&memory))
        .unwrap_or_default()
}

/// The rules are taller than their card: the wheel over them brings a control into view.
fn reveal(window: &MainWindow, label: &str, role: AccessibleRole) {
    let size = window
        .window()
        .size()
        .to_logical(window.window().scale_factor());
    let wheel = |delta_y: f32| {
        window
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(size.width / 2.0, size.height / 2.0),
                delta_x: 0.0,
                delta_y,
            });
        settle();
    };
    wheel(10_000.0);
    for _ in 0..60 {
        if find(window, label, role).is_some() {
            return;
        }
        wheel(-40.0);
    }
}

fn the_design_memory_is_edited_and_learned() {
    let scene = open("memory");
    let window = &*scene.window;
    let ui = window.global::<Memory>();
    let card = scene.card().expect("card");
    settle();

    // Learning from the selection makes the memory: values used once start unchecked.
    window.global::<U4>().invoke_dm_learn_selection();
    settle();
    assert!(ui.get_open() && ui.get_learning());
    let learned = ui.get_learned();
    let colors = learned.row_data(0).expect("colours");
    assert_eq!(colors.id, "colors");
    let seen: Vec<(String, bool)> = colors
        .values
        .iter()
        .map(|value| (value.value.to_string(), value.checked))
        .collect();
    assert_eq!(seen[0], ("#FFFFFF".to_owned(), true), "{seen:?}");
    assert!(seen[1..].iter().all(|(_, checked)| !checked));
    click(window, "#3B82F5", Checkbox);
    let before = undo_steps(&scene);
    click(window, "Add checked values", Button);
    assert_eq!(
        memory(&scene)["colors"]["values"],
        json!(["#FFFFFF", "#3B82F5"])
    );
    assert_eq!(memory(&scene)["examples"][0]["nodeId"], card.spelled());
    assert_eq!(undo_steps(&scene), before + 1);
    undo(&scene);
    assert_eq!(memory(&scene), Value::Null, "one undo step");

    // Values: typed, picked, refused and taken away.
    scene.memory().expect("memory");
    window.global::<U4>().invoke_dm_open_dialog();
    settle();
    assert!(ui.get_open() && !ui.get_learning());
    reveal(window, "Spacing: Add value", TextInput);
    click(window, "Spacing: Add value", TextInput);
    write(window, "24");
    key(window, Key::Return);
    assert_eq!(
        memory(&scene)["spacing"]["values"],
        json!([4.0, 8.0, 16.0, 24.0])
    );
    write(window, "wide");
    key(window, Key::Return);
    assert_eq!(
        memory(&scene)["spacing"]["values"],
        json!([4.0, 8.0, 16.0, 24.0])
    );
    reveal(window, "Remove 4", Button);
    click(window, "Remove 4", Button);
    assert_eq!(
        memory(&scene)["spacing"]["values"],
        json!([8.0, 16.0, 24.0])
    );
    reveal(window, "Pick a color", Button);
    click(window, "Pick a color", Button);
    let panels = window.global::<Panels>();
    assert!(panels.get_picker_open());
    let paint = window.global::<Paint>();
    paint.invoke_press();
    paint.invoke_area(100.0, 0.0, 100.0, 100.0);
    paint.invoke_release();
    key(window, Key::Escape);
    assert!(!panels.get_picker_open());
    assert!(ui.get_open(), "only the picker closed");
    assert_eq!(
        memory(&scene)["colors"]["values"],
        json!(["#2563EB", "#F97316", "#FF0000"])
    );
    reveal(window, "Fonts: When an agent uses another value", Combobox);
    choose(
        window,
        "Fonts: When an agent uses another value",
        Combobox,
        "Warn",
    );
    assert_eq!(memory(&scene)["fonts"]["enforce"], "warn");
    reveal(window, "Fonts: Include variables and styles", Checkbox);
    click(window, "Fonts: Include variables and styles", Checkbox);
    assert_eq!(memory(&scene)["fonts"]["fromSystem"], true);
    undo(&scene);
    assert_eq!(memory(&scene)["fonts"]["fromSystem"], false);

    // Decisions: written, reworded, moved.
    click(window, "Decisions", Tab);
    for text in ["Sentence case.", "No shadows."] {
        click(window, "Write a decision agents should follow", TextInput);
        write(window, text);
        click(window, "Add decision", Button);
    }
    let texts = || -> Vec<String> { ui.get_decisions().iter().map(|d| d.text.into()).collect() };
    assert_eq!(texts(), ["Sentence case.", "No shadows."]);
    click(window, "Edit decision: No shadows.", Button);
    write(window, "!");
    key(window, Key::Return);
    assert_eq!(texts(), ["Sentence case.", "!No shadows."]);
    let up = ElementHandle::find_by_accessible_label(window, "Move up")
        .nth(1)
        .expect("move up");
    click_at(window, centre(&up));
    assert_eq!(texts(), ["!No shadows.", "Sentence case."]);
    click(window, "Remove decision", Button);
    assert_eq!(texts(), ["Sentence case."]);

    key(window, Key::Escape);
    assert!(!ui.get_open());
}

fn the_design_check_marks_fixes_and_turns_off_rules() {
    let scene = open("check");
    let window = &*scene.window;
    let ui = window.global::<DesignCheck>();
    let checked = || finish_design_check(&scene.shell);
    scene.card().expect("card");
    settle();
    checked();
    assert_eq!(
        ui.get_worst(),
        "error",
        "the tab tells it while it is closed"
    );
    window
        .global::<Panels>()
        .invoke_choose_properties_tab("lint".into());
    settle();
    let rules = || -> Vec<String> {
        checked();
        ui.get_groups().iter().map(|g| g.rule.into()).collect()
    };
    assert!(
        rules().contains(&"color-contrast".to_owned()),
        "{:?}",
        rules()
    );
    assert_eq!(ui.get_worst(), "error");

    // The layer under the pointer's issue is marked on the canvas, and only while it is there.
    let marked = || scene.app.borrow().issue_highlight.clone();
    let caption = centre(&get(window, "Caption", Button));
    move_to(window, caption);
    let mark = marked().expect("a mark");
    assert_eq!(mark.severity, "error");
    // The first kind is open, the next one press away.
    click(window, "Too small to tap", Button);
    move_to(window, centre(&get(window, "Close button", Button)));
    let small = marked().expect("a mark");
    assert_ne!(small.node_id, mark.node_id);
    assert!(small.min_size.is_some());
    move_to(window, LogicalPosition::new(900.0, 1800.0));
    assert_eq!(marked(), None);
    click_at(window, caption);
    assert_eq!(
        scene.app.borrow().editor.state.selected_ids,
        std::slice::from_ref(&mark.node_id)
    );

    // The fix is drawn at the layer before it is made, and makes the text read; undo takes back one step.
    assert!(ui.get_preview());
    assert_eq!(ui.get_needed(), "4.5 needed");
    assert_ne!(ui.get_before().ink, ui.get_after().ink);
    let before = undo_steps(&scene);
    let total = ui.get_total();
    click(window, "Fix: Hard to read", Button);
    checked();
    assert_eq!(ui.get_total(), total - 1);
    assert_eq!((ui.get_fixed().row_count(), ui.get_preview()), (1, false));
    assert_eq!(undo_steps(&scene), before + 1);
    undo(&scene);
    checked();
    assert_eq!(ui.get_total(), total);
    let before = undo_steps(&scene);
    click(window, &ui.get_fix_everything(), Button);
    checked();
    assert!(!rules().contains(&"color-contrast".to_owned()));
    assert!(!rules().contains(&"touch-target-size".to_owned()));
    assert_eq!(undo_steps(&scene), before + 1, "all of them are one step");
    undo(&scene);
    checked();

    // What was fixed is told for the document it was fixed in, not for another one in the window.
    let fixed = ui.get_fixed().row_count();
    assert!(fixed > 1);
    let workspace = scene.shell.borrow().workspace.clone();
    let shown = workspace.borrow().document_tabs()[0].0.clone();
    let other = workspace.borrow_mut().new_design().expect("a design");
    scene.shell.borrow().refresh_u4();
    checked();
    assert_eq!(ui.get_fixed().row_count(), 0);
    assert!(workspace.borrow_mut().switch_tab(&shown));
    workspace.borrow_mut().remove_tab(&other);
    scene.shell.borrow().refresh_u4();
    checked();
    assert_eq!(ui.get_fixed().row_count(), fixed);

    // The filters, and the button that clears them.
    click(window, "Filter by severity", Button);
    for filter in ui.get_filters().iter() {
        click(window, &filter.label, Button);
    }
    assert_eq!(ui.get_empty(), "filtered");
    click(window, "Show all issues", Button);
    assert_eq!(ui.get_empty(), "");

    // A rule goes off from its own menu and comes back from the rules menu.
    let contrast = ui
        .get_groups()
        .iter()
        .find(|group| group.rule == "color-contrast")
        .expect("contrast");
    move_to(window, centre(&get(window, &contrast.title, Button)));
    click(window, "Rule actions", Button);
    click(window, "Turn off rule", ListItem);
    assert!(!rules().contains(&"color-contrast".to_owned()));
    click(window, "Rules", Button);
    click(window, "Turn on 1 turned-off rules", ListItem);
    assert!(rules().contains(&"color-contrast".to_owned()));
    click(window, "Rules", Button);
    click(window, "Strict", ListItem);
    let strict = rules().len();
    click(window, "Rules", Button);
    key(window, Key::Escape);
    assert_eq!(ui.get_menu(), "");
    click(window, "Rules", Button);
    click(window, "Accessibility", ListItem);
    assert!(rules().len() < strict);
    click(window, "Rules", Button);
    click(window, "Recommended", ListItem);

    // Many issues come a page at a time.
    for index in 0..60 {
        scene
            .add(
                "FRAME",
                None,
                &json!({
                    "name": format!("Icon button {index}"), "x": 900 + index * 30, "y": 900,
                    "width": 20, "height": 20,
                }),
            )
            .expect("frame");
    }
    scene.shell.borrow().refresh_u4();
    let group = || {
        checked();
        ui.get_groups()
            .iter()
            .find(|group| group.rule == "touch-target-size")
            .expect("small targets")
    };
    assert_eq!(group().count, 61);
    assert_eq!(group().issues.row_count(), 50);
    assert_eq!(group().more, "Show 11 more");
    // The link stands under fifty rows, far below the window.
    ui.invoke_show_more("touch-target-size".into());
    assert_eq!(group().issues.row_count(), 61);

    // The document lists other pages by name; opening an issue goes there.
    let page = scene
        .app
        .borrow_mut()
        .document
        .graph_mut()
        .add_page(&JsString::from("Second"))
        .expect("page");
    let here = scene.app.borrow().page_id.clone();
    assert!(scene.app.borrow_mut().switch_page(&page).expect("switch"));
    scene.shell.borrow().refresh_u4();
    checked();
    assert_eq!(ui.get_empty(), "clean");
    click(window, "Document", Button);
    let row = group().issues.row_data(0).expect("issue");
    assert!(row.page.starts_with("On "), "{}", row.page);
    click(window, &row.name, Button);
    assert_eq!(scene.app.borrow().page_id, here);
}

/// The window as high as a laptop's, so that long lists do not fit.
fn shrink(window: &MainWindow) {
    window
        .window()
        .set_size(slint::LogicalSize::new(1280.0, 800.0));
    settle();
}

fn a_long_list_lies_over_its_field_and_scrolls() {
    let scene = open("select");
    let window = &*scene.window;
    let panels = window.global::<Panels>();
    let card = scene.card().expect("card");
    shrink(window);
    show_part(&scene, "look");
    let place = || find(window, "Blend mode", Combobox).map(|field| centre(&field));
    // The panel ends at 722.
    for _ in 0..40 {
        if place().is_some_and(|at| at.y < 690.0) {
            break;
        }
        panels.set_design_scroll(panels.get_design_scroll() - 50.0);
        settle();
    }
    let field = place().expect("the field");
    let bounds = |el: &ElementHandle| {
        let (top, height) = (el.absolute_position().y, el.size().height);
        (top, top + height)
    };
    click_at(window, field);
    assert!(panels.get_menu_open());
    let chosen = panels
        .get_menu_items()
        .row_data(panels.get_menu_current() as usize);
    let chosen = chosen.expect("a chosen option");
    let row = centre(&get(window, &chosen, ListItem));
    assert!((row.y - field.y).abs() < 1.0, "{} over {}", row.y, field.y);
    let list = || bounds(&get(window, "Blend mode", AccessibleRole::List));
    let (top, bottom) = list();
    assert!(top >= 9.0 && bottom <= 791.0, "{top} to {bottom}");
    // The last option is below the edge until the pointer rests on the chevron row there.
    let last = panels.get_menu_items().iter().last().expect("options");
    let seen = || find(window, &last, ListItem).is_some_and(|el| bounds(&el).1 <= list().1 + 0.5);
    assert!(!seen(), "the list does not fit");
    move_to(window, LogicalPosition::new(field.x, bottom - 14.0));
    for _ in 0..40 {
        mock_elapsed_time(Duration::from_millis(51));
    }
    assert!(seen(), "it scrolls while the chevron is hovered");

    // Escape closes the list alone, and the field has the keyboard again.
    let selected = || scene.app.borrow().editor.state.selected_ids.clone();
    key(window, Key::Escape);
    assert!(!panels.get_menu_open());
    assert_eq!(selected(), std::slice::from_ref(&card));
    key(window, Key::Return);
    assert!(panels.get_menu_open(), "Enter opens it from the field");
    key(window, Key::DownArrow);
    key(window, Key::Return);
    assert!(!panels.get_menu_open());
    let mode = || format!("{:?}", node(&scene, &card).blend_mode);
    let picked = mode();
    undo(&scene);
    assert_ne!(mode(), picked, "the next option was taken");
}

fn code_folds_and_shows_what_the_check_found() {
    let scene = open("folds");
    let window = &*scene.window;
    let code = window.global::<Code>();
    let panels = window.global::<Panels>();
    scene.card().expect("card");
    settle();
    open_code(window);
    click(window, "JSX", RadioButton);
    let says = |text: &str| find(window, text, AccessibleRole::Text).is_some();
    assert_eq!(panels.get_code_generated_label(), "Up to date");

    let (lines, source) = (code.get_lines(), panels.get_code_text());
    click(window, "Fold line", Button);
    assert!(code.get_lines() < lines, "{} of {lines}", code.get_lines());
    assert_eq!(code.get_numbers().row_data(0).expect("line").fold, 2);
    let numbers: Vec<i32> = code.get_numbers().iter().map(|line| line.number).collect();
    assert!(numbers.windows(2).any(|pair| pair[1] > pair[0] + 1) || numbers.len() == 1);
    code.invoke_select_all();
    code.invoke_copy();
    let clipboard = || {
        let text = scene.shell.borrow_mut().u6.os_clipboard.read_text();
        text.ok().flatten().unwrap_or_default()
    };
    assert_eq!(
        clipboard().trim(),
        source.trim(),
        "a copy holds the folded part"
    );
    click(window, "folded code", Button);
    assert_eq!(code.get_lines(), lines);

    // The part of a layer an issue is about is underlined, and says why under the pointer.
    finish_design_check(&scene.shell);
    assert_eq!(window.global::<DesignCheck>().get_worst(), "error");
    let mark = code
        .get_marks()
        .iter()
        .find(|mark| mark.error)
        .expect("an error");
    let view = get(window, &code.get_label(), TextInput).absolute_position();
    let place = |line: i32, column: i32| {
        LogicalPosition::new(
            view.x + code.get_gutter() + 20.5 + (column as f32 + 0.5) * 7.2,
            view.y + 10.0 + (line as f32 + 0.5) * 24.0,
        )
    };
    move_to(window, place(mark.line, mark.column));
    settle();
    let tips: Vec<String> = code.get_tips().iter().map(|tip| tip.text.into()).collect();
    assert!(!tips.is_empty(), "a tooltip");
    assert!(says(&tips[0]), "{tips:?}");
    move_to(window, LogicalPosition::new(500.0, 1500.0));
    assert_eq!(code.get_tips().row_count(), 0);

    // An entry of the "..." menu.
    code.invoke_copy_reference();
    assert!(code.get_reference_copied());
    assert!(clipboard().contains("<Frame"), "the reference");
    mock_elapsed_time(Duration::from_secs(2));
    assert!(!code.get_reference_copied());
    choose_more(window, "React");
    assert_eq!(panels.get_code_generated_label(), "Generated, read only");
}

/// Every edit of the Typography section of a shape with text is one of its label.
fn a_shape_edits_the_typography_of_its_label() {
    let scene = open("label");
    let window = &*scene.window;
    let panels = window.global::<Panels>();
    let shape = scene.shape().expect("shape");
    settle();
    assert!(find(window, "Font family", Combobox).is_some());
    let label = node(&scene, &shape).child_ids.value().expect("children")[0].clone();
    // The first edit lays the new label out.
    panels.invoke_field("font-size".into(), "20".into());
    undo(&scene);
    let own = format!("{:?}", node(&scene, &shape));
    let edits: [(&str, &str); 9] = [
        ("field", "font-size=31"),
        ("field", "line-height=40"),
        ("field", "letter-spacing=3"),
        ("field", "text-paragraph-spacing=6"),
        ("action", "text-bold"),
        ("action", "text-italic"),
        ("action", "text-underline"),
        ("action", "text-valign:2"),
        ("action", "text-align:2"),
    ];
    for (kind, edit) in edits {
        let before = format!("{:?}", node(&scene, &label));
        match edit.split_once('=').filter(|_| kind == "field") {
            Some((field, value)) => panels.invoke_field(field.into(), value.into()),
            None => panels.invoke_action(edit.into()),
        }
        assert_ne!(format!("{:?}", node(&scene, &label)), before, "{edit}");
        assert_eq!(
            format!("{:?}", node(&scene, &shape)),
            own,
            "{edit} on the shape"
        );
        undo(&scene);
        assert_eq!(
            format!("{:?}", node(&scene, &label)),
            before,
            "{edit} undone"
        );
    }
}

fn the_design_check_runs_beside_the_window() {
    let scene = open("beside");
    let window = &*scene.window;
    let ui = window.global::<DesignCheck>();
    let checked = || finish_design_check(&scene.shell);
    let has = |rule: &str| ui.get_groups().iter().any(|group| group.rule == rule);
    let says = |text: &str| find(window, text, AccessibleRole::Text).is_some();
    let card = scene.card().expect("card");
    checked();
    window
        .global::<Panels>()
        .invoke_choose_properties_tab("lint".into());
    checked();
    assert!(has("color-contrast"));

    // Other rules: nothing to list until they ran, and what a check finds in a document that
    // changed since is left out.
    ui.invoke_pick("strict".into());
    assert!(ui.get_checking());
    assert_eq!(ui.get_groups().row_count(), 0);
    mock_elapsed_time(Duration::from_millis(1));
    assert!(says(&ui.get_labels().checking));
    let caption = node(&scene, &card).child_ids.value().expect("children")[0].clone();
    {
        let mut app = scene.app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app;
        let dark = u17_scene::patch(&json!({ "fills": u17_scene::solid(0.0, 0.0, 0.0) }));
        editor
            .update_node_with_undo(
                document.graph_mut(),
                &caption,
                &dark.expect("patch"),
                JsString::from("Darken"),
            )
            .expect("edit");
    }
    scene.shell.borrow().refresh_u4();
    for _ in 0..400 {
        mock_elapsed_time(Duration::from_millis(8));
        assert!(!has("color-contrast"), "a result out of date");
        std::thread::sleep(Duration::from_millis(1));
    }
    checked();
    assert!(!ui.get_checking() && !has("color-contrast"));
    assert!(ui.get_groups().row_count() > 0);

    // The pages the check has not come to yet are told.
    let page = scene
        .app
        .borrow_mut()
        .document
        .graph_mut()
        .add_page(&JsString::from("Second"))
        .expect("page");
    scene.shell.borrow().refresh_u4();
    ui.invoke_set_scope("document".into());
    assert_eq!(ui.get_note(), "Pages not checked yet: 1");
    mock_elapsed_time(Duration::from_millis(1));
    assert!(says("Pages not checked yet: 1"));
    checked();
    assert_eq!(ui.get_note(), "");

    // An issue opened from another page has its row in view there.
    for index in 0..45 {
        let button = json!({
            "name": format!("Icon button {index}"), "x": 900 + index * 30, "y": 900,
            "width": 20, "height": 20,
        });
        scene.add("FRAME", None, &button).expect("frame");
    }
    assert!(scene.app.borrow_mut().switch_page(&page).expect("switch"));
    scene.shell.borrow().refresh_u4();
    checked();
    shrink(window);
    let small = ui
        .get_groups()
        .iter()
        .find(|group| group.rule == "touch-target-size");
    let issue = small
        .expect("small targets")
        .issues
        .iter()
        .last()
        .expect("issue");
    let in_view = || {
        find(window, &issue.name, Button)
            .is_some_and(|row| (100.0..780.0).contains(&centre(&row).y))
    };
    assert!(!in_view());
    ui.invoke_open_issue(issue.id.clone());
    settle();
    checked();
    settle();
    assert!(in_view(), "{}", issue.name);
}

/// The longest the window waits while 5,000 layers are checked.
fn time_a_check_of_5000_layers() {
    let scene = open("many");
    let window = &*scene.window;
    let ui = window.global::<DesignCheck>();
    for group in 0..100 {
        let frame = json!({ "name": format!("Group {group}"), "x": group * 400, "y": 0, "width": 320, "height": 400, "fills": u17_scene::solid(1.0, 1.0, 1.0) });
        let frame = scene.add("FRAME", None, &frame).expect("frame");
        for index in 0..49 {
            let (kind, fields) = if index % 2 == 0 {
                (
                    "TEXT",
                    json!({ "text": "Pale", "fontSize": 13, "fills": u17_scene::solid(0.8, 0.8, 0.8) }),
                )
            } else {
                (
                    "RECTANGLE",
                    json!({ "fills": u17_scene::solid(0.2, 0.5, 0.9) }),
                )
            };
            let mut fields = fields;
            fields["name"] = json!(format!("Layer {index}"));
            for (key, value) in [("x", 7), ("y", index * 8), ("width", 60), ("height", 15)] {
                fields[key] = json!(value);
            }
            scene.add(kind, Some(&frame), &fields).expect("layer");
        }
    }
    scene.shell.borrow().refresh_u4();
    finish_design_check(&scene.shell);
    window
        .global::<Panels>()
        .invoke_choose_properties_tab("lint".into());
    finish_design_check(&scene.shell);
    // The fonts of the new texts are looked for a few times, which draws the canvas again.
    for _ in 0..30 {
        settle();
    }
    let mut turns = Vec::new();
    let timed = |turns: &mut Vec<Duration>, run: &dyn Fn()| {
        let started = std::time::Instant::now();
        run();
        turns.push(started.elapsed());
    };
    let started = std::time::Instant::now();
    for preset in ["strict", "recommended"].iter().cycle().take(10) {
        // Not a turn of the check: these windows draw the canvas into a picture on every change.
        ui.invoke_pick((*preset).into());
        while ui.get_checking() {
            timed(&mut turns, &|| mock_elapsed_time(Duration::from_millis(8)));
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(ui.get_groups().row_count() > 0);
    }
    let total = started.elapsed() / 10;
    let layers = scene.app.borrow().document.graph().nodes().count();
    turns.sort();
    println!(
        "a check of {layers} layers: {total:.0?} with the canvas picture, {} turns in ten, the longest {:.1?}",
        turns.len(),
        &turns[turns.len().saturating_sub(12)..],
    );
}

fn the_zoom_menu_tells_the_comments_preference() {
    let scene = open("comments");
    let sh = scene.window.global::<pairdraw_desktop::SH>();
    for shown in [false, true] {
        let workspace = scene.shell.borrow().workspace.clone();
        workspace
            .borrow_mut()
            .set_preference(&["comments", "showOnCanvas"], json!(shown));
        for tool in ["COMMENT", "SELECT"] {
            scene.shell.borrow_mut().choose_tool(tool);
            scene.shell.borrow().refresh_sh_zoom();
            assert_eq!(sh.get_show_comments(), shown, "with {tool}");
        }
    }
}

/// Slint keeps its window system on the thread that made it, so the cases share one test.
#[test]
fn every_case() {
    let cases: [(&str, fn()); 14] = [
        (
            "opentype_features_and_styles_of_a_text",
            opentype_features_and_styles_of_a_text,
        ),
        ("the_font_list_by_keyboard", the_font_list_by_keyboard),
        (
            "a_missing_font_is_told_and_replaced",
            a_missing_font_is_told_and_replaced,
        ),
        (
            "sticky_shape_and_connector_controls",
            sticky_shape_and_connector_controls,
        ),
        (
            "export_scales_and_mixed_settings",
            export_scales_and_mixed_settings,
        ),
        (
            "the_code_panel_shows_code_in_four_forms",
            the_code_panel_shows_code_in_four_forms,
        ),
        (
            "the_design_memory_is_edited_and_learned",
            the_design_memory_is_edited_and_learned,
        ),
        (
            "the_design_check_marks_fixes_and_turns_off_rules",
            the_design_check_marks_fixes_and_turns_off_rules,
        ),
        (
            "a_long_list_lies_over_its_field_and_scrolls",
            a_long_list_lies_over_its_field_and_scrolls,
        ),
        (
            "code_folds_and_shows_what_the_check_found",
            code_folds_and_shows_what_the_check_found,
        ),
        (
            "a_shape_edits_the_typography_of_its_label",
            a_shape_edits_the_typography_of_its_label,
        ),
        (
            "the_design_check_runs_beside_the_window",
            the_design_check_runs_beside_the_window,
        ),
        ("time_a_check_of_5000_layers", time_a_check_of_5000_layers),
        (
            "the_zoom_menu_tells_the_comments_preference",
            the_zoom_menu_tells_the_comments_preference,
        ),
    ];
    let failed: Vec<&str> = cases
        .iter()
        .filter(|(_, case)| std::panic::catch_unwind(case).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed: {failed:?}");
}
