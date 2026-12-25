//! The component controls of the Design panel, driven by pointer and key events on Slint's
//! testing backend: instance properties and slots, a component's properties, variants, slots
//! and behaviour, links to properties and variables, override marks and annotations. Also what the
//! panel does around them: its header, the spacing fields and the alignment menu.

#[path = "../src/u14_scene.rs"]
mod u14_scene;

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, Comp, ContextMenuUi, ContextRowData, Frame, MainWindow, Panels, Vars, headless_app,
    headless_shell, headless_window, open_headless_session,
};
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::read_behaviour;
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::{ComponentPropertyDefinition, Field, JsString, Record, SceneNode};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};
use u14_scene::{Ids, Scene};

const LEFT: PointerEventButton = PointerEventButton::Left;

// -- the pointer and the keys ---------------------------------------------------------------------

/// Lets time pass in short steps, as the event loop sees it.
fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
}

fn window() -> std::rc::Rc<MainWindow> {
    headless_window().expect("window")
}

fn send(event: WindowEvent) {
    window().window().dispatch_event(event);
    wait(10);
}

fn move_to(x: f32, y: f32) {
    send(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn press(x: f32, y: f32, button: PointerEventButton) {
    move_to(x, y);
    send(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button,
    });
}

fn release(x: f32, y: f32, button: PointerEventButton) {
    send(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button,
    });
}

fn click_at((x, y): (f32, f32)) {
    press(x, y, LEFT);
    release(x, y, LEFT);
    wait(50);
}

fn key(key: impl Into<slint::SharedString>) {
    let text = key.into();
    send(WindowEvent::KeyPressed { text: text.clone() });
    send(WindowEvent::KeyReleased { text });
}

fn type_text(text: &str) {
    for letter in text.chars() {
        key(letter);
    }
}

/// Selects a field's whole text.
fn select_all() {
    let command = Key::Control;
    send(WindowEvent::KeyPressed {
        text: command.into(),
    });
    key("a");
    send(WindowEvent::KeyReleased {
        text: command.into(),
    });
}

// -- the controls on screen -----------------------------------------------------------------------

type Bounds = (f32, f32, f32, f32);

/// The boxes of the controls with this label, not of plain text: left, top, width, height.
fn boxes(label: &str) -> Vec<Bounds> {
    found(label, |role| {
        !matches!(
            role,
            None | Some(AccessibleRole::None | AccessibleRole::Text)
        )
    })
}

fn found(label: &str, wanted: fn(Option<AccessibleRole>) -> bool) -> Vec<Bounds> {
    let window = window();
    ElementHandle::find_by_accessible_label(&*window, label)
        .filter(|element| wanted(element.accessible_role()))
        .map(|found| {
            let (at, size) = (found.absolute_position(), found.size());
            (at.x, at.y, size.width, size.height)
        })
        .filter(|found| found.2 > 0.0 && found.3 > 0.0)
        .collect()
}

fn middle((x, y, width, height): Bounds) -> (f32, f32) {
    (x + width / 2.0, y + height / 2.0)
}

fn shows(label: &str) -> bool {
    !found(label, |_| true).is_empty()
}

/// What the panel shows, for the message of a failed step.
fn state() -> String {
    let window = window();
    let comp = window.global::<Comp>();
    let labels = |rows: slint::ModelRc<pairdraw_desktop::CompRow>| -> Vec<String> {
        rows.iter().map(|row| row.label.to_string()).collect()
    };
    format!(
        "selected {:?}; menu {}, picker {}, form {} {:?} {:?}; instance {:?}, properties {:?}, scroll {}",
        selected()
            .iter()
            .map(|id| node(id).name.value().map(JsString::spelled))
            .collect::<Vec<_>>(),
        comp.get_menu_open(),
        comp.get_picker_open(),
        comp.get_form_open(),
        comp.get_form_title(),
        labels(comp.get_form_rows()),
        labels(comp.get_instance_rows()),
        labels(comp.get_property_rows()),
        window.global::<Panels>().get_design_scroll(),
    )
}

/// Scrolls the Design panel until control `index` with this label shows.
fn reach_nth(label: &str, index: usize) -> Bounds {
    let window = window();
    let panels = window.global::<Panels>();
    let on_screen = |found: &Bounds| found.1 > 126.0 && found.1 < 640.0;
    if let Some(found) = boxes(label).get(index).filter(|found| on_screen(found)) {
        return *found;
    }
    for page in 0_u8..80 {
        panels.set_design_scroll(-40.0 * f32::from(page));
        wait(10);
        if let Some(found) = boxes(label).get(index).filter(|found| on_screen(found)) {
            return *found;
        }
    }
    panic!(
        "no control {index} labelled {label:?} in the panel: {}",
        state()
    );
}

fn reach(label: &str) -> Bounds {
    reach_nth(label, 0)
}

/// Clicks a control of the panel.
fn click(label: &str) {
    click_at(middle(reach(label)));
}

/// Clicks a control of what is open over the panel: the last one with this label.
fn choose(label: &str) {
    let found = boxes(label);
    let last = found
        .last()
        .unwrap_or_else(|| panic!("nothing open has {label:?}: {}", state()));
    click_at(middle(*last));
}

/// Shows a part of the properties that stands behind the "..." menu.
fn show_part(id: &str) {
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().toggle_part(id);
    wait(50);
}

/// Chooses from the "..." menu at the head of the properties.
fn choose_more(label: &str) {
    click_at(middle(boxes("More actions")[0]));
    wait(50);
    choose(label);
    wait(50);
}

/// Replaces what a field holds, and commits it with Enter.
fn fill(label: &str, text: &str) {
    choose(label);
    select_all();
    type_text(text);
    key(Key::Return);
    wait(50);
}

/// Drags from one point to another, as a hand does.
fn drag(from: (f32, f32), to: (f32, f32)) {
    press(from.0, from.1, LEFT);
    for step in 1_u8..=8 {
        let part = f32::from(step) / 8.0;
        move_to(
            from.0 + (to.0 - from.0) * part,
            from.1 + (to.1 - from.1) * part,
        );
    }
    move_to(to.0 + 1.0, to.1);
    release(to.0 + 1.0, to.1, LEFT);
    wait(50);
}

// -- the document ---------------------------------------------------------------------------------

fn open(name: &str) {
    let dir = std::env::temp_dir().join(format!("pairdraw-u14-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join(format!("{name}.pen"));
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    open_headless_session(
        Some(&pen.to_string_lossy()),
        1280.0,
        800.0,
        ui_theme::theme::AppTheme::Dark,
        LocalStorage::memory(),
    )
    .expect("open");
    window().set_show_actions(true);
    wait(50);
}

fn with<T>(run: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    run(&mut app)
}

fn refresh() {
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().refresh_panels(true);
    wait(20);
}

fn select(ids: &Ids, name: &str) {
    let id = ids[name].clone();
    with(|app| {
        app.editor.set_selected_ids(vec![id]);
        app.dirty = true;
    });
    refresh();
}

/// Opens a document with the component scene and selects a layer of it.
fn components(name: &str, picked: &str) -> Ids {
    open(name);
    let ids = with(|app| Scene::components(app).map(|scene| scene.ids)).expect("scene");
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    select(&ids, picked);
    ids
}

/// The component scene with a slot on the card, and an instance of it selected.
fn slotted(name: &str, expose: bool, picked: &str) -> (Ids, JsString) {
    open(name);
    let (ids, slot) = with(|app| {
        let mut scene = Scene::components(app)?;
        let slot = scene.slot(expose)?;
        Ok::<_, String>((scene.ids, slot))
    })
    .expect("scene");
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    select(&ids, picked);
    (ids, slot)
}

fn behaviours(name: &str, picked: &str) -> Ids {
    open(name);
    let ids = with(|app| Scene::behaviours(app).map(|scene| scene.ids)).expect("scene");
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    select(&ids, picked);
    ids
}

fn node(id: &JsString) -> SceneNode {
    with(|app| app.document.graph().node(id).expect("node").clone())
}

fn js(text: &str) -> JsString {
    JsString::from(text)
}

fn property(id: &JsString, name: &str) -> String {
    with(|app| {
        app.editor
            .instance_component_property_value(app.document.graph(), id, &js(name))
            .expect("property")
            .unwrap_or_default()
            .spelled()
    })
}

fn definitions(id: &JsString) -> Vec<ComponentPropertyDefinition> {
    node(id)
        .component_property_definitions
        .value()
        .cloned()
        .unwrap_or_default()
}

fn names(id: &JsString) -> Vec<String> {
    definitions(id)
        .iter()
        .map(|definition| definition.name.spelled())
        .collect()
}

fn options(set: &JsString, property: &str) -> Vec<String> {
    with(|app| {
        app.editor
            .get_variant_options(app.document.graph(), set, &js(property))
            .iter()
            .map(JsString::spelled)
            .collect()
    })
}

fn selected() -> Vec<JsString> {
    with(|app| app.editor.state.selected_ids.clone())
}

fn children(id: &JsString) -> usize {
    node(id).child_ids.value().map_or(0, Vec::len)
}

/// How many steps undo has.
fn steps() -> usize {
    with(|app| {
        (0..)
            .take_while(|depth| app.editor.undo.peek_undo(f64::from(*depth)).is_some())
            .count()
    })
}

fn undo() {
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .dispatch("edit.undo");
    wait(20);
}

/// The last edit is one undo step, and undoing it brings `before` back.
fn one_step<T: PartialEq + std::fmt::Debug>(from: usize, before: &T, read: impl Fn() -> T) {
    assert_eq!(steps(), from + 1, "one undo step");
    undo();
    assert_eq!(&read(), before, "undo brings it back");
}

// -- 1. instance properties -----------------------------------------------------------------------

fn a_switch_turns_a_boolean_property() {
    let ids = components("switch", "Button copy");
    let copy = &ids["Button copy"];
    let from = steps();
    click("Show badge");
    assert_eq!(property(copy, "1:2"), "false");
    one_step(from, &"true".to_owned(), || property(copy, "1:2"));
}

fn typing_in_a_text_property_is_one_step() {
    let ids = components("text", "Button copy");
    let copy = &ids["Button copy"];
    let from = steps();
    click("Caption");
    select_all();
    type_text("Save");
    // The canvas follows while the field still has the focus.
    assert_eq!(property(copy, "1:1"), "Save");
    wait(400);
    one_step(from, &"Button".to_owned(), || property(copy, "1:1"));
}

fn a_swap_property_is_picked_by_searching() {
    let ids = components("swap", "Button copy");
    let copy = &ids["Button copy"];
    let star = property(copy, "1:3");
    let from = steps();
    click("Icon");
    let window = window();
    let comp = window.global::<Comp>();
    assert!(comp.get_picker_open());
    assert_eq!(comp.get_picker_title(), "Icon");
    type_text("heart");
    assert_eq!(comp.get_picker_items().row_count(), 1);
    key(Key::Return);
    wait(50);
    assert!(!comp.get_picker_open());
    assert_eq!(property(copy, "1:3"), ids["Icon Heart"].spelled());
    one_step(from, &star, || property(copy, "1:3"));
    // A search that finds nothing says so, and Escape closes the list.
    select(&ids, "Button copy");
    click("Icon");
    type_text("zzz");
    assert!(shows("No components found"));
    key(Key::Escape);
    wait(50);
    assert!(!comp.get_picker_open());
}

fn a_variant_is_chosen_from_a_list() {
    let ids = components("variant", "Chip copy");
    let copy = &ids["Chip copy"];
    let main = || with(|app| app.document.graph().instance_main_component(copy)).expect("main");
    let before = main();
    let from = steps();
    click("Type");
    choose("Secondary");
    assert_eq!(main(), ids["Type=Secondary, Size=Small"]);
    one_step(from, &before, main);
}

fn reset_all_changes_takes_every_override_back() {
    let ids = components("reset", "Button copy");
    let copy = &ids["Button copy"];
    let opacity = || node(copy).opacity.value().copied();
    click("Show badge");
    overridden(copy);
    click("Reset all changes");
    assert_eq!(opacity(), Some(1.0));
    // What a property is set to is no change of a layer, so it stays.
    assert_eq!(property(copy, "1:2"), "false");
}

/// Gives the instance an opacity of its own.
fn overridden(instance: &JsString) {
    with(|app| {
        let patch = scene_graph::types::decode_node_patch(r#"{"opacity":0.5}"#).expect("patch");
        app.editor
            .update_node_with_undo(app.document.graph_mut(), instance, &patch, js("Opacity"))
            .expect("opacity");
        app.dirty = true;
    });
    refresh();
}

// -- 2. exposed instances -------------------------------------------------------------------------

fn an_exposed_instance_shows_its_properties_on_the_outer_one() {
    let (ids, _) = slotted("exposed", true, "Card copy");
    let copy = &ids["Card copy"];
    let inner = with(|app| app.document.graph().exposed_instances(copy)).expect("exposed");
    assert_eq!(inner.len(), 1);
    let from = steps();
    click("Show badge");
    assert_eq!(property(&inner[0], "1:2"), "false");
    one_step(from, &"true".to_owned(), || property(&inner[0], "1:2"));
    // Its name folds its properties away.
    click("Action");
    assert!(!shows("Show badge"));
    click("Action");
    assert!(shows("Show badge"));
}

fn a_component_exposes_and_hides_its_nested_instances() {
    let ids = components("expose", "Card");
    let action = &ids["Action"];
    let exposed = || node(action).is_exposed_instance.value() == Some(&true);
    let from = steps();
    click("Create property…");
    choose("Nested instances…");
    let rows = boxes("Action");
    choose("Action");
    assert!(exposed(), "{rows:?} {}", state());
    assert_eq!(steps(), from + 1);
    key(Key::Escape);
    wait(20);
    assert!(!window().global::<Comp>().get_form_open());
    click("Stop exposing Action");
    assert!(!exposed());
    one_step(from + 1, &true, exposed);
}

// -- 3. slots -------------------------------------------------------------------------------------

fn slot_frame(instance: &JsString) -> JsString {
    with(|app| {
        let graph = app.document.graph();
        graph.instance_slot_frames(graph.node(instance).expect("instance"))[0].clone()
    })
}

fn a_slot_takes_instances_and_gives_them_back() {
    let (ids, _) = slotted("slot", false, "Card copy");
    let frame = slot_frame(&ids["Card copy"]);
    let from = steps();
    click("Add instances");
    let line = window().global::<Comp>().get_picker_items().row_data(0);
    assert_eq!(line.expect("line").label, "Preferred");
    type_text("star");
    key(Key::Return);
    wait(50);
    assert_eq!(children(&frame), 1);
    assert_eq!(steps(), from + 1, "one undo step");
    select(&ids, "Card copy");
    assert!(shows("Modified") && shows("1 item"));
    click("Content actions");
    choose("Delete contents");
    assert_eq!(children(&frame), 0);
    undo();
    select(&ids, "Card copy");
    assert_eq!(children(&frame), 1);
    click("Content actions");
    choose("Reset slot");
    assert_eq!(children(&frame), 0);
    assert!(shows("Default"));
}

fn a_slot_says_which_limits_it_breaks() {
    let (ids, slot) = slotted("limits", false, "Card copy");
    with(|app| {
        let mut scene = Scene {
            app,
            ids: ids.clone(),
        };
        let star = ids["Icon Star"].spelled();
        scene
            .update(
                "Card",
                &format!(
                    r#""componentPropertyDefinitions":[{{"id":"{}","name":"Content","type":"SLOT","defaultValue":"","preferredValues":["{star}"],
                    "slotSettings":{{"maxChildren":1,"allowPreferredValuesOnly":true,"displayEmptyByDefault":false,"stretchChildOnInsert":false}}}}]"#,
                    slot.spelled()
                ),
            )
            .expect("limits");
        let frame = {
            let graph = scene.app.document.graph();
            graph.instance_slot_frames(graph.node(&ids["Card copy"]).expect("instance"))[0].clone()
        };
        let App {
            document, editor, ..
        } = scene.app;
        for name in ["Icon Star", "Icon Heart"] {
            editor
                .add_instance_to_slot(document.graph_mut(), &frame, &ids[name])
                .expect("add");
        }
    });
    select(&ids, "Card copy");
    click("2 limits");
    assert!(shows("At most 1 layer") && shows("Preferred instances only"));
    assert!(shows("2 issues") && shows("1 layer is not preferred"));
    choose("Select layers");
    let picked = selected();
    assert_eq!(picked.len(), 1);
    assert_eq!(node(&picked[0]).name.value(), Some(&js("Icon Heart")));
}

fn a_component_sets_what_its_slot_takes() {
    let (ids, slot) = slotted("slot-settings", false, "Card");
    let card = &ids["Card"];
    let held = || definitions(card)[0].clone();
    let limits = || {
        let settings = held().slot_settings.value().cloned().expect("settings");
        (
            settings.min_children.value().copied(),
            settings.max_children.value().copied(),
        )
    };
    assert_eq!(held().id, slot);
    click("Slot settings");
    let from = steps();
    fill("Maximum layers", "5");
    assert_eq!(limits(), (Some(1.0), Some(5.0)));
    assert_eq!(steps(), from + 1);
    // An empty field takes the limit away.
    choose("Minimum layers");
    select_all();
    key(Key::Backspace);
    key(Key::Return);
    wait(50);
    assert_eq!(limits(), (None, Some(5.0)));
    undo();
    assert_eq!(limits(), (Some(1.0), Some(5.0)));
    choose("Preferred instances only");
    assert!(
        held()
            .slot_settings
            .value()
            .expect("settings")
            .allow_preferred_values_only
    );
    choose("Remove from preferred");
    assert_eq!(held().preferred_values.value().map(Vec::len), Some(1));
    choose("Add preferred instances");
    type_text("chip");
    assert!(shows("No components found"), "a variant is no choice here");
    key(Key::Escape);
    wait(20);
    choose("Add preferred instances");
    type_text("icon");
    key(Key::Return);
    wait(50);
    assert_eq!(held().preferred_values.value().map(Vec::len), Some(2));
    fill("Description", "Anything small");
    key(Key::Escape);
    wait(50);
    assert!(
        matches!(held().description, Field::Value(text) if text.spelled().starts_with("Anything small"))
    );
}

fn a_slot_is_made_renamed_and_removed() {
    let ids = components("slot-create", "Content");
    let card = &ids["Card"];
    let from = steps();
    click("Create slot");
    assert_eq!(definitions(card).len(), 1);
    assert_eq!(steps(), from + 1);
    fill("Slot name", "Body");
    assert_eq!(names(card), ["Body"]);
    click("Remove slot");
    assert!(definitions(card).is_empty());
}

// -- 4. variants ----------------------------------------------------------------------------------

fn a_set_gets_a_variant_property_and_new_values() {
    let ids = components("variants", "Chip");
    let set = &ids["Chip"];
    let from = steps();
    click("Create property…");
    choose("Variant");
    assert_eq!(names(set), ["Type", "Size", "Property 1"]);
    one_step(from, &vec!["Type".to_owned(), "Size".to_owned()], || {
        names(set)
    });
    click("Type· Primary, Secondary");
    fill("Name", "Kind");
    assert_eq!(names(set), ["Kind", "Size"]);
    let from = steps();
    fill("Kind: Primary", "Main");
    assert_eq!(options(set, "2:1"), ["Main", "Secondary"]);
    one_step(
        from,
        &vec!["Primary".to_owned(), "Secondary".to_owned()],
        || options(set, "2:1"),
    );
    choose("Add value");
    fill("Add value", "Ghost");
    assert_eq!(options(set, "2:1"), ["Primary", "Secondary", "Ghost"]);
    // A value no variant uses goes at once; a used one asks where its variants go.
    choose("Remove Ghost");
    assert_eq!(options(set, "2:1"), ["Primary", "Secondary"]);
    choose("Remove Secondary");
    assert!(shows("Move variants with Secondary to"));
    choose("Move variants with Secondary to");
    choose("Primary");
    assert!(
        shows("Duplicate variant values"),
        "both are small, so the move would make twins"
    );
    assert_eq!(options(set, "2:1"), ["Primary", "Secondary"]);
}

fn variant_values_reorder_by_drag() {
    let ids = components("value-drag", "Chip");
    let set = &ids["Chip"];
    click("Type· Primary, Secondary");
    let (first, second) = (boxes("Type: Primary")[0], boxes("Type: Secondary")[0]);
    let from = steps();
    let grip = first.0 - 14.0;
    drag((grip, middle(first).1), (grip, second.1 + second.3 - 2.0));
    assert_eq!(options(set, "2:1"), ["Secondary", "Primary"]);
    one_step(
        from,
        &vec!["Primary".to_owned(), "Secondary".to_owned()],
        || options(set, "2:1"),
    );
}

fn variants_that_share_their_values_are_named_and_selected() {
    let ids = components("conflict", "Chip");
    with(|app| {
        let mut scene = Scene {
            app,
            ids: ids.clone(),
        };
        scene.update(
            "Type=Primary, Size=Large",
            r#""componentPropertyValues":{"Type":"Primary","Size":"Small"}"#,
        )
    })
    .expect("twins");
    select(&ids, "Chip");
    click("Select");
    let picked = selected();
    assert_eq!(picked.len(), 2);
    assert!(picked.contains(&ids["Type=Primary, Size=Large"]));
}

fn a_variant_takes_a_value_typed_for_it() {
    let ids = components("variant-value", "Type=Primary, Size=Large");
    let variant = &ids["Type=Primary, Size=Large"];
    let value = || {
        let node = node(variant);
        let values = node.component_property_values.value().expect("values");
        values
            .0
            .iter()
            .find(|(name, _)| *name == js("Size"))
            .map(|(_, value)| value.spelled())
    };
    let from = steps();
    reach("Size");
    fill("Size", "Huge");
    assert_eq!(value().as_deref(), Some("Huge"));
    one_step(from, &Some("Large".to_owned()), value);
}

// -- 5. a component's properties ------------------------------------------------------------------

fn a_component_adds_edits_and_deletes_properties() {
    let ids = components("properties", "Button");
    let button = &ids["Button"];
    let default = |index: usize| definitions(button)[index].default_value.spelled();
    let from = steps();
    click("Create property…");
    choose("Text");
    assert_eq!(names(button), ["Caption", "Show badge", "Icon", "Text"]);
    assert_eq!(default(3), "Text");
    assert_eq!(steps(), from + 1);
    click("Caption· Button");
    fill("Name", "Label");
    fill("Default value", "Go");
    assert_eq!(names(button)[0], "Label");
    assert_eq!(default(0), "Go");
    assert!(shows("Label"), "the layer it decides is listed");
    choose("Delete property");
    assert_eq!(names(button), ["Show badge", "Icon", "Text"]);
    assert!(!window().global::<Comp>().get_form_open());
    click("Show badge· On");
    choose("Default value");
    assert_eq!(default(0), "false");
    key(Key::Escape);
    wait(20);
    assert!(
        !window().global::<Comp>().get_form_open(),
        "Escape works after the field that had the caret went away"
    );
    click("Icon· Icon Star");
    choose("Default value");
    choose("Icon Heart");
    assert_eq!(default(1), ids["Icon Heart"].spelled());
}

fn properties_reorder_by_drag() {
    let ids = components("property-drag", "Button");
    let button = &ids["Button"];
    let from = steps();
    reach("Icon· Icon Star");
    let (first, last) = (boxes("Caption· Button")[0], boxes("Icon· Icon Star")[0]);
    drag(middle(first), (middle(first).0, last.1 + last.3 - 2.0));
    assert_eq!(names(button), ["Show badge", "Icon", "Caption"]);
    one_step(
        from,
        &["Caption", "Show badge", "Icon"]
            .map(str::to_owned)
            .to_vec(),
        || names(button),
    );
}

// -- 6. links -------------------------------------------------------------------------------------

fn followed(id: &JsString) -> Vec<String> {
    node(id)
        .component_property_references
        .value()
        .into_iter()
        .flatten()
        .map(|reference| reference.property_id.spelled())
        .collect()
}

fn a_layer_follows_a_property_and_lets_go() {
    let ids = components("link", "Spare");
    let spare = &ids["Spare"];
    let from = steps();
    choose_more("Apply variable/property");
    choose("Caption");
    assert_eq!(followed(spare), ["1:1"]);
    assert_eq!(steps(), from + 1);
    assert!(shows("Content"));
    click("Go to property");
    assert_eq!(selected(), [ids["Button"].clone()]);
    select(&ids, "Spare");
    click("Detach property");
    assert!(followed(spare).is_empty());
    // It keeps the text it followed; a property made from the field takes the layer's name and text.
    choose_more("Apply variable/property");
    choose("Create property…");
    let made = definitions(&ids["Button"]).pop().expect("property");
    assert_eq!(made.name.spelled(), "Spare");
    assert_eq!(made.default_value.spelled(), "Button");
    assert_eq!(followed(spare), [made.id.spelled()]);
}

/// A collection "Copy" with one mode and one variable in it.
fn add_variable(graph: &mut Graph, id: &str, name: &str, type_: VarType, value: VarValue) {
    graph
        .add_collection(Collection {
            id: js("copy"),
            name: js("Copy"),
            modes: vec![Mode {
                mode_id: js("one"),
                name: js("Mode 1"),
                condition: Field::Absent,
                sort_position: Field::Absent,
            }],
            default_mode_id: js("one"),
            variable_ids: Vec::new(),
            deleted: Field::Absent,
            rest: Vec::new(),
        })
        .expect("collection");
    graph
        .add_variable(Variable {
            id: js(id),
            name: js(name),
            type_,
            collection_id: js("copy"),
            values_by_mode: Record(vec![(js("one"), value)]),
            description: js(""),
            hidden_from_publishing: false,
            deleted: Field::Absent,
            rest: Vec::new(),
        })
        .expect("variable");
}

fn a_text_follows_a_variable_outside_a_component() {
    open("variable");
    let (text, variable) = with(|app| {
        let page = app.page_id.clone();
        let patch = scene_graph::types::decode_node_patch(
            r#"{"name":"Title","x":300,"y":200,"width":120,"height":20,"text":"Hello"}"#,
        )
        .expect("patch");
        let graph = app.document.graph_mut();
        let text = graph.create_node("TEXT", &page, &patch).expect("text");
        add_variable(
            graph,
            "greeting-id",
            "greeting",
            VarType::String,
            VarValue::Str(js("Hi there")),
        );
        app.editor.set_selected_ids(vec![text.clone()]);
        (text, js("greeting-id"))
    });
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    refresh();
    let shown = || {
        node(&text)
            .text
            .value()
            .cloned()
            .unwrap_or_default()
            .spelled()
    };
    let from = steps();
    choose_more("Apply variable to text content");
    choose("greeting");
    assert_eq!(shown(), "Hi there");
    let bound = node(&text).bound_variables.value().cloned().expect("bound");
    assert!(bound.0.iter().any(|(_, id)| *id == variable));
    one_step(from, &"Hello".to_owned(), shown);
}

// -- 7. overrides ---------------------------------------------------------------------------------

fn a_marked_field_gives_its_own_value_back() {
    let ids = components("marks", "Button copy");
    let copy = &ids["Button copy"];
    let opacity = || node(copy).opacity.value().copied();
    assert!(!shows("Reset override"));
    overridden(copy);
    reach("Reset override");
    assert_eq!(boxes("Reset override").len(), 1, "only the opacity differs");
    let from = steps();
    click("Reset override");
    assert_eq!(opacity(), Some(1.0));
    one_step(from, &Some(0.5), opacity);
}

// -- 8. behaviours --------------------------------------------------------------------------------

fn behaviour(id: &JsString) -> String {
    read_behaviour(&node(id))
        .map(|value| js_value::to_marker_json(&value))
        .unwrap_or_default()
}

fn a_switch_binds_the_variants_that_mean_on_and_off() {
    let ids = behaviours("switch-behaviour", "Switch");
    let set = &ids["Switch"];
    let from = steps();
    click("Add behaviour");
    type_text("toggles between");
    key(Key::Return);
    wait(50);
    assert!(behaviour(set).contains(r#""kind":"switch""#));
    assert_eq!(steps(), from + 1);
    assert!(shows("Still needed: Checked."));
    click("Checked");
    choose("State");
    assert!(shows("Ready"));
    let held = behaviour(set);
    assert!(
        held.contains(r#""on":"On""#) && held.contains(r#""off":"Off""#),
        "{held}"
    );
    click("Checked: On");
    choose("Off");
    assert!(behaviour(set).contains(r#""on":"Off""#));
    click("Remove behaviour");
    assert_eq!(behaviour(set), "");
}

fn a_button_draws_its_states_with_variants() {
    let ids = behaviours("button-behaviour", "Button");
    let set = &ids["Button"];
    click("Add behaviour");
    choose("Button");
    click("States");
    choose("Interaction");
    let held = behaviour(set);
    assert!(held.contains(r#""hover":"Hover""#), "{held}");
    click("Hover state");
    choose("None");
    assert!(!behaviour(set).contains(r#""hover""#));
}

fn a_slider_has_a_range_and_makes_its_slots() {
    let ids = behaviours("slider-behaviour", "Switch");
    let set = &ids["Switch"];
    click("Add behaviour");
    type_text("drags");
    key(Key::Return);
    wait(50);
    reach("Max");
    fill("Max", "20");
    assert!(behaviour(set).contains(r#""max":20"#), "{}", behaviour(set));
    let from = steps();
    // A range that ends before it starts is refused.
    fill("Min", "50");
    assert!(behaviour(set).contains(r#""min":0"#));
    assert_eq!(steps(), from);
    click("Add Track slot");
    assert!(behaviour(set).contains(r#""track""#));
}

// -- 9. annotations -------------------------------------------------------------------------------

fn an_annotation_keeps_its_category_when_its_text_changes() {
    let ids = components("annotation", "Badge");
    let badge = &ids["Badge"];
    let note = || {
        node(badge)
            .annotations
            .value()
            .and_then(|notes| notes.first().cloned())
    };
    with(|app| {
        app.document.graph_mut().annotation_categories.insert(
            js("dev"),
            js_value::from_marker_json(r#"{"id":"dev","label":"Development"}"#).expect("category"),
        );
    });
    refresh();
    show_part("annotations");
    let from = steps();
    click("Category");
    choose("Development");
    assert_eq!(note().and_then(|note| note.category_id), Some(js("dev")));
    assert_eq!(steps(), from + 1);
    click("Annotation");
    type_text("Round");
    // A press on another control commits it.
    click("Remove annotation");
    assert!(note().is_none());
    undo();
    let held = note().expect("note");
    assert_eq!(held.label_markdown.spelled(), "Round");
    assert_eq!(held.category_id, Some(js("dev")));
}

fn a_description_is_kept_when_another_control_is_pressed() {
    let ids = components("description", "Card");
    let held = || {
        let text = node(&ids["Card"]).symbol_description.value().cloned();
        text.map(|text| text.spelled()).unwrap_or_default()
    };
    show_part("description");
    let from = steps();
    click("Description");
    type_text("Holds a story");
    click("Documentation link");
    assert_eq!(held(), "Holds a story");
    one_step(from, &String::new(), held);
}

// -- 10. long names -------------------------------------------------------------------------------

fn long_names_stay_inside_the_panel() {
    let ids = components("long", "Button");
    let long = "A property name that goes on and on and on, far past the edge of the panel";
    with(|app| {
        let App {
            document, editor, ..
        } = app;
        editor
            .rename_component_property(document.graph_mut(), &ids["Button"], &js("1:1"), &js(long))
            .expect("rename");
        app.dirty = true;
    });
    refresh();
    let row = reach(&format!("{long}· Button"));
    assert!(row.0 >= 1000.0 && row.0 + row.2 <= 1264.0, "{row:?}");
    select(&ids, "Button copy");
    let field = reach(long);
    assert!(field.0 + field.2 <= 1254.0, "{field:?}");
}

// -- 11. the header, the spacing fields and the alignment menu -------------------------------------

/// A new document with these layers on its page, the first one selected in the Design panel.
fn page_with(name: &str, layers: &[(&str, &str)]) -> Vec<JsString> {
    open(name);
    let ids = with(|app| {
        let page = app.page_id.clone();
        let made: Vec<JsString> = layers
            .iter()
            .map(|(kind, fields)| {
                let patch = scene_graph::types::decode_node_patch(fields).expect("patch");
                let graph = app.document.graph_mut();
                graph.create_node(kind, &page, &patch).expect("layer")
            })
            .collect();
        app.editor.set_selected_ids(vec![made[0].clone()]);
        app.dirty = true;
        made
    });
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    refresh();
    ids
}

/// The layer whose padding and gaps the canvas shows.
fn spacing_shown() -> Option<JsString> {
    with(|app| app.editor.view.layout_spacing_node_id.clone())
}

fn point_at(label: &str) {
    let (x, y) = middle(reach(label));
    move_to(x, y);
    wait(20);
}

fn a_spacing_field_shows_its_spacing_on_the_canvas() {
    let ids = page_with(
        "spacing",
        &[(
            "FRAME",
            r#"{"name":"Stack","x":300,"y":200,"width":200,"height":200,"layoutMode":"VERTICAL","itemSpacing":10,"paddingTop":8,"paddingBottom":8,"paddingLeft":12,"paddingRight":12}"#,
        )],
    );
    let pixels = || with(|app| app.render_panes_rgba(1.0, true).expect("raster").0);
    let shown = Some(ids[0].clone());
    reach("Left padding");
    let away = || {
        move_to(700.0, 500.0);
        wait(20);
    };
    away();
    assert_eq!(spacing_shown(), None);
    let plain = pixels();
    point_at("Left padding");
    assert_eq!(spacing_shown(), shown);
    assert!(pixels() != plain, "the canvas draws the bands");
    point_at("Vertical gap");
    assert_eq!(spacing_shown(), shown, "from one field to the next");
    away();
    assert_eq!(spacing_shown(), None);
    assert!(pixels() == plain, "the bands go");

    // The caret in a field shows them too; leaving with the pointer hides them.
    click("Top padding");
    assert_eq!(spacing_shown(), shown);
    away();
    assert_eq!(spacing_shown(), None);
    key(Key::Escape);
    window()
        .global::<Panels>()
        .invoke_spacing_focused("pad-v".into(), true);
    assert_eq!(spacing_shown(), shown);
    window()
        .global::<Panels>()
        .invoke_spacing_focused("pad-v".into(), false);
    assert_eq!(spacing_shown(), None);

    // The fields can go while the pointer is on them.
    point_at("Left padding");
    window().global::<Frame>().invoke_choose_mode("code".into());
    wait(20);
    assert_eq!(spacing_shown(), None);
    window()
        .global::<Frame>()
        .invoke_choose_mode("design".into());
    wait(20);
    away();
    point_at("Left padding");
    assert_eq!(spacing_shown(), shown);
    with(|app| {
        let patch = scene_graph::types::decode_node_patch(r#"{"layoutMode":"NONE"}"#);
        let graph = app.document.graph_mut();
        graph
            .update_node(&ids[0], patch.expect("patch"))
            .expect("update");
    });
    refresh();
    assert_eq!(spacing_shown(), None);
}

/// Double-clicks the layer's name at the top of the panel.
fn open_heading(name: &str) {
    let at = found(name, |role| role == Some(AccessibleRole::Text))
        .into_iter()
        .map(middle)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or_else(|| panic!("no heading {name:?}: {}", state()));
    for _ in 0..2 {
        press(at.0, at.1, LEFT);
        release(at.0, at.1, LEFT);
    }
    wait(50);
}

fn a_double_click_on_the_heading_renames_the_layer() {
    let ids = components("heading", "Spare");
    let name = |layer: &str| node(&ids[layer]).name.value().expect("name").spelled();
    let from = steps();
    open_heading("Spare");
    assert_eq!(boxes("Layer name").len(), 1, "the name is a field");
    // The whole name is selected, so typing replaces it.
    type_text("Extra");
    assert_eq!(name("Spare"), "Spare", "not before it is done");
    key(Key::Return);
    wait(50);
    assert_eq!(name("Spare"), "Extra");
    assert!(boxes("Layer name").is_empty());
    one_step(from, &"Spare".to_owned(), || name("Spare"));

    open_heading("Spare");
    type_text("Dropped");
    key(Key::Escape);
    wait(50);
    assert_eq!(name("Spare"), "Spare", "Escape keeps the name");
    assert!(boxes("Layer name").is_empty());

    // Another field, and another selection, keep what was typed.
    show_part("place");
    open_heading("Spare");
    type_text("Kept");
    click("X Axis");
    assert_eq!(name("Spare"), "Kept");
    key(Key::Escape);
    open_heading("Kept");
    type_text("Moved on");
    select(&ids, "Button");
    wait(50);
    assert_eq!(name("Spare"), "Moved on");
    assert_eq!(name("Button"), "Button");
    assert!(boxes("Layer name").is_empty());
}

fn listed(rows: &slint::ModelRc<ContextRowData>) -> Vec<(String, bool)> {
    rows.iter()
        .filter(|row| !row.separator)
        .map(|row| (row.label.to_string(), row.enabled))
        .collect()
}

fn the_alignment_menu_arranges_and_names_its_shortcuts() {
    let rect =
        |x: i32, y: i32| format!(r#"{{"name":"Box","x":{x},"y":{y},"width":40,"height":40}}"#);
    let (a, b, c) = (rect(300, 200), rect(310, 210), rect(320, 220));
    let ids = page_with(
        "align",
        &[
            ("RECTANGLE", a.as_str()),
            ("RECTANGLE", b.as_str()),
            ("RECTANGLE", c.as_str()),
        ],
    );
    with(|app| app.editor.set_selected_ids(ids.clone()));
    refresh();
    let window = window();
    let menu = window.global::<ContextMenuUi>();
    show_part("place");
    click_at(middle(reach_nth("More actions", 1)));
    assert!(menu.get_open());
    let names = [
        "Tidy up",
        "Distribute vertical spacing",
        "Distribute horizontal spacing",
        "Pack horizontal",
        "Pack vertical",
        "Auto arrange",
    ];
    assert_eq!(
        listed(&menu.get_rows()),
        names.map(|name| (name.to_owned(), true))
    );
    let hints: Vec<String> = menu
        .get_rows()
        .iter()
        .map(|row| row.shortcut.to_string())
        .filter(|shortcut| !shortcut.is_empty())
        .collect();
    let expected = if cfg!(target_os = "macos") {
        ["⌃⌥T", "⌃⌥V", "⌃⌥H"]
    } else {
        ["Ctrl+Alt+T", "Ctrl+Alt+V", "Ctrl+Alt+H"]
    };
    assert_eq!(hints, expected);
    choose("Auto arrange");
    let arrange = [
        "Spread apart",
        "Spread and compact",
        "Pack into rows",
        "Flow, top to bottom",
        "Flow, left to right",
        "Tree, top to bottom",
        "Tree, left to right",
        "Radial map",
        "Network",
    ];
    assert_eq!(
        listed(&menu.get_sub_rows()),
        arrange.map(|name| (name.to_owned(), true))
    );
    let places = || {
        ids.iter()
            .map(|id| (node(id).x.value().copied(), node(id).y.value().copied()))
            .collect::<Vec<_>>()
    };
    let (from, before) = (steps(), places());
    choose("Pack into rows");
    assert!(!menu.get_open());
    assert_ne!(places(), before);
    one_step(from, &before, places);

    // A press beside the menu only closes it.
    with(|app| app.editor.set_selected_ids(ids.clone()));
    refresh();
    click_at(middle(reach_nth("More actions", 1)));
    click_at((900.0, 600.0));
    assert!(!menu.get_open());
    assert_eq!(selected(), ids);
}

fn a_replaced_layer_gives_its_place_back() {
    let ids = components("restore", "Button copy");
    let copy = &ids["Button copy"];
    let kinds = || {
        let children = node(copy).child_ids.value().cloned().expect("children");
        children
            .iter()
            .map(|id| node(id).type_.value().expect("type").as_str().to_owned())
            .collect::<Vec<_>>()
    };
    let before = kinds();
    let label = node(copy).child_ids.value().expect("children")[1].clone();
    with(|app| app.editor.set_selected_ids(vec![label.clone()]));
    refresh();
    assert!(!shows("Restore component layer"), "the component's own");
    with(|app| {
        let page = app.page_id.clone();
        let patch = scene_graph::types::decode_node_patch(
            r#"{"name":"Mine","x":900,"y":400,"width":20,"height":20}"#,
        );
        let App {
            document, editor, ..
        } = app;
        let graph = document.graph_mut();
        let mine = graph
            .create_node("ELLIPSE", &page, &patch.expect("patch"))
            .expect("layer");
        let placed = editor
            .replace_instance_layers_with(graph, &[label], &[mine])
            .expect("replace");
        assert_eq!(placed.len(), 1);
    });
    refresh();
    let replaced = kinds();
    assert_ne!(replaced, before);
    let from = steps();
    choose_more("Restore component layer");
    assert_eq!(kinds(), before);
    assert_eq!(selected(), std::slice::from_ref(copy));
    one_step(from, &replaced, kinds);
}

fn the_header_swaps_an_instance() {
    let ids = components("swap-header", "Chip copy");
    let main = |id: &JsString| with(|app| app.document.graph().instance_main_component(id));
    let chip = &ids["Chip copy"];
    let before = main(chip);
    let from = steps();
    choose_more("Swap instance");
    let window = window();
    let comp = window.global::<Comp>();
    assert_eq!(comp.get_picker_title(), "Swap instance");
    type_text("heart");
    assert_eq!(comp.get_picker_items().row_count(), 1);
    key(Key::Return);
    wait(50);
    assert!(!comp.get_picker_open());
    assert_eq!(main(chip), Some(ids["Icon Heart"].clone()));
    one_step(from, &before, || main(chip));
}

fn a_right_click_on_the_eye_binds_the_visibility() {
    let ids = page_with(
        "visibility",
        &[(
            "RECTANGLE",
            r#"{"name":"Box","x":300,"y":200,"width":40,"height":40}"#,
        )],
    );
    with(|app| {
        add_variable(
            app.document.graph_mut(),
            "shown-id",
            "shown",
            VarType::Boolean,
            VarValue::Bool(false),
        );
    });
    refresh();
    let visible = || node(&ids[0]).visible.value().copied();
    let from = steps();
    show_part("look");
    let (x, y) = middle(reach("Toggle visibility"));
    press(x, y, PointerEventButton::Right);
    release(x, y, PointerEventButton::Right);
    wait(50);
    choose("shown");
    assert_eq!(visible(), Some(false), "it takes the variable's value");
    let bound = node(&ids[0]).bound_variables.value().cloned();
    let bound = bound.expect("bound").0;
    assert_eq!(bound, [(js("visible"), js("shown-id"))]);
    let rows = window().global::<Comp>().get_visible_rows();
    assert!(rows.iter().any(|row| row.label == "shown"));
    one_step(from, &Some(true), visible);
}

fn a_variable_mode_is_offered_when_there_is_a_choice() {
    let ids = page_with(
        "modes",
        &[
            (
                "RECTANGLE",
                r#"{"name":"Bound","x":300,"y":200,"width":40,"height":40}"#,
            ),
            (
                "RECTANGLE",
                r#"{"name":"Plain","x":400,"y":200,"width":40,"height":40}"#,
            ),
        ],
    );
    let (bound, plain) = (ids[0].clone(), ids[1].clone());
    let window = window();
    let vars = window.global::<Vars>();
    let choose_layers = |picked: &[JsString]| {
        with(|app| app.editor.set_selected_ids(picked.to_vec()));
        refresh();
        window.global::<Panels>().set_design_scroll(0.0);
        wait(20);
    };
    let offered = || window.global::<Panels>().get_has_mode_choices();
    let add_modes = |id: &str, name: &str, modes: &[&str]| {
        let modes: Vec<Mode> = modes
            .iter()
            .map(|mode| Mode {
                mode_id: js(&format!("{id}-{mode}")),
                name: js(mode),
                condition: Field::Absent,
                sort_position: Field::Absent,
            })
            .collect();
        with(|app| {
            app.document.graph_mut().add_collection(Collection {
                id: js(id),
                name: js(name),
                default_mode_id: modes[0].mode_id.clone(),
                modes,
                variable_ids: Vec::new(),
                deleted: Field::Absent,
                rest: Vec::new(),
            })
        })
        .expect("collection");
    };
    // One mode is no choice, for the page nor for a layer that uses the collection.
    let shown = VarValue::Bool(true);
    with(|app| {
        let graph = app.document.graph_mut();
        add_variable(graph, "shown-id", "shown", VarType::Boolean, shown.clone());
        let patch = scene_graph::types::decode_node_patch(
            r#"{"boundVariables":{"visible":"shown-id","opacity":"level-id"}}"#,
        );
        graph
            .update_node(&bound, patch.expect("patch"))
            .expect("bind");
    });
    choose_layers(&[]);
    assert!(!offered() && !shows("Apply variable mode"), "one mode");
    choose_layers(std::slice::from_ref(&bound));
    assert!(!offered() && !shows("Apply variable mode"), "one mode");

    add_modes("theme", "Theme", &["Light", "Dark"]);
    add_modes("brand", "Brand", &["Red", "Blue"]);
    with(|app| {
        app.document.graph_mut().add_variable(Variable {
            id: js("level-id"),
            name: js("level"),
            type_: VarType::Float,
            collection_id: js("theme"),
            values_by_mode: Record(vec![
                (js("theme-Light"), VarValue::Num(1.0)),
                (js("theme-Dark"), VarValue::Num(0.5)),
            ]),
            description: js(""),
            hidden_from_publishing: false,
            deleted: Field::Absent,
            rest: Vec::new(),
        })
    })
    .expect("variable");
    let menu = || -> Vec<String> {
        choose_more("Apply variable mode");
        let cols = vars.get_mode_menu_cols();
        cols.iter().map(|col| col.name.to_string()).collect()
    };
    // A layer is offered what it uses, and one that uses nothing is offered nothing.
    choose_layers(std::slice::from_ref(&plain));
    assert!(!offered() && !shows("Apply variable mode"), "not used");
    choose_layers(std::slice::from_ref(&bound));
    assert_eq!(menu(), ["Theme"]);
    vars.invoke_mode_menu_close();

    // The page is offered every collection with a choice, and takes the mode.
    choose_layers(&[]);
    assert_eq!(menu(), ["Theme", "Brand"]);
    vars.invoke_mode_menu_pick_col("theme".into());
    vars.invoke_mode_menu_pick_mode("theme-Dark".into());
    wait(50);
    let page = with(|app| app.page_id.clone());
    let modes = node(&page).variable_modes.value().cloned();
    let modes = modes.expect("modes").0;
    assert_eq!(modes, [(js("theme"), js("theme-Dark"))]);
}

/// Menlo comes with every Mac and not with the app.
#[cfg(target_os = "macos")]
fn an_installed_font_lists_the_weights_it_has() {
    pairdraw_desktop::install_system_fonts();
    let ids = page_with(
        "weights",
        &[(
            "TEXT",
            r#"{"name":"Code","x":300,"y":200,"width":120,"height":20,"text":"Hi","fontFamily":"Menlo","fontWeight":400}"#,
        )],
    );
    let from = steps();
    click("Font weight");
    let window = window();
    let items: Vec<String> = window
        .global::<Panels>()
        .get_menu_items()
        .iter()
        .map(Into::into)
        .collect();
    assert_eq!(items, ["Regular", "Bold"]);
    window.global::<Panels>().invoke_menu_pick(1);
    wait(50);
    let weight = || node(&ids[0]).font_weight.value().copied();
    assert_eq!(weight(), Some(700.0));
    one_step(from, &Some(400.0), weight);
}

/// One test, because Slint's testing backend belongs to one thread; each scenario opens its own
/// document, and all of them run so one failure does not hide the next.
#[test]
fn component_controls_answer_the_pointer_and_the_keys() {
    macro_rules! scenarios {
        ($($(#[$on:meta])? $name:ident),* $(,)?) => {
            [$($(#[$on])? (stringify!($name), $name as fn())),*]
        };
    }
    let scenarios = scenarios![
        a_switch_turns_a_boolean_property,
        typing_in_a_text_property_is_one_step,
        a_swap_property_is_picked_by_searching,
        a_variant_is_chosen_from_a_list,
        reset_all_changes_takes_every_override_back,
        an_exposed_instance_shows_its_properties_on_the_outer_one,
        a_component_exposes_and_hides_its_nested_instances,
        a_slot_takes_instances_and_gives_them_back,
        a_slot_says_which_limits_it_breaks,
        a_component_sets_what_its_slot_takes,
        a_slot_is_made_renamed_and_removed,
        a_set_gets_a_variant_property_and_new_values,
        variant_values_reorder_by_drag,
        variants_that_share_their_values_are_named_and_selected,
        a_variant_takes_a_value_typed_for_it,
        a_component_adds_edits_and_deletes_properties,
        properties_reorder_by_drag,
        a_layer_follows_a_property_and_lets_go,
        a_text_follows_a_variable_outside_a_component,
        a_marked_field_gives_its_own_value_back,
        a_switch_binds_the_variants_that_mean_on_and_off,
        a_button_draws_its_states_with_variants,
        a_slider_has_a_range_and_makes_its_slots,
        an_annotation_keeps_its_category_when_its_text_changes,
        a_description_is_kept_when_another_control_is_pressed,
        long_names_stay_inside_the_panel,
        a_spacing_field_shows_its_spacing_on_the_canvas,
        a_double_click_on_the_heading_renames_the_layer,
        the_alignment_menu_arranges_and_names_its_shortcuts,
        a_replaced_layer_gives_its_place_back,
        the_header_swaps_an_instance,
        a_right_click_on_the_eye_binds_the_visibility,
        a_variable_mode_is_offered_when_there_is_a_choice,
        // Last: from here on the app reads the fonts of the computer.
        #[cfg(target_os = "macos")]
        an_installed_font_lists_the_weights_it_has,
    ];
    let only = std::env::var("U14_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenarios
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, run)| std::panic::catch_unwind(run).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed: {failed:?}");
}
