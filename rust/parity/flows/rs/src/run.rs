//! The Rust flow interpreter (`rust/parity/flows/SCHEMA.md`): runs one YAML flow in process
//! against `rust/desktop`'s headless Slint testing-backend window, dispatching keys and pointer
//! steps through Slint and the app's own viewport, and writing the same checkpoints the TS
//! Playwright interpreter writes (`doc-N.json`, `canvas-N.png`, `files/`).

use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use core_editor::e11::rpc::{self, Args};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, mock_elapsed_time};
use pairdraw_desktop::shell::keys::{focus_home, send_event};
use pairdraw_desktop::viewport::Viewport;
use pairdraw_desktop::{
    App, headless_app, headless_canvas_region, headless_shell, headless_window, open_headless,
    scroll_headless,
};
use scene_graph::types::JsString;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition};

use crate::dump::{Json, RawDocument, canonical_dump, json_from_v};
use crate::flow::{
    Button, Checkpoint, ClickTarget, FieldValue, Flow, PointerAction, Step, Wait, WaitName,
    WindowAction,
};
use crate::keys::{KeyChord, Modifier, modifier_code, wheel_flags};

/// A step that could not run, with the 1-based step index and the reason.
#[derive(Debug, Clone)]
pub struct RunError {
    pub step_index: usize,
    pub message: String,
}

impl RunError {
    fn at(step_index: usize, message: impl Into<String>) -> RunError {
        RunError {
            step_index,
            message: message.into(),
        }
    }

    fn setup(message: impl Into<String>) -> RunError {
        RunError {
            step_index: 0,
            message: message.into(),
        }
    }
}

/// What one flow wrote.
#[derive(Debug, Clone)]
pub struct RunSummary {
    pub docs: usize,
    pub canvases: usize,
    pub files: Vec<String>,
}

/// Runs `flow`, writing its checkpoints under `out_dir`.
pub fn run_flow(flow: &Flow, flows_root: &Path, out_dir: &Path) -> Result<RunSummary, RunError> {
    if out_dir.exists() {
        fs::remove_dir_all(out_dir)
            .map_err(|error| RunError::setup(format!("clean {}: {error}", out_dir.display())))?;
    }
    fs::create_dir_all(out_dir)
        .map_err(|error| RunError::setup(format!("create {}: {error}", out_dir.display())))?;

    // Pin the id generator to the flow's session BEFORE creating the initial graph so the root,
    // page and every created node match TS (`id_session: 7` -> root `7:1`, page `7:2`, rect `7:3`).
    pairdraw_desktop::document::set_pen_id_session(u64::from(flow.id_session));
    if flow.fixture.ends_with(".fig") {
        // The TS app boots on a blank tab and opens the file in a new one, whose store starts
        // blank as well: each blank graph mints its root and its page. Reading a `.fig` mints
        // nothing, so the first layer a flow makes is `7:5`.
        for _ in 0..4 {
            pairdraw_desktop::document::mint_id();
        }
    }
    let open_result = if flow.fixture == "empty" {
        // An empty flow starts from a blank graph (`Document::blank`), matching how TS boots
        // without importing a `.pen` (reading `.empty.pen` consumes an extra id for the page).
        pairdraw_desktop::open_headless_session(
            None,
            window_size(flow).0,
            window_size(flow).1,
            ui_theme::theme::AppTheme::Dark,
            pairdraw_desktop::storage::LocalStorage::memory(),
        )
        .and_then(|()| {
            let shell = headless_shell().ok_or_else(|| "no headless shell".to_owned())?;
            if !shell.borrow_mut().dispatch("new") {
                return Err("failed to create blank design tab".to_owned());
            }
            Ok(())
        })
    } else {
        let fixtures = flows_root.join("..").join("fixtures");
        let fixture_path = fixtures.join(&flow.fixture);
        open_headless(
            &fixture_path.to_string_lossy(),
            window_size(flow).0,
            window_size(flow).1,
        )
    };
    open_result.map_err(|error| RunError::setup(format!("open headless: {error}")))?;
    apply_flow_chrome(flow);
    use_light_page();
    set_initial_view(flow);

    let page_server = if flow.browser {
        let server = crate::page_server::LocalPageServer::start().map_err(RunError::setup)?;
        if let Some(shell) = headless_shell() {
            shell
                .borrow()
                .browser_hub()
                .set_webview(std::rc::Rc::new(crate::page_server::FlowLocalWebview::new()));
        }
        Some(server)
    } else {
        None
    };
    let page_url = page_server.as_ref().map(|s| s.url.as_str());

    let has_routes = flow.steps.iter().any(|s| matches!(s, Step::Route { .. }));
    let media_server = if has_routes {
        let server = crate::media_server::LocalMediaServer::start().map_err(RunError::setup)?;
        if let Some(shell) = headless_shell() {
            let mut s = shell.borrow_mut();
            s.set_media_sync(true);
            s.set_media_http(server.http_source());
        }
        Some(server)
    } else {
        None
    };

    let servers = FlowServers {
        page_url,
        media_server: media_server.as_ref(),
    };
    let mut counts = Counts::default();
    let mut written: Vec<String> = Vec::new();
    let mut saved_snapshots: std::collections::HashMap<String, Vec<u8>> =
        std::collections::HashMap::new();
    for (index, step) in flow.steps.iter().enumerate() {
        let step_index = index + 1;
        execute_step(
            flow,
            out_dir,
            step,
            &mut counts,
            &mut written,
            &mut saved_snapshots,
            &servers,
        )
        .map_err(|message| RunError::at(step_index, message))?;
    }
    drop(media_server);
    drop(page_server);
    Ok(RunSummary {
        docs: counts.doc,
        canvases: counts.canvas,
        files: written,
    })
}

/// The window of a flow: the web app's, and the room the native app's floating parts take beside its canvas
/// (`MainWindow.web-frame`).
fn window_size(flow: &Flow) -> (f64, f64) {
    (flow.viewport.width + 280.0, flow.viewport.height + 118.0)
}

/// `useLightPage` (`ts/interpreter.ts`): the app runs in its dark theme, where a fresh document
/// starts on Figma's dark page, so a fresh document is switched back to the light page the canvas
/// checkpoints were drawn on.
fn use_light_page() {
    let Some(app) = headless_app() else {
        return;
    };
    let mut app = app.borrow_mut();
    let pages = app.document.graph().get_pages(false);
    let empty = pages.len() == 1
        && pages
            .first()
            .and_then(|page| app.document.graph().node(page))
            .is_some_and(|page| page.child_ids.value().is_none_or(Vec::is_empty));
    let color = app.page_color();
    let dark = core_editor::e3::PAGE_DEFAULT_BACKGROUNDS.dark;
    if !(empty && color.r == dark.r && color.g == dark.g && color.b == dark.b) {
        return;
    }
    let light = core_editor::e3::PAGE_DEFAULT_BACKGROUNDS.light;
    let app = &mut *app;
    if app
        .editor
        .set_page_color(app.document.graph_mut(), &light)
        .is_ok()
    {
        app.dirty = true;
    }
}

fn set_initial_view(flow: &Flow) {
    let Some(app) = headless_app() else {
        return;
    };
    let mut app = app.borrow_mut();
    app.viewport.pan_x = flow.viewport.pan[0];
    app.viewport.pan_y = flow.viewport.pan[1];
    app.viewport.zoom = flow.viewport.zoom;
    // The canvas is the region under the top bar, as in the TS app's no-chrome window.
    let (_, _, width, height) = headless_canvas_region().unwrap_or((
        0.0,
        0.0,
        flow.viewport.width,
        flow.viewport.height - pairdraw_desktop::TOP_BAR_HEIGHT,
    ));
    app.viewport.width = width;
    app.viewport.height = height;
    let place = &mut app.editor.view.place;
    place.pan_x = flow.viewport.pan[0];
    place.pan_y = flow.viewport.pan[1];
    place.zoom = flow.viewport.zoom;
}

#[derive(Default)]
struct Counts {
    doc: usize,
    canvas: usize,
}

struct FlowServers<'a> {
    page_url: Option<&'a str>,
    media_server: Option<&'a crate::media_server::LocalMediaServer>,
}

fn execute_step(
    flow: &Flow,
    out_dir: &Path,
    step: &Step,
    counts: &mut Counts,
    written: &mut Vec<String>,
    saved_snapshots: &mut std::collections::HashMap<String, Vec<u8>>,
    servers: &FlowServers<'_>,
) -> Result<(), String> {
    let page_url = servers.page_url;
    let media_server = servers.media_server;
    match step {
        Step::Key(spelling) => run_key(spelling),
        Step::Pointer(action) => run_pointer(action, flow.viewport.scale),
        Step::Command(command) => {
            let shell =
                headless_shell().ok_or_else(|| "no headless document is open".to_owned())?;
            if shell.borrow_mut().dispatch(command) {
                Ok(())
            } else {
                Err(format!(
                    "command step \"{command}\" is not available in rust/desktop yet (its editor command arrives with slice U2 or later)"
                ))
            }
        }
        Step::Menu(path) => {
            let shell =
                headless_shell().ok_or_else(|| "no headless document is open".to_owned())?;
            shell.borrow_mut().run_menu_path(path)
        }
        Step::Field {
            region,
            label,
            value,
        } => run_field(
            region,
            label,
            match value {
                FieldValue::Text(text) => match page_url {
                    Some(url) => text.replace("$PAGE_URL", url),
                    None => text.clone(),
                },
                FieldValue::Number(number) => js_json::number_to_string(*number),
            },
        ),
        Step::Click {
            role,
            label,
            text,
            nth,
            region,
            double,
            save_as,
        } => {
            if let Some(name) = save_as {
                let files_dir = out_dir.join("files");
                fs::create_dir_all(&files_dir)
                    .map_err(|error| format!("create {}: {error}", files_dir.display()))?;
                let target = files_dir.join(name);
                let shell =
                    headless_shell().ok_or_else(|| "no headless document is open".to_owned())?;
                let mut picker = pairdraw_desktop::shell::QueuedFilePicker::default();
                picker
                    .save_queue
                    .push_back(target.to_string_lossy().into_owned());
                shell.borrow_mut().file_picker = Box::new(picker);
                run_click(
                    role,
                    label.as_deref(),
                    text.as_deref(),
                    *nth,
                    region.as_deref(),
                    *double,
                )?;
                if target.exists() && !written.iter().any(|existing| existing == name) {
                    written.push(name.clone());
                }
                Ok(())
            } else {
                run_click(
                    role,
                    label.as_deref(),
                    text.as_deref(),
                    *nth,
                    region.as_deref(),
                    *double,
                )
            }
        }
        Step::Scrub {
            role,
            label,
            nth,
            dx,
        } => run_scrub(role, label, *nth, *dx),
        Step::Drag { from, to, at } => run_drag(from, to, *at),
        Step::Type(text) => match page_url {
            Some(url) => run_type(&text.replace("$PAGE_URL", url)),
            None => run_type(text),
        },
        Step::Save { as_name } => run_save(out_dir, as_name, written, saved_snapshots),
        Step::Reopen(name) => run_reopen(flow, out_dir, name),
        Step::Outside { file, from } => run_outside(out_dir, file, from, saved_snapshots),
        Step::Window(action) => {
            let shell =
                headless_shell().ok_or_else(|| "no headless document is open".to_owned())?;
            match action {
                WindowAction::Blur => shell.borrow_mut().window_blur(),
                WindowAction::Hide => shell.borrow_mut().window_hide(),
            }
            // The file is written beside the window; the next step may read it.
            shell.borrow_mut().finish_saves();
            Ok(())
        }
        Step::Export {
            format,
            scale,
            as_name,
        } => {
            let shell =
                headless_shell().ok_or_else(|| "no headless document is open".to_owned())?;
            let files_dir = out_dir.join("files");
            fs::create_dir_all(&files_dir)
                .map_err(|error| format!("create {}: {error}", files_dir.display()))?;
            let ext = format.extension();
            let file_name = as_name.clone().unwrap_or_else(|| format!("export.{ext}"));
            let output_path = files_dir.join(&file_name);
            if ext.eq_ignore_ascii_case("fig") {
                let app =
                    headless_app().ok_or_else(|| "no headless document is open".to_owned())?;
                let bytes = {
                    let mut app = app.borrow_mut();
                    let page_id = app.editor.state.current_page_id.clone();
                    let selected = app.editor.state.selected_ids.clone();
                    let name = pairdraw_desktop::shell::commands::fig_export_name(
                        app.document.graph(),
                        &page_id,
                        &selected,
                    );
                    pairdraw_desktop::shell::commands::fig_export_bytes(
                        app.document.graph_mut(),
                        &page_id,
                        &selected,
                        &name,
                    )?
                };
                fs::write(&output_path, bytes)
                    .map_err(|error| format!("write {}: {error}", output_path.display()))?;
                if !written.iter().any(|existing| existing == &file_name) {
                    written.push(file_name);
                }
                return Ok(());
            }
            let target = {
                let app =
                    headless_app().ok_or_else(|| "no headless document is open".to_owned())?;
                let app = app.borrow();
                let selected = app.editor.state.selected_ids.clone();
                if selected.is_empty() {
                    pairdraw_desktop::export::ExportTarget::Page {
                        page_id: app.editor.state.current_page_id.clone(),
                    }
                } else {
                    pairdraw_desktop::export::ExportTarget::Selection { ids: selected }
                }
            };
            let html = pairdraw_desktop::export::HtmlExportSettings {
                html: "fragment".to_owned(),
                style: "inline".to_owned(),
                assets: "inline".to_owned(),
                layer_names: true,
                layer_ids: false,
            };
            let options = pairdraw_desktop::export::ExportRequestOptions {
                scale: scale.unwrap_or(1.0),
                quality: None,
                html,
                solid_background: false,
                pdf_clock_millis: Some(1_767_225_600_000),
                // The zone of the recordings (`timezoneId` in `ts/playwright.config.ts`), not this Mac's.
                pdf_utc_offset_minutes: Some(9 * 60),
                pdf_pinned_random: None,
                pdf_random_seed: None,
                pdf_random_lcg_seed: Some(1),
                pdf_include_title: false,
            };
            shell
                .borrow_mut()
                .export_to_path(&target, ext, &options, &output_path)?;
            if !written.iter().any(|existing| existing == &file_name) {
                written.push(file_name);
            }
            Ok(())
        }
        Step::Place {
            name,
            mime,
            content,
            base64,
        } => {
            let shell =
                headless_shell().ok_or_else(|| "no headless document is open".to_owned())?;
            let bytes = if let Some(b64) = base64 {
                use base64::Engine as _;
                base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .map_err(|error| format!("place base64 decode: {error}"))?
            } else {
                content.as_deref().unwrap_or("").as_bytes().to_vec()
            };
            shell.borrow_mut().place_file(name, mime, &bytes)
        }
        Step::Paste { text, html, copied } => {
            let shell =
                headless_shell().ok_or_else(|| "no headless document is open".to_owned())?;
            shell
                .borrow_mut()
                .paste_synthetic(text.as_deref(), html.as_deref(), *copied)
        }
        Step::Wait(wait) => {
            let millis = match wait {
                Wait::Named(WaitName::Render) | Wait::Named(WaitName::Settle) => 16u64,
                Wait::Named(WaitName::Autosave) => 3500u64,
                Wait::Millis(millis) => {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "validated non-negative finite milliseconds"
                    )]
                    let ms = millis.round() as u64;
                    ms
                }
            };
            mock_elapsed_time(Duration::from_millis(millis));
            if let Some(shell) = headless_shell() {
                shell.borrow_mut().advance_services_clock(millis);
            }
            Ok(())
        }
        Step::Route {
            url,
            status,
            content_type,
            body,
            body_base64,
        } => {
            let server = media_server.ok_or_else(|| "no local media stub server".to_owned())?;
            server.add_route(
                url,
                status.unwrap_or(200),
                content_type.as_deref().unwrap_or("application/json"),
                body.as_deref(),
                body_base64.as_deref(),
            )
        }
        Step::Web(_) | Step::Native(_) => {
            Err("web and native steps are resolved when the flow is read".to_owned())
        }
        Step::Expect(expectation) => {
            for checkpoint in expectation.checkpoints() {
                match checkpoint {
                    Checkpoint::Doc => {
                        counts.doc += 1;
                        let app = headless_app()
                            .ok_or_else(|| "no headless document is open".to_owned())?;
                        let raw = document_snapshot(&app.borrow())?;
                        let text = canonical_dump(&raw)?;
                        let path = out_dir.join(format!("doc-{}.json", counts.doc));
                        fs::write(&path, text)
                            .map_err(|error| format!("write {}: {error}", path.display()))?;
                    }
                    Checkpoint::Canvas => {
                        counts.canvas += 1;
                        let png = render_canvas_png(flow.viewport.scale)?;
                        let path = out_dir.join(format!("canvas-{}.png", counts.canvas));
                        fs::write(&path, png)
                            .map_err(|error| format!("write {}: {error}", path.display()))?;
                    }
                    Checkpoint::File => {
                        if written.is_empty() {
                            return Err(
                                "expect: file before any save or export wrote a file".to_owned()
                            );
                        }
                    }
                }
            }
            Ok(())
        }
    }
}

fn window() -> Result<Rc<pairdraw_desktop::MainWindow>, String> {
    headless_window().ok_or_else(|| "no headless window is open".to_owned())
}

fn dispatch(event: WindowEvent) -> Result<(), String> {
    let window = window()?;
    // The app's window filter does this before every key; events sent here pass it by.
    if matches!(event, WindowEvent::KeyPressed { .. })
        && let Some(shell) = headless_shell()
    {
        focus_home(&window, &shell);
    }
    send_event(&window, event);
    Ok(())
}

fn press_char(ch: char) -> Result<(), String> {
    let text: slint::SharedString = ch.to_string().into();
    dispatch(WindowEvent::KeyPressed { text: text.clone() })?;
    dispatch(WindowEvent::KeyReleased { text })
}

fn hold_modifiers(mods: &[Modifier]) -> Result<Vec<char>, String> {
    let mut held = Vec::new();
    for modifier in mods {
        if let Some(code) = modifier_code(*modifier) {
            dispatch(WindowEvent::KeyPressed {
                text: code.to_string().into(),
            })?;
            held.push(code);
        }
    }
    Ok(held)
}

fn release_modifiers(held: &[char]) -> Result<(), String> {
    for code in held.iter().rev() {
        dispatch(WindowEvent::KeyReleased {
            text: (*code).to_string().into(),
        })?;
    }
    Ok(())
}

fn run_key(spelling: &str) -> Result<(), String> {
    let chord = KeyChord::parse(spelling)?;
    let held = hold_modifiers(chord.modifiers())?;
    press_char(chord.key())?;
    release_modifiers(&held)
}

/// Maps a scene point through the app's own viewport to the window's logical pixels, rounded
/// to whole pixels as the TS interpreter's `sceneToScreen` does, offset by the canvas region's
/// origin under the top bar. In a split view it is the active view's scene point on the first
/// view's canvas, which is the one the TS interpreter measures.
fn scene_to_screen(point: [f64; 2]) -> Result<LogicalPosition, String> {
    let app = headless_app().ok_or_else(|| "no headless document is open".to_owned())?;
    let app = app.borrow();
    let (x, y) = app.viewport.canvas_to_screen(point[0], point[1]);
    let first = app
        .pane_frames()
        .first()
        .map(|pane| pane.canvas)
        .unwrap_or_default();
    let (origin_x, origin_y, _, _) = headless_canvas_region().unwrap_or_default();
    Ok(LogicalPosition::new(
        (x + origin_x + first.x).round() as f32,
        (y + origin_y + first.y).round() as f32,
    ))
}

fn pointer_button(button: Button) -> PointerEventButton {
    match button {
        Button::Left => PointerEventButton::Left,
        Button::Middle => PointerEventButton::Middle,
        Button::Right => PointerEventButton::Right,
    }
}

fn run_pointer(action: &PointerAction, scale: f64) -> Result<(), String> {
    match action {
        PointerAction::Click(click) => {
            let position = scene_to_screen(click.click)?;
            let button = pointer_button(click.button.unwrap_or(Button::Left));
            let held = hold_modifiers(&click.mods)?;
            let result = (|| {
                dispatch(WindowEvent::PointerMoved { position })?;
                dispatch(WindowEvent::PointerPressed { position, button })?;
                dispatch(WindowEvent::PointerReleased { position, button })
            })();
            release_modifiers(&held)?;
            result
        }
        PointerAction::DoubleClick(double) => {
            let position = scene_to_screen(double.point)?;
            let held = hold_modifiers(&double.mods)?;
            let result = (|| {
                dispatch(WindowEvent::PointerMoved { position })?;
                for _ in 0..2 {
                    dispatch(WindowEvent::PointerPressed {
                        position,
                        button: PointerEventButton::Left,
                    })?;
                    mock_elapsed_time(Duration::from_millis(16));
                    dispatch(WindowEvent::PointerReleased {
                        position,
                        button: PointerEventButton::Left,
                    })?;
                }
                Ok(())
            })();
            release_modifiers(&held)?;
            result
        }
        PointerAction::Drag(drag) => {
            let start = scene_to_screen(drag.from_point())?;
            let end = scene_to_screen(drag.to_point())?;
            let held = hold_modifiers(&drag.mods)?;
            let result = (|| {
                dispatch(WindowEvent::PointerMoved { position: start })?;
                dispatch(WindowEvent::PointerPressed {
                    position: start,
                    button: PointerEventButton::Left,
                })?;
                let count = drag.steps_or_default().max(1);
                for index in 1..=count {
                    let t = f64::from(index) / f64::from(count);
                    let x = f64::from(start.x) + (f64::from(end.x) - f64::from(start.x)) * t;
                    let y = f64::from(start.y) + (f64::from(end.y) - f64::from(start.y)) * t;
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "window logical pixels are f32"
                    )]
                    dispatch(WindowEvent::PointerMoved {
                        position: LogicalPosition::new(x as f32, y as f32),
                    })?;
                }
                dispatch(WindowEvent::PointerReleased {
                    position: end,
                    button: PointerEventButton::Left,
                })
            })();
            release_modifiers(&held)?;
            result
        }
        PointerAction::Move(move_action) => {
            let position = scene_to_screen(move_action.point)?;
            dispatch(WindowEvent::PointerMoved { position })
        }
        PointerAction::Wheel(wheel) => {
            // `scroll_headless` takes the point in the canvas region, not in the window.
            let position = scene_to_screen(wheel.wheel.at)?;
            let (origin_x, origin_y, _, _) = headless_canvas_region().unwrap_or_default();
            let (control, meta, shift) = wheel_flags(&wheel.wheel.mods);
            // `scroll_headless` takes Slint's delta sign convention; the flow and the DOM use the
            // opposite sign (`App::scroll_event` negates them back).
            // The TS recorder's `page.mouse.wheel(dx, dy)` reaches the page as `deltaX/Y`
            // divided by the device scale (Chromium at deviceScaleFactor 2 reports -60 for -120,
            // probed in rust/target/lanes/u2b-scratch/wheel-probe.mjs), so the step delivers the
            // DOM delta the recording saw.
            let dom_scale = if scale > 0.0 { scale } else { 1.0 };
            scroll_headless(
                f64::from(position.x) - origin_x,
                f64::from(position.y) - origin_y,
                -wheel.wheel.dx / dom_scale,
                -wheel.wheel.dy / dom_scale,
                control,
                meta,
                shift,
            )
        }
    }
}

fn run_type(text: &str) -> Result<(), String> {
    for ch in text.chars() {
        press_char(ch)?;
    }
    Ok(())
}

fn accessible_role(name: &str) -> Result<AccessibleRole, String> {
    let role = match name {
        "button" => AccessibleRole::Button,
        "checkbox" => AccessibleRole::Checkbox,
        "combobox" => AccessibleRole::Combobox,
        "group" => AccessibleRole::Groupbox,
        "image" => AccessibleRole::Image,
        "list" => AccessibleRole::List,
        "option" | "menuitem" | "menuitemradio" | "menuitemcheckbox" => AccessibleRole::ListItem,
        "radio" => AccessibleRole::RadioButton,
        "slider" => AccessibleRole::Slider,
        "spinbutton" => AccessibleRole::Spinbox,
        "switch" => AccessibleRole::Switch,
        "tab" => AccessibleRole::Tab,
        "tablist" => AccessibleRole::TabList,
        "tabpanel" => AccessibleRole::TabPanel,
        "table" => AccessibleRole::Table,
        "text" => AccessibleRole::Text,
        "textbox" | "textinput" => AccessibleRole::TextInput,
        "tree" => AccessibleRole::Tree,
        "progressbar" => AccessibleRole::ProgressIndicator,
        // Slint has no tree item role: a layer row is a list item of the `tree`.
        "treeitem" => AccessibleRole::ListItem,
        "region" => AccessibleRole::Region,
        "dialog" => AccessibleRole::Groupbox,
        other => return Err(format!("unknown accessible role \"{other}\"")),
    };
    Ok(role)
}

/// The `nth` shown element with `role` and the exact accessible `label`, inside the region named
/// `region` when given (`page.getByRole(role, { name, exact: true })`).
fn find_target(
    role: &str,
    label: &str,
    nth: Option<u32>,
    region: Option<&str>,
) -> Result<ElementHandle, String> {
    let window = window()?;
    // A recorded name carries the shortcut as a Mac writes it.
    let label = &pairdraw_desktop::shell::keymap::as_shown_here(label);
    let wanted_role = accessible_role(role)?;
    let shown = |element: &ElementHandle| {
        let size = element.size();
        size.width > 0.0 && size.height > 0.0
    };
    let matches: Vec<ElementHandle> = match region {
        Some(region) => {
            let scope = ElementHandle::find_by_accessible_label(&*window, region)
                .find(|element| element.accessible_role() == Some(AccessibleRole::Region))
                .ok_or_else(|| format!("no region with accessible label \"{region}\""))?;
            scope
                .query_descendants()
                .match_accessible_label(label)
                .match_accessible_role(wanted_role)
                .find_all()
                .into_iter()
                .filter(shown)
                .collect()
        }
        None => ElementHandle::find_by_accessible_label(&*window, label)
            .filter(|element| element.accessible_role() == Some(wanted_role))
            .filter(shown)
            .collect(),
    };
    let index = nth.unwrap_or(0) as usize;
    matches.into_iter().nth(index).ok_or_else(|| {
        let seen: Vec<String> = ElementHandle::find_by_accessible_label(&*window, label)
            .map(|element| {
                let size = element.size();
                format!(
                    "{:?} {}x{}",
                    element.accessible_role(),
                    size.width,
                    size.height
                )
            })
            .collect();
        format!(
            "no element with role \"{role}\" and accessible label \"{label}\" at index {index} (same label: [{}])",
            seen.join(", ")
        )
    })
}

/// The centre of `element` in window logical pixels (where Playwright clicks).
fn center_of(element: &ElementHandle) -> LogicalPosition {
    let origin = element.absolute_position();
    let size = element.size();
    LogicalPosition::new(origin.x + size.width / 2.0, origin.y + size.height / 2.0)
}

fn collect_accessible_text(element: &ElementHandle, parts: &mut Vec<String>) {
    for value in [
        element.accessible_label(),
        element.accessible_value(),
        element.accessible_description(),
    ]
    .into_iter()
    .flatten()
    {
        let text = value.to_string();
        if !text.trim().is_empty() {
            parts.push(text);
        }
    }
}

/// Whether the control's whole visible/accessible text is `text` (Playwright's `hasText` with
/// `^\s*text\s*$`).
fn has_whole_text(element: &ElementHandle, text: &str) -> bool {
    let target = text.trim();
    let mut parts = Vec::new();
    collect_accessible_text(element, &mut parts);
    let _ = element.visit_descendants::<()>(|child| {
        collect_accessible_text(&child, &mut parts);
        std::ops::ControlFlow::Continue(())
    });
    parts.iter().any(|part| part.trim() == target) || parts.join(" ").trim() == target
}

fn find_target_by_text(
    role: &str,
    text: &str,
    nth: Option<u32>,
    region: Option<&str>,
) -> Result<ElementHandle, String> {
    let window = window()?;
    let wanted_role = accessible_role(role)?;
    let shown = |element: &ElementHandle| {
        let size = element.size();
        size.width > 0.0 && size.height > 0.0
    };
    let mut candidates = match region {
        Some(region) => {
            let scope = ElementHandle::find_by_accessible_label(&*window, region)
                .find(|element| element.accessible_role() == Some(AccessibleRole::Region))
                .ok_or_else(|| format!("no region with accessible label \"{region}\""))?;
            scope
                .query_descendants()
                .match_accessible_role(wanted_role)
                .find_all()
        }
        None => ElementQuery::from_root(&*window)
            .match_accessible_role(wanted_role)
            .find_all(),
    };
    candidates.retain(|element| shown(element) && has_whole_text(element, text));
    let index = nth.unwrap_or(0) as usize;
    candidates.into_iter().nth(index).ok_or_else(|| {
        format!("no element with role \"{role}\" and text \"{text}\" at index {index}")
    })
}

/// A left click at `position`, or a double click: two press and release pairs at one point.
fn click_at(position: LogicalPosition, double: bool) -> Result<(), String> {
    let button = PointerEventButton::Left;
    dispatch(WindowEvent::PointerMoved { position })?;
    // A person's pointer does not arrive in one jump: a paint's code lies over its hidden buttons, makes
    // room for them a frame after the pointer comes, and the next move finds the button.
    mock_elapsed_time(Duration::from_millis(16));
    dispatch(WindowEvent::PointerMoved { position })?;
    for index in 0..if double { 2 } else { 1 } {
        if index > 0 {
            mock_elapsed_time(Duration::from_millis(16));
        }
        dispatch(WindowEvent::PointerPressed { position, button })?;
        dispatch(WindowEvent::PointerReleased { position, button })?;
    }
    Ok(())
}

/// Playwright's scroll-into-view inside the Design panel: a fully visible element keeps the
/// scroll offset; otherwise the panel scrolls so the element is centred in its viewport.
/// `current` is `design-scroll` (negative scrolls down), positions are window logical pixels.
fn reveal_scroll(
    current: f32,
    view_top: f32,
    view_bottom: f32,
    elem_top: f32,
    elem_bottom: f32,
) -> f32 {
    if elem_top >= view_top && elem_bottom <= view_bottom {
        return current;
    }
    let view_center = (view_top + view_bottom) / 2.0;
    let elem_center = (elem_top + elem_bottom) / 2.0;
    current + (view_center - elem_center)
}

/// The Design tab panel element.
fn design_panel_handle() -> Option<ElementHandle> {
    let window = headless_window()?;
    ElementHandle::find_by_accessible_label(&*window, "Design")
        .find(|element| element.accessible_role() == Some(AccessibleRole::TabPanel))
}

/// The Design tab panel's visible box `(x, y, width, height)` inside the window.
fn design_viewport() -> Option<(f32, f32, f32, f32)> {
    let element = design_panel_handle()?;
    let origin = element.absolute_position();
    let size = element.size();
    Some((origin.x, origin.y, size.width, size.height))
}

/// Whether two handles refer to the same rendered control (no public identity on the handle).
fn same_element(a: &ElementHandle, b: &ElementHandle) -> bool {
    let (a_origin, a_size) = (a.absolute_position(), a.size());
    let (b_origin, b_size) = (b.absolute_position(), b.size());
    a.accessible_role() == b.accessible_role()
        && a.accessible_label() == b.accessible_label()
        && a.accessible_value() == b.accessible_value()
        && a.accessible_description() == b.accessible_description()
        && a.id() == b.id()
        && a.type_name() == b.type_name()
        && (a_origin.x - b_origin.x).abs() < 0.01
        && (a_origin.y - b_origin.y).abs() < 0.01
        && (a_size.width - b_size.width).abs() < 0.01
        && (a_size.height - b_size.height).abs() < 0.01
}

/// Whether `element` is inside the Design tab panel (not an overlay such as the colour picker).
fn in_design_panel(element: &ElementHandle) -> bool {
    let Some(panel) = design_panel_handle() else {
        return false;
    };
    panel
        .visit_descendants::<()>(|child| {
            if same_element(&child, element) {
                std::ops::ControlFlow::Break(())
            } else {
                std::ops::ControlFlow::Continue(())
            }
        })
        .is_some()
}

/// Identity of a control in panel-content coordinates, stable across scroll offsets.
fn panel_match_key(element: &ElementHandle, scroll: f32) -> String {
    let origin = element.absolute_position();
    let size = element.size();
    format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:.2}|{:.2}|{:.2}|{:.2}",
        element.accessible_role(),
        element.accessible_label(),
        element.accessible_value(),
        element.accessible_description(),
        element.id(),
        element.type_name(),
        origin.x,
        origin.y - scroll,
        size.width,
        size.height
    )
}

/// The named section region when a step names one (only while it is visible), else the Design
/// panel. A region scrolled out of view is gone from Slint's query until the panel is scrolled back.
fn target_scope(region: Option<&str>) -> Option<ElementHandle> {
    match region {
        Some(region) => {
            let window = headless_window()?;
            ElementHandle::find_by_accessible_label(&*window, region)
                .find(|element| element.accessible_role() == Some(AccessibleRole::Region))
        }
        None => design_panel_handle(),
    }
}

/// Matches inside `scope` at the current scroll, with their panel-content centre and height.
fn scope_matches_at(
    scope: &ElementHandle,
    role: &str,
    label: Option<&str>,
    text: Option<&str>,
    scroll: f32,
) -> Result<Vec<(String, f32, f32)>, String> {
    let wanted_role = accessible_role(role)?;
    let mut matches = Vec::new();
    for element in scope
        .query_descendants()
        .match_accessible_role(wanted_role)
        .find_all()
    {
        let size = element.size();
        if size.width <= 0.0 || size.height <= 0.0 {
            continue;
        }
        if let Some(label) = label
            && element.accessible_label().map(|s| s.to_string()).as_deref() != Some(label)
        {
            continue;
        }
        if let Some(text) = text
            && !has_whole_text(&element, text)
        {
            continue;
        }
        let origin = element.absolute_position();
        let centre = origin.y - scroll + size.height / 2.0;
        matches.push((panel_match_key(&element, scroll), centre, size.height));
    }
    Ok(matches)
}

/// The Design panel Flickable's real minimum scroll (`viewport - content`, negative), or none.
fn design_scroll_end() -> Option<f32> {
    let window = headless_window()?;
    let flick = ElementHandle::find_by_element_id(&*window, "RightPanel::flick").next()?;
    let body = ElementHandle::find_by_element_id(&*window, "RightPanel::body").next()?;
    // `content-height: body.height` in panel-right.slint.
    Some(flick.size().height - body.size().height)
}

/// Scroll offsets from the top to the Flickable's content end, at most 3/4 viewport apart.
fn design_scan_offsets(content_end: f32, view_height: f32) -> Vec<f32> {
    let step = (view_height * 0.75).max(1.0);
    let end = if content_end.is_finite() {
        content_end.min(0.0)
    } else {
        0.0
    };
    let mut offsets = Vec::new();
    let mut offset = 0.0_f32;
    loop {
        offsets.push(offset);
        if offset <= end + 0.5 {
            break;
        }
        offset = (offset - step).max(end);
    }
    offsets
}

/// Collects every match in `scope` across the whole Design panel scroll, in document order.
fn collect_scope_matches(
    region: Option<&str>,
    role: &str,
    label: Option<&str>,
    text: Option<&str>,
) -> Result<Vec<(String, f32, f32)>, String> {
    let Some((_, _view_y, _, view_height)) = design_viewport() else {
        return Ok(Vec::new());
    };
    let window = window()?;
    let panels = window.global::<pairdraw_desktop::Panels>();
    panels.set_design_scroll(0.0);
    let Some(content_end) = design_scroll_end() else {
        return Ok(Vec::new());
    };
    let mut collected: Vec<(String, f32, f32)> = Vec::new();
    for offset in design_scan_offsets(content_end, view_height) {
        panels.set_design_scroll(offset);
        if let Some(scope) = target_scope(region) {
            for (key, centre, height) in scope_matches_at(&scope, role, label, text, offset)? {
                if !collected.iter().any(|(seen, _, _)| seen == &key) {
                    collected.push((key, centre, height));
                }
            }
        }
    }
    Ok(collected)
}

/// Find a click/scrub target the way Playwright's actionability does: the current scroll first,
/// then the Design panel scrolled from 0 to its content end; a target in the Design panel is
/// scrolled centred when its box is not fully inside the panel, and found again after scrolling.
fn locate_target(
    role: &str,
    label: Option<&str>,
    text: Option<&str>,
    nth: Option<u32>,
    region: Option<&str>,
) -> Result<ElementHandle, String> {
    let first_err = match find_click_target(role, label, text, nth, region) {
        Ok(element) if !in_design_panel(&element) => return Ok(element),
        Ok(element) if nth.is_none() => {
            let Some((_x, view_y, _width, view_height)) = design_viewport() else {
                return Ok(element);
            };
            let origin = element.absolute_position();
            let size = element.size();
            let window = window()?;
            let panels = window.global::<pairdraw_desktop::Panels>();
            let current = panels.get_design_scroll();
            let next = reveal_scroll(
                current,
                view_y,
                view_y + view_height,
                origin.y,
                origin.y + size.height,
            );
            if (next - current).abs() <= 0.5 {
                return Ok(element);
            }
            panels.set_design_scroll(next);
            return Ok(find_click_target(role, label, text, nth, region).unwrap_or(element));
        }
        Ok(_) => String::new(),
        Err(error) => error,
    };
    let window = window()?;
    let panels = window.global::<pairdraw_desktop::Panels>();
    let original_scroll = panels.get_design_scroll();
    let matches = collect_scope_matches(region, role, label, text)?;
    let index = nth.unwrap_or(0) as usize;
    let Some((key, content_centre, content_height)) = matches.get(index).cloned() else {
        panels.set_design_scroll(original_scroll);
        return Err(if first_err.is_empty() {
            format!("no element with role \"{role}\" at index {index}")
        } else {
            first_err
        });
    };
    let Some((_x, view_y, _width, view_height)) = design_viewport() else {
        panels.set_design_scroll(original_scroll);
        return Err(first_err);
    };
    let next = reveal_scroll(
        0.0,
        view_y,
        view_y + view_height,
        content_centre - content_height / 2.0,
        content_centre + content_height / 2.0,
    );
    panels.set_design_scroll(next);
    let element = target_scope(region).and_then(|scope| {
        scope
            .query_descendants()
            .match_accessible_role(accessible_role(role).ok()?)
            .find_all()
            .into_iter()
            .find(|el| {
                let size = el.size();
                size.width > 0.0 && size.height > 0.0 && panel_match_key(el, next) == key
            })
    });
    match element {
        Some(element) => Ok(element),
        None => {
            panels.set_design_scroll(original_scroll);
            Err(if first_err.is_empty() {
                format!("no element with role \"{role}\" at index {index}")
            } else {
                first_err
            })
        }
    }
}

fn find_click_target(
    role: &str,
    label: Option<&str>,
    text: Option<&str>,
    nth: Option<u32>,
    region: Option<&str>,
) -> Result<ElementHandle, String> {
    match (label, text) {
        (Some(label), None) => find_target(role, label, nth, region),
        (None, Some(text)) => find_target_by_text(role, text, nth, region),
        _ => Err("click needs label or text, not both".to_owned()),
    }
}

/// Press the middle of a control, move `dx` px in one move, release (Playwright mouse scrub).
fn scrub_with(
    start: LogicalPosition,
    dx: i64,
    mut send: impl FnMut(WindowEvent) -> Result<(), String>,
) -> Result<(), String> {
    let button = PointerEventButton::Left;
    let end = LogicalPosition::new(start.x + dx as f32, start.y);
    send(WindowEvent::PointerMoved { position: start })?;
    send(WindowEvent::PointerPressed {
        position: start,
        button,
    })?;
    send(WindowEvent::PointerMoved { position: end })?;
    send(WindowEvent::PointerReleased {
        position: end,
        button,
    })
}

fn run_scrub(role: &str, label: &str, nth: Option<u32>, dx: i64) -> Result<(), String> {
    let element = locate_target(role, Some(label), None, nth, None)
        .map_err(|_| format!("scrub: {role} \"{label}\" is not visible"))?;
    let center = center_of(&element);
    let start = LogicalPosition::new(center.x.round(), center.y.round());
    scrub_with(start, dx, dispatch)
}

fn run_click(
    role: &str,
    label: Option<&str>,
    text: Option<&str>,
    nth: Option<u32>,
    region: Option<&str>,
    double: bool,
) -> Result<(), String> {
    let element =
        locate_target(role, label, text, nth, region).map_err(|e| format!("click: {e}"))?;
    click_at(center_of(&element), double)
}

/// `from.dragTo(to, { targetPosition })`: press on the source's centre, move onto the target
/// point, release there.
fn run_drag(from: &ClickTarget, to: &ClickTarget, at: Option<[f64; 2]>) -> Result<(), String> {
    let source = find_target(&from.role, &from.label, from.nth, None)
        .map_err(|error| format!("drag from: {error}"))?;
    let target = find_target(&to.role, &to.label, to.nth, None)
        .map_err(|error| format!("drag to: {error}"))?;
    let start = center_of(&source);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "window logical pixels are f32"
    )]
    let end = match at {
        Some([x, y]) => {
            let origin = target.absolute_position();
            LogicalPosition::new(origin.x + x as f32, origin.y + y as f32)
        }
        None => center_of(&target),
    };
    let button = PointerEventButton::Left;
    dispatch(WindowEvent::PointerMoved { position: start })?;
    dispatch(WindowEvent::PointerPressed {
        position: start,
        button,
    })?;
    dispatch(WindowEvent::PointerMoved { position: end })?;
    dispatch(WindowEvent::PointerMoved { position: end })?;
    dispatch(WindowEvent::PointerReleased {
        position: end,
        button,
    })
}

fn find_field_control(
    window: &pairdraw_desktop::MainWindow,
    region: &str,
    label: &str,
) -> Result<ElementHandle, String> {
    let region_element = ElementHandle::find_by_accessible_label(window, region)
        .find(|element| element.accessible_role() == Some(AccessibleRole::Region))
        .ok_or_else(|| format!("field: no region with accessible label \"{region}\""))?;
    region_element
        .query_descendants()
        .match_accessible_label(label)
        .find_all()
        .into_iter()
        .find(|element| {
            let size = element.size();
            size.width > 0.0
                && size.height > 0.0
                && matches!(
                    element.accessible_role(),
                    Some(
                        AccessibleRole::Spinbox
                            | AccessibleRole::TextInput
                            | AccessibleRole::Combobox
                    )
                )
        })
        .ok_or_else(|| format!("field: no element labeled \"{label}\" inside region \"{region}\""))
}

/// `runField`: a text input is filled and confirmed; a composite number field (role spinbutton)
/// is clicked, its text selected and typed over, then confirmed with Enter.
fn run_field(region: &str, label: &str, value: String) -> Result<(), String> {
    let window = window()?;
    let panels = window.global::<pairdraw_desktop::Panels>();
    let control = match find_field_control(&window, region, label) {
        Ok(el)
            if {
                let cy = center_of(&el).y;
                (150.0..=760.0).contains(&cy)
            } =>
        {
            el
        }
        first => {
            // Match Playwright's scroll-into-view inside the scrollable Design panel.
            let mut found = None;
            for offset in [
                0.0_f32, -120.0, -240.0, -360.0, -480.0, -600.0, -720.0, -840.0,
            ] {
                panels.set_design_scroll(offset);
                if let Ok(el) = find_field_control(&window, region, label) {
                    let cy = center_of(&el).y;
                    if (150.0..=760.0).contains(&cy) {
                        found = Some(el);
                        break;
                    }
                    if found.is_none() {
                        found = Some(el);
                    }
                }
            }
            match found {
                Some(el) => el,
                None => first?,
            }
        }
    };
    if control.accessible_role() == Some(AccessibleRole::TextInput) {
        control.set_accessible_value(value);
        return press_char('\n');
    }
    click_at(center_of(&control), false)?;
    run_key("secondary-a")?;
    run_type(&value)?;
    press_char('\n')
}

fn run_save(
    out_dir: &Path,
    as_name: &str,
    written: &mut Vec<String>,
    saved_snapshots: &mut std::collections::HashMap<String, Vec<u8>>,
) -> Result<(), String> {
    let extension = Path::new(as_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "fig" | "pen") {
        return Err(format!("save: unsupported file extension \".{extension}\""));
    }
    let files_dir = out_dir.join("files");
    fs::create_dir_all(&files_dir)
        .map_err(|error| format!("create {}: {error}", files_dir.display()))?;
    let path = files_dir.join(as_name);
    let path_str = path.to_string_lossy().into_owned();
    let app = headless_app().ok_or_else(|| "no headless document is open".to_owned())?;
    app.borrow_mut().save_to(&path_str)?;
    if let Ok(bytes) = fs::read(&path) {
        saved_snapshots.insert(as_name.to_owned(), bytes);
    }
    if let Some(shell) = headless_shell() {
        shell.borrow_mut().refresh_workspace();
    }
    if !written.iter().any(|name| name == as_name) {
        written.push(as_name.to_owned());
    }
    Ok(())
}

/// `chrome: false` boots the TS app with `no-chrome`: no floating chrome over the canvas, so
/// the shared visible-canvas insets are zero; `chrome: true` shows the side panels and chrome.
fn apply_flow_chrome(flow: &Flow) {
    if let Some(shell) = headless_shell() {
        pairdraw_desktop::shell::commands::set_chrome_shown(&shell.borrow(), flow.chrome);
    }
    if let Some(window) = headless_window() {
        window
            .global::<pairdraw_desktop::Panels>()
            .set_open(flow.chrome);
        window
            .global::<pairdraw_desktop::Frame>()
            .set_right_open(flow.chrome);
        window
            .global::<pairdraw_desktop::UI5>()
            .set_ui_hidden(!flow.chrome);
        if flow.chrome {
            window.set_show_actions(true);
        }
    }
    if let Some(shell) = headless_shell() {
        shell.borrow_mut().use_web_frame();
    }
    // A new window tells `Frame` its size from a change handler, which runs with the first frame:
    // until then it counts as narrow and shows no panels, so a first click would miss them.
    mock_elapsed_time(Duration::from_millis(16));
}

fn run_reopen(flow: &Flow, out_dir: &Path, name: &str) -> Result<(), String> {
    let path = out_dir.join("files").join(name);
    // The TS side opens the file in a new tab of the same browser context, so its storage (the
    // local library catalog, preferences) carries over; the fresh headless session gets a copy.
    let storage = carried_storage();
    pairdraw_desktop::open_headless_session(
        Some(&path.to_string_lossy()),
        window_size(flow).0,
        window_size(flow).1,
        ui_theme::theme::AppTheme::Dark,
        storage,
    )?;
    apply_flow_chrome(flow);
    set_initial_view(flow);
    Ok(())
}

/// A memory copy of the current headless session's storage, or empty storage without one.
fn carried_storage() -> pairdraw_desktop::storage::LocalStorage {
    let mut carried = pairdraw_desktop::storage::LocalStorage::memory();
    if let Some(shell) = headless_shell() {
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        for key in workspace.storage.keys() {
            if let Some(value) = workspace.storage.get(&key) {
                carried.set(&key, &value);
            }
        }
    }
    carried
}

fn run_outside(
    out_dir: &Path,
    file: &str,
    from: &str,
    saved_snapshots: &std::collections::HashMap<String, Vec<u8>>,
) -> Result<(), String> {
    let files_dir = out_dir.join("files");
    let target = files_dir.join(file);
    let bytes = match saved_snapshots.get(from) {
        Some(bytes) => bytes.clone(),
        None => {
            let source = files_dir.join(from);
            fs::read(&source)
                .map_err(|error| format!("outside read {}: {error}", source.display()))?
        }
    };
    fs::write(&target, &bytes)
        .map_err(|error| format!("outside write {}: {error}", target.display()))?;
    let shell = headless_shell().ok_or_else(|| "no headless document is open".to_owned())?;
    let tab_id = shell
        .borrow()
        .workspace
        .borrow()
        .registry
        .active_tab_id()
        .to_owned();
    shell.borrow_mut().check_outside_change(&tab_id, true);
    Ok(())
}

fn render_canvas_png(scale: f64) -> Result<Vec<u8>, String> {
    let app = headless_app().ok_or_else(|| "no headless document is open".to_owned())?;
    let mut app = app.borrow_mut();
    let base = app.viewport;
    let scaled = Viewport {
        pan_x: base.pan_x * scale,
        pan_y: base.pan_y * scale,
        zoom: base.zoom * scale,
        width: base.width * scale,
        height: base.height * scale,
    };
    let App {
        document,
        render,
        page_id,
        ..
    } = &mut *app;
    render.raster_viewport_png(document.graph_mut(), page_id, &scaled)
}

/// `tree --json` and `node --json` for every tree id, through the same `core_editor::e11::rpc`
/// commands the Rust CLI runs (`rust/app/src/rpc.rs`), plus the live editor selection.
/// The layer's style runs as the TS dump writes them, or `None` without any.
fn style_runs_json(
    graph: &scene_graph::scene::Graph,
    id: &JsString,
) -> Result<Option<Json>, String> {
    use scene_graph::types::{NodeField, NodePatch, Slot, encode_node_patch};
    let Some(runs) = graph
        .node(id)
        .and_then(|node| node.style_runs.value())
        .filter(|runs| !runs.is_empty())
    else {
        return Ok(None);
    };
    let text = encode_node_patch(&NodePatch(vec![NodeField::Styleruns(Slot::Value(
        runs.clone(),
    ))]));
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("style runs of {id:?}: {error}"))?;
    fn convert(value: &serde_json::Value) -> Json {
        match value {
            serde_json::Value::Null => Json::Null,
            serde_json::Value::Bool(flag) => Json::Bool(*flag),
            serde_json::Value::Number(number) => number.as_f64().map_or(Json::Null, Json::Num),
            serde_json::Value::String(text) => Json::Str(text.clone()),
            serde_json::Value::Array(items) => Json::Arr(items.iter().map(convert).collect()),
            serde_json::Value::Object(map) => Json::Obj(
                map.iter()
                    .map(|(key, item)| (key.clone(), convert(item)))
                    .collect(),
            ),
        }
    }
    Ok(value.get("styleRuns").map(convert))
}

fn serde_to_json(value: &serde_json::Value) -> Json {
    match value {
        serde_json::Value::Null => Json::Null,
        serde_json::Value::Bool(flag) => Json::Bool(*flag),
        serde_json::Value::Number(number) => number.as_f64().map_or(Json::Null, Json::Num),
        serde_json::Value::String(text) => Json::Str(text.clone()),
        serde_json::Value::Array(items) => Json::Arr(items.iter().map(serde_to_json).collect()),
        serde_json::Value::Object(map) => Json::Obj(
            map.iter()
                .map(|(key, item)| (key.clone(), serde_to_json(item)))
                .collect(),
        ),
    }
}

fn strip_ids_serde(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(strip_ids_serde).collect())
        }
        serde_json::Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if k == "id" {
                    continue;
                }
                out.insert(k.clone(), strip_ids_serde(v));
            }
            serde_json::Value::Object(out)
        }
        other => other.clone(),
    }
}

fn variable_modes_json(graph: &scene_graph::scene::Graph, id: &JsString) -> Option<Json> {
    let modes = graph.node(id)?.variable_modes.value()?;
    if modes.0.is_empty() {
        return None;
    }
    let collections = graph.vars().collections();
    let mut entries = Vec::with_capacity(modes.0.len());
    for (col_id, mode_id) in &modes.0 {
        let col = collections.get(col_id);
        let col_name = col
            .map(|c| String::from_utf16_lossy(&c.name.0))
            .unwrap_or_else(|| String::from_utf16_lossy(&col_id.0));
        let mode_name = col
            .and_then(|c| c.modes.iter().find(|m| m.mode_id == *mode_id))
            .map(|m| String::from_utf16_lossy(&m.name.0))
            .unwrap_or_else(|| String::from_utf16_lossy(&mode_id.0));
        entries.push((col_name, Json::Str(mode_name)));
    }
    Some(Json::Obj(entries))
}

fn prototype_reactions_json(graph: &scene_graph::scene::Graph, id: &JsString) -> Option<Json> {
    use scene_graph::types::{NodeField, NodePatch, Slot, encode_node_patch};
    let reactions = graph.node(id)?.prototype_reactions.value()?;
    if reactions.is_empty() {
        return None;
    }
    let encoded = encode_node_patch(&NodePatch(vec![NodeField::Prototypereactions(
        Slot::Value(reactions.clone()),
    )]));
    let value: serde_json::Value = serde_json::from_str(&encoded).ok()?;
    let stripped = strip_ids_serde(value.get("prototypeReactions")?);
    Some(serde_to_json(&stripped))
}

pub fn document_snapshot(app: &App) -> Result<RawDocument, String> {
    let graph = app.document.graph();
    // The page in front, as the TS dump asks for `page_id: store.state.currentPageId`.
    let mut tree_args = Args::default();
    tree_args
        .text
        .push(("page_id", app.editor.state.current_page_id.clone()));
    let tree = rpc::execute(graph, "tree", &tree_args)?;
    let page = json_from_v(&tree.get("page"));
    let mut ids = Vec::new();
    let tree_json = json_from_v(&tree.get("children"));
    let walk_ids = |value: &Json, ids: &mut Vec<String>| {
        fn walk(entries: &[Json], ids: &mut Vec<String>) {
            for entry in entries {
                if let Some(id) = entry.get("id").and_then(Json::as_str) {
                    ids.push(id.to_owned());
                }
                if let Some(children) = entry.get("children").and_then(Json::as_array) {
                    walk(children, ids);
                }
            }
        }
        if let Some(entries) = value.as_array() {
            walk(entries, ids);
        }
    };
    walk_ids(&tree_json, &mut ids);
    let mut nodes = Vec::with_capacity(ids.len());
    for id in ids {
        let mut args = Args::default();
        args.text
            .push(("id", JsString(id.encode_utf16().collect())));
        let id_units = args.text[0].1.clone();
        let value = rpc::execute(graph, "node", &args)?;
        let mut json = json_from_v(&value);
        if let Some(error) = json.get("error").and_then(Json::as_str) {
            return Err(format!("node {id}: {error}"));
        }
        // `node --json` omits character style runs; the TS flow dump adds them when there are
        // any (`rust/parity/flows/ts/interpreter.ts`), for range edits.
        if let (Some(runs), Json::Obj(entries)) = (style_runs_json(graph, &id_units)?, &mut json) {
            entries.push(("styleRuns".to_owned(), runs));
        }
        if let (Some(modes), Json::Obj(entries)) =
            (variable_modes_json(graph, &id_units), &mut json)
        {
            entries.push(("variableModes".to_owned(), modes));
        }
        if let (Some(reactions), Json::Obj(entries)) =
            (prototype_reactions_json(graph, &id_units), &mut json)
        {
            entries.push(("prototypeReactions".to_owned(), reactions));
        }
        nodes.push(json);
    }
    let selection = app
        .editor
        .state
        .selected_ids
        .iter()
        .map(|id| String::from_utf16_lossy(&id.0))
        .collect();
    let comments: Vec<Json> = pairdraw_desktop::shell::comments_for_dump(graph)
        .iter()
        .map(serde_to_json)
        .collect();
    Ok(RawDocument {
        page,
        tree: tree_json,
        nodes,
        selection,
        comments,
    })
}

/// Parses a `Step::Key` spelling (exposed for tests of the interpreter's own contracts).
pub fn parse_key_spelling(spelling: &str) -> Result<KeyChord, String> {
    KeyChord::parse(spelling)
}

/// The scene-to-screen mapping the pointer steps use (exposed for tests).
pub fn map_scene_point(viewport: &Viewport, point: [f64; 2]) -> LogicalPosition {
    let (x, y) = viewport.canvas_to_screen(point[0], point[1]);
    LogicalPosition::new(x.round() as f32, y.round() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use crate::flow::Flow;

    /// Slint's testing platform is installed per process on one thread; run every headless test
    /// body on that one worker thread so cargo's parallel test threads never race it.
    fn on_slint_thread(job: impl FnOnce() + Send + 'static) {
        use std::sync::{LazyLock, mpsc};

        type Payload = Box<dyn std::any::Any + Send>;

        static WORKER: LazyLock<mpsc::Sender<Box<dyn FnOnce() + Send>>> = LazyLock::new(|| {
            let (tx, rx) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
            std::thread::Builder::new()
                .name("slint-headless-tests".into())
                .spawn(move || {
                    while let Ok(job) = rx.recv() {
                        job();
                    }
                })
                .expect("spawn the Slint headless test thread");
            tx
        });
        let (done_tx, done_rx) = mpsc::channel::<Result<(), Payload>>();
        let queued = Box::new(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            let _ = done_tx.send(result);
        });
        WORKER.send(queued).expect("queue headless job");
        if let Err(payload) = done_rx.recv().expect("headless job finished") {
            std::panic::resume_unwind(payload);
        }
    }

    fn fixture_flow(fixture: &str) -> Flow {
        Flow::parse_yaml_text(
            &format!("id: core/x\nfixture: {fixture}\nsteps:\n  - expect: doc\n"),
            "<test>",
        )
        .expect("flow")
    }

    #[test]
    fn scene_points_map_through_the_viewport() {
        let mut viewport = Viewport::new(800.0, 600.0);
        viewport.pan_x = 10.4;
        viewport.pan_y = -20.0;
        viewport.zoom = 2.0;
        let position = map_scene_point(&viewport, [100.0, 50.0]);
        assert_eq!(position.x, 210.0);
        assert_eq!(position.y, 80.0);
    }

    fn opens_an_empty_document_and_writes_a_canonical_dump() {
        let flows_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let out_dir =
            std::env::temp_dir().join(format!("pairdraw-flows-rs-empty-{}", std::process::id()));
        let flow = fixture_flow("empty");
        let summary = run_flow(&flow, &flows_root, &out_dir).expect("run empty flow");
        assert_eq!(summary.docs, 1);
        let text = fs::read_to_string(out_dir.join("doc-1.json")).expect("doc");
        let value: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!(value["page"]["name"], "Page 1");
        assert_eq!(value["tree"].as_array().map(Vec::len), Some(0));
        assert_eq!(value["nodes"].as_array().map(Vec::len), Some(0));
        assert_eq!(value["selection"].as_array().map(Vec::len), Some(0));
        assert!(text.ends_with("}\n"));
        let _ = fs::remove_dir_all(&out_dir);
    }

    fn renders_the_viewport_at_the_flow_scale() {
        let flows_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let out_dir =
            std::env::temp_dir().join(format!("pairdraw-flows-rs-canvas-{}", std::process::id()));
        let flow = Flow::parse_yaml_text(
            "id: core/x\nviewport: { width: 200, height: 120, scale: 2 }\nsteps:\n  - expect: canvas\n",
            "<test>",
        )
        .expect("flow");
        run_flow(&flow, &flows_root, &out_dir).expect("run canvas flow");
        let png = fs::read(out_dir.join("canvas-1.png")).expect("canvas");
        let (_, image) = core_export::decode_raster(&png).expect("decode");
        // The 120px window keeps 76px of canvas under the 44px top bar.
        assert_eq!((image.width, image.height), (400, 152));
        let _ = fs::remove_dir_all(&out_dir);
    }

    #[test]
    fn dispatch_helpers_keep_slint_key_codes() {
        assert_eq!(parse_key_spelling("secondary-z").expect("chord").key(), 'z');
    }

    #[test]
    fn scrub_sends_press_move_release_at_the_right_points() {
        let mut events = Vec::new();
        let start = LogicalPosition::new(100.0, 50.0);
        scrub_with(start, 24, |event| {
            events.push(event);
            Ok(())
        })
        .expect("scrub events");
        assert_eq!(events.len(), 4);
        let position = |event: &WindowEvent| match event {
            WindowEvent::PointerMoved { position }
            | WindowEvent::PointerPressed { position, .. }
            | WindowEvent::PointerReleased { position, .. } => (position.x, position.y),
            other => panic!("unexpected scrub event: {other:?}"),
        };
        assert_eq!(position(&events[0]), (100.0, 50.0));
        assert!(matches!(
            &events[1],
            WindowEvent::PointerPressed {
                position,
                button: PointerEventButton::Left,
            } if position.x == 100.0 && position.y == 50.0
        ));
        assert_eq!(position(&events[2]), (124.0, 50.0));
        assert!(matches!(
            &events[3],
            WindowEvent::PointerReleased {
                position,
                button: PointerEventButton::Left,
            } if position.x == 124.0 && position.y == 50.0
        ));
    }

    #[test]
    fn reveal_scroll_centres_a_partly_visible_element() {
        // Fully visible: no scroll.
        assert_eq!(reveal_scroll(-100.0, 150.0, 760.0, 300.0, 340.0), -100.0);
        // Clipped by 9 px at the bottom: centred in the viewport (455 - 739.5 = -284.5).
        let offset = reveal_scroll(0.0, 150.0, 760.0, 710.0, 769.0);
        assert!((offset - (-284.5)).abs() < 1e-3, "{offset}");
        assert!(710.0 + offset >= 150.0 && 769.0 + offset <= 760.0);
        // Clipped at the top: content moves back down.
        let offset = reveal_scroll(-200.0, 150.0, 760.0, 100.0, 180.0);
        assert!((offset - 115.0).abs() < 1e-3, "{offset}");
    }

    #[test]
    fn scroll_offsets_reach_the_content_end_past_128_steps() {
        let long = design_scan_offsets(-13_000.0, 100.0);
        assert!(long.len() > 128, "{}", long.len());
        assert_eq!(long.first().copied(), Some(0.0));
        assert_eq!(long.last().copied(), Some(-13_000.0));
        assert!(
            long.windows(2)
                .all(|pair| pair[0] > pair[1] && pair[0] - pair[1] <= 75.0 + 1e-3)
        );
        // Controls across a viewport-tall empty gap are still reached.
        let controls = [0.0_f32, -3_000.0, -6_000.0, -13_000.0];
        let reached: Vec<f32> = controls
            .into_iter()
            .filter(|control| long.iter().any(|offset| (control - offset).abs() < 0.5))
            .collect();
        assert_eq!(reached, controls);
        // A page shorter than the viewport only has the top offset.
        assert_eq!(design_scan_offsets(20.0, 100.0), vec![0.0]);
    }

    #[test]
    fn unsupported_ui_steps_fail_with_their_reason() {
        on_slint_thread(|| {
            let flows_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
            let out_dir = std::env::temp_dir()
                .join(format!("pairdraw-flows-rs-steps-{}", std::process::id()));
            let flow = Flow::parse_yaml_text(
                "id: core/x\nsteps:\n  - key: a\n  - command: align-left\n",
                "<test>",
            )
            .expect("flow");
            let error = run_flow(&flow, &flows_root, &out_dir).expect_err("command is unsupported");
            assert_eq!(error.step_index, 2);
            assert!(error.message.contains("slice U2"), "{}", error.message);
            let _ = fs::remove_dir_all(&out_dir);
        });
    }

    fn opens_a_fixture_and_dumps_its_nodes() {
        let flows_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let out_dir =
            std::env::temp_dir().join(format!("pairdraw-flows-rs-fixture-{}", std::process::id()));
        let flow = fixture_flow("figp2-decoration.pen");
        run_flow(&flow, &flows_root, &out_dir).expect("run fixture flow");
        let text = fs::read_to_string(out_dir.join("doc-1.json")).expect("doc");
        let value: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!(value["nodes"].as_array().map(Vec::len), Some(3));
        assert_eq!(value["tree"][0]["type"], "FRAME");
        let _ = fs::remove_dir_all(&out_dir);
    }

    /// Slint's testing platform is one per process on one test thread: every headless run shares
    /// this single test.
    #[test]
    fn headless_flows() {
        on_slint_thread(|| {
            opens_an_empty_document_and_writes_a_canonical_dump();
            renders_the_viewport_at_the_flow_scale();
            opens_a_fixture_and_dumps_its_nodes();
        });
    }
}
