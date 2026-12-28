//! The panels at the sides on Slint's testing backend: the layer tree with thousands of layers and its search, the parts
//! behind the "..." menu, the layout picture, the bar at the selection, the code and the export card.

use std::time::{Duration, Instant};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    ExportState, ExportUi, Frame, MainWindow, MenuModel, Modifiers, Num, Panels, PointerKind,
    Props, Proto, SH, SelectionBarUi, U4, U9, headless_app, headless_shell, headless_window,
    open_headless_session,
};
use scene_graph::types::{JsString, decode_node_patch};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

type Bounds = (f32, f32, f32, f32);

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

fn press(x: f32, y: f32) {
    move_to(x, y);
    send(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
}

fn release(x: f32, y: f32) {
    send(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
}

/// The controls with this name that take room, whatever their role is.
fn boxes(label: &str) -> Vec<Bounds> {
    let window = window();
    ElementHandle::find_by_accessible_label(&*window, label)
        .filter(|element| {
            !matches!(
                element.accessible_role(),
                None | Some(AccessibleRole::None | AccessibleRole::Text)
            )
        })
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
    !boxes(label).is_empty()
}

fn click(label: &str) {
    let (x, y) = middle(
        *boxes(label)
            .first()
            .unwrap_or_else(|| panic!("no control {label:?}")),
    );
    press(x, y);
    release(x, y);
    wait(50);
}

/// A new design with these layers on its page, each a kind and its values as JSON.
fn page_with(layers: &[(&str, &str)]) -> Vec<JsString> {
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");
    let ids = {
        let app = headless_app().expect("app");
        let mut app = app.borrow_mut();
        let page = app.page_id.clone();
        layers
            .iter()
            .map(|(kind, values)| {
                let patch = decode_node_patch(values).expect("values");
                app.document
                    .graph_mut()
                    .create_node(kind, &page, &patch)
                    .expect("a layer")
            })
            .collect()
    };
    shell.borrow_mut().refresh_panels(true);
    wait(50);
    ids
}

fn select(ids: &[JsString]) {
    let app = headless_app().expect("app");
    app.borrow_mut().editor.set_selected_ids(ids.to_vec());
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .refresh_panels(true);
    wait(50);
}

const STACK: (&str, &str) = (
    "FRAME",
    r#"{"name":"Stack","x":420,"y":260,"width":200,"height":120,"layoutMode":"HORIZONTAL","itemSpacing":8,"paddingTop":16,"paddingBottom":16,"paddingLeft":24,"paddingRight":24}"#,
);
const FRAME: (&str, &str) = (
    "FRAME",
    r#"{"name":"Card","x":420,"y":260,"width":100,"height":80}"#,
);
const BOX: (&str, &str) = (
    "RECTANGLE",
    r#"{"name":"Box","x":420,"y":260,"width":100,"height":80}"#,
);

fn undo_steps() -> usize {
    let app = headless_app().expect("app");
    let app = app.borrow();
    (0..)
        .take_while(|depth| app.editor.undo.peek_undo(f64::from(*depth)).is_some())
        .count()
}

// -- scenarios ------------------------------------------------------------------------------------

fn ten_thousand_layers_make_only_the_rows_on_the_screen() {
    let names: Vec<String> = (0..10_000)
        .map(|at| format!(r#"{{"name":"Layer {at}","x":0,"y":0,"width":10,"height":10}}"#))
        .collect();
    let layers: Vec<(&str, &str)> = names
        .iter()
        .map(|values| ("RECTANGLE", values.as_str()))
        .collect();
    page_with(&layers);
    let window = window();
    let panels = window.global::<Panels>();
    assert_eq!(panels.get_layers().row_count(), 10_000);
    let rows = || ElementHandle::find_by_element_type_name(&*window, "LayerRow").count();
    let made = rows();
    assert!((5..60).contains(&made), "{made} rows exist");
    // The top row is the layer drawn last; scrolled far down others stand in the same rows.
    assert!(shows("Layer 9999 Lock Hide"));
    let start = Instant::now();
    for step in 1..=200_u16 {
        panels.set_layers_scroll(-340.0 * f32::from(step));
        wait(10);
    }
    let each = start.elapsed() / 200;
    println!("SCROLL {each:?} for ten rows of ten thousand");
    assert!(
        shows("Layer 7999 Lock Hide"),
        "row 2000 shows after 68,000 px"
    );
    assert!(!shows("Layer 9999 Lock Hide"));
    assert!(rows() < 60);
}

/// A drag tells each of its moves to the panels: the list is not made again for them, and only the row of a layer whose
/// outline changes is touched.
fn a_drag_leaves_the_rows_of_the_layers() {
    let away = r#"{"name":"Card","x":420,"y":60,"width":100,"height":80}"#;
    let ids = page_with(&[("FRAME", away), BOX]);
    select(&ids[1..]);
    let window = window();
    let panels = window.global::<Panels>();
    let corner = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let view = &app.viewport;
        let (zoom, pan_x, pan_y) = (view.zoom, view.pan_x, view.pan_y);
        move |x: f64, y: f64| (x * zoom + pan_x, y * zoom + pan_y)
    };
    let pointer = |kind, (x, y): (f64, f64)| {
        let shell = headless_shell().expect("shell");
        shell
            .borrow_mut()
            .canvas_pointer(kind, x, y, 0, Modifiers::default());
        wait(10);
    };
    let row = |at| panels.get_layers().row_data(at).expect("a row");
    let (moved, still) = (row(0), row(1));
    assert_eq!([&*moved.name, &*still.name], ["Box", "Card"]);
    let seq = panels.get_layers_seq();
    let menu = window.global::<MenuModel>();
    // Another list of the same rows builds what shows them anew.
    let lists = || {
        (
            (menu.get_titles(), menu.get_shortcuts()),
            (menu.get_enabled(), menu.get_typed_keys()),
            (menu.get_recent_files(), window.get_tools()),
        )
    };
    let listed = lists();

    let x = panels.get_x();
    pointer(PointerKind::Down, corner(470.0, 300.0));
    for step in 1..=5 {
        pointer(
            PointerKind::Move,
            corner(470.0 + 9.0 * f64::from(step), 300.0),
        );
    }
    assert_ne!(panels.get_x(), x, "the numbers follow the drag");
    assert_eq!(panels.get_layers_seq(), seq, "the rows were listed again");
    assert!(row(0) == moved && row(1) == still);
    pointer(PointerKind::Up, corner(515.0, 300.0));
    assert!(lists() == listed, "the menu and the tools got new lists");

    let (seq, place) = (panels.get_layers_seq(), boxes("Selection").len());
    assert_eq!(place, 1);
    let from = {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let node = app.document.graph().node(&ids[1]).expect("the box");
        let at = |of: &scene_graph::types::Field<f64>| *of.value().expect("a number");
        (at(&node.x) + 100.0, at(&node.y) + 80.0)
    };
    let width = panels.get_width();
    pointer(PointerKind::Down, corner(from.0, from.1));
    for step in 1..=5 {
        pointer(
            PointerKind::Move,
            corner(from.0 + 20.0 * f64::from(step), from.1),
        );
    }
    assert_ne!(panels.get_width(), width, "the numbers follow the resize");
    assert_eq!(panels.get_layers_seq(), seq, "the rows were listed again");
    assert!(row(0).icon != moved.icon, "the glyph takes the new outline");
    assert!(row(1) == still);
    pointer(PointerKind::Up, corner(from.0 + 100.0, from.1));
}

/// What only shows under the pointer is not drawn before: a hidden part would be a picture of its own, made again
/// whenever its row changes. The buttons are there all the same.
fn the_buttons_of_a_row_are_drawn_when_the_pointer_comes() {
    page_with(&[FRAME, BOX]);
    move_to(700.0, 500.0);
    let drawn = |label: &str| {
        let window = window();
        let button = ElementHandle::find_by_accessible_label(&*window, label)
            .filter(|found| found.accessible_role() == Some(AccessibleRole::Button))
            .find(|found| found.size().width == 22.0)
            .unwrap_or_else(|| panic!("no button {label:?}"));
        button
            .query_descendants()
            .match_inherits("Glyph")
            .find_all()
            .len()
    };
    assert_eq!([drawn("Lock"), drawn("Hide")], [0, 0]);
    let (x, y) = middle(boxes("Box Lock Hide")[0]);
    move_to(x, y);
    assert_eq!([drawn("Lock"), drawn("Hide")], [1, 1]);
    click("Lock");
    move_to(700.0, 500.0);
    assert_eq!(drawn("Unlock"), 1, "a locked layer shows it");
    click("Unlock");
    move_to(700.0, 500.0);
    assert_eq!([drawn("Lock"), drawn("Hide")], [0, 0]);
}

fn the_search_keeps_the_way_to_what_it_finds() {
    let ids = page_with(&[STACK, BOX]);
    {
        let app = headless_app().expect("app");
        let patch = decode_node_patch(r#"{"name":"Add to bag","text":"Add"}"#).expect("values");
        let mut app = app.borrow_mut();
        app.document
            .graph_mut()
            .create_node("TEXT", &ids[0], &patch)
            .expect("a text");
    }
    let window = window();
    let panels = window.global::<Panels>();
    let names = || -> Vec<String> {
        panels
            .get_layers()
            .iter()
            .map(|row| row.name.to_string())
            .collect()
    };
    panels.invoke_search_layers("BAG".into());
    wait(20);
    assert_eq!(names(), ["Stack", "Add to bag"]);
    panels.invoke_search_layers("nothing like it".into());
    wait(20);
    assert!(names().is_empty());
    panels.invoke_search_layers("".into());
    wait(20);
    assert_eq!(names(), ["Box", "Stack"]);
}

fn a_part_shows_when_asked_for_or_in_use() {
    let ids = page_with(&[BOX]);
    select(&ids);
    let window = window();
    let props = window.global::<Props>();
    assert!(!props.get_look() && !shows("Opacity of layer"));
    let shell = headless_shell().expect("shell");
    let entry = |label: &str| {
        shell
            .borrow()
            .props_menu_entries()
            .into_iter()
            .find(|entry| entry.label == label)
            .unwrap_or_else(|| panic!("no entry {label:?}"))
    };
    assert_eq!(entry("Appearance").checked, Some(false));
    // Half see-through: the part shows by itself and cannot be hidden.
    window
        .global::<Panels>()
        .invoke_field("opacity".into(), "50".into());
    wait(20);
    assert!(props.get_look());
    assert!(entry("Appearance").checked == Some(true) && entry("Appearance").disabled);
    window
        .global::<Panels>()
        .invoke_field("opacity".into(), "100".into());
    wait(20);
    assert!(!props.get_look());
    // Asked for, it stays with every layer.
    shell.borrow_mut().toggle_part("look");
    assert!(props.get_look());
    select(&[]);
    select(&ids);
    assert!(props.get_look());
    shell.borrow_mut().toggle_part("look");
    assert!(!props.get_look());
}

/// A value that follows a variable shows its part, as a value of its own does.
fn a_part_shows_when_it_follows_a_variable() {
    let bound = |values: &str, path: &str| {
        let bound = format!(r#""boundVariables":{{"{path}":"some-id"}}}}"#);
        format!("{},{bound}", values.trim_end_matches('}'))
    };
    let opacity = bound(BOX.1, "opacity");
    let padding = bound(STACK.1, "paddingLeft");
    let gap = bound(STACK.1, "itemSpacing");
    let ids = page_with(&[
        BOX,
        (BOX.0, &opacity),
        STACK,
        (STACK.0, &padding),
        (STACK.0, &gap),
    ]);
    let window = window();
    let props = window.global::<Props>();
    let shown = ids.iter().map(|id| {
        select(std::slice::from_ref(id));
        (props.get_look(), props.get_layout_details())
    });
    assert_eq!(
        shown.collect::<Vec<_>>(),
        [
            (false, false),
            (true, false),
            (false, false),
            (false, true),
            (false, true)
        ]
    );
}

/// What is made or looked for stands in the middle of what the panels leave free, and a zoom keeps
/// what stood there.
fn what_is_new_or_looked_for_lands_beside_the_panels() {
    let ids = page_with(&[(
        "COMPONENT",
        r#"{"name":"Button","x":3000,"y":2000,"width":100,"height":80}"#,
    )]);
    let window = window();
    let frame = window.global::<Frame>();
    // With one panel folded the two middles are far apart.
    frame.set_right_open(false);
    wait(400);
    let free = (
        f64::from(frame.get_free_x() + frame.get_free_width() / 2.0 - window.get_canvas_x()),
        f64::from(frame.get_free_y() + frame.get_free_height() / 2.0 - window.get_canvas_y()),
    );
    let app = headless_app().expect("app");
    let canvas = {
        let app = app.borrow();
        (app.viewport.width / 2.0, app.viewport.height / 2.0)
    };
    assert!(
        (free.0 - canvas.0).abs() > 50.0,
        "the panels leave the same middle: {free:?}"
    );
    // Where the middle of a layer stands in the canvas.
    let place = |id: &JsString| {
        let app = app.borrow();
        let node = app.document.graph().node(id).expect("layer");
        let size = |value: Option<&f64>| value.copied().unwrap_or_default() / 2.0;
        let (x, y) = app.document.graph().absolute_position_of(node);
        (
            app.viewport.pan_x + (x + size(node.width.value())) * app.viewport.zoom,
            app.viewport.pan_y + (y + size(node.height.value())) * app.viewport.zoom,
        )
    };
    let stands_free = |id: &JsString, what: &str| {
        let at = place(id);
        assert!(
            (at.0 - free.0).abs() < 1.0 && (at.1 - free.1).abs() < 1.0,
            "{what}: {at:?} is not {free:?}"
        );
    };
    window
        .global::<U9>()
        .invoke_focus_asset(String::from_utf16_lossy(&ids[0].0).into());
    stands_free(&ids[0], "go to component");
    window.global::<SH>().invoke_zoom_action("zoom-200".into());
    assert!((app.borrow().viewport.zoom - 2.0).abs() < 1e-9);
    stands_free(&ids[0], "zoom to 200%");
    window
        .global::<Panels>()
        .invoke_action("preset-create:iphone-16".into());
    let made = app.borrow().editor.state.selected_ids[0].clone();
    assert_ne!(made, ids[0]);
    stands_free(&made, "a frame of a preset");
    frame.set_right_open(true);
    wait(400);
}

fn a_drag_in_the_layout_picture_is_one_undo_step() {
    let ids = page_with(&[STACK]);
    select(&ids);
    let padding = || {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let node = app.document.graph().node(&ids[0]).expect("stack").clone();
        (
            node.padding_left.value().copied(),
            node.item_spacing.value().copied(),
        )
    };
    let before = undo_steps();
    let (x, y) = middle(boxes("Left padding")[0]);
    press(x, y);
    for step in 1..=5_u8 {
        move_to(x + 2.0 * f32::from(step), y);
    }
    release(x + 10.0, y);
    wait(50);
    let (left, gap) = padding();
    assert!(left > Some(24.0), "the padding follows the drag: {left:?}");
    assert_eq!(gap, Some(8.0));
    assert_eq!(undo_steps(), before + 1, "one step");
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .dispatch("edit.undo");
    assert_eq!(padding().0, Some(24.0));
    // Typing works too.
    click("Horizontal gap");
    for text in ["2", "0", "\n"] {
        send(WindowEvent::KeyPressed { text: text.into() });
        send(WindowEvent::KeyReleased { text: text.into() });
    }
    wait(50);
    assert_eq!(padding().1, Some(20.0));
}

/// The buttons that show under the pointer leave the middle of a side to its number.
fn the_middle_of_a_side_is_its_number() {
    let ids = page_with(&[BOX]);
    select(&ids);
    let side = |label: &str| {
        let app = headless_app().expect("app");
        let app = app.borrow();
        let node = app.document.graph().node(&ids[0]).expect("box");
        let side = if label == "Width" {
            &node.width
        } else {
            &node.height
        };
        side.value().copied().expect("a size")
    };
    for label in ["Width", "Height"] {
        let before = side(label);
        let (x, y) = middle(boxes(label)[0]);
        let x = x + 5.0;
        move_to(x, y);
        wait(300);
        press(x, y);
        move_to(x + 20.0, y);
        release(x + 20.0, y);
        wait(50);
        assert_eq!(side(label), before + 20.0, "{label} follows the drag");
        press(x, y);
        release(x, y);
        wait(50);
        let window = window();
        assert!(window.global::<Num>().get_editing(), "{label} is edited");
        let text = slint::SharedString::from(slint::platform::Key::Escape);
        send(WindowEvent::KeyPressed { text: text.clone() });
        send(WindowEvent::KeyReleased { text });
        move_to(700.0, 700.0);
        wait(300);
    }
}

fn the_bar_stands_beside_the_selection_and_goes_while_it_is_dragged() {
    let ids = page_with(&[BOX]);
    select(&ids);
    let window = window();
    let bar = window.global::<SelectionBarUi>();
    headless_shell()
        .expect("shell")
        .borrow()
        .follow_selection_bar();
    assert!(bar.get_shown());
    let over = |bounds: Bounds| {
        let (x, y, w, h) = (bar.get_x(), bar.get_y(), bar.get_width(), bar.get_height());
        bounds.0 < x + w && x < bounds.0 + bounds.2 && bounds.1 < y + h && y < bounds.1 + bounds.3
    };
    let place = boxes("Selection")[0];
    assert!(!over(place), "the bar {place:?} covers the selection");
    let (x, y) = (bar.get_x() + 50.0, bar.get_y() + 40.0);
    press(x, y);
    move_to(x + 20.0, y + 20.0);
    move_to(x + 40.0, y + 30.0);
    headless_shell()
        .expect("shell")
        .borrow()
        .follow_selection_bar();
    assert!(!bar.get_shown(), "it steps aside while the layer moves");
    release(x + 40.0, y + 30.0);
    headless_shell()
        .expect("shell")
        .borrow()
        .follow_selection_bar();
    assert!(bar.get_shown());
    select(&[]);
    assert!(!bar.get_shown());
}

/// The canvas writes a frame's name over it; the bar stands over the name.
fn the_bar_leaves_the_name_of_a_frame_free() {
    let ids = page_with(&[BOX, FRAME]);
    let lowest = |id: &JsString| {
        select(std::slice::from_ref(id));
        let (_, y, _, height) = boxes("Selection")[0];
        y + height
    };
    let (over_box, over_frame) = (lowest(&ids[0]), lowest(&ids[1]));
    // The name is 11px high, 8px over the frame.
    assert!(over_box - over_frame >= 13.0, "{over_box} and {over_frame}");
}

/// A window that starts narrow, or was made narrow, shows the properties once it has room.
fn the_properties_are_filled_when_the_window_grows() {
    let window = window();
    let panels = window.global::<Panels>();
    window
        .window()
        .set_size(slint::LogicalSize::new(760.0, 700.0));
    wait(100);
    assert!(window.global::<Frame>().get_narrow());
    panels.set_page_hex("old".into());
    page_with(&[]);
    assert_eq!(panels.get_page_hex(), "old", "filled while nobody sees it");
    window
        .window()
        .set_size(slint::LogicalSize::new(1440.0, 900.0));
    wait(100);
    assert!(!window.global::<Frame>().get_narrow());
    assert_ne!(panels.get_page_hex(), "old");
}

fn code_comes_in_four_languages_and_for_an_agent() {
    let ids = page_with(&[(
        "RECTANGLE",
        r#"{"name":"Card","x":420,"y":260,"width":100,"height":80,"fills":[{"type":"SOLID","color":{"r":1,"g":0,"b":0,"a":1},"opacity":1,"visible":true}]}"#,
    )]);
    select(&ids);
    let window = window();
    let (panels, code) = (
        window.global::<Panels>(),
        window.global::<pairdraw_desktop::Code>(),
    );
    panels.invoke_choose_properties_tab("code".into());
    let text = |language: &str| {
        code.invoke_choose_language(language.into());
        wait(20);
        assert_eq!(panels.get_code_error(), "", "{language}");
        panels.get_code_text().to_string()
    };
    let (css, tailwind, jsx, html) = (text("css"), text("tailwind"), text("jsx"), text("html"));
    assert!(
        css.contains("width: 100px") && !css.contains("<div"),
        "{css}"
    );
    assert!(
        tailwind.contains("class=") && !tailwind.contains("<style>"),
        "{tailwind}"
    );
    assert!(jsx.contains("<Rectangle"), "{jsx}");
    assert!(html.contains("<style>"), "{html}");
    let value = code.get_values().row_data(0).expect("a value");
    assert_eq!(
        (value.value.as_str(), value.usage.as_str()),
        ("#FF0000", "Fill")
    );
    code.invoke_choose_language("jsx".into());
    code.invoke_copy_for_agent();
    let copied = headless_shell()
        .expect("shell")
        .borrow_mut()
        .u6
        .os_clipboard
        .read_text()
        .expect("read")
        .unwrap_or_default();
    assert!(
        copied.contains("\"Card\" (id ")
            && copied.contains("#FF0000 (Fill)")
            && copied.contains("```jsx"),
        "{copied}"
    );
    panels.invoke_choose_properties_tab("design".into());
}

fn an_interaction_is_set_with_its_words() {
    let ids = page_with(&[
        (
            "FRAME",
            r#"{"name":"Home","x":300,"y":200,"width":100,"height":100}"#,
        ),
        (
            "FRAME",
            r#"{"name":"Detail","x":500,"y":200,"width":100,"height":100}"#,
        ),
    ]);
    select(&ids[..1]);
    let window = window();
    window.global::<Frame>().set_mode("prototype".into());
    let proto = window.global::<Proto>();
    proto.invoke_add();
    wait(20);
    let only = proto.get_only().to_string();
    assert!(
        !only.is_empty(),
        "one interaction has the button at the foot"
    );
    let row = |kind: &str| proto.get_rows().iter().find(|row| row.kind == kind);
    assert_eq!(row("when").expect("when").value, "0");
    proto.invoke_action(format!("when:2:{only}").into());
    wait(20);
    assert_eq!(row("when").expect("when").value, "2");
    proto.invoke_action(format!("motion:1:{only}").into());
    wait(20);
    let curve = row("curve").expect("a fade has a curve");
    assert_eq!(curve.suffix, "300");
    window
        .global::<Panels>()
        .invoke_field(curve.id, "450".into());
    wait(20);
    assert_eq!(row("curve").expect("curve").suffix, "450");
    proto.invoke_action(format!("remove:{only}").into());
    wait(20);
    assert!(row("when").is_none() && proto.get_only().is_empty());
    window.global::<Frame>().set_mode("design".into());
}

fn the_export_card_counts_stops_and_tries_again() {
    let layer = |name: &str, x: u32| {
        format!(r#"{{"name":"{name}","x":{x},"y":200,"width":50,"height":40}}"#)
    };
    let (home, detail, bag) = (layer("Home", 300), layer("Detail", 400), layer("Bag", 500));
    page_with(&[("FRAME", &home), ("FRAME", &detail), ("FRAME", &bag)]);
    let folder = std::env::temp_dir().join(format!("pairdraw-card-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let shell = headless_shell().expect("shell");
    let window = window();
    let ui = window.global::<ExportUi>();
    let states = || -> Vec<ExportState> { ui.get_files().iter().map(|file| file.state).collect() };
    let pick = |path: &std::path::Path| {
        let mut picker = pairdraw_desktop::shell::QueuedFilePicker::default();
        picker
            .folder_queue
            .push_back(path.to_string_lossy().into_owned());
        shell.borrow_mut().file_picker = Box::new(picker);
    };
    window.global::<Props>().invoke_export(900.0, 40.0, 80.0);
    wait(20);
    assert!(ui.get_open() && ui.get_what() == "3 frames");
    assert_eq!(ui.get_main_label(), "Export 3 files");

    // Stopped after the first: that one stays, the others were never written.
    pick(&folder);
    ui.invoke_start();
    assert_eq!(
        states(),
        [
            ExportState::Running,
            ExportState::Waiting,
            ExportState::Waiting
        ]
    );
    assert_eq!(ui.get_main_label(), "Exporting 1 of 3");
    wait(20);
    assert_eq!(states()[0], ExportState::Done);
    ui.invoke_stop();
    wait(200);
    let written = || std::fs::read_dir(&folder).expect("folder").count();
    assert_eq!(written(), 1);
    assert!(!ui.get_running());

    // A folder that is no folder: every file says why, and goes through once it can.
    let blocked = folder.join("blocked");
    std::fs::write(&blocked, b"a file").expect("written");
    pick(&blocked);
    ui.invoke_choose_scale(0);
    ui.invoke_start();
    wait(400);
    assert_eq!(states(), [ExportState::Failed; 3]);
    assert!(ui.get_open() && !ui.get_files().row_data(0).expect("file").detail.is_empty());
    std::fs::remove_file(&blocked).expect("removed");
    std::fs::create_dir(&blocked).expect("a folder now");
    ui.invoke_start();
    wait(400);
    assert!(!ui.get_open(), "all written: the card goes");
    assert_eq!(std::fs::read_dir(&blocked).expect("folder").count(), 3);
    std::fs::remove_dir_all(&folder).expect("removed");
}

fn the_page_says_what_the_file_holds() {
    page_with(&[STACK, BOX]);
    select(&[]);
    let window = window();
    assert_eq!(window.global::<Props>().get_detail(), "1 frame");
    assert_eq!(window.global::<Panels>().get_page_count_label(), "1 page");
    assert!(!window.global::<U4>().get_is_instance());
    assert!(shows("Export page"));

    // The card writes a file for each top layer, and one of them is not a frame.
    window.global::<Props>().invoke_export(900.0, 40.0, 80.0);
    wait(20);
    let card = window.global::<ExportUi>();
    assert_eq!(card.get_what(), "2 layers");
    card.invoke_close();
    wait(20);
}

#[test]
fn the_panels_at_the_sides() {
    open_headless_session(
        None,
        1440.0,
        900.0,
        ui_theme::theme::AppTheme::Dark,
        LocalStorage::memory(),
    )
    .expect("headless");
    let scenarios: [(&str, fn()); 16] = [
        ("tree", ten_thousand_layers_make_only_the_rows_on_the_screen),
        ("drag", a_drag_leaves_the_rows_of_the_layers),
        (
            "buttons",
            the_buttons_of_a_row_are_drawn_when_the_pointer_comes,
        ),
        ("search", the_search_keeps_the_way_to_what_it_finds),
        ("parts", a_part_shows_when_asked_for_or_in_use),
        ("bound", a_part_shows_when_it_follows_a_variable),
        ("free", what_is_new_or_looked_for_lands_beside_the_panels),
        ("picture", a_drag_in_the_layout_picture_is_one_undo_step),
        ("middle", the_middle_of_a_side_is_its_number),
        (
            "bar",
            the_bar_stands_beside_the_selection_and_goes_while_it_is_dragged,
        ),
        ("name", the_bar_leaves_the_name_of_a_frame_free),
        ("grows", the_properties_are_filled_when_the_window_grows),
        ("code", code_comes_in_four_languages_and_for_an_agent),
        ("prototype", an_interaction_is_set_with_its_words),
        ("export", the_export_card_counts_stops_and_tries_again),
        ("page", the_page_says_what_the_file_holds),
    ];
    let only = std::env::var("PANELS_ONLY").unwrap_or_default();
    let failed: Vec<&str> = scenarios
        .iter()
        .filter(|(name, _)| name.contains(&only))
        .filter(|(_, run)| std::panic::catch_unwind(run).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed: {failed:?}");
}
