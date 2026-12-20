//! Slice U0 of the native app (`docs/specs/rust-native-ui.md`): the `rust/desktop` skeleton. An
//! empty Slint 1.19.1 shell around a canvas that draws the open `.pen`/`.fig` page with
//! `rust/renderer`, pans and zooms with the TS viewport transform, and can run headless on
//! Slint's testing backend with a CPU raster of the canvas (`render_viewport_png`).

mod command_labels;
pub mod document;
pub mod fuzzy;
pub mod menu;
pub mod render;
pub mod shell;
pub mod storage;
pub mod workspace;
pub use core_editor::e3::viewport;

use std::cell::RefCell;
use std::rc::Rc;

use document::Document;
use render::{CanvasRender, encode_rgba_png};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use viewport::{Viewport, WheelInput, WheelStepper};

slint::include_modules!();

/// The top bar's height (`ShellTopBar`: `h-11`), above the canvas region.
pub const TOP_BAR_HEIGHT: f64 = 44.0;

/// The editor session of one open document: the graph, the editor state over it, the viewport
/// and the Skia renderer. Document state stays in `shared/core-editor` (ADR-028); U0 sends no
/// commands yet, so the graph is only read.
pub struct App {
    pub document: Document,
    pub editor: core_editor::Editor,
    pub page_id: JsString,
    pub viewport: Viewport,
    stepper: WheelStepper,
    pub render: CanvasRender,
    pub dirty: bool,
    /// The viewport at the start of a pinch gesture (`ScaleRotateGestureHandler`).
    pinch_base: Option<Viewport>,
    /// The file the document was opened from or last saved to.
    pub path: Option<String>,
    /// `undo.changes()` when the document was opened or last saved: `hasUnsavedChanges()` is a
    /// history change since then.
    saved_changes: u64,
}

impl App {
    /// Opens `path` and fits its first page into a `width`×`height` logical canvas, as the TS
    /// app's `zoomToFit` does on open. `theme` is the app's resolved interface theme, which the
    /// editor gets as the TS session does (`state.theme`): a first page with no stored background
    /// takes that theme's default page background.
    pub fn open(
        path: &str,
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        let document = Document::open(path)?;
        let mut app = App::with_document(document, width, height, theme)?;
        app.path = Some(path.to_owned());
        Ok(app)
    }

    /// A new empty design (`createDocumentTab('design')`) in a `width`×`height` canvas.
    pub fn blank(
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        App::with_document(Document::blank()?, width, height, theme)
    }

    fn with_document(
        mut document: Document,
        width: f64,
        height: f64,
        theme: Option<core_editor::e3::InterfaceTheme>,
    ) -> Result<App, String> {
        let page_id = document
            .first_page()
            .ok_or_else(|| "Document has no pages.".to_owned())?;
        let mut render = CanvasRender::new();
        render.prepare(document.graph(), &page_id)?;
        // `prepareForExport`: layout runs again with the resolved faces' measurer, so the
        // geometry the canvas draws is the exported geometry.
        if let Some(host) = render.font_host() {
            let measurer = host.install();
            let mut layout_state = core_editor::layout::State::default();
            let _ = core_editor::layout::compute_all_layouts(
                &mut layout_state,
                document.graph_mut(),
                Some(&page_id),
            );
            drop(measurer);
        }
        let editor = core_editor::Editor::new_with_theme(document.graph_mut(), theme)?;
        let mut viewport = Viewport::new(width, height);
        viewport.zoom_to_fit(document.graph(), &page_id);
        let mut app = App {
            document,
            editor,
            page_id,
            viewport,
            stepper: WheelStepper::new(viewport::WheelPlatform::current()),
            render,
            dirty: true,
            pinch_base: None,
            path: None,
            saved_changes: 0,
        };
        app.saved_changes = app.editor.undo.changes();
        app.sync_editor_view();
        Ok(app)
    }

    /// `hasUnsavedChanges()`: the history changed since the document was opened or saved.
    pub fn has_unsaved_changes(&self) -> bool {
        self.editor.undo.changes() != self.saved_changes
    }

    /// `isBlankDocument()`: a new design nobody has edited or saved.
    pub fn is_blank(&self) -> bool {
        self.path.is_none() && self.editor.undo.changes() == 0 && !self.has_unsaved_changes()
    }

    /// The document's pages as the tab registry keeps them, and the page in front.
    pub fn page_refs(&self) -> Vec<app_documents::PageRef> {
        let graph = self.document.graph();
        graph
            .get_pages(false)
            .into_iter()
            .map(|id| app_documents::PageRef {
                name: graph
                    .node(&id)
                    .and_then(|node| node.name.value().map(|name| name.spelled()))
                    .unwrap_or_default(),
                id: id.spelled(),
            })
            .collect()
    }

    /// `createShape('RECTANGLE', x, y, w, h)` on the shown page: one history change.
    pub fn add_rectangle(&mut self, x: f64, y: f64, width: f64, height: f64) -> Result<(), String> {
        let App {
            document, editor, ..
        } = self;
        editor.create_shape(
            document.graph_mut(),
            "RECTANGLE",
            x,
            y,
            width,
            height,
            None,
            None,
        )?;
        self.dirty = true;
        Ok(())
    }

    /// Writes the document to `path` as a `.fig` (or `.pen` for a `.pen` path) through
    /// `desktop-services`' atomic writer, and marks it saved.
    pub fn save_to(&mut self, path: &str) -> Result<(), String> {
        let format = if path.to_ascii_lowercase().ends_with(".pen") {
            "pen"
        } else {
            "fig"
        };
        let name = app_documents::files::document_name_from_fig_path(path);
        let (bytes, _warnings) = core_editor::e9::write_document_bytes(
            self.document.graph_mut(),
            format,
            Some(&format!("{name}.{format}")),
        )?;
        app_documents::files::write_document_bytes(path, &bytes).map_err(|error| error.message)?;
        self.path = Some(path.to_owned());
        self.saved_changes = self.editor.undo.changes();
        Ok(())
    }

    /// `state.pageColor`: the colour the shown page draws behind its layers.
    pub fn page_color(&self) -> scene_graph::types::Color {
        pairdraw_renderer::export::page_color(self.document.graph(), &self.page_id)
    }

    /// Copies the viewport into the editor's view after a shell command moved it.
    pub fn sync_view(&mut self) {
        self.sync_editor_view();
    }

    fn sync_editor_view(&mut self) {
        let place = &mut self.editor.view.place;
        place.pan_x = self.viewport.pan_x;
        place.pan_y = self.viewport.pan_y;
        place.zoom = self.viewport.zoom;
    }

    /// A window resize: the logical canvas size changes, the view stays where it is.
    pub fn set_size(&mut self, width: f64, height: f64) {
        self.viewport.set_size(width, height);
        self.dirty = true;
    }

    /// A DOM wheel event at canvas point `(x, y)` in logical pixels, with DOM `deltaX`/`deltaY`
    /// (positive scrolls down/right). `control` and `meta` are the platform keys as Slint
    /// reports them: on macOS Slint maps ⌘ to `control` and ⌃ to `meta`, while the DOM's
    /// `metaKey` is ⌘ and `ctrlKey` is ⌃.
    #[expect(
        clippy::too_many_arguments,
        reason = "the Slint scroll-event callback's point, delta and modifier flags"
    )]
    pub fn wheel(
        &mut self,
        x: f64,
        y: f64,
        delta_x: f64,
        delta_y: f64,
        control: bool,
        meta: bool,
        shift: bool,
    ) {
        let (ctrl_key, meta_key) = if cfg!(target_os = "macos") {
            (meta, control)
        } else {
            (control, meta)
        };
        let event = WheelInput {
            delta_x,
            delta_y,
            delta_mode: 0.0,
            ctrl_key,
            meta_key,
            shift_key: shift,
            wheel_delta_x: None,
            wheel_delta_y: None,
            time_stamp: 0.0,
        };
        viewport::apply_wheel(&mut self.viewport, &mut self.stepper, &event, x, y);
        self.sync_editor_view();
        self.dirty = true;
    }

    /// A Slint `scroll-event` at canvas point `(x, y)`. Slint's `delta-x`/`delta-y` are the
    /// opposite sign of the DOM's `deltaX`/`deltaY` (winit/Wayland deliver wheel-up as positive,
    /// DOM wheel-down as positive; `scrollview.slint` adds `delta-y` to content-y), so they are
    /// negated into the DOM convention `viewport.ts` and `wheel.ts` use.
    #[expect(
        clippy::too_many_arguments,
        reason = "the Slint scroll-event callback's point, delta and modifier flags"
    )]
    pub fn scroll_event(
        &mut self,
        x: f64,
        y: f64,
        slint_delta_x: f64,
        slint_delta_y: f64,
        control: bool,
        meta: bool,
        shift: bool,
    ) {
        self.wheel(x, y, -slint_delta_x, -slint_delta_y, control, meta, shift);
    }

    /// A pinch gesture starts: remember the viewport it started from.
    pub fn gesture_started(&mut self) {
        self.pinch_base = Some(self.viewport);
    }

    /// A pinch moves: the cumulative `scale` zooms about the gesture's center, keeping the scene
    /// point that was under the center at the start there (as the TS viewport's zoom about a
    /// point does).
    pub fn gesture_updated(&mut self, scale: f64, center_x: f64, center_y: f64) {
        let Some(base) = self.pinch_base else { return };
        let mut next = base;
        next.gesture_zoom(base.zoom, scale, 1.0, center_x, center_y);
        if next == self.viewport {
            return;
        }
        self.viewport = next;
        self.sync_editor_view();
        self.dirty = true;
    }

    /// A pinch gesture ended or was cancelled: the view stays where the gesture left it.
    pub fn gesture_ended(&mut self) {
        self.pinch_base = None;
    }

    /// Zooms to 100% about the canvas centre (the flow helper of U0).
    pub fn zoom_to_100(&mut self) {
        self.viewport.zoom_to_100();
        self.sync_editor_view();
        self.dirty = true;
    }

    /// Pans by a screen delta.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.viewport.pan(dx, dy);
        self.sync_editor_view();
        self.dirty = true;
    }

    pub fn graph(&self) -> &Graph {
        self.document.graph()
    }

    /// The CPU raster of the canvas at the current viewport, one pixel per logical pixel (for the
    /// GPU texture's readback comparison).
    pub fn render_canvas_rgba(&mut self) -> Result<(Vec<u8>, u32, u32), String> {
        self.render_canvas_rgba_at(1.0)
    }

    /// The direct CPU canvas raster at `pixel_scale` pixels per logical pixel (the same draw as
    /// the GPU canvas).
    pub fn render_canvas_rgba_at(
        &mut self,
        pixel_scale: f64,
    ) -> Result<(Vec<u8>, u32, u32), String> {
        let App {
            document,
            render,
            page_id,
            viewport,
            ..
        } = self;
        render.raster_rgba(document.graph(), page_id, viewport, pixel_scale)
    }

    /// The renderer's raster path for the viewport (the headless canvas raster): the canvas's
    /// own page-colour clear and viewport matrix drawn on the renderer's supersampled raster
    /// surface and downsampled, as `export -f png` draws the same page region. Returns RGBA
    /// pixels and their size.
    pub fn render_viewport_rgba(&mut self) -> Result<(Vec<u8>, u32, u32), String> {
        let png = self.render_viewport_png()?;
        let (_, image) = core_export::decode_raster(&png)?;
        Ok((image.data, image.width, image.height))
    }

    /// The headless canvas raster at the current viewport, PNG encoded.
    pub fn render_viewport_png(&mut self) -> Result<Vec<u8>, String> {
        let App {
            document,
            render,
            page_id,
            viewport,
            ..
        } = self;
        render.raster_viewport_png(document.graph_mut(), page_id, viewport)
    }

    /// Shows the page's export region at zoom 1: the content bounds of its non-slice children,
    /// rounded up to whole pixels, so the canvas has the same pixels as `export -f png` of the
    /// page (raster/render.ts:349).
    pub fn show_export_region(&mut self) -> Result<(), String> {
        let page_children: Vec<JsString> = self
            .graph()
            .node(&self.page_id)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|id| {
                self.graph()
                    .node(id)
                    .and_then(|node| node.type_.value().copied())
                    .is_none_or(|kind| kind != scene_graph::types::NodeType::Slice)
            })
            .collect();
        let Some(bounds) = pairdraw_renderer::export::compute_content_bounds(
            self.document.graph_mut(),
            &page_children,
        )?
        else {
            return Err("Nothing to export.".to_owned());
        };
        let width = (bounds.max_x - bounds.min_x).ceil().max(1.0);
        let height = (bounds.max_y - bounds.min_y).ceil().max(1.0);
        self.show_region(bounds.min_x, bounds.min_y, width, height);
        Ok(())
    }

    /// Moves the viewport for the fixture comparison: zoom 1 and the page region starting at
    /// `(min_x, min_y)` filling the `width`×`height` canvas.
    pub fn show_region(&mut self, min_x: f64, min_y: f64, width: f64, height: f64) {
        self.viewport = Viewport {
            pan_x: -min_x,
            pan_y: -min_y,
            zoom: 1.0,
            width,
            height,
        };
        self.sync_editor_view();
        self.dirty = true;
    }
}

struct Headless {
    workspace: Rc<RefCell<workspace::Workspace>>,
    window: Rc<MainWindow>,
    shell: Rc<RefCell<shell::Shell>>,
}

thread_local! {
    static HEADLESS: RefCell<Option<Headless>> = const { RefCell::new(None) };
}

/// Installs Slint's testing backend with the software renderer (once per process).
fn init_testing_backend() -> Result<(), String> {
    use std::sync::LazyLock;
    static INIT: LazyLock<Result<(), String>> = LazyLock::new(|| {
        let options = i_slint_backend_testing::TestingBackendOptions {
            renderer_name: Some("software".into()),
            mock_time: true,
            threading: true,
        };
        slint::platform::set_platform(Box::new(i_slint_backend_testing::TestingBackend::new(
            options,
        )))
        .map_err(|error| format!("testing backend: {error}"))
    });
    INIT.clone()
}

/// The window image of a headless canvas raster (RGBA8888, premultiplied, opaque background).
fn raster_image(rgba: &[u8], width: u32, height: u32) -> slint::Image {
    let buffer =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice::<u8>(rgba, width, height);
    slint::Image::from_rgba8_premultiplied(buffer)
}

/// Draws the front document into the window's canvas image; Home leaves it empty.
fn refresh_headless_window(headless: &Headless) -> Result<(Vec<u8>, u32, u32), String> {
    let Some(app) = headless.workspace.borrow().active_app() else {
        headless.window.set_canvas(slint::Image::default());
        return Err("no document is in front".to_owned());
    };
    let (rgba, width, height) = app.borrow_mut().render_viewport_rgba()?;
    headless
        .window
        .set_canvas(raster_image(&rgba, width, height));
    Ok((rgba, width, height))
}

/// Redraws the headless window's canvas image from the CPU raster.
fn refresh_headless() {
    HEADLESS.with(|slot| {
        if let Some(current) = slot.borrow().as_ref() {
            let _ = refresh_headless_window(current);
        }
    });
}

/// Wires the canvas events of `window` (scroll, resize, pinch) to the document in front.
pub fn connect_canvas(
    window: &MainWindow,
    workspace: &Rc<RefCell<workspace::Workspace>>,
    redraw: Rc<dyn Fn()>,
) {
    let front = {
        let workspace = Rc::downgrade(workspace);
        move || {
            workspace
                .upgrade()
                .and_then(|workspace| workspace.borrow().active_app())
        }
    };
    {
        let front = front.clone();
        let redraw = Rc::clone(&redraw);
        window.on_scroll(move |x, y, dx, dy, control, meta, shift| {
            if let Some(app) = front() {
                app.borrow_mut().scroll_event(
                    x as f64, y as f64, dx as f64, dy as f64, control, meta, shift,
                );
                redraw();
            }
        });
    }
    {
        let workspace = Rc::downgrade(workspace);
        window.on_resized(move |width, height| {
            if let Some(workspace) = workspace.upgrade() {
                workspace
                    .borrow_mut()
                    .set_canvas_size(width as f64, height as f64);
            }
        });
    }
    {
        let front = front.clone();
        window.on_gesture_started(move || {
            if let Some(app) = front() {
                app.borrow_mut().gesture_started();
            }
        });
    }
    {
        let front = front.clone();
        window.on_gesture_updated(move |scale, x, y| {
            if let Some(app) = front() {
                app.borrow_mut()
                    .gesture_updated(scale as f64, x as f64, y as f64);
                redraw();
            }
        });
    }
    window.on_gesture_ended(move || {
        if let Some(app) = front() {
            app.borrow_mut().gesture_ended();
        }
    });
}

/// A window's workspace: Home pinned first, then `path` in front when one is given.
pub fn open_workspace(
    storage: storage::LocalStorage,
    path: Option<&str>,
    canvas: (f64, f64),
    theme: core_editor::e3::InterfaceTheme,
) -> Result<workspace::Workspace, String> {
    let mut workspace = workspace::Workspace::new(storage, canvas);
    workspace.theme = Some(theme);
    workspace.show_home();
    if let Some(path) = path {
        workspace.open_path(path)?;
    }
    Ok(workspace)
}

/// Headless mode: runs the same `MainWindow` on `i-slint-backend-testing` for `path`, at a
/// `width`×`height` logical window (the top bar and the canvas region under it), and draws the
/// canvas with the CPU raster path.
pub fn open_headless(path: &str, width: f64, height: f64) -> Result<(), String> {
    open_headless_with(path, width, height, ui_theme::theme::AppTheme::Dark)
}

/// [`open_headless`] with a theme setting.
pub fn open_headless_with(
    path: &str,
    width: f64,
    height: f64,
    theme: ui_theme::theme::AppTheme,
) -> Result<(), String> {
    open_headless_session(
        Some(path),
        width,
        height,
        theme,
        storage::LocalStorage::memory(),
    )
}

/// The headless window over `storage` (the stored preferences, recent files and theme), with
/// `path` open in front of Home, or Home alone.
pub fn open_headless_session(
    path: Option<&str>,
    width: f64,
    height: f64,
    theme: ui_theme::theme::AppTheme,
    storage: storage::LocalStorage,
) -> Result<(), String> {
    init_testing_backend()?;
    let window = Rc::new(MainWindow::new().map_err(|error| format!("window: {error}"))?);
    // The testing backend has no native menu bar; the shortcuts reach the canvas instead.
    window.global::<MenuModel>().set_native_menu(false);
    window
        .window()
        .set_size(slint::LogicalSize::new(width as f32, height as f32));
    let canvas_height = (height - TOP_BAR_HEIGHT).max(1.0);
    let interface_theme = shell::interface_theme(shell::resolve_theme(theme, &window));
    let workspace = Rc::new(RefCell::new(open_workspace(
        storage,
        path,
        (width, canvas_height),
        interface_theme,
    )?));
    connect_canvas(&window, &workspace, Rc::new(refresh_headless));
    let shell = shell::install(
        &window,
        Rc::clone(&workspace),
        Rc::new(refresh_headless),
        theme,
        ui_theme::accent::DEFAULT_ACCENT,
        Box::new(shell::NoFilePicker),
    );
    window.invoke_focus_canvas();
    HEADLESS.with(|slot| {
        *slot.borrow_mut() = Some(Headless {
            workspace: Rc::clone(&workspace),
            window: Rc::clone(&window),
            shell,
        });
    });
    refresh_headless();
    Ok(())
}

/// The headless window's shell (palette, toasts, menu state, command dispatch).
pub fn headless_shell() -> Option<Rc<RefCell<shell::Shell>>> {
    HEADLESS.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|headless| Rc::clone(&headless.shell))
    })
}

/// The canvas region of the headless window in logical pixels: `(x, y, width, height)`.
pub fn headless_canvas_region() -> Option<(f64, f64, f64, f64)> {
    headless_window().map(|window| {
        (
            f64::from(window.get_canvas_x()),
            f64::from(window.get_canvas_y()),
            f64::from(window.get_canvas_width()),
            f64::from(window.get_canvas_height()),
        )
    })
}

/// The whole headless window (shell and canvas) at `scale` pixels per logical pixel, PNG encoded.
pub fn snapshot_headless(scale: f32) -> Result<Vec<u8>, String> {
    let window = headless_window().ok_or_else(|| "no headless document is open".to_owned())?;
    let logical = window
        .window()
        .size()
        .to_logical(window.window().scale_factor());
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
    // The testing backend stores the physical size it is given and reports it as logical; the
    // window item then gets its logical size back through a `Resized` event.
    window.window().set_size(logical.to_physical(scale));
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::Resized { size: logical });
    refresh_headless();
    let shot = window
        .window()
        .take_snapshot()
        .map_err(|error| format!("snapshot: {error}"))?;
    encode_rgba_png(shot.as_bytes(), shot.width(), shot.height())
}

/// The headless canvas raster at the current viewport, PNG encoded, for the flow interpreter.
/// The window's image is refreshed from the same CPU raster.
pub fn render_viewport_png() -> Result<Vec<u8>, String> {
    init_testing_backend()?;
    let rendered = HEADLESS.with(|slot| {
        let borrow = slot.borrow();
        let headless = borrow
            .as_ref()
            .ok_or_else(|| "no headless document is open".to_owned())?;
        refresh_headless_window(headless)
    })?;
    let (rgba, width, height) = rendered;
    encode_rgba_png(&rgba, width, height)
}

/// Drives a Slint `scroll-event` on the headless window (the flow interpreter's zoom and pan
/// steps), with Slint's `delta_x`/`delta_y` sign convention.
pub fn scroll_headless(
    x: f64,
    y: f64,
    delta_x: f64,
    delta_y: f64,
    control: bool,
    meta: bool,
    shift: bool,
) -> Result<(), String> {
    init_testing_backend()?;
    let Some(app) = headless_app() else {
        return Err("no headless document is open".to_owned());
    };
    app.borrow_mut()
        .scroll_event(x, y, delta_x, delta_y, control, meta, shift);
    HEADLESS.with(|slot| {
        let borrow = slot.borrow();
        let headless = borrow
            .as_ref()
            .ok_or_else(|| "no headless document is open".to_owned())?;
        refresh_headless_window(headless).map(|_| ())
    })
}

/// The headless window's document in front, for the flow interpreter and the fixture check.
pub fn headless_app() -> Option<Rc<RefCell<App>>> {
    HEADLESS.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(|headless| headless.workspace.borrow().active_app())
    })
}

/// The headless window, for `take_snapshot` of the shell around the canvas.
pub fn headless_window() -> Option<Rc<MainWindow>> {
    HEADLESS.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|headless| Rc::clone(&headless.window))
    })
}
