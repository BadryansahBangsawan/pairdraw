//! What the app took over from the web app last: fonts kept in the file, a press beside a colour
//! picker, the keys of a dialog, the eyedropper's loupe, the connector and shape tools, comments,
//! and the live controls of a playing prototype.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    AlertUi, App, MainWindow, Paint, Panels, Proto, U4, U9, headless_app, headless_shell,
    headless_window, open_headless_session,
};
use scene_graph::scene::behaviours::with_behaviour;
use scene_graph::types::{
    JsString, NodeField, NodePatch, NodeType, SceneNode, Slot, decode_node_patch,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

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

fn drag(from: Point, to: Point) {
    press(from);
    move_to(((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0));
    move_to(to);
    release(to);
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
    std::env::temp_dir().join(format!("pairdraw-left-{}", std::process::id()))
}

/// High enough for the whole design panel: a control scrolled out of sight is not found.
fn open(path: &str) {
    open_headless_session(
        Some(path),
        1560.0,
        1618.0,
        ui_theme::theme::AppTheme::Dark,
        LocalStorage::memory(),
    )
    .expect("open");
    // The scenes name points of the canvas where the web app had it.
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .use_web_frame();
    window().set_show_actions(true);
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    actual_size();
}

/// The canvas at 100%, the document's corner in its corner.
fn actual_size() {
    with(|app| {
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (0.0, 0.0, 1.0);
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

fn node(id: &JsString) -> SceneNode {
    with(|app| app.document.graph().node(id).cloned().expect("layer"))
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

fn selected() -> Vec<JsString> {
    with(|app| app.editor.state.selected_ids.clone())
}

fn of_kind(kind: NodeType) -> Vec<JsString> {
    let page = page();
    with(|app| {
        let graph = app.document.graph();
        (graph.get_children(&page).into_iter())
            .filter(|id| graph.node(id).and_then(|node| node.type_.value().cloned()) == Some(kind))
            .collect()
    })
}

const RED: [u8; 3] = [255, 0, 0];

fn red() -> String {
    solid(1.0, 0.0, 0.0)
}

// -- 1. fonts -------------------------------------------------------------------------------------

const FAMILY: &str = "Instrument Sans";

fn has_font() -> bool {
    let host = core_font_host::process_host().expect("fonts");
    let host = host.borrow();
    host.is_family_loaded(FAMILY)
}

fn canvas_pixels() -> Vec<u8> {
    with(|app| app.render_canvas_rgba().expect("raster").0)
}

/// The layers of the page and whether each text carries the glyphs other apps draw.
fn texts_with_glyphs() -> Vec<bool> {
    let texts = of_kind(NodeType::Text);
    with(|app| {
        let graph = app.document.graph();
        (texts.iter())
            .map(|id| {
                let glyphs = graph.node(id).expect("text").derived_text_glyphs.value();
                glyphs
                    .and_then(|glyphs| glyphs.as_ref())
                    .is_some_and(|glyphs| !glyphs.is_empty())
            })
            .collect()
    })
}

/// Text typed since the file was opened has no saved glyphs: every way of keeping the document
/// shapes it as it is written.
fn new_text_is_kept_by_every_copy() {
    open_design("new-text");
    add(
        "TEXT",
        &page(),
        &format!(
            r#"{{"x":60,"y":60,"width":300,"height":40,"text":"Kept","fontSize":24,"fills":{}}}"#,
            red()
        ),
    );
    assert_eq!(texts_with_glyphs(), [false], "nothing has shaped it yet");
    let copy = with(|app| app.export_recovery_fig_bytes().expect("recovery copy"));
    let saved = temp_dir().join("new-text.fig");
    let path = saved.to_string_lossy().into_owned();
    with(|app| app.save_to(&path).expect("save"));
    open(&path);
    assert_eq!(texts_with_glyphs(), [true], "the saved file");
    std::fs::write(&saved, copy).expect("write");
    open(&path);
    assert_eq!(texts_with_glyphs(), [true], "the recovery copy");
}

fn a_dropped_font_is_saved_in_the_file() {
    open_design("font");
    assert!(!has_font());
    let font =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ui/fonts/InstrumentSans-Variable.ttf");
    shell().borrow_mut().canvas_files_dropped(&[font], None);
    assert!(has_font());
    add(
        "TEXT",
        &page(),
        &format!(
            r#"{{"x":60,"y":60,"width":420,"height":80,"text":"Quartz glyphs","fontSize":48,"fontFamily":"{FAMILY}","fills":{}}}"#,
            red()
        ),
    );
    with(|app| app.editor.clear_selection());
    let drawn = canvas_pixels();
    let saved = temp_dir().join("font.fig");
    let path = saved.to_string_lossy().into_owned();
    with(|app| app.save_to(&path).expect("save"));

    // Another session, on a computer without the font.
    core_font_host::reset_process_fonts();
    assert!(!has_font());
    open(&path);
    assert!(has_font(), "the file brings its font");
    // The file also holds the glyphs' outlines, whose edges differ a little from laid out text:
    // without them the font itself has to draw the same picture.
    assert_eq!(texts_with_glyphs(), [true]);
    for id in of_kind(NodeType::Text) {
        with(|app| {
            let graph = app.document.graph_mut();
            graph
                .update_node(&id, patch(r#"{"derivedTextGlyphs":null}"#))
                .expect("update");
        });
    }
    assert!(canvas_pixels() == drawn, "the text keeps its face");

    // Saved again from here it still has it.
    let again = temp_dir().join("font-again.fig");
    let path = again.to_string_lossy().into_owned();
    with(|app| app.save_to(&path).expect("save"));
    let copy = with(|app| app.export_recovery_fig_bytes().expect("recovery copy"));
    core_font_host::reset_process_fonts();
    open(&path);
    assert!(has_font(), "a second save keeps it");
    core_font_host::reset_process_fonts();
    std::fs::write(&again, copy).expect("write");
    open(&path);
    assert!(has_font(), "the recovery copy has it");
}

// -- 2. beside the colour picker ------------------------------------------------------------------

fn picker_open() -> bool {
    window().global::<Panels>().get_picker_open()
}

fn two_layers(name: &str) -> (JsString, JsString) {
    open_design(name);
    let first = rectangle(80.0, 80.0, &red());
    let second = rectangle(80.0, 260.0, &solid(0.0, 0.0, 1.0));
    select(&first);
    click(button("Fill"));
    assert!(picker_open());
    (first, second)
}

fn a_press_beside_the_picker_reaches_the_canvas() {
    let (first, second) = two_layers("beside");
    click(point(130.0, 300.0));
    assert_eq!(selected(), std::slice::from_ref(&second));
    assert!(!picker_open());

    // A drag moves the layer it starts on.
    select(&first);
    click(button("Fill"));
    drag(point(130.0, 300.0), point(170.0, 330.0));
    let moved = node(&second);
    assert_eq!(
        (moved.x.value().copied(), moved.y.value().copied()),
        (Some(120.0), Some(290.0))
    );
    assert!(!picker_open());

    // A press on nothing lets go of the layer, and a press in the picker keeps it.
    select(&first);
    click(button("Fill"));
    let (x, y, width, height) = boxes("Saturation, Brightness")[0];
    click((x + width / 2.0, y + height / 2.0));
    assert!(picker_open());
    assert_eq!(selected(), [first]);
    click(point(40.0, 560.0));
    assert!(selected().is_empty());
    assert!(!picker_open());
}

fn a_tool_button_works_beside_the_picker() {
    two_layers("beside-tool");
    click(button("Rectangle"));
    assert_eq!(with(|app| app.editor.view.active_tool), "RECTANGLE");
    assert!(!picker_open());
}

// -- 3. the keys of a dialog ----------------------------------------------------------------------

fn tab(back: bool) {
    if back {
        holding(Key::Shift, || key(Key::Backtab));
    } else {
        key(Key::Tab);
    }
}

/// Goes round the open dialog both ways, typing at each stop: nothing behind it changes.
fn stays_inside(what: &str, layer: &JsString) {
    let before = node(layer);
    for back in [false, true] {
        for _ in 0..14 {
            tab(back);
            key("7");
        }
    }
    let after = node(layer);
    for (field, was, is) in [
        ("x", before.x, after.x),
        ("y", before.y, after.y),
        ("width", before.width, after.width),
        ("height", before.height, after.height),
        ("opacity", before.opacity, after.opacity),
    ] {
        assert_eq!(was, is, "{what}: typed in {field}");
    }
}

fn tab_stays_in_the_publish_dialog() {
    open_design("publish");
    let layer = rectangle(80.0, 80.0, &red());
    select(&layer);
    shell().borrow_mut().dispatch("selection.createComponent");
    let layer = selected()[0].clone();
    let main = window();
    let u9 = main.global::<U9>();
    u9.invoke_open_libraries();
    u9.invoke_open_publish();
    wait(50);
    click(center("Library ID"));
    type_text("kit");
    stays_inside("the publish dialog", &layer);
    assert!(u9.get_publish_open());
    assert!(
        u9.get_publish_library_id().contains('7'),
        "{}",
        u9.get_publish_library_id()
    );
    u9.invoke_close_publish();
    u9.invoke_close_manager();
}

fn tab_stays_in_the_other_dialogs() {
    open_design("dialogs");
    let layer = rectangle(80.0, 80.0, &red());
    select(&layer);
    shell().borrow_mut().open_about();
    wait(50);
    stays_inside("About", &layer);
    key(Key::Escape);
    // The keys are the canvas's again.
    key(Key::RightArrow);
    assert_eq!(node(&layer).x.value().copied(), Some(81.0));
    window().global::<AlertUi>().set_open(true);
    wait(50);
    stays_inside("a question", &layer);
    window().global::<AlertUi>().set_open(false);
    wait(50);
}

// -- 4. the loupe ---------------------------------------------------------------------------------

fn loupe() -> Option<(f32, f32, String)> {
    let window = window();
    let paint = window.global::<Paint>();
    paint.get_loupe_shown().then(|| {
        (
            paint.get_loupe_x(),
            paint.get_loupe_y(),
            paint.get_loupe_hex().to_string(),
        )
    })
}

fn the_loupe_follows_the_eyedropper() {
    open_design("loupe");
    let first = rectangle(80.0, 80.0, &red());
    rectangle(80.0, 260.0, &solid(0.0, 0.0, 1.0));
    select(&first);
    move_to(point(130.0, 120.0));
    assert_eq!(loupe(), None);
    key("i");
    move_to(point(131.0, 120.0));
    assert_eq!(loupe(), Some((131.0, 120.0, "FF0000".to_owned())));
    move_to(point(130.0, 300.0));
    assert_eq!(loupe(), Some((130.0, 300.0, "0000FF".to_owned())));

    // Four pixels to each side of the middle one, which is the layer's first.
    move_to(point(80.5, 300.0));
    let pixels = window().global::<Paint>().get_loupe_pixels();
    let pixels = pixels.to_rgba8().expect("pixels");
    assert_eq!((pixels.width(), pixels.height()), (9, 9));
    let row = &pixels.as_slice()[4 * 9..5 * 9];
    let blue: Vec<bool> = row.iter().map(|p| (p.r, p.b) == (0, 255)).collect();
    assert_eq!(
        blue,
        [false, false, false, false, true, true, true, true, true]
    );

    // Away from the canvas there is none.
    move_to(button("Fill"));
    assert_eq!(loupe(), None);
    move_to(point(130.0, 300.0));
    click(point(130.0, 300.0));
    assert_eq!(loupe(), None);
    let fill = node(&first).fills.value().expect("fills")[0].clone();
    assert_eq!((fill.color.r, fill.color.b), (0.0, 1.0));

    // The picker's own button.
    click(button("Fill"));
    click(center("Pick a color from the canvas"));
    move_to(point(130.0, 301.0));
    assert_eq!(loupe().map(|found| found.2).as_deref(), Some("0000FF"));
    key(Key::Escape);
    assert_eq!(loupe(), None);
}

// -- 5. the connector and the shape with text -----------------------------------------------------

fn tools() -> Vec<String> {
    let tools = window().get_tools();
    tools.iter().map(|tool| tool.id.to_string()).collect()
}

fn invoke(label: &str) {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .next()
        .unwrap_or_else(|| panic!("no control labelled {label:?}"))
        .invoke_accessible_default_action();
    wait(50);
}

fn hidden_tools_are_shown_from_the_settings() {
    open_design("tools");
    assert!(
        !tools()
            .iter()
            .any(|id| id == "CONNECTOR" || id == "SHAPE_WITH_TEXT")
    );
    let at = center("Place image");
    press_with(at, PointerEventButton::Right);
    release_with(at, PointerEventButton::Right);
    click(center("Customize toolbar…"));
    wait(300);
    // The last tools are below the others.
    let (x, y) = center("Scale");
    send(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(x, y),
        delta_x: 0.0,
        delta_y: -2000.0,
    });
    wait(300);
    invoke("Show Connector");
    invoke("Show Shape");
    assert!(tools().contains(&"CONNECTOR".to_owned()));
    assert!(tools().contains(&"SHAPE_WITH_TEXT".to_owned()));
    key(Key::Escape);
    wait(300);

    // Its button offers the kinds; the one picked is what a drag draws.
    click(button("Shape"));
    click(center("Ellipse"));
    assert_eq!(with(|app| app.editor.view.active_tool), "SHAPE_WITH_TEXT");
    drag(point(100.0, 100.0), point(300.0, 220.0));
    let drawn = of_kind(NodeType::ShapeWithText);
    assert_eq!(drawn.len(), 1);
    let shape = node(&drawn[0]);
    assert_eq!(
        (shape.width.value().copied(), shape.height.value().copied()),
        (Some(200.0), Some(120.0))
    );
    assert_eq!(with(|app| app.editor.view.active_tool), "SELECT");
    // Its label takes the keys at once.
    type_text("Go");
    let typed = with(|app| {
        let session = app.input.gesture.canvas.text.as_ref();
        session.map(core_editor::canvas_input::TextSession::string)
    });
    assert_eq!(typed.as_deref(), Some("Go"));
    key(Key::Escape);

    // A click draws one of the size FigJam's have.
    click(button("Shape"));
    click(center("Diamond"));
    click(point(200.0, 400.0));
    let clicked = of_kind(NodeType::ShapeWithText);
    let clicked = node(clicked.last().expect("shape"));
    assert_eq!(
        (
            clicked.width.value().copied(),
            clicked.height.value().copied()
        ),
        (Some(176.0), Some(176.0))
    );
    key(Key::Escape);
    key(Key::Escape);

    click(center("Connector"));
    drag(point(420.0, 150.0), point(560.0, 330.0));
    assert_eq!(of_kind(NodeType::Connector).len(), 1);
}

// -- 6. comments ----------------------------------------------------------------------------------

fn message_height(text: &str) -> f32 {
    let author = window().global::<U4>().get_comment_card_author();
    boxes(&format!("{author}: {text}"))
        .first()
        .unwrap_or_else(|| panic!("no message {text:?}"))
        .3
}

fn comments_have_their_line_height_and_language() {
    open_design("comments");
    click(center("Comment"));
    click(point(200.0, 160.0));
    let main = window();
    let u4 = main.global::<U4>();
    u4.invoke_comment_submit_draft("One".into());
    let id = u4.get_comment_card_id();
    let three = "First line\nSecond line\nThird line";
    u4.invoke_comment_submit_reply(id.clone(), "One line".into());
    u4.invoke_comment_submit_reply(id.clone(), three.into());
    u4.invoke_comment_submit_reply(id, "First\n\nSecond".into());
    wait(100);
    // 11px text on lines of 16px, paragraphs 6px apart.
    let single = message_height("One line");
    assert_eq!((message_height(three) - single).round(), 32.0);
    assert_eq!((message_height("First\n\nSecond") - single).round(), 22.0);

    assert_eq!(u4.get_comment_card_time(), "now");
    let set = |code: &str| shell().borrow_mut().set_language(code);
    set("de");
    let german = u4.get_comment_card_time();
    let reply = u4.get_comment_card_replies().row_data(0).expect("reply");
    set("en");
    assert_eq!(german, "jetzt");
    assert_eq!(reply.time_label, "jetzt");
    assert_eq!(u4.get_comment_card_time(), "now");
}

// -- 7. live controls -----------------------------------------------------------------------------

const OFF: [u8; 3] = [102, 102, 102];
const ON: [u8; 3] = [0, 204, 0];
const TRACK: [u8; 3] = [204, 204, 204];
const FILLED: [u8; 3] = [0, 0, 255];
const THUMB: [u8; 3] = [255, 0, 0];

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

/// A slider of 0 to 100 in steps of 10, 200 wide with a thumb of 20.
fn slider() -> JsString {
    let component = add(
        "COMPONENT",
        &page(),
        r#"{"name":"Slider","x":900,"y":400,"width":200,"height":20,"fills":[]}"#,
    );
    let part = |parent: &JsString, name: &str, rect: &str, fills: String| {
        add(
            "FRAME",
            parent,
            &format!(
                r#"{{"name":"{name}",{rect},"fills":{fills},"componentPropertyReferences":[{{"field":"SLOT_CONTENT","propertyId":"{name}-slot"}}]}}"#
            ),
        )
    };
    let track = part(
        &component,
        "track",
        r#""x":0,"y":8,"width":200,"height":4"#,
        solid(0.8, 0.8, 0.8),
    );
    part(
        &track,
        "range",
        r#""x":0,"y":0,"width":40,"height":4"#,
        solid(0.0, 0.0, 1.0),
    );
    part(
        &component,
        "thumb",
        r#""x":40,"y":0,"width":20,"height":20"#,
        solid(1.0, 0.0, 0.0),
    );
    behave(
        &component,
        r#"{"kind":"slider","booleans":{},"texts":{},"numbers":{"value":{"min":0,"max":100,"step":10,"default":50}},"parts":{"track":"track-slot","range":"range-slot","thumb":"thumb-slot"}}"#,
    );
    component
}

fn play() {
    shell().borrow_mut().play_at(0.0);
    window().global::<Proto>().invoke_play();
    wait(20);
    assert!(window().global::<Proto>().get_previewing());
}

/// Every layer of the document.
fn document() -> Vec<String> {
    with(|app| {
        let mut layers: Vec<String> =
            (app.document.graph().nodes().map(|node| format!("{node:?}"))).collect();
        layers.sort();
        layers
    })
}

/// The thumb's left edge at a value: 1.8 for each hundredth, beside the slider's own.
fn thumb_at(left: f64, y: f64, value: f64) -> bool {
    let x = left + value * 1.8;
    near(colour(x + 10.0, y + 3.0), THUMB)
        && !near(colour(x - 3.0, y + 3.0), THUMB)
        && !near(colour(x + 23.0, y + 3.0), THUMB)
}

/// Presses and drags the three controls, whose corners are `left` across and 100, 160 and 220
/// down, while the document plays.
fn use_controls(left: f64) {
    let state = |y: f64| colour(left + 20.0, y + 10.0);
    for y in [100.0, 160.0] {
        assert!(near(state(y), OFF), "{:?}", state(y));
        let middle = point(left + 20.0, y + 10.0);
        click(middle);
        assert!(near(state(y), ON), "{:?}", state(y));
        click(middle);
        assert!(near(state(y), OFF));
        // A press let go elsewhere is no click.
        press(middle);
        release(point(left + 20.0, y + 45.0));
        assert!(near(state(y), OFF));
        click(middle);
    }
    let y = 220.0;
    assert!(thumb_at(left, y, 50.0), "it starts at its own value");
    assert!(near(colour(left + 40.0, y + 10.0), FILLED));
    assert!(near(colour(left + 180.0, y + 10.0), TRACK));
    // A press on the track brings the thumb there, on a step.
    click(point(left + 10.0 + 36.0 + 2.0, y + 10.0));
    assert!(thumb_at(left, y, 20.0));
    // The thumb is dragged from where it is held, and stops at the end.
    let held = point(left + 36.0 + 4.0, y + 10.0);
    press(held);
    move_to((held.0 + 1.0, held.1));
    move_to((held.0 + 1.0 + 54.0, held.1));
    assert!(thumb_at(left, y, 50.0));
    move_to((held.0 + 700.0, held.1));
    assert!(thumb_at(left, y, 100.0));
    release((held.0 + 700.0, held.1));
    key(Key::LeftArrow);
    assert!(thumb_at(left, y, 90.0));
    key(Key::Home);
    assert!(thumb_at(left, y, 0.0));
}

fn controls_answer_in_a_playing_frame() {
    open_design("controls-frame");
    let frame = add(
        "FRAME",
        &page(),
        &format!(
            r#"{{"name":"Screen","x":100,"y":60,"width":320,"height":300,"fills":{}}}"#,
            solid(1.0, 1.0, 1.0)
        ),
    );
    let (switch, checkbox, slider) = (
        two_states("switch", 0.0),
        two_states("checkbox", 80.0),
        slider(),
    );
    place(&switch, &frame, 40.0, 40.0);
    place(&checkbox, &frame, 40.0, 100.0);
    place(&slider, &frame, 40.0, 160.0);
    actual_size();
    let before = document();
    play();
    actual_size();
    use_controls(140.0);
    click(point(160.0, 110.0));
    key(Key::Space);
    assert!(
        near(colour(160.0, 110.0), ON),
        "Space turns the switch pressed last"
    );
    window().global::<Proto>().invoke_reset();
    wait(20);
    assert!(
        near(colour(160.0, 110.0), OFF),
        "a restart starts it as designed"
    );
    key(Key::Escape);
    assert!(!window().global::<Proto>().get_previewing());
    assert!(document() == before, "the document is as it was");
}

fn controls_answer_on_a_page_without_frames() {
    open_design("controls-page");
    let page = page();
    let (switch, checkbox, slider) = (
        two_states("switch", 0.0),
        two_states("checkbox", 80.0),
        slider(),
    );
    place(&switch, &page, 140.0, 100.0);
    place(&checkbox, &page, 140.0, 160.0);
    place(&slider, &page, 140.0, 220.0);
    rectangle(400.0, 100.0, &red());
    let before = document();
    play();
    actual_size();
    use_controls(140.0);
    assert!(
        near(colour(450.0, 140.0), RED),
        "the rest of the page stays"
    );
    key(Key::Escape);
    assert!(document() == before);
}

// -- 9. notes and connectors ----------------------------------------------------------------------

/// Whether the page draws anything dark on the blue of a note in this rectangle of the document.
fn written(pixels: &(Vec<u8>, u32, u32), left: f64, top: f64, width: f64, height: f64) -> bool {
    let (x, y) = with(|app| app.viewport.canvas_to_screen(left, top));
    let (x, y) = (x.round() as usize, y.round() as usize);
    let mut darkest = 255;
    for row in y..y + height as usize {
        for column in x..x + width as usize {
            darkest = darkest.min(pixels.0[(row * pixels.1 as usize + column) * 4 + 2]);
        }
    }
    darkest < 225
}

fn canvas() -> (Vec<u8>, u32, u32) {
    with(|app| app.render_canvas_rgba().expect("raster"))
}

fn an_empty_note_shows_its_hint_and_its_author() {
    open_design("sticky");
    shell().borrow_mut().choose_tool("STICKY");
    click(point(300.0, 300.0));
    key(Key::Escape);
    let notes = of_kind(NodeType::Sticky);
    assert_eq!(notes.len(), 1);
    let note = node(&notes[0]);
    let at = |field: &scene_graph::types::Field<f64>| field.value().copied().expect("number");
    let (left, top, width, height) = (at(&note.x), at(&note.y), at(&note.width), at(&note.height));
    let (body, author) =
        with(|app| app.document.graph().sticky_sublayers(&notes[0])).expect("note");
    let text = |id: &JsString| node(id).text.value().map(JsString::spelled);
    assert_eq!(text(&body).as_deref(), Some(""), "the hint is not its text");
    let name = text(&author).expect("author");

    // Signed as the comments are.
    shell().borrow_mut().choose_tool("COMMENT");
    click(point(700.0, 500.0));
    window()
        .global::<U4>()
        .invoke_comment_submit_draft("Hello".into());
    assert_eq!(window().global::<U4>().get_comment_card_author(), name);
    key(Key::Escape);
    shell().borrow_mut().choose_tool("SELECT");
    with(|app| app.editor.clear_selection());
    wait(50);

    let half = (width - 20.0, height / 2.0 - 10.0);
    let hint =
        |pixels: &(Vec<u8>, u32, u32)| written(pixels, left + 10.0, top + 10.0, half.0, half.1);
    let signed = |pixels: &(Vec<u8>, u32, u32)| {
        written(pixels, left + 10.0, top + height / 2.0, half.0, half.1)
    };
    let edited = canvas();
    assert!(hint(&edited) && signed(&edited));
    shell().borrow_mut().set_language("ja");
    let japanese = canvas();
    shell().borrow_mut().set_language("en");
    assert!(hint(&japanese));
    assert!(japanese.0 != edited.0, "in the language chosen");
    assert!(canvas().0 == edited.0);

    // An export has the name and no hint.
    let png = with(|app| app.render_viewport_png().expect("export"));
    let file = temp_dir().join("sticky.png");
    std::fs::write(&file, png).expect("write");
    let exported = slint::Image::load_from_path(&file).expect("png");
    let exported = exported.to_rgba8().expect("pixels");
    let exported = (
        exported.as_bytes().to_vec(),
        exported.width(),
        exported.height(),
    );
    assert!(!hint(&exported) && signed(&exported));

    // So has a preview of the page, and of a frame.
    play();
    let played = canvas();
    assert!(!hint(&played) && signed(&played));
    key(Key::Escape);
    assert!(hint(&canvas()));
    let frame = add(
        "FRAME",
        &page(),
        r#"{"name":"Board","x":100,"y":100,"width":600,"height":500,"fills":[]}"#,
    );
    with(|app| {
        let graph = app.document.graph_mut();
        graph.reparent_node(&notes[0], &frame).expect("reparent");
    });
    actual_size();
    assert!(hint(&canvas()));
    play();
    actual_size();
    let played = canvas();
    assert!(!hint(&played) && signed(&played));
    key(Key::Escape);
}

fn layer_names() -> Vec<String> {
    let layers = window().global::<Panels>().get_layers();
    layers.iter().map(|row| row.name.to_string()).collect()
}

fn a_connector_is_listed_while_it_is_drawn() {
    open_design("connector");
    let listed = || layer_names().iter().any(|name| name == "Connector line");
    shell().borrow_mut().choose_tool("CONNECTOR");
    press(point(200.0, 200.0));
    assert!(!listed());
    move_to(point(260.0, 240.0));
    move_to(point(400.0, 320.0));
    assert!(listed());
    // Dropped before its release it is gone.
    key(Key::Escape);
    release(point(400.0, 320.0));
    assert!(!listed());

    shell().borrow_mut().choose_tool("CONNECTOR");
    drag(point(200.0, 200.0), point(400.0, 320.0));
    assert!(listed());
    let connector = of_kind(NodeType::Connector).remove(0);
    let label = with(|app| {
        let graph = app.document.graph();
        let children = graph.get_children(&connector);
        let found = children.iter().find(|id| {
            graph
                .node(id)
                .is_some_and(|node| graph.labelled_connector(node).is_some())
        });
        found.cloned().expect("label")
    });
    let width = || node(&label).width.value().copied().expect("width");
    let own = width();

    // Its label has the size of its hint while it is typed into, and only then.
    let start = |id: &JsString| {
        with(|app| {
            let App {
                document,
                editor,
                input,
                ..
            } = app;
            input.start_text_editing(editor, document.graph(), id);
        });
        shell().borrow_mut().refresh_canvas_ui();
    };
    start(&label);
    assert!(width() > 0.0 && width() != own, "{} {own}", width());
    with(|app| app.commit_text().expect("commit"));
    shell().borrow_mut().refresh_canvas_ui();
    assert_eq!(width(), own);
}

// -- all of it ------------------------------------------------------------------------------------

/// Slint's testing platform belongs to one thread, so the scenes run one after another in a single
/// test; every failing one is named.
#[test]
fn what_the_web_app_had_first() {
    std::fs::create_dir_all(temp_dir()).expect("dir");
    let scenes: &[(&str, fn())] = &[
        ("new-text", new_text_is_kept_by_every_copy),
        ("font", a_dropped_font_is_saved_in_the_file),
        ("beside", a_press_beside_the_picker_reaches_the_canvas),
        ("beside tool", a_tool_button_works_beside_the_picker),
        ("publish keys", tab_stays_in_the_publish_dialog),
        ("dialog keys", tab_stays_in_the_other_dialogs),
        ("loupe", the_loupe_follows_the_eyedropper),
        ("tools", hidden_tools_are_shown_from_the_settings),
        ("comments", comments_have_their_line_height_and_language),
        ("controls in a frame", controls_answer_in_a_playing_frame),
        (
            "controls on a page",
            controls_answer_on_a_page_without_frames,
        ),
        ("sticky note", an_empty_note_shows_its_hint_and_its_author),
        ("connector", a_connector_is_listed_while_it_is_drawn),
    ];
    let only = std::env::var("LEFT_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenes
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, scene)| std::panic::catch_unwind(scene).is_err())
        .map(|(name, _)| *name)
        .collect();
    std::fs::remove_dir_all(temp_dir()).expect("clean");
    assert!(failed.is_empty(), "failed: {failed:#?}");
}
