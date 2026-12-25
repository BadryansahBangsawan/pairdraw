//! The path the pen is drawing: shown on the canvas while it is drawn (`pen-overlay.ts`), in each
//! view its own, and finished when another tool is chosen (`setTool`, `pen/create.ts`).

use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    Modifiers, PointerKind, headless_app, headless_shell, headless_window, open_headless_session,
    snapshot_headless_with_overlays,
};
use scene_graph::types::JsString;
use ui_theme::theme::AppTheme;

fn pointer(kind: PointerKind, x: f64, y: f64) {
    let shell = headless_shell().expect("shell");
    shell
        .borrow_mut()
        .canvas_area_pointer(kind, x, y, 0, Modifiers::default());
}

fn click(x: f64, y: f64) {
    pointer(PointerKind::Down, x, y);
    pointer(PointerKind::Up, x, y);
}

/// Whether anything is drawn within 1 pixel of each of `points` of the canvas area.
fn inked(points: &[(u32, u32)]) -> Vec<bool> {
    snapshot_headless_with_overlays(1.0).expect("snapshot");
    let window = headless_window().expect("window");
    let canvas = window.get_canvas().to_rgba8().expect("the canvas");
    let pixels = canvas.as_slice();
    let at = |x: u32, y: u32| pixels[(y * canvas.width() + x) as usize];
    let empty = at(700, 700);
    points
        .iter()
        .map(|(x, y)| (x - 1..=x + 1).any(|x| (y - 1..=y + 1).any(|y| at(x, y) != empty)))
        .collect()
}

fn layers() -> Vec<JsString> {
    let app = headless_app().expect("app");
    let app = app.borrow();
    let page = app.document.graph().node(&app.page_id).expect("page");
    page.child_ids.value().cloned().unwrap_or_default()
}

#[test]
fn a_path_shows_while_it_is_drawn_and_ends_with_its_tool() {
    open_headless_session(None, 1440.0, 900.0, AppTheme::Dark, LocalStorage::memory())
        .expect("open");
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow_mut().dispatch("new"));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    let app = headless_app().expect("a document");
    {
        let mut app = app.borrow_mut();
        app.viewport.pan_x = 0.0;
        app.viewport.pan_y = 0.0;
        app.viewport.zoom = 1.0;
        app.sync_view();
    }
    let tool = || app.borrow().editor.view.active_tool;
    let drawing = || app.borrow().editor.pen_active();

    // The middle of the drawn line, of the line to the pointer, the pointer's ring, and a point
    // on the ring's left that only the ring reaches.
    let marks = [(250, 200), (300, 250), (300, 303)];
    shell.borrow_mut().set_tool("PEN");
    assert_eq!(inked(&marks), [false; 3]);
    // Where the split view is looked at below: between the dots of the page, with nothing there yet.
    assert_eq!(inked(&[(292, 200)]), [false]);
    click(200.0, 200.0);
    click(300.0, 200.0);
    assert_eq!(inked(&marks), [true, false, false]);
    // The next point follows the pointer, on the pixel grid.
    pointer(PointerKind::Move, 300.3, 300.2);
    assert_eq!(inked(&marks), [true; 3]);
    let cursor = || app.borrow().editor.pen_state().and_then(|pen| pen.cursor);
    assert_eq!(cursor(), Some((300.0, 300.0)));
    // A curve's handles.
    pointer(PointerKind::Down, 300.0, 300.0);
    assert_eq!(cursor(), None);
    pointer(PointerKind::Move, 360.0, 300.0);
    assert_eq!(inked(&[(360, 300), (240, 300)]), [true, true]);
    pointer(PointerKind::Up, 360.0, 300.0);

    // Beside another view the path stays in its own, where it was on screen. The first view begins beside the left
    // panel, at 280, so what was left of that is out of it now.
    assert!(shell.borrow_mut().dispatch("view-split-right"));
    assert!(!drawing());
    assert_eq!(inked(&[(292, 200)]), [true]);
    let view = app.borrow().active_canvas();
    assert_eq!(inked(&[(view.x as u32 + 292, 200)]), [false]);
    shell.borrow_mut().activate_pane("pane-1");
    assert!(shell.borrow_mut().close_pane("pane-2"));

    // Panning and zooming keep the path open.
    for keeps in ["HAND", "PEN", "ZOOM"] {
        shell.borrow_mut().set_tool(keeps);
        assert!(drawing(), "{keeps}");
    }
    assert!(layers().is_empty());
    // Any other tool finishes it, as a layer, and is then the tool in use.
    shell.borrow_mut().set_tool("RECTANGLE");
    assert!(!drawing());
    assert_eq!(tool(), "RECTANGLE");
    let drawn = layers();
    assert_eq!(drawn.len(), 1);
    assert_eq!(app.borrow().editor.state.selected_ids, drawn);
    // In one step.
    assert!(shell.borrow_mut().dispatch("edit.undo"));
    assert!(layers().is_empty());

    // One point is no path.
    shell.borrow_mut().set_tool("PEN");
    click(400.0, 400.0);
    assert!(drawing());
    shell.borrow_mut().set_tool("SELECT");
    assert!(!drawing() && layers().is_empty());
    assert_eq!(tool(), "SELECT");
}
