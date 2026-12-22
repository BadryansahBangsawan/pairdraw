//! `--shot` states of lane WIN: split canvas views, two windows and the close question.

use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::shell::windows;
use pairdraw_desktop::{
    Modifiers, Panels, Panes, PointerKind, headless_app, headless_shell, headless_window,
    snapshot_headless, snapshot_headless_with_overlays,
};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};
use std::cell::RefCell;
use std::rc::Rc;

/// The card of the TS reference shots in the document in front, not selected.
fn draw() -> Result<(), String> {
    let app = headless_app().ok_or_else(|| "no document".to_owned())?;
    let mut app = app.borrow_mut();
    app.add_rectangle(80.0, 160.0, 160.0, 100.0)?;
    app.editor.state.selected_ids.clear();
    app.viewport.pan_x = 0.0;
    app.viewport.pan_y = 0.0;
    app.viewport.zoom = 1.0;
    app.sync_view();
    drop(app);
    let shell = headless_shell().ok_or_else(|| "no window".to_owned())?;
    shell.borrow_mut().refresh_workspace();
    shell.borrow().refresh_panels(true);
    Ok(())
}

/// Opens the split menu of the active view, and points at its first row when `hover`.
fn open_menu(hover: bool) -> Result<(), String> {
    let window = headless_window().ok_or_else(|| "no window".to_owned())?;
    let panes = window.global::<Panes>();
    let header = panes
        .get_headers()
        .iter()
        .find(|header| header.active)
        .ok_or_else(|| "no active view".to_owned())?;
    panes.set_menu_pane(header.id);
    if hover {
        // The menu is made at the next frame.
        settle();
        window.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(
                window.get_canvas_x() + header.x + header.width - 100.0,
                window.get_canvas_y() + header.y + 48.0,
            ),
        });
    }
    Ok(())
}

/// One frame: the sidebar takes its room from the canvas, as before any input in the app.
fn settle() {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
}

/// Presses the seam between the views and moves it `by` pixels, without letting go.
fn drag_seam(by: f32) -> Result<(), String> {
    let window = headless_window().ok_or_else(|| "no window".to_owned())?;
    let seam = window
        .global::<Panes>()
        .get_seams()
        .row_data(0)
        .ok_or_else(|| "no seam".to_owned())?;
    let at = |x: f32| {
        LogicalPosition::new(
            window.get_canvas_x() + x,
            window.get_canvas_y() + seam.y + seam.run / 2.0,
        )
    };
    let events = window.window();
    events.dispatch_event(WindowEvent::PointerMoved {
        position: at(seam.x),
    });
    events.dispatch_event(WindowEvent::PointerPressed {
        position: at(seam.x),
        button: PointerEventButton::Left,
    });
    events.dispatch_event(WindowEvent::PointerMoved {
        position: at(seam.x + by),
    });
    Ok(())
}

/// Tabs from the Assets search field to the seam and moves it one step left and back.
fn focus_seam() -> Result<(), String> {
    use i_slint_backend_testing::{AccessibleRole, ElementQuery};
    use slint::platform::Key;
    let window = headless_window().ok_or_else(|| "no window".to_owned())?;
    window
        .global::<Panels>()
        .invoke_choose_view("assets".into());
    settle();
    let field = ElementQuery::from_root(&*window)
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all()
        .into_iter()
        .find(|field| field.size().width > 1.0)
        .ok_or_else(|| "no field".to_owned())?;
    let (at, size) = (field.absolute_position(), field.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    let events = window.window();
    events.dispatch_event(WindowEvent::PointerPressed { position, button });
    events.dispatch_event(WindowEvent::PointerReleased { position, button });
    let press = |key: Key| events.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    let seam = || window.global::<Panes>().get_seams().row_data(0);
    let before = seam();
    for _ in 0..200 {
        press(Key::Tab);
        press(Key::LeftArrow);
        if seam() != before {
            press(Key::RightArrow);
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(200));
            return Ok(());
        }
    }
    Err("Tab never reached the seam".to_owned())
}

pub fn run(shell: &Rc<RefCell<Shell>>, state: &str, out: &str) -> Result<(), String> {
    let write = |out: &str| -> Result<(), String> {
        let png = if headless_app().is_some() {
            snapshot_headless_with_overlays(2.0)?
        } else {
            snapshot_headless(2.0)?
        };
        std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))
    };
    shell.borrow_mut().dispatch("new");
    settle();
    draw()?;
    match state {
        "split" | "split-first" | "split-down" | "split-menu" | "split-menu-hover"
        | "split-menu-max" | "split-four" | "divider" | "seam-focus" => {
            shell.borrow_mut().dispatch(if state == "split-down" {
                "view-split-down"
            } else {
                "view-split-right"
            });
            if state == "split-first" {
                shell.borrow_mut().activate_pane("pane-1");
            }
            if state == "split-menu-max" {
                shell.borrow_mut().dispatch("view-split-right");
                shell.borrow_mut().dispatch("view-split-right");
            }
            if state == "split-four" {
                shell.borrow_mut().dispatch("view-split-down");
                shell.borrow_mut().activate_pane("pane-1");
                shell.borrow_mut().dispatch("view-split-down");
            }
            if state.starts_with("split-menu") {
                open_menu(state == "split-menu-hover")?;
            }
            if state == "seam-focus" {
                focus_seam()?;
            }
            if state == "divider" {
                drag_seam(-160.0)?;
                i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(200));
            }
        }
        // A path being drawn: a line, a curve and the segment to the pointer.
        "pen" => {
            let mut shell = shell.borrow_mut();
            shell.set_tool("PEN");
            let mut at =
                |kind, x, y| shell.canvas_area_pointer(kind, x, y, 0, Modifiers::default());
            for (from, to) in [
                ((300.0, 200.0), (300.0, 200.0)),
                ((420.0, 200.0), (420.0, 200.0)),
                ((520.0, 320.0), (580.0, 360.0)),
            ] {
                at(PointerKind::Down, from.0, from.1);
                if from != to {
                    at(PointerKind::Move, to.0, to.1);
                }
                at(PointerKind::Up, to.0, to.1);
            }
            at(PointerKind::Move, 660.0, 240.0);
        }
        // `out` is the second window; the first one goes beside it as `<out>-main.png`.
        "second" | "close" => {
            // `--theme` reaches the first window only; a chosen theme is stored for them all.
            let theme = shell.borrow().theme_setting;
            shell.borrow_mut().set_theme(theme);
            pairdraw_desktop::allow_headless_windows(true);
            shell.borrow_mut().dispatch("new-window");
            if state == "close" {
                let second = windows::front().ok_or_else(|| "no window".to_owned())?;
                second.shell.borrow_mut().dispatch("new");
                settle();
                draw()?;
                second.shell.borrow_mut().dispatch("new");
                draw()?;
                second.shell.borrow_mut().request_close_window();
            }
            write(out)?;
            windows::focused(windows::MAIN_WINDOW_LABEL);
            return write(&format!("{}-main.png", out.trim_end_matches(".png")));
        }
        other => return Err(format!("unknown shot state win-{other}")),
    }
    write(out)
}
