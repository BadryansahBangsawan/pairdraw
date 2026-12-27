//! The last differences from the web app: a board's toolbar, the keys of a playing prototype's
//! controls, a press beside an open colour picker, the hatch of a path's region, the lines of a
//! comment, and the name of the image page in what an agent reads.
//!
//! `LAST_SHOTS=<folder>` keeps a picture of the scenes that have one, and `LAST_THEME=light` draws
//! them light.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, MainWindow, Panels, Proto, SH, U4, headless_app, headless_shell, headless_window,
    open_headless_session,
};
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest};
use scene_graph::scene::behaviours::with_behaviour;
use scene_graph::types::{JsString, NodeField, NodePatch, Slot, decode_node_patch};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};
use ui_theme::theme::AppTheme;

type Point = (f32, f32);

// -- the pointer and the keys ---------------------------------------------------------------------

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn shell() -> Rc<RefCell<Shell>> {
    headless_shell().expect("shell")
}

fn with<T>(run: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    run(&mut app)
}

fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
}

fn send(event: WindowEvent) {
    window().window().dispatch_event(event);
    mock_elapsed_time(Duration::from_millis(1));
}

fn move_to((x, y): Point) {
    send(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn press_with((x, y): Point, button: PointerEventButton) {
    move_to((x, y));
    send(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button,
    });
}

fn release_with((x, y): Point, button: PointerEventButton) {
    send(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button,
    });
    wait(20);
}

fn press(at: Point) {
    press_with(at, PointerEventButton::Left);
}

fn release(at: Point) {
    release_with(at, PointerEventButton::Left);
}

fn click(at: Point) {
    press(at);
    release(at);
}

fn key(key: impl Into<slint::SharedString>) {
    let text = key.into();
    send(WindowEvent::KeyPressed { text: text.clone() });
    send(WindowEvent::KeyReleased { text });
    wait(10);
}

fn holding(held: Key, run: impl FnOnce()) {
    send(WindowEvent::KeyPressed { text: held.into() });
    run();
    send(WindowEvent::KeyReleased { text: held.into() });
}

fn type_text(text: &str) {
    for letter in text.chars() {
        key(letter);
    }
}

fn boxes(label: &str) -> Vec<(f32, f32, f32, f32)> {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .map(|found| {
            let (at, size) = (found.absolute_position(), found.size());
            (at.x, at.y, size.width, size.height)
        })
        .filter(|found| found.2 > 0.0 && found.3 > 0.0)
        .collect()
}

fn center(label: &str) -> Point {
    let (x, y, width, height) = *boxes(label)
        .first()
        .unwrap_or_else(|| panic!("no control labelled {label:?}"));
    (x + width / 2.0, y + height / 2.0)
}

/// The button of a name that a section or a field has too.
fn button(label: &str) -> Point {
    let found = ElementHandle::find_by_accessible_label(&*window(), label)
        .find(|found| found.accessible_role() == Some(AccessibleRole::Button))
        .unwrap_or_else(|| panic!("no button labelled {label:?}"));
    let (at, size) = (found.absolute_position(), found.size());
    (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

/// A point of the document in the window.
fn point(x: f64, y: f64) -> Point {
    let (x, y) = with(|app| app.viewport.canvas_to_screen(x, y));
    let window = window();
    (
        window.get_canvas_x() + x as f32,
        window.get_canvas_y() + y as f32,
    )
}

/// The colour of the canvas at a point of the document, in 8-bit channels.
fn colour(x: f64, y: f64) -> [u8; 3] {
    let (x, y) = with(|app| app.viewport.canvas_to_screen(x, y));
    let (pixels, width, _) = with(|app| app.render_canvas_rgba().expect("raster"));
    let index = (y.round() as usize * width as usize + x.round() as usize) * 4;
    [pixels[index], pixels[index + 1], pixels[index + 2]]
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3)
}

// -- the scenes -----------------------------------------------------------------------------------

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("pairdraw-last-{}", std::process::id()))
}

/// High enough for the whole design panel: a control scrolled out of sight is not found.
fn open(path: &str) {
    open_headless_session(Some(path), 1600.0, 1600.0, theme(), LocalStorage::memory())
        .expect("open");
    window().set_show_actions(true);
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    actual_size();
}

/// The canvas at 100%, the document's corner beside the left panel and under the islands.
fn actual_size() {
    with(|app| {
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (300.0, 90.0, 1.0);
        app.sync_view();
        app.dirty = true;
    });
    wait(50);
}

fn open_design(name: &str) {
    let path = temp_dir().join(format!("{name}.pen"));
    std::fs::write(&path, r#"{"version":"2.8","children":[]}"#).expect("write");
    open(&path.to_string_lossy());
}

fn patch(json: &str) -> NodePatch {
    decode_node_patch(json).expect("patch")
}

fn page() -> JsString {
    with(|app| app.page_id.clone())
}

fn add(kind: &str, parent: &JsString, json: &str) -> JsString {
    let patch = patch(json);
    with(|app| {
        app.dirty = true;
        app.document
            .graph_mut()
            .create_node(kind, parent, &patch)
            .expect("layer")
    })
}

fn solid(r: f64, g: f64, b: f64) -> String {
    format!(
        r#"[{{"type":"SOLID","color":{{"r":{r},"g":{g},"b":{b},"a":1}},"opacity":1,"visible":true}}]"#
    )
}

fn rectangle(x: f64, y: f64, fills: &str) -> JsString {
    let at = format!(r#"{{"x":{x},"y":{y},"width":100,"height":80,"fills":{fills}}}"#);
    add("RECTANGLE", &page(), &at)
}

fn select(id: &JsString) {
    with(|app| app.editor.set_selected_ids(vec![id.clone()]));
    shell().borrow_mut().refresh_panels(true);
    wait(20);
}

fn theme() -> AppTheme {
    if std::env::var("LAST_THEME").as_deref() == Ok("light") {
        AppTheme::Light
    } else {
        AppTheme::Dark
    }
}

/// Keeps a picture of the window when they are asked for.
fn shot(name: &str) {
    let Ok(folder) = std::env::var("LAST_SHOTS") else {
        return;
    };
    wait(400);
    with(|app| app.dirty = true);
    shell().borrow_mut().refresh_canvas_ui();
    let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0).expect("picture");
    std::fs::write(PathBuf::from(folder).join(format!("{name}.png")), png).expect("write");
}

// -- 1. a board's toolbar ---------------------------------------------------------------------------

fn tools() -> Vec<String> {
    let tools = window().get_tools();
    tools.iter().map(|tool| tool.id.to_string()).collect()
}

fn as_board(board: bool) {
    let kind = if board { "board" } else { "design" };
    with(|app| {
        app.document.graph_mut().document_kind = kind.into();
        app.editor.view.document_kind = kind;
    });
    shell().borrow_mut().refresh_canvas_ui();
    wait(50);
}

/// `toolbarLayoutFor` of the default layout and of one a person made, as Bun answers it.
fn a_board_shows_its_own_tools() {
    open_design("board");
    let design = tools();
    assert!(design.contains(&"PEN".to_owned()) && design.contains(&"place-image".to_owned()));
    shot("1-design");
    as_board(true);
    let board = [
        "SELECT",
        "SECTION",
        "TEXT",
        "STICKY",
        "SHAPE_WITH_TEXT",
        "CONNECTOR",
        "HAND",
        "COMMENT",
    ];
    assert_eq!(tools(), board);
    shot("1-board");
    for (letter, wanted) in [("s", "STICKY"), ("x", "CONNECTOR"), ("v", "SELECT")] {
        key(letter);
        assert_eq!(with(|app| app.editor.view.active_tool), wanted, "{letter}");
    }
    // Keys of tools a board does not have.
    for letter in ["f", "p", "l", "o"] {
        key(letter);
        assert_eq!(
            with(|app| app.editor.view.active_tool),
            "SELECT",
            "{letter}"
        );
    }
    let keep = |value: Value| {
        shell()
            .borrow()
            .workspace
            .borrow_mut()
            .set_preference(&["toolbar"], value);
        shell().borrow_mut().refresh_canvas_ui();
        wait(20);
    };
    keep(json!({
        "groups": [["TEXT"], ["CONNECTOR", "PEN"], ["place-image"], ["SELECT"]],
        "hidden": ["TEXT", "STICKY"],
    }));
    let theirs = [
        "TEXT",
        "STICKY",
        "SHAPE_WITH_TEXT",
        "CONNECTOR",
        "HAND",
        "COMMENT",
        "SELECT",
        "SECTION",
    ];
    assert_eq!(
        tools(),
        theirs,
        "their order, also what they hide in a design"
    );
    as_board(false);
    let theirs = [
        "CONNECTOR",
        "HAND",
        "COMMENT",
        "SLICE",
        // With it stands "insert-icon": side by side the two share a button.
        "place-image",
        "SELECT",
        "FRAME",
        "RECTANGLE",
    ];
    assert_eq!(tools(), theirs);
    keep(Value::Null);
    assert_eq!(tools(), design);
}

// -- 2. the keys of live controls -------------------------------------------------------------------

fn tab(back: bool) {
    if back {
        holding(Key::Shift, || key(Key::Backtab));
    } else {
        key(Key::Tab);
    }
}

const OFF: [u8; 3] = [102, 102, 102];
const ON: [u8; 3] = [0, 204, 0];

fn behave(owner: &JsString, behaviour: &str) {
    let value = js_value::from_marker_json(behaviour).expect("behaviour");
    with(|app| {
        let graph = app.document.graph_mut();
        let held = graph.node(owner).cloned().expect("owner");
        let data = with_behaviour(&held, Some(&value)).expect("behaviour");
        graph
            .update_node(
                owner,
                NodePatch(vec![NodeField::Plugindata(Slot::Value(data))]),
            )
            .expect("update");
    });
}

fn place(component: &JsString, parent: &JsString, x: f64, y: f64) -> JsString {
    let at = patch(&format!(r#"{{"x":{x},"y":{y}}}"#));
    with(|app| {
        app.dirty = true;
        let graph = app.document.graph_mut();
        graph
            .create_instance(component, parent, &at)
            .expect("instance")
            .expect("instance")
    })
}

/// A set of an off and an on variant, 40 by 20, that behaves as `kind`; its off variant.
fn two_states(kind: &str, y: f64) -> JsString {
    let set = add(
        "COMPONENT_SET",
        &page(),
        &format!(
            r#"{{"name":"{kind}","x":900,"y":{y},"width":120,"height":40,"componentPropertyDefinitions":[{{"id":"value","name":"State","type":"VARIANT","defaultValue":"Off","variantOptions":["Off","On"]}}]}}"#
        ),
    );
    let mut variants = Vec::new();
    for (value, x, fills) in [
        ("Off", 0.0, solid(0.4, 0.4, 0.4)),
        ("On", 60.0, solid(0.0, 0.8, 0.0)),
    ] {
        variants.push(add(
            "COMPONENT",
            &set,
            &format!(
                r#"{{"name":"State={value}","x":{x},"y":0,"width":40,"height":20,"fills":{fills},"componentPropertyValues":{{"State":"{value}"}}}}"#
            ),
        ));
    }
    behave(
        &set,
        &format!(
            r#"{{"kind":"{kind}","booleans":{{"value":{{"propertyId":"value","on":"On","off":"Off"}}}},"texts":{{}},"numbers":{{}},"parts":{{}}}}"#
        ),
    );
    variants.remove(0)
}

fn play() {
    shell().borrow_mut().play_at(0.0);
    window().global::<Proto>().invoke_play();
    wait(20);
    assert!(window().global::<Proto>().get_previewing());
}

/// A field of a Rest and a Focus variant, 200 by 40, whose text is a property.
fn field(kind: &str, y: f64, text: &str, numbers: &str) -> JsString {
    let set = add(
        "COMPONENT_SET",
        &page(),
        &format!(
            r#"{{"name":"{kind}","x":900,"y":{y},"width":440,"height":40,"componentPropertyDefinitions":[{{"id":"state","name":"State","type":"VARIANT","defaultValue":"Rest","variantOptions":["Rest","Focus"]}},{{"id":"text","name":"Text","type":"TEXT","defaultValue":"{text}"}},{{"id":"filled","name":"Filled","type":"BOOLEAN","defaultValue":"false"}}]}}"#
        ),
    );
    let mut variants = Vec::new();
    for (value, x, fills) in [
        ("Rest", 0.0, solid(0.4, 0.4, 0.4)),
        ("Focus", 220.0, solid(0.0, 0.8, 0.0)),
    ] {
        let variant = add(
            "COMPONENT",
            &set,
            &format!(
                r#"{{"name":"State={value}","x":{x},"y":0,"width":200,"height":40,"fills":{fills},"componentPropertyValues":{{"State":"{value}"}}}}"#
            ),
        );
        add(
            "TEXT",
            &variant,
            &format!(
                r#"{{"name":"Value","x":12,"y":10,"width":60,"height":20,"text":"{text}","fontSize":14,"textAutoResize":"WIDTH_AND_HEIGHT","fills":{},"componentPropertyReferences":[{{"field":"TEXT","propertyId":"text"}}]}}"#,
                solid(1.0, 1.0, 1.0)
            ),
        );
        // The button that steps a number up, at its right end.
        add(
            "FRAME",
            &variant,
            r#"{"name":"Up","x":180,"y":10,"width":20,"height":20,"fills":[],"componentPropertyReferences":[{"field":"SLOT_CONTENT","propertyId":"up"}]}"#,
        );
        variants.push(variant);
    }
    let (id, parts) = if kind == "numberField" {
        ("text", r#""increment":"up""#)
    } else {
        ("value", "")
    };
    // The textarea also has an empty state, so it starts with its text as the placeholder.
    let filled = if kind == "textarea" {
        r#""filled":{"propertyId":"filled"}"#
    } else {
        ""
    };
    behave(
        &set,
        &format!(
            r#"{{"kind":"{kind}","booleans":{{{filled}}},"texts":{{"{id}":{{"propertyId":"text"}}}},"numbers":{{{numbers}}},"parts":{{{parts}}},"states":{{"propertyId":"state","rest":"Rest","focus":"Focus"}}}}"#
        ),
    );
    variants.remove(0)
}

/// The texts of the live layers, in their order.
fn live_texts() -> Vec<String> {
    with(|app| {
        let play = app.play().expect("play");
        let mut texts = Vec::new();
        for (root, graph) in play.islands().shown() {
            let mut open = vec![root.clone()];
            while let Some(id) = open.pop() {
                if let Some(text) = graph.node(&id).and_then(|node| node.text.value().cloned())
                    && !text.0.is_empty()
                {
                    texts.push(text.to_string());
                }
                open.extend(graph.get_children(&id).into_iter().rev());
            }
        }
        texts
    })
}

/// A playing frame of a switch, a text field, a number field and a checkbox, from 100 down.
fn open_controls(name: &str) {
    open_design(name);
    let frame = add(
        "FRAME",
        &page(),
        &format!(
            r#"{{"name":"Screen","x":100,"y":60,"width":320,"height":300,"fills":{}}}"#,
            solid(1.0, 1.0, 1.0)
        ),
    );
    let parts = [
        (two_states("switch", 0.0), 40.0),
        (field("textField", 80.0, "Mail", ""), 80.0),
        (
            field(
                "numberField",
                160.0,
                "5",
                r#""value":{"min":0,"max":100,"step":5,"default":50}"#,
            ),
            140.0,
        ),
        (two_states("checkbox", 240.0), 200.0),
    ];
    for (component, y) in &parts {
        place(component, &frame, 40.0, *y);
    }
    actual_size();
    play();
    actual_size();
}

/// Whether the field at `y` shows its Focus variant.
fn field_has_focus(y: f64) -> bool {
    near(colour(330.0, y + 5.0), ON)
}

/// Whether there is a ring around the 40 by 20 control at `y`.
fn has_ring(y: f64) -> bool {
    let [r, _, b] = colour(139.0, y + 10.0);
    r < 150 && b > 200
}

const SWITCH: f64 = 100.0;
const MAIL: f64 = 140.0;
const NUMBER: f64 = 200.0;
const CHECK: f64 = 260.0;

fn tab_goes_through_live_controls() {
    open_controls("live-tab");
    let before = with(|app| app.document.graph().nodes().count());
    assert!(!has_ring(SWITCH) && !field_has_focus(MAIL));
    tab(false);
    assert!(has_ring(SWITCH), "the first control has a ring");
    shot("2-ring");
    key(Key::Space);
    assert!(near(colour(160.0, SWITCH + 10.0), ON), "Space turns it");
    tab(false);
    assert!(!has_ring(SWITCH) && field_has_focus(MAIL), "then the field");
    tab(false);
    assert!(
        !field_has_focus(MAIL) && field_has_focus(NUMBER),
        "the number"
    );
    tab(false);
    assert!(!field_has_focus(NUMBER) && has_ring(CHECK), "the checkbox");
    tab(true);
    assert!(field_has_focus(NUMBER) && !has_ring(CHECK), "and back");
    tab(true);
    tab(true);
    assert!(has_ring(SWITCH));
    // A press shows no ring, but gives the keys.
    click(point(160.0, CHECK + 10.0));
    assert!(!has_ring(CHECK) && !has_ring(SWITCH));
    assert!(near(colour(160.0, CHECK + 10.0), ON));
    key(Key::Space);
    assert!(near(colour(160.0, CHECK + 10.0), OFF));
    let after = with(|app| app.document.graph().nodes().count());
    assert_eq!(before, after);
}

fn live_fields_take_text() {
    open_controls("live-text");
    assert_eq!(
        live_texts(),
        ["Mail", "50"],
        "a number field shows its number"
    );
    click(point(158.0, MAIL + 20.0));
    // Its look under the pointer comes before the one of the focus.
    assert!(!field_has_focus(MAIL));
    move_to(point(400.0, 340.0));
    assert!(
        field_has_focus(MAIL),
        "a field shows its focus from a press too"
    );
    // On macOS the End key leaves the caret where it is.
    (0..12).for_each(|_| key(Key::RightArrow));
    type_text("box sf");
    assert_eq!(
        live_texts(),
        ["Mailbox sf", "50"],
        "letters are no shortcuts"
    );
    shot("2-typing");
    key(Key::Backspace);
    key(Key::Return);
    assert_eq!(live_texts(), ["Mailbox s", "50"]);
    // Tab selects what the next one holds, so typing replaces it.
    tab(false);
    shot("2-selected");
    type_text("x37");
    assert_eq!(live_texts(), ["Mailbox s", "37"], "it takes no letters");
    key(Key::Return);
    assert_eq!(live_texts(), ["Mailbox s", "35"], "Enter puts it on a step");
    key(Key::UpArrow);
    assert_eq!(live_texts(), ["Mailbox s", "40"]);
    key(Key::PageDown);
    assert_eq!(live_texts(), ["Mailbox s", "0"]);
    key(Key::End);
    assert_eq!(live_texts(), ["Mailbox s", "100"]);
    type_text("0");
    assert_eq!(live_texts(), ["Mailbox s", "1000"]);
    tab(false);
    assert_eq!(
        live_texts(),
        ["Mailbox s", "100"],
        "and leaving it keeps the range"
    );
    // A long text shows the part with the caret.
    click(point(158.0, MAIL + 20.0));
    (0..12).for_each(|_| key(Key::RightArrow));
    type_text(" and a line that is much longer than the field");
    let shown = live_texts().remove(0);
    assert!(
        shown.ends_with("the field") && !shown.starts_with("Mail"),
        "{shown}"
    );
    shot("2-long");
    // The document never changed, and a restart starts the texts over.
    let designed = with(|app| {
        (app.document.graph().nodes())
            .filter_map(|node| node.text.value().map(ToString::to_string))
            .filter(|text| text.contains("box"))
            .count()
    });
    assert_eq!(designed, 0);
    window().global::<Proto>().invoke_reset();
    wait(20);
    assert_eq!(live_texts(), ["Mail", "50"]);
    key(Key::Escape);
    assert!(!window().global::<Proto>().get_previewing());
    assert!(
        !window().get_text_editing(),
        "the canvas has the keys again"
    );
}

/// A group of three items beside each other, 60 apart.
fn group(kind: &str, item: &JsString, y: f64) -> JsString {
    let component = add(
        "COMPONENT",
        &page(),
        &format!(r#"{{"name":"{kind}","x":900,"y":{y},"width":160,"height":20,"fills":[]}}"#),
    );
    let items = add(
        "FRAME",
        &component,
        r#"{"name":"Items","x":0,"y":0,"width":160,"height":20,"fills":[],"componentPropertyReferences":[{"field":"SLOT_CONTENT","propertyId":"items"}]}"#,
    );
    for x in [0.0, 60.0, 120.0] {
        place(item, &items, x, 0.0);
    }
    behave(
        &component,
        &format!(
            r#"{{"kind":"{kind}","booleans":{{}},"texts":{{}},"numbers":{{}},"parts":{{"items":"items"}}}}"#
        ),
    );
    component
}

fn groups_are_one_stop_and_a_field_has_its_placeholder() {
    open_design("live-groups");
    let page = page();
    let (radio, toggle) = (two_states("radio", 0.0), two_states("toggle", 80.0));
    let parts = [
        (group("radioGroup", &radio, 160.0), 100.0),
        (group("toggleGroup", &toggle, 200.0), 160.0),
        (field("textarea", 240.0, "Write here", ""), 220.0),
        (
            field(
                "numberField",
                300.0,
                "5",
                r#""value":{"min":0,"max":100,"step":5,"default":50}"#,
            ),
            280.0,
        ),
    ];
    for (index, (component, y)) in parts.iter().enumerate() {
        let placed = place(component, &page, 140.0, *y);
        // The model lists only items that name their component themselves; a copy made by placing
        // the group names the layer it copies, here as in the web app.
        if let Some(item) = [&radio, &toggle].get(index) {
            with(|app| {
                let graph = app.document.graph_mut();
                let slot = graph.get_children(&placed)[0].clone();
                for id in graph.get_children(&slot) {
                    let named = NodePatch(vec![NodeField::Componentid(Slot::Value(Some(
                        (*item).clone(),
                    )))]);
                    graph.update_node(&id, named).expect("item");
                }
            });
        }
    }
    play();
    actual_size();
    let on = |y: f64| [0.0, 60.0, 120.0].map(|x| near(colour(160.0 + x, y + 10.0), ON));
    let ring = |y: f64| {
        [0.0, 60.0, 120.0].map(|x| {
            let [r, _, b] = colour(139.0 + x, y + 10.0);
            r < 150 && b > 200
        })
    };
    // As in the web app a group none of whose radios is drawn on draws none until one is chosen.
    assert_eq!(on(100.0), [false; 3]);
    tab(false);
    shot("2-group");
    assert_eq!(ring(100.0), [true, false, false]);
    key(Key::RightArrow);
    assert_eq!(on(100.0), [false, true, false], "the arrows choose a radio");
    assert_eq!(ring(100.0), [false, true, false]);
    key(Key::LeftArrow);
    key(Key::LeftArrow);
    assert_eq!(on(100.0), [false, false, true], "and go round");
    tab(false);
    assert_eq!(ring(160.0), [true, false, false], "the group was one stop");
    key(Key::RightArrow);
    assert_eq!(ring(160.0), [false, true, false]);
    assert_eq!(on(160.0), [false; 3], "a toggle waits for Space");
    key(Key::Space);
    assert_eq!(on(160.0), [false, true, false]);

    tab(false);
    assert_eq!(live_texts(), ["Write here", "50"], "the placeholder");
    type_text("a");
    key(Key::Return);
    type_text("b");
    assert_eq!(live_texts(), ["a\nb", "50"], "a textarea takes lines");
    (0..3).for_each(|_| key(Key::Backspace));
    assert_eq!(live_texts(), ["Write here", "50"]);

    click(point(330.0, 300.0));
    assert_eq!(live_texts(), ["Write here", "55"], "its button steps");
    type_text("9");
    assert_eq!(live_texts(), ["Write here", "559"], "and gives it the keys");
    tab(true);
    assert_eq!(live_texts(), ["Write here", "100"]);
}

// -- 4. beside the colour picker ------------------------------------------------------------------

fn picker_open() -> bool {
    window().global::<Panels>().get_picker_open()
}

fn two_layers(name: &str) -> (JsString, JsString) {
    open_design(name);
    let first = rectangle(80.0, 80.0, &solid(1.0, 0.0, 0.0));
    let second = rectangle(80.0, 260.0, &solid(0.0, 0.0, 1.0));
    select(&first);
    click(button("Fill"));
    assert!(picker_open());
    (first, second)
}

fn a_press_on_a_pin_closes_the_picker() {
    let (first, _) = two_layers("beside-pin");
    key(Key::Escape);
    click(center("Comment"));
    click(point(300.0, 160.0));
    let main = window();
    let u4 = main.global::<U4>();
    u4.invoke_comment_submit_draft("One".into());
    wait(100);
    key(Key::Escape);
    key(Key::Escape);
    shell().borrow_mut().choose_tool("SELECT");
    wait(200);
    let pin = u4.get_comment_pins().row_data(0).expect("pin");
    let at = center(&pin.label);
    select(&first);
    click(button("Fill"));
    assert!(picker_open());
    shot("4-before");
    press(at);
    assert!(!picker_open(), "the press closes it");
    release(at);
    wait(50);
    let pin = u4.get_comment_pins().row_data(0).expect("pin");
    assert!(pin.active, "and still opens the comment");
    shot("4-pin");
}

fn a_press_on_the_zoom_pill_closes_the_picker() {
    two_layers("beside-pill");
    // The properties' opacity reads "100%" too.
    let at = button("100%");
    press(at);
    assert!(!picker_open());
    release(at);
    assert!(window().global::<SH>().get_zoom_open(), "the menu opens");
    shot("4-pill");
}

// -- 5. the hatch of a path's region ----------------------------------------------------------------

fn the_hatch_shows_without_a_move() {
    open_design("hatch");
    let square = r##"{"name":"Path","x":100,"y":100,"width":100,"height":100,"vectorNetwork":{"vertices":[{"x":0,"y":0},{"x":100,"y":0},{"x":100,"y":100},{"x":0,"y":100}],"segments":[{"start":0,"end":1,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}},{"start":1,"end":2,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}},{"start":2,"end":3,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}},{"start":3,"end":0,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}}],"regions":[{"windingRule":"NONZERO","loops":[[0,1,2,3]]}]},"fills":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"opacity":1,"visible":true}]}"##;
    add("VECTOR", &page(), square);
    let hatched = || {
        with(|app| {
            let path = app.input.gesture.node_edit.as_ref()?;
            Some(path.hovered_region)
        })
    };
    // Two clicks a tenth of a second apart, however long this computer takes for them.
    let now = with(|app| app.input.now()) + 1000.0;
    let at = point(150.0, 150.0);
    with(|app| app.input.at = Some(now));
    click(at);
    assert_eq!(hatched(), None);
    with(|app| app.input.at = Some(now + 100.0));
    click(at);
    assert_eq!(
        hatched(),
        Some(Some(0)),
        "the double-click opens it hatched"
    );
    move_to(point(300.0, 300.0));
    assert_eq!(hatched(), Some(None));
}

// -- 6. the lines of a comment --------------------------------------------------------------------

fn message_height(text: &str) -> f32 {
    let author = window().global::<U4>().get_comment_card_author();
    boxes(&format!("{author}: {text}"))
        .first()
        .unwrap_or_else(|| panic!("no message {text:?}"))
        .3
}

fn marked_words_keep_the_line_height() {
    open_design("comment-lines");
    let main = window();
    let u4 = main.global::<U4>();
    // The card scrolls past a few messages, and only what shows has a height.
    let cards: [(f64, &[&str]); 2] = [
        (
            100.0,
            &[
                "Plain words here",
                "**Bold** words here",
                "*Italic* words here",
                "`Code` words here",
                "[Link](https://example.com) words",
            ],
        ),
        (
            300.0,
            &[
                "Plain words again",
                "Three plain\nlines of\nwords",
                "Three **bold**\nlines *of*\n`words`",
            ],
        ),
    ];
    let mut wrong = Vec::new();
    for (index, (y, texts)) in cards.into_iter().enumerate() {
        shell().borrow_mut().choose_tool("COMMENT");
        wait(20);
        click(point(200.0, y));
        u4.invoke_comment_submit_draft("One".into());
        let id = u4.get_comment_card_id();
        for text in texts {
            u4.invoke_comment_submit_reply(id.clone(), (*text).into());
        }
        wait(200);
        shot(&format!("6-comment-{index}"));
        let single = message_height(texts[0]);
        for text in texts {
            let wanted = single + (text.lines().count() as f32 - 1.0) * 16.0;
            let height = message_height(text);
            if (height - wanted).abs() > 0.1 {
                wrong.push(format!("{text:?} is {height} high, not {wanted}"));
            }
        }
        key(Key::Escape);
        wait(100);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// -- 7. the name of the image page ----------------------------------------------------------------

fn an_agent_reads_the_name_of_the_page() {
    open_design("agent");
    let mut bridge = DesktopMcpBridge::default();
    let mut ask = |name: &str, args: Value| -> ToolCallReply {
        let shell = shell();
        let mut shell = shell.borrow_mut();
        bridge.handle_request(
            &mut shell,
            ToolCallRequest {
                command: "tool".to_owned(),
                args: json!({ "name": name, "args": args }),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    let written = "Settings → Image services";
    let made = ask(
        "render",
        json!({ "jsx": format!("<Text name=\"{written}\">{written}</Text>") }),
    );
    assert!(made.ok, "{:?}", made.error);
    let reply = ask(
        "image_ai",
        json!({ "action": "generate", "prompt": "A dot" }),
    );
    let said = reply
        .error
        .clone()
        .or_else(|| Some(reply.result.as_ref()?.get("error")?.as_str()?.to_owned()))
        .expect("no key is saved, so it fails");
    assert!(said.contains("Settings → Images"), "{said}");
    assert!(!said.contains("Image services"), "{said}");
    let found = ask("find_nodes", json!({ "name": "Image services" }));
    let found = found.result.expect("found").to_string();
    assert!(
        found.contains(written),
        "the document keeps its words: {found}"
    );
}

/// Slint's testing platform belongs to one thread, so the scenes run one after another in a single
/// test; every failing one is named.
#[test]
fn the_last_differences_from_the_web_app() {
    std::fs::create_dir_all(temp_dir()).expect("dir");
    let scenes: &[(&str, fn())] = &[
        ("board", a_board_shows_its_own_tools),
        ("live tab", tab_goes_through_live_controls),
        ("live text", live_fields_take_text),
        (
            "live groups",
            groups_are_one_stop_and_a_field_has_its_placeholder,
        ),
        ("pin", a_press_on_a_pin_closes_the_picker),
        ("pill", a_press_on_the_zoom_pill_closes_the_picker),
        ("hatch", the_hatch_shows_without_a_move),
        ("comment", marked_words_keep_the_line_height),
        ("agent", an_agent_reads_the_name_of_the_page),
    ];
    let only = std::env::var("LAST_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, scene)| std::panic::catch_unwind(scene).is_err())
        .map(|(name, _)| *name)
        .collect();
    std::fs::remove_dir_all(temp_dir()).expect("clean");
    assert!(failed.is_empty(), "failed: {failed:#?}");
}
