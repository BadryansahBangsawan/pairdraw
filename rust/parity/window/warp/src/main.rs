//! What each kind of drawing costs a driver on the processor: 1600 x 1000 pixels, one thing at a time.
use std::time::Instant;

use femtovg::renderer::WGPURenderer;
use femtovg::{Canvas, Color, ImageFlags, Paint, Path};

const W: u32 = 1600;
const H: u32 = 1000;

const RAW: &str = "
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var how: sampler;
struct V { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return V(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}
@fragment fn plain(v: V) -> @location(0) vec4<f32> { return vec4<f32>(v.uv, 0.5, 1.0); }
@fragment fn sampled(v: V) -> @location(0) vec4<f32> { return textureSample(image, how, v.uv); }
@fragment fn level(v: V) -> @location(0) vec4<f32> { return textureSampleLevel(image, how, v.uv, 0.0); }
@fragment fn loaded(v: V) -> @location(0) vec4<f32> { return textureLoad(image, vec2<i32>(v.at.xy), 0); }
";

fn main() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::VULKAN },
        flags: wgpu::InstanceFlags::empty(),
        memory_budget_thresholds: Default::default(),
        backend_options: wgpu::BackendOptions::from_env_or_default(),
        display: None,
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: cfg!(windows),
        ..Default::default()
    }))
    .expect("an adapter");
    println!("{:?}", adapter.get_info());
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .expect("a device");
    let texture = || {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    };
    let target = texture();
    let time = |name: &str, draw: &mut dyn FnMut() -> Option<wgpu::CommandBuffer>| {
        let mut took = Vec::new();
        for _ in 0..8 {
            let start = Instant::now();
            queue.submit(draw());
            device.poll(wgpu::PollType::wait_indefinitely()).expect("done");
            took.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let first = took[0];
        took.sort_by(f64::total_cmp);
        println!("{name:44} {:8.1} ms, the first {first:8.1}", took[4]);
    };

    let source = texture();
    queue.write_texture(
        source.as_image_copy(),
        &vec![200u8; (W * H * 4) as usize],
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(W * 4), rows_per_image: None },
        source.size(),
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(RAW.into()),
    });
    for (entry, filter) in [
        ("plain", None),
        ("sampled", Some(wgpu::FilterMode::Nearest)),
        ("sampled", Some(wgpu::FilterMode::Linear)),
        ("level", Some(wgpu::FilterMode::Linear)),
        ("loaded", None),
    ] {
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let view = source.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: filter.unwrap_or_default(),
            min_filter: filter.unwrap_or_default(),
            ..Default::default()
        });
        let mut entries = Vec::new();
        if entry != "plain" {
            entries.push(wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            });
        }
        if filter.is_some() {
            entries.push(wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            });
        }
        let group = (entry != "plain").then(|| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        });
        time(&format!("a bare shader, {entry} {filter:?}"), &mut || {
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let view = target.create_view(&Default::default());
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: Default::default(),
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&pipeline);
                if let Some(group) = &group {
                    pass.set_bind_group(0, group, &[]);
                }
                pass.draw(0..3, 0..1);
            }
            Some(encoder.finish())
        });
    }

    let read = |target: &wgpu::Texture| -> Vec<u8> {
        let row = (W * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * H),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            target.size(),
        );
        queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |done| done.expect("mapped"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("done");
        buffer.slice(..).get_mapped_range().expect("mapped").to_vec()
    };
    let mut pictures = Vec::new();
    for texels in [false, true] {
        let mut drawn: Vec<(String, Vec<u8>)> = Vec::new();
        let renderer = WGPURenderer::with_shader_per_kind(device.clone(), queue.clone(), texels);
        let mut canvas = Canvas::new(renderer).expect("a canvas");
        canvas.set_size(W, H, 1.0);
        let (w, h) = (W as f32, H as f32);
        let pixels = vec![rgb::RGBA8::new(200, 100, 50, 255); (W * H) as usize];
        let picture = imgref::Img::new(pixels.as_slice(), W as usize, H as usize);
        let nearest = canvas.create_image(picture, ImageFlags::NEAREST).expect("an image");
        let linear = canvas.create_image(picture, ImageFlags::empty()).expect("an image");
        let noise: Vec<_> = (0..W * H)
            .map(|i| {
                let (x, y) = (i % W, i / W);
                rgb::RGBA8::new((x / 3) as u8, (y / 2) as u8, (x * y / 500) as u8, 255)
            })
            .collect();
        let noise = imgref::Img::new(noise.as_slice(), W as usize, H as usize);
        let photo = canvas.create_image(noise, ImageFlags::empty()).expect("an image");
        let levels = canvas.create_image(noise, ImageFlags::GENERATE_MIPMAPS).expect("an image");
        let whole = |canvas: &mut Canvas<WGPURenderer>, paint: &Paint| {
            let mut path = Path::new();
            path.rect(0.0, 0.0, w, h);
            canvas.fill_path(&path, paint);
        };
        let mut femto = |name: &str, draw: &dyn Fn(&mut Canvas<WGPURenderer>)| {
            time(&format!("femtovg {}, {name}", if texels { "texels" } else { "sampler" }), &mut || {
                draw(&mut canvas);
                canvas.flush_to_output(&target)
            });
            drawn.push((name.to_owned(), read(&target)));
        };
        let black = Paint::color(Color::rgb(20, 20, 20));
        femto("clear", &|canvas| canvas.clear_rect(0, 0, W, H, Color::white()));
        femto("a plain fill", &|canvas| whole(canvas, &black));
        femto("a plain fill without smoothed edges", &|canvas| {
            whole(canvas, &black.clone().with_anti_alias(false));
        });
        femto("a gradient", &|canvas| {
            whole(canvas, &Paint::linear_gradient(0.0, 0.0, w, h, Color::white(), Color::black()));
        });
        femto("an image, nearest", &|canvas| {
            whole(canvas, &Paint::image(nearest, 0.0, 0.0, w, h, 0.0, 1.0));
        });
        femto("an image, linear", &|canvas| {
            whole(canvas, &Paint::image(linear, 0.0, 0.0, w, h, 0.0, 1.0));
        });
        femto("an image, turned and enlarged", &|canvas| {
            whole(canvas, &Paint::image(photo, 10.0, 10.0, w * 1.7, h * 1.7, 0.1, 1.0));
        });
        femto("an image with levels, a third as large", &|canvas| {
            whole(canvas, &Paint::image(levels, 0.0, 0.0, w / 3.1, h / 3.1, 0.0, 1.0));
        });
        femto("500 small round boxes", &|canvas| {
            for i in 0..500 {
                let mut path = Path::new();
                let (x, y) = ((i % 25) as f32 * 60.0, (i / 25) as f32 * 40.0);
                path.rounded_rect(x, y, 50.0, 30.0, 6.0);
                canvas.fill_path(&path, &black);
            }
        });
        pictures.push(drawn);
    }
    for ((name, sampled), (_, read)) in pictures[0].iter().zip(&pictures[1]) {
        let off = sampled.iter().zip(read).map(|(a, b)| a.abs_diff(*b));
        println!(
            "{name}: {} values differ, by {} at most",
            off.clone().filter(|by| *by > 0).count(),
            off.max().unwrap_or(0)
        );
    }
}
