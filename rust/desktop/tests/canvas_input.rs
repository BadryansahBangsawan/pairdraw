//! The canvas input as a hand and a keyboard reach it: every step is a pointer or key event of the
//! window, in the order `useCanvasInput.ts` hears them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use canvas_input::edit_handles::{connector_screen_ends, edited_gradient_layout};
use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::{
    App, CanvasUi, ContextMenuUi, MainWindow, Paint, Panels, Vars, headless_app, headless_shell,
    headless_window,
};
use pairdraw_renderer::overlays::state::ScreenOverlays;
use scene_graph::types::{Color, Fill, JsString, NodeField, NodePatch, Slot, decode_node_patch};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _, SharedString};

const PAINTED: &str = r#"{"fills":[{"type":"SOLID","color":{"r":0.8,"g":0.8,"b":0.8,"a":1},"opacity":1,"visible":true}]}"#;

/// A name for the report, and the steps.
type Scenario = (&'static str, fn(&Stage));

/// The editor at 100%, canvas point (0, 0) in the corner of the canvas region.
struct Stage {
    window: Rc<MainWindow>,
    shell: Rc<RefCell<Shell>>,
    app: Rc<RefCell<App>>,
    /// The time of the clicks, in milliseconds: how fast this computer is parts or joins none of them.
    time: Cell<f64>,
}

impl Stage {
    fn open() -> Stage {
        let dir = std::env::temp_dir().join(format!("pairdraw-canvas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let pen = dir.join("doc.pen");
        std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
        pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1880.0, 1118.0).expect("open");
        // The scenarios name points of the canvas where the web app had it, and what they ask holds in either frame;
        // `tests/frame.rs` has the app's own.
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .use_web_frame();
        let stage = Stage {
            window: headless_window().expect("window"),
            shell: headless_shell().expect("shell"),
            app: headless_app().expect("app"),
            time: Cell::new(1000.0),
        };
        stage.wait(0.0);
        {
            let mut app = stage.app.borrow_mut();
            (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (0.0, 0.0, 1.0);
            app.sync_view();
        }
        stage
    }

    /// The keys and the button a failed scenario still held.
    fn let_everything_go(&self) {
        for key in [Key::Shift, Key::Control, Key::Alt, Key::Meta, Key::Space] {
            self.let_go(key);
        }
        self.up(0.0, 0.0);
        self.key(Key::Escape);
        self.shell.borrow_mut().window_blur();
    }

    /// The next click comes that much later, in milliseconds.
    fn wait(&self, time: f64) {
        self.time.set(self.time.get() + time);
        self.app.borrow_mut().input.at = Some(self.time.get());
    }

    /// The next click begins anew instead of being half of a double-click.
    fn pause(&self) {
        self.wait(520.0);
    }

    /// A page with nothing on it and nothing selected, a new history, the pointer away.
    fn clear(&self) {
        self.pause();
        self.shell.borrow_mut().set_tool("SELECT");
        let mut app = self.app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app;
        editor.exit_containers();
        editor.clear_selection();
        let graph = document.graph_mut();
        let page = editor.state.current_page_id.clone();
        for id in graph.get_children(&page) {
            graph.delete_node(&id).expect("delete");
        }
        let no_guides = decode_node_patch(r#"{"guides":[]}"#).expect("patch");
        graph.update_node(&page, no_guides).expect("guides");
        editor.undo.clear();
    }

    fn add(&self, kind: &str, name: &str, rect: [f64; 4], parent: Option<&JsString>) -> JsString {
        self.add_with(kind, name, rect, parent, Vec::new())
    }

    fn add_with(
        &self,
        kind: &str,
        name: &str,
        [x, y, width, height]: [f64; 4],
        parent: Option<&JsString>,
        more: Vec<NodeField>,
    ) -> JsString {
        let mut app = self.app.borrow_mut();
        let parent = parent
            .cloned()
            .unwrap_or_else(|| app.editor.state.current_page_id.clone());
        let mut fields = vec![
            NodeField::Name(Slot::Value(JsString::from(name))),
            NodeField::X(Slot::Value(x)),
            NodeField::Y(Slot::Value(y)),
            NodeField::Width(Slot::Value(width)),
            NodeField::Height(Slot::Value(height)),
        ];
        // A layer without a paint lets the pointer through, as in the TS app.
        if kind != "TEXT" {
            fields.extend(decode_node_patch(PAINTED).expect("fills").0);
        }
        fields.extend(more);
        app.document
            .graph_mut()
            .create_node(kind, &parent, &NodePatch(fields))
            .expect("node")
    }

    fn text(&self, words: &str, at: (f64, f64), parent: Option<&JsString>) -> JsString {
        self.add_with(
            "TEXT",
            "Text",
            [at.0, at.1, 240.0, 24.0],
            parent,
            vec![NodeField::Text(Slot::Value(JsString::from(words)))],
        )
    }

    fn at(&self, x: f64, y: f64) -> LogicalPosition {
        LogicalPosition::new(
            self.window.get_canvas_x() + x as f32,
            self.window.get_canvas_y() + y as f32,
        )
    }

    fn send(&self, event: WindowEvent) {
        self.window.window().dispatch_event(event);
        slint::platform::update_timers_and_animations();
    }

    fn move_to(&self, x: f64, y: f64) {
        self.send(WindowEvent::PointerMoved {
            position: self.at(x, y),
        });
    }

    fn down(&self, x: f64, y: f64) {
        self.wait(50.0);
        self.move_to(x, y);
        self.send(WindowEvent::PointerPressed {
            position: self.at(x, y),
            button: PointerEventButton::Left,
        });
    }

    fn up(&self, x: f64, y: f64) {
        self.wait(50.0);
        self.send(WindowEvent::PointerReleased {
            position: self.at(x, y),
            button: PointerEventButton::Left,
        });
    }

    fn click(&self, x: f64, y: f64) {
        self.down(x, y);
        self.up(x, y);
    }

    fn double_click(&self, x: f64, y: f64) {
        self.pause();
        self.click(x, y);
        self.click(x, y);
    }

    /// A drag in steps, as a hand moves; `during` runs before the button goes up.
    fn drag_with(&self, from: (f64, f64), to: (f64, f64), during: impl FnOnce()) {
        self.down(from.0, from.1);
        for step in 1..=5 {
            let part = f64::from(step) / 5.0;
            self.move_to(
                from.0 + (to.0 - from.0) * part,
                from.1 + (to.1 - from.1) * part,
            );
        }
        during();
        self.up(to.0, to.1);
    }

    fn drag(&self, from: (f64, f64), to: (f64, f64)) {
        self.drag_with(from, to, || {});
    }

    fn hold(&self, key: impl Into<SharedString>) {
        self.send(WindowEvent::KeyPressed { text: key.into() });
    }

    fn let_go(&self, key: impl Into<SharedString>) {
        self.send(WindowEvent::KeyReleased { text: key.into() });
    }

    fn key(&self, key: impl Into<SharedString>) {
        let key = key.into();
        self.hold(key.clone());
        self.let_go(key);
    }

    fn with_key(&self, held: Key, run: impl FnOnce()) {
        self.hold(held);
        run();
        self.let_go(held);
    }

    fn selected(&self) -> Vec<JsString> {
        self.app.borrow().editor.state.selected_ids.clone()
    }

    fn select(&self, ids: &[&JsString]) {
        let ids = ids.iter().map(|id| (*id).clone()).collect();
        self.app.borrow_mut().editor.set_selected_ids(ids);
    }

    fn parent(&self, id: &JsString) -> Option<JsString> {
        let app = self.app.borrow();
        app.document
            .graph()
            .node(id)?
            .parent_id
            .value()
            .cloned()
            .flatten()
    }

    fn children(&self, id: &JsString) -> Vec<JsString> {
        self.app.borrow().document.graph().get_children(id)
    }

    fn place(&self, id: &JsString) -> (f64, f64) {
        let app = self.app.borrow();
        let graph = app.document.graph();
        graph
            .node(id)
            .map(|node| graph.absolute_position_of(node))
            .expect("the layer")
    }

    fn page(&self) -> JsString {
        self.app.borrow().editor.state.current_page_id.clone()
    }

    fn name(&self, id: &JsString) -> String {
        let app = self.app.borrow();
        app.document
            .graph()
            .node(id)
            .and_then(|node| node.name.value())
            .map(JsString::spelled)
            .unwrap_or_default()
    }

    /// The text being typed: its layer and the selected part.
    fn typing(&self) -> Option<(JsString, String)> {
        let app = self.app.borrow();
        let text = app.input.text.as_ref()?;
        let (start, end) = text.range();
        Some((
            text.node_id.clone(),
            String::from_utf16_lossy(&text.text[start..end]),
        ))
    }

    fn undo(&self) -> bool {
        self.shell.borrow_mut().dispatch("edit.undo")
    }

    fn can_undo(&self) -> bool {
        self.app.borrow().editor.undo.can_undo()
    }

    /// One undo takes the whole gesture back.
    fn is_one_step(&self) {
        assert!(self.undo(), "the gesture is in the history");
        assert!(!self.can_undo(), "the gesture is one step");
    }

    fn no_preview_left(&self) {
        let app = self.app.borrow();
        let view = &app.editor.view;
        assert!(!app.input.dragging());
        assert_eq!(view.drop_target_id, None);
        assert_eq!(view.layout_insert_indicator, None);
        assert!(app.input.gesture.guide_guides.is_empty());
        assert!(!view.transforming);
    }
}

fn double_click_enters_and_edits(stage: &Stage) {
    stage.clear();
    let frame = stage.add("FRAME", "Card", [300.0, 200.0, 300.0, 200.0], None);
    let inner = stage.add("RECTANGLE", "Inner", [40.0, 40.0, 80.0, 60.0], Some(&frame));
    let text = stage.text("Read the docs", (40.0, 130.0), Some(&frame));

    stage.select(&[&frame]);
    stage.double_click(370.0, 270.0);
    assert_eq!(stage.selected(), [inner], "into the frame, onto its layer");

    stage.select(&[&frame]);
    stage.double_click(345.0, 342.0);
    let (typed, word) = stage.typing().expect("the text opened");
    assert_eq!(typed, text);
    assert_eq!(word, "Read", "with the word under the pointer selected");
    stage.key(Key::Escape);
    assert_eq!(stage.typing(), None);
}

fn double_click_opens_generated_text(stage: &Stage) {
    stage.clear();
    stage.shell.borrow_mut().choose_tool("STICKY");
    stage.click(700.0, 400.0);
    stage.shell.borrow_mut().set_tool("SELECT");
    let sticky = stage.children(&stage.page())[0].clone();
    assert_eq!(stage.typing(), None);
    stage.app.borrow_mut().editor.clear_selection();
    stage.double_click(700.0, 400.0);
    let (typed, _) = stage.typing().expect("the note's text opened");
    assert_ne!(typed, sticky);
    assert_eq!(stage.selected(), [sticky], "the note stays selected");
    stage.key(Key::Escape);
}

fn text_by_mouse(stage: &Stage) {
    stage.clear();
    let text = stage.text("Read the docs", (400.0, 300.0), None);
    stage.double_click(405.0, 310.0);
    assert_eq!(stage.typing(), Some((text, "Read".to_owned())));

    stage.pause();
    stage.click(401.0, 310.0);
    let caret = |stage: &Stage| {
        let app = stage.app.borrow();
        app.input
            .text
            .as_ref()
            .map(|text| (text.anchor, text.cursor))
    };
    assert_eq!(caret(stage), Some((0, 0)));
    // Shift and a click reach from the caret to the pointer, past the end of the text.
    stage.pause();
    stage.with_key(Key::Shift, || stage.click(620.0, 310.0));
    assert_eq!(caret(stage), Some((0, 13)));

    // A drag selects between its ends.
    stage.pause();
    stage.drag((620.0, 310.0), (401.0, 310.0));
    assert_eq!(caret(stage), Some((13, 0)));

    // Three clicks take all of it, two a word.
    stage.pause();
    stage.click(405.0, 310.0);
    stage.click(405.0, 310.0);
    assert_eq!(
        stage.typing().map(|typing| typing.1).as_deref(),
        Some("Read")
    );
    stage.click(405.0, 310.0);
    assert_eq!(caret(stage), Some((0, 13)));
    stage.key(Key::Escape);
}

fn list_keys(stage: &Stage) {
    stage.clear();
    let text = stage.text("Read the docs", (400.0, 300.0), None);
    let style = |stage: &Stage| {
        let app = stage.app.borrow();
        app.document
            .graph()
            .node(&text)
            .and_then(|node| node.text_paragraphs.value())
            .and_then(|styles| styles.first().cloned())
            .map(|style| (style.list_type.as_str(), style.indentation))
    };
    stage.double_click(405.0, 310.0);
    stage.with_key(Key::Control, || {
        stage.with_key(Key::Shift, || stage.key("*"));
    });
    let listed = style(stage).expect("a list");
    assert_eq!(listed.0, "UNORDERED");
    stage.key(Key::Tab);
    assert_eq!(style(stage).expect("a list").1, listed.1 + 1.0);
    stage.with_key(Key::Shift, || stage.key(Key::Backtab));
    assert_eq!(style(stage).expect("a list").1, listed.1);
    assert_eq!(
        stage.typing().map(|typing| typing.1).as_deref(),
        Some("Read"),
        "typing goes on where it was"
    );
    stage.key(Key::Escape);
}

fn moving_changes_the_parent(stage: &Stage) {
    stage.clear();
    let frame = stage.add("FRAME", "Card", [300.0, 200.0, 300.0, 300.0], None);
    let shape = stage.add("RECTANGLE", "Shape", [800.0, 300.0, 60.0, 60.0], None);
    let page = stage.page();

    stage.drag_with((830.0, 330.0), (450.0, 350.0), || {
        let app = stage.app.borrow();
        assert_eq!(app.editor.view.drop_target_id.as_ref(), Some(&frame));
        assert!(app.editor.view.transforming);
    });
    assert_eq!(
        stage.parent(&shape).as_ref(),
        Some(&frame),
        "into the frame"
    );
    assert_eq!(stage.place(&shape), (420.0, 320.0));
    stage.no_preview_left();
    stage.is_one_step();
    assert_eq!(stage.parent(&shape).as_ref(), Some(&page));

    // Space keeps the parent.
    stage.down(830.0, 330.0);
    stage.move_to(700.0, 340.0);
    stage.hold(Key::Space);
    stage.move_to(500.0, 350.0);
    stage.move_to(450.0, 350.0);
    stage.up(450.0, 350.0);
    stage.let_go(Key::Space);
    assert_eq!(stage.parent(&shape).as_ref(), Some(&page), "Space kept it");
    assert_eq!(stage.app.borrow().editor.view.active_tool, "SELECT");
    stage.is_one_step();
}

fn alt_duplicates(stage: &Stage) {
    stage.clear();
    let shape = stage.add("RECTANGLE", "Shape", [500.0, 300.0, 60.0, 60.0], None);
    stage.with_key(Key::Alt, || stage.drag((530.0, 330.0), (730.0, 430.0)));
    let page = stage.page();
    let after = stage.children(&page);
    assert_eq!(after.len(), 2);
    assert_eq!(stage.place(&shape), (500.0, 300.0));
    let copy = after.iter().find(|id| **id != shape).expect("a copy");
    assert_eq!(stage.selected(), std::slice::from_ref(copy));
    stage.is_one_step();
    assert_eq!(stage.children(&page), [shape]);
}

fn auto_layout_shows_where_it_drops(stage: &Stage) {
    use scene_graph::types::LayoutMode;
    stage.clear();
    let row = stage.add_with(
        "FRAME",
        "Row",
        [300.0, 300.0, 400.0, 100.0],
        None,
        vec![
            NodeField::Layoutmode(Slot::Value(LayoutMode::Horizontal)),
            NodeField::Itemspacing(Slot::Value(20.0)),
        ],
    );
    let first = stage.add("RECTANGLE", "First", [0.0, 0.0, 80.0, 80.0], Some(&row));
    let second = stage.add("RECTANGLE", "Second", [100.0, 0.0, 80.0, 80.0], Some(&row));
    let guest = stage.add("RECTANGLE", "Guest", [800.0, 500.0, 40.0, 40.0], None);
    stage.drag_with((820.0, 520.0), (391.0, 340.0), || {
        let app = stage.app.borrow();
        assert!(app.editor.view.layout_insert_indicator.is_some());
        let mut state = app.screen_state(1.0, 800, 600).overlays;
        assert!(state.layout_insert_indicator.take().is_some(), "drawn too");
    });
    assert_eq!(stage.children(&row), [first, guest, second]);
    stage.no_preview_left();
    stage.is_one_step();
}

fn a_blur_drops_the_drag(stage: &Stage) {
    stage.clear();
    let shape = stage.add("RECTANGLE", "Shape", [500.0, 300.0, 60.0, 60.0], None);
    stage.down(530.0, 330.0);
    stage.move_to(600.0, 400.0);
    stage.shell.borrow_mut().window_blur();
    stage.no_preview_left();
    stage.up(600.0, 400.0);
    assert_eq!(stage.place(&shape), (500.0, 300.0));
    assert!(!stage.can_undo());
}

/// Nudge distances typed in Settings are what the arrow keys move by.
fn typed_nudge_distances(stage: &Stage) {
    let type_in = |id: &str, text: &str| {
        stage.shell.borrow_mut().settings_choose(id, "custom");
        // The field takes the caret a moment later, its number marked.
        for _ in 0..5 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        for letter in text.chars() {
            stage.key(letter.to_string());
        }
        stage.key(Key::Return);
    };
    stage.clear();
    let shape = stage.add("RECTANGLE", "Shape", [500.0, 300.0, 60.0, 60.0], None);
    stage
        .shell
        .borrow_mut()
        .open_settings_at(SettingsPage::Canvas);
    type_in("editing.nudge.small", "7");
    type_in("editing.nudge.large", "33");
    stage.shell.borrow_mut().close_settings();
    stage.select(&[&shape]);
    stage.key(Key::RightArrow);
    assert_eq!(stage.place(&shape), (507.0, 300.0));
    stage.with_key(Key::Shift, || stage.key(Key::DownArrow));
    assert_eq!(stage.place(&shape), (507.0, 333.0));
    for id in ["editing.nudge.small", "editing.nudge.large"] {
        stage.shell.borrow_mut().settings_reset(id);
    }
    // The run of nudges becomes its undo step 300 ms later, here and not in the next scenario.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
}

fn closing_drops_the_drag(stage: &Stage) {
    let drag = || {
        stage.clear();
        let shape = stage.add("RECTANGLE", "Shape", [499.0, 300.0, 60.0, 60.0], None);
        // An edit to ask about: the document stays open behind the question.
        stage.select(&[&shape]);
        stage.key(Key::RightArrow);
        stage.down(530.0, 330.0);
        stage.move_to(600.0, 400.0);
        assert!(stage.app.borrow().input.dragging());
        assert_ne!(stage.place(&shape), (500.0, 300.0), "previewed");
        shape
    };
    let shape = drag();
    stage.shell.borrow_mut().request_quit();
    stage.no_preview_left();
    assert_eq!(stage.place(&shape), (500.0, 300.0), "the window closes");
    // Autosave may have saved it already; then there is nothing to ask.
    if stage.window.get_unsaved_open() {
        stage.shell.borrow_mut().unsaved_answer(2);
    }
    stage.up(600.0, 400.0);

    // Closing saves what autosave still owes and asks only when that is not enough.
    let autosave = |enabled: bool| {
        let mut app = stage.app.borrow_mut();
        app.services.autosave.set_autosave_enabled(enabled);
    };
    autosave(false);
    let shape = drag();
    let tab = {
        let shell = stage.shell.borrow();
        let workspace = shell.workspace.borrow();
        workspace.registry.active_tab_id().to_owned()
    };
    stage.shell.borrow_mut().close_tab(&tab);
    stage.no_preview_left();
    assert_eq!(stage.place(&shape), (500.0, 300.0), "the tab closes");
    assert!(stage.window.get_unsaved_open());
    stage.shell.borrow_mut().unsaved_answer(2);
    stage.up(600.0, 400.0);
    autosave(true);
}

fn escape_ends_a_rotation(stage: &Stage) {
    stage.clear();
    let shape = stage.add("RECTANGLE", "Shape", [500.0, 300.0, 200.0, 160.0], None);
    stage.select(&[&shape]);
    stage.down(708.0, 468.0);
    stage.move_to(600.0, 560.0);
    assert!(stage.app.borrow().input.dragging());
    stage.key(Key::Escape);
    stage.no_preview_left();
    stage.up(600.0, 560.0);
    let rotation = {
        let app = stage.app.borrow();
        let node = app.document.graph().node(&shape);
        node.and_then(|node| node.rotation.value().copied())
    };
    assert_eq!(rotation.unwrap_or(0.0), 0.0);
    assert!(!stage.can_undo());
    assert_eq!(stage.selected(), [shape], "Escape only ended the drag");
}

/// The Scale tool's handles scale the layer with what is in it; the panel and the canvas follow.
fn the_scale_tool_scales(stage: &Stage) {
    stage.clear();
    let stroke = decode_node_patch(
        r#"{"strokes":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"weight":2,"opacity":1,"visible":true,"align":"INSIDE"}]}"#,
    )
    .expect("strokes");
    let frame = stage.add_with(
        "FRAME",
        "Card",
        [400.0, 200.0, 200.0, 100.0],
        None,
        stroke.0,
    );
    let text = stage.text("Hello", (20.0, 20.0), Some(&frame));
    let sizes = || {
        let app = stage.app.borrow();
        let graph = app.document.graph();
        let (frame, text) = (graph.node(&frame).unwrap(), graph.node(&text).unwrap());
        (
            frame.width.value().copied().unwrap(),
            frame.strokes.value().unwrap()[0].weight,
            text.font_size.value().copied().unwrap(),
        )
    };
    let colour = |x: usize, y: usize| {
        let mut app = stage.app.borrow_mut();
        let (pixels, width, _) = app.render_panes_rgba(1.0, true).expect("raster");
        let scale = f64::from(width) / app.viewport.width;
        let at = |part: usize| (part as f64 * scale) as usize;
        pixels[(at(y) * width as usize + at(x)) * 4]
    };
    let (_, _, font) = sizes();
    stage.select(&[&frame]);
    stage.shell.borrow_mut().choose_tool("SCALE");
    stage.move_to(600.0, 300.0);
    assert!(stage.window.get_canvas_cursor_drawn(), "a scale corner");
    assert_ne!(colour(780, 330), 204);
    let panels = stage.window.global::<Panels>();
    stage.drag_with((600.0, 300.0), (800.0, 400.0), || {
        assert_eq!(sizes(), (400.0, 4.0, font * 2.0));
        assert_eq!(panels.get_scale_width(), "400");
        assert_eq!(panels.get_scale_height(), "200");
        assert_eq!(colour(780, 330), 204, "the canvas shows the larger frame");
    });
    assert_eq!(sizes(), (400.0, 4.0, font * 2.0));
    stage.is_one_step();
    assert_eq!(sizes(), (200.0, 2.0, font));

    stage.down(600.0, 300.0);
    stage.move_to(800.0, 400.0);
    assert_eq!(sizes(), (400.0, 4.0, font * 2.0));
    stage.key(Key::Escape);
    stage.no_preview_left();
    stage.up(800.0, 400.0);
    assert_eq!(sizes(), (200.0, 2.0, font));
    assert_eq!(panels.get_scale_width(), "200");
    assert!(!stage.can_undo());

    // A title takes the press before the rotation corner it lies in.
    stage.pause();
    stage.drag((405.0, 188.0), (505.0, 238.0));
    assert_eq!(stage.place(&frame), (500.0, 250.0));
    stage.is_one_step();
    stage.shell.borrow_mut().set_tool("SELECT");
}

fn titles(stage: &Stage) {
    stage.clear();
    let frame = stage.add("FRAME", "Card", [500.0, 300.0, 200.0, 100.0], None);
    let title = (510.0, 288.0);
    stage.move_to(title.0, title.1);
    assert_eq!(
        stage.app.borrow().editor.view.hovered_node_id.as_ref(),
        Some(&frame)
    );
    stage.click(title.0, title.1);
    assert_eq!(stage.selected(), std::slice::from_ref(&frame));

    stage.pause();
    stage.drag(title, (title.0 + 100.0, title.1 + 50.0));
    assert_eq!(stage.place(&frame), (600.0, 350.0));
    stage.is_one_step();

    stage.double_click(title.0, title.1);
    let ui = stage.window.global::<CanvasUi>();
    assert!(ui.get_title_open());
    assert_eq!(ui.get_title_text(), "Card");
    for letter in ["N", "e", "w"] {
        stage.key(letter);
    }
    stage.key(Key::Return);
    assert!(!ui.get_title_open());
    assert_eq!(stage.name(&frame), "New");
    stage.is_one_step();
    assert_eq!(stage.name(&frame), "Card");

    stage.double_click(title.0, title.1);
    stage.key("X");
    stage.key(Key::Escape);
    assert!(!ui.get_title_open());
    assert_eq!(stage.name(&frame), "Card");
    assert!(!stage.can_undo());
}

fn selection_keys(stage: &Stage) {
    stage.clear();
    let frame = stage.add("FRAME", "Card", [300.0, 200.0, 300.0, 200.0], None);
    let first = stage.add("RECTANGLE", "First", [10.0, 10.0, 50.0, 50.0], Some(&frame));
    let second = stage.add(
        "RECTANGLE",
        "Second",
        [90.0, 10.0, 50.0, 50.0],
        Some(&frame),
    );
    stage.select(&[&frame]);
    stage.key(Key::Return);
    assert_eq!(stage.selected().len(), 2, "Enter takes the children");
    stage.with_key(Key::Shift, || stage.key(Key::Return));
    assert_eq!(stage.selected(), std::slice::from_ref(&frame));

    stage.select(&[&first]);
    stage.key(Key::Tab);
    assert_eq!(stage.selected(), std::slice::from_ref(&second));
    stage.with_key(Key::Shift, || stage.key(Key::Backtab));
    assert_eq!(stage.selected(), std::slice::from_ref(&first));

    stage.key("4");
    stage.key("5");
    let opacity = {
        let app = stage.app.borrow();
        app.document
            .graph()
            .node(&first)
            .and_then(|node| node.opacity.value().copied())
    };
    assert_eq!(opacity, Some(0.45));
    stage.is_one_step();

    for (command, expected) in [
        ("selection.selectParent", &frame),
        ("selection.selectNextSibling", &second),
        ("selection.selectPreviousSibling", &second),
    ] {
        stage.select(&[&first]);
        assert!(stage.shell.borrow_mut().dispatch(command), "{command}");
        assert_eq!(
            stage.selected(),
            std::slice::from_ref(expected),
            "{command}"
        );
    }
}

fn space_is_the_hand(stage: &Stage) {
    stage.clear();
    let pan = |stage: &Stage| {
        let app = stage.app.borrow();
        (app.viewport.pan_x, app.viewport.pan_y)
    };
    let tool = |stage: &Stage| stage.app.borrow().editor.view.active_tool;
    stage.move_to(500.0, 400.0);
    stage.hold(Key::Space);
    assert_eq!(tool(stage), "HAND");
    stage.drag((500.0, 400.0), (530.0, 420.0));
    assert_eq!(pan(stage), (30.0, 20.0));
    stage.drag((530.0, 420.0), (500.0, 400.0));
    stage.let_go(Key::Space);
    assert_eq!(tool(stage), "SELECT");
    assert_eq!(pan(stage), (0.0, 0.0));
}

fn cursors(stage: &Stage) {
    stage.clear();
    let shape = stage.add("RECTANGLE", "Shape", [500.0, 300.0, 200.0, 160.0], None);
    stage.move_to(600.0, 380.0);
    assert!(!stage.window.get_canvas_cursor_drawn());
    stage.select(&[&shape]);
    stage.move_to(700.0, 460.0);
    assert!(stage.window.get_canvas_cursor_drawn(), "a resize corner");
    let resize = stage.window.get_canvas_cursor_image();
    stage.move_to(708.0, 468.0);
    assert!(stage.window.get_canvas_cursor_drawn(), "a rotation corner");
    assert!(stage.window.get_canvas_cursor_image() != resize);
    stage.move_to(900.0, 700.0);
    assert!(!stage.window.get_canvas_cursor_drawn());
}

fn hover_redraws_only_on_a_change(stage: &Stage) {
    stage.clear();
    stage.add("RECTANGLE", "Shape", [500.0, 300.0, 200.0, 160.0], None);
    stage.move_to(600.0, 380.0);
    stage.app.borrow_mut().dirty = false;
    stage.move_to(604.0, 384.0);
    assert!(
        !stage.app.borrow().dirty,
        "the same layer under the pointer"
    );
    stage.move_to(900.0, 700.0);
    assert!(stage.app.borrow().dirty);
}

fn alt_measures(stage: &Stage) {
    stage.clear();
    let one = stage.add("RECTANGLE", "One", [300.0, 300.0, 100.0, 100.0], None);
    stage.add("RECTANGLE", "Two", [600.0, 300.0, 100.0, 100.0], None);
    stage.select(&[&one]);
    stage.move_to(650.0, 350.0);
    let mode = |stage: &Stage| stage.app.borrow().editor.view.measurement_mode;
    assert_eq!(mode(stage), "off");
    stage.hold(Key::Alt);
    assert_eq!(mode(stage), "shallow");
    stage.let_go(Key::Alt);
    assert_eq!(mode(stage), "off");
}

fn guides(stage: &Stage) {
    stage.clear();
    stage.app.borrow_mut().show_rulers = true;
    let positions = |stage: &Stage| {
        let app = stage.app.borrow();
        let page = app.document.graph().node(&app.editor.state.current_page_id);
        page.and_then(|page| page.guides.value())
            .map(|guides| {
                guides
                    .iter()
                    .map(|guide| guide.position)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    stage.drag((5.0, 500.0), (400.0, 500.0));
    assert_eq!(positions(stage), [400.0], "pulled from the ruler");
    stage.drag((400.0, 600.0), (450.0, 600.0));
    assert_eq!(positions(stage), [450.0], "moved");
    stage.click(450.0, 700.0);
    stage.key(Key::Delete);
    assert!(positions(stage).is_empty(), "deleted");
    stage.app.borrow_mut().show_rulers = false;
}

fn padding_and_its_value(stage: &Stage) {
    use scene_graph::types::LayoutMode;
    stage.clear();
    let frame = stage.add_with(
        "FRAME",
        "Column",
        [500.0, 300.0, 240.0, 240.0],
        None,
        vec![
            NodeField::Layoutmode(Slot::Value(LayoutMode::Vertical)),
            NodeField::Paddingleft(Slot::Value(40.0)),
            NodeField::Paddingtop(Slot::Value(40.0)),
        ],
    );
    stage.add(
        "RECTANGLE",
        "Child",
        [40.0, 40.0, 100.0, 60.0],
        Some(&frame),
    );
    let padding = |stage: &Stage| {
        let app = stage.app.borrow();
        app.document
            .graph()
            .node(&frame)
            .and_then(|node| node.padding_top.value().copied())
    };
    stage.select(&[&frame]);
    let ui = stage.window.global::<CanvasUi>();
    stage.double_click(620.0, 320.0);
    assert!(ui.get_value_open());
    assert_eq!(ui.get_value_text(), "40");
    // As in the TS app the field waits for a click; the canvas keeps the keys until then.
    let field = LogicalPosition::new(ui.get_value_x() + 10.0, ui.get_value_y() - 54.0);
    stage.send(WindowEvent::PointerMoved { position: field });
    let button = PointerEventButton::Left;
    stage.send(WindowEvent::PointerPressed {
        position: field,
        button,
    });
    stage.send(WindowEvent::PointerReleased {
        position: field,
        button,
    });
    stage.key("1");
    stage.key("6");
    assert_eq!(padding(stage), Some(16.0), "shown while it is typed");
    stage.key(Key::Return);
    assert!(!ui.get_value_open());
    assert_eq!(padding(stage), Some(16.0));
    stage.is_one_step();
    assert_eq!(padding(stage), Some(40.0));

    stage.select(&[&frame]);
    stage.double_click(620.0, 320.0);
    assert!(ui.get_value_open());
    stage.key(Key::Escape);
    assert!(!ui.get_value_open(), "gone with the selection");
    assert!(!stage.can_undo());

    // With Shift the edge moves by the big nudge of the settings.
    let big_nudge = |distance: f64| {
        let shell = stage.shell.borrow();
        let mut workspace = shell.workspace.borrow_mut();
        workspace.set_preference(&["editing", "nudge", "large"], serde_json::json!(distance));
    };
    big_nudge(8.0);
    stage.select(&[&frame]);
    stage.hold(Key::Shift);
    stage.drag((620.0, 320.0), (620.0, 333.0));
    stage.let_go(Key::Shift);
    big_nudge(10.0);
    assert_eq!(padding(stage), Some(56.0));
    stage.is_one_step();
}

/// `Shift` on a gap: the children move apart in steps of the big nudge, not point by point.
fn a_gap_and_its_value(stage: &Stage) {
    use scene_graph::types::LayoutMode;
    stage.clear();
    let frame = stage.add_with(
        "FRAME",
        "Column",
        [500.0, 300.0, 240.0, 320.0],
        None,
        vec![
            NodeField::Layoutmode(Slot::Value(LayoutMode::Vertical)),
            NodeField::Itemspacing(Slot::Value(40.0)),
        ],
    );
    stage.add("RECTANGLE", "One", [0.0, 0.0, 100.0, 60.0], Some(&frame));
    let two = stage.add("RECTANGLE", "Two", [0.0, 100.0, 100.0, 60.0], Some(&frame));
    let gap = |stage: &Stage| {
        let app = stage.app.borrow();
        app.document
            .graph()
            .node(&frame)
            .and_then(|node| node.item_spacing.value().copied())
    };
    assert_eq!(gap(stage), Some(40.0));
    assert_eq!(stage.place(&two).1, 400.0);

    let big_nudge = |distance: f64| {
        let shell = stage.shell.borrow();
        let mut workspace = shell.workspace.borrow_mut();
        workspace.set_preference(&["editing", "nudge", "large"], serde_json::json!(distance));
    };
    big_nudge(8.0);
    stage.select(&[&frame]);
    stage.hold(Key::Shift);
    // The middle of the gap, which is below the first child and right of both.
    stage.drag_with((680.0, 380.0), (680.0, 393.0), || {
        assert_eq!(gap(stage), Some(56.0), "follows while it is dragged");
        assert_eq!(stage.place(&two).1, 416.0);
    });
    stage.let_go(Key::Shift);
    big_nudge(10.0);
    assert_eq!(gap(stage), Some(56.0));
    assert_eq!(stage.place(&two).1, 416.0, "the second child stays there");
    stage.is_one_step();
    assert_eq!(gap(stage), Some(40.0));
}

fn corner_radius_handle(stage: &Stage) {
    stage.clear();
    let shape = stage.add("RECTANGLE", "Shape", [500.0, 300.0, 200.0, 160.0], None);
    stage.select(&[&shape]);
    stage.move_to(600.0, 380.0);
    let handle = {
        let app = stage.app.borrow();
        app.input.gesture.shape_handle_hover.clone()
    };
    assert!(handle.is_some(), "the handles show inside the selection");
    // `RADIUS_HANDLE_INSET`: at radius 0 the handle rests a little inside its corner.
    let mut grabbed = None;
    for inset in 6..30 {
        let at = 500.0 + f64::from(inset);
        stage.move_to(at, at - 200.0);
        let app = stage.app.borrow();
        if app
            .input
            .gesture
            .shape_handle_hover
            .as_ref()
            .is_some_and(|hover| hover.handle.is_some())
        {
            grabbed = Some(at);
            break;
        }
    }
    let at = grabbed.expect("a radius handle near the corner");
    stage.drag((at, at - 200.0), (at + 20.0, at - 180.0));
    let radius = {
        let app = stage.app.borrow();
        app.document
            .graph()
            .node(&shape)
            .and_then(|node| node.corner_radius.value().copied())
    };
    assert!(radius.is_some_and(|radius| radius > 5.0), "{radius:?}");
    stage.is_one_step();
}

fn handles_of_the_other_shapes(stage: &Stage) {
    for (kind, name) in [
        ("POLYGON", "count"),
        ("STAR", "ratio"),
        ("ELLIPSE", "arcEnd"),
    ] {
        stage.clear();
        let shape = stage.add(kind, "Shape", [500.0, 300.0, 200.0, 160.0], None);
        stage.select(&[&shape]);
        let grabbed = (0..40 * 32)
            .map(|step| {
                (
                    502.0 + f64::from(step % 40) * 5.0,
                    302.0 + f64::from(step / 40) * 5.0,
                )
            })
            .find(|&(x, y)| {
                stage.move_to(x, y);
                let app = stage.app.borrow();
                let hover = app.input.gesture.shape_handle_hover.as_ref();
                hover.is_some_and(|hover| hover.handle.is_some_and(|handle| handle.name() == name))
            });
        let (x, y) = grabbed.unwrap_or_else(|| panic!("{kind} has a {name} handle"));
        let look = || {
            let app = stage.app.borrow();
            let node = app.document.graph().node(&shape).expect("shape").clone();
            format!(
                "{:?} {:?} {:?}",
                node.point_count, node.star_inner_radius, node.arc_data
            )
        };
        let before = look();
        stage.drag((x, y), (x - 30.0, y + 60.0));
        assert_ne!(look(), before, "{kind}");
        stage.is_one_step();
        assert_eq!(look(), before, "{kind}");
    }
}

fn a_line_end_is_dragged(stage: &Stage) {
    stage.clear();
    let stroke = r#"{"strokes":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"weight":2,"opacity":1,"visible":true,"align":"CENTER"}]}"#;
    let stroke = decode_node_patch(stroke).expect("stroke").0;
    let line = stage.add_with("LINE", "Line", [500.0, 300.0, 200.0, 0.0], None, stroke);
    stage.select(&[&line]);
    stage.with_key(Key::Control, || {
        stage.drag((700.0, 300.0), (650.0, 420.0));
    });
    let length = {
        let app = stage.app.borrow();
        let node = app.document.graph().node(&line).expect("line");
        let side = |value: Option<&f64>| value.copied().unwrap_or(0.0);
        side(node.width.value()).hypot(side(node.height.value()))
    };
    assert!((length - 150.0_f64.hypot(120.0)).abs() < 1.5, "{length}");
    stage.is_one_step();
}

fn a_note_is_scaled(stage: &Stage) {
    stage.clear();
    stage.shell.borrow_mut().choose_tool("STICKY");
    stage.click(500.0, 400.0);
    stage.key(Key::Escape);
    stage.shell.borrow_mut().set_tool("SELECT");
    let note = stage.children(&stage.page())[0].clone();
    let size = || {
        let app = stage.app.borrow();
        let node = app.document.graph().node(&note).expect("note");
        let side = |value: Option<&f64>| value.copied().unwrap_or(0.0);
        (side(node.width.value()), side(node.height.value()))
    };
    let (width, height) = size();
    let (x, y) = stage.place(&note);
    stage.select(&[&note]);
    stage.app.borrow_mut().editor.undo.clear();
    stage.pause();
    stage.drag(
        (x + width, y + height),
        (x + width + 120.0, y + height + 120.0),
    );
    let scaled = size();
    assert!(scaled.0 > width + 60.0, "{scaled:?} from {width}");
    assert!((scaled.0 / scaled.1 - width / height).abs() < 0.02, "whole");
    stage.is_one_step();
    assert_eq!(size(), (width, height));

    stage.pause();
    stage.select(&[&note]);
    stage.drag(
        (x + width, y + height / 2.0),
        (x + width + 150.0, y + height / 2.0),
    );
    assert!(size().0 > width + 60.0, "a side makes the note wide");
    assert_eq!(size().1, height);
    stage.is_one_step();
}

fn children_keep_their_constraints(stage: &Stage) {
    stage.clear();
    let frame = stage.add("FRAME", "Card", [500.0, 300.0, 200.0, 160.0], None);
    let pinned = decode_node_patch(r#"{"horizontalConstraint":"MAX"}"#).expect("patch");
    let inner = stage.add_with(
        "RECTANGLE",
        "Inner",
        [140.0, 20.0, 40.0, 40.0],
        Some(&frame),
        pinned.0,
    );
    stage.select(&[&frame]);
    stage.drag((700.0, 460.0), (800.0, 460.0));
    assert_eq!(stage.place(&inner).0, 740.0, "stays at the right edge");
    stage.is_one_step();
    assert_eq!(stage.place(&inner).0, 640.0);

    stage.pause();
    stage.select(&[&frame]);
    stage.with_key(Key::Control, || {
        stage.drag((700.0, 460.0), (800.0, 460.0));
    });
    assert_eq!(stage.place(&inner).0, 640.0, "Command sets them aside");
}

fn wheel_and_grid_settings(stage: &Stage) {
    stage.clear();
    let zoom = || stage.app.borrow().viewport.zoom;
    let scroll = |delta_y: f32| {
        stage.send(WindowEvent::PointerScrolled {
            position: stage.at(600.0, 400.0),
            delta_x: 0.0,
            delta_y,
        });
    };
    let reset = || {
        let mut app = stage.app.borrow_mut();
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (0.0, 0.0, 1.0);
        app.sync_view();
    };
    let switch = |id: &str| stage.shell.borrow_mut().settings_press(id);

    scroll(120.0);
    assert_eq!(zoom(), 1.0, "a plain wheel scrolls");
    switch("navigation.wheelZoom");
    scroll(120.0);
    let up = zoom();
    assert!(up != 1.0, "and zooms once the setting is on");
    reset();
    stage.pause();
    switch("navigation.invertZoom");
    scroll(120.0);
    assert!(
        (zoom() > 1.0) != (up > 1.0),
        "turned round: {up} {}",
        zoom()
    );
    switch("navigation.invertZoom");
    switch("navigation.wheelZoom");
    reset();

    let grid = || stage.app.borrow().show_pixel_grid;
    assert!(grid());
    switch("view.pixelGrid");
    assert!(!grid());
    switch("view.pixelGrid");
    assert!(grid());
}

fn path_editing(stage: &Stage) {
    stage.clear();
    let id = stage.add("VECTOR", "Path", [400.0, 300.0, 100.0, 100.0], None);
    let square = r##"{"vectorNetwork":{"vertices":[{"x":0,"y":0},{"x":100,"y":0},{"x":100,"y":100},{"x":0,"y":100}],"segments":[{"start":0,"end":1,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}},{"start":1,"end":2,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}},{"start":2,"end":3,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}},{"start":3,"end":0,"tangentStart":{"x":0,"y":0},"tangentEnd":{"x":0,"y":0}}],"regions":[{"windingRule":"NONZERO","loops":[[0,1,2,3]]}]},"fills":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"opacity":1,"visible":true}]}"##;
    stage
        .app
        .borrow_mut()
        .document
        .graph_mut()
        .update_node(&id, decode_node_patch(square).expect("patch"))
        .expect("path");
    let first = || {
        let app = stage.app.borrow();
        let path = app.input.open_path(app.document.graph())?;
        let at = |key: &str| path.vertices[0].get(key)?.as_f64();
        Some((at("x")?, at("y")?))
    };
    let picked = || {
        let app = stage.app.borrow();
        let path = app.input.gesture.node_edit.as_ref()?;
        let mut points: Vec<usize> = path.selected_vertices.iter().copied().collect();
        points.sort_unstable();
        Some(points)
    };
    stage.double_click(450.0, 350.0);
    assert_eq!(
        first(),
        Some((400.0, 300.0)),
        "a double-click opens the path"
    );

    stage.pause();
    stage.click(400.0, 300.0);
    assert_eq!(picked(), Some(vec![0]));
    stage.key(Key::RightArrow);
    assert_eq!(first(), Some((401.0, 300.0)), "the arrows move the point");
    assert_eq!(stage.place(&id), (400.0, 300.0), "not the layer");
    assert!(stage.undo());
    assert_eq!(first(), Some((400.0, 300.0)), "undo stays in the path");

    stage.pause();
    stage.drag((400.0, 300.0), (380.0, 270.0));
    assert_eq!(first(), Some((380.0, 270.0)));

    stage.key("x");
    let cutting = || {
        let app = stage.app.borrow();
        app.input
            .gesture
            .node_edit
            .as_ref()
            .map(|path| path.cut_tool)
    };
    assert_eq!(cutting(), Some(true));
    stage.key(Key::Escape);
    assert_eq!(
        cutting(),
        Some(false),
        "Escape puts the cut tool down first"
    );
    stage.key(Key::Escape);
    assert_eq!(cutting(), None, "then it ends the path");
    assert_eq!(stage.place(&id), (380.0, 270.0));
    stage.is_one_step();

    // Enter opens the selected path; two points line up; Delete takes points, not the layer.
    stage.select(&[&id]);
    stage.key(Key::Return);
    stage.pause();
    stage.click(400.0, 300.0);
    stage.with_key(Key::Shift, || stage.click(500.0, 400.0));
    assert_eq!(picked(), Some(vec![0, 2]));
    stage
        .window
        .global::<Panels>()
        .invoke_action("align-right".into());
    assert_eq!(first(), Some((500.0, 300.0)));
    assert!(stage.undo());
    assert_eq!(picked(), Some(Vec::new()), "undo lets the points go");
    stage.pause();
    stage.click(400.0, 300.0);
    stage.key(Key::Delete);
    assert_eq!(picked(), Some(Vec::new()));
    assert_eq!(stage.children(&stage.page()), std::slice::from_ref(&id));
    stage.key(Key::Escape);

    // A path whose layer goes away closes.
    stage.select(&[&id]);
    stage.key(Key::Return);
    assert!(stage.app.borrow().path_open());
    stage
        .app
        .borrow_mut()
        .document
        .graph_mut()
        .delete_node(&id)
        .expect("delete");
    assert!(!stage.app.borrow().path_open());
    stage.move_to(600.0, 600.0);
    assert!(stage.app.borrow().input.gesture.node_edit.is_none());
}

fn pencil_draws_while_it_moves(stage: &Stage) {
    stage.clear();
    stage.shell.borrow_mut().choose_tool("PENCIL");
    let drawn = || {
        let app = stage.app.borrow();
        let stroke = app.screen_state(1.0, 800, 600).overlays.pencil_state;
        stroke.map(|stroke| stroke.points.len())
    };
    stage.drag_with((300.0, 300.0), (420.0, 360.0), || {
        assert!(drawn().is_some_and(|points| points > 2), "the stroke shows");
    });
    assert_eq!(drawn(), None);
    assert_eq!(stage.children(&stage.page()).len(), 1);
    stage.is_one_step();
    stage.shell.borrow_mut().set_tool("SELECT");
}

fn links_are_followed_with_command(stage: &Stage) {
    stage.clear();
    let target = stage.add("RECTANGLE", "Target", [900.0, 600.0, 80.0, 60.0], None);
    let text = stage.text("Read the docs", (400.0, 300.0), None);
    let link = format!(
        r#"{{"styleRuns":[{{"start":0,"length":13,"style":{{"hyperlink":{{"type":"NODE","value":"{}"}}}}}}]}}"#,
        target.spelled()
    );
    stage
        .app
        .borrow_mut()
        .document
        .graph_mut()
        .update_node(&text, decode_node_patch(&link).expect("patch"))
        .expect("link");
    stage.click(410.0, 310.0);
    assert_eq!(stage.selected(), [text], "a plain click selects the text");
    stage.pause();
    stage.with_key(Key::Control, || {
        stage.move_to(411.0, 310.0);
        assert_eq!(stage.window.get_canvas_cursor(), 9, "the hand of a link");
        stage.click(411.0, 310.0);
    });
    assert_eq!(
        stage.selected(),
        [target],
        "\u{2318} and a click go to its target"
    );
    let mut app = stage.app.borrow_mut();
    (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (0.0, 0.0, 1.0);
    app.sync_view();
}

fn a_title_has_the_menu_of_its_layer(stage: &Stage) {
    stage.clear();
    let frame = stage.add("FRAME", "Card", [500.0, 300.0, 200.0, 100.0], None);
    stage.move_to(510.0, 288.0);
    for event in [
        WindowEvent::PointerPressed {
            position: stage.at(510.0, 288.0),
            button: PointerEventButton::Right,
        },
        WindowEvent::PointerReleased {
            position: stage.at(510.0, 288.0),
            button: PointerEventButton::Right,
        },
    ] {
        stage.send(event);
    }
    assert_eq!(stage.selected(), [frame]);
    assert!(stage.window.global::<ContextMenuUi>().get_open());
    stage.key(Key::Escape);
    assert!(!stage.window.global::<ContextMenuUi>().get_open());
}

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20"><rect width="40" height="20" fill="#f00"/></svg>"##;

fn png(width: i32, height: i32) -> Vec<u8> {
    let mut surface = skia_safe::surfaces::raster_n32_premul((width, height)).expect("surface");
    surface.canvas().clear(skia_safe::Color::BLUE);
    surface
        .image_snapshot()
        .encode(None, skia_safe::EncodedImageFormat::PNG, None)
        .expect("png")
        .as_bytes()
        .to_vec()
}

fn files_dropped_on_the_canvas(stage: &Stage) {
    stage.clear();
    let dir = std::env::temp_dir().join(format!("pairdraw-canvas-{}", std::process::id()));
    let (image, svg) = (dir.join("Photo.png"), dir.join("Mark.svg"));
    std::fs::write(&image, png(60, 40)).expect("png");
    std::fs::write(&svg, SVG).expect("svg");
    let on = |x: f64, y: f64| {
        let at = stage.at(x, y);
        Some((at.x, at.y))
    };
    let ui = stage.window.global::<CanvasUi>();

    let shell = || stage.shell.borrow_mut();
    shell().canvas_files_dragged(on(500.0, 400.0));
    assert!(ui.get_drop_shown());
    assert_eq!(ui.get_drop_width(), stage.window.get_canvas_width());
    // Over the sidebar the canvas does not take them.
    shell().canvas_files_dragged(Some((5.0, 400.0)));
    assert!(!ui.get_drop_shown());
    shell().canvas_files_dragged(on(500.0, 400.0));
    shell().canvas_files_drag_ended();
    assert!(!ui.get_drop_shown());

    shell().canvas_files_dropped(&[image.clone(), svg.clone()], on(500.0, 400.0));
    let layers = stage.children(&stage.page());
    assert_eq!(layers.len(), 2);
    assert_eq!(stage.selected(), layers);
    // 60 + 20 + 40 wide around the pointer, tops level.
    assert_eq!(stage.place(&layers[0]), (440.0, 380.0));
    assert_eq!(stage.place(&layers[1]), (520.0, 380.0));
    assert_eq!(
        (stage.name(&layers[0]), stage.name(&layers[1])),
        ("Photo".into(), "Mark".into())
    );
    stage.is_one_step();
    assert!(stage.children(&stage.page()).is_empty());
    assert!(shell().dispatch("edit.redo"));
    assert_eq!(
        stage.children(&stage.page()),
        layers,
        "redo brings both back"
    );
    assert!(
        !stage.children(&layers[1]).is_empty(),
        "with what they hold"
    );

    // On the sidebar an image goes nowhere.
    shell().canvas_files_dropped(&[image], Some((5.0, 400.0)));
    assert_eq!(stage.children(&stage.page()).len(), 2);
}

fn images_are_pasted(stage: &Stage) {
    stage.clear();
    stage.move_to(600.0, 300.0);
    stage
        .shell
        .borrow_mut()
        .u6
        .os_clipboard
        .write_image(&png(60, 40))
        .expect("clipboard");
    assert!(stage.shell.borrow_mut().dispatch("paste"));
    let layers = stage.children(&stage.page());
    assert_eq!(layers.len(), 1);
    assert_eq!(
        stage.place(&layers[0]),
        (570.0, 280.0),
        "around the pointer"
    );
    stage.is_one_step();
    let _ = stage.shell.borrow_mut().u6.os_clipboard.write_text("");
}

/// Fonts join the document, documents open once, anything else says why it does not.
fn other_files_dropped_on_the_window(stage: &Stage) {
    let dir = std::env::temp_dir().join(format!("pairdraw-canvas-{}", std::process::id()));
    let other = dir.join("other.pen");
    std::fs::write(&other, r#"{"version":"2.8","children":[]}"#).expect("write");
    let (fake, unknown) = (dir.join("fake.ttf"), dir.join("notes.xyz"));
    std::fs::write(&fake, "no font").expect("write");
    std::fs::write(&unknown, "notes").expect("write");
    let drop = |files: &[std::path::PathBuf]| {
        stage.shell.borrow_mut().canvas_files_dropped(files, None);
    };
    let toasts = || {
        let toasts = stage.window.get_toasts();
        toasts
            .iter()
            .map(|toast| toast.message.to_string())
            .collect::<Vec<_>>()
            .join("|")
    };

    drop(&[fake]);
    assert!(
        toasts().contains("Could not open \u{201c}fake.ttf\u{201d}: not a font file"),
        "{}",
        toasts()
    );
    drop(&[unknown]);
    assert!(
        toasts().contains("Could not open \u{201c}notes.xyz\u{201d}: Unsupported document format"),
        "{}",
        toasts()
    );

    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("ui/fonts/InstrumentSans-Variable.ttf");
    let fonts = || stage.app.borrow().document.fonts.values().len();
    assert_eq!(fonts(), 0);
    drop(&[font]);
    assert_eq!(fonts(), 1, "the font belongs to the document");

    let tabs = || {
        stage
            .shell
            .borrow()
            .workspace
            .borrow()
            .document_tabs()
            .len()
    };
    let front = || {
        let shell = stage.shell.borrow();
        let workspace = shell.workspace.borrow();
        workspace.registry.active_tab_id().to_owned()
    };
    let (before, first) = (tabs(), front());
    drop(std::slice::from_ref(&other));
    assert_eq!(tabs(), before + 1);
    let opened = front();
    assert_ne!(opened, first);
    stage.shell.borrow_mut().open_file(&dir.join("doc.pen"));
    assert_eq!(
        (tabs(), front()),
        (before + 1, first),
        "the tab that has the file"
    );
    drop(&[other]);
    assert_eq!((tabs(), front()), (before + 1, opened));
}

const GRADIENT: &str = r#"{"fills":[{"type":"GRADIENT_LINEAR","visible":true,"opacity":1,"color":{"r":0,"g":0,"b":0,"a":1},
"gradientTransform":{"m00":1,"m01":0,"m02":0,"m10":0,"m11":1,"m12":0},
"gradientStops":[{"position":0,"color":{"r":1,"g":0.3,"b":0.2,"a":1}},{"position":0.5,"color":{"r":1,"g":0.85,"b":0.2,"a":1}},{"position":1,"color":{"r":0.2,"g":0.4,"b":1,"a":1}}]}]}"#;

impl Stage {
    fn first_fill(&self, id: &JsString) -> Fill {
        let app = self.app.borrow();
        let node = app.document.graph().node(id).expect("the layer");
        node.fills.value().expect("fills")[0].clone()
    }

    fn patch(&self, id: &JsString, json: &str) {
        let patch = decode_node_patch(json).expect("patch");
        let mut app = self.app.borrow_mut();
        app.document
            .graph_mut()
            .update_node(id, patch)
            .expect("update");
    }

    fn overlays(&self) -> ScreenOverlays {
        self.app.borrow().screen_state(1.0, 1200, 900).overlays
    }

    /// Where the drawn line of the gradient being edited starts and ends.
    fn gradient_line(&self) -> [f64; 4] {
        let app = self.app.borrow();
        let layout = edited_gradient_layout(
            app.document.graph(),
            app.editor.gradient_edit_state(),
            (0.0, 0.0, 1.0),
            None,
        )
        .expect("handles");
        let (from, to) = (&layout.line_from, &layout.line_to);
        [from.x, from.y, to.x, to.y]
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.0
}

fn gradient_handles(stage: &Stage) {
    stage.clear();
    let layer = stage.add("RECTANGLE", "Gradient", [600.0, 300.0, 200.0, 140.0], None);
    stage.patch(&layer, GRADIENT);
    stage.click(700.0, 420.0);
    let (panels, paint) = (
        stage.window.global::<Panels>(),
        stage.window.global::<Paint>(),
    );
    let edited = || {
        stage
            .overlays()
            .gradient_edit
            .map(|edit| (edit.node_id, edit.paint, edit.index, edit.stop))
    };
    let stop = |stop: usize| Some((layer.clone(), "fills".to_owned(), 0, stop));
    assert_eq!(edited(), None);
    panels.invoke_open_color("fill:0".into(), 400.0);
    assert_eq!(edited(), stop(0), "the open picker shows its handles");
    let before = stage.first_fill(&layer);

    // An end goes where the pointer goes, and the picker stays.
    stage.drag((800.0, 370.0), (800.0, 310.0));
    let line = stage.gradient_line();
    assert!(near(line[0], 600.0) && near(line[1], 370.0), "{line:?}");
    assert!(near(line[2], 800.0) && near(line[3], 310.0), "{line:?}");
    assert!(panels.get_picker_open());
    stage.is_one_step();
    assert_eq!(stage.first_fill(&layer), before);

    // Shift turns it in 15 degree steps.
    stage.with_key(Key::Shift, || stage.drag((800.0, 370.0), (800.0, 310.0)));
    let line = stage.gradient_line();
    let angle = (line[3] - line[1]).atan2(line[2] - line[0]).to_degrees();
    assert!((angle + 15.0).abs() < 0.1, "{angle}");
    assert!(stage.undo());

    // Escape puts it back and leaves the picker open; the next one closes it.
    stage.drag_with((800.0, 370.0), (800.0, 310.0), || {
        assert_ne!(stage.first_fill(&layer), before);
        stage.key(Key::Escape);
        assert_eq!(stage.first_fill(&layer), before);
    });
    assert_eq!(stage.first_fill(&layer), before);
    assert!(panels.get_picker_open());
    assert!(!stage.can_undo());

    // A stop slides along the line and is the picker's stop too, and the other way round.
    stage.drag((700.0, 352.0), (750.0, 352.0));
    let stops = |id| {
        let fill = stage.first_fill(id);
        let stops = fill.gradient_stops.value().expect("stops").clone();
        stops.iter().map(|stop| stop.position).collect::<Vec<_>>()
    };
    let moved = stops(&layer);
    assert!((moved[1] - 0.75).abs() < 0.01, "{moved:?}");
    assert_eq!((paint.get_stop(), edited()), (1, stop(1)));
    assert!(near(
        f64::from(paint.get_stops().row_data(1).expect("stop").at) * 100.0,
        75.0
    ));
    stage.is_one_step();
    paint.invoke_stop_choose(2);
    assert_eq!(edited(), stop(2));

    stage.key(Key::Escape);
    assert!(!panels.get_picker_open());
    assert_eq!(edited(), None, "the handles go with the picker");

    // A press that is on no handle closes the picker, as before.
    panels.invoke_open_color("fill:0".into(), 400.0);
    stage.click(900.0, 700.0);
    assert!(!panels.get_picker_open());
    assert_eq!(edited(), None);
}

fn image_crop(stage: &Stage) {
    stage.clear();
    let hash = "c".repeat(40);
    stage
        .app
        .borrow_mut()
        .document
        .graph_mut()
        .set_image(JsString::from(hash.as_str()), png(400, 300));
    let fill = |mode: &str| {
        format!(
            r#"{{"fills":[{{"type":"IMAGE","imageHash":"{hash}","imageScaleMode":"{mode}","color":{{"r":0,"g":0,"b":0,"a":1}},"opacity":1,"visible":true}}]}}"#
        )
    };
    let photo = stage.add("RECTANGLE", "Photo", [600.0, 300.0, 200.0, 100.0], None);
    stage.patch(&photo, &fill("FILL"));
    let editing = || stage.overlays().image_edit.map(|edit| edit.node_id);
    let width = |id: &JsString| {
        let app = stage.app.borrow();
        let node = app.document.graph().node(id).expect("layer");
        node.width.value().copied().expect("width")
    };
    let window = || {
        let fill = stage.first_fill(&photo);
        fill.image_transform.value().cloned().expect("a crop")
    };

    stage.double_click(700.0, 350.0);
    assert_eq!(editing(), Some(photo.clone()));
    assert!(!stage.can_undo(), "opening changes nothing");
    stage.key(Key::Escape);
    assert_eq!(editing(), None);
    assert_eq!(
        stage.selected(),
        std::slice::from_ref(&photo),
        "still selected"
    );

    // Enter opens and leaves it.
    stage.key(Key::Return);
    assert_eq!(editing(), Some(photo.clone()));
    stage.key(Key::Return);
    assert_eq!(editing(), None);
    stage.key(Key::Return);

    // An edge crops the layer over the still image.
    stage.drag((800.0, 350.0), (750.0, 350.0));
    assert!(near(width(&photo), 150.0));
    assert!((window().m00 - 0.75).abs() < 0.01);
    assert_eq!(editing(), Some(photo.clone()));
    stage.is_one_step();
    assert_eq!(width(&photo), 200.0);
    assert_eq!(editing(), Some(photo.clone()));

    // Escape during a drag puts it back and keeps the image open.
    let before = stage.first_fill(&photo);
    stage.drag_with((800.0, 350.0), (740.0, 350.0), || {
        assert!(near(width(&photo), 140.0));
        stage.key(Key::Escape);
    });
    assert_eq!((width(&photo), stage.first_fill(&photo)), (200.0, before));
    assert_eq!(editing(), Some(photo.clone()));

    // The image moves behind the layer, and its corner scales it.
    stage.drag((700.0, 350.0), (700.0, 355.0));
    assert!((window().m12 - 0.1334).abs() < 0.01, "{:?}", window());
    assert!(stage.undo());
    stage.drag((800.0, 425.0), (850.0, 462.5));
    assert!((window().m00 - 0.8).abs() < 0.01, "{:?}", window());
    assert!(stage.undo());

    // At another zoom the handles are where the image is.
    {
        let mut app = stage.app.borrow_mut();
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (-600.0, -300.0, 2.0);
        app.sync_view();
    }
    stage.drag((1000.0, 400.0), (900.0, 400.0));
    assert!(near(width(&photo), 150.0));
    assert!(stage.undo());
    {
        let mut app = stage.app.borrow_mut();
        (app.viewport.pan_x, app.viewport.pan_y, app.viewport.zoom) = (0.0, 0.0, 1.0);
        app.sync_view();
    }

    // A double-click finishes it, and so does a press outside the image.
    stage.double_click(700.0, 350.0);
    assert_eq!(editing(), None);
    stage.double_click(700.0, 350.0);
    assert_eq!(editing(), Some(photo.clone()));
    stage.click(950.0, 600.0);
    assert_eq!(editing(), None);

    // The context menu's command, then a fill that is no crop any more.
    stage.click(700.0, 350.0);
    assert!(stage.shell.borrow_mut().dispatch("selection.cropImage"));
    assert_eq!(editing(), Some(photo.clone()));
    stage.patch(&photo, PAINTED);
    stage.shell.borrow_mut().dispatch("edit.undo");
    stage
        .shell
        .borrow_mut()
        .dispatch("selection.flipHorizontal");
    assert_eq!(editing(), None, "a layer without an image has no crop");

    // The picker's button turns a fitted image into a crop. The press after it goes to the image.
    stage.patch(&photo, &fill("FIT"));
    stage.app.borrow_mut().editor.undo.clear();
    let panels = stage.window.global::<Panels>();
    panels.invoke_open_color("fill:0".into(), 400.0);
    assert!(stage.window.global::<Paint>().get_can_crop());
    stage.window.global::<Paint>().invoke_image_crop();
    assert_eq!(editing(), Some(photo.clone()));
    stage.drag((800.0, 350.0), (750.0, 350.0));
    assert!(near(width(&photo), 150.0));
    assert!(!panels.get_picker_open());
    assert_eq!(editing(), Some(photo.clone()));
    assert!(stage.undo());
    stage.is_one_step();
    stage.key(Key::Escape);
}

fn connectors(stage: &Stage) {
    stage.clear();
    let one = stage.add("RECTANGLE", "One", [500.0, 300.0, 100.0, 80.0], None);
    let two = stage.add("RECTANGLE", "Two", [800.0, 300.0, 100.0, 80.0], None);
    let target = || {
        stage
            .overlays()
            .connector_target
            .map(|target| target.node_id)
    };
    let end_of = |id: &JsString| {
        let app = stage.app.borrow();
        let node = app.document.graph().node(id).expect("connector");
        node.connector_end.value().cloned().flatten().expect("end")
    };
    let redraws = |act: &dyn Fn()| {
        stage.app.borrow_mut().dirty = false;
        act();
        stage.app.borrow().dirty
    };

    stage.shell.borrow_mut().choose_tool("CONNECTOR");
    assert_eq!(stage.app.borrow().editor.view.active_tool, "CONNECTOR");
    assert_eq!(stage.window.get_canvas_cursor(), 1);
    stage.move_to(700.0, 600.0);
    assert_eq!(target(), None);
    assert!(redraws(&|| stage.move_to(550.0, 340.0)));
    assert_eq!(target(), Some(one.clone()), "the ring before the press");

    stage.drag_with((550.0, 340.0), (810.0, 340.0), || {
        assert_eq!(target(), Some(two.clone()));
    });
    assert_eq!(target(), None);
    let connector = stage
        .children(&stage.page())
        .into_iter()
        .find(|id| *id != one && *id != two)
        .expect("a connector");
    assert_eq!(end_of(&connector).node_id, Some(two.clone()));
    stage.is_one_step();
    assert!(stage.shell.borrow_mut().dispatch("edit.redo"));

    // Escape drops one being drawn.
    stage.shell.borrow_mut().choose_tool("CONNECTOR");
    stage.drag_with((550.0, 340.0), (700.0, 600.0), || {
        assert_eq!(stage.children(&stage.page()).len(), 4);
        stage.key(Key::Escape);
        assert_eq!(stage.children(&stage.page()).len(), 3);
    });
    stage.shell.borrow_mut().set_tool("SELECT");

    // Two clicks draw one as well; another tool in between leaves it unfinished.
    stage.app.borrow_mut().editor.undo.clear();
    stage.shell.borrow_mut().choose_tool("CONNECTOR");
    stage.click(550.0, 340.0);
    stage.move_to(700.0, 600.0);
    assert_eq!(stage.children(&stage.page()).len(), 4);
    stage.shell.borrow_mut().set_tool("SELECT");
    assert_eq!(stage.children(&stage.page()).len(), 3);
    assert_eq!(target(), None);
    assert!(!stage.can_undo());
    stage.shell.borrow_mut().choose_tool("CONNECTOR");
    stage.click(550.0, 340.0);
    stage.move_to(700.0, 600.0);
    stage.click(700.0, 600.0);
    assert_eq!(stage.children(&stage.page()).len(), 4);
    stage.shell.borrow_mut().set_tool("SELECT");
    stage.is_one_step();

    // Its end is dragged off the layer and back, with the keys changing where it attaches.
    stage.select(&[&connector]);
    let screen_end = || {
        let app = stage.app.borrow();
        let graph = app.document.graph();
        let node = graph.node(&connector).expect("connector");
        let (_, end) = connector_screen_ends(graph, node, (0.0, 0.0, 1.0), None).expect("the ends");
        (end.x, end.y)
    };
    stage.app.borrow_mut().editor.undo.clear();
    let attached = end_of(&connector);
    let from = screen_end();
    stage.drag_with(from, (850.0, 320.0), || {
        assert_eq!(target(), Some(two.clone()));
        let plain = end_of(&connector);
        let shows = redraws(&|| stage.hold(Key::Control));
        assert!(shows, "the key alone moves the end");
        assert_ne!(end_of(&connector), plain, "pinned where the pointer is");
        stage.let_go(Key::Control);
        assert_eq!(end_of(&connector), plain);
        stage.hold(Key::Shift);
        assert_ne!(end_of(&connector), plain, "or in the middle");
        stage.let_go(Key::Shift);
        assert_eq!(end_of(&connector), plain);
        stage.key(Key::Escape);
    });
    assert_eq!(end_of(&connector), attached);
    assert_eq!(target(), None);
    assert!(!stage.can_undo());
    stage.drag(screen_end(), (720.0, 560.0));
    assert_eq!(end_of(&connector).node_id, None);
    stage.is_one_step();
    assert_eq!(end_of(&connector), attached);
}

fn the_pencil_shows_the_line_it_makes(stage: &Stage) {
    stage.clear();
    let page = stage.page();
    let color = |r: f64| Color {
        r,
        g: r,
        b: r,
        a: 1.0,
    };
    let source = |stage: &Stage| {
        let app = stage.app.borrow();
        let node = app.document.graph().node(&page).expect("page");
        node.source.value().cloned().expect("source")
    };
    let paint_page = |to: &Color| {
        let mut app = stage.app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app;
        editor
            .set_page_color(document.graph_mut(), to)
            .expect("page colour");
    };
    // The line while drawing, and the layer it becomes.
    let draw = || {
        stage.shell.borrow_mut().choose_tool("PENCIL");
        let mut shown = None;
        stage.drag_with((500.0, 300.0), (620.0, 360.0), || {
            let stroke = stage.overlays().pencil_state.expect("the line");
            shown = Some((stroke.preview_color, stroke.preview_weight));
        });
        let made = stage.children(&page).pop().expect("a stroke");
        let app = stage.app.borrow();
        let node = app.document.graph().node(&made).expect("a stroke");
        let stroke = node.strokes.value().expect("strokes")[0].clone();
        assert_eq!(shown, Some((stroke.color.clone(), stroke.weight)));
        (made.clone(), stroke.color)
    };

    paint_page(&color(1.0));
    let light = source(stage);
    let (_, on_light) = draw();
    paint_page(&color(0.05));
    let (_, on_dark) = draw();
    assert!(on_dark.r > 0.5 && on_light.r < 0.5, "readable on both");

    // An undo or an agent changes the page in the document alone.
    stage
        .app
        .borrow_mut()
        .document
        .graph_mut()
        .update_node(
            &page,
            NodePatch(vec![NodeField::Source(Slot::Value(light))]),
        )
        .expect("page");
    let (made, again) = draw();
    assert_eq!(again, on_light);

    // The next stroke wears what the last one was given.
    stage.patch(
        &made,
        r#"{"strokes":[{"type":"SOLID","color":{"r":1,"g":0,"b":0,"a":1},"weight":9,"opacity":1,"visible":true,"align":"CENTER"}]}"#,
    );
    let (_, restyled) = draw();
    assert_eq!((restyled.r, restyled.g), (1.0, 0.0));
    stage.shell.borrow_mut().set_tool("SELECT");
}

fn token_files_start_the_import(stage: &Stage) {
    let dir = std::env::temp_dir().join(format!("pairdraw-canvas-{}", std::process::id()));
    let file = dir.join("brand.tokens.json");
    std::fs::write(
        &file,
        r##"{"brand":{"$type":"color","main":{"$value":"#ff0000"}}}"##,
    )
    .expect("tokens");
    let vars = stage.window.global::<Vars>();
    assert!(!vars.get_import_open());
    stage.shell.borrow_mut().canvas_files_dropped(&[file], None);
    assert!(vars.get_open() && vars.get_import_open());
    assert!(vars.get_import_rows().row_count() > 0, "with what it adds");
    vars.invoke_action("import-cancel".into(), "".into());
    vars.invoke_action("close".into(), "".into());
    assert!(!vars.get_open());
}

/// The corner a person drags is the orange anchor, on the canvas too; before and after it is the square node.
fn the_dragged_corner_is_the_anchor(stage: &Stage) {
    let id = stage.add("RECTANGLE", "Box", [400.0, 200.0, 200.0, 120.0], None);
    stage.select(&[&id]);
    let colour = |x: usize, y: usize| {
        let mut app = stage.app.borrow_mut();
        let (pixels, width, _) = app.render_panes_rgba(1.0, true).expect("raster");
        let scale = f64::from(width) / app.viewport.width;
        let at = |part: usize| (part as f64 * scale) as usize;
        let index = (at(y) * width as usize + at(x)) * 4;
        [pixels[index], pixels[index + 1], pixels[index + 2]]
    };
    assert_eq!(stage.overlays().held_corner, None);
    assert_eq!(colour(600, 320), [255, 255, 255], "a node is hollow");
    stage.drag_with((600.0, 320.0), (640.0, 360.0), || {
        assert!(stage.overlays().held_corner.is_some());
        assert_eq!(colour(640, 360), [255, 91, 46], "the anchor");
        assert_eq!(colour(400, 200), [255, 255, 255], "the opposite corner");
    });
    assert_eq!(stage.overlays().held_corner, None);
    // An edge has no corner to show.
    stage.drag_with((400.0, 280.0), (380.0, 280.0), || {
        assert_eq!(stage.overlays().held_corner, None);
    });
}

/// Every scenario runs, so one failure does not hide the next.
#[test]
fn canvas_input() {
    let stage = Stage::open();
    let scenarios: &[Scenario] = &[
        (
            "the_dragged_corner_is_the_anchor",
            the_dragged_corner_is_the_anchor,
        ),
        (
            "double_click_enters_and_edits",
            double_click_enters_and_edits,
        ),
        (
            "double_click_opens_generated_text",
            double_click_opens_generated_text,
        ),
        ("text_by_mouse", text_by_mouse),
        ("list_keys", list_keys),
        ("moving_changes_the_parent", moving_changes_the_parent),
        ("alt_duplicates", alt_duplicates),
        (
            "auto_layout_shows_where_it_drops",
            auto_layout_shows_where_it_drops,
        ),
        ("a_blur_drops_the_drag", a_blur_drops_the_drag),
        ("escape_ends_a_rotation", escape_ends_a_rotation),
        ("the_scale_tool_scales", the_scale_tool_scales),
        ("titles", titles),
        ("selection_keys", selection_keys),
        ("space_is_the_hand", space_is_the_hand),
        ("cursors", cursors),
        (
            "hover_redraws_only_on_a_change",
            hover_redraws_only_on_a_change,
        ),
        ("alt_measures", alt_measures),
        ("guides", guides),
        ("padding_and_its_value", padding_and_its_value),
        ("typed_nudge_distances", typed_nudge_distances),
        ("a_gap_and_its_value", a_gap_and_its_value),
        ("corner_radius_handle", corner_radius_handle),
        ("handles_of_the_other_shapes", handles_of_the_other_shapes),
        ("a_line_end_is_dragged", a_line_end_is_dragged),
        (
            "children_keep_their_constraints",
            children_keep_their_constraints,
        ),
        ("a_note_is_scaled", a_note_is_scaled),
        ("wheel_and_grid_settings", wheel_and_grid_settings),
        ("path_editing", path_editing),
        ("pencil_draws_while_it_moves", pencil_draws_while_it_moves),
        (
            "links_are_followed_with_command",
            links_are_followed_with_command,
        ),
        (
            "a_title_has_the_menu_of_its_layer",
            a_title_has_the_menu_of_its_layer,
        ),
        ("gradient_handles", gradient_handles),
        ("image_crop", image_crop),
        ("connectors", connectors),
        (
            "the_pencil_shows_the_line_it_makes",
            the_pencil_shows_the_line_it_makes,
        ),
        ("token_files_start_the_import", token_files_start_the_import),
        ("closing_drops_the_drag", closing_drops_the_drag),
        ("files_dropped_on_the_canvas", files_dropped_on_the_canvas),
        ("images_are_pasted", images_are_pasted),
        (
            "other_files_dropped_on_the_window",
            other_files_dropped_on_the_window,
        ),
    ];
    let failed: Vec<&str> = scenarios
        .iter()
        .filter(|(_, run)| {
            let run = std::panic::AssertUnwindSafe(|| run(&stage));
            let failed = std::panic::catch_unwind(run).is_err();
            if failed {
                stage.let_everything_go();
            }
            failed
        })
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}
