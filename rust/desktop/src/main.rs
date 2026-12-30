//! `pairdraw-desktop`: the native app's Slint window over `rust/renderer` (slice U0).
//!
//! `PAIRDRAW_DESKTOP_CHECK=<dir>` runs the window check: it draws a number of frames into the
//! wgpu texture, reads texels back, compares them with the CPU raster, saves Slint's window
//! snapshot, prints the frame times and quits. `--headless-raster <out.png>` runs the same app
//! on Slint's testing backend and writes the canvas's CPU raster.

// A program of the console would open one beside its window.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod ctx_shots;
mod file_drag;
mod home_shots;
mod icon_shots;
mod icon_stub;
mod paint_shots;
mod proto_shots;
mod settings_shots;
mod u11_shots;
mod u12_shots;
mod u14_scene;
mod u14_shots;
mod u17_scene;
mod u17_shots;
mod u18a_shots;
mod u18b_shots;
mod ui5_shots;
mod variables_shots;
mod win_shots;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use i_slint_backend_testing::ElementQuery;
use pairdraw_desktop::memory;
use pairdraw_desktop::render::GpuCanvas;
use pairdraw_desktop::services::AppStores;
use pairdraw_desktop::shell::windows::{self, EditorWindow};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::workspace::Workspace;
use pairdraw_desktop::{App, MainWindow, shell};
use slint::ComponentHandle as _;
use slint::wgpu_30::wgpu;
use slint::winit_030::{EventResult, WinitWindowAccessor as _, winit};
use ui_theme::accent::DEFAULT_ACCENT;
use ui_theme::theme::AppTheme;

/// Rust's own memory. The system's allocator keeps most of what opening a large file needed for
/// a moment, and takes longer (ADR-075).
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

struct Shared {
    workspace: Rc<RefCell<Workspace>>,
    gpu: Option<GpuCanvas>,
    device: Option<wgpu::Device>,
    queue: Option<wgpu::Queue>,
    dpr: f64,
    frames: usize,
    times: Vec<f64>,
    passed: bool,
    failed: Option<String>,
    check_dir: Option<std::path::PathBuf>,
    resize_from: Option<(u32, u32)>,
    idle_ticks: u8,
    idle_draws: Option<usize>,
    /// The draws of the check's drag phase (a press, moves and a release on the canvas).
    drag_draws: Option<usize>,
    /// When a picture of the window last showed a change of the canvas.
    shown_at: Option<Instant>,
    /// The check's burst: the draws and the pictures of the window before it.
    burst_from: Option<(usize, usize)>,
    /// The pictures of the window so far, and for how many ticks of the check there was no other.
    quiet: (usize, usize),
    /// The pictures since the burst, at each tick after it.
    burst_pictures: Vec<usize>,
    /// Per drawn frame of the check, in ms: input handling before it, overlay state, page draw,
    /// overlay draw, Skia flush.
    spans: Vec<[f64; 5]>,
    input_ms: f64,
    screen_ms: f64,
    /// The check's scale change has run, and its texture/viewport/dpr assertions held.
    scale_checked: bool,
    scale_ok: bool,
    /// Per frame of the check's panel phases, in ms: the panel input (field name, input ms,
    /// canvas draw ms) across several Design panel fields, and the hue slider steps.
    typing_times: Vec<(&'static str, f64, f64)>,
    slider_times: Vec<(f64, f64)>,
}

/// Changes of the canvas closer together than this belong to one movement of the hand.
const ONE_AFTER_ANOTHER: Duration = Duration::from_millis(100);

/// The app changed: the canvas is drawn with the window's next picture (`BeforeRendering`), once however much input
/// comes before it. Drawing at every input would show nothing while input comes faster than the canvas draws.
fn ask_for_picture(shared: &RefCell<Shared>, ui: &MainWindow) {
    let state = shared.borrow();
    if state
        .front()
        .is_some_and(|app| app.try_borrow().is_ok_and(|app| app.dirty))
    {
        ui.window().request_redraw();
    }
}

impl Shared {
    /// The editor of the tab in front; Home and New file have none.
    fn front(&self) -> Option<Rc<RefCell<App>>> {
        self.workspace.borrow().active_app()
    }

    /// The canvas could not start or draw: the window says so and offers another attempt.
    fn fail(&mut self, ui: &MainWindow, error: String) {
        eprintln!("[Canvas] {error}");
        self.failed = Some(error);
        pairdraw_desktop::shell::states::show_canvas_failure(ui, true);
    }

    /// "Try again": the drawing surface is made anew.
    fn retry_canvas(&mut self, ui: &MainWindow) {
        self.failed = None;
        self.gpu = None;
        if self.device.is_none() {
            self.fail(ui, "no graphics device".to_owned());
            return;
        }
        self.resize_gpu(ui);
        self.redraw(ui);
        if self.failed.is_none() {
            pairdraw_desktop::shell::states::show_canvas_failure(ui, false);
        }
    }

    /// Draws the canvas and asks for a picture of the window that shows it.
    fn redraw(&mut self, ui: &MainWindow) {
        if self.draw(ui) {
            ui.window().request_redraw();
        }
    }

    /// Draws the canvas into the texture if the app changed since the last draw; no per-frame
    /// redraw when idle. Returns whether it drew: a picture of the window begun before then lacks it.
    fn draw(&mut self, ui: &MainWindow) -> bool {
        let dpr = self.dpr;
        // In the middle of a change, which asks for a picture itself once it is done.
        if self.workspace.try_borrow().is_err() {
            return false;
        }
        let Some(front) = self.front() else {
            return false;
        };
        if self.gpu.is_none() && self.failed.is_none() {
            self.resize_gpu(ui);
        }
        let Some(gpu) = self.gpu.as_mut() else {
            return false;
        };
        let Ok(mut app) = front.try_borrow_mut() else {
            return false;
        };
        if !app.dirty {
            return false;
        }
        let start = Instant::now();
        let result = if app.visible_pane_count() > 1 {
            self.screen_ms = 0.0;
            gpu.render_panes(&mut app, dpr)
        } else {
            let (width, height) = gpu.size();
            let screen = app.screen_state(dpr, width, height);
            let pane = app.active_pane_id().to_owned();
            self.screen_ms = start.elapsed().as_secs_f64() * 1000.0;
            let App {
                document,
                render,
                page_id,
                viewport,
                play,
                replay,
                ..
            } = &mut *app;
            let screen = replay.is_none().then_some(&screen);
            let (graph, render) = match replay {
                Some(replay) => replay.picture(),
                None => (document.graph(), render),
            };
            gpu.render(
                render,
                graph,
                page_id,
                viewport,
                dpr,
                pairdraw_desktop::render::Over {
                    pane: &pane,
                    overlays: screen,
                    play: play.as_deref(),
                },
            )
        };
        match result {
            Ok(()) => {
                let elapsed = start.elapsed().as_secs_f64() * 1000.0;
                app.dirty = false;
                drop(app);
                if self.check_dir.is_some() {
                    self.times.push(elapsed);
                    let [draw, overlays, flush] = gpu.spans;
                    self.spans
                        .push([self.input_ms, self.screen_ms, draw, overlays, flush]);
                }
                true
            }
            Err(error) => {
                drop(app);
                self.fail(ui, error);
                false
            }
        }
    }

    /// A display's backing scale changed (moving between monitors): the logical size stays and
    /// the texture becomes that logical size at the new scale, drawn at the new dpr. The winit
    /// event filter runs before Slint's window item takes the new scale (and the `Resized` that
    /// follows keeps the logical size, so `on_resized` does not fire), so the texture size is
    /// derived from the viewport's logical size instead of the window's stale physical size.
    fn apply_scale(&mut self, ui: &MainWindow, scale: f64) {
        if !scale.is_finite() || scale <= 0.0 || self.dpr == scale || self.dpr <= 0.0 {
            return;
        }
        let (logical_width, logical_height) = self.workspace.borrow().canvas_size;
        let wanted = (
            (logical_width * scale).round().max(1.0) as u32,
            (logical_height * scale).round().max(1.0) as u32,
        );
        self.dpr = scale;
        if let Some(app) = self.front() {
            app.borrow_mut().set_size(logical_width, logical_height);
        }
        self.resize_gpu_at(ui, wanted);
        self.redraw(ui);
    }

    /// The canvas region's size in physical pixels (the top bar sits above it).
    fn canvas_physical(&self, ui: &MainWindow) -> (u32, u32) {
        let scale = f64::from(ui.window().scale_factor());
        (
            (f64::from(ui.get_canvas_width()) * scale).round().max(1.0) as u32,
            (f64::from(ui.get_canvas_height()) * scale).round().max(1.0) as u32,
        )
    }

    fn resize_gpu(&mut self, ui: &MainWindow) {
        let size = self.canvas_physical(ui);
        self.resize_gpu_at(ui, size);
    }

    /// Makes the texture for a canvas of this size, once a document is in front: Home covers the canvas, and Skia's
    /// context and the texture are most of what an app that only shows Home would hold for it.
    fn resize_gpu_at(&mut self, ui: &MainWindow, (width, height): (u32, u32)) {
        if self.front().is_none() {
            self.gpu = None;
            ui.set_canvas(slint::Image::default());
            return;
        }
        if let (Some(device), Some(queue)) = (self.device.as_ref(), self.queue.as_ref()) {
            let width = width.max(1);
            let height = height.max(1);
            let needs = self
                .gpu
                .as_ref()
                .is_none_or(|gpu| gpu.size() != (width, height));
            if !needs {
                return;
            }
            match GpuCanvas::new(device.clone(), queue.clone(), width, height) {
                Ok(gpu) => match gpu.image() {
                    Ok(image) => {
                        self.gpu = Some(gpu);
                        if let Some(app) = self.front() {
                            app.borrow_mut().dirty = true;
                        }
                        ui.set_canvas(image);
                    }
                    Err(error) => self.fail(ui, error),
                },
                Err(error) => self.fail(ui, error),
            }
        }
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn save_window_snapshot(ui: &MainWindow, dir: &std::path::Path) -> Result<String, String> {
    let shot = ui
        .window()
        .take_snapshot()
        .map_err(|error| format!("snapshot unavailable: {error}"))?;
    let info = skia_safe::ImageInfo::new(
        (shot.width() as i32, shot.height() as i32),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Unpremul,
        None,
    );
    let data = skia_safe::Data::new_copy(shot.as_bytes());
    let row_bytes = shot.width() as usize * 4;
    let image = skia_safe::images::raster_from_data(&info, data, row_bytes)
        .ok_or_else(|| "snapshot: Skia image creation failed".to_owned())?;
    let png = image
        .encode(None, skia_safe::EncodedImageFormat::PNG, None)
        .ok_or_else(|| "snapshot: PNG encoding failed".to_owned())?;
    let path = dir.join("window.png");
    std::fs::write(&path, png.as_bytes()).map_err(|error| format!("write window.png: {error}"))?;
    Ok(format!(
        "snapshot {}x{} -> {}",
        shot.width(),
        shot.height(),
        path.display()
    ))
}

fn canvas_pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * width + x) * 4) as usize;
    [
        rgba[index],
        rgba[index + 1],
        rgba[index + 2],
        rgba[index + 3],
    ]
}

struct Options {
    /// The documents to open: file managers hand over everything that is picked.
    files: Vec<String>,
    headless_raster: Option<String>,
    size: (f64, f64),
    export_region: bool,
    zoom_to_100: bool,
    compare: Option<(String, String)>,
    /// `--theme`; without it the stored theme (`pairdraw:theme`) applies.
    theme: Option<AppTheme>,
    /// `--shot <out.png> <state>`: a headless window snapshot at 2x of the shell in `state`
    /// (`topbar`, `palette`, `palette-search`, `toast`).
    shot: Option<(String, String)>,
    /// `--locale`: the language a shot changes to before it opens its state.
    locale: Option<String>,
    /// `--texts`: a shot prints the texts of the window, one a line.
    texts: bool,
}

impl Options {
    /// The one document of a run without a window.
    fn file(&self) -> Option<&str> {
        self.files.first().map(String::as_str)
    }
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        files: Vec::new(),
        headless_raster: None,
        size: (1100.0, 700.0),
        export_region: false,
        zoom_to_100: false,
        compare: None,
        theme: None,
        shot: None,
        locale: None,
        texts: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--compare" => {
                let a = args
                    .next()
                    .ok_or_else(|| "--compare needs two PNG paths".to_owned())?;
                let b = args
                    .next()
                    .ok_or_else(|| "--compare needs two PNG paths".to_owned())?;
                options.compare = Some((a, b));
            }
            "--headless-raster" => {
                let out = args
                    .next()
                    .ok_or_else(|| "--headless-raster needs an output path".to_owned())?;
                options.headless_raster = Some(out);
            }
            "--size" => {
                let value = args.next().ok_or_else(|| "--size needs WxH".to_owned())?;
                let (w, h) = value
                    .split_once('x')
                    .ok_or_else(|| format!("--size expects WxH, got {value:?}"))?;
                let width: f64 = w
                    .parse()
                    .map_err(|_| format!("invalid width in --size {value:?}"))?;
                let height: f64 = h
                    .parse()
                    .map_err(|_| format!("invalid height in --size {value:?}"))?;
                options.size = (width, height);
            }
            "--theme" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--theme needs a name".to_owned())?;
                options.theme = Some(
                    AppTheme::from_name(&value)
                        .ok_or_else(|| format!("unknown theme {value:?}"))?,
                );
            }
            "--shot" => {
                let out = args
                    .next()
                    .ok_or_else(|| "--shot needs an output path".to_owned())?;
                let state = args
                    .next()
                    .ok_or_else(|| "--shot needs a state".to_owned())?;
                options.shot = Some((out, state));
            }
            "--locale" => {
                let code = args
                    .next()
                    .ok_or_else(|| "--locale needs a language".to_owned())?;
                options.locale = Some(code);
            }
            "--texts" => options.texts = true,
            "--export-region" => options.export_region = true,
            "--zoom-to-100" => options.zoom_to_100 = true,
            other if other.starts_with('-') => {
                return Err(format!("Unknown option {other}"));
            }
            other => options.files.push(other.to_owned()),
        }
    }
    let one_only =
        options.headless_raster.is_some() || options.shot.is_some() || options.compare.is_some();
    if let (true, Some(second)) = (one_only, options.files.get(1)) {
        return Err(format!("Unexpected argument: {second}"));
    }
    if options.files.is_empty() && options.headless_raster.is_some() {
        return Err(
            "No document given. Use: pairdraw-desktop --headless-raster <out.png> <file.pen|file.fig>"
                .to_owned(),
        );
    }
    Ok(options)
}

/// `--compare a.png b.png`: the ADR-040 raster comparison (every channel within 2 on every
/// pixel), using `core_export::compare_raster_bytes`.
fn run_compare(a: &str, b: &str) -> Result<(), String> {
    let left = std::fs::read(a).map_err(|error| format!("read {a}: {error}"))?;
    let right = std::fs::read(b).map_err(|error| format!("read {b}: {error}"))?;
    match core_export::compare_raster_bytes(&left, &right, 2) {
        Ok(()) => {
            println!("raster parity ok (ADR-040, max channel diff <= 2): {a} == {b}");
            Ok(())
        }
        Err(error) => Err(format!(
            "raster parity FAILED (ADR-040): {a} vs {b}: {error}"
        )),
    }
}

/// The stored state the Home shots start from: three recent files (as the TS shots store them)
/// and the default Pairdraw accent.
fn shot_storage(with_recent: bool) -> LocalStorage {
    let mut storage = LocalStorage::memory();
    if with_recent {
        let recent = serde_json::json!([
            {"kind": "local", "id": "local:/Users/me/Designs/Landing page.pen",
             "path": "/Users/me/Designs/Landing page.pen", "name": "Landing page.pen",
             "createdAt": "2026-12-01T09:00:00.000Z", "updatedAt": "2026-12-20T09:00:00.000Z"},
            {"kind": "local", "id": "local:/Users/me/Designs/Mobile app.fig",
             "path": "/Users/me/Designs/Mobile app.fig", "name": "Mobile app.fig",
             "createdAt": "2026-11-01T09:00:00.000Z", "updatedAt": "2026-12-19T09:00:00.000Z"},
            {"kind": "local", "id": "local:/Users/me/Designs/Icons.pen",
             "path": "/Users/me/Designs/Icons.pen", "name": "Icons.pen",
             "createdAt": "2026-10-01T09:00:00.000Z", "updatedAt": "2026-12-18T09:00:00.000Z"}
        ]);
        storage.set(
            app_documents::recent::RECENT_DOCUMENTS_STORAGE_KEY,
            &recent.to_string(),
        );
    }
    let preferences = app_documents::default_app_preferences();
    storage.set(
        app_documents::preferences::STORAGE_KEY,
        &preferences.to_string(),
    );
    storage
}

/// The pointer steps of a U2 shot, in canvas coordinates (`u2b-scratch/ts-shots.mjs` drives
/// the TS app through the same ones).
fn u2_shot_state(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    state: &str,
) -> Result<(), String> {
    use pairdraw_desktop::{Modifiers, PointerKind};
    let pointer = |kind: PointerKind, x: f64, y: f64| {
        shell
            .borrow_mut()
            .canvas_pointer(kind, x, y, 0, Modifiers::default());
    };
    let drag = |from: (f64, f64), to: (f64, f64), release: bool| {
        pointer(PointerKind::Move, from.0, from.1);
        pointer(PointerKind::Down, from.0, from.1);
        for step in 1..=10 {
            let t = f64::from(step) / 10.0;
            pointer(
                PointerKind::Move,
                from.0 + (to.0 - from.0) * t,
                from.1 + (to.1 - from.1) * t,
            );
        }
        if release {
            pointer(PointerKind::Up, to.0, to.1);
        }
    };
    let tool = |name: &str| shell.borrow_mut().choose_tool(name);
    match state {
        "toolbar" => {}
        "selection" => {
            tool("RECTANGLE");
            drag((400.0, 200.0), (600.0, 350.0), true);
        }
        "hover" => {
            tool("RECTANGLE");
            drag((400.0, 200.0), (600.0, 350.0), true);
            tool("ELLIPSE");
            drag((700.0, 250.0), (820.0, 370.0), true);
            pointer(PointerKind::Move, 500.0, 280.0);
        }
        "marquee" => {
            tool("RECTANGLE");
            drag((400.0, 200.0), (600.0, 350.0), true);
            tool("ELLIPSE");
            drag((700.0, 250.0), (820.0, 370.0), true);
            drag((300.0, 450.0), (650.0, 300.0), false);
        }
        "guides" => {
            tool("RECTANGLE");
            drag((200.0, 200.0), (360.0, 320.0), true);
            tool("RECTANGLE");
            drag((500.0, 400.0), (620.0, 500.0), true);
            drag((560.0, 450.0), (600.0, 253.0), false);
        }
        "caret" => {
            tool("TEXT");
            pointer(PointerKind::Move, 600.0, 200.0);
            pointer(PointerKind::Down, 600.0, 200.0);
            pointer(PointerKind::Up, 600.0, 200.0);
            let window = pairdraw_desktop::headless_window().ok_or("no window")?;
            window.set_edit_text("Hello".into());
            // Typing leaves the field's cursor after the text; the shot places it there.
            window.invoke_set_text_cursor(5, 5);
            shell.borrow_mut().text_edited("Hello", 5, 5);
        }
        _ => {}
    }
    Ok(())
}

/// The steps of a U3 shot, in canvas coordinates (`u3-scratch/ts/states.mjs` drives the TS app
/// through the same ones): layers, pages and the design panel with its pickers.
fn u3_shot_state(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    state: &str,
) -> Result<(), String> {
    use pairdraw_desktop::{Modifiers, Panels, PointerKind};
    let window = pairdraw_desktop::headless_window().ok_or("no window")?;
    let pointer = |kind: PointerKind, x: f64, y: f64, modifiers: Modifiers| {
        shell.borrow_mut().canvas_pointer(kind, x, y, 0, modifiers);
    };
    let click = |x: f64, y: f64, modifiers: Modifiers| {
        pointer(PointerKind::Move, x, y, modifiers);
        pointer(PointerKind::Down, x, y, modifiers);
        pointer(PointerKind::Up, x, y, modifiers);
    };
    let drag = |from: (f64, f64), to: (f64, f64)| {
        let none = Modifiers::default();
        pointer(PointerKind::Move, from.0, from.1, none);
        pointer(PointerKind::Down, from.0, from.1, none);
        for step in 1..=8 {
            let t = f64::from(step) / 8.0;
            let (x, y) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            pointer(PointerKind::Move, x, y, none);
        }
        pointer(PointerKind::Up, to.0, to.1, none);
    };
    let tool = |name: &str| shell.borrow_mut().choose_tool(name);
    let key = |text: &str| {
        let event = shell::key_event(text, false, false, false, false, false);
        shell.borrow_mut().key_pressed(&event);
    };
    let type_text = |x: f64, y: f64, text: &str| {
        tool("TEXT");
        click(x, y, Modifiers::default());
        let units = text.encode_utf16().count();
        window.set_edit_text(text.into());
        window.invoke_set_text_cursor(units as i32, units as i32);
        shell.borrow_mut().text_edited(text, units, units);
        key("\u{1b}");
    };
    let rect = || {
        tool("RECTANGLE");
        drag((100.0, 100.0), (220.0, 180.0));
    };
    let panels = window.global::<Panels>();
    let design = || panels.invoke_choose_view("design".into());
    let select_text = || {
        tool("MOVE");
        click(305.0, 128.0, Modifiers::default());
    };
    match state {
        "layers" => {
            tool("FRAME");
            drag((80.0, 80.0), (500.0, 400.0));
            tool("RECTANGLE");
            drag((100.0, 100.0), (200.0, 180.0));
            tool("ELLIPSE");
            drag((240.0, 100.0), (340.0, 180.0));
            tool("MOVE");
            let shift = Modifiers {
                shift: true,
                ..Modifiers::default()
            };
            click(150.0, 140.0, shift);
            shell.borrow_mut().dispatch("selection.group");
            type_text(120.0, 300.0, "Title");
            tool("RECTANGLE");
            drag((600.0, 100.0), (700.0, 180.0));
        }
        "pages" => {
            rect();
            for name in ["Second", "Third"] {
                panels.invoke_add_page();
                let page = pairdraw_desktop::headless_app()
                    .map(|app| app.borrow().page_id.spelled())
                    .unwrap_or_default();
                panels.invoke_page_rename(page.as_str().into(), name.into());
            }
            let first = pairdraw_desktop::headless_app()
                .and_then(|app| {
                    app.borrow()
                        .document
                        .graph()
                        .get_pages(false)
                        .first()
                        .cloned()
                })
                .map(|page| page.spelled())
                .unwrap_or_default();
            panels.invoke_page_click(first.as_str().into());
        }
        "rect" => {
            rect();
            design();
        }
        "text" => {
            type_text(300.0, 120.0, "Hello");
            select_text();
            design();
        }
        "multi" => {
            rect();
            type_text(300.0, 120.0, "Hello");
            tool("MOVE");
            shell.borrow_mut().dispatch("selection.selectAll");
            design();
        }
        "color" => {
            rect();
            design();
            panels.invoke_open_color("fill:0".into(), 631.0);
        }
        "font" => {
            type_text(300.0, 120.0, "Hello");
            select_text();
            design();
            panels.invoke_open_fonts(599.0);
        }
        "weight" => {
            type_text(300.0, 120.0, "Hello");
            select_text();
            design();
            panels.invoke_open_menu("font-weight".into(), 22.0, 633.0, 145.0);
        }
        "autolayout" => {
            rect();
            shell.borrow_mut().dispatch("toggle-auto-layout");
            design();
        }
        other => return Err(format!("unknown shot state {other:?}")),
    }
    Ok(())
}

/// `--texts`: what the window of a shot says, in texts, names, values and hints.
fn print_texts(options: &Options) -> Result<(), String> {
    if !options.texts {
        return Ok(());
    }
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    for element in ElementQuery::from_root(&*window)
        .match_descendants()
        .find_all()
    {
        let texts = [
            element.accessible_label(),
            element.accessible_value(),
            element.accessible_description(),
            element.accessible_placeholder_text(),
        ];
        for text in texts.into_iter().flatten().filter(|text| !text.is_empty()) {
            println!("text {}", text.replace('\n', " "));
        }
    }
    Ok(())
}

/// `--shot`: the headless window in one shell state, at 2x like the TS recordings.
fn run_shot(options: &Options, out: &str, state: &str) -> Result<(), String> {
    let (width, height) = options.size;
    let theme = options.theme.unwrap_or(AppTheme::Dark);
    let home_state = matches!(
        state,
        "home-recent" | "home-empty" | "settings" | "recovery" | "ui5-home"
    ) || state.starts_with("win-")
        || state.starts_with("set-")
        || state.starts_with("lie-")
        || state
            .strip_prefix("u18-")
            .is_some_and(u18a_shots::starts_at_home);
    let mut storage = shot_storage(matches!(state, "home-recent" | "settings" | "ui5-home"));
    if state == "ui5-home"
        && let Some(file) = options.file()
    {
        ui5_shots::use_as_recent(&mut storage, file);
    }
    if state.starts_with("u18-") && state != "u18-home-empty" {
        u18a_shots::use_demo_recents(&mut storage);
    }
    if let Some(lie) = state.strip_prefix("lie-") {
        home_shots::prepare(&mut storage, lie)?;
    }
    let file = if home_state {
        None
    } else {
        Some(
            options
                .file()
                .ok_or_else(|| "no document given".to_owned())?,
        )
    };
    core_font_host::set_platform_emoji_enabled(true);
    pairdraw_desktop::open_headless_session(file, width, height, theme, storage)?;
    let shell = pairdraw_desktop::headless_shell().ok_or_else(|| "no shell".to_owned())?;
    if let Some(code) = &options.locale {
        shell.borrow_mut().set_language(code);
    }
    // A picture taken before a slow machine has read the files shows them as if they were there.
    if matches!(state, "home-recent" | "settings" | "ui5-home") || state.starts_with("u18-home-") {
        home_shots::wait_until_read(false)?;
    }
    match state {
        "topbar" => {}
        "palette" => shell.borrow_mut().open_palette(),
        "palette-search" => {
            shell.borrow_mut().open_palette();
            if let Some(window) = pairdraw_desktop::headless_window() {
                window.set_palette_query("zoom".into());
            }
            shell.borrow_mut().palette_query_edited("zoom");
        }
        "toast" => shell
            .borrow_mut()
            .toast("Copied as PNG", shell::ToastTone::Default),
        // Two documents open: the file and a new design in front of it.
        "tabs" => _ = shell.borrow_mut().dispatch("new"),
        "home-recent" | "home-empty" => {}
        "settings" => _ = shell.borrow_mut().dispatch("settings"),
        lie if lie.starts_with("lie-") => home_shots::show(&shell, &lie[4..])?,
        set if set.starts_with("set-") => settings_shots::show(&shell, &set[4..])?,
        // A new design with a rectangle drawn, then its close button.
        "unsaved" => {
            shell.borrow_mut().dispatch("new");
            let app = pairdraw_desktop::headless_app().ok_or_else(|| "no document".to_owned())?;
            app.borrow_mut().add_rectangle(200.0, 150.0, 200.0, 150.0)?;
            let id = shell
                .borrow()
                .workspace
                .borrow()
                .registry
                .active_tab_id()
                .to_owned();
            shell.borrow_mut().close_tab(&id);
        }
        "disk-change" => {
            shell.borrow_mut().dispatch("new");
            let app = pairdraw_desktop::headless_app().ok_or_else(|| "no document".to_owned())?;
            app.borrow_mut().add_rectangle(200.0, 150.0, 200.0, 150.0)?;
            app.borrow_mut().path = Some("/tmp/Untitled.fig".to_owned());
            shell.borrow_mut().refresh_workspace();
            let id = shell
                .borrow()
                .workspace
                .borrow()
                .registry
                .active_tab_id()
                .to_owned();
            shell.borrow_mut().check_outside_change(&id, true);
        }
        "recovery" => {
            let preview = vec![
                desktop_services::recovery::RecoverySnapshotMeta {
                    id: "rec-preview-1".to_owned(),
                    document_name: "Landing page".to_owned(),
                    updated_at: "2026-12-20T09:15:00.000Z".to_owned(),
                    byte_length: 48_128,
                    format_version: 1,
                    source: None,
                },
                desktop_services::recovery::RecoverySnapshotMeta {
                    id: "rec-preview-2".to_owned(),
                    document_name: "Design tokens".to_owned(),
                    updated_at: "2026-12-20T08:42:00.000Z".to_owned(),
                    byte_length: 12_540,
                    format_version: 1,
                    source: None,
                },
            ];
            shell.borrow().workspace.borrow_mut().recovery_store =
                pairdraw_desktop::services::RecoveryStoreHandle::with_preview_snapshots(preview);
            shell.borrow_mut().check_startup_recovery();
        }
        "save-failure" => {
            shell.borrow_mut().dispatch("new");
            let app = pairdraw_desktop::headless_app().ok_or_else(|| "no document".to_owned())?;
            app.borrow_mut().path = Some("/tmp/ReadOnly.fig".to_owned());
            app.borrow_mut().services.save_failure = Some(desktop_services::save::SaveFailure {
                code: Some(desktop_services::atomic_write::WriteDocumentErrorCode::ReadOnly),
                error: "The document is read-only, so it was left unchanged.".to_owned(),
            });
            shell.borrow_mut().refresh_workspace();
        }
        // Slice U2: a new design in front, then the canvas interaction the state names.
        "toolbar" | "selection" | "marquee" | "guides" | "caret" | "hover" => {
            shell.borrow_mut().dispatch("new");
            // The first frame resolves the fonts that text editing measures with, as the
            // window's first redraw does before any input.
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            u2_shot_state(&shell, state)?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Slice U3: a new design in front, then the panel state the name gives after `u3-`.
        u3 if u3.starts_with("u3-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u3_shot_state(&shell, &u3[3..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Slice U4: component/variants, variables dialog, prototype + connector, comment thread, lint.
        u4 if u4.starts_with("u4-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u4_shot_state(&shell, &u4[3..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Slice U6: export dialog, import prompt, code tab, colour picker with model select open.
        u6 if u6.starts_with("u6-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u6_shot_state(&shell, &u6[3..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Lane WIN: split views, two windows, the close question.
        win if win.starts_with("win-") => {
            win_shots::run(&shell, &win[4..], out)?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Slice U7: built-in browser popover open on local page, and after screenshot to canvas.
        u7 if u7.starts_with("u7-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u7_shot_state(&shell, &u7[3..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Slice U8: Image AI prompt dialog, Stock photo picker.
        u8 if u8.starts_with("u8-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u8_shot_state(&shell, &u8[3..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Lane SH: cross-screen shell parity shots (editor, appearance, zoom, shortcuts).
        sh if sh.starts_with("sh-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            sh_shot_state(&shell, &sh[3..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Lane DP: Design panel parity shots across every selection kind.
        dp if dp.starts_with("dp-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            dp_shot_state(&shell, &dp[3..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        u17 if u17.starts_with("u17-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u17_shots::show(&shell, &u17[4..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        icon if icon.starts_with("icon-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            icon_shots::show(&shell, &icon[5..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        "ui5-home" => ui5_shots::show(&shell, &state[4..])?,
        ctx if ctx.starts_with("ctx-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            ctx_shots::show(&shell, &ctx[4..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        proto if proto.starts_with("u16-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            proto_shots::show(&shell, &proto[4..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        ui5 if ui5.starts_with("ui5-") || ui5.starts_with("u15-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            match ui5.strip_prefix("u15-") {
                Some(name) => variables_shots::show(&shell, name)?,
                None => ui5_shots::show(&shell, &ui5[4..])?,
            }
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        u18 if u18.starts_with("u18-") => {
            // Home has no canvas to draw over.
            let snapshot = if home_state {
                pairdraw_desktop::snapshot_headless
            } else {
                if u18 != "u18-layers" {
                    shell.borrow_mut().dispatch("new");
                }
                pairdraw_desktop::snapshot_headless_with_overlays
            };
            snapshot(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u18a_shots::show(&shell, &u18[4..])?;
            let png = snapshot(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        u11 if u11.starts_with("u11-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u11_shots::show(&shell, &u11[4..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        u12 if u12.starts_with("u12-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u12_shots::show(&shell, &u12[4..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Comments and the accent picker.
        u18b if u18b.starts_with("u18b-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u18b_shots::show(&shell, &u18b[5..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // The paint pickers and shared styles.
        u13 if u13.starts_with("u13-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            paint_shots::show(&shell, &u13[4..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        u14 if u14.starts_with("u14-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u14_shots::show(&shell, &u14[4..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        // Lane U9U: Assets panel and libraries.
        u9 if u9.starts_with("u9-") => {
            shell.borrow_mut().dispatch("new");
            pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            pairdraw_desktop::install_system_fonts();
            u9_shot_state(&shell, &u9[3..])?;
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0)?;
            std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
            println!("shot {state} -> {out}");
            return Ok(());
        }
        other => return Err(format!("unknown shot state {other:?}")),
    }
    let png = pairdraw_desktop::snapshot_headless(2.0)?;
    std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
    println!("shot {state} -> {out}");
    Ok(())
}

fn dp_shot_state(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    use pairdraw_desktop::{Modifiers, Panels, PointerKind};
    use slint::ComponentHandle as _;
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    window.set_show_actions(true);
    let panels = window.global::<Panels>();
    panels.set_open(true);
    let drag = |tool: &str, x0: f64, y0: f64, x1: f64, y1: f64| {
        shell.borrow_mut().choose_tool(tool);
        shell
            .borrow_mut()
            .canvas_pointer(PointerKind::Down, x0, y0, 0, Modifiers::default());
        shell
            .borrow_mut()
            .canvas_pointer(PointerKind::Move, x1, y1, 0, Modifiers::default());
        shell
            .borrow_mut()
            .canvas_pointer(PointerKind::Up, x1, y1, 0, Modifiers::default());
        shell.borrow_mut().choose_tool("SELECT");
    };
    let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
    match name {
        "empty" => {
            panels.invoke_choose_view("design".into());
        }
        "frame" => {
            drag("FRAME", 220.0, 140.0, 520.0, 380.0);
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(0.0);
        }
        "layer-type" => {
            drag("FRAME", 220.0, 140.0, 520.0, 380.0);
            panels.invoke_choose_view("design".into());
            window
                .global::<pairdraw_desktop::U9P2>()
                .invoke_layer_type_toggle(20.0, 158.0);
        }
        "to-frame" => {
            drag("FRAME", 220.0, 140.0, 520.0, 380.0);
            shell.borrow_mut().dispatch("selection.createComponent");
            panels.invoke_choose_view("design".into());
            window
                .global::<pairdraw_desktop::U9P2>()
                .invoke_layer_type_pick("FRAME".into());
        }
        "autolayout" => {
            drag("FRAME", 220.0, 140.0, 520.0, 380.0);
            drag("RECTANGLE", 250.0, 170.0, 350.0, 230.0);
            drag("RECTANGLE", 250.0, 250.0, 350.0, 310.0);
            let frame_id = {
                let a = app.borrow();
                let g = a.document.graph();
                let page = &a.editor.state.current_page_id;
                g.get_children(page).into_iter().next()
            };
            if let Some(fid) = frame_id {
                app.borrow_mut().editor.set_selected_ids(vec![fid]);
                shell.borrow_mut().refresh_panels(true);
            }
            panels.invoke_choose_view("design".into());
            panels.invoke_action("flow:1".into());
            panels.invoke_field("gap".into(), "12".into());
            panels.invoke_field("pad-h".into(), "16".into());
            panels.invoke_field("pad-v".into(), "16".into());
            panels.set_design_scroll(-180.0);
        }
        "al-child" => {
            drag("FRAME", 220.0, 140.0, 520.0, 380.0);
            drag("RECTANGLE", 250.0, 170.0, 350.0, 230.0);
            let child_id = app.borrow().editor.state.selected_ids.first().cloned();
            let frame_id = {
                let a = app.borrow();
                let g = a.document.graph();
                let page = &a.editor.state.current_page_id;
                g.get_children(page).into_iter().next()
            };
            if let Some(fid) = frame_id {
                app.borrow_mut().editor.set_selected_ids(vec![fid]);
                shell.borrow_mut().refresh_panels(true);
                panels.invoke_action("flow:1".into());
            }
            if let Some(cid) = child_id {
                app.borrow_mut().editor.set_selected_ids(vec![cid]);
                shell.borrow_mut().refresh_panels(true);
            }
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(-100.0);
        }
        "rect" => {
            drag("RECTANGLE", 220.0, 160.0, 420.0, 300.0);
            panels.invoke_choose_view("design".into());
            panels.invoke_field("radius".into(), "12".into());
            panels.set_design_scroll(-100.0);
        }
        "ellipse" => {
            drag("ELLIPSE", 220.0, 160.0, 380.0, 320.0);
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(-200.0);
        }
        "polygon" => {
            drag("POLYGON", 220.0, 160.0, 380.0, 320.0);
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(-200.0);
        }
        "star" => {
            drag("STAR", 220.0, 160.0, 380.0, 320.0);
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(-200.0);
        }
        "line" => {
            drag("LINE", 220.0, 220.0, 420.0, 220.0);
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(-100.0);
        }
        "vector" => {
            shell.borrow_mut().choose_tool("PEN");
            shell.borrow_mut().canvas_pointer(
                PointerKind::Down,
                220.0,
                240.0,
                0,
                Modifiers::default(),
            );
            shell.borrow_mut().canvas_pointer(
                PointerKind::Up,
                220.0,
                240.0,
                0,
                Modifiers::default(),
            );
            shell.borrow_mut().canvas_pointer(
                PointerKind::Down,
                320.0,
                160.0,
                0,
                Modifiers::default(),
            );
            shell.borrow_mut().canvas_pointer(
                PointerKind::Up,
                320.0,
                160.0,
                0,
                Modifiers::default(),
            );
            shell.borrow_mut().canvas_pointer(
                PointerKind::Down,
                420.0,
                260.0,
                0,
                Modifiers::default(),
            );
            shell.borrow_mut().canvas_pointer(
                PointerKind::Up,
                420.0,
                260.0,
                0,
                Modifiers::default(),
            );
            shell.borrow_mut().canvas_key(&ui_commands::KeyEvent {
                key: "Enter".to_owned(),
                code: "Enter".to_owned(),
                meta_key: false,
                ctrl_key: false,
                alt_key: false,
                shift_key: false,
                repeat: false,
            });
            shell.borrow_mut().choose_tool("SELECT");
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(0.0);
        }
        "text" => {
            shell.borrow_mut().choose_tool("TEXT");
            shell.borrow_mut().canvas_pointer(
                PointerKind::Down,
                220.0,
                200.0,
                0,
                Modifiers::default(),
            );
            shell.borrow_mut().canvas_pointer(
                PointerKind::Up,
                220.0,
                200.0,
                0,
                Modifiers::default(),
            );
            shell.borrow_mut().choose_tool("SELECT");
            panels.invoke_choose_view("design".into());
            {
                let mut app = app.borrow_mut();
                let pairdraw_desktop::App {
                    document, editor, ..
                } = &mut *app;
                let patch = scene_graph::types::decode_node_patch(r#"{"text":"Heading"}"#)?;
                for id in editor.state.selected_ids.clone() {
                    document.graph_mut().update_node(&id, patch.clone())?;
                }
            }
            shell.borrow_mut().refresh_panels(true);
            panels.set_design_scroll(-320.0);
        }
        "group" => {
            drag("RECTANGLE", 200.0, 160.0, 300.0, 240.0);
            drag("RECTANGLE", 340.0, 160.0, 440.0, 240.0);
            shell.borrow_mut().dispatch("selection.selectAll");
            shell.borrow_mut().dispatch("selection.group");
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(0.0);
        }
        "section" => {
            drag("SECTION", 180.0, 120.0, 520.0, 360.0);
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(0.0);
        }
        "image" => {
            drag("RECTANGLE", 220.0, 160.0, 420.0, 300.0);
            let id = app.borrow().editor.state.selected_ids.first().cloned();
            if let Some(nid) = id {
                let mut a = app.borrow_mut();
                let mut fill = a
                    .document
                    .graph()
                    .node(&nid)
                    .and_then(|n| n.fills.value().and_then(|f| f.first()).cloned())
                    .ok_or_else(|| "missing fill".to_owned())?;
                fill.type_ = scene_graph::types::FillType::Image;
                fill.image_scale_mode =
                    scene_graph::types::Field::Value(scene_graph::types::ImageScaleMode::Fill);
                let _ = a.document.graph_mut().update_node(
                    &nid,
                    scene_graph::types::NodePatch(vec![scene_graph::types::NodeField::Fills(
                        scene_graph::types::Slot::Value(vec![fill]),
                    )]),
                );
            }
            shell.borrow_mut().refresh_panels(true);
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(0.0);
        }
        "component" => {
            drag("RECTANGLE", 220.0, 160.0, 340.0, 220.0);
            shell.borrow_mut().dispatch("selection.createComponent");
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(0.0);
        }
        "slice" => {
            drag("SLICE", 220.0, 160.0, 420.0, 300.0);
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(0.0);
        }
        "multi" => {
            drag("RECTANGLE", 200.0, 160.0, 300.0, 240.0);
            drag("ELLIPSE", 340.0, 160.0, 440.0, 240.0);
            shell.borrow_mut().dispatch("selection.selectAll");
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(0.0);
        }
        other => return Err(format!("unknown dp shot state {other:?}")),
    }
    Ok(())
}

/// Creates a component on the current page as the shot scripts' `store.graph.createNode` does.
fn u9_component(
    app: &Rc<RefCell<App>>,
    name: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<scene_graph::types::JsString, String> {
    use scene_graph::scene::fields::PatchExt as _;
    use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
    let mut app = app.borrow_mut();
    let page = app.page_id.clone();
    let mut patch = NodePatch::default();
    patch.put(NodeField::Name(Slot::Value(JsString::from(name))));
    patch.put(NodeField::X(Slot::Value(x)));
    patch.put(NodeField::Y(Slot::Value(y)));
    patch.put(NodeField::Width(Slot::Value(width)));
    patch.put(NodeField::Height(Slot::Value(height)));
    let id = app
        .document
        .graph_mut()
        .create_node("COMPONENT", &page, &patch)?;
    app.dirty = true;
    Ok(id)
}

/// Lane U9U shot states: the same document and libraries as `rust/target/lanes/u9u-scratch/ts-shots.mjs`.
fn u9_shot_state(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    use pairdraw_desktop::{Panels, U9};
    use slint::ComponentHandle as _;
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    window.set_show_actions(true);
    let panels = window.global::<Panels>();
    let u9 = window.global::<U9>();
    panels.set_open(true);
    let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
    match name {
        "assets" | "search" | "library" => {
            u9_component(&app, "Button", 80.0, 80.0, 96.0, 40.0)?;
            u9_component(&app, "Card", 80.0, 240.0, 160.0, 100.0)?;
            shell.borrow().refresh_panels(true);
            panels.invoke_choose_view("assets".into());
            match name {
                "search" => {
                    u9.invoke_set_view("list".into());
                    u9.invoke_query_edited("card".into());
                }
                "library" => u9.invoke_open_libraries(),
                _ => {}
            }
        }
        "update" => {
            // Library "Acme UI" v1 with a 96x40 Button, used here; v2 makes it 144x48.
            let publish = |width: f64, height: f64, previous: Option<String>| {
                use scene_graph::scene::fields::PatchExt as _;
                use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
                let mut next_id = 0u64;
                let ids: scene_graph::scene::IdGen =
                    Rc::new(RefCell::new(move |_: &scene_graph::scene::Graph| {
                        next_id += 1;
                        format!("src:{next_id}")
                    }));
                let mut source = scene_graph::scene::Graph::new(ids)?;
                let page = source.get_pages(false)[0].clone();
                let mut patch = NodePatch::default();
                patch.put(NodeField::Name(Slot::Value(JsString::from("Button"))));
                patch.put(NodeField::Width(Slot::Value(width)));
                patch.put(NodeField::Height(Slot::Value(height)));
                patch.put(NodeField::Componentkey(Slot::Value(Some(JsString::from(
                    "button",
                )))));
                let component = source.create_node("COMPONENT", &page, &patch)?;
                let shell_ref = shell.borrow();
                let mut st = shell_ref.u9.borrow_mut();
                st.service
                    .publish(
                        &mut source,
                        &app_libraries::service::PublishParams {
                            library_id: "acme-ui".to_owned(),
                            name: "Acme UI".to_owned(),
                            description: None,
                            previous_revision_id: previous,
                            asset_node_ids: Some(vec![String::from_utf16_lossy(&component.0)]),
                            published_at: None,
                        },
                    )
                    .map_err(|error| error.to_wire())
            };
            let v1 = publish(96.0, 40.0, None)?;
            {
                let mut app_m = app.borrow_mut();
                let shell_ref = shell.borrow();
                let mut st = shell_ref.u9.borrow_mut();
                let App {
                    document, editor, ..
                } = &mut *app_m;
                st.service
                    .enable(
                        editor,
                        document.graph_mut(),
                        "acme-ui",
                        Some(&v1.revision_id()),
                    )
                    .map_err(|error| error.to_wire())?;
            }
            shell.borrow_mut().refresh_u9_libraries()?;
            panels.invoke_choose_view("assets".into());
            u9.invoke_set_view("list".into());
            let asset_id = slint::Model::row_data(&u9.get_asset_groups(), 0)
                .and_then(|group| slint::Model::row_data(&group.items, 0))
                .map(|item| item.id.to_string())
                .ok_or_else(|| "no library asset".to_owned())?;
            u9.invoke_insert_asset(asset_id.into());
            publish(144.0, 48.0, Some(v1.revision_id()))?;
            shell.borrow_mut().refresh_u9_libraries()?;
            panels.invoke_choose_view("design".into());
            shell.borrow().refresh_panels(true);
        }
        other => return Err(format!("unknown u9 shot state {other:?}")),
    }
    Ok(())
}

fn sh_shot_state(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    use pairdraw_desktop::{Modifiers, Panels, PointerKind, SH};
    use slint::ComponentHandle as _;
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    window.set_show_actions(true);
    let panels = window.global::<Panels>();
    let sh = window.global::<SH>();
    panels.set_open(true);
    let drag_frame = || {
        shell.borrow_mut().choose_tool("FRAME");
        shell
            .borrow_mut()
            .canvas_pointer(PointerKind::Down, 220.0, 140.0, 0, Modifiers::default());
        shell
            .borrow_mut()
            .canvas_pointer(PointerKind::Move, 520.0, 380.0, 0, Modifiers::default());
        shell
            .borrow_mut()
            .canvas_pointer(PointerKind::Up, 520.0, 380.0, 0, Modifiers::default());
        shell.borrow_mut().choose_tool("SELECT");
    };
    match name {
        "editor" => {
            drag_frame();
            panels.invoke_choose_view("design".into());
            panels.invoke_field("radius".into(), "16".into());
            panels.invoke_field("corner-smoothing".into(), "60".into());
            panels.invoke_action("grid-add".into());
            panels.set_design_scroll(0.0);
        }
        "appearance" => {
            drag_frame();
            panels.invoke_choose_view("design".into());
            panels.invoke_field("radius".into(), "16".into());
            panels.invoke_field("corner-smoothing".into(), "60".into());
            panels.invoke_action("grid-add".into());
            panels.invoke_action("grid-expand:0".into());
            panels.set_design_scroll(-280.0);
        }
        "zoom" => {
            drag_frame();
            panels.invoke_choose_view("design".into());
            sh.invoke_zoom_toggle();
        }
        "shortcuts" => {
            drag_frame();
            sh.invoke_shortcuts_toggle();
        }
        other => return Err(format!("unknown sh shot state {other:?}")),
    }
    Ok(())
}

fn u8_shot_state(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    use desktop_media::stock_photo::StockPhotoService;
    use pairdraw_desktop::{Panels, PointerKind, U8};
    use slint::ComponentHandle as _;
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    window.set_show_actions(true);
    let panels = window.global::<Panels>();
    let u8_g = window.global::<U8>();
    panels.set_open(true);
    match name {
        "prompt" => {
            shell
                .borrow_mut()
                .open_image_ai_prompt("generate-image", None);
            u8_g.invoke_prompt_edited("A ceramic coffee cup on a wooden table".into());
        }
        "photos" => {
            use base64::Engine as _;
            let png_bytes = base64::engine::general_purpose::STANDARD
                .decode("iVBORw0KGgoAAAANSUhEUgAAAEAAAAAwCAYAAAChS3wfAAAAeklEQVR4nO3QMREAIBDAsBeHOMThCWRkoEP2Xmftc382OkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAO0BM7kV0hk5lhAAAAAASUVORK5CYII=")
                .map_err(|e| e.to_string())?;
            {
                let mut s = shell.borrow_mut();
                s.choose_tool("RECTANGLE");
                let mods = pairdraw_desktop::Modifiers::default();
                s.canvas_pointer(PointerKind::Down, 120.0, 120.0, 0, mods);
                s.canvas_pointer(PointerKind::Move, 320.0, 260.0, 0, mods);
                s.canvas_pointer(PointerKind::Up, 320.0, 260.0, 0, mods);
                s.choose_tool("SELECT");
                {
                    let creds = std::sync::Arc::clone(&s.workspace.borrow().credential_store);
                    pairdraw_desktop::media::set_stock_credential(
                        &creds,
                        StockPhotoService::Pexels,
                        "fake-pexels-key",
                    )?;
                }
                s.set_media_sync(true);
                struct ShotPhotoHttp {
                    png: Vec<u8>,
                }
                struct ShotPhotoClient {
                    png: Vec<u8>,
                }
                struct VecBody(Vec<u8>);
                impl desktop_media::http::ResponseBody for VecBody {
                    fn read_bounded(
                        &mut self,
                        max_bytes: usize,
                    ) -> Result<Vec<u8>, desktop_media::http::BodyError> {
                        if self.0.len() > max_bytes {
                            Err(desktop_media::http::BodyError::TooLarge)
                        } else {
                            Ok(std::mem::take(&mut self.0))
                        }
                    }
                }
                impl desktop_media::http::HttpClient for ShotPhotoClient {
                    fn fetch(
                        &mut self,
                        req: &desktop_media::http::HttpRequest,
                    ) -> Result<desktop_media::http::RawResponse, desktop_media::http::HttpError>
                    {
                        if req.url.contains("api.pexels.com") {
                            let json = r#"{"photos":[
                                {"id":1,"width":900,"height":600,"url":"https://www.pexels.com/photo/1/","photographer":"Jonas Berg","photographer_url":"https://www.pexels.com/@jonas","src":{"original":"https://images.pexels.test/1.png","large2x":"https://images.pexels.test/1.png","large":"https://images.pexels.test/1.png","medium":"https://images.pexels.test/1.png","small":"https://images.pexels.test/1.png"}},
                                {"id":2,"width":900,"height":600,"url":"https://www.pexels.com/photo/2/","photographer":"Mira Lind","photographer_url":"https://www.pexels.com/@mira","src":{"original":"https://images.pexels.test/2.png","large2x":"https://images.pexels.test/2.png","large":"https://images.pexels.test/2.png","medium":"https://images.pexels.test/2.png","small":"https://images.pexels.test/2.png"}},
                                {"id":3,"width":900,"height":600,"url":"https://www.pexels.com/photo/3/","photographer":"Tomasz K.","photographer_url":"https://www.pexels.com/@tomasz","src":{"original":"https://images.pexels.test/3.png","large2x":"https://images.pexels.test/3.png","large":"https://images.pexels.test/3.png","medium":"https://images.pexels.test/3.png","small":"https://images.pexels.test/3.png"}}
                            ]}"#;
                            Ok(desktop_media::http::RawResponse {
                                status: 200,
                                status_text: "OK".to_owned(),
                                url: req.url.clone(),
                                headers: vec![(
                                    "content-type".to_owned(),
                                    "application/json".to_owned(),
                                )],
                                body: Box::new(VecBody(json.as_bytes().to_vec())),
                            })
                        } else {
                            Ok(desktop_media::http::RawResponse {
                                status: 200,
                                status_text: "OK".to_owned(),
                                url: req.url.clone(),
                                headers: vec![("content-type".to_owned(), "image/png".to_owned())],
                                body: Box::new(VecBody(self.png.clone())),
                            })
                        }
                    }
                }
                impl pairdraw_mcp_host::HttpClientSource for ShotPhotoHttp {
                    fn client(&self) -> Box<dyn desktop_media::http::HttpClient + Send> {
                        Box::new(ShotPhotoClient {
                            png: self.png.clone(),
                        })
                    }
                }
                s.set_media_http(std::sync::Arc::new(ShotPhotoHttp {
                    png: png_bytes.to_vec(),
                }));
            }
            panels.invoke_choose_view("design".into());
            panels.invoke_open_color("fill:0".into(), 220.0);
            window.global::<pairdraw_desktop::Paint>().invoke_set_tab(3);
            shell.borrow_mut().open_photo_picker(292.0, 120.0);
        }
        other => return Err(format!("unknown u8 shot state {other:?}")),
    }
    Ok(())
}

fn u7_shot_state(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    use app_browser::webview::{ScriptRequest, Webview, WebviewChannel};
    use base64::Engine as _;
    use serde_json::{Value, json};
    const SHOT_PNG: &[u8] = include_bytes!("../../parity/flows/browser-shot.png");

    type PageListener = Box<dyn FnMut(Value)>;
    struct ShotWebview {
        url: std::cell::RefCell<Option<String>>,
        page_cb: std::cell::RefCell<Vec<PageListener>>,
    }
    impl Webview for ShotWebview {
        fn open(&self, url: &str) -> Result<(), String> {
            *self.url.borrow_mut() = Some(url.to_owned());
            let payload = json!({ "url": url, "title": "Local Browser Test" });
            for cb in self.page_cb.borrow_mut().iter_mut() {
                cb(payload.clone());
            }
            Ok(())
        }
        fn navigate(&self, url: &str) -> Result<(), String> {
            self.open(url)
        }
        fn back(&self) -> Result<(), String> {
            Ok(())
        }
        fn forward(&self) -> Result<(), String> {
            Ok(())
        }
        fn reload(&self) -> Result<(), String> {
            Ok(())
        }
        fn set_zoom(&self, _percent: f64) -> Result<(), String> {
            Ok(())
        }
        fn set_device(&self, _width: f64, _height: f64) -> Result<(), String> {
            Ok(())
        }
        fn close(&self) -> Result<(), String> {
            *self.url.borrow_mut() = None;
            Ok(())
        }
        fn evaluate(&self, _req: &ScriptRequest) -> Result<Value, String> {
            Ok(Value::String(String::new()))
        }
        fn screenshot(&self, _kind: &str) -> Result<Value, String> {
            Ok(Value::String(
                base64::engine::general_purpose::STANDARD.encode(SHOT_PNG),
            ))
        }
        fn listen(
            &self,
            channel: WebviewChannel,
            handler: Box<dyn FnMut(Value) + 'static>,
        ) -> Result<Box<dyn FnOnce()>, String> {
            if channel == WebviewChannel::Page {
                self.page_cb.borrow_mut().push(handler);
            }
            Ok(Box::new(|| {}))
        }
        fn schedule(&self, _ms: f64, _on_time: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()> {
            Box::new(|| {})
        }
    }

    let wv = std::rc::Rc::new(ShotWebview {
        url: std::cell::RefCell::new(None),
        page_cb: std::cell::RefCell::new(Vec::new()),
    });
    if let Some(window) = pairdraw_desktop::headless_window() {
        window.set_show_actions(true);
    }
    shell.borrow().browser_hub().set_webview(wv);
    let mut s = shell.borrow_mut();
    s.browser_toggle_toolbar();
    s.browser_submit_address("http://127.0.0.1:41234/");
    match name {
        "browser-open" => Ok(()),
        "browser-shot" => {
            s.browser_place_shot("visible");
            Ok(())
        }
        other => Err(format!("unknown u7 shot state {other:?}")),
    }
}

fn u4_shot_state(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    use pairdraw_desktop::{Panels, PointerKind, U4};
    use slint::{ComponentHandle as _, Model as _};
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    let panels = window.global::<Panels>();
    let u4 = window.global::<U4>();
    let drag = |tool: &str, x1: f64, y1: f64, x2: f64, y2: f64| {
        let mut s = shell.borrow_mut();
        s.choose_tool(tool);
        let mods = pairdraw_desktop::Modifiers::default();
        s.canvas_pointer(PointerKind::Down, x1, y1, 0, mods);
        s.canvas_pointer(PointerKind::Move, x2, y2, 0, mods);
        s.canvas_pointer(PointerKind::Up, x2, y2, 0, mods);
        s.choose_tool("SELECT");
    };
    let click = |x: f64, y: f64, shift: bool| {
        let mut s = shell.borrow_mut();
        let mods = pairdraw_desktop::Modifiers {
            shift,
            ..Default::default()
        };
        s.canvas_pointer(PointerKind::Down, x, y, 0, mods);
        s.canvas_pointer(PointerKind::Up, x, y, 0, mods);
    };
    match name {
        "component" => {
            drag("RECTANGLE", 220.0, 200.0, 320.0, 260.0);
            shell.borrow_mut().dispatch("selection.createComponent");
            drag("RECTANGLE", 360.0, 200.0, 460.0, 260.0);
            shell.borrow_mut().dispatch("selection.createComponent");
            click(270.0, 230.0, true);
            shell.borrow_mut().dispatch("selection.createComponentSet");
            click(270.0, 230.0, false);
            u4.invoke_comp_set_description("Primary action button.".into());
            u4.invoke_comp_set_doc_link("https://example.com/docs/button".into());
            panels.invoke_choose_view("design".into());
            panels.set_design_scroll(0.0);
        }
        "variables" => {
            drag("RECTANGLE", 240.0, 200.0, 400.0, 320.0);
            panels.invoke_choose_view("design".into());
            shell.borrow_mut().dispatch("variables");
            let vars = window.global::<pairdraw_desktop::Vars>();
            vars.invoke_action("add-collection".into(), "".into());
            vars.invoke_action("add-mode".into(), "".into());
            vars.invoke_action("create".into(), "COLOR".into());
            vars.invoke_field_edited("cell".into(), "brand-primary".into());
            vars.invoke_field_accept("cell".into(), "brand-primary".into());
        }
        "prototype" => {
            drag("FRAME", 160.0, 180.0, 380.0, 380.0);
            drag("FRAME", 480.0, 180.0, 700.0, 380.0);
            click(270.0, 280.0, false);
            panels.invoke_choose_view("design".into());
            let proto = window.global::<pairdraw_desktop::Proto>();
            proto.invoke_add();
            let field = proto
                .get_rows()
                .iter()
                .find(|row| row.id.starts_with("proto-dest:"))
                .map(|row| row.id)
                .unwrap_or_default();
            panels.invoke_open_menu(field, 100.0, 600.0, 160.0);
            panels.invoke_menu_pick(0);
            panels.set_design_scroll(-420.0);
        }
        "comment" => {
            shell.borrow().set_comment_author_for_shot("Olive Badger");
            drag("FRAME", 220.0, 160.0, 560.0, 420.0);
            shell.borrow_mut().choose_tool("COMMENT");
            click(380.0, 270.0, false);
            u4.invoke_comment_submit_draft("Let's tighten the padding on this card.".into());
            let tid = u4.get_comment_card_id();
            u4.invoke_comment_submit_reply(tid, "Agreed, moving to 16px.".into());
        }
        "lint" => {
            drag("RECTANGLE", 100.0, 180.0, 320.0, 320.0);
            drag("FRAME", 360.0, 180.0, 540.0, 320.0);
            panels.invoke_choose_view("design".into());
            panels.invoke_choose_properties_tab("lint".into());
            shell::design_check::finish_design_check(shell);
        }
        other => return Err(format!("unknown u4 shot state {other:?}")),
    }
    shell.borrow_mut().refresh_workspace();
    Ok(())
}

fn u6_shot_state(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    use pairdraw_desktop::Panels;
    use slint::ComponentHandle as _;
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    let app = pairdraw_desktop::headless_app().ok_or_else(|| "no document".to_owned())?;
    // Create a clean sample card rectangle so every U6 state has real selection content.
    {
        let mut s = shell.borrow_mut();
        s.choose_tool("RECTANGLE");
        s.canvas_pointer(
            pairdraw_desktop::PointerKind::Down,
            400.0,
            240.0,
            0,
            pairdraw_desktop::Modifiers::default(),
        );
        s.canvas_pointer(
            pairdraw_desktop::PointerKind::Move,
            620.0,
            380.0,
            0,
            pairdraw_desktop::Modifiers::default(),
        );
        s.canvas_pointer(
            pairdraw_desktop::PointerKind::Up,
            620.0,
            380.0,
            0,
            pairdraw_desktop::Modifiers::default(),
        );
        s.choose_tool("SELECT");
    }
    let _ = app;
    let panels = window.global::<Panels>();
    match name {
        "import-prompt" => {
            let plan = serde_json::json!({
                "collections": [
                    { "id": "col-1", "name": "Brand Colors", "variableCount": 12, "existing": { "id": "c-local", "name": "Brand Colors" } }
                ],
                "styles": [
                    { "id": "sty-1", "name": "Heading / H1", "type": "TEXT", "existing": { "id": "s-local", "name": "Heading / H1" } }
                ]
            });
            shell.borrow_mut().open_import_prompt(1, &plan);
        }
        "code-tab" => {
            panels.invoke_choose_view("design".into());
            shell.borrow_mut().set_properties_tab("code");
            shell.borrow_mut().set_code_source("html-css");
            shell.borrow_mut().refresh_code_panel();
        }
        "color-model-menu" => {
            panels.invoke_choose_view("design".into());
            shell.borrow_mut().set_properties_tab("design");
            panels.invoke_open_color("fill:0".into(), 320.0);
            panels.invoke_open_menu("color-model".into(), 60.0, 432.0, 190.0);
        }
        other => return Err(format!("unknown u6 shot state {other:?}")),
    }
    shell.borrow().refresh_panels(true);
    Ok(())
}

fn run_headless(options: &Options) -> Result<(), String> {
    let (width, height) = options.size;
    let file = options
        .file()
        .ok_or_else(|| "no document given".to_owned())?;
    pairdraw_desktop::open_headless_with(
        file,
        width,
        height,
        options.theme.unwrap_or(AppTheme::Dark),
    )?;
    if let Some(app) = pairdraw_desktop::headless_app() {
        let mut app = app.borrow_mut();
        if options.export_region {
            app.show_export_region()?;
        } else if options.zoom_to_100 {
            app.zoom_to_100();
        }
    }
    let png = pairdraw_desktop::render_viewport_png()?;
    let out = options
        .headless_raster
        .as_deref()
        .ok_or_else(|| "no --headless-raster output".to_owned())?;
    std::fs::write(out, &png).map_err(|error| format!("write {out}: {error}"))?;
    let dimensions = if let Some(app) = pairdraw_desktop::headless_app() {
        let app = app.borrow();
        format!("{}x{}", app.viewport.width, app.viewport.height)
    } else {
        String::new()
    };
    println!(
        "headless canvas {dimensions} -> {out} ({} bytes)",
        png.len()
    );
    Ok(())
}

/// Frames of the window check that drive the design panel: after the resize, five fields take
/// four typed values each (`check_frames / 3 + 4` on, 20 frames): `x`, `width`, `radius`,
/// `font-size`, and `fill-opacity:0`; after the scale change, the colour picker's hue slider moves
/// each frame. Returns `Some((Some(field_name), input_ms, draw_count))` for typing,
/// `Some((None, input_ms, draw_count))` for the slider, or `None` on other frames.
fn panel_check_step(
    shared: &Rc<RefCell<Shared>>,
    ui: &MainWindow,
    check_frames: usize,
) -> Option<(Option<&'static str>, f64, usize)> {
    const TYPING_FIELDS: [&str; 5] = ["x", "width", "radius", "font-size", "fill-opacity:0"];
    const SAMPLES_PER_FIELD: usize = 4;
    const TOTAL_TYPING: usize = TYPING_FIELDS.len() * SAMPLES_PER_FIELD;

    let (frames, front) = {
        let state = shared.borrow();
        if state.gpu.is_none() || state.failed.is_some() {
            return None;
        }
        (state.frames, state.front()?)
    };
    let typing = check_frames / 3 + 4;
    let slider = (check_frames * 2) / 3 + 4;
    let (is_slider, step) = if (typing..typing + TOTAL_TYPING).contains(&frames) {
        (false, frames - typing)
    } else if (slider..slider + 16).contains(&frames) {
        (true, frames - slider)
    } else {
        return None;
    };
    let panels = ui.global::<pairdraw_desktop::Panels>();
    let (first, text_target, fill_target) = {
        let app = front.borrow();
        let graph = app.document.graph();
        let first = graph
            .get_children(&app.page_id)
            .first()
            .map(scene_graph::types::JsString::spelled);
        let mut stack: Vec<scene_graph::types::JsString> =
            graph.get_children(&app.page_id).to_vec();
        let mut text_id = None;
        let mut fill_id = None;
        while let Some(id) = stack.pop() {
            if let Some(node) = graph.node(&id) {
                if text_id.is_none() && node.type_.value().is_some_and(|t| t.as_str() == "TEXT") {
                    text_id = Some(id.spelled());
                }
                if fill_id.is_none() && node.fills.value().is_some_and(|f| !f.is_empty()) {
                    fill_id = Some(id.spelled());
                }
                if text_id.is_some() && fill_id.is_some() {
                    break;
                }
                if let Some(children) = node.child_ids.value() {
                    for child in children {
                        stack.push(child.clone());
                    }
                }
            }
        }
        (first, text_id, fill_id)
    };
    let first = first?;
    let field_name = if is_slider {
        None
    } else {
        Some(TYPING_FIELDS[step / SAMPLES_PER_FIELD])
    };
    let sample = step % SAMPLES_PER_FIELD;
    // Select the target node outside the timing span so only the field edit + refresh is measured.
    if is_slider {
        if step == 0 {
            panels.invoke_choose_view("design".into());
            panels.invoke_layer_click(first.into(), false, false);
            panels.invoke_action("fill-add".into());
            panels.invoke_open_color("fill:0".into(), 400.0);
        }
    } else if sample == 0 {
        panels.invoke_choose_view("design".into());
        let target = match field_name {
            Some("font-size") => text_target.as_deref().unwrap_or(first.as_str()),
            Some("fill-opacity:0") => fill_target.as_deref().unwrap_or(first.as_str()),
            _ => first.as_str(),
        };
        panels.invoke_layer_click(target.into(), false, false);
        if field_name == Some("fill-opacity:0") && fill_target.is_none() {
            panels.invoke_action("fill-add".into());
        }
    }
    let start = Instant::now();
    if let Some(field) = field_name {
        let value = match field {
            "x" => format!("{}", 100 + sample * 7),
            "width" => format!("{}", 200 + sample * 9),
            "radius" => format!("{}", 4 + sample * 3),
            "font-size" => format!("{}", 14 + sample * 2),
            "fill-opacity:0" => format!("{}", 60 + sample * 10),
            _ => format!("{}", 100 + sample * 7),
        };
        panels.invoke_field(field.into(), value.into());
    } else {
        let paint = ui.global::<pairdraw_desktop::Paint>();
        if step == 0 {
            paint.invoke_press();
        }
        paint.invoke_slide(
            "hue".into(),
            7.0 + step as f32 * 20.0 / 360.0 * 130.0,
            144.0,
        );
        if step == 15 {
            paint.invoke_release();
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    if (is_slider && step == 15) || (!is_slider && step + 1 == TOTAL_TYPING) {
        // The readback at the end compares the page alone: no selection or picker is left.
        panels.invoke_picker_close();
        let mut app = front.borrow_mut();
        app.editor.clear_selection();
        app.dirty = true;
    }
    // A draw the edit ran itself is inside the input's time; later draws are added to it.
    Some((field_name, ms, shared.borrow().times.len()))
}

/// How long the window check may take; it needs about 10 s.
const CHECK_LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

fn run_gui(options: &Options) -> Result<(), String> {
    scene_graph::scene::uuid::use_random_uuids(random_uuid_bytes);
    let check_dir = std::env::var_os("PAIRDRAW_DESKTOP_CHECK").map(std::path::PathBuf::from);
    let check_frames: usize = std::env::var("PAIRDRAW_DESKTOP_FRAMES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(120);
    // One app at a time: a second start gives its file to the first and ends.
    #[cfg(not(target_os = "macos"))]
    let running = {
        use pairdraw_desktop::single_instance::{Start, start, system_folder};
        let files: Vec<std::path::PathBuf> = options.files.iter().map(Into::into).collect();
        let folder = system_folder().filter(|_| check_dir.is_none());
        match folder.map(|folder| start(&folder, &files)) {
            Some(Start::HandedOver) => return Ok(()),
            Some(Start::First(running)) => Some(running),
            Some(Start::Unknown(why)) => {
                eprintln!("Cannot tell whether the app runs already: {why}");
                None
            }
            None => None,
        }
    };
    #[cfg(target_os = "macos")]
    pairdraw_desktop::reopen::leave_windows_to_the_app();
    let backend = slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg-wgpu".into())
        .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::default())
        .with_winit_window_attributes_hook(window_attributes);
    #[cfg(not(target_os = "macos"))]
    let backend = pairdraw_desktop::graphics::configure(backend);
    #[cfg(target_os = "linux")]
    let backend = pairdraw_desktop::system::choose_display(backend);
    backend.select().map_err(|error| {
        #[cfg(not(target_os = "macos"))]
        let error = pairdraw_desktop::graphics::start_failure(&error.to_string());
        format!("winit backend: {error}")
    })?;
    pairdraw_desktop::install_system_fonts();
    core_font_host::set_platform_emoji_enabled(true);
    // The window check draws with what is installed, whatever the network does.
    if check_dir.is_none() {
        core_font_host::FontHost::configure_web_fonts_from_env()?;
    }
    // The settings of an earlier Pairdraw come before anything reads this one's.
    let takeover = check_dir
        .is_none()
        .then(shell::takeover::Plan::of_this_app)
        .flatten();
    if let Some(plan) = &takeover {
        shell::takeover::settings_at_start(plan);
    }
    // The window check runs on a clean store; the app keeps its own (`local-storage.json`).
    let storage = if check_dir.is_some() {
        LocalStorage::memory()
    } else {
        LocalStorage::system()
    };
    if check_dir.is_none() {
        pairdraw_desktop::services::keep_mcp_program();
    }
    // Before the first window: its menu asks whether windows can be opened.
    windows::reset(Some(Rc::new(GuiHost { size: options.size })));
    let (main, shared) = build_gui_window(
        windows::MAIN_WINDOW_LABEL,
        options.size,
        options.theme,
        storage,
        check_dir.is_none().then(AppStores::system),
        options.file().filter(|_| check_dir.is_some()),
        check_dir.as_deref(),
    )?;
    let ui = main.window.as_weak();
    let shell = Rc::clone(&main.shell);
    windows::register(main);
    if check_dir.is_none() {
        shell.borrow_mut().open_all_at_start(&options.files);
        shell.borrow_mut().restore_session();
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(running) = running {
        running.listen(|files| {
            let _ = slint::invoke_from_event_loop(move || windows::open_files(&files));
        });
    }
    if let Ok(port_str) = std::env::var("PAIRDRAW_MCP_PORT")
        && let Ok(port) = port_str.trim().parse::<u16>()
    {
        shell.borrow_mut().services_ui.mcp.port_override = Some(port);
    }
    if let Ok(sock) = std::env::var("PAIRDRAW_MCP_SOCKET") {
        let trimmed = sock.trim();
        if !trimmed.is_empty() {
            shell.borrow_mut().services_ui.mcp.socket_override =
                Some(std::path::PathBuf::from(trimmed));
        }
    }
    if let Ok(disc) = std::env::var("PAIRDRAW_MCP_DISCOVERY_PATH") {
        let trimmed = disc.trim();
        if !trimmed.is_empty() {
            shell.borrow_mut().services_ui.mcp.discovery_override =
                Some(std::path::PathBuf::from(trimmed));
        }
    }
    if (check_dir.is_none() || std::env::var("PAIRDRAW_CHECK_WITH_MCP").as_deref() == Ok("1"))
        && let Err(err) = shell.borrow_mut().start_local_mcp_server()
    {
        eprintln!("[MCP] local server failed to start: {err}");
    }
    let timer = slint::Timer::default();
    if let Some(dir) = check_dir.as_ref() {
        let shared = Rc::clone(&shared);
        let ui_weak = ui.clone();
        let dir = dir.clone();
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(16),
            move || {
                let Some(ui) = ui_weak.upgrade() else { return };
                // The panel phases run their input before the frame's own borrow: a panel edit
                // redraws through the shell, which borrows the shared state itself.
                let panel = panel_check_step(&shared, &ui, check_frames);
                let mut state = shared.borrow_mut();
                if let Some(error) = state.failed.take() {
                    println!("CHECK FAILED: {error}");
                    let _ = slint::quit_event_loop();
                    return;
                }
                let Some(front) = state.front() else {
                    // Without a file the check looks at Home, which covers the canvas.
                    state.idle_ticks += 1;
                    if state.idle_ticks == 30 {
                        state.passed = state.gpu.is_none() && memory::pictures() > 0;
                        println!("Home holds a canvas: {}", state.gpu.is_some());
                        println!("CHECK {}", if state.passed { "ok" } else { "FAILED" });
                        let _ = slint::quit_event_loop();
                    }
                    return;
                };
                if state.gpu.is_none() {
                    return;
                }
                if state.frames == check_frames / 3 && state.resize_from.is_none() {
                    // Resize the window: the texture must be reallocated and redrawn, not
                    // stretched or left blank.
                    state.resize_from = state.gpu.as_ref().map(GpuCanvas::size);
                    ui.window()
                        .set_size(slint::LogicalSize::new(900.0, 600.0));
                }
                if state.frames == (check_frames * 2) / 3 && !state.scale_checked {
                    // The body of the winit `ScaleFactorChanged` filter: a monitor switch keeps
                    // the logical size, doubles the dpr here, and must reallocate the texture
                    // and draw a frame. A test cannot build winit's ScaleFactorChanged value
                    // (`InnerSizeWriter` has no public constructor), so the check drives the
                    // handler the filter calls, then restores the scale.
                    let (gpu_before, dpr_before) = (
                        state.gpu.as_ref().map(GpuCanvas::size).unwrap_or_default(),
                        state.dpr,
                    );
                    let logical = {
                        let app = front.borrow();
                        (app.viewport.width, app.viewport.height)
                    };
                    let scale = dpr_before * 2.0;
                    let draws = state.times.len();
                    state.apply_scale(&ui, scale);
                    let gpu_after = state.gpu.as_ref().map(GpuCanvas::size).unwrap_or_default();
                    let expected = (
                        (logical.0 * scale).round().max(1.0) as u32,
                        (logical.1 * scale).round().max(1.0) as u32,
                    );
                    let viewport = front.borrow().viewport;
                    let ok = gpu_after == expected
                        && state.dpr == scale
                        && state.times.len() > draws
                        && (viewport.width - logical.0).abs() < 0.5
                        && (viewport.height - logical.1).abs() < 0.5;
                    println!(
                        "scale change: dpr {dpr_before} -> {scale}, logical {}x{}, texture {:?} -> {gpu_after:?} (expected {expected:?}), frame drawn: {}",
                        logical.0,
                        logical.1,
                        gpu_before,
                        state.times.len() > draws
                    );
                    state.scale_checked = true;
                    state.scale_ok = ok;
                    // Back to the display's real scale so the final readback stays as before.
                    state.apply_scale(&ui, dpr_before);
                }
                if state.frames >= check_frames && state.idle_draws.is_none() {
                    let draws = state.times.len();
                    let Some((from, _)) = state.burst_from else {
                        // What the steps before left to show (a panel, a label that follows a
                        // moment later) is shown first: the pictures counted are the burst's own.
                        let pictures = memory::pictures();
                        let (seen, ticks) = state.quiet;
                        state.quiet = (pictures, if pictures == seen { ticks + 1 } else { 0 });
                        if state.quiet.1 < 10 {
                            return;
                        }
                        // Fifty changes in one turn of the event loop are one picture.
                        state.burst_from = Some((draws, memory::pictures()));
                        drop(state);
                        for _ in 0..50 {
                            front.borrow_mut().pan(1.0, 0.5);
                            ask_for_picture(&shared, &ui);
                        }
                        return;
                    };
                    if front.borrow().dirty {
                        return;
                    }
                    println!("a burst of 50 changes: {} draws", draws - from);
                    if draws != from + 1 {
                        println!("CHECK FAILED: not one draw for a burst of changes");
                        let _ = slint::quit_event_loop();
                        return;
                    }
                    state.idle_draws = Some(state.times.len());
                }
                if state.frames >= check_frames && state.idle_ticks < 5 {
                    // Idle ticks: nothing changed, so no frame may be drawn.
                    state.idle_ticks += 1;
                    let draws = state.times.len();
                    if state.idle_draws != Some(draws) {
                        println!("CHECK FAILED: an idle tick redrew the canvas");
                        let _ = slint::quit_event_loop();
                    }
                    if let Some((_, from)) = state.burst_from {
                        state.burst_pictures.push(memory::pictures() - from);
                    }
                    if state.idle_ticks == 5 {
                        let pictures = &state.burst_pictures;
                        println!("a burst of 50 changes: pictures of the window {pictures:?}");
                        if pictures.last().is_none_or(|pictures| *pictures > 1) {
                            println!("CHECK FAILED: more than one picture for a burst of changes");
                            let _ = slint::quit_event_loop();
                        }
                    }
                    return;
                }
                if state.frames >= check_frames {
                    // Read texels back and compare with the CPU raster of the same viewport.
                    let (logical_rgba, width, _height, dpr) = {
                        let mut app = front.borrow_mut();
                        let (rgba, width, height) = match app.render_canvas_rgba() {
                            Ok(value) => value,
                            Err(error) => {
                                println!("CHECK FAILED: {error}");
                                let _ = slint::quit_event_loop();
                                return;
                            }
                        };
                        (rgba, width, height, state.dpr)
                    };
                    let gpu = match state.gpu.as_ref() {
                        Some(gpu) => gpu,
                        None => return,
                    };
                    let logical_x = width / 2;
                    let logical_y = _height / 2;
                    let texel_x = ((f64::from(logical_x) * dpr) as u32).min(gpu.size().0 - 1);
                    let texel_y = ((f64::from(logical_y) * dpr) as u32).min(gpu.size().1 - 1);
                    let gpu_size = gpu.size();
                    let window_size = state.canvas_physical(&ui);
                    let resized = state
                        .resize_from
                        .is_some_and(|from| from != gpu_size)
                        && gpu_size == window_size;
                    let readback = match gpu.read_pixel(texel_x, texel_y) {
                        Ok(pixel) => pixel,
                        Err(error) => {
                            println!("CHECK FAILED: {error}");
                            let _ = slint::quit_event_loop();
                            return;
                        }
                    };
                    let cpu = canvas_pixel(&logical_rgba, width, logical_x, logical_y);
                    let mut sorted = state.times.clone();
                    sorted.sort_by(f64::total_cmp);
                    #[cfg(not(target_os = "macos"))]
                    println!("canvas drawn with: {}", gpu.drawn_with());
                    println!(
                        "texture ({}x{}) pixel ({texel_x},{texel_y}) = {readback:?}, cpu raster = {cpu:?}",
                        gpu_size.0, gpu_size.1
                    );
                    println!(
                        "resize: texture {:?} -> {:?} (canvas region physical {:?})",
                        state.resize_from, gpu_size, window_size
                    );
                    println!(
                        "skia frames {}: p50 {:.3} ms, p95 {:.3} ms, max {:.3} ms; idle ticks 5 with 0 redraws",
                        state.times.len(),
                        percentile(&sorted, 0.5),
                        percentile(&sorted, 0.95),
                        sorted.last().copied().unwrap_or_default()
                    );
                    let spans: Vec<String> = state
                        .spans
                        .iter()
                        .enumerate()
                        .map(|(i, [input, screen, draw, overlays, flush])| {
                            format!("{i} input {input:.3} screen {screen:.3} draw {draw:.3} overlays {overlays:.3} flush {flush:.3} total {:.3}", state.times[i])
                        })
                        .collect();
                    let _ = std::fs::write(dir.join("frame-spans.txt"), spans.join("\n"));
                    if let Some(drag) = state.drag_draws {
                        let mut dragged = state.times[..drag.min(state.times.len())].to_vec();
                        dragged.sort_by(f64::total_cmp);
                        println!(
                            "drag frames {}: p50 {:.3} ms, p95 {:.3} ms, max {:.3} ms",
                            dragged.len(),
                            percentile(&dragged, 0.5),
                            percentile(&dragged, 0.95),
                            dragged.last().copied().unwrap_or_default()
                        );
                        for (index, spans) in state.spans.iter().take(drag).enumerate() {
                            let [input, screen, draw, overlays, flush] = spans;
                            let total = state.times[index];
                            if input + total > 100.0 {
                                println!(
                                    "slow drag frame {index}: graph input {input:.1} ms, overlay state {screen:.1} ms, draw {draw:.1} ms, overlays {overlays:.1} ms, flush {flush:.1} ms, rest {:.1} ms",
                                    total - screen - draw - overlays - flush
                                );
                            }
                        }
                    }
                    let typing_pairs: Vec<(f64, f64)> = state
                        .typing_times
                        .iter()
                        .map(|&(_, input, draw)| (input, draw))
                        .collect();
                    for (name, times) in [
                        ("panel typing", &typing_pairs),
                        ("panel slider", &state.slider_times),
                    ] {
                        let sorted = |part: &dyn Fn(&(f64, f64)) -> f64| {
                            let mut values: Vec<f64> = times.iter().map(part).collect();
                            values.sort_by(f64::total_cmp);
                            values
                        };
                        let total = sorted(&|(input, draw)| input + draw);
                        let input = sorted(&|(input, _)| *input);
                        println!(
                            "{name} frames {} (input + canvas draw): p50 {:.3} ms, p95 {:.3} ms, max {:.3} ms; input alone p50 {:.3} ms, p95 {:.3} ms",
                            total.len(),
                            percentile(&total, 0.5),
                            percentile(&total, 0.95),
                            total.last().copied().unwrap_or_default(),
                            percentile(&input, 0.5),
                            percentile(&input, 0.95)
                        );
                    }
                    for field in ["x", "width", "radius", "font-size", "fill-opacity:0"] {
                        let subset: Vec<(f64, f64)> = state
                            .typing_times
                            .iter()
                            .filter(|(f, _, _)| *f == field)
                            .map(|&(_, input, draw)| (input, draw))
                            .collect();
                        if subset.is_empty() {
                            continue;
                        }
                        let mut total: Vec<f64> = subset.iter().map(|(i, d)| i + d).collect();
                        let mut input: Vec<f64> = subset.iter().map(|(i, _)| *i).collect();
                        total.sort_by(f64::total_cmp);
                        input.sort_by(f64::total_cmp);
                        println!(
                            "panel typing [{field}] frames {} (input + canvas draw): p50 {:.3} ms, p95 {:.3} ms, max {:.3} ms; input alone p50 {:.3} ms, p95 {:.3} ms",
                            total.len(),
                            percentile(&total, 0.5),
                            percentile(&total, 0.95),
                            total.last().copied().unwrap_or_default(),
                            percentile(&input, 0.5),
                            percentile(&input, 0.95)
                        );
                    }
                    match save_window_snapshot(&ui, &dir) {
                        Ok(line) => println!("{line}"),
                        Err(error) => println!("{error}"),
                    }
                    let close = readback
                        .iter()
                        .zip(cpu.iter())
                        .all(|(a, b)| a.abs_diff(*b) <= 2);
                    // Flat points (corners of the page colour) must match the direct CPU raster.
                    let corners = [(4u32, 4u32), (width - 4, 4), (4, _height - 4)];
                    let corners_close = corners.iter().all(|&(x, y)| {
                        let tx = ((f64::from(x) * dpr) as u32).min(gpu_size.0 - 1);
                        let ty = ((f64::from(y) * dpr) as u32).min(gpu_size.1 - 1);
                        let texel = gpu.read_pixel(tx, ty).ok();
                        let cpu_px = canvas_pixel(&logical_rgba, width, x, y);
                        texel.is_some_and(|pixel| {
                            pixel
                                .iter()
                                .zip(cpu_px.iter())
                                .all(|(a, b)| a.abs_diff(*b) <= 2)
                        })
                    });
                    // Evidence, not a gate: GPU (Ganesh) and CPU Skia anti-alias edges
                    // differently; every flat point matches within 2. ADR-042 excludes GPU
                    // screen pixels from pixel parity.
                    match (
                        front.borrow_mut().render_canvas_rgba_at(dpr),
                        gpu.read_pixels(),
                    ) {
                        (Ok((cpu_rgba, cpu_width, cpu_height)), Ok(texture_rgba)) => {
                            if let Ok(png) = pairdraw_desktop::render::encode_rgba_png(
                                &cpu_rgba,
                                cpu_width,
                                cpu_height,
                            ) {
                                let _ = std::fs::write(dir.join("cpu.png"), png);
                            }
                            if let Ok(png) = pairdraw_desktop::render::encode_rgba_png(
                                &texture_rgba,
                                gpu_size.0,
                                gpu_size.1,
                            ) {
                                let _ = std::fs::write(dir.join("texture.png"), png);
                            }
                            let mut max_diff = 0u8;
                            let mut over_two = 0usize;
                            for (a, b) in cpu_rgba.iter().zip(texture_rgba.iter()) {
                                let d = a.abs_diff(*b);
                                max_diff = max_diff.max(d);
                                if d > 2 {
                                    over_two += 1;
                                }
                            }
                            println!(
                                "canvas readback vs direct CPU raster ({cpu_width}x{cpu_height}): flat points within 2; full-frame {over_two} channels >2, max channel diff {max_diff} (GPU vs CPU Skia AA at edges)"
                            );
                        }
                        (Err(error), _) | (_, Err(error)) => {
                            println!("canvas readback comparison failed: {error}");
                        }
                    }
                    if !state.scale_ok {
                        println!("CHECK FAILED: the scale change did not reallocate and redraw");
                    }
                    state.passed = close && corners_close && resized && state.scale_ok;
                    println!("CHECK {}", if state.passed { "ok" } else { "FAILED" });
                    let _ = slint::quit_event_loop();
                    return;
                }
                // The first third drags from the middle of the canvas (a layer moves, or a
                // marquee grows), so those frames draw the page and the overlays of a drag;
                // then the viewport moves a little every frame so each frame draws the page.
                let drag_end = check_frames / 3 - 1;
                if state.frames <= drag_end {
                    let mut app = front.borrow_mut();
                    let (x, y) = (app.viewport.width / 2.0, app.viewport.height / 2.0);
                    let step = state.frames as f64;
                    let kind = match state.frames {
                        0 => pairdraw_desktop::PointerKind::Down,
                        f if f == drag_end => pairdraw_desktop::PointerKind::Up,
                        _ => pairdraw_desktop::PointerKind::Move,
                    };
                    let modifiers = pairdraw_desktop::Modifiers::default();
                    let input_start = Instant::now();
                    if let Err(error) = app.pointer(kind, x + step * 2.0, y + step, 0, modifiers) {
                        state.failed = Some(error);
                    }
                    state.input_ms = input_start.elapsed().as_secs_f64() * 1000.0;
                    if kind == pairdraw_desktop::PointerKind::Up {
                        // The readback compares the page alone: no selection or hover is left; the moved
                        // layer stays where the drag put it, in both rasters.
                        app.editor.clear_selection();
                        let App { editor, input, .. } = &mut *app;
                        input.leave(editor);
                        app.dirty = true;
                    }
                } else if let Some((_, ms, _)) = panel {
                    state.input_ms = ms;
                } else {
                    state.input_ms = 0.0;
                    front.borrow_mut().pan(1.0, 0.5);
                }
                state.redraw(&ui);
                if let Some((field, ms, drawn)) = panel {
                    let draw = state.times[drawn.min(state.times.len())..].iter().sum::<f64>();
                    if let Some(field_name) = field {
                        state.typing_times.push((field_name, ms, draw));
                    } else {
                        state.slider_times.push((ms, draw));
                    }
                }
                if state.frames == drag_end {
                    state.drag_draws = Some(state.times.len());
                }
                state.frames += 1;
            },
        );
    }

    if check_dir.is_some() {
        // A thread of its own: it also ends a check whose event loop is stuck.
        std::thread::spawn(|| {
            std::thread::sleep(CHECK_LIMIT);
            println!(
                "CHECK FAILED: not finished within {} s",
                CHECK_LIMIT.as_secs()
            );
            std::process::exit(1);
        });
    }

    let services_timer = slint::Timer::default();
    if check_dir.is_none() {
        let mut rest = pairdraw_desktop::memory::Rest::default();
        services_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(500),
            move || {
                rest.look();
                windows::tick_services(Instant::now());
            },
        );
    }

    #[cfg(target_os = "macos")]
    if !pairdraw_desktop::open_files::install() {
        eprintln!("Files opened from other apps do not reach this one.");
    }
    #[cfg(target_os = "macos")]
    slint::Timer::single_shot(std::time::Duration::ZERO, || {
        if !pairdraw_desktop::reopen::install() {
            eprintln!("The Dock icon cannot open a window again.");
        }
        if !pairdraw_desktop::terminate::install() {
            eprintln!("Quitting from the Dock does not ask for unsaved documents.");
        }
        if !pairdraw_desktop::update_menu::install() {
            eprintln!("The application menu has no Check for Updates….");
        }
    });
    if let Some(ui) = ui.upgrade() {
        ui.show().map_err(|error| format!("window: {error}"))?;
    }
    if check_dir.is_none() {
        shell::takeover::start(takeover);
        shell::update::check_at_start();
    }
    // A closed window does not end the app: the last answer to a quit does (`windows.rs`).
    slint::run_event_loop_until_quit().map_err(|error| format!("event loop: {error}"))?;
    pairdraw_desktop::shell::stop_mcp_server();
    let passed = shared.borrow().passed;
    if check_dir.is_some() && !passed {
        return Err("the desktop check failed".to_owned());
    }
    if check_dir.is_none()
        && let Some(error) = shared.borrow_mut().failed.take()
    {
        return Err(error);
    }
    Ok(())
}

/// Builds one editor window with its own tabs, canvas and shell; it shows Home, or `file` in
/// front of it. The caller registers and shows it.
fn build_gui_window(
    label: &str,
    size: (f64, f64),
    theme: Option<AppTheme>,
    storage: LocalStorage,
    stores: Option<AppStores>,
    file: Option<&str>,
    check_dir: Option<&std::path::Path>,
) -> Result<(EditorWindow, Rc<RefCell<Shared>>), String> {
    let ui = Rc::new(MainWindow::new().map_err(|error| format!("window: {error}"))?);
    // macOS draws the window's buttons over the top bar (`titleBarStyle: Overlay`), so the bar
    // keeps their room free (`ps-[84px]`).
    ui.set_controls_over_bar(cfg!(target_os = "macos"));
    ui.set_show_actions(true);
    ui.window()
        .set_size(slint::LogicalSize::new(size.0 as f32, size.1 as f32));
    let theme = theme.unwrap_or_else(|| {
        storage
            .get(app_documents::preferences::THEME_STORAGE_KEY)
            .and_then(|name| AppTheme::from_name(&name))
            .unwrap_or(AppTheme::Dark)
    });
    let interface_theme = shell::interface_theme(shell::resolve_theme(theme, &ui));
    let workspace = Rc::new(RefCell::new(pairdraw_desktop::open_workspace(
        storage,
        file,
        size,
        interface_theme,
    )?));
    if let Some(stores) = stores {
        workspace.borrow_mut().use_stores(stores);
    }
    let shared = Rc::new(RefCell::new(Shared {
        workspace: Rc::clone(&workspace),
        gpu: None,
        device: None,
        queue: None,
        dpr: 1.0,
        frames: 0,
        times: Vec::new(),
        passed: false,
        failed: None,
        check_dir: check_dir.map(std::path::Path::to_owned),
        resize_from: None,
        idle_ticks: 0,
        idle_draws: None,
        drag_draws: None,
        shown_at: None,
        burst_from: None,
        quiet: (0, 0),
        burst_pictures: Vec::new(),
        spans: Vec::new(),
        input_ms: 0.0,
        screen_ms: 0.0,
        scale_checked: false,
        scale_ok: false,
        typing_times: Vec::new(),
        slider_times: Vec::new(),
    }));

    let redraw: Rc<dyn Fn()> = {
        let shared = Rc::clone(&shared);
        let ui_weak = ui.as_weak();
        Rc::new(move || {
            if let Some(ui) = ui_weak.upgrade() {
                // The window check times each draw with the input before it.
                if shared.borrow().check_dir.is_some() {
                    shared.borrow_mut().redraw(&ui);
                } else {
                    ask_for_picture(&shared, &ui);
                }
            }
        })
    };
    let shell = shell::install(
        &ui,
        Rc::clone(&workspace),
        Rc::clone(&redraw),
        theme,
        DEFAULT_ACCENT,
        Box::new(shell::SystemFilePicker),
    );
    {
        // The canvas region changed size: the editor in front and the texture follow.
        let shared = Rc::clone(&shared);
        let workspace = Rc::clone(&workspace);
        let ui_weak = ui.as_weak();
        let shell = Rc::downgrade(&shell);
        ui.on_resized(move |width, height| {
            workspace
                .borrow_mut()
                .set_canvas_size(width as f64, height as f64);
            if let Some(ui) = ui_weak.upgrade() {
                let mut state = shared.borrow_mut();
                state.resize_gpu(&ui);
                state.redraw(&ui);
            }
            if let Some(shell) = shell.upgrade()
                && let Ok(shell) = shell.try_borrow()
            {
                shell.refresh_panes();
            }
        });
    }

    let drawn = Rc::new(std::cell::Cell::new(false));
    {
        let shared = Rc::clone(&shared);
        let ui_weak = ui.as_weak();
        let drawn = Rc::clone(&drawn);
        #[cfg(not(target_os = "macos"))]
        let mut pace = pairdraw_desktop::graphics::Pace::default();
        ui.window()
            .set_rendering_notifier(move |rendering, api| {
                #[cfg(not(target_os = "macos"))]
                if let (
                    slint::RenderingState::BeforeRendering,
                    slint::GraphicsAPI::WGPU30 { device, queue, .. },
                ) = (&rendering, api)
                {
                    pace.before_picture(device, queue);
                }
                if matches!(rendering, slint::RenderingState::AfterRendering) {
                    drawn.set(true);
                    memory::picture_drawn();
                }
                if matches!(rendering, slint::RenderingState::BeforeRendering)
                    && let Some(ui) = ui_weak.upgrade()
                    && let Ok(mut state) = shared.try_borrow_mut()
                {
                    // The picture that begins shows it.
                    if state.draw(&ui) {
                        let before = state.shown_at.replace(Instant::now());
                        // A Mac's display clock (`frame_throttle/apple_display_link.rs` of Slint)
                        // stops after a picture nothing follows, and misses one when it starts
                        // again. It keeps running while changes come one after another; the one
                        // picture too many is the last of them.
                        if cfg!(target_os = "macos")
                            && before.is_some_and(|at| at.elapsed() < ONE_AFTER_ANOTHER)
                        {
                            ui.window().request_redraw();
                        }
                    }
                }
                let (
                    slint::RenderingState::RenderingSetup,
                    slint::GraphicsAPI::WGPU30 { device, queue, .. },
                ) = (rendering, api)
                else {
                    return;
                };
                let Some(ui) = ui_weak.upgrade() else { return };
                let mut state = shared.borrow_mut();
                state.device = Some(device.clone());
                state.queue = Some(queue.clone());
                state.dpr = f64::from(ui.window().scale_factor());
                let physical = state.canvas_physical(&ui);
                let logical_width = f64::from(ui.get_canvas_width());
                let logical_height = f64::from(ui.get_canvas_height());
                if logical_width > 0.0 && logical_height > 0.0 {
                    state
                        .workspace
                        .borrow_mut()
                        .set_canvas_size(logical_width, logical_height);
                }
                state.gpu = None;
                state.resize_gpu_at(&ui, physical);
                state.redraw(&ui);
            })
            .map_err(|error| format!("rendering notifier: {error}"))?;
    }

    {
        let shared = Rc::downgrade(&shared);
        let ui_weak = ui.as_weak();
        ui.global::<pairdraw_desktop::StatesUi>().on_retry(move || {
            if let (Some(shared), Some(ui)) = (shared.upgrade(), ui_weak.upgrade())
                && let Ok(mut state) = shared.try_borrow_mut()
            {
                state.retry_canvas(&ui);
            }
        });
    }
    shell.borrow_mut().set_loading_screen(true);
    shell.borrow_mut().read_after_first_picture(drawn);
    shell.borrow_mut().start_learning();

    // A display's backing scale can change without a logical resize (moving between monitors):
    // Slint's winit adapter exposes the winit event before it handles it, so the texture is
    // reallocated on that event instead of polling.
    {
        let shared = Rc::clone(&shared);
        let ui_weak = ui.as_weak();
        let shell = Rc::downgrade(&shell);
        let label = label.to_owned();
        let drag = file_drag::FileDrag::new(ui.as_weak(), std::rc::Weak::clone(&shell));
        ui.window().on_winit_window_event(move |_, event| {
            if let Some(shell) = shell.upgrade() {
                shell::nudge_window_event(&shell, event);
            }
            drag.event(event);
            if let winit::event::WindowEvent::ScaleFactorChanged { scale_factor, .. } = event
                && let Some(ui) = ui_weak.upgrade()
            {
                shared.borrow_mut().apply_scale(&ui, *scale_factor);
            }
            if let winit::event::WindowEvent::Focused(true) = event {
                windows::focused(&label);
            }
            if let Some(ui) = ui_weak.upgrade() {
                shell::tooltip_window_event(&ui, event);
                if pairdraw_desktop::window_buttons::moved_by(event) {
                    // Once the system is done with the event itself.
                    let ui = ui.as_weak();
                    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                        if let Some(ui) = ui.upgrade() {
                            pairdraw_desktop::window_buttons::place(&ui);
                        }
                    });
                }
            }
            if let winit::event::WindowEvent::ModifiersChanged(modifiers) = event
                && let Some(shell) = shell.upgrade()
            {
                shell
                    .borrow_mut()
                    .follow_modifiers(shell::keys::Held::from_winit(modifiers.state()));
            }
            if let winit::event::WindowEvent::KeyboardInput { event, .. } = event
                && let (Some(ui), Some(shell)) = (ui_weak.upgrade(), shell.upgrade())
                && shell::keys::before_key(&ui, &shell, &shell::keys::KeyInput::from_winit(event))
            {
                return EventResult::PreventDefault;
            }
            if let winit::event::WindowEvent::Focused(false) = event
                && let Some(shell) = shell.upgrade()
            {
                shell.borrow_mut().window_blur();
            }
            if let winit::event::WindowEvent::Occluded(true) = event
                && let Some(shell) = shell.upgrade()
            {
                shell.borrow_mut().window_hide();
            }
            // An input method composing into a text layer: the canvas shows the composition
            // inline, as TS does, instead of the hidden field.
            if let winit::event::WindowEvent::Ime(ime) = event
                && let Some(shell) = shell.upgrade()
                && shell::handle_winit_ime(&shell, ime)
            {
                return EventResult::PreventDefault;
            }
            EventResult::Propagate
        });
    }

    let window = EditorWindow {
        label: label.to_owned(),
        window: ui,
        workspace,
        shell,
    };
    Ok((window, shared))
}

/// The app's windows on winit (`WindowHost`).
struct GuiHost {
    size: (f64, f64),
}

impl windows::WindowHost for GuiHost {
    fn build(&self, label: &str) -> Result<EditorWindow, String> {
        // Every window shares the app's stores; the first one opened them.
        let (storage, stores) = windows::front().or_else(windows::parked).map_or_else(
            || (LocalStorage::system(), AppStores::system()),
            |window| {
                let workspace = window.workspace.borrow();
                (workspace.storage.clone(), workspace.stores())
            },
        );
        let (window, _) =
            build_gui_window(label, self.size, None, storage, Some(stores), None, None)?;
        window
            .window
            .show()
            .map_err(|error| format!("window: {error}"))?;
        Ok(window)
    }

    fn focus(&self, window: &EditorWindow) {
        // On a Mac the windows hear of the new focus within the call, and the one that loses it may be the one that
        // called, with its shell busy.
        let window = Rc::downgrade(&window.window);
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            let Some(window) = window.upgrade() else {
                return;
            };
            window.window().set_minimized(false);
            window.window().with_winit_window(|winit| {
                winit.set_visible(true);
                winit.focus_window();
            });
        });
    }

    fn destroy(&self, window: EditorWindow) {
        // Its menu or close button may have called: Slint still reads the window until that
        // event is handled.
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            let _ = window.window.hide();
        });
    }

    fn park(&self, window: &EditorWindow) {
        let window = window.clone();
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            window
                .window
                .window()
                .with_winit_window(|winit| winit.set_visible(false));
        });
    }

    fn keeps_running(&self) -> bool {
        windows::keeps_running_after_last_window(cfg!(target_os = "macos"), None)
    }

    fn exit(&self) {
        let _ = slint::quit_event_loop();
    }
}

/// macOS: the content runs under a transparent, title-less title bar, as the Tauri window's
/// `titleBarStyle: Overlay` with `hiddenTitle` does.
fn window_attributes(
    attributes: winit::window::WindowAttributes,
) -> winit::window::WindowAttributes {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::WindowAttributesExtMacOS as _;
        attributes
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true)
    }
    #[cfg(not(target_os = "macos"))]
    {
        attributes
    }
}

fn random_uuid_bytes() -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).expect("the OS random source");
    bytes
}

fn main() {
    // Read from the finished program when it is packed.
    std::hint::black_box(&desktop_services::DATA_MARK);
    pairdraw_desktop::xkb::ensure();
    pairdraw_desktop::stack::make_room();
    // `args()` panics on a name that is not UTF-8, which Linux allows.
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned());
    let options = match parse_args(args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let result = if let Some((a, b)) = options.compare.as_ref() {
        run_compare(a, b)
    } else if let Some((out, state)) = options.shot.as_ref() {
        run_shot(&options, out, state).and_then(|()| print_texts(&options))
    } else if options.headless_raster.is_some() {
        run_headless(&options)
    } else {
        run_gui(&options)
    };
    if let Err(error) = result {
        eprintln!("{error}");
        pairdraw_desktop::end::end_process(1);
    }
    pairdraw_desktop::end::end_process(0)
}

#[cfg(test)]
mod tests {
    use super::parse_args;

    fn parsed(args: &[&str]) -> Result<Vec<String>, String> {
        parse_args(args.iter().map(|arg| (*arg).to_owned())).map(|options| options.files)
    }

    #[test]
    fn a_launch_takes_every_file_it_is_given() {
        assert_eq!(
            parsed(&["/a/Menu.fig", "--theme", "dark", "/a/Poster.pen"]),
            Ok(vec!["/a/Menu.fig".to_owned(), "/a/Poster.pen".to_owned()])
        );
        // A picture is of one document.
        assert_eq!(
            parsed(&[
                "--headless-raster",
                "/a/out.png",
                "/a/Menu.fig",
                "/a/Poster.pen"
            ]),
            Err("Unexpected argument: /a/Poster.pen".to_owned())
        );
    }

    /// `%f` would start the app once for each picked file.
    #[test]
    fn the_file_manager_hands_over_all_picked_files_at_once() {
        for entry in [
            include_str!("../packaging/linux/release.desktop"),
            include_str!("../packaging/linux/engineer.badry.pairdraw.native.desktop"),
        ] {
            let run = entry
                .lines()
                .find(|line| line.starts_with("Exec="))
                .expect("Exec");
            assert!(run.ends_with(" %F"), "{run}");
        }
    }
}
