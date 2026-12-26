//! Skia in Slint's texture on Direct3D 12. Both submit on the one queue wgpu has, on the window's thread, so their
//! work is ordered.

use skia_safe::Surface;
use skia_safe::gpu::{self, BackendTexture, DirectContext, d3d};
use slint::wgpu_30::wgpu;
use windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_PRESENT;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory4};

pub const NAME: &str = "Direct3D 12";
/// The one state Skia can be asked to leave a texture in.
pub const STATE: wgpu::TextureUses = wgpu::TextureUses::PRESENT;

pub fn context(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<DirectContext, String> {
    // SAFETY: the interfaces are counted, and `super::Context` keeps wgpu's device as long as Skia.
    let hal = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() }
        .ok_or("the window is not drawn with Direct3D 12")?;
    let hal_queue =
        unsafe { queue.as_hal::<wgpu::hal::api::Dx12>() }.ok_or("no Direct3D 12 queue")?;
    let device = hal.raw_device().clone();
    // SAFETY: plain calls of the system; the adapter is the one the device was made on.
    let adapter: IDXGIAdapter1 = unsafe {
        CreateDXGIFactory1::<IDXGIFactory4>()
            .and_then(|factory| factory.EnumAdapterByLuid(device.GetAdapterLuid()))
            .map_err(|error| format!("no adapter for the window's device: {error}"))?
    };
    let backend = d3d::BackendContext {
        adapter,
        device,
        queue: hal_queue.as_raw().clone(),
        memory_allocator: None,
        protected_context: gpu::Protected::No,
    };
    // SAFETY: see above.
    unsafe { gpu::direct_contexts::make_d3d(&backend, None) }
        .ok_or_else(|| "Skia could not make a Direct3D context".to_owned())
}

pub fn target(
    _device: &wgpu::Device,
    texture: &wgpu::Texture,
    size: (i32, i32),
) -> Result<BackendTexture, String> {
    // SAFETY: the resource is counted.
    let resource = unsafe {
        let texture = texture
            .as_hal::<wgpu::hal::api::Dx12>()
            .ok_or("no Direct3D 12 texture")?;
        texture.raw_resource().clone()
    };
    let info = d3d::TextureResourceInfo {
        format: DXGI_FORMAT_R8G8B8A8_UNORM,
        level_count: 1,
        ..d3d::TextureResourceInfo::from_resource(resource).with_state(D3D12_RESOURCE_STATE_PRESENT)
    };
    Ok(gpu::backend_textures::make_d3d(
        size,
        &info,
        "pairdraw canvas",
    ))
}

pub fn flush(
    skia: &mut DirectContext,
    surface: &mut Surface,
    _device: &wgpu::Device,
) -> Result<(), String> {
    // wgpu is told nothing of what Skia does, so it must find the texture as it left it.
    skia.flush_surface_with_access(
        surface,
        skia_safe::surfaces::BackendSurfaceAccess::Present,
        &gpu::FlushInfo::default(),
    )
    .map(drop)
    .map_err(|error| format!("Skia flush failed: {error:?}"))
}
