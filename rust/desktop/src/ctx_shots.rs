//! The context menu in the states of the TS reference shots (`ts-ctx.mjs`), for `--shot` and for
//! `tests/context_menu.rs`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use pairdraw_desktop::{App, ContextMenuUi, Frame, MainWindow, Panels, shell};
use scene_graph::types::{JsString, NodePatch, decode_node_patch};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

const GREY: &str = r#""fills":[{"type":"SOLID","color":{"r":0.85,"g":0.85,"b":0.85,"a":1},"opacity":1,"visible":true}]"#;
const PHOTO: &str = r#""fills":[{"type":"IMAGE","imageHash":"0123456789abcdef0123456789abcdef01234567","imageScaleMode":"FILL","color":{"r":0,"g":0,"b":0,"a":0},"opacity":1,"visible":true}]"#;

fn create(
    app: &mut App,
    kind: &str,
    name: &str,
    [x, y, width, height]: [f64; 4],
    extra: &str,
    parent: Option<&JsString>,
) -> Result<JsString, String> {
    let page = app.page_id.clone();
    let comma = if extra.is_empty() { "" } else { "," };
    let fields = decode_node_patch(&format!(
        r#"{{"name":"{name}","x":{x},"y":{y},"width":{width},"height":{height}{comma}{extra}}}"#
    ))?;
    app.document
        .graph_mut()
        .create_node(kind, parent.unwrap_or(&page), &fields)
}

/// Draws the scene of a state; gives the layers to select first and the pointer in the window.
fn stage(app: &mut App, name: &str) -> Result<(Vec<JsString>, (f32, f32)), String> {
    let card = |app: &mut App| {
        create(
            app,
            "RECTANGLE",
            "Card",
            [200.0, 160.0, 160.0, 100.0],
            GREY,
            None,
        )
    };
    let archive = |app: &mut App| {
        app.document
            .graph_mut()
            .add_page(&JsString::from("Archive"))
            .map(|_| ())
    };
    // The canvas fills the window now: the view is moved by where it started before (266, 44), so that
    // every layer of a state lies where the menu is asked for, between the panels.
    (app.viewport.pan_x, app.viewport.pan_y) = (266.0, 44.0);
    app.sync_view();
    let mut selected = Vec::new();
    let at = match name {
        "empty" => (566.0, 344.0),
        "rect" | "sub-copy-paste-as" | "hover" | "hover-component" => {
            card(app)?;
            (546.0, 254.0)
        }
        "two-pages" | "sub-move-to-page" => {
            archive(app)?;
            card(app)?;
            (546.0, 254.0)
        }
        "corner" | "corner-sub" => {
            create(
                app,
                "RECTANGLE",
                "Card",
                [904.0, 616.0, 100.0, 70.0],
                GREY,
                None,
            )?;
            (1250.0, 710.0)
        }
        "three" | "sub-arrange" => {
            for (index, x) in [120.0, 280.0, 440.0].into_iter().enumerate() {
                let y = 160.0 + 40.0 * index as f64;
                let name = format!("Card {}", index + 1);
                selected.push(create(
                    app,
                    "RECTANGLE",
                    &name,
                    [x, y, 120.0, 80.0],
                    GREY,
                    None,
                )?);
            }
            (446.0, 244.0)
        }
        "text" => {
            create(
                app,
                "TEXT",
                "Docs link",
                [200.0, 200.0, 200.0, 32.0],
                r#""text":"Read the docs","fontSize":24"#,
                None,
            )?;
            (506.0, 258.0)
        }
        "auto-frame" => {
            let layout = format!(
                r#""layoutMode":"HORIZONTAL","itemSpacing":12,"paddingTop":16,"paddingLeft":16,{GREY}"#
            );
            let frame = create(
                app,
                "FRAME",
                "Toolbar",
                [160.0, 160.0, 320.0, 120.0],
                &layout,
                None,
            )?;
            create(
                app,
                "RECTANGLE",
                "Item",
                [16.0, 16.0, 80.0, 60.0],
                GREY,
                Some(&frame),
            )?;
            (706.0, 294.0)
        }
        "component" => {
            create(
                app,
                "COMPONENT",
                "Button",
                [200.0, 160.0, 160.0, 80.0],
                GREY,
                None,
            )?;
            (546.0, 244.0)
        }
        "instance" => {
            let main = create(
                app,
                "COMPONENT",
                "Button",
                [80.0, 80.0, 160.0, 80.0],
                GREY,
                None,
            )?;
            let page = app.page_id.clone();
            let place: NodePatch = decode_node_patch(r#"{"x":360,"y":240}"#)?;
            app.document
                .graph_mut()
                .create_instance(&main, &page, &place)?;
            (706.0, 324.0)
        }
        "image" | "sub-ai-image" => {
            create(
                app,
                "RECTANGLE",
                "Photo",
                [200.0, 160.0, 160.0, 120.0],
                PHOTO,
                None,
            )?;
            (546.0, 264.0)
        }
        "guide" => {
            let page = app.page_id.clone();
            let App {
                document, editor, ..
            } = app;
            editor.add_guide(document.graph_mut(), &page, "X", 300.0)?;
            (566.0, 344.0)
        }
        "layers" | "layers-three" => {
            for (kind, name, bounds, fills) in [
                ("FRAME", "Header", [80.0, 80.0, 360.0, 120.0], ""),
                (
                    "RECTANGLE",
                    "Card background",
                    [80.0, 240.0, 200.0, 120.0],
                    GREY,
                ),
                ("RECTANGLE", "Avatar", [320.0, 240.0, 80.0, 80.0], GREY),
            ] {
                selected.push(create(app, kind, name, bounds, fills, None)?);
            }
            if name == "layers" {
                selected.clear();
            }
            (98.0, 369.6)
        }
        "pages" => (98.0, 137.0),
        "pages-two" | "pages-hover" => {
            archive(app)?;
            (98.0, 137.0)
        }
        other => return Err(format!("unknown context menu state {other}")),
    };
    app.dirty = true;
    Ok((selected, at))
}

fn wait(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
}

/// A click of `button` in the window, as the mouse makes it.
pub fn click(window: &MainWindow, (x, y): (f32, f32), button: PointerEventButton) {
    let position = LogicalPosition::new(x, y);
    let window = window.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    wait(20);
}

pub fn hover(window: &MainWindow, (x, y): (f32, f32)) {
    window.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
    wait(20);
}

/// The middle of the open menu's row with this label, in the window.
pub fn row_middle(window: &MainWindow, label: &str) -> Option<(f32, f32)> {
    let ui = window.global::<ContextMenuUi>();
    let said = pairdraw_desktop::shot_labels::said(window, label);
    let rows = ui.get_rows();
    let row = rows
        .iter()
        .find(|row| said.contains(&row.label.to_string()))?;
    Some((
        ui.get_menu_x() + ui.get_menu_width() / 2.0,
        ui.get_menu_y() + 7.0 + row.top + 18.0,
    ))
}

/// Where a row of the left panel stands, at the given place across.
fn row_of(window: &MainWindow, x: f32, label: &str) -> Result<(f32, f32), String> {
    let row = pairdraw_desktop::shot_labels::labelled(window, label)
        .find(|row| row.size().height > 0.0)
        .ok_or_else(|| format!("no row {label}"))?;
    Ok((x, row.absolute_position().y + row.size().height / 2.0))
}

/// Opens the menu of a state; gives where the right button went down.
pub fn show(shell: &Rc<RefCell<shell::Shell>>, name: &str) -> Result<(f32, f32), String> {
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
    window.set_show_actions(true);
    window.global::<Panels>().set_open(true);
    let (selected, at) = stage(&mut app.borrow_mut(), name)?;
    app.borrow_mut().editor.set_selected_ids(selected);
    shell.borrow_mut().refresh_panels(true);
    // The properties stand over the window's lower right corner: that state folds them away.
    let frame = window.global::<Frame>();
    if frame.get_right_open() == matches!(name, "corner" | "corner-sub") {
        frame.invoke_toggle_right();
    }
    wait(20);
    let at = match name {
        "layers" | "layers-three" => row_of(&window, at.0, "Card background")?,
        "pages" | "pages-two" | "pages-hover" => row_of(&window, at.0, "Page 1")?,
        _ => at,
    };
    click(&window, at, PointerEventButton::Right);
    let pointer = at;
    let over = match name {
        "sub-copy-paste-as" | "corner-sub" => Some("Copy/Paste as"),
        "sub-move-to-page" => Some("Move to page"),
        "sub-arrange" => Some("Auto arrange"),
        "sub-ai-image" => Some("AI image"),
        "hover" => Some("Duplicate"),
        "hover-component" => Some("Create component"),
        "pages-hover" => Some("Rename"),
        _ => None,
    };
    if let Some(label) = over {
        let at = row_middle(&window, label).ok_or_else(|| format!("no row {label}"))?;
        hover(&window, at);
        wait(150);
    }
    Ok(pointer)
}
