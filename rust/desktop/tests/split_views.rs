//! `tests/e2e/canvas/split-views.spec.ts` on Slint's testing backend, and what the spec leaves to
//! the eye: each view's own page, selection and place, the menu state and the pane cap.

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    App, ContextMenuUi, Modifiers, PaneHeaderData, Panels, Panes, PointerKind, UI5, headless_app,
    headless_shell, headless_window, open_headless_session,
};
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};
use ui_theme::theme::AppTheme;

fn headers() -> Vec<PaneHeaderData> {
    let window = headless_window().expect("window");
    window.global::<Panes>().get_headers().iter().collect()
}

/// A point of the canvas area in the window.
fn at(x: f32, y: f32) -> LogicalPosition {
    let window = headless_window().expect("window");
    LogicalPosition::new(window.get_canvas_x() + x, window.get_canvas_y() + y)
}

fn press_and_move(points: &[LogicalPosition]) {
    let window = headless_window().expect("window");
    let window = window.window();
    window.dispatch_event(WindowEvent::PointerMoved {
        position: points[0],
    });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: points[0],
        button: PointerEventButton::Left,
    });
    for point in &points[1..] {
        window.dispatch_event(WindowEvent::PointerMoved { position: *point });
    }
    window.dispatch_event(WindowEvent::PointerReleased {
        position: points[points.len() - 1],
        button: PointerEventButton::Left,
    });
}

fn click(label: &str, nth: usize) {
    let window = headless_window().expect("window");
    let element = ElementHandle::find_by_accessible_label(&*window, label)
        .filter(|element| {
            matches!(
                element.accessible_role(),
                Some(AccessibleRole::Button | AccessibleRole::ListItem)
            )
        })
        .nth(nth)
        .unwrap_or_else(|| panic!("no {label} #{nth}"));
    let (position, size) = (element.absolute_position(), element.size());
    press_and_move(&[LogicalPosition::new(
        position.x + size.width / 2.0,
        position.y + size.height / 2.0,
    )]);
}

fn canvas_drag(from: (f64, f64), to: (f64, f64)) {
    let shell = headless_shell().expect("shell");
    let mut shell = shell.borrow_mut();
    let mods = Modifiers::default();
    shell.canvas_area_pointer(PointerKind::Down, from.0, from.1, 0, mods);
    shell.canvas_area_pointer(PointerKind::Move, to.0, to.1, 0, mods);
    shell.canvas_area_pointer(PointerKind::Up, to.0, to.1, 0, mods);
}

#[test]
fn splits_resizes_activates_and_closes_independent_canvas_views() {
    open_headless_session(None, 1440.0, 900.0, AppTheme::Dark, LocalStorage::memory())
        .expect("open");
    let shell = headless_shell().expect("shell");
    assert!(
        !shell.borrow().can_run("view-split-right"),
        "Home has no canvas"
    );
    assert!(shell.borrow_mut().dispatch("new"));
    assert!(headers().is_empty());
    // The sidebar takes its room from the canvas at the next frame, before any input.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    let app = headless_app().expect("a document");
    {
        let mut app = app.borrow_mut();
        app.viewport.pan_x = 0.0;
        app.viewport.pan_y = 0.0;
        app.viewport.zoom = 1.0;
        app.sync_view();
    }
    shell.borrow_mut().set_tool("RECTANGLE");
    canvas_drag((140.0, 180.0), (320.0, 300.0));
    let drawn = app.borrow().editor.state.selected_ids.clone();
    assert_eq!(drawn.len(), 1);

    // View › Split right.
    assert!(shell.borrow().can_run("view-split-right"));
    assert!(shell.borrow_mut().dispatch("view-split-right"));
    let split = headers();
    assert_eq!(split.len(), 2);
    assert!(!split[0].active && split[1].active);
    assert_eq!(
        (split[1].title.as_str(), split[1].zoom.as_str()),
        ("Page 1", "100%")
    );
    assert!(
        split[0].width > 300.0 && split[1].width > 300.0,
        "{split:?}"
    );
    // The new view has the page and place, not the selection; the first one's drawing stayed
    // where it was on screen: its canvas begins beside the left panel and under the islands.
    {
        let app = app.borrow();
        assert!(app.editor.state.selected_ids.is_empty());
        assert_eq!((app.viewport.pan_x, app.viewport.pan_y), (0.0, 0.0));
        let first = app.pane_view("pane-1").expect("pane-1").1;
        assert_eq!((first.pan_x, first.pan_y), (-280.0, -78.0));
    }

    // Zooming the active view leaves the other alone.
    assert!(shell.borrow_mut().dispatch("view.zoomFit"));
    let zoomed = headers();
    assert_eq!(zoomed[0].zoom, "100%");
    let place = app.borrow().viewport;

    // A press on the first view brings it forward with its own selection and place.
    press_and_move(&[at(split[0].x + 100.0, 178.0)]);
    let first = headers();
    assert!(first[0].active && !first[1].active);
    assert_eq!(app.borrow().active_pane_id(), "pane-1");
    assert_eq!(app.borrow().viewport.pan_y, -78.0);
    assert_eq!(
        app.borrow().pane_view("pane-2").expect("pane-2").1,
        &place,
        "the view left behind keeps its place"
    );

    // What is drawn in one view shows in both: each pane's canvas has the rectangle's fill.
    // The press on the empty canvas cleared the first view's selection.
    assert!(app.borrow().editor.state.selected_ids.is_empty());
    let (rgba, width, _) = app
        .borrow_mut()
        .render_panes_rgba(1.0, false)
        .expect("pixels");
    let pixel = |x: usize, y: usize| {
        let at = (y * width as usize + x) * 4;
        [rgba[at], rgba[at + 1], rgba[at + 2]]
    };
    // Under the left panel lies the page too, but no pane.
    let inside = pixel(300, 240);
    assert_ne!(inside, pixel(300, 600), "the rectangle, not the page");
    let (sx, sy) = place.canvas_to_screen(230.0, 240.0);
    let second = (split[1].x as f64 + sx) as usize;
    assert_eq!(pixel(second, (78.0 + sy) as usize), inside);

    // The seam: 100 pixels to the right.
    // It lies in the gap, 4 pixels before the second pane.
    let seam = split[1].x - 4.0;
    press_and_move(&[
        at(seam, 400.0),
        at(seam + 50.0, 400.0),
        at(seam + 100.0, 400.0),
    ]);
    let resized = headers();
    assert!(
        (resized[0].width - (split[0].width + 100.0)).abs() <= 1.0,
        "{resized:?}"
    );
    assert!((resized[1].width - (split[1].width - 100.0)).abs() <= 1.0);
    // It stops at the splitter's smallest pane, 12%.
    let seam = resized[1].x - 4.0;
    press_and_move(&[at(seam, 400.0), at(0.0, 400.0)]);
    // Half of the gap of 8 lies at either side of a pane.
    let total = split[0].width + split[1].width + 16.0;
    assert!((headers()[0].width + 8.0 - total * 0.12).abs() <= 1.0);
    let seam = headers()[1].x - 4.0;
    press_and_move(&[at(seam, 400.0), at(split[1].x - 4.0, 400.0)]);

    // The keyboard: Tab reaches the seam, the arrows along the split move it 10%, Shift, Home
    // and End as far as it goes. The arrows across the split do nothing.
    let window = headless_window().expect("window");
    let press = |key: slint::platform::Key| {
        let text = slint::SharedString::from(key);
        let window = window.window();
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    };
    let share = || {
        let panes = headers();
        (panes[0].width + 8.0) / (panes[1].x + panes[1].width - panes[0].x + 8.0)
    };
    let before = share();
    press(slint::platform::Key::RightArrow);
    assert_eq!(share(), before, "a press on the seam did not focus it");
    // From the canvas Tab steps through the layers; from a control it goes to the next one.
    window
        .global::<Panels>()
        .invoke_choose_view("assets".into());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    let field = ElementQuery::from_root(&*window)
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all()
        .into_iter()
        .find(|field| field.size().width > 1.0)
        .expect("a field in the panel");
    let (position, size) = (field.absolute_position(), field.size());
    press_and_move(&[LogicalPosition::new(
        position.x + size.width / 2.0,
        position.y + size.height / 2.0,
    )]);
    // On the way the arrow also moves the edges of the panels, which gives or takes room at the panes' outer sides; the
    // other arrow moves them back, so that it does not fold one away.
    let outside = || {
        let panes = headers();
        (panes[0].x, panes[1].x + panes[1].width)
    };
    let reached = (0..200).any(|_| {
        press(slint::platform::Key::Tab);
        // Per press: a panel at one of its limits does not come back to the width it had.
        let around = outside();
        press(slint::platform::Key::RightArrow);
        if outside() != around {
            press(slint::platform::Key::LeftArrow);
        }
        (share() - before).abs() > 0.02
    });
    assert!(reached, "Tab never reached the seam");
    let near = |percent: f32| {
        assert!(
            (share() - percent / 100.0).abs() < 0.002,
            "{} is not {percent}%",
            share()
        );
    };
    near(60.0);
    press(slint::platform::Key::UpArrow);
    near(60.0);
    press(slint::platform::Key::LeftArrow);
    near(50.0);
    press(slint::platform::Key::Home);
    near(12.0);
    press(slint::platform::Key::End);
    near(88.0);
    window.window().dispatch_event(WindowEvent::KeyPressed {
        text: slint::platform::Key::Shift.into(),
    });
    press(slint::platform::Key::LeftArrow);
    window.window().dispatch_event(WindowEvent::KeyReleased {
        text: slint::platform::Key::Shift.into(),
    });
    near(12.0);
    press(slint::platform::Key::End);
    for _ in 0..4 {
        press(slint::platform::Key::LeftArrow);
    }
    press(slint::platform::Key::Home);
    for _ in 0..4 {
        press(slint::platform::Key::RightArrow);
    }
    near(52.0);
    window.invoke_focus_canvas();

    // Each view keeps the path its pen is drawing (`penState`).
    let points = || app.borrow().editor.pen_shape().map(|(count, _, _)| count);
    let press_pen = |x: f64, y: f64| canvas_drag((x, y), (x, y));
    let (first, second) = (f64::from(headers()[0].x), f64::from(headers()[1].x));
    shell.borrow_mut().activate_pane("pane-1");
    shell.borrow_mut().set_tool("PEN");
    press_pen(first + 60.0, 500.0);
    press_pen(first + 120.0, 540.0);
    assert_eq!(points(), Some(2));
    press_pen(second + 60.0, 500.0);
    assert_eq!(app.borrow().active_pane_id(), "pane-2");
    assert_eq!(points(), Some(1), "the second view starts its own path");
    press_pen(second + 120.0, 520.0);
    press_pen(second + 180.0, 560.0);
    assert_eq!(points(), Some(3));
    shell.borrow_mut().activate_pane("pane-1");
    assert_eq!(points(), Some(2), "the first view's path is as it was left");
    press_pen(first + 180.0, 500.0);
    assert_eq!(points(), Some(3));
    // Enter finishes the path in front.
    {
        let mut app = app.borrow_mut();
        let App {
            document,
            editor,
            input,
            ..
        } = &mut *app;
        input
            .finish_pen(editor, document.graph_mut(), false)
            .expect("a path");
    }
    assert_eq!(points(), None);
    shell.borrow_mut().activate_pane("pane-2");
    assert_eq!(points(), Some(3), "finishing one path leaves the other");
    app.borrow_mut().editor.pen_cancel();

    // The link editor and the canvas menu stand at the text of the view in front, and the editor
    // follows when the view is resized.
    app.borrow_mut().editor.set_active_tool("SELECT");
    let text = {
        let app = &mut *app.borrow_mut();
        let page = app.page_id.clone();
        let (x, y) = app.viewport.screen_to_canvas(40.0, 60.0);
        let fields = NodePatch(vec![
            NodeField::X(Slot::Value(x)),
            NodeField::Y(Slot::Value(y)),
            NodeField::Width(Slot::Value(100.0)),
            NodeField::Height(Slot::Value(40.0)),
            NodeField::Text(Slot::Value(JsString::from("Read the docs"))),
        ]);
        let graph = app.document.graph_mut();
        graph.create_node("TEXT", &page, &fields).expect("text")
    };
    app.borrow_mut().editor.set_selected_ids(vec![text]);
    let ui = window.global::<UI5>();
    let place = || {
        let view = app.borrow().active_canvas();
        let x = window.get_canvas_x() + view.x as f32;
        (x, window.get_canvas_y() + view.y as f32)
    };
    assert!(shell.borrow_mut().dispatch("text-add-link"));
    let (x, y) = place();
    assert!(x > 500.0, "the second view: {x}");
    assert_eq!((ui.get_link_x(), ui.get_link_top()), (x + 40.0, y + 60.0));
    window.global::<Panes>().invoke_seam_stepped(0, 10.0);
    // The drawing stays where it is on screen while its view gets narrower.
    assert!(place().0 > x);
    assert_eq!((ui.get_link_x(), ui.get_link_top()), (x + 40.0, y + 60.0));
    window.global::<Panes>().invoke_seam_stepped(0, -10.0);
    let view = app.borrow().active_canvas();
    let (over_x, over_y) = (view.x as f32 + 200.0, view.y as f32 + 200.0);
    // The wheel pans two pixels for each of its own (`PAN_SCALE`). On Windows this is half a notch, 50 pixels of a page.
    window.invoke_scroll(over_x, over_y, 0.0, 30.0, false, false, false);
    let panned = if cfg!(windows) { 100.0 } else { 60.0 };
    assert_eq!(
        (ui.get_link_x(), ui.get_link_top()),
        (x + 40.0, y + 60.0 + panned)
    );
    window.invoke_scroll(over_x, over_y, 0.0, -30.0, false, false, false);
    ui.invoke_link_close();
    let view = app.borrow().active_canvas();
    let right_click = |left: f64, top: f64| {
        for kind in [PointerKind::Down, PointerKind::Up] {
            let (x, y) = (view.x + left, view.y + top);
            shell
                .borrow_mut()
                .canvas_area_pointer(kind, x, y, 2, Modifiers::default());
        }
    };
    let menu = window.global::<ContextMenuUi>();
    right_click(50.0, 70.0);
    assert!(menu.get_open());
    assert_eq!((menu.get_at_x(), menu.get_at_y()), (x + 50.0, y + 70.0));

    // A press beside the open menu drags the layer of the second view under it.
    right_click(300.0, 400.0);
    assert!((menu.get_at_x() - (x + 300.0)).abs() < 0.5);
    let text_at = || {
        let app = app.borrow();
        let graph = app.document.graph();
        let children = graph.get_children(&app.page_id);
        let node = children.last().and_then(|id| graph.node(id)).expect("text");
        let bounds = graph.axis_aligned_world_bounds(node);
        let (left, top) = app.viewport.canvas_to_screen(bounds.x, bounds.y);
        (left as f32, top as f32)
    };
    let (left, top) = text_at();
    let from = LogicalPosition::new(x + left + 20.0, y + top + 20.0);
    press_and_move(&[
        from,
        LogicalPosition::new(from.x + 10.0, from.y + 60.0),
        LogicalPosition::new(from.x + 20.0, from.y + 120.0),
    ]);
    assert!(!menu.get_open() && !menu.get_held());
    let (_, moved) = text_at();
    assert!(moved > top + 60.0, "dragged from {top} to {moved}");
    assert!(shell.borrow_mut().dispatch("edit.undo"));

    // A page switch is one view's own.
    click("Split right / Split down", 1);
    let window = headless_window().expect("window");
    assert_eq!(window.global::<Panes>().get_menu_pane(), "pane-2");
    assert_eq!(app.borrow().active_pane_id(), "pane-2");
    click("Split down", 0);
    assert_eq!(headers().len(), 3);
    assert_eq!(headers()[2].x, headers()[1].x);
    assert!(headers()[2].active);

    // Four at most: the menu entries go off.
    assert!(shell.borrow_mut().dispatch("view-split-down"));
    assert_eq!(headers().len(), 4);
    assert!(!shell.borrow().can_run("view-split-right"));
    assert!(!shell.borrow_mut().dispatch("view-split-down"));
    assert_eq!(headers().len(), 4);

    // Close view, until one is left without a header.
    click("Close view", 3);
    click("Close view", 2);
    assert_eq!(headers().len(), 2);
    click("Close view", 0);
    assert!(headers().is_empty());
    let app = app.borrow();
    assert_eq!(app.visible_pane_count(), 1);
    assert_eq!(app.active_pane_id(), "pane-2");
    assert_eq!(app.viewport.width, app.canvas_area().0);
    drop(app);
    assert!(shell.borrow().can_run("view-split-right"));
}
