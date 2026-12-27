//! What the app's canvas draws on outside macOS (`render::GpuCanvas`): Skia straight in Slint's texture where the
//! system's own graphics interface is there, or Skia on the processor with a copy into the texture, which works on
//! every computer. `PAIRDRAW_CANVAS=cpu` asks for the copy.

/// Skia on the interface Slint draws with there: `NAME`, `STATE`, in which Skia finds the texture and leaves it, and
/// `context`, `target` and `flush`.
#[cfg_attr(target_os = "linux", path = "canvas_backing/vulkan.rs")]
#[cfg_attr(windows, path = "canvas_backing/d3d.rs")]
mod system;

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::{Rc, Weak};

use skia_safe::gpu::{self, DirectContext};
use skia_safe::{AlphaType, ColorType, ConditionallySend as _, ImageInfo, Surface};
use slint::wgpu_30::wgpu;

/// Asks for the canvas on the processor when it is `cpu`.
pub const CANVAS_VARIABLE: &str = "PAIRDRAW_CANVAS";

/// How the pixels of the surface reach the texture.
pub enum Backing {
    /// Skia draws in the processor's memory; every frame is copied.
    Cpu,
    /// Skia draws in the texture itself, on the queue Slint draws with.
    Card(Rc<Context>),
}

/// Skia's context on one wgpu device. The canvases of a device share it, so that a new size keeps Skia's compiled
/// pipelines. Fields drop in order: the context before the device it draws with.
pub struct Context {
    skia: RefCell<DirectContext>,
    device: wgpu::Device,
}

impl Drop for Context {
    fn drop(&mut self) {
        // Scenes a pane keeps can outlive the window; what they hold goes now, while the device is still there.
        let skia = self.skia.get_mut();
        skia.release_resources_and_abandon();
        // Such a scene still holds the context, whose end calls the system's graphics library once more.
        OUTLIVED.with(|outlived| {
            let mut outlived = outlived.borrow_mut();
            outlived.retain(|(skia, _)| !skia.can_send());
            outlived.push((skia.clone(), self.device.clone()));
        });
    }
}

thread_local! {
    /// Contexts a scene may still hold, each with its device. The end of the thread does not drop them, as the scenes
    /// may go after them.
    static OUTLIVED: ManuallyDrop<RefCell<Vec<(DirectContext, wgpu::Device)>>> =
        const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

thread_local! {
    static CONTEXTS: RefCell<Vec<Weak<Context>>> = const { RefCell::new(Vec::new()) };
}

fn context(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Rc<Context>, String> {
    let known = CONTEXTS.with_borrow_mut(|contexts| {
        contexts.retain(|context| context.strong_count() > 0);
        contexts
            .iter()
            .filter_map(Weak::upgrade)
            .find(|context| context.device == *device)
    });
    if let Some(known) = known {
        return Ok(known);
    }
    let made = Rc::new(Context {
        skia: RefCell::new(system::context(device, queue)?),
        device: device.clone(),
    });
    CONTEXTS.with_borrow_mut(|contexts| contexts.push(Rc::downgrade(&made)));
    Ok(made)
}

/// A surface whose pixels are the texture's own.
fn in_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    size: (i32, i32),
) -> Result<(Surface, Rc<Context>), String> {
    let context = context(device, queue)?;
    clear(device, queue, texture);
    hand_to_skia(device, queue, texture);
    let target = system::target(device, texture, size)?;
    let surface = gpu::surfaces::wrap_backend_texture(
        &mut context.skia.borrow_mut(),
        &target,
        gpu::SurfaceOrigin::TopLeft,
        None,
        ColorType::RGBA8888,
        None,
        None,
    )
    .ok_or_else(|| {
        format!(
            "Skia could not draw in the window's {} texture",
            system::NAME
        )
    })?;
    Ok((surface, context))
}

/// A canvas of one size.
pub struct Made {
    pub surface: Surface,
    pub texture: wgpu::Texture,
    pub backing: Backing,
}

/// The canvas in the graphics card's memory, or on the processor where that is not possible.
pub fn make(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
) -> Result<Made, String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pairdraw canvas"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let size = (
        i32::try_from(width).map_err(|_| "canvas width out of range".to_owned())?,
        i32::try_from(height).map_err(|_| "canvas height out of range".to_owned())?,
    );
    if !cpu_asked_for(std::env::var(CANVAS_VARIABLE).ok().as_deref()) {
        match in_texture(device, queue, &texture, size) {
            Ok((surface, context)) => {
                return Ok(Made {
                    surface,
                    texture,
                    backing: Backing::Card(context),
                });
            }
            Err(error) => say_once(&error),
        }
    }
    let info = ImageInfo::new(size, ColorType::N32, AlphaType::Premul, None);
    let surface = skia_safe::surfaces::raster(&info, None, None)
        .ok_or("Skia could not make a canvas on the processor")?;
    Ok(Made {
        surface,
        texture,
        backing: Backing::Cpu,
    })
}

fn cpu_asked_for(value: Option<&str>) -> bool {
    value.is_some_and(|value| value.trim().eq_ignore_ascii_case("cpu"))
}

/// Why the canvas is on the processor, once: the canvas is made again with every size of the window.
fn say_once(why: &str) {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| eprintln!("[Canvas] drawn on the processor: {why}"));
}

impl Backing {
    /// What draws the canvas, for the window check.
    pub fn name(&self) -> &'static str {
        match self {
            Backing::Cpu => "processor",
            Backing::Card(_) => system::NAME,
        }
    }

    /// Before Skia draws a frame: Slint has read the texture since the last one.
    pub fn begin(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) {
        match self {
            Backing::Cpu => {}
            Backing::Card(_) => hand_to_skia(device, queue, texture),
        }
    }

    /// Brings the frame Skia has drawn into the texture.
    pub fn submit(
        &mut self,
        surface: &mut Surface,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
    ) -> Result<(), String> {
        match self {
            Backing::Cpu => copy(surface, queue, texture),
            Backing::Card(context) => {
                let mut skia = context.skia.borrow_mut();
                system::flush(&mut skia, surface, &context.device)?;
                if skia.submit(None) {
                    Ok(())
                } else {
                    Err(format!(
                        "Skia could not submit its work to {}",
                        system::NAME
                    ))
                }
            }
        }
    }
}

/// Clears the texture through wgpu, so that wgpu knows it holds something: one it never saw written it would clear
/// itself, over what Skia has drawn.
fn clear(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) {
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("pairdraw canvas"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..wgpu::RenderPassDescriptor::default()
    }));
    queue.submit([encoder.finish()]);
}

/// Puts the texture in the state in which Skia is told it finds it.
fn hand_to_skia(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.transition_resources(
        std::iter::empty(),
        std::iter::once(wgpu::wgt::TextureTransition {
            texture,
            selector: None,
            state: system::STATE,
        }),
    );
    queue.submit([encoder.finish()]);
}

fn copy(surface: &mut Surface, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Result<(), String> {
    let pixels =
        crate::render::rgba_pixels(surface).ok_or("the canvas on the processor has no pixels")?;
    queue.write_texture(
        texture.as_image_copy(),
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texture.width() * 4),
            rows_per_image: None,
        },
        texture.size(),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_word_cpu_asks_for_the_processor() {
        assert!(cpu_asked_for(Some("cpu")));
        assert!(cpu_asked_for(Some(" CPU ")));
        for other in [None, Some(""), Some("gpu"), Some("1")] {
            assert!(!cpu_asked_for(other), "{other:?}");
        }
    }
}
