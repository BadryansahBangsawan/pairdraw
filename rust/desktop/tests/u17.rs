//! Fonts, board layers, export settings, the code panel, the design memory and the design check,
//! used as a person does: with the pointer and the keys, and undone one step at a time.

#[path = "../src/u17_scene.rs"]
mod u17_scene;

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::{Boards, Code, DesignCheck, Fonts, MainWindow, Memory, Paint, Panels, U4};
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
    write(window, "menlo");
    assert_eq!(ui.get_rows().row_data(0).expect("a match").family, "Menlo");
    key(window, Key::Return);
    assert!(!ui.get_open());
    assert_eq!(family(&scene, &id), "Menlo");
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
    write(window, "menlo");
    key(window, Key::Return);
    let before = undo_steps(&scene);
    click(window, "Replace selected", Button);
    assert!(!ui.get_replacing());
    assert_eq!(family(&scene, &first), "Menlo");
    assert_eq!(family(&scene, &second), "Menlo");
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
    click(window, "Code", Tab);
    let text = || window.global::<Panels>().get_code_text().to_string();
    choose(window, "Source", Combobox, "HTML");
    assert!(text().contains("<div"), "{}", text());
    assert!(text().contains("<style"));
    assert!(code.get_lines() > 5);
    assert_eq!(code.get_numbers().row_data(0).expect("line").number, 1);
    let kinds: std::collections::BTreeSet<i32> = code.get_runs().iter().map(|r| r.kind).collect();
    assert!(kinds.len() > 3, "coloured: {kinds:?}");
    assert!(!code.get_components());
    choose(window, "Source", Combobox, "Vue");
    assert!(text().contains("<template>"));
    assert!(code.get_components());
    choose(window, &code.get_icons_label(), Combobox, "Lucide");
    assert_eq!(code.get_icons(), "Lucide");
    choose(window, "Source", Combobox, "Design JSX");
    assert!(text().contains("<Frame"), "{}", text());
    choose(window, "Source", Combobox, "React");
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
    click(window, "Remove 4", Button);
    assert_eq!(
        memory(&scene)["spacing"]["values"],
        json!([8.0, 16.0, 24.0])
    );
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
    choose(
        window,
        "Fonts: When an agent uses another value",
        Combobox,
        "Warn",
    );
    assert_eq!(memory(&scene)["fonts"]["enforce"], "warn");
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
    scene.card().expect("card");
    settle();
    settle();
    assert_eq!(
        ui.get_worst(),
        "error",
        "the tab tells it while it is closed"
    );
    window
        .global::<Panels>()
        .invoke_choose_properties_tab("lint".into());
    settle();
    let rules = || -> Vec<String> { ui.get_groups().iter().map(|g| g.rule.into()).collect() };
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

    // The filters, and the button that clears them.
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
        ui.get_groups()
            .iter()
            .find(|group| group.rule == "touch-target-size")
            .expect("small targets")
    };
    assert_eq!(group().count, 61);
    assert_eq!(group().issues.row_count(), 50);
    click(window, &group().more, Button);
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
    settle();
    assert_eq!(ui.get_empty(), "clean");
    click(window, "Document", Button);
    let row = group().issues.row_data(0).expect("issue");
    assert!(row.page.starts_with("On "), "{}", row.page);
    click(window, &row.name, Button);
    assert_eq!(scene.app.borrow().page_id, here);
}

/// Slint keeps its window system on the thread that made it, so the cases share one test.
#[test]
fn every_case() {
    let cases: [(&str, fn()); 8] = [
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
    ];
    let failed: Vec<&str> = cases
        .iter()
        .filter(|(_, case)| std::panic::catch_unwind(case).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed: {failed:?}");
}
