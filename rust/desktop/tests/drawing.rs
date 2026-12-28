//! femtovg draws the window in three ways (`Shaders` in `femtovg/src/renderer/wgpu.rs`): with one shader for everything;
//! with a driver on the processor, with a shader for each kind of draw; and with Direct3D 12 on the processor, with
//! such shaders that read images texel by texel. All draw the same picture, the first two to the bit. A sampler places a
//! texel on a grid of its own, so where an image is not drawn texel for pixel the third way may be off by a little.

use femtovg::imgref::Img;
use femtovg::renderer::{Shaders, WGPURenderer};
use femtovg::rgb::RGBA8;
use femtovg::{
    Canvas, Color, FontId, ImageFilter, ImageFlags, LineCap, Paint, Path, PixelFormat,
    PositionedGlyph, RenderTarget, TextContext,
};

const WIDTH: u32 = 256;
const HEIGHT: u32 = 160;

fn wait<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}

/// The colours of a texture, once everything handed to the driver is drawn.
fn read(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
    let row = WIDTH * 4;
    assert_eq!(row % wgpu::COPY_BYTES_PER_ROW_ALIGNMENT, 0);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |done| done.expect("mapped"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("drawn");
    buffer
        .slice(..)
        .get_mapped_range()
        .expect("mapped")
        .to_vec()
}

fn pixels() -> Vec<RGBA8> {
    (0..WIDTH * HEIGHT)
        .map(|i| {
            let (x, y) = (i % WIDTH, i / WIDTH);
            RGBA8::new(x as u8, (y * 3 / 2) as u8, (x * y / 200) as u8, 255)
        })
        .collect()
}

type Screen = Canvas<WGPURenderer>;
type Draw = fn(&mut Screen, FontId);

fn area(canvas: &mut Screen, paint: &Paint) {
    let mut path = Path::new();
    path.rect(8.0, 6.0, WIDTH as f32 - 20.0, HEIGHT as f32 - 14.0);
    canvas.fill_path(&path, paint);
}

fn image(canvas: &mut Screen, flags: ImageFlags) -> femtovg::ImageId {
    let pixels = pixels();
    let picture = Img::new(pixels.as_slice(), WIDTH as usize, HEIGHT as usize);
    canvas.create_image(picture, flags).expect("an image")
}

fn fills(canvas: &mut Screen, _: FontId) {
    let black = Paint::color(Color::rgba(20, 20, 20, 200));
    area(canvas, &black);
    canvas.save();
    canvas.rotate(0.2);
    canvas.scissor(20.0, 10.0, 90.0, 60.0);
    area(canvas, &Paint::color(Color::rgb(200, 30, 60)));
    canvas.restore();
    for i in 0..12 {
        let mut path = Path::new();
        path.rounded_rect(i as f32 * 19.5, 90.3, 15.0, 30.0, 4.0);
        canvas.fill_path(&path, &black.clone().with_anti_alias(i % 2 == 0));
    }
    let mut star = Path::new();
    star.move_to(130.0, 10.0);
    star.line_to(180.0, 140.0);
    star.line_to(60.0, 50.0);
    star.line_to(200.0, 50.0);
    star.line_to(80.0, 140.0);
    star.close();
    canvas.fill_path(&star, &Paint::color(Color::rgb(30, 120, 220)));
    let mut line = Paint::color(Color::white()).with_line_width(3.5);
    line.set_line_cap(LineCap::Round);
    canvas.stroke_path(&star, &line);
}

const FROM: Color = Color::rgbf(0.98, 0.78, 0.04);
const TO: Color = Color::rgbaf(0.04, 0.24, 0.78, 0.35);

fn linear(canvas: &mut Screen, _: FontId) {
    area(
        canvas,
        &Paint::linear_gradient(0.0, 0.0, 256.0, 160.0, FROM, TO),
    );
}

fn radial(canvas: &mut Screen, _: FontId) {
    area(
        canvas,
        &Paint::radial_gradient(90.0, 70.0, 10.0, 80.0, FROM, TO),
    );
}

fn boxed(canvas: &mut Screen, _: FontId) {
    area(
        canvas,
        &Paint::box_gradient(40.0, 40.0, 120.0, 60.0, 8.0, 14.0, FROM, TO),
    );
}

fn conic(canvas: &mut Screen, _: FontId) {
    area(canvas, &Paint::conic_gradient(100.0, 80.0, FROM, TO));
}

fn stops(canvas: &mut Screen, _: FontId) {
    let stops = [
        (0.0, FROM),
        (0.3, Color::rgb(0, 160, 90)),
        (0.6, TO),
        (1.0, Color::black()),
    ];
    area(
        canvas,
        &Paint::linear_gradient_stops(30.0, 0.0, 230.0, 30.0, stops),
    );
}

fn images(canvas: &mut Screen, _: FontId) {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let nearest = image(canvas, ImageFlags::NEAREST);
    let linear = image(canvas, ImageFlags::empty());
    area(canvas, &Paint::image(linear, 0.0, 0.0, w, h, 0.0, 1.0));
    canvas.scissor(100.0, 40.0, 80.0, 80.0);
    area(canvas, &Paint::image(nearest, 0.0, 0.0, w, h, 0.0, 0.5));
}

fn scaled_images(canvas: &mut Screen, _: FontId) {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let linear = image(canvas, ImageFlags::empty());
    let tile = image(canvas, ImageFlags::REPEAT_X | ImageFlags::REPEAT_Y);
    area(
        canvas,
        &Paint::image(linear, 10.0, 10.0, w * 1.7, h * 1.7, 0.1, 1.0),
    );
    canvas.scissor(60.0, 30.0, 150.0, 100.0);
    area(
        canvas,
        &Paint::image(tile, 5.0, 5.0, w / 1.6, h / 1.6, 0.0, 1.0),
    );
}

fn images_with_levels(canvas: &mut Screen, _: FontId) {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let levels = image(canvas, ImageFlags::GENERATE_MIPMAPS);
    area(
        canvas,
        &Paint::image(levels, 0.0, 0.0, w / 3.1, h / 3.1, 0.0, 1.0),
    );
}

fn blurred(canvas: &mut Screen, font: FontId) {
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    let sharp = canvas
        .create_image_empty(w, h, PixelFormat::Rgba8, ImageFlags::FLIP_Y)
        .expect("an image");
    let soft = canvas
        .create_image_empty(w, h, PixelFormat::Rgba8, ImageFlags::FLIP_Y)
        .expect("an image");
    canvas.set_render_target(RenderTarget::Image(sharp));
    canvas.clear_rect(0, 0, WIDTH, HEIGHT, Color::rgb(240, 240, 240));
    fills(canvas, font);
    canvas.filter_image(soft, ImageFilter::gaussian_blur(3.0), sharp);
    canvas.set_render_target(RenderTarget::Screen);
    canvas.reset();
    area(
        canvas,
        &Paint::image(soft, 0.0, 0.0, w as f32, h as f32, 0.0, 1.0),
    );
}

fn texts(canvas: &mut Screen, font: FontId) {
    let mut paint = Paint::color(Color::rgb(20, 20, 20));
    for (size, y) in [(11.0, 30.0), (14.5, 60.0), (40.0, 120.0)] {
        paint.set_font_size(size);
        let glyphs = (0..12_u16).map(|i| PositionedGlyph {
            x: 10.3 + f32::from(i) * size * 0.7,
            y,
            glyph_id: 20 + i * 7,
        });
        canvas
            .fill_glyph_run(font, &[], glyphs, &paint)
            .expect("a text");
    }
}

#[test]
fn every_way_draws_the_same_picture() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    // The app draws the other ways with a driver on the processor only, so those are the drivers to compare on. macOS
    // has none.
    let Ok(adapter) = wait(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: true,
        ..wgpu::RequestAdapterOptions::default()
    })) else {
        assert!(
            cfg!(target_os = "macos") || std::env::var_os("CI").is_none(),
            "no driver on the processor"
        );
        println!("no driver on the processor");
        return;
    };
    assert_eq!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
    println!("{:?}", adapter.get_info());
    let (device, queue) =
        wait(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("a device");
    let picked = WGPURenderer::new(device.clone(), queue.clone()).shaders();
    assert_ne!(
        picked,
        Shaders::One,
        "the processor works through all kinds at every pixel"
    );
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    // What is drawn, and by how much of 255 a colour may be off without samplers. The colours of a gradient with stops are an image of
    // 256 texels; where one is see-through, its colour and its alpha may each be off by one.
    let drawings: [(&str, Draw, u8); 11] = [
        ("fills and strokes", fills, 0),
        ("a linear gradient", linear, 0),
        ("a radial gradient", radial, 0),
        ("a box gradient", boxed, 0),
        ("a conic gradient", conic, 0),
        ("a gradient with stops", stops, 2),
        ("images", images, 0),
        ("texts", texts, 1),
        ("a blurred picture", blurred, 1),
        ("scaled images", scaled_images, 3),
        ("images with levels", images_with_levels, 6),
    ];
    let mut wrong = Vec::new();
    for (name, draw, limit) in drawings {
        let ways = [
            Shaders::One,
            Shaders::PerKind,
            Shaders::PerKindWithoutSamplers,
        ];
        let [one, each, texels] = ways.map(|shaders| {
            let renderer = WGPURenderer::with_shaders(device.clone(), queue.clone(), shaders);
            let context = TextContext::default();
            let font = context
                .add_font_mem(include_bytes!(
                    "../../shared/bundled-fonts/assets/Inter-SemiBold.ttf"
                ))
                .expect("a font");
            let mut canvas = Canvas::new_with_text_context(renderer, context).expect("a canvas");
            canvas.set_size(WIDTH, HEIGHT, 1.0);
            canvas.clear_rect(0, 0, WIDTH, HEIGHT, Color::rgb(240, 240, 240));
            draw(&mut canvas, font);
            queue.submit(canvas.flush_to_output(&target));
            read(&device, &queue, &target)
        });
        assert!(
            one.chunks(4).any(|pixel| pixel != &one[..4]),
            "{name}: nothing was drawn"
        );
        assert!(
            one == each,
            "{name}: a shader for its kind draws it differently"
        );
        let off = one.iter().zip(&texels).map(|(a, b)| a.abs_diff(*b)).max();
        println!("{name}: off by {off:?} at most");
        if off > Some(limit) {
            wrong.push((name, off));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
