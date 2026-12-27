//! Skia in Slint's texture on Vulkan. Both submit on the one queue wgpu has, on the window's thread, so their work
//! is ordered; wgpu's barrier before a frame and Skia's layout after it keep reads and writes apart.

use ash::vk::Handle as _;
use skia_safe::Surface;
use skia_safe::gpu::{self, BackendTexture, DirectContext, vk};
use slint::wgpu_30::wgpu;

pub const NAME: &str = "Vulkan";
pub const STATE: wgpu::TextureUses = wgpu::TextureUses::COLOR_TARGET;
/// `STATE` in Vulkan's words.
const LAYOUT: vk::ImageLayout = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;

pub fn context(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<DirectContext, String> {
    // SAFETY: the handles are only passed on, and `super::Context` keeps the device they belong to as long as Skia.
    let hal = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }
        .ok_or("the window is not drawn with Vulkan")?;
    let hal_queue = unsafe { queue.as_hal::<wgpu::hal::api::Vulkan>() }.ok_or("no Vulkan queue")?;
    let shared = hal.shared_instance();
    let (entry, instance) = (shared.entry(), shared.raw_instance());
    let instance_proc = entry.static_fn().get_instance_proc_addr;
    let device_proc = instance.fp_v1_0().get_device_proc_addr;
    let get_proc = |of: vk::GetProcOf| {
        // SAFETY: Skia asks with the handles it was given and names that end in a zero byte.
        let found = unsafe {
            match of {
                vk::GetProcOf::Instance(instance, name) => {
                    instance_proc(ash::vk::Instance::from_raw(instance as _), name)
                }
                vk::GetProcOf::Device(device, name) => {
                    device_proc(ash::vk::Device::from_raw(device as _), name)
                }
            }
        };
        found.map_or(std::ptr::null(), |found| found as *const () as _)
    };
    let names = |names: &[&'static std::ffi::CStr]| -> Vec<&'static str> {
        names.iter().filter_map(|name| name.to_str().ok()).collect()
    };
    let (instance_extensions, device_extensions) = (
        names(shared.extensions()),
        names(hal.enabled_device_extensions()),
    );
    let family = hal.queue_family_index();
    // The version wgpu asked for (`Instance::init` in wgpu-hal), which may be older than the system's. A driver hands out
    // no function of a newer one, and Skia gives up when it misses one.
    let version = shared.instance_api_version().min(ash::vk::API_VERSION_1_3);
    let builder = vk::BackendContext::new_builder(
        instance.handle().as_raw() as _,
        hal.raw_physical_device().as_raw() as _,
        hal.raw_device().handle().as_raw() as _,
        (hal_queue.as_raw().as_raw() as _, family as usize),
        &get_proc,
        Some(vk::Version::new(
            ash::vk::api_version_major(version) as usize,
            ash::vk::api_version_minor(version) as usize,
            ash::vk::api_version_patch(version) as usize,
        )),
    )
    .with_extensions(&instance_extensions, &device_extensions);
    // SAFETY: see above; no device features are named, so Skia uses none beyond those every device has.
    let backend = unsafe { builder.build() };
    gpu::direct_contexts::make_vulkan(&backend, None)
        .ok_or_else(|| "Skia could not make a Vulkan context".to_owned())
}

/// The family of the one queue wgpu draws with.
fn family(device: &wgpu::Device) -> Result<u32, String> {
    // SAFETY: only a number is read.
    unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }
        .map(|device| device.queue_family_index())
        .ok_or_else(|| "the window is not drawn with Vulkan".to_owned())
}

pub fn target(
    device: &wgpu::Device,
    texture: &wgpu::Texture,
    size: (i32, i32),
) -> Result<BackendTexture, String> {
    // SAFETY: only the handle is read; the texture is kept beside the surface that draws into it.
    let image = unsafe {
        let texture = texture
            .as_hal::<wgpu::hal::api::Vulkan>()
            .ok_or("no Vulkan texture")?;
        texture.raw_handle().as_raw()
    };
    // SAFETY: as above; the memory stays wgpu's, which the empty allocation says.
    let mut info = unsafe {
        vk::ImageInfo::new(
            image as _,
            vk::Alloc::default(),
            vk::ImageTiling::OPTIMAL,
            LAYOUT,
            vk::Format::R8G8B8A8_UNORM,
            1,
            family(device)?,
            None,
            None,
            None,
        )
    };
    // What wgpu makes of the usages in `super::make`.
    info.image_usage_flags = (ash::vk::ImageUsageFlags::COLOR_ATTACHMENT
        | ash::vk::ImageUsageFlags::SAMPLED
        | ash::vk::ImageUsageFlags::TRANSFER_SRC
        | ash::vk::ImageUsageFlags::TRANSFER_DST)
        .as_raw();
    // SAFETY: the image lives as long as the texture kept beside the surface.
    Ok(unsafe { gpu::backend_textures::make_vk(size, &info, "pairdraw canvas") })
}

pub fn flush(
    skia: &mut DirectContext,
    surface: &mut Surface,
    device: &wgpu::Device,
) -> Result<(), String> {
    // Skia may have read the texture back while it drew. wgpu is told nothing of that, so it must find the texture as
    // it left it.
    let left = gpu::vk::mutable_texture_states::new_vulkan(LAYOUT, family(device)?);
    skia.flush_surface_with_texture_state(surface, &gpu::FlushInfo::default(), Some(&left))
        .map(drop)
        .map_err(|error| format!("Skia flush failed: {error:?}"))
}
