//! The canvas keeps the scene it drew: what it shows must be what a full draw shows, and it draws no
//! more layers than it has to.

use std::sync::Arc;

use pairdraw_desktop::mcp::DesktopMcpBridge;
use pairdraw_desktop::panes::SplitDirection;
use pairdraw_desktop::render::{GpuCanvas, Over};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, Modifiers, PointerKind, Proto, headless_app, headless_shell, headless_window,
    open_headless_session,
};
use pairdraw_mcp_server::ToolCallRequest;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{VarType, VarValue};
use scene_graph::types::{Color, JsString, NodePatch, decode_node_patch};
use skia_safe::{AlphaType, ColorType, ImageInfo, Surface, surfaces};
use slint::ComponentHandle as _;
use slint::wgpu_30::wgpu;

const WIDTH: i32 = 640;
const HEIGHT: i32 = 480;

/// A page with every kind of layer that draws past its box or with what lies beneath it.
const PAGE: &str = r##"{"version":"2.8","children":[
{"type":"frame","id":"back","name":"back","x":20,"y":20,"width":600,"height":420,"fill":"#dfe6ee","clip":false,"layout":"none","children":[
  {"type":"rectangle","id":"plain","name":"plain","x":30.4,"y":30.7,"width":120,"height":80,"cornerRadius":12,"fill":"#e5484d"},
  {"type":"rectangle","id":"shadowed","name":"shadowed","x":380,"y":40,"width":120,"height":90,"cornerRadius":16,"fill":"#ffffff","effect":{"type":"shadow","shadowType":"outer","offset":{"x":6,"y":10},"blur":24,"color":"#00000088"}},
  {"type":"ellipse","id":"turned","name":"turned","x":200,"y":60,"width":130,"height":60,"rotation":27,"fill":"#30a46c","stroke":{"fill":"#113322","thickness":5}},
  {"type":"text","id":"words","name":"words","x":40,"y":160,"content":"The quick brown fox jumps","fontSize":28.5,"fill":"#1c2024"},
  {"type":"rectangle","id":"multiplied","name":"multiplied","x":100,"y":90,"width":160,"height":110,"opacity":0.6,"blendMode":"multiply","fill":"#0091ff"}
]},
{"type":"frame","id":"cut","name":"cut","x":330,"y":250,"width":180,"height":120,"clip":true,"layout":"none","cornerRadius":20,"fill":"#ffd60a","children":[
  {"type":"rectangle","id":"out","name":"out","x":120,"y":60,"width":140,"height":120,"fill":{"type":"gradient","gradientType":"linear","enabled":true,"rotation":30,"size":{"height":1},"colors":[{"color":"#7c66dc","position":0},{"color":"#12a594","position":1}]}},
  {"type":"text","id":"label","name":"label","x":14,"y":14,"content":"Clipped","fontSize":19,"fill":"#1c2024"}
]},
{"type":"rectangle","id":"blurred","name":"blurred","x":90,"y":300,"width":90,"height":70,"fill":"#ab4aba","effect":{"type":"blur","radius":14}},
{"type":"rectangle","id":"glass","name":"glass","x":230,"y":300,"width":80,"height":90,"cornerRadius":10,"fill":"#ffffff55","effect":{"type":"background_blur","radius":12}},
{"type":"rectangle","id":"far","name":"far","x":900,"y":500,"width":200,"height":200,"fill":"#f76808","effect":{"type":"shadow","shadowType":"inner","offset":{"x":0,"y":4},"blur":16,"color":"#000000aa"}}
]}"##;

fn with_app<T>(run: impl FnOnce(&mut App) -> T) -> T {
    let app = headless_app().expect("app");
    let mut app = app.borrow_mut();
    run(&mut app)
}

fn open(name: &str, page: &str) {
    let dir = std::env::temp_dir().join(format!("pairdraw-kept-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join(format!("{name}.pen"));
    std::fs::write(&file, page).expect("write");
    open_headless_session(
        Some(&file.to_string_lossy()),
        1280.0,
        800.0,
        ui_theme::theme::AppTheme::Dark,
        LocalStorage::memory(),
    )
    .expect("open");
    let _ = std::fs::remove_dir_all(&dir);
    with_app(|app| {
        app.set_size(f64::from(WIDTH), f64::from(HEIGHT));
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (0.0, 0.0, 1.0);
    });
}

/// The canvas of a window: it stays while the frames on it change. Its channels lie as in the full draw it is compared
/// with, as Skia rounds a gradient by their order.
struct Screen(Surface);

impl Screen {
    fn new(scale: i32) -> Self {
        let info = ImageInfo::new(
            (WIDTH * scale, HEIGHT * scale),
            ColorType::N32,
            AlphaType::Premul,
            None,
        );
        Screen(surfaces::raster(&info, None, None).expect("surface"))
    }

    /// Draws a frame as the window does and returns how many layers it drew.
    fn frame(&mut self, scale: f64, overlays: bool) -> u64 {
        with_app(|app| {
            let before = app.render.drawn_layers();
            app.draw_panes(self.0.canvas(), scale, overlays);
            app.render.drawn_layers() - before
        })
    }

    fn pixels(&mut self) -> Vec<u8> {
        pairdraw_desktop::render::rgba_pixels(&mut self.0).expect("pixels")
    }

    /// Draws a frame, compares it with a full draw and returns how many layers it drew.
    fn check(&mut self, scale: f64, what: &str) -> u64 {
        let drawn = self.frame(scale, false);
        let (full, width, _) = with_app(|app| app.render_canvas_rgba_at(scale).expect("full draw"));
        let kept = self.pixels();
        assert_eq!(kept.len(), full.len(), "{what}: size");
        let other: Vec<usize> = (0..full.len() / 4)
            .filter(|at| kept[at * 4..at * 4 + 4] != full[at * 4..at * 4 + 4])
            .collect();
        if let Some(first) = other.first() {
            let place = (first % width as usize, first / width as usize);
            let (a, b) = (
                &kept[first * 4..first * 4 + 4],
                &full[first * 4..first * 4 + 4],
            );
            panic!(
                "{what}: {} pixels differ from a full draw, first {place:?}: {a:?}, not {b:?}",
                other.len()
            );
        }
        drawn
    }
}

fn named(name: &str) -> JsString {
    with_app(|app| {
        let graph = app.document.graph();
        let rows = graph.flatten_tree(Some(&app.page_id), 0.0);
        let found = rows.into_iter().map(|(id, _)| id).find(|id| {
            let node = graph.node(id).expect("node");
            node.name.value().is_some_and(|n| n.spelled() == name)
        });
        found.unwrap_or_else(|| panic!("no layer {name}"))
    })
}

fn edit(run: impl FnOnce(&mut core_editor::Editor, &mut Graph) -> Result<(), String>) {
    with_app(|app| run(&mut app.editor, app.document.graph_mut())).expect("edit");
}

fn update(name: &str, json: &str) {
    let (id, patch) = (named(name), decode_node_patch(json).expect("patch"));
    edit(|editor, graph| editor.update_node_with_undo(graph, &id, &patch, "Edit".into()));
}

fn preview(name: &str, json: &str) {
    let (id, patch) = (named(name), decode_node_patch(json).expect("patch"));
    edit(|_, graph| graph.update_node_preview(&id, patch));
}

fn step_back(redo: bool) {
    edit(|editor, graph| editor.undo_or_redo(graph, redo).map(|_| ()));
}

fn solid(color: &str) -> String {
    format!(
        r#"{{"fills":[{{"type":"SOLID","color":{{{color},"a":1}},"opacity":1,"visible":true}}]}}"#
    )
}

fn pan(x: f64, y: f64) {
    with_app(|app| app.pan(x, y));
}

/// Whether a frame that only shows other overlays draws no layer, and shows the new overlays.
fn overlays_alone_draw_no_layer() {
    open("overlays", PAGE);
    let mut screen = Screen::new(1);
    assert!(
        screen.frame(1.0, true) > 0,
        "the first frame draws the page"
    );
    type Change = fn(&mut App);
    let overlays: [(&str, Change); 4] = [
        ("nothing", |_| {}),
        ("a selection", |app| {
            let id = app.document.graph().get_children(&app.page_id)[0].clone();
            app.editor.state.selected_ids = vec![id];
        }),
        ("a guide", |app| app.show_rulers = !app.show_rulers),
        ("no selection", |app| app.editor.state.selected_ids.clear()),
    ];
    for (what, change) in overlays {
        with_app(change);
        assert_eq!(screen.frame(1.0, true), 0, "{what} draws no layer");
        let mut fresh = Screen::new(1);
        with_app(|app| app.render.forget_scenes());
        fresh.frame(1.0, true);
        assert!(screen.pixels() == fresh.pixels(), "{what} is shown");
    }
    let before = screen.pixels();
    let shell = headless_shell().expect("shell");
    let none = Modifiers::default();
    let point = |kind, x, y| shell.borrow_mut().canvas_pointer(kind, x, y, 0, none);
    point(PointerKind::Move, 90.0, 80.0);
    assert_eq!(screen.frame(1.0, true), 0, "a pointed layer draws no layer");
    assert!(screen.pixels() != before, "its outline is shown");
    point(PointerKind::Down, 5.0, 5.0);
    point(PointerKind::Move, 60.0, 460.0);
    assert_eq!(screen.frame(1.0, true), 0, "a marquee draws no layer");
    point(PointerKind::Up, 60.0, 460.0);
}

/// Which layers show their name on the canvas is looked for when the layers change, not for each picture.
fn the_names_on_the_canvas_are_found_once() {
    open("names", PAGE);
    let mut screen = Screen::new(1);
    screen.frame(1.0, true);
    let walks = || with_app(|app| app.render.label_walks());
    let start = walks();
    for step in 1..=5 {
        with_app(|app| {
            app.viewport.pan_x = f64::from(step) * 7.0;
            app.viewport.zoom = 1.0 + f64::from(step) * 0.1;
        });
        screen.frame(1.0, true);
        preview("cut", &format!(r#"{{"x":{}}}"#, 330 + step));
        screen.frame(1.0, true);
    }
    assert_eq!(
        walks(),
        start,
        "a pan, a zoom and a drag find the same names"
    );
    let same_as_fresh = |screen: &mut Screen, what: &str| {
        let mut fresh = Screen::new(1);
        with_app(|app| {
            app.render.forget_scenes();
            app.render.forget_labels();
        });
        fresh.frame(1.0, true);
        assert!(screen.pixels() == fresh.pixels(), "{what}");
    };
    same_as_fresh(&mut screen, "the name follows its frame");
    for (what, json) in [
        ("another name", r#"{"name":"window"}"#),
        ("no frame, no name", r#"{"visible":false}"#),
    ] {
        update(
            if what == "another name" {
                "cut"
            } else {
                "window"
            },
            json,
        );
        let before = screen.pixels();
        screen.frame(1.0, true);
        assert!(screen.pixels() != before, "{what} is shown");
        same_as_fresh(&mut screen, what);
    }
}

/// Panning shows what a full draw shows.
fn a_pan_is_drawn() {
    open("pan", PAGE);
    for scale in [1, 2] {
        let mut screen = Screen::new(scale);
        let scale = f64::from(scale);
        screen.check(scale, "the first frame");
        let steps = [
            (-3.0, 0.0),
            (0.0, -7.0),
            (12.0, 9.0),
            (-0.5, 1.5),
            (0.3, 0.7),
            (-333.0, -222.0),
            (900.0, 460.0),
        ];
        for (x, y) in steps {
            pan(x, y);
            screen.check(scale, &format!("a pan by {x}, {y} at {scale}x"));
            assert_eq!(screen.check(scale, "no pan"), 0);
        }
        with_app(|app| (app.viewport.pan_x, app.viewport.pan_y) = (0.0, 0.0));
    }
}

/// An edit shows what a full draw shows.
fn an_edit_draws_what_it_touches() {
    open("edit", PAGE);
    update("multiplied", r#"{"blendMode":"MULTIPLY"}"#);
    for zoom in [1.0, 0.37, 2.6] {
        with_app(|app| app.viewport.zoom = zoom);
        let mut screen = Screen::new(1);
        let all = screen.check(1.0, "the first frame");
        let mut look = |what: &str| screen.check(1.0, &format!("{what} at {zoom}"));
        update("plain", r#"{"x":71.3,"y":44.1}"#);
        let moved = look("a move");
        assert!(moved < all, "a move draws {moved} of {all} layers");
        preview("plain", r#"{"x":90,"y":40}"#);
        look("a drag");
        preview("shadowed", r#"{"x":300,"y":60}"#);
        look("a drag of a shadow");
        update("shadowed", r#"{"width":170,"height":44}"#);
        look("a resize");
        update("turned", r#"{"rotation":71}"#);
        look("a turn");
        update("plain", &solid(r#""r":0.1,"g":0.5,"b":0.9"#));
        look("a colour");
        update(
            "words",
            r#"{"text":"Jumps over the lazy dog, twice","fontSize":33}"#,
        );
        look("a text");
        update("words", r#"{"width":80}"#);
        look("a text its box does not hold");
        update("words", r#"{"opacity":0.4}"#);
        look("the opacity of such a text");
        update("back", r#"{"opacity":0.7}"#);
        look("the opacity of a frame");
        update("out", r#"{"x":-40}"#);
        look("a move inside a clip");
        update("cut", r#"{"clipsContent":false}"#);
        look("no clip");
        update("blurred", r#"{"x":120}"#);
        look("a move of a blur");
        update("multiplied", r#"{"y":290}"#);
        look("a move beneath the glass");
        update(
            "back",
            r#"{"effects":[{"type":"DROP_SHADOW","color":{"r":0,"g":0,"b":0,"a":0.4},"offset":{"x":3,"y":9},"radius":12,"spread":2,"visible":true,"blendMode":"NORMAL"}],"fills":[]}"#,
        );
        look("a shadow of what a frame holds");
        update("plain", r#"{"x":10}"#);
        look("a move that moves that shadow");
        update("turned", r#"{"isMask":true}"#);
        look("a mask");
        update("turned", r#"{"width":260,"height":200}"#);
        look("a larger mask");
        for _ in 0..4 {
            step_back(false);
            look("an undo");
        }
        step_back(true);
        look("a redo");
        while with_app(|app| app.editor.undo.can_undo()) {
            step_back(false);
        }
        look("all undone");
        update("multiplied", r#"{"blendMode":"MULTIPLY"}"#);
        let (back, plain, cut) = (named("back"), named("plain"), named("cut"));
        edit(|_, graph| graph.insert_child_at(&plain, &back, 4.0));
        look("a new order");
        edit(|_, graph| graph.reparent_node(&plain, &cut));
        look("a new parent");
        edit(|_, graph| graph.reparent_node(&plain, &back));
        look("the old parent");
        edit(|editor, graph| editor.delete_nodes(graph, std::slice::from_ref(&back), None));
        look("a deletion");
        step_back(false);
        look("the deletion undone");
    }
}

/// A component's instances and a variable's layers follow an edit elsewhere.
fn an_edit_elsewhere_is_drawn() {
    open("elsewhere", PAGE);
    let (back, plain) = (named("back"), named("plain"));
    edit(|_, graph| {
        let page = graph.get_pages(false)[0].clone();
        let none = NodePatch::default();
        let main = graph.create_node(
            "COMPONENT",
            &page,
            &decode_node_patch(r#"{"name":"main","x":400,"y":300,"width":90,"height":60}"#)?,
        )?;
        graph.create_node(
            "RECTANGLE",
            &main,
            &decode_node_patch(r#"{"name":"part","x":5,"y":5,"width":30,"height":20}"#)?,
        )?;
        for (x, y) in [(20.0, 200.0), (500.0, 180.0)] {
            let made = graph
                .create_instance(&main, &back, &none)?
                .expect("instance");
            graph.update_node(
                &made,
                decode_node_patch(&format!(r#"{{"x":{x},"y":{y}}}"#))?,
            )?;
        }
        Ok(())
    });
    let mut screen = Screen::new(1);
    let mut look = |what: &str| screen.check(1.0, what);
    look("instances");
    update("part", &solid(r#""r":0.9,"g":0.2,"b":0.1"#));
    look("an edit of the component");
    update("part", r#"{"width":70,"x":12}"#);
    look("a resize in the component");
    step_back(false);
    look("its undo");
    update(
        "main",
        r#"{"effects":[{"type":"LAYER_BLUR","color":{"r":0,"g":0,"b":0,"a":0},"offset":{"x":0,"y":0},"radius":6,"spread":0,"visible":true,"blendMode":"NORMAL"}]}"#,
    );
    look("a blur in the component");

    let mut colour = JsString::default();
    edit(|_, graph| {
        let theme = graph.create_collection("Theme".into())?;
        colour = graph.create_variable("ink".into(), VarType::Color, theme, Some(ink(0.2)))?;
        graph.bind_variable(&plain, "fills/0/color", &colour)
    });
    look("a bound colour");
    let mode = with_app(|app| {
        let graph = app.document.graph();
        let theme = &graph.vars().variables()[&colour].collection_id;
        graph.vars().collections()[theme].default_mode_id.clone()
    });
    edit(|editor, graph| editor.update_variable_value(graph, &colour, &mode, ink(0.8), None));
    look("another value of the variable");
    step_back(false);
    look("the value before");
}

fn ink(r: f64) -> VarValue {
    VarValue::Color(Color {
        r,
        g: 0.3,
        b: 0.5,
        a: 1.0,
    })
}

/// What changes the whole canvas is drawn, whoever changes it.
fn nothing_stale_is_shown() {
    open("stale", PAGE);
    let first = with_app(|app| app.page_id.clone());
    let mut second = JsString::default();
    edit(|_, graph| {
        second = graph.add_page(&"Second".into())?;
        let patch = decode_node_patch(r#"{"name":"alone","x":50,"y":60,"width":200,"height":90}"#)?;
        graph.create_node("RECTANGLE", &second, &patch).map(|_| ())
    });
    let mut screen = Screen::new(1);
    let mut look = |what: &str| screen.check(1.0, what);
    look("the first page");
    with_app(|app| app.switch_page(&second)).expect("page");
    look("another page");
    with_app(|app| app.switch_page(&first)).expect("page");
    look("the page before");
    for zoom in [1.5, 1.0, 0.25, 1.0] {
        with_app(|app| app.viewport.zoom = zoom);
        look("a zoom");
    }
    edit(|editor, graph| {
        editor.set_page_color(
            graph,
            &Color {
                r: 0.1,
                g: 0.2,
                b: 0.3,
                a: 1.0,
            },
        )
    });
    look("a page colour");
    edit(|_, graph| {
        graph.document_color_space = "display-p3".into();
        Ok(())
    });
    look("another colour space");
    with_app(|app| {
        let page = app.page_id.clone();
        app.render.prepare(app.document.graph(), &page)
    })
    .expect("prepare");
    look("another colour space, prepared");
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .set_theme(ui_theme::theme::AppTheme::Light);
    look("another theme");

    // An image named by a layer before its bytes are there.
    update(
        "plain",
        r#"{"fills":[{"type":"IMAGE","color":{"r":0,"g":0,"b":0,"a":1},"opacity":1,"visible":true,"imageHash":"late","imageScaleMode":"FILL"}]}"#,
    );
    look("an image that is missing");
    let before = screen.pixels();
    let picture = pairdraw_desktop::render::encode_rgba_png(&[200, 30, 90, 255].repeat(16), 4, 4);
    edit(|_, graph| {
        graph.images.insert("late".into(), picture?);
        Ok(())
    });
    screen.check(1.0, "the image arrived");
    assert!(screen.pixels() != before, "the image shows");

    // A face the text asks for is registered.
    let _ = screen.check(1.0, "before a font");
    with_app(|app| {
        let face = "/ui/fonts/InstrumentSansComment-Variable.ttf";
        let bytes = std::fs::read(format!("{}{face}", env!("CARGO_MANIFEST_DIR")));
        let input = app_editor_extras::fonts::document::DocumentFontInput {
            data: bytes.expect("font"),
            family: Some("Late Sans".into()),
            style: Some("Regular".into()),
        };
        app.document.register_fonts([input]).expect("register");
    });
    update("words", r#"{"fontFamily":"Late Sans"}"#);
    with_app(|app| {
        let page = app.page_id.clone();
        app.render.prepare(app.document.graph(), &page)
    })
    .expect("prepare");
    screen.check(1.0, "a font arrived");

    // Another display and another size.
    let mut sharp = Screen::new(2);
    sharp.check(2.0, "a sharper display");
    screen.check(1.0, "the display before");
    with_app(|app| app.set_size(500.0, 400.0));
    screen.frame(1.0, false);
    with_app(|app| app.set_size(f64::from(WIDTH), f64::from(HEIGHT)));
    screen.check(1.0, "the size before");

    // An agent's edit.
    let fill = serde_json::json!({"id": named("shadowed").spelled(), "color": "#00ff00"});
    let reply = {
        let shell = headless_shell().expect("shell");
        DesktopMcpBridge::default().handle_request(
            &mut shell.borrow_mut(),
            ToolCallRequest {
                command: "tool".to_owned(),
                args: serde_json::json!({"name": "set_fill", "args": fill}),
                cancelled: Arc::default(),
            },
        )
    };
    assert!(reply.error.is_none(), "{reply:?}");
    let before = screen.pixels();
    screen.check(1.0, "an agent's edit");
    assert!(screen.pixels() != before, "the agent's edit shows");
}

/// One scene for each pane in view, none for a document behind another.
fn scenes_are_kept_for_the_panes_in_view() {
    open("panes", PAGE);
    let bytes = || with_app(|app| app.render.kept_bytes());
    let mut screen = Screen::new(1);
    screen.frame(1.0, false);
    let one = (WIDTH * HEIGHT * 4) as usize;
    assert_eq!(bytes(), one);
    pan(5.0, 5.0);
    screen.frame(1.0, false);
    assert_eq!(bytes(), one, "a pan keeps one scene");

    with_app(|app| app.split_pane("pane-1", SplitDirection::Horizontal)).expect("split");
    screen.frame(1.0, false);
    let panes: f64 = with_app(|app| {
        let frames = app.pane_frames();
        frames
            .iter()
            .map(|pane| pane.canvas.width * pane.canvas.height * 4.0)
            .sum()
    });
    assert_eq!(
        bytes(),
        panes as usize,
        "a scene for each pane, as large as it"
    );
    assert_eq!(screen.frame(1.0, false), 0, "both panes are kept");
    update("plain", r#"{"x":200}"#);
    pan(-9.0, 2.0);
    screen.frame(1.0, false);
    let kept = screen.pixels();
    with_app(|app| app.render.forget_scenes());
    screen.frame(1.0, false);
    assert!(kept == screen.pixels(), "an edit shows in both panes");
    with_app(|app| app.close_pane("pane-2")).expect("close");
    screen.check(1.0, "one pane again");
    assert_eq!(bytes(), one);

    let app = headless_app().expect("app");
    let shell = headless_shell().expect("shell");
    let workspace = shell.borrow().workspace.clone();
    workspace.borrow_mut().new_design().expect("tab");
    shell.borrow_mut().refresh_workspace();
    assert_eq!(app.borrow().render.kept_bytes(), 0, "behind another tab");
    let first = workspace.borrow().document_tabs()[0].0.clone();
    assert!(workspace.borrow_mut().switch_tab(&first));
    app.borrow_mut()
        .set_size(f64::from(WIDTH), f64::from(HEIGHT));
    screen.check(1.0, "the tab in front again");
    workspace.borrow_mut().show_home();
    shell.borrow_mut().refresh_workspace();
    assert_eq!(app.borrow().render.kept_bytes(), 0, "behind Home");
}

/// A prototype that plays is drawn each time, and the page is right after it.
fn a_prototype_is_not_kept() {
    open("play", PAGE);
    let mut screen = Screen::new(1);
    screen.check(1.0, "before");
    let toggle = || {
        headless_window()
            .expect("window")
            .global::<Proto>()
            .invoke_play()
    };
    let size = || with_app(|app| app.set_size(f64::from(WIDTH), f64::from(HEIGHT)));
    toggle();
    size();
    let bytes = || with_app(|app| app.render.kept_bytes());
    assert!(with_app(|app| app.play().is_some()), "it plays");
    screen.check(1.0, "the stage");
    assert_eq!(bytes(), 0);
    toggle();
    size();
    screen.check(1.0, "after");
}

fn wait<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}

/// The canvas of the real window, where there is a GPU.
fn gpu_canvas() -> Option<GpuCanvas> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = wait(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let (device, queue) =
        wait(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("device");
    let (width, height) = (WIDTH as u32 * 2, HEIGHT as u32 * 2);
    Some(GpuCanvas::new(device, queue, width, height).expect("canvas"))
}

/// Draws the document: how many layers it took, and what the canvas shows then.
fn frame(gpu: &mut GpuCanvas) -> (u64, Vec<u8>) {
    with_app(|app| {
        let over = Over {
            pane: "pane-1",
            overlays: None,
            play: None,
        };
        let App {
            document,
            render,
            page_id,
            viewport,
            ..
        } = app;
        let before = render.drawn_layers();
        gpu.render(render, document.graph(), page_id, viewport, 2.0, over)
            .expect("frame");
        (
            render.drawn_layers() - before,
            gpu.read_pixels().expect("pixels"),
        )
    })
}

/// A file that is open from the start is drawn once, and nothing is drawn again until something changes.
fn the_first_frame_on_the_gpu_shows() {
    open("first", PAGE);
    let Some(mut gpu) = gpu_canvas() else {
        eprintln!("no GPU here");
        return;
    };
    let (first, second) = (frame(&mut gpu).1, frame(&mut gpu).1);
    let lost = first.iter().zip(&second).filter(|(a, b)| a != b).count();
    assert_eq!(lost, 0, "of {}", second.len());
    assert!(second.iter().any(|value| *value != 0), "a page is drawn");
}

/// The GPU draws edges and texts its own way, and an edit still shows what a full draw shows, to the
/// last level of a colour.
fn an_edit_on_the_gpu_is_a_full_draw() {
    open("gpu", PAGE);
    let Some(mut gpu) = gpu_canvas() else {
        eprintln!("no GPU here");
        return;
    };
    let mut frame = || frame(&mut gpu);
    for zoom in [1.0, 0.37] {
        with_app(|app| app.viewport.zoom = zoom);
        let (all, _) = frame();
        for name in [
            "plain", "shadowed", "turned", "words", "label", "blurred", "far",
        ] {
            for step in 1..4 {
                preview(
                    name,
                    &format!(r#"{{"x":{},"y":{step}}}"#, 40.3 * f64::from(step)),
                );
                frame();
            }
            if name == "words" {
                // Wider than its box.
                update(name, r#"{"width":80,"opacity":0.4}"#);
                frame();
            }
            let (drawn, kept) = frame();
            assert_eq!(drawn, 0, "nothing moved since");
            with_app(|app| app.render.forget_scenes());
            let (full, fresh) = frame();
            assert_eq!(full, all);
            // The GPU rounds the edge of a turned shape by what it draws together with it.
            let most = kept.iter().zip(&fresh).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(most <= Some(1), "a drag of {name} at {zoom}: {most:?}");
        }
    }
}

#[test]
fn the_kept_scene() {
    let cases: &[(&str, fn())] = &[
        ("overlays", overlays_alone_draw_no_layer),
        ("names", the_names_on_the_canvas_are_found_once),
        ("pan", a_pan_is_drawn),
        ("edits", an_edit_draws_what_it_touches),
        ("elsewhere", an_edit_elsewhere_is_drawn),
        ("stale", nothing_stale_is_shown),
        ("panes", scenes_are_kept_for_the_panes_in_view),
        ("prototype", a_prototype_is_not_kept),
        ("first", the_first_frame_on_the_gpu_shows),
        ("gpu", an_edit_on_the_gpu_is_a_full_draw),
    ];
    let mut failed = Vec::new();
    for (name, case) in cases {
        if std::panic::catch_unwind(case).is_err() {
            failed.push(*name);
        }
    }
    assert!(failed.is_empty(), "failed: {failed:?}");
}
