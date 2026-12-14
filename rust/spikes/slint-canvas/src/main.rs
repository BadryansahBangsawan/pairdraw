//! Row 4.1 spike (ADR-017): a Slint window (winit, FemtoVG on wgpu) whose canvas area shows a
//! `wgpu::Texture` that skia-safe (Skia m158, Ganesh on Metal) draws into every frame, on Slint's
//! own device and queue, so no pixel leaves the GPU. A side panel and a popover drawn by Slint sit
//! beside and above the canvas.
//!
//! `SPIKE_CHECK=<dir>` runs 180 frames, then checks the texture holds Skia's pixels (a GPU
//! readback), writes `<dir>/window.png` (Slint's snapshot of the whole window) and prints the
//! per-frame Skia time, and quits.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

use skia_safe::{
    Color, Font, FontMgr, FontStyle, Paint, RRect, Rect, gpu,
    gpu::{DirectContext, mtl},
};
use slint::wgpu_30::wgpu;

slint::slint! {
    #[edition = "1.19"]
    export component SpikeWindow inherits Window {
        title: "Pairdraw canvas spike";
        preferred-width: 1100px;
        preferred-height: 700px;
        background: #1e1e1e;
        in property <image> canvas;
        in property <string> status;
        HorizontalLayout {
            Rectangle {
                width: 240px;
                background: #2c2c2c;
                VerticalLayout {
                    padding: 12px;
                    spacing: 8px;
                    alignment: start;
                    Text { text: "Layers"; color: white; font-size: 14px; font-weight: 600; }
                    for name in ["Frame 1", "Rectangle", "Ellipse", "Text"] : Rectangle {
                        height: 28px;
                        border-radius: 6px;
                        background: name == "Rectangle" ? #0d99ff40 : transparent;
                        Text { x: 8px; text: name; color: #e6e6e6; font-size: 13px; }
                    }
                    Text { text: root.status; color: #a0a0a0; font-size: 11px; wrap: word-wrap; }
                }
            }
            Rectangle {
                Image {
                    width: 100%;
                    height: 100%;
                    source: root.canvas;
                    image-fit: fill;
                }
                // A Slint popover drawn over the Skia canvas.
                Rectangle {
                    x: 40px;
                    y: 40px;
                    width: 220px;
                    height: 90px;
                    border-radius: 10px;
                    background: #ffffff;
                    drop-shadow-blur: 16px;
                    drop-shadow-color: #00000060;
                    Text { text: "Slint popover over the canvas"; color: #111; font-size: 13px; }
                }
            }
        }
    }
}

const WIDTH: u32 = 1720;
const HEIGHT: u32 = 1400;
const CHECK_FRAMES: usize = 180;

// Fields drop in order: Skia's surface and context before the wgpu objects they draw into.
struct Canvas {
    surface: skia_safe::Surface,
    skia: DirectContext,
    font: Font,
    texture: wgpu::Texture,
    queue: wgpu::Queue,
    device: wgpu::Device,
    frame: usize,
    draw_times: Vec<f64>,
}

impl Canvas {
    fn new(device: wgpu::Device, queue: wgpu::Queue) -> Result<Self, String> {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("skia canvas"),
            size: wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        // SAFETY: wgpu keeps owning the device, queue and texture; `Canvas` holds them for as long
        // as Skia's context and surface use them, and Ganesh takes its own references.
        let (device_ptr, queue_ptr, texture_ptr) = unsafe {
            let hal_device = device
                .as_hal::<wgpu::hal::api::Metal>()
                .ok_or("wgpu is not running on Metal")?;
            let hal_queue = queue
                .as_hal::<wgpu::hal::api::Metal>()
                .ok_or("no Metal queue")?;
            let hal_texture = texture
                .as_hal::<wgpu::hal::api::Metal>()
                .ok_or("no Metal texture")?;
            (
                std::ptr::from_ref(&**hal_device.raw_device())
                    .cast_mut()
                    .cast(),
                std::ptr::from_ref(hal_queue.as_raw()).cast_mut().cast(),
                std::ptr::from_ref(hal_texture.raw_handle())
                    .cast_mut()
                    .cast(),
            )
        };
        // Ganesh takes its own references on the device and queue.
        let backend = unsafe { mtl::BackendContext::new(device_ptr, queue_ptr) };
        let mut skia = gpu::direct_contexts::make_metal(&backend, None)
            .ok_or("Skia could not make a Metal context")?;
        let info = unsafe { mtl::TextureInfo::new(texture_ptr) };
        let backend_texture = unsafe {
            gpu::backend_textures::make_mtl(
                (WIDTH as i32, HEIGHT as i32),
                gpu::Mipmapped::No,
                &info,
                "canvas",
            )
        };
        let surface = gpu::surfaces::wrap_backend_texture(
            &mut skia,
            &backend_texture,
            gpu::SurfaceOrigin::TopLeft,
            None,
            skia_safe::ColorType::RGBA8888,
            None,
            None,
        )
        .ok_or("Skia could not wrap the wgpu texture")?;
        let typeface = FontMgr::new()
            .match_family_style("Helvetica", FontStyle::bold())
            .ok_or("no Helvetica")?;
        Ok(Self {
            device,
            queue,
            texture,
            skia,
            surface,
            font: Font::new(typeface, 64.0),
            frame: 0,
            draw_times: Vec::new(),
        })
    }

    /// Draws one frame of the scene with Skia and submits it on wgpu's queue.
    fn draw(&mut self) {
        let start = Instant::now();
        let t = self.frame as f32 / 60.0;
        let canvas = self.surface.canvas();
        canvas.clear(Color::from_rgb(245, 245, 245));
        let mut grid = Paint::default();
        grid.set_color(Color::from_rgb(225, 225, 225))
            .set_anti_alias(true);
        for i in (0..WIDTH).step_by(40) {
            canvas.draw_line((i as f32, 0.0), (i as f32, HEIGHT as f32), &grid);
        }
        for j in (0..HEIGHT).step_by(40) {
            canvas.draw_line((0.0, j as f32), (WIDTH as f32, j as f32), &grid);
        }
        canvas.save();
        canvas.translate((WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0));
        canvas.rotate(t * 30.0, None);
        let rect = Rect::from_xywh(-300.0, -200.0, 600.0, 400.0);
        let mut fill = Paint::default();
        fill.set_anti_alias(true)
            .set_color(Color::from_rgb(13, 153, 255));
        canvas.draw_rrect(RRect::new_rect_xy(rect, 48.0, 48.0), &fill);
        let mut edge = Paint::default();
        edge.set_anti_alias(true)
            .set_style(skia_safe::PaintStyle::Stroke)
            .set_stroke_width(12.0)
            .set_color(Color::from_rgb(151, 71, 255));
        canvas.draw_rrect(RRect::new_rect_xy(rect, 48.0, 48.0), &edge);
        canvas.restore();
        let mut dot = Paint::default();
        dot.set_anti_alias(true)
            .set_color(Color::from_rgb(255, 87, 51));
        canvas.draw_circle(
            (300.0 + 200.0 * t.cos(), 1100.0 + 100.0 * t.sin()),
            90.0,
            &dot,
        );
        let mut ink = Paint::default();
        ink.set_anti_alias(true)
            .set_color(Color::from_rgb(20, 20, 20));
        canvas.draw_str(
            "Skia m158 on wgpu Metal",
            (80.0, HEIGHT as f32 - 80.0),
            &self.font,
            &ink,
        );
        if let Err(err) = self.skia.flush_and_submit() {
            eprintln!("Skia flush failed: {err:?}");
        }
        self.draw_times.push(start.elapsed().as_secs_f64() * 1000.0);
        self.frame += 1;
    }

    /// Copies one pixel of the texture back to the CPU (for the check only).
    fn read_pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice.get_mapped_range().expect("mapped readback buffer");
        [data[0], data[1], data[2], data[3]]
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let check_dir = std::env::var_os("SPIKE_CHECK").map(std::path::PathBuf::from);
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg-wgpu".into())
        .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::default())
        .select()?;
    let app = SpikeWindow::new()?;
    let canvas: Rc<RefCell<Option<Canvas>>> = Rc::default();
    let setup_error: Rc<RefCell<Option<String>>> = Rc::default();
    // The check run's verdict; it stays false unless the check passes.
    let passed: Rc<Cell<bool>> = Rc::default();
    let check_passed = passed.clone();

    let (weak, state, error) = (app.as_weak(), canvas.clone(), setup_error.clone());
    app.window().set_rendering_notifier(move |rendering, api| {
        let (
            slint::RenderingState::RenderingSetup,
            slint::GraphicsAPI::WGPU30 { device, queue, .. },
        ) = (rendering, api)
        else {
            return;
        };
        eprintln!("rendering setup: wgpu device ready");
        match Canvas::new(device.clone(), queue.clone()) {
            Ok(mut new_canvas) => {
                new_canvas.draw();
                if let Some(app) = weak.upgrade() {
                    match slint::Image::try_from(new_canvas.texture.clone()) {
                        Ok(image) => app.set_canvas(image),
                        Err(err) => *error.borrow_mut() = Some(format!("texture import: {err}")),
                    }
                }
                *state.borrow_mut() = Some(new_canvas);
            }
            Err(err) => *error.borrow_mut() = Some(err),
        }
    })?;

    let timer = slint::Timer::default();
    let (weak, state) = (app.as_weak(), canvas.clone());
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(16),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if let Some(err) = setup_error.borrow().as_ref() {
                eprintln!("setup failed: {err}");
                let _ = slint::quit_event_loop();
                return;
            }
            let mut guard = state.borrow_mut();
            let Some(canvas) = guard.as_mut() else { return };
            canvas.draw();
            let mut times = canvas.draw_times.clone();
            times.sort_by(f64::total_cmp);
            app.set_status(
                format!(
                    "Skia frame {}: p50 {:.2} ms, p95 {:.2} ms (CPU time to record and submit)",
                    canvas.frame,
                    percentile(&times, 0.5),
                    percentile(&times, 0.95)
                )
                .into(),
            );
            app.window().request_redraw();
            let Some(dir) = check_dir.as_ref() else {
                return;
            };
            // `quit_event_loop` returns before the loop stops, so the timer can fire once more.
            if canvas.frame != CHECK_FRAMES {
                return;
            }
            // Skia's background at a grid-free point, and the gradient at the centre.
            let background = canvas.read_pixel(20, 20);
            let centre = canvas.read_pixel(WIDTH / 2, HEIGHT / 2);
            println!("texture pixel (20,20) = {background:?}, centre = {centre:?}");
            println!(
                "frames {}: Skia p50 {:.3} ms, p95 {:.3} ms, max {:.3} ms",
                canvas.frame,
                percentile(&times, 0.5),
                percentile(&times, 0.95),
                times.last().copied().unwrap_or_default()
            );
            match app.window().take_snapshot() {
                Ok(shot) => {
                    let info = skia_safe::ImageInfo::new(
                        (shot.width() as i32, shot.height() as i32),
                        skia_safe::ColorType::RGBA8888,
                        skia_safe::AlphaType::Unpremul,
                        None,
                    );
                    let data = skia_safe::Data::new_copy(shot.as_bytes());
                    let png =
                        skia_safe::images::raster_from_data(&info, data, shot.width() as usize * 4)
                            .and_then(|image| {
                                image.encode(None, skia_safe::EncodedImageFormat::PNG, None)
                            });
                    match png {
                        Some(png) => {
                            let path = dir.join("window.png");
                            std::fs::write(&path, png.as_bytes()).expect("write window.png");
                            println!(
                                "snapshot {}x{} -> {}",
                                shot.width(),
                                shot.height(),
                                path.display()
                            );
                        }
                        None => println!("snapshot: PNG encoding failed"),
                    }
                }
                Err(err) => println!("snapshot unavailable: {err}"),
            }
            let ok = background == [245, 245, 245, 255] && centre[3] == 255 && centre[2] > 200;
            check_passed.set(ok);
            println!("CHECK {}", if ok { "ok" } else { "FAILED" });
            let _ = slint::quit_event_loop();
        },
    );

    // A check run that never reaches a first frame (no window server, say) fails instead of hanging.
    let watchdog = slint::Timer::default();
    if std::env::var_os("SPIKE_CHECK").is_some() {
        watchdog.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_secs(30),
            || {
                println!("CHECK FAILED: no frame within 30 s");
                let _ = slint::quit_event_loop();
            },
        );
    }
    app.run()?;
    if std::env::var_os("SPIKE_CHECK").is_some() && !passed.get() {
        return Err("the canvas check failed".into());
    }
    Ok(())
}
