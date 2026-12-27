//! The paint pickers and what opens them, through real pointer and key events: gradients, images,
//! meshes, the colour panel, effect settings, selection colours, shared styles and dashes. A drag is
//! one undo step, and the steps of flow `ui/UI08` give its recorded documents.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use desktop_media::http::{
    BodyError, HttpClient, HttpError, HttpRequest, RawResponse, ResponseBody,
};
use desktop_media::image_ai::types::ImageAIOrientation;
use i_slint_backend_testing::{
    AccessibleRole as Role, ElementHandle, ElementRoot as _, mock_elapsed_time,
};
use pairdraw_desktop::shell::FilePicker;
use pairdraw_desktop::{
    App, MainWindow, Paint, Panels, StatesUi, U8, headless_app, headless_shell, headless_window,
};
use pairdraw_mcp_host::HttpClientSource;
use scene_graph::types::{
    Color, Effect, Field, Fill, JsString, NodePatch, NoiseType, SceneNode, decode_node_patch,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

// -- driving the window ---------------------------------------------------------------------------

fn window() -> std::rc::Rc<MainWindow> {
    headless_window().expect("window")
}

fn find(label: &str, role: Role, nth: usize) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .filter(|el| el.accessible_role() == Some(role))
        .nth(nth)
}

fn part(label: &str, role: Role, nth: usize) -> ElementHandle {
    find(label, role, nth).unwrap_or_else(|| {
        let window = window();
        let known: Vec<String> = window
            .root_element()
            .query_descendants()
            .find_all()
            .iter()
            .filter(|el| el.accessible_role() == Some(role))
            .filter_map(|el| el.accessible_label().map(Into::into))
            .collect();
        panic!("no {role:?} #{nth} named {label} in {known:?}")
    })
}

/// The last control of a name: a picker comes after the panel under it, which may have its own.
fn last(label: &str, role: Role) -> usize {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .filter(|el| el.accessible_role() == Some(role))
        .count()
        - 1
}

/// A point of an element, `x` and `y` from 0 to 1.
fn at(element: &ElementHandle, x: f32, y: f32) -> LogicalPosition {
    let (origin, size) = (element.absolute_position(), element.size());
    LogicalPosition::new(origin.x + size.width * x, origin.y + size.height * y)
}

fn down(position: LogicalPosition) {
    let button = PointerEventButton::Left;
    window()
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    window()
        .window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
}

fn moved(position: LogicalPosition) {
    window()
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
}

fn up(position: LogicalPosition) {
    let button = PointerEventButton::Left;
    window()
        .window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn tap(position: LogicalPosition) {
    down(position);
    up(position);
}

fn click(label: &str, role: Role) {
    click_nth(label, role, 0);
}

fn panels_action(id: &str) {
    window().global::<Panels>().invoke_action(id.into());
}

fn click_nth(label: &str, role: Role, nth: usize) {
    tap(at(&part(label, role, nth), 0.5, 0.5));
}

fn drag(from: LogicalPosition, to: LogicalPosition) {
    down(from);
    for step in 1..=4u8 {
        let t = f32::from(step) / 4.0;
        moved(LogicalPosition::new(
            from.x + (to.x - from.x) * t,
            from.y + (to.y - from.y) * t,
        ));
    }
    up(to);
}

/// Drags along a slider from one share of its track to another.
fn slide(label: &str, nth: usize, from: f32, to: f32) {
    let track = part(label, Role::Slider, nth);
    drag(at(&track, from, 0.5), at(&track, to, 0.5));
}

fn key(text: impl Into<slint::SharedString>) {
    let text = text.into();
    window()
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window()
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

fn command(letter: &str) {
    let text: slint::SharedString = Key::Control.into();
    window()
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    key(letter);
    window()
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

fn write(text: &str) {
    for letter in text.chars() {
        key(letter);
    }
}

/// Types a number or a hex code into a field and commits it.
fn enter(label: &str, role: Role, nth: usize, text: &str) {
    let field = part(label, role, nth);
    tap(at(&field, 0.3, 0.5));
    command("a");
    write(text);
    key(Key::Return);
}

fn choose(menu: &str, option: &str) {
    choose_from(menu, Role::Combobox, option);
}

fn choose_from(menu: &str, role: Role, option: &str) {
    let window = window();
    click(menu, role);
    let panels = window.global::<Panels>();
    let index = panels
        .get_menu_items()
        .iter()
        .position(|item| item == option)
        .unwrap_or_else(|| panic!("no option {option} in {menu}"));
    panels.invoke_menu_pick(i32::try_from(index).expect("index"));
}

// -- the document -----------------------------------------------------------------------------------

fn with<T>(read: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    read(&mut app)
}

fn layer(kind: &str, x: f64, fields: &str) -> JsString {
    with(|app| {
        let NodePatch(mut patch) = decode_node_patch(&format!(
            r#"{{"x":{x},"y":300,"width":280,"height":180{fields}}}"#
        ))
        .expect("patch");
        let page = app.page_id.clone();
        patch.shrink_to_fit();
        app.document
            .graph_mut()
            .create_node(kind, &page, &NodePatch(patch))
            .expect("node")
    })
}

const ORANGE: &str = r#","fills":[{"type":"SOLID","color":{"r":1,"g":0.36,"b":0.18,"a":1},"opacity":1,"visible":true}]"#;

fn select(ids: &[&JsString]) {
    with(|app| {
        app.editor
            .set_selected_ids(ids.iter().map(|id| (*id).clone()).collect());
    });
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .refresh_panels(true);
}

/// A new document with one selected card, the design panel open.
fn card(fields: &str) -> JsString {
    let shell = headless_shell().expect("shell");
    window().global::<Panels>().invoke_picker_close();
    shell.borrow_mut().dispatch("new");
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    let id = layer("RECTANGLE", 520.0, fields);
    select(&[&id]);
    id
}

fn node(id: &JsString) -> SceneNode {
    with(|app| app.document.graph().node(id).cloned().expect("node"))
}

fn fill(id: &JsString) -> Fill {
    node(id).fills.value().expect("fills")[0].clone()
}

fn stops(fill: &Fill) -> Vec<(f64, Color)> {
    fill.gradient_stops
        .value()
        .into_iter()
        .flatten()
        .map(|stop| (stop.position, stop.color.clone()))
        .collect()
}

fn undo() {
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .dispatch("edit.undo");
}

fn close_to(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.006
}

// -- the flow's recorded documents --------------------------------------------------------------------

/// The fill of the only layer in a recorded checkpoint of flow `ui/UI08`.
fn recorded(checkpoint: usize) -> serde_json::Value {
    let path = format!(
        "{}/../parity/flows/recordings/ui/UI08/doc-{checkpoint}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("recording");
    let doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    doc["nodes"][0]["fills"][0].clone()
}

/// The fill as the flow's dump writes it, on its four decimals.
fn dumped(fill: &Fill) -> serde_json::Value {
    let number = |v: f64| {
        let v = (v * 10_000.0).round() / 10_000.0;
        if v == v.trunc() {
            serde_json::json!(v as i64)
        } else {
            serde_json::json!(v)
        }
    };
    let color = |c: &Color| serde_json::json!({ "a": number(c.a), "b": number(c.b), "g": number(c.g), "r": number(c.r) });
    let m = fill.gradient_transform.value().expect("transform");
    serde_json::json!({
        "type": fill.type_.as_str(),
        "opacity": number(fill.opacity),
        "visible": fill.visible,
        "color": color(&fill.color),
        "gradientStops": stops(fill)
            .iter()
            .map(|(position, c)| serde_json::json!({ "color": color(c), "position": number(*position) }))
            .collect::<Vec<_>>(),
        "gradientTransform": {
            "m00": number(m.m00), "m01": number(m.m01), "m02": number(m.m02),
            "m10": number(m.m10), "m11": number(m.m11), "m12": number(m.m12),
        },
    })
}

fn gradient_flow() {
    let id = card(
        r#","fills":[{"type":"SOLID","color":{"r":0.851,"g":0.851,"b":0.851,"a":1},"opacity":1,"visible":true}]"#,
    );
    let shown = |checkpoint: usize| {
        assert_eq!(
            dumped(&fill(&id)),
            recorded(checkpoint),
            "checkpoint {checkpoint}"
        );
    };
    // Time passes once, as before a person's first press: the frame settles its layout in change
    // handlers, and a press placed before that misses the panel.
    mock_elapsed_time(Duration::from_millis(500));
    click("Fill", Role::Button);
    click("Linear", Role::Button);
    shown(1);
    choose("Gradient type", "Radial");
    shown(2);
    click("Add stop", Role::Button);
    shown(3);
    let handle = part("Gradient stop 2", Role::Slider, 0);
    let from = at(&handle, 0.5, 0.5);
    // The recorded drag went 48 px on a bar of 224; the bar of the redesign is 280 wide.
    drag(from, LogicalPosition::new(from.x - 60.0, from.y));
    shown(4);
    enter("Green", Role::Spinbox, 0, "40");
    shown(5);
    click_nth("Remove gradient stop", Role::Button, 1);
    shown(6);
    key(Key::Escape);
    assert!(!window().global::<Panels>().get_picker_open());
    command("z");
    shown(7);
}

// -- one part each ------------------------------------------------------------------------------------

fn gradient_editor() {
    let window = window();
    let id = card(ORANGE);
    let shell = headless_shell().expect("shell");
    let paint = window.global::<Paint>();
    click("Fill", Role::Button);
    assert!(
        shell.borrow().gradient_edit().is_none(),
        "a solid fill has no stops"
    );
    click("Linear", Role::Button);
    let edit = shell.borrow().gradient_edit().expect("the edited gradient");
    assert_eq!(
        (edit.node, edit.fills, edit.index, edit.stop),
        (id.clone(), true, 0, 0)
    );

    // The list selects a stop, which the colour panel then edits.
    click_nth("Select gradient stop", Role::Button, 1);
    assert_eq!(shell.borrow().gradient_edit().expect("edit").stop, 1);
    let first = stops(&fill(&id))[0].clone();
    enter("Red", Role::Spinbox, 0, "51");
    assert!(close_to(stops(&fill(&id))[1].1.r, 0.2));
    assert_eq!(stops(&fill(&id))[0], first);
    enter("Position", Role::Spinbox, 1, "80");
    enter("Stop color", Role::TextInput, 1, "00ff00");
    enter(
        "Opacity",
        Role::Spinbox,
        last("Opacity", Role::Spinbox),
        "50",
    );
    let second = stops(&fill(&id))[1].clone();
    assert_eq!(second.0, 0.8);
    assert_eq!((second.1.r, second.1.g, second.1.a), (0.0, 1.0, 0.5));

    // Arrows move a focused stop by a percent, with Shift by ten; Delete needs a third stop.
    let handle = part("Gradient stop 2", Role::Slider, 0);
    tap(at(&handle, 0.5, 0.5));
    key(Key::LeftArrow);
    assert!(close_to(stops(&fill(&id))[1].0, 0.79));
    key(Key::Delete);
    assert_eq!(stops(&fill(&id)).len(), 2);

    // A drag previews live and is one step; Escape during it puts the stop back.
    let before = fill(&id);
    let from = at(&part("Gradient stop 2", Role::Slider, 0), 0.5, 0.5);
    down(from);
    moved(LogicalPosition::new(from.x - 60.0, from.y));
    assert!(stops(&fill(&id))[1].0 < 0.6, "the canvas follows the drag");
    key(Key::Escape);
    assert_eq!(fill(&id), before);
    moved(LogicalPosition::new(from.x - 90.0, from.y));
    up(from);
    assert_eq!(fill(&id), before);
    assert!(paint.get_tabs() && window.global::<Panels>().get_picker_open());
    drag(from, LogicalPosition::new(from.x - 60.0, from.y));
    assert_ne!(fill(&id), before);
    undo();
    assert_eq!(fill(&id), before, "one step");

    // Solid again keeps a colour.
    click("Solid", Role::Button);
    assert_eq!(fill(&id).type_.as_str(), "SOLID");
    key(Key::Escape);
}

fn stroke_paints() {
    let id = card(
        r#","strokes":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"weight":12,"opacity":1,"visible":true,"align":"CENTER"}]"#,
    );
    let stroke = || node(&id).strokes.value().expect("strokes")[0].clone();
    click("Stroke", Role::Button);
    click("Linear", Role::Button);
    assert_eq!(stroke().type_.as_str(), "GRADIENT_LINEAR");
    assert_eq!(stroke().gradient_stops.value().map(Vec::len), Some(2));
    assert_eq!(stroke().weight, 12.0);
    // The field shows the weight that is drawn, though `strokeWeight` of the layer is still 1.
    assert_eq!(window().global::<Panels>().get_stroke_weight(), "12");
    assert!(
        !headless_shell()
            .expect("shell")
            .borrow()
            .gradient_edit()
            .expect("edit")
            .fills
    );
    click("Mesh", Role::Button);
    assert_eq!(stroke().type_.as_str(), "MESH");
    click("Image", Role::Button);
    pick(&png(8, 4));
    click("Choose image", Role::Button);
    assert_eq!(stroke().type_.as_str(), "IMAGE");
    assert!(stroke().image_hash.value().is_some());
    key(Key::Escape);
    assert_eq!(
        window()
            .global::<Panels>()
            .get_strokes()
            .row_data(0)
            .expect("row")
            .hex,
        "Image"
    );

    // The dash switch and its fields.
    // Behind the "..." menu.
    panels_action("stroke-settings-toggle");
    assert!(
        find("Dash", Role::Spinbox, 0).is_none(),
        "a solid line has no dash fields"
    );
    click("Dashed stroke", Role::Switch);
    assert_eq!(stroke().dash_pattern.value(), Some(&vec![6.0, 6.0]));
    enter("Dash", Role::Spinbox, 0, "0");
    enter("Gap", Role::Spinbox, 0, "3");
    assert_eq!(stroke().dash_pattern.value(), Some(&vec![1.0, 3.0]));
    click("Dashed stroke", Role::Switch);
    assert_eq!(stroke().dash_pattern.value(), Some(&Vec::new()));
    undo();
    assert_eq!(stroke().dash_pattern.value(), Some(&vec![1.0, 3.0]));
    // Behind the "..." menu.
    panels_action("stroke-settings-toggle");
}

struct Picks(String);

impl FilePicker for Picks {
    fn pick_open(&mut self) -> Option<String> {
        Some(self.0.clone())
    }
    fn pick_save(&mut self, _name: &str) -> Option<String> {
        None
    }
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(width, height);
    pixels
        .make_mut_slice()
        .fill(slint::Rgba8Pixel::new(30, 120, 220, 255));
    pairdraw_desktop::render::encode_rgba_png(pixels.as_bytes(), width, height).expect("png")
}

/// The next file dialog answers with a file of these bytes.
fn pick(bytes: &[u8]) {
    let path = std::env::temp_dir().join(format!("pairdraw-paint-{}.png", std::process::id()));
    std::fs::write(&path, bytes).expect("write");
    headless_shell().expect("shell").borrow_mut().file_picker =
        Box::new(Picks(path.to_string_lossy().into_owned()));
}

#[derive(Clone)]
struct Web(Vec<u8>);

impl HttpClientSource for Web {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(self.clone())
    }
}

impl HttpClient for Web {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        let found = request.url.ends_with("/photo.png");
        Ok(RawResponse {
            status: if found { 200 } else { 404 },
            status_text: String::new(),
            url: request.url.clone(),
            headers: Vec::new(),
            body: Box::new(Bytes(if found { self.0.clone() } else { Vec::new() })),
        })
    }
}

struct Bytes(Vec<u8>);

impl ResponseBody for Bytes {
    fn read_bounded(&mut self, _max: usize) -> Result<Vec<u8>, BodyError> {
        Ok(std::mem::take(&mut self.0))
    }
}

fn image_picker() {
    let window = window();
    let id = card(ORANGE);
    let shell = headless_shell().expect("shell");
    let paint = window.global::<Paint>();
    {
        let mut shell = shell.borrow_mut();
        shell.set_media_sync(true);
        shell.set_media_http(Arc::new(Web(png(40, 10))));
    }
    let load = |text: &str| {
        let field = part("Image URL", Role::TextInput, 0);
        tap(at(&field, 0.5, 0.5));
        command("a");
        write(text);
        click("Load", Role::Button);
        paint.get_url_error().to_string()
    };
    click("Fill", Role::Button);
    click("Image", Role::Button);
    assert!(load("not an address").starts_with("Enter a full address"));
    assert_eq!(
        load("https://a.test/gone.png"),
        "The server answered 404, so no image was loaded."
    );
    assert!(load("data:text/plain,hello").starts_with("That address serves no PNG"));
    assert_eq!(load("https://a.test/photo.png"), "");
    let photo = fill(&id);
    assert_eq!(photo.type_.as_str(), "IMAGE");
    assert!(paint.get_has_image() && paint.get_names_image());
    assert_eq!(
        part("Load", Role::Button, 0).accessible_enabled(),
        Some(true)
    );

    // The well's button replaces it, in a step of its own.
    pick(&png(20, 20));
    moved(at(&part("Image", Role::Groupbox, 0), 0.5, 0.1));
    click("Replace", Role::Button);
    assert_ne!(fill(&id).image_hash, photo.image_hash);
    undo();
    assert_eq!(fill(&id), photo);
    drop_on_well(&id);

    // Modes: a crop starts as the Fill framing, Stretch is the whole image.
    choose("Image scale mode", "Crop");
    let window_of = fill(&id).image_transform.value().cloned().expect("crop");
    assert!(
        window_of.m00 < 1.0 && window_of.m11 == 1.0,
        "a wide image is cut at its sides"
    );
    assert!(!paint.get_image_turns());
    choose("Image scale mode", "Stretch");
    assert_eq!(
        fill(&id).image_transform.value().map(|m| (m.m00, m.m11)),
        Some((1.0, 1.0))
    );
    assert_eq!(paint.get_image_mode(), "Stretch");
    choose("Image scale mode", "Tile");
    enter("Tile scale", Role::Spinbox, 0, "50");
    assert_eq!(fill(&id).scale.value(), Some(&0.5));
    click_nth("Rotate 90°", Role::Button, last("Rotate 90°", Role::Button));
    assert_eq!(fill(&id).image_rotation.value(), Some(&90.0));

    // An adjustment is one step, and lands on 0 near the middle.
    let before = fill(&id);
    slide("Exposure", 0, 0.5, 0.9);
    let exposure = |fill: &Fill| {
        fill.filters
            .value()
            .and_then(|f| f.exposure.value().copied())
    };
    assert!(exposure(&fill(&id)).expect("exposure") > 0.7);
    slide("Exposure", 0, 0.9, 0.51);
    assert_eq!(exposure(&fill(&id)), Some(0.0));
    undo();
    undo();
    assert_eq!(fill(&id), before);
    assert!(paint.get_can_crop() && find("Crop image", Role::Button, 0).is_some());
    key(Key::Escape);
    assert!(!window.global::<U8>().get_photo_open());
}

/// Files dropped on the image well: the first PNG, JPEG or WebP fills, the rest is left alone.
fn drop_on_well(id: &JsString) {
    let window = window();
    let shell = headless_shell().expect("shell");
    let paint = window.global::<Paint>();
    let dir = std::env::temp_dir().join(format!("pairdraw-drop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = |name: &str, bytes: &[u8]| {
        let path = dir.join(name);
        std::fs::write(&path, bytes).expect("write");
        path
    };
    let files = [
        file("notes.txt", b"hello"),
        file("Dropped.PNG", &png(20, 30)),
        file("later.png", &png(8, 8)),
    ];
    pairdraw_desktop::snapshot_headless_with_overlays(1.0).expect("frame");
    let center = at(&part("Image", Role::Groupbox, 0), 0.5, 0.5);
    let well = Some((center.x, center.y));
    let beside = Some((center.x, center.y + 200.0));
    let before = fill(id);
    shell.borrow_mut().files_dragged(&files, beside);
    assert!(!paint.get_well_dragging());
    let left = shell.borrow_mut().files_dropped(&files, beside);
    assert_eq!(left, files.to_vec());
    assert_eq!(fill(id), before, "a drop beside the well is not the well's");
    shell.borrow_mut().files_dragged(&files[..1], well);
    assert!(!paint.get_well_dragging(), "no image is dragged");
    shell.borrow_mut().files_dragged(&files, well);
    assert!(paint.get_well_dragging());
    let left = shell.borrow_mut().files_dropped(&files, well);
    assert_eq!(left, files[..1].to_vec());
    assert!(!paint.get_well_dragging());
    let filled = fill(id).image_hash.value().map(ToString::to_string);
    assert_eq!(filled, Some(sg_images::compute_image_hash(&png(20, 30))));
    undo();
    assert_eq!(&fill(id), &before, "one step");
    std::fs::remove_dir_all(&dir).expect("clean");
}

fn mesh_editor() {
    let id = card(ORANGE);
    click("Fill", Role::Button);
    click("Mesh", Role::Button);
    assert_eq!(fill(&id).type_.as_str(), "MESH");
    enter("Columns", Role::Spinbox, 0, "2");
    enter("Rows", Role::Spinbox, 0, "2");
    let points = || window().global::<Paint>().get_points().row_count();
    assert_eq!(points(), 9);
    click("Mesh point 5", Role::Button);
    let before = fill(&id);
    enter("Red", Role::Spinbox, 0, "0");
    assert_ne!(fill(&id), before);
    undo();
    assert_eq!(fill(&id), before);
    let columns = Role::Spinbox;
    enter("Columns", columns, 0, "9");
    assert_eq!(points(), 15, "four columns at most");
    key(Key::Escape);
}

fn color_panel() {
    let window = window();
    let id = card(ORANGE);
    let paint = window.global::<Paint>();
    click("Fill", Role::Button);
    let before = fill(&id);
    let area = part("Saturation, Brightness", Role::Slider, 0);
    drag(at(&area, 0.5, 0.5), at(&area, 1.0, 0.0));
    let picked = fill(&id).color;
    assert!(
        close_to(picked.r, 1.0) && close_to(picked.b, 0.0),
        "{picked:?}"
    );
    assert_eq!((paint.get_area_x(), paint.get_area_y()), (1.0, 1.0));
    undo();
    assert_eq!(fill(&id), before);
    // A paint shows its code first; a code nothing can read changes nothing.
    assert_eq!(paint.get_format(), "hex");
    enter("Hex color", Role::TextInput, 0, "#c98a4b");
    let coffee = fill(&id).color;
    assert!(close_to(coffee.r, 0.788) && close_to(coffee.g, 0.541) && close_to(coffee.b, 0.294));
    enter("Hex color", Role::TextInput, 0, "nothing");
    assert_eq!(fill(&id).color, coffee);
    undo();
    assert_eq!(fill(&id), before);
    choose("Color model", "RGB");
    // A colour from elsewhere puts the thumb at its HSL saturation; the arrows go on from there.
    enter("Red", Role::Spinbox, 0, "153");
    enter("Green", Role::Spinbox, 0, "54");
    enter("Blue", Role::Spinbox, 0, "28");
    tap(at(&part("Green", Role::Spinbox, 0), 0.3, 0.5));
    key(Key::UpArrow);
    assert!(
        (paint.get_area_x() - 0.69).abs() < 0.001,
        "{}",
        paint.get_area_x()
    );
    assert!(
        (paint.get_area_y() - 0.6).abs() < 0.001,
        "{}",
        paint.get_area_y()
    );
    for _ in 0..4 {
        undo();
    }
    assert_eq!(fill(&id), before);
    slide("Hue", 0, 0.1, 0.5);
    let hue = fill(&id).color;
    assert!(
        hue.r < hue.g && hue.r < hue.b,
        "a half turn from orange is blue: {hue:?}"
    );
    undo();
    slide("Alpha", 0, 0.95, 0.5);
    assert!((fill(&id).color.a - 0.5).abs() < 0.02 || (fill(&id).opacity - 0.5).abs() < 0.02);
    undo();
    assert_eq!(fill(&id), before);

    choose("Color model", "HSL");
    slide("Lightness", 0, 0.5, 1.0);
    assert!(
        close_to(fill(&id).color.g, 1.0),
        "white: {:?}",
        fill(&id).color
    );
    undo();
    choose("Color model", "HSB");
    slide("Brightness", 0, 0.9, 0.0);
    assert!(
        close_to(fill(&id).color.r, 0.0),
        "black: {:?}",
        fill(&id).color
    );
    undo();
    assert_eq!(fill(&id), before);

    // OkHCL is stored with the layer; a colour outside the preview's gamut says so.
    choose("Color model", "OkHCL");
    assert_eq!(paint.get_space(), "srgb");
    assert_eq!(paint.get_clipped(), "");
    slide("Chroma", 0, 0.5, 1.0);
    assert_eq!(paint.get_clipped(), "Clipped to srgb preview gamut");
    key(Key::Escape);
    click("Fill", Role::Button);
    assert_eq!(paint.get_format(), "okhcl", "the layer keeps its format");
    key(Key::Escape);

    // Keys move a focused slider.
    let id = card(ORANGE);
    click("Fill", Role::Button);
    tap(at(&part("Hue", Role::Slider, 0), 0.5, 0.5));
    let now = fill(&id).color;
    key(Key::RightArrow);
    assert_ne!(fill(&id).color, now);
    key(Key::Escape);

    // A Display P3 document shows the notice until it is dismissed.
    assert!(!window.global::<StatesUi>().get_notice());
    with(|app| app.document.graph_mut().document_color_space = JsString::from("display-p3"));
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .refresh_panels(true);
    assert!(window.global::<StatesUi>().get_notice());
    click("Dismiss", Role::Button);
    assert!(!window.global::<StatesUi>().get_notice());
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .refresh_panels(true);
    assert!(!window.global::<StatesUi>().get_notice());
}

fn effect_settings() {
    let window = window();
    let id = card(ORANGE);
    let effect = || node(&id).effects.value().expect("effects")[0].clone();
    click("Add effect", Role::Button);
    click("Expand effect settings", Role::Button);
    click("Edit color", Role::Button);
    let paint = window.global::<Paint>();
    assert!(!paint.get_tabs(), "a shadow has one colour");
    let before = effect();
    slide("Alpha", 0, 0.25, 1.0);
    let Effect::ShadowEffect(shadow) = effect() else {
        panic!("a shadow")
    };
    assert_eq!(shadow.color.a, 1.0);
    undo();
    assert_eq!(effect(), before, "one step");
    key(Key::Escape);

    choose("Effect type", "Noise");
    let noise = || match effect() {
        Effect::NoiseEffect(noise) => noise,
        other => panic!("noise, not {other:?}"),
    };
    enter("Noise size", Role::Spinbox, 0, "3");
    assert_eq!(
        (noise().noise.noise_size.x, noise().noise.noise_size.y),
        (3.0, 3.0)
    );
    enter("Density", Role::Spinbox, 0, "40");
    assert!(close_to(noise().noise.density, 0.4));
    enter("Noise", Role::TextInput, 0, "ff0000");
    assert_eq!((noise().color.r, noise().color.a), (1.0, 0.25));
    click("Duo", Role::RadioButton);
    assert_eq!(noise().noise.noise_type, NoiseType::Duotone);
    click("Edit color", Role::Button);
    enter("Blue", Role::Spinbox, 0, "255");
    assert_eq!(noise().color.b, 1.0);
    key(Key::Escape);
    click("Multi", Role::RadioButton);
    assert!(
        find("Edit color", Role::Button, 0).is_none(),
        "many colours have no swatch"
    );
    enter(
        "Opacity",
        Role::Spinbox,
        last("Opacity", Role::Spinbox),
        "30",
    );
    assert_eq!(noise().noise.opacity.value(), Some(&0.3));
    undo();
    undo();
    assert_eq!(noise().noise.noise_type, NoiseType::Duotone);

    choose("Effect type", "Texture");
    let texture = || match effect() {
        Effect::TextureEffect(texture) => texture,
        other => panic!("texture, not {other:?}"),
    };
    enter("Size", Role::Spinbox, 0, "7");
    // The effects stand above the corners, which have a radius of their own.
    enter("Radius", Role::Spinbox, 0, "9");
    click("Clip to shape", Role::Checkbox);
    let now = texture();
    assert_eq!(
        (
            now.texture.noise_size.x,
            now.radius,
            now.texture.clip_to_shape
        ),
        (7.0, 9.0, true)
    );
}

/// The picker's number fields (`usePickerGesture`): a drag across one is one step, a typed number
/// is a step for every digit that shows, and Escape sends the value it started with.
fn number_fields() {
    let id = card(ORANGE);
    let steps = || with(|app| app.editor.undo.changes());
    let start = fill(&id);
    click("Fill", Role::Button);
    choose("Color model", "RGB");
    let before = steps();
    let field = part("Hue", Role::Spinbox, 0);
    let from = at(&field, 0.3, 0.5);
    drag(from, LogicalPosition::new(from.x + 40.0, from.y));
    assert_ne!(fill(&id).color, start.color);
    assert_eq!(steps(), before + 1, "a drag is one step");
    undo();
    assert_eq!(fill(&id).color, start.color);

    let before = steps();
    enter("Hue", Role::Spinbox, 0, "120");
    let green = fill(&id).color;
    assert!(green.g > green.r && green.g > green.b, "{green:?}");
    assert_eq!(steps(), before + 3, "1, 12 and 120");
    undo();
    undo();
    undo();
    assert_eq!(fill(&id).color, start.color);

    tap(at(&part("Alpha", Role::Spinbox, 0), 0.3, 0.5));
    command("a");
    write("40");
    assert!(close_to(fill(&id).opacity, 0.4));
    key(Key::Escape);
    assert!(close_to(fill(&id).opacity, 1.0));
    assert!(window().global::<Panels>().get_picker_open());

    // A drag back to where it began leaves no step, and the field keeps its limits.
    let before = steps();
    let field = part("Alpha", Role::Spinbox, 0);
    let from = at(&field, 0.3, 0.5);
    drag(from, LogicalPosition::new(from.x + 60.0, from.y));
    assert_eq!((fill(&id).opacity, steps()), (1.0, before));
}

/// Shows a part of the properties that stands behind the "..." menu.
fn show_part(id: &str) {
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().toggle_part(id);
}

fn selection_colors() {
    let window = window();
    let shell = headless_shell().expect("shell");
    window.global::<Panels>().invoke_picker_close();
    shell.borrow_mut().dispatch("new");
    window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    let blue = r#","fills":[{"type":"SOLID","color":{"r":0.1,"g":0.45,"b":0.9,"a":1},"opacity":1,"visible":true}]"#;
    let (a, b, c) = (
        layer("RECTANGLE", 420.0, ORANGE),
        layer("RECTANGLE", 720.0, ORANGE),
        layer("RECTANGLE", 1020.0, blue),
    );
    show_part("colours");
    select(&[&a, &b, &c]);
    let colors = || [&a, &b, &c].map(|id| fill(id).color);
    let before = colors();
    let panels = window.global::<Panels>();
    let row = panels
        .get_selection_colors()
        .iter()
        .position(|row| row.hex == "FF5C2E")
        .expect("orange");
    click_nth("Selection colors", Role::Button, row);
    slide("Hue", 0, 0.1, 0.7);
    slide("Alpha", 0, 0.95, 0.8);
    let after = colors();
    assert_eq!(after[0], after[1], "every use changes");
    assert_ne!(after[0], before[0]);
    assert_eq!(after[2], before[2]);
    key(Key::Escape);
    assert!(!panels.get_picker_open());
    undo();
    assert_eq!(colors(), before, "the whole session is one step");
}

fn shared_styles() {
    let window = window();
    let id = card(ORANGE);
    let panels = window.global::<Panels>();
    let paint = window.global::<Paint>();
    assert!(find("Fill style", Role::Button, 0).is_none());
    // Behind the "..." menu.
    panels_action("style-create-start:fill");
    assert_eq!(
        part("Style name", Role::TextInput, 0)
            .accessible_value()
            .as_deref(),
        Some("Rectangle")
    );
    write("Brand orange");
    click("Create", Role::Button);
    assert!(panels.get_fill_style_has());
    assert_eq!(panels.get_fill_style_label(), "Brand orange");
    // Another layer takes the style through its button; editing its colour lets go of it.
    let other = layer("RECTANGLE", 900.0, "");
    select(&[&other]);
    click("Fill style", Role::Button);
    panels.invoke_menu_pick(1);
    assert_eq!(fill(&other).color, fill(&id).color);
    click("Fill", Role::Button);
    slide("Hue", 0, 0.1, 0.5);
    key(Key::Escape);
    assert_eq!(node(&other).fill_style_id.value().cloned().flatten(), None);
    undo();
    assert!(
        node(&other)
            .fill_style_id
            .value()
            .cloned()
            .flatten()
            .is_some()
    );

    // A stroke style puts its colour on the layer's own stroke.
    let lined = layer(
        "RECTANGLE",
        1200.0,
        r#","strokes":[{"type":"SOLID","color":{"r":0,"g":0,"b":1,"a":1},"weight":3,"opacity":1,"visible":true,"align":"INSIDE"}]"#,
    );
    select(&[&lined]);
    panels.invoke_action("style-create-start:stroke".into());
    write("Line");
    key(Key::Return);
    let thick = layer(
        "RECTANGLE",
        1500.0,
        r#","strokes":[{"type":"SOLID","color":{"r":1,"g":0,"b":0,"a":1},"weight":9,"opacity":1,"visible":true,"align":"CENTER"}]"#,
    );
    select(&[&thick]);
    choose_from("Stroke style", Role::Button, "Brand orange");
    let stroke = || node(&thick).strokes.value().expect("strokes")[0].clone();
    assert_eq!((stroke().color.g, stroke().weight), (0.36, 9.0));
    undo();
    // A style made from a stroke has no fills to paint with, so it links and paints nothing
    // (`strokePaintsFromStyle`).
    choose_from("Stroke style", Role::Button, "Line");
    assert_eq!(
        (stroke().color.r, stroke().color.g, stroke().weight),
        (1.0, 0.0, 9.0)
    );
    assert!(
        node(&thick)
            .stroke_style_id
            .value()
            .cloned()
            .flatten()
            .is_some()
    );

    // Text styles show once one exists.
    let title = layer("TEXT", 100.0, r#","text":"Read the docs","fontSize":32"#);
    select(&[&title]);
    assert!(find("Text style", Role::Combobox, 0).is_none());
    with(|app| {
        let App {
            document, editor, ..
        } = app;
        editor
            .create_style_from_selection(document.graph_mut(), "text", &JsString::from("Heading"))
            .expect("style");
    });
    select(&[&title]);
    click("Edit style", Role::Button);
    assert_eq!(paint.get_editing_kind(), "text");
    enter("Font size", Role::TextInput, 0, "40");
    assert_eq!(node(&title).font_size.value(), Some(&40.0));
    enter("Style name", Role::TextInput, 0, "Title");
    assert_eq!(panels.get_text_style_label(), "Title");
    click("Close", Role::Button);
    assert_eq!(paint.get_editing_kind(), "");
    click("Text style", Role::Combobox);
    write("zzz");
    assert_eq!(paint.get_styles().row_count(), 0);
    key(Key::Escape);
    assert!(!paint.get_styles_open());
    click("Text style", Role::Combobox);
    click("None", Role::ListItem);
    assert!(matches!(node(&title).text_style_id, Field::Value(None)));
    // The arrows and Enter take a row too.
    click("Text style", Role::Combobox);
    key(Key::DownArrow);
    key(Key::Return);
    assert!(!paint.get_styles_open());
    assert_eq!(panels.get_text_style_label(), "Title");
}

// -- image AI -------------------------------------------------------------------------------------

/// An image service that answers with these statuses first, and with a picture after them.
#[derive(Clone)]
struct ImageService(Arc<Mutex<Vec<u16>>>);

impl HttpClientSource for ImageService {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(self.clone())
    }
}

impl HttpClient for ImageService {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        let failure = self.0.lock().expect("failures").pop();
        let body = if failure.is_some() {
            r#"{"error":{"message":"not now"}}"#.to_owned()
        } else {
            let image = base64::engine::general_purpose::STANDARD.encode(png(8, 8));
            format!(r#"{{"data":[{{"b64_json":"{image}"}}]}}"#)
        };
        Ok(RawResponse {
            status: failure.unwrap_or(200),
            status_text: String::new(),
            url: request.url.clone(),
            headers: Vec::new(),
            body: Box::new(Bytes(body.into_bytes())),
        })
    }
}

/// The words of the newest notice, and of its button.
fn notice() -> (String, String) {
    mock_elapsed_time(Duration::from_millis(400));
    let toast = window().get_toasts().iter().last().expect("a notice");
    (toast.message.into(), toast.action.into())
}

fn shows_image(app: &App, id: &JsString) -> bool {
    let node = app.document.graph().node(id).expect("node");
    let fills = node.fills.value().expect("fills");
    fills.iter().any(|fill| fill.type_.as_str() == "IMAGE")
}

fn image_ai_retry() {
    let failures = Arc::new(Mutex::new(Vec::new()));
    let shell = headless_shell().expect("shell");
    {
        let mut shell = shell.borrow_mut();
        let store = shell.workspace.borrow().credential_store.clone();
        pairdraw_desktop::media::set_image_ai_key(&store, "openai", "test-key").expect("key");
        shell.set_media_sync(true);
        shell.set_media_http(Arc::new(ImageService(failures.clone())));
    }
    let generate = |id: &JsString, status: u16| {
        failures.lock().expect("failures").push(status);
        shell
            .borrow_mut()
            .run_generate_image_fill(id, "a cup", ImageAIOrientation::Square, None);
    };

    let id = card(ORANGE);
    generate(&id, 500);
    assert_eq!(
        notice(),
        (
            "OpenAI could not finish: the request failed".to_owned(),
            "Retry".to_owned()
        )
    );
    assert!(!with(|app| shows_image(app, &id)));
    click("Retry", Role::Button);
    assert!(with(|app| shows_image(app, &id)), "sent again");
    assert_eq!(notice().0, "Image generated.");
    assert!(find("Retry", Role::Button, 0).is_none());

    // The document it was for gets it, also with another one in front.
    let id = card(ORANGE);
    generate(&id, 429);
    assert_eq!(
        notice().0,
        "OpenAI could not finish: the service is rate-limiting requests, so try again shortly"
    );
    let first = headless_app().expect("app");
    let other = card(ORANGE);
    assert!(!std::rc::Rc::ptr_eq(&first, &headless_app().expect("app")));
    notice();
    click("Retry", Role::Button);
    assert!(shows_image(&first.borrow(), &id));
    assert!(!with(|app| shows_image(app, &other)));

    // A key the service refuses has nothing to try again.
    generate(&other, 401);
    assert_eq!(
        notice(),
        (
            "OpenAI rejected the saved API key. Update it in Settings → Images.".to_owned(),
            String::new()
        )
    );
    shell.borrow_mut().close_settings();

    shell.borrow_mut().set_language("de");
    generate(&other, 500);
    let (message, retry) = notice();
    shell.borrow_mut().set_language("en");
    assert!(
        message.starts_with("OpenAI konnte nicht abschließen: "),
        "{message}"
    );
    assert_eq!(retry, "Erneut versuchen");
}

#[test]
fn paint_pickers_and_shared_styles() {
    let dir = std::env::temp_dir().join(format!("pairdraw-paint-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 2000.0).expect("open");
    // Every part starts from a new document, so one that fails does not hide the others.
    let parts: [(&str, fn()); 11] = [
        ("gradient flow", gradient_flow),
        ("gradient editor", gradient_editor),
        ("stroke paints", stroke_paints),
        ("image picker", image_picker),
        ("mesh editor", mesh_editor),
        ("colour panel", color_panel),
        ("number fields", number_fields),
        ("effect settings", effect_settings),
        ("selection colours", selection_colors),
        ("shared styles", shared_styles),
        ("image AI retry", image_ai_retry),
    ];
    let failed: Vec<&str> = parts
        .into_iter()
        .filter(|(_, part)| std::panic::catch_unwind(part).is_err())
        .map(|(name, _)| name)
        .collect();
    std::fs::remove_dir_all(&dir).expect("clean");
    assert!(failed.is_empty(), "failed: {failed:?}");
}
