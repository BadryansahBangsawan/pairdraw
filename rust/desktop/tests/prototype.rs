//! Prototyping: the design panel's section through its own fields and lists, and play on the canvas
//! through pointer, wheel and key events, on a clock the test sets.

#[path = "../src/proto_shots.rs"]
mod proto_shots;

use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::{
    App, MainWindow, Panels, Proto, headless_app, headless_shell, headless_window,
};
use proto_shots::{Scene, create, fill, instant, node, react, update};
use scene_graph::types::{JsString, NodeField, NodePatch, Slot, encode_node_patch};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _, SharedString};

const LEFT: PointerEventButton = PointerEventButton::Left;

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn wait(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
}

fn with_app<T>(run: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    run(&mut app)
}

fn dispatch(id: &str) {
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow_mut().dispatch(id), "{id}");
    wait(20);
}

fn move_to((x, y): (f32, f32)) {
    window().window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn press((x, y): (f32, f32)) {
    move_to((x, y));
    window()
        .window()
        .dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, y),
            button: LEFT,
        });
}

fn release((x, y): (f32, f32)) {
    window()
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, y),
            button: LEFT,
        });
}

fn click(at: (f32, f32)) {
    press(at);
    release(at);
    wait(20);
}

fn key(key: impl Into<SharedString>) {
    let text: SharedString = key.into();
    let window = window();
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

fn chord(modifiers: &[Key], pressed: impl Into<SharedString>) {
    let window = window();
    for modifier in modifiers {
        let text = SharedString::from(*modifier);
        window
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text });
    }
    key(pressed);
    for modifier in modifiers {
        let text = SharedString::from(*modifier);
        window
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text });
    }
    wait(20);
}

/// A press outside the open list closes it.
fn close_list() {
    if window().global::<Panels>().get_menu_open() {
        click((900.0, 700.0));
    }
}

/// A new document with the scene of the TS shots, and the button selected.
fn new_scene() -> Scene {
    if window().global::<Proto>().get_previewing() {
        key(Key::Escape);
    }
    close_list();
    let shell = headless_shell().expect("shell");
    dispatch("new");
    proto_shots::show(&shell, "empty").expect("scene")
}

// -- The section --------------------------------------------------------------------------------

fn reactions_of(id: &JsString) -> Value {
    with_app(|app| {
        let node = app.graph().node(id).expect("layer");
        let list = node.prototype_reactions.value().cloned();
        let list = Slot::Value(list.unwrap_or_default());
        let encoded = encode_node_patch(&NodePatch(vec![NodeField::Prototypereactions(list)]));
        let value: Value = serde_json::from_str(&encoded).expect("json");
        value["prototypeReactions"].clone()
    })
}

/// The `nth` control with a name, scrolled to where a click reaches it.
fn control(role: AccessibleRole, name: &str, nth: usize) -> ElementHandle {
    let window = window();
    let panels = window.global::<Panels>();
    let find = || {
        ElementHandle::find_by_accessible_label(&*window, name)
            // The canvas keeps a field of one pixel for the text it edits.
            .filter(|element| element.accessible_role() == Some(role) && element.size().width > 1.0)
            .nth(nth)
    };
    // What the panel clips is not found: look below, then above.
    for by in [0.0, -250.0, -250.0, 750.0, 250.0] {
        // The content's top never goes below the panel's.
        panels.set_design_scroll((panels.get_design_scroll() + by).min(0.0));
        wait(50);
        let Some(element) = find() else { continue };
        let y = element.absolute_position().y;
        if (140.0..700.0).contains(&y) {
            return element;
        }
        panels.set_design_scroll((panels.get_design_scroll() - (y - 420.0)).min(0.0));
        wait(50);
        if let Some(element) = find() {
            return element;
        }
    }
    panic!("no {role:?} {name:?} {nth}")
}

fn middle(element: &ElementHandle) -> (f32, f32) {
    let (at, size) = (element.absolute_position(), element.size());
    (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn push(name: &str, nth: usize) {
    click(middle(&control(AccessibleRole::Button, name, nth)));
}

/// Opens a select, or the list behind the "..." of a heading, and returns what it offers.
fn offers(name: &str, nth: usize) -> Vec<String> {
    // The easings stand behind the "..." of Motion.
    let role = if name == "Easing" {
        AccessibleRole::Button
    } else {
        AccessibleRole::Combobox
    };
    click(middle(&control(role, name, nth)));
    let panels = window().global::<Panels>().get_menu_items();
    panels.iter().map(|item| item.to_string()).collect()
}

fn choose(name: &str, nth: usize, option: &str) {
    let offered = offers(name, nth);
    assert!(
        offered.iter().any(|item| item == option),
        "{name} offers {offered:?}, not {option}"
    );
    // A long list shows only what fits; the arrow keys bring the option into it.
    let window = window();
    let chosen = window.global::<Panels>().get_menu_current().max(0) as usize;
    let wanted = offered.iter().position(|item| item == option);
    let wanted = wanted.expect("option");
    for _ in chosen..wanted {
        key(Key::DownArrow);
    }
    for _ in wanted..chosen {
        key(Key::UpArrow);
    }
    let row = ElementHandle::find_by_accessible_label(&*window, option)
        .find(|element| element.accessible_role() == Some(AccessibleRole::ListItem))
        .expect("option");
    click(middle(&row));
}

/// Presses one of the words that stand side by side.
fn word(name: &str) {
    click(middle(&control(AccessibleRole::RadioButton, name, 0)));
}

fn write(name: &str, nth: usize, text: &str) {
    click(middle(&control(AccessibleRole::Spinbox, name, nth)));
    chord(&[Key::Control], "a");
    for letter in text.chars() {
        key(letter);
    }
    key(Key::Return);
    wait(20);
}

fn shown(name: &str, nth: usize) -> String {
    let (role, window) = (AccessibleRole::Combobox, window());
    ElementHandle::find_by_accessible_label(&*window, name)
        .filter(|element| element.accessible_role() == Some(role))
        .nth(nth)
        .and_then(|element| element.accessible_value())
        .map(|value| value.to_string())
        .unwrap_or_else(|| panic!("no select {name:?} {nth}"))
}

fn says(words: &str) -> bool {
    ElementHandle::find_by_accessible_label(&*window(), words)
        .next()
        .is_some()
}

/// One edit of the section: what it left on the layer, checked to be one undo step.
fn edit(id: &JsString, change: impl FnOnce()) -> Value {
    let before = reactions_of(id);
    change();
    let after = reactions_of(id);
    assert_ne!(before, after, "the edit changed nothing");
    dispatch("edit.undo");
    assert_eq!(reactions_of(id), before, "one undo takes the edit back");
    dispatch("edit.redo");
    assert_eq!(reactions_of(id), after, "redo puts it back");
    after[0]["actions"][0].clone()
}

fn easing_curve_and_spring_fields() {
    let scene = new_scene();
    let id = &scene.button;
    edit(id, || push("Add interaction", 0));
    edit(id, || choose("Destination", 0, "Detail"));
    let action = edit(id, || word("Smart"));
    assert_eq!(action["transition"]["type"], "SMART_ANIMATE");
    let offered = offers("Easing", 0);
    assert_eq!(offered.len(), 13, "{offered:?}");
    close_list();
    let action = edit(id, || choose("Easing", 0, "Custom bezier"));
    assert_eq!(action["transition"]["easing"], "CUSTOM_CUBIC_BEZIER");
    let action = edit(id, || write("X1", 0, "0.4"));
    assert_eq!(action["transition"]["easingCurve"]["x1"], json!(0.4));
    // A control point stays within the time of the curve, as the TS field's limits keep it.
    let action = edit(id, || write("X2", 0, "7"));
    assert_eq!(action["transition"]["easingCurve"]["x2"], json!(1));
    let action = edit(id, || choose("Easing", 0, "Custom spring"));
    assert_eq!(action["transition"]["easing"], "CUSTOM_SPRING");
    let action = edit(id, || write("Stiffness", 0, "220"));
    assert_eq!(
        action["transition"]["easingSpring"]["stiffness"],
        json!(220)
    );
}

fn set_variable_writes_every_kind() {
    let scene = new_scene();
    let id = &scene.button;
    edit(id, || push("Add interaction", 0));
    let action = edit(id, || choose("Action", 0, "Set variable"));
    assert_eq!(action["type"], "SET_VARIABLE");
    let action = edit(id, || choose("Variable", 0, "count"));
    assert_eq!(action["variableId"], "count");
    let action = edit(id, || write("Number", 0, "12"));
    assert_eq!(action["value"], json!({ "kind": "number", "value": 12 }));
    // Text is written as it is typed.
    edit(id, || choose("Variable", 0, "title"));
    let action = edit(id, || choose("Value", 0, "Text"));
    assert_eq!(action["value"], json!({ "kind": "string", "value": "" }));
    click(middle(&control(AccessibleRole::TextInput, "Text", 0)));
    for letter in "Hi!".chars() {
        key(letter);
    }
    // As in TS, each letter is a write and so an undo step of its own.
    let text = || reactions_of(id)[0]["actions"][0]["value"]["value"].clone();
    assert_eq!(text(), json!("Hi!"));
    for left in ["Hi", "H", ""] {
        dispatch("edit.undo");
        assert_eq!(text(), json!(left));
    }
    for back in ["H", "Hi", "Hi!"] {
        dispatch("edit.redo");
        assert_eq!(text(), json!(back));
    }
    dispatch("edit.undo");
    let field = control(AccessibleRole::TextInput, "Text", 0);
    assert_eq!(
        field.accessible_value().as_deref(),
        Some("Hi"),
        "the field follows the undo"
    );
    edit(id, || choose("Variable", 0, "open"));
    edit(id, || choose("Value", 0, "Boolean"));
    let before = reactions_of(id)[0]["actions"][0]["value"].clone();
    assert_eq!(before["kind"], "boolean");
    let other = if before["value"] == true {
        "False"
    } else {
        "True"
    };
    let action = edit(id, || choose("Boolean", 0, other));
    assert_eq!(action["value"]["value"], json!(before["value"] != true));
    edit(id, || choose("Variable", 0, "brand"));
    edit(id, || choose("Value", 0, "Colour"));
    let action = edit(id, || write("R", 0, "255"));
    assert_eq!(action["value"]["kind"], "color");
    assert_eq!(action["value"]["value"]["r"], json!(1));
    // An expression over the variable itself.
    edit(id, || choose("Variable", 0, "count"));
    let action = edit(id, || choose("Value", 0, "Expression"));
    assert_eq!(action["value"]["kind"], "expression");
    let action = edit(id, || choose("Operation", 0, "MULTIPLY"));
    assert_eq!(action["value"]["fn"], "MULTIPLY");
}

fn set_variable_mode_picks_collection_and_mode() {
    let scene = new_scene();
    let id = &scene.button;
    edit(id, || push("Add interaction", 0));
    edit(id, || choose("Action", 0, "Change mode"));
    let mut action = reactions_of(id)[0]["actions"][0].clone();
    if action["collectionId"] != "col" {
        action = edit(id, || choose("Collection", 0, "State"));
    }
    assert_eq!(action["collectionId"], "col");
    let action = edit(id, || choose("Mode", 0, "Dark"));
    assert_eq!(action["modeId"], "b");
}

fn conditions_are_added_and_removed() {
    let scene = new_scene();
    let id = &scene.button;
    edit(id, || push("Add interaction", 0));
    let action = edit(id, || choose("Action", 0, "Conditional"));
    let blocks = action["blocks"].as_array().expect("blocks").len();
    let action = edit(id, || choose("Destination", 0, "Detail"));
    assert_eq!(
        action["blocks"][0]["actions"][0]["nodeId"],
        json!(scene.detail.spelled())
    );
    let action = edit(id, || push("Add condition", 0));
    assert_eq!(action["blocks"].as_array().map(Vec::len), Some(blocks + 1));
    let action = edit(id, || push("Remove condition", 0));
    assert_eq!(action["blocks"].as_array().map(Vec::len), Some(blocks));
    // A nested block holds one Navigate, as in TS: its destination is all it offers.
    let whens = section_words().into_iter().filter(|word| word == "When");
    assert_eq!(whens.count(), 1);
    // The only interaction is taken off by the button at the foot of the panel.
    edit(id, || push("Remove link", 0));
}

fn hints_and_the_inherited_row() {
    let shell = headless_shell().expect("shell");
    new_scene();
    assert!(!says(NEEDS_CLIP));
    dispatch("new");
    proto_shots::show(&shell, "scroll-needs-clip").expect("clip");
    assert!(says(NEEDS_CLIP));
    choose("Overflow scrolling", 0, "No scrolling");
    assert!(!says(NEEDS_CLIP));
    dispatch("edit.undo");
    assert_eq!(shown("Overflow scrolling", 0), "Vertical");
    dispatch("new");
    proto_shots::show(&shell, "inherited").expect("inherited");
    let instance = with_app(|app| app.editor.state.selected_ids.clone());
    let row = window()
        .global::<Proto>()
        .get_rows()
        .iter()
        .find(|row| row.value == "component")
        .expect("the inherited row");
    push(&row.label, 0);
    let now = with_app(|app| app.editor.state.selected_ids.clone());
    assert_ne!(now, instance);
    let kind = with_app(|app| {
        app.graph()
            .node(&now[0])
            .and_then(|node| node.type_.value().map(|kind| kind.as_str()))
    });
    assert_eq!(kind, Some("COMPONENT"));
    // A page without frames has nowhere to go.
    dispatch("new");
    let lone = with_app(|app| {
        let id = create(
            app,
            "RECTANGLE",
            None,
            &json!({ "name": "Lone", "width": 40, "height": 40 }),
        )
        .expect("lone");
        app.editor.set_selected_ids(vec![id.clone()]);
        id
    });
    shell.borrow_mut().refresh_panels(true);
    shell.borrow().refresh_u4();
    push("Add interaction", 0);
    assert_eq!(reactions_of(&lone).as_array().map(Vec::len), Some(1));
    assert!(says(NO_FRAMES), "{:?}", section_words());
    assert!(!window().global::<Proto>().get_has_targets());
}

const NEEDS_CLIP: &str = "Turn on Clip content to scroll this frame in play.";
const NO_FRAMES: &str = "Add a frame to this page to link to.";

fn section_words() -> Vec<String> {
    let rows = window().global::<Proto>().get_rows();
    rows.iter().map(|row| row.label.to_string()).collect()
}

// -- Play ---------------------------------------------------------------------------------------

/// Opens the preview by its shortcut, at time 0 of the test's clock.
/// The editor's panels, dock and islands are away.
fn bare() -> bool {
    window().global::<pairdraw_desktop::Frame>().get_bare()
}

fn play() {
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().play_at(0.0);
    chord(&[Key::Control, Key::Alt], Key::Return);
    assert!(window().global::<Proto>().get_previewing(), "preview opens");
}

fn at(now: f64) {
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().play_at(now);
}

fn idle() -> bool {
    let shell = headless_shell().expect("shell");
    shell.borrow().play_wakes_in().is_none()
}

/// The frame shown and how many overlays are open.
fn stage() -> (JsString, usize) {
    with_app(|app| {
        let session = app.play().and_then(|play| play.session.clone());
        let session = session.expect("a playing frame");
        (
            session.overlays.last().cloned().unwrap_or(session.frame_id),
            session.overlays.len(),
        )
    })
}

fn shows(id: &JsString) -> bool {
    stage().0 == *id
}

/// A point of the document in the window.
fn point(x: f64, y: f64) -> (f32, f32) {
    let (x, y) = with_app(|app| app.viewport.canvas_to_screen(x, y));
    let window = window();
    (
        window.get_canvas_x() + x as f32,
        window.get_canvas_y() + y as f32,
    )
}

/// The middle of the button of the Home frame.
fn button() -> (f32, f32) {
    point(510.0, 402.0)
}

/// Somewhere on the Home frame that has no layer.
fn blank() -> (f32, f32) {
    point(420.0, 100.0)
}

/// Moves the pointer and lets the next frame see it.
fn hover(to: (f32, f32), now: f64) {
    move_to(to);
    at(now);
}

/// The colour of the canvas at a point of the document, in 8-bit channels.
fn colour(x: f64, y: f64) -> [u8; 3] {
    let (x, y) = with_app(|app| app.viewport.canvas_to_screen(x, y));
    let (pixels, width, _) = with_app(|app| app.render_canvas_rgba().expect("raster"));
    let index = (y.round() as usize * width as usize + x.round() as usize) * 4;
    [pixels[index], pixels[index + 1], pixels[index + 2]]
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3)
}

const WHITE: [u8; 3] = [255; 3];
const BLUE: [u8; 3] = [38, 102, 242];

fn the_stage_has_the_canvas_to_itself() {
    let scene = new_scene();
    let window = window();
    let before = with_app(|app| (app.viewport, app.editor.state.selected_ids.clone()));
    with_app(|app| {
        create(app, "RECTANGLE", None, &json!({ "name": "Beside", "x": 640, "y": 100, "width": 40, "height": 40, "fills": fill(1.0, 0.0, 0.0) }))
    })
    .expect("beside");
    play();
    assert!(
        shows(&scene.home),
        "play starts at the frame of the selection"
    );
    assert!(bare(), "the panels give way");
    let edge = || ElementHandle::find_by_accessible_label(&*window, "Resize sidebar").count();
    assert_eq!(edge(), 0, "and the sidebar's edge");
    let place = with_app(|app| app.viewport);
    let (_, top) = place.canvas_to_screen(400.0, 80.0);
    let (_, bottom) = place.canvas_to_screen(400.0, 460.0);
    assert!(
        (top - 78.0).abs() < 0.01 && (bottom - (place.height - 104.0)).abs() < 0.01,
        "the frame fits between the islands and the dock"
    );
    assert!(near(colour(510.0, 402.0), BLUE));
    assert!(near(colour(420.0, 100.0), WHITE));
    assert_ne!(colour(660.0, 120.0), [255, 0, 0], "only the frame shows");
    assert!(idle(), "a prototype that waits for a click runs nothing");
    // Reset and leaving, by the pill's buttons.
    assert!(says("Previewing"));
    let leave = if cfg!(target_os = "macos") {
        "Leave preview (⌥⌘Return)"
    } else {
        "Leave preview (Ctrl+Alt+Enter)"
    };
    for name in ["Reset", leave] {
        let element = ElementHandle::find_by_accessible_label(&*window, name)
            .find(|element| element.accessible_role() == Some(AccessibleRole::Button));
        click(middle(&element.unwrap_or_else(|| panic!("no {name}"))));
    }
    assert!(!window.global::<Proto>().get_previewing());
    let after = with_app(|app| (app.viewport, app.editor.state.selected_ids.clone()));
    assert_eq!(before, after, "the editor's place and selection come back");
    assert_eq!(edge(), 1);
}

fn clicks_navigate_open_go_back_and_close() {
    let scene = new_scene();
    let go = |id: &JsString, navigation: &str| node(Some(id), navigation, instant());
    with_app(|app| {
        react(
            app,
            &scene.button,
            &[("ON_CLICK", 0.0, vec![go(&scene.detail, "NAVIGATE")])],
        )?;
        react(
            app,
            &scene.detail,
            &[("ON_CLICK", 0.0, vec![json!({ "type": "BACK" })])],
        )
    })
    .expect("reactions");
    play();
    click(blank());
    assert!(shows(&scene.home));
    // A press that lifts elsewhere on the frame clicks what is under it, as the canvas is one element.
    click(button());
    assert!(shows(&scene.detail));
    click(point(800.0, 200.0));
    assert!(shows(&scene.home), "Back");
    click(button());
    headless_shell().expect("shell").borrow_mut().reset_play();
    assert!(shows(&scene.home), "Reset starts over");
    key(Key::Escape);
    assert!(
        !window().global::<Proto>().get_previewing(),
        "Escape leaves"
    );
    let selected = with_app(|app| app.editor.state.selected_ids.clone());
    assert_eq!(selected, std::slice::from_ref(&scene.button));

    with_app(|app| {
        react(
            app,
            &scene.button,
            &[("ON_CLICK", 0.0, vec![go(&scene.detail, "OVERLAY")])],
        )?;
        react(
            app,
            &scene.detail,
            &[("ON_CLICK", 0.0, vec![json!({ "type": "CLOSE" })])],
        )
    })
    .expect("overlay");
    play();
    click(button());
    assert_eq!(stage(), (scene.detail.clone(), 1));
    assert!(
        near(colour(800.0, 200.0), [153; 3]),
        "the stage dims: {:?}",
        colour(800.0, 200.0)
    );
    click(point(800.0, 200.0));
    assert_eq!(stage(), (scene.home.clone(), 0));
}

/// A component with two variants, one of each in the Home frame, whose first changes to its second.
fn variants(
    app: &mut App,
    scene: &Scene,
    trigger: &'static str,
    transition: Value,
) -> [JsString; 3] {
    let set = create(
        app,
        "COMPONENT_SET",
        None,
        &json!({ "name": "Switch", "x": 0, "y": 800, "width": 300, "height": 100 }),
    )
    .expect("set");
    let variant = |app: &mut App, name: &str, x: f64, colour: Value| {
        create(
            app,
            "COMPONENT",
            Some(&set),
            &json!({ "name": name, "x": x, "y": 0, "width": 100, "height": 60, "fills": colour }),
        )
        .expect("variant")
    };
    let off = variant(app, "State=Off", 0.0, fill(1.0, 0.0, 0.0));
    let on = variant(app, "State=On", 150.0, fill(0.0, 1.0, 0.0));
    react(
        app,
        &off,
        &[(trigger, 0.0, vec![node(Some(&on), "CHANGE_TO", transition)])],
    )
    .expect("react");
    let place = scene_graph::types::decode_node_patch(r#"{"x":60,"y":60}"#).expect("place");
    let instance = app
        .document
        .graph_mut()
        .create_instance(&off, &scene.home, &place)
        .expect("instance")
        .expect("instance");
    [off, on, instance]
}

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];

fn hover_and_press_undo_themselves() {
    for trigger in ["ON_HOVER", "ON_PRESS"] {
        let scene = new_scene();
        with_app(|app| {
            variants(app, &scene, trigger, instant());
            // The stage follows the pointer while a layer it shows has a pointer trigger.
            let back = vec![json!({ "type": "BACK" })];
            react(app, &scene.button, &[("MOUSE_ENTER", 0.0, back)]).expect("react");
        });
        play();
        let over = point(510.0, 170.0);
        assert!(near(colour(510.0, 170.0), RED), "{trigger}");
        hover(over, 20.0);
        if trigger == "ON_PRESS" {
            assert!(
                near(colour(510.0, 170.0), RED),
                "a press waits for the button"
            );
            press(over);
        }
        assert!(
            near(colour(510.0, 170.0), GREEN),
            "{trigger} changes the variant"
        );
        if trigger == "ON_PRESS" {
            release(over);
        } else {
            hover(blank(), 40.0);
        }
        assert!(near(colour(510.0, 170.0), RED), "{trigger} changes it back");
        at(60.0);
        assert!(idle());
    }
    // As in TS: with no pointer trigger left on the stage, only leaving the canvas ends the hover.
    let scene = new_scene();
    with_app(|app| variants(app, &scene, "ON_HOVER", instant()));
    play();
    hover(point(510.0, 170.0), 20.0);
    hover(blank(), 40.0);
    assert!(near(colour(510.0, 170.0), GREEN));
    move_to((100.0, 38.0));
    wait(20);
    assert!(near(colour(510.0, 170.0), RED));
}

/// The overlay takes the pointer's path over, so the button under it is watched on its own.
fn a_hover_overlay_closes_once_the_pointer_left() {
    let scene = new_scene();
    with_app(|app| {
        // The stage follows the pointer while the overlay shows, as a layer in it has a trigger.
        let corner = create(
            app,
            "RECTANGLE",
            Some(&scene.detail),
            &json!({ "name": "Corner", "x": 0, "y": 0, "width": 4, "height": 4 }),
        )?;
        let back = vec![json!({ "type": "BACK" })];
        react(app, &corner, &[("ON_PRESS", 0.0, back)])?;
        let over = node(Some(&scene.detail), "OVERLAY", instant());
        react(app, &scene.button, &[("ON_HOVER", 0.0, vec![over])])
    })
    .expect("hover");
    play();
    for off_canvas in [false, true] {
        hover(button(), 10.0);
        assert_eq!(stage(), (scene.detail.clone(), 1), "it opens");
        let (x, y) = button();
        hover((x + 3.0, y), 20.0);
        assert_eq!(
            stage().1,
            1,
            "it stays while the pointer is over the button"
        );
        if off_canvas {
            move_to((100.0, 38.0));
            wait(20);
        } else {
            hover(blank(), 30.0);
        }
        assert_eq!(stage(), (scene.home.clone(), 0), "it closes");
    }
}

fn enter_and_leave_wait_for_their_delay() {
    let scene = new_scene();
    let go = |id: &JsString| node(Some(id), "OVERLAY", instant());
    with_app(|app| {
        react(
            app,
            &scene.button,
            &[("MOUSE_ENTER", 0.2, vec![go(&scene.detail)])],
        )
    })
    .expect("enter");
    play();
    hover(button(), 10.0);
    assert!(shows(&scene.home));
    hover(blank(), 100.0);
    at(400.0);
    assert!(
        shows(&scene.home),
        "a pointer that left in time opens nothing"
    );
    hover(button(), 500.0);
    at(699.0);
    assert!(shows(&scene.home));
    at(700.0);
    assert!(shows(&scene.detail));
    key(Key::Escape);
    with_app(|app| {
        react(
            app,
            &scene.button,
            &[("MOUSE_LEAVE", 0.0, vec![go(&scene.detail)])],
        )
    })
    .expect("leave");
    play();
    hover(button(), 10.0);
    assert!(shows(&scene.home));
    // Off the canvas, over the island at its corner.
    move_to((100.0, 38.0));
    wait(20);
    assert!(shows(&scene.detail), "Mouse leave");
}

fn after_delay_runs_on_the_clock() {
    let scene = new_scene();
    let go = |id: &JsString| node(Some(id), "NAVIGATE", instant());
    with_app(|app| {
        react(
            app,
            &scene.home,
            &[("AFTER_TIMEOUT", 0.5, vec![go(&scene.detail)])],
        )
    })
    .expect("delay");
    play();
    let shell = headless_shell().expect("shell");
    let wakes = shell.borrow().play_wakes_in();
    assert_eq!(wakes, Some(500.0), "one timer, no frames");
    at(499.0);
    assert!(shows(&scene.home));
    at(500.0);
    assert!(shows(&scene.detail));
    assert!(idle());
    shell.borrow_mut().reset_play();
    assert!(shows(&scene.home));
    key(Key::Escape);
    assert_eq!(shell.borrow().play_wakes_in(), None, "closed, nothing runs");
    at(5000.0);
    assert!(!window().global::<Proto>().get_previewing());
}

fn a_dissolve_fades_the_frame_before() {
    let scene = new_scene();
    let slow = |easing: &str| json!({ "type": "DISSOLVE", "duration": 1, "easing": easing });
    with_app(|app| {
        update(app, &scene.detail, &json!({ "fills": fill(0.0, 0.0, 0.0) }))?;
        react(
            app,
            &scene.button,
            &[(
                "ON_CLICK",
                0.0,
                vec![node(Some(&scene.detail), "NAVIGATE", slow("LINEAR"))],
            )],
        )?;
        react(
            app,
            &scene.detail,
            &[(
                "AFTER_TIMEOUT",
                0.5,
                vec![node(Some(&scene.home), "NAVIGATE", instant())],
            )],
        )
    })
    .expect("dissolve");
    play();
    click(button());
    assert!(shows(&scene.detail));
    let middle = || colour(800.0, 120.0);
    assert!(
        near(middle(), WHITE),
        "it starts from the frame before: {:?}",
        middle()
    );
    at(500.0);
    assert!(near(middle(), [128; 3]), "half way: {:?}", middle());
    at(1000.0);
    assert!(
        near(middle(), [0; 3]),
        "and ends on the next: {:?}",
        middle()
    );
    // The next frame's delay counts from the end of the transition into it.
    at(1499.0);
    assert!(shows(&scene.detail));
    at(1500.0);
    assert!(shows(&scene.home));
    assert!(idle());
}

fn smart_animate_moves_matching_layers() {
    let scene = new_scene();
    with_app(|app| {
        create(app, "RECTANGLE", Some(&scene.detail), &json!({ "name": "Button", "x": 30, "y": 100, "width": 160, "height": 44, "fills": fill(0.15, 0.4, 0.95) }))?;
        let smart = json!({ "type": "SMART_ANIMATE", "duration": 1, "easing": "LINEAR" });
        react(app, &scene.button, &[("ON_CLICK", 0.0, vec![node(Some(&scene.detail), "NAVIGATE", smart)])])
    })
    .expect("smart");
    play();
    click(button());
    assert!(shows(&scene.detail));
    // The button goes from 300 to 100 below the frame's top, which is at 80.
    let button_at = |y: f64| near(colour(830.0, 80.0 + y + 22.0), BLUE);
    assert!(button_at(300.0) && !button_at(100.0), "start");
    at(500.0);
    assert!(button_at(200.0) && !button_at(300.0), "half way");
    at(1000.0);
    assert!(button_at(100.0) && !button_at(200.0), "end");
    assert!(idle());
    key(Key::Escape);
    let shell = headless_shell().expect("shell");
    shell
        .borrow()
        .workspace
        .borrow_mut()
        .set_preference(&["appearance", "animations"], json!("off"));
    play();
    click(button());
    assert!(button_at(100.0) && idle(), "without animations it cuts");
    shell
        .borrow()
        .workspace
        .borrow_mut()
        .set_preference(&["appearance", "animations"], json!("system"));
    key(Key::Escape);
    shell.borrow().set_less_motion(true);
    play();
    click(button());
    let cut = button_at(100.0) && idle();
    key(Key::Escape);
    shell.borrow().set_less_motion(false);
    play();
    click(button());
    assert!(cut, "it cuts where the system asks for less motion");
    assert!(button_at(300.0) && !idle(), "and moves where it does not");
}

fn change_to_eases_with_its_variant() {
    let scene = new_scene();
    let smart = json!({ "type": "SMART_ANIMATE", "duration": 1, "easing": "LINEAR" });
    with_app(|app| variants(app, &scene, "ON_CLICK", smart));
    play();
    click(point(510.0, 170.0));
    at(500.0);
    let half = colour(510.0, 170.0);
    assert!(near(half, [128, 128, 0]), "{half:?}");
    at(1000.0);
    assert!(near(colour(510.0, 170.0), GREEN));
    headless_shell().expect("shell").borrow_mut().reset_play();
    assert!(near(colour(510.0, 170.0), RED), "Reset puts the frame back");
}

/// A list of 600 in the 380 high Home frame, with a fixed bar, and a green end.
fn list(app: &mut App, scene: &Scene) -> JsString {
    update(app, &scene.home, &json!({ "overflowDirection": "NONE" })).expect("home");
    let list = create(app, "FRAME", Some(&scene.home), &json!({ "name": "List", "x": 0, "y": 0, "width": 220, "height": 280, "clipsContent": true, "overflowDirection": "VERTICAL", "fills": fill(1.0, 1.0, 1.0) }))
        .expect("list");
    create(app, "RECTANGLE", Some(&list), &json!({ "name": "Top", "x": 0, "y": 0, "width": 220, "height": 300, "fills": fill(1.0, 0.0, 0.0) })).expect("top");
    let end = create(app, "RECTANGLE", Some(&list), &json!({ "name": "End", "x": 0, "y": 300, "width": 220, "height": 300, "fills": fill(0.0, 1.0, 0.0) })).expect("end");
    create(app, "RECTANGLE", Some(&list), &json!({ "name": "Bar", "x": 0, "y": 0, "width": 220, "height": 40, "scrollBehavior": "FIXED", "fills": fill(0.0, 0.0, 1.0) })).expect("bar");
    end
}

fn wheel(at: (f32, f32), delta_y: f32) {
    window()
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(at.0, at.1),
            delta_x: 0.0,
            delta_y,
        });
    wait(20);
}

fn frames_scroll_by_wheel_and_drag() {
    let scene = new_scene();
    let end = with_app(|app| list(app, &scene));
    play();
    let inside = point(510.0, 250.0);
    assert!(near(colour(510.0, 250.0), RED));
    let zoom = with_app(|app| app.viewport.zoom);
    let place = with_app(|app| app.viewport);
    // Down by 200 of the document: the end reaches the middle, and the bar stays.
    wheel(inside, (-200.0 * zoom) as f32);
    assert!(
        near(colour(510.0, 250.0), GREEN),
        "{:?}",
        colour(510.0, 250.0)
    );
    assert!(
        near(colour(510.0, 100.0), [0, 0, 255]),
        "the fixed bar stays"
    );
    assert_eq!(with_app(|app| app.viewport), place, "the canvas stays");
    // What the list cannot take pans the canvas.
    wheel(inside, (-200.0 * zoom) as f32);
    let panned = with_app(|app| app.viewport.pan_y) - place.pan_y;
    assert!((panned + 80.0 * zoom).abs() < 0.5, "{panned}");
    headless_shell().expect("shell").borrow_mut().reset_play();
    assert!(near(colour(510.0, 250.0), RED), "Reset scrolls back");
    // A drag scrolls the content with the pointer, and is no click.
    with_app(|app| {
        react(
            app,
            &scene.home,
            &[(
                "ON_CLICK",
                0.0,
                vec![node(Some(&scene.detail), "NAVIGATE", instant())],
            )],
        )
    })
    .expect("click");
    press(point(510.0, 300.0));
    move_to(point(510.0, 90.0));
    release(point(510.0, 90.0));
    assert!(shows(&scene.home), "a drag that scrolled is no click");
    assert!(near(colour(510.0, 250.0), GREEN));
    click(point(510.0, 250.0));
    assert!(shows(&scene.detail), "a press that stays is one");
    key(Key::Escape);

    // Scroll to eases over 300 ms when it animates.
    let smooth = json!({ "type": "DISSOLVE", "duration": 0.3, "easing": "EASE_OUT" });
    with_app(|app| {
        react(app, &scene.home, &[])?;
        react(
            app,
            &scene.button,
            &[("ON_CLICK", 0.0, vec![node(Some(&end), "SCROLL_TO", smooth)])],
        )
    })
    .expect("scroll to");
    play();
    click(button());
    assert!(near(colour(510.0, 250.0), RED));
    at(300.0);
    assert!(near(colour(510.0, 150.0), GREEN), "the end is at the top");
    assert!(idle());
}

/// A preview belongs to the pane that started it: another pane edits beside it, and it runs on.
fn a_pane_keeps_its_own_preview() {
    let scene = new_scene();
    let shell = headless_shell().expect("shell");
    let previews = || window().global::<Proto>().get_previewing();
    let editing = with_app(|app| app.viewport);
    with_app(|app| {
        let go = node(Some(&scene.detail), "NAVIGATE", instant());
        react(app, &scene.home, &[("AFTER_TIMEOUT", 0.5, vec![go])])
    })
    .expect("after delay");
    play();
    let direction = pairdraw_desktop::panes::SplitDirection::Horizontal;
    assert!(shell.borrow_mut().split_pane(None, direction));
    wait(20);
    assert!(!previews(), "the new pane edits");
    assert!(!bare(), "with its panels");
    assert!(with_app(|app| app.play().is_none()));
    at(600.0);
    shell.borrow_mut().activate_pane("pane-1");
    wait(20);
    assert!(previews(), "the first pane still plays");
    assert!(!bare(), "beside the panels");
    assert!(!says("Previewing"));
    assert!(shows(&scene.detail), "its delay ran behind the other pane");
    // The stage fits the narrower pane.
    let (view, frame) = with_app(|app| {
        let node = app.graph().node(&scene.detail).expect("the frame");
        (app.viewport, app.graph().axis_aligned_world_bounds(node))
    });
    let (middle_x, _) = view.canvas_to_screen(frame.x + frame.width / 2.0, frame.y);
    assert!(view.width < editing.width);
    assert!(
        (middle_x - view.width / 2.0).abs() < 1.0,
        "{middle_x} of {}",
        view.width
    );
    // A click on the other pane brings it to the front, and one here plays on.
    let other = with_app(|app| {
        let panes = app.pane_frames();
        panes
            .into_iter()
            .find(|pane| !pane.active)
            .expect("pane-2")
            .canvas
    });
    let at_other = (
        window().get_canvas_x() + (other.x + other.width / 2.0) as f32,
        window().get_canvas_y() + (other.y + other.height - 60.0) as f32,
    );
    click(at_other);
    assert!(!previews());
    assert_eq!(with_app(|app| app.active_pane_id().to_owned()), "pane-2");
    shell.borrow_mut().activate_pane("pane-1");
    wait(20);
    // Alone again, the stage takes the place of the panels.
    assert!(shell.borrow_mut().close_pane("pane-2"));
    wait(20);
    assert!(previews() && says("Previewing"));
    assert!(bare());
    assert!(shows(&scene.detail));
    key(Key::Escape);
    assert!(!previews());
    let back = with_app(|app| app.viewport);
    assert_eq!(back.zoom, editing.zoom, "the pane is where it was");
}

fn variables_and_conditions_run_and_refuse() {
    let scene = new_scene();
    let count = json!({ "kind": "alias", "variableId": "count" });
    let add = json!({ "type": "SET_VARIABLE", "variableId": "count", "value":
        { "kind": "expression", "fn": "ADDITION", "args": [count, { "kind": "number", "value": 1 }] } });
    let ready = json!({ "kind": "expression", "fn": "GREATER_THAN", "args": [count, { "kind": "number", "value": 1 }] });
    with_app(|app| {
        react(app, &scene.button, &[("ON_CLICK", 0.0, vec![add])])?;
        react(app, &scene.home, &[("ON_CLICK", 0.0, vec![json!({ "type": "CONDITIONAL", "blocks": [
            { "condition": ready, "actions": [node(Some(&scene.detail), "NAVIGATE", instant())] }, { "actions": [] }
        ] })])])
    })
    .expect("variables");
    play();
    click(button());
    click(blank());
    assert!(shows(&scene.home), "1 is not more than 1");
    click(button());
    click(blank());
    assert!(shows(&scene.detail), "2 is");
    key(Key::Escape);
    let value = with_app(|app| {
        let variable = app
            .graph()
            .vars()
            .variables()
            .get(&JsString::from("count"))
            .cloned();
        variable.map(|variable| format!("{:?}", variable.values_by_mode))
    });
    assert!(
        value.is_some_and(|value| !value.contains("Num(2")),
        "the document keeps its value"
    );
    with_app(|app| {
        let gone = json!({ "type": "SET_VARIABLE", "variableId": "count", "value": { "kind": "alias", "variableId": "gone" } });
        react(app, &scene.button, &[("ON_CLICK", 0.0, vec![gone])])?;
        react(app, &scene.home, &[])
    })
    .expect("gone");
    play();
    click(button());
    let refusal = window().global::<Proto>().get_refusal();
    assert!(
        refusal.starts_with("Could not run the variable action: "),
        "{refusal}"
    );
    headless_shell().expect("shell").borrow_mut().reset_play();
    assert_eq!(window().global::<Proto>().get_refusal(), "");
}

fn editing_keys_rest_and_edits_show() {
    let scene = new_scene();
    play();
    // A shortcut of the editor does nothing in play.
    key(Key::Delete);
    key("r");
    assert!(with_app(|app| app.graph().node(&scene.button).is_some()));
    assert_eq!(with_app(|app| app.editor.view.active_tool), "SELECT");
    with_app(|app| update(app, &scene.home, &json!({ "fills": fill(1.0, 0.0, 0.0) })))
        .expect("edit");
    at(10.0);
    assert!(
        near(colour(420.0, 100.0), RED),
        "an edit from elsewhere shows"
    );
    // The canvas's menu opens over the stage too, and Escape closes the menu before play.
    let position = LogicalPosition::new(blank().0, blank().1);
    let button = PointerEventButton::Right;
    window()
        .window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    window()
        .window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    wait(50);
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow().context_menu_open());
    key(Key::Escape);
    wait(50);
    assert!(!shell.borrow().context_menu_open());
    assert!(window().global::<Proto>().get_previewing());
    // Another tab in front, and back: the prototype starts over, as its stage is new.
    dispatch("new");
    assert!(!window().global::<Proto>().get_previewing());
}

fn time_a_frame() {
    if std::env::var_os("PAIRDRAW_PLAY_TIMES").is_none() {
        return;
    }
    let scene = new_scene();
    with_app(|app| {
        for index in 0..60 {
            for frame in [&scene.home, &scene.detail] {
                let y = if *frame == scene.home { index * 4 } else { 236 - index * 4 };
                create(app, "RECTANGLE", Some(frame), &json!({ "name": format!("Row {index}"), "x": 10 + index % 7 * 20, "y": y, "width": 60, "height": 20, "cornerRadius": 4, "fills": fill(0.2, 0.6, 0.4) }))?;
            }
        }
        let smart = json!({ "type": "SMART_ANIMATE", "duration": 1, "easing": "EASE_IN_AND_OUT" });
        react(app, &scene.button, &[("ON_CLICK", 0.0, vec![node(Some(&scene.detail), "NAVIGATE", smart)])])
    })
    .expect("scene");
    play();
    click(button());
    assert!(shows(&scene.detail) && !idle());
    let mut steps = Vec::new();
    let mut draws = Vec::new();
    for frame in 1..60 {
        let started = std::time::Instant::now();
        with_app(|app| app.tick_play(f64::from(frame) * 16.0)).expect("tick");
        steps.push(started.elapsed().as_secs_f64() * 1000.0);
        let started = std::time::Instant::now();
        with_app(|app| app.render_canvas_rgba().expect("raster"));
        draws.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    assert!(!idle(), "the transition ran the whole time");
    println!("step ms {steps:.2?}");
    println!("cpu raster ms {draws:.2?}");
}

#[test]
fn prototype() {
    let dir = std::env::temp_dir().join(format!("pairdraw-prototype-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 938.0).expect("open");
    let shell = headless_shell().expect("shell");
    shell.borrow().set_less_motion(false);
    let cases: &[(&str, fn())] = &[
        ("easing", easing_curve_and_spring_fields),
        ("set variable", set_variable_writes_every_kind),
        (
            "set variable mode",
            set_variable_mode_picks_collection_and_mode,
        ),
        ("conditional", conditions_are_added_and_removed),
        ("hints", hints_and_the_inherited_row),
        ("stage", the_stage_has_the_canvas_to_itself),
        ("clicks", clicks_navigate_open_go_back_and_close),
        ("hover and press", hover_and_press_undo_themselves),
        (
            "hover overlay",
            a_hover_overlay_closes_once_the_pointer_left,
        ),
        ("enter and leave", enter_and_leave_wait_for_their_delay),
        ("after delay", after_delay_runs_on_the_clock),
        ("dissolve", a_dissolve_fades_the_frame_before),
        ("smart animate", smart_animate_moves_matching_layers),
        ("change to", change_to_eases_with_its_variant),
        ("scrolling", frames_scroll_by_wheel_and_drag),
        ("panes", a_pane_keeps_its_own_preview),
        ("variables", variables_and_conditions_run_and_refuse),
        ("keys and edits", editing_keys_rest_and_edits_show),
        ("times", time_a_frame),
    ];
    let mut failed = Vec::new();
    for (name, case) in cases {
        if std::panic::catch_unwind(case).is_err() {
            failed.push(*name);
        }
    }
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert!(failed.is_empty(), "failed: {failed:?}");
}
