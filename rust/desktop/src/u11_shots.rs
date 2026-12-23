//! The canvas overlays in the states of the TS reference shots (`ts-u11.mjs`), for `--shot`. Both
//! sides read their scenes from `u11_shots.json`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use base64::Engine as _;
use core_editor::e5::gradient_edit::{GradientEdit, PaintList};
use pairdraw_desktop::App;
use pairdraw_desktop::shell::Shell;
use scene_graph::types::{Color, JsString, decode_node_patch};
use serde_json::Value;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, SharedString};

const SCENES: &str = include_str!("u11_shots.json");

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

pub fn show(shell: &Rc<RefCell<Shell>>, name: &str) -> Result<(), String> {
    let scenes: Value = serde_json::from_str(SCENES).map_err(|error| error.to_string())?;
    let scene = scenes
        .get(name)
        .ok_or_else(|| format!("unknown canvas state {name:?}"))?;
    let window = pairdraw_desktop::headless_window().ok_or("no window")?;
    let app = pairdraw_desktop::headless_app().ok_or("no app")?;
    let mut ids: HashMap<String, JsString> = HashMap::new();
    {
        let mut app = app.borrow_mut();
        let page = app.page_id.clone();
        if let [r, g, b] = list(scene, "page") {
            let part = |value: &Value| value.as_f64().unwrap_or(0.0);
            let color = Color {
                r: part(r),
                g: part(g),
                b: part(b),
                a: 1.0,
            };
            let App {
                document, editor, ..
            } = &mut *app;
            editor.set_page_color(document.graph_mut(), &color)?;
        }
        let hash = match scene["image"].as_str() {
            Some(data) => {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(data)
                    .map_err(|error| error.to_string())?;
                let hash = sg_images::compute_image_hash(&bytes);
                let graph = app.document.graph_mut();
                graph.set_image(JsString::from(hash.as_str()), bytes);
                hash
            }
            None => String::new(),
        };
        for node in list(scene, "nodes") {
            let mut fields = node.clone();
            let mut take = |key: &str| {
                fields
                    .as_object_mut()
                    .and_then(|fields| fields.remove(key))
                    .and_then(|value| value.as_str().map(str::to_owned))
            };
            let kind = take("type").ok_or("a layer without a type")?;
            let parent = take("parent").and_then(|name| ids.get(&name).cloned());
            let patch = decode_node_patch(&fields.to_string().replace("$image", &hash))?;
            let id = app.document.graph_mut().create_node(
                &kind,
                parent.as_ref().unwrap_or(&page),
                &patch,
            )?;
            ids.insert(fields["name"].as_str().unwrap_or_default().to_owned(), id);
        }
        let selected = list(scene, "select")
            .iter()
            .filter_map(|name| ids.get(name.as_str()?).cloned())
            .collect();
        app.editor.set_selected_ids(selected);
        app.dirty = true;
    }
    if scene["rulers"] == true {
        shell.borrow_mut().dispatch("view-rulers");
    }
    shell.borrow_mut().refresh_panels(true);
    // Lays the scene out, as the frame before the first event does.
    pairdraw_desktop::snapshot_headless_with_overlays(1.0)?;

    let origin = (window.get_canvas_x(), window.get_canvas_y());
    if scene["drop"] == true {
        let at = Some((origin.0 + 350.0, origin.1 + 300.0));
        shell.borrow_mut().canvas_files_dragged(at);
    }
    let send = |event| {
        window.window().dispatch_event(event);
        slint::platform::update_timers_and_animations();
    };
    let mut position = LogicalPosition::new(origin.0, origin.1);
    let button = PointerEventButton::Left;
    for step in list(scene, "steps") {
        let number = |index: usize| step[index].as_f64().unwrap_or(0.0) as f32;
        let mut presses = 0;
        let mut releases = 0;
        match step[0].as_str() {
            Some("move") => {
                position = LogicalPosition::new(origin.0 + number(1), origin.1 + number(2));
                send(WindowEvent::PointerMoved { position });
            }
            Some("tool") => shell
                .borrow_mut()
                .choose_tool(step[1].as_str().unwrap_or_default()),
            // The gradient's handles without its picker.
            Some("gradient") => {
                let node = ids
                    .get(step[1].as_str().unwrap_or_default())
                    .ok_or("no such layer")?;
                let mut app = app.borrow_mut();
                app.editor.set_gradient_edit_state(Some(GradientEdit {
                    node: node.clone(),
                    paint: PaintList::Fills,
                    index: 0.0,
                    stop: f64::from(number(2)),
                }));
                app.dirty = true;
            }
            Some("down") => presses = 1,
            Some("up") => releases = 1,
            Some("dbl") => {
                position = LogicalPosition::new(origin.0 + number(1), origin.1 + number(2));
                send(WindowEvent::PointerMoved { position });
                (presses, releases) = (2, 2);
            }
            Some("keydown") => {
                let key = match step[1].as_str() {
                    Some("Alt") => Key::Alt,
                    other => return Err(format!("unknown key {other:?}")),
                };
                send(WindowEvent::KeyPressed {
                    text: SharedString::from(key),
                });
            }
            Some("key") => {
                let shift = (step[2] == "Shift").then(|| SharedString::from(Key::Shift));
                let text = SharedString::from(step[1].as_str().unwrap_or_default());
                for text in shift.iter().chain([&text]) {
                    send(WindowEvent::KeyPressed { text: text.clone() });
                }
                for text in [&text].into_iter().chain(&shift) {
                    send(WindowEvent::KeyReleased { text: text.clone() });
                }
            }
            // Past the time of a double-click.
            Some("wait") => std::thread::sleep(std::time::Duration::from_millis(520)),
            other => return Err(format!("unknown step {other:?}")),
        }
        for round in 0..presses.max(releases) {
            if round < presses {
                send(WindowEvent::PointerPressed { position, button });
            }
            if round < releases {
                send(WindowEvent::PointerReleased { position, button });
            }
        }
    }
    // The 150 ms fades start with a frame and end before the picture is taken.
    pairdraw_desktop::snapshot_headless_with_overlays(1.0)?;
    // The headless clock stands still until it is moved.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(200));
    Ok(())
}
