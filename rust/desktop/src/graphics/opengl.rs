//! OpenGL on an X server. Slint opens OpenGL without naming the screen, and what it then gets cannot draw into any
//! window. So the app opens it here, on the screen the window will be on, and hands it to Slint.

use std::ffi::c_void;
use std::ptr::NonNull;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, RawDisplayHandle, XlibDisplayHandle,
};
use slint::wgpu_30::{WGPUConfiguration, WGPUSettings, wgpu};
use wgpu::hal::{self, gles};

use super::at_once;

/// A connection to the X server that stays open as long as the app runs.
struct Screen {
    server: NonNull<c_void>,
    number: i32,
}

impl Screen {
    fn open() -> Option<Self> {
        let xlib = x11_dl::xlib::Xlib::open().ok()?;
        // SAFETY: the functions of the loaded library; no name means the server `DISPLAY` names.
        unsafe {
            (xlib.XInitThreads)();
            let server = NonNull::new((xlib.XOpenDisplay)(std::ptr::null()))?;
            let number = (xlib.XDefaultScreen)(server.as_ptr());
            Some(Self {
                server: server.cast(),
                number,
            })
        }
    }
}

impl HasDisplayHandle for Screen {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let handle = XlibDisplayHandle::new(Some(self.server), self.number);
        // SAFETY: the connection is never closed.
        Ok(unsafe { DisplayHandle::borrow_raw(RawDisplayHandle::Xlib(handle)) })
    }
}

/// OpenGL for windows on the X server, or nothing where there is no server or no driver.
pub fn configuration(settings: &WGPUSettings) -> Option<WGPUConfiguration> {
    let screen = Screen::open()?;
    // SAFETY: the connection is never closed.
    let opened = unsafe {
        <gles::Instance as hal::Instance>::init(&hal::InstanceDescriptor {
            name: "pairdraw",
            flags: settings.instance_flags,
            memory_budget_thresholds: settings.instance_memory_budget_thresholds,
            backend_options: settings.backend_options.clone(),
            telemetry: None,
            display: Some(screen.display_handle().ok()?),
        })
    }
    .inspect_err(|error| eprintln!("[Graphics] OpenGL: {error}"))
    .ok()?;
    // The window has a connection of its own, which wgpu's usual way refuses. The server knows a window by the same
    // number on every connection.
    // SAFETY: made just now, and used here alone.
    let instance = unsafe { wgpu::Instance::from_hal::<gles::Api>(opened) };
    let adapter = at_once(instance.enumerate_adapters(wgpu::Backends::GL))?
        .into_iter()
        .next()?;
    // What Slint asks of a device it makes itself.
    let request = adapter.request_device(&wgpu::DeviceDescriptor {
        label: settings.device_label.as_deref(),
        required_features: settings.device_required_features
            | (adapter.features() - wgpu::Features::all_experimental_mask()),
        required_limits: settings
            .device_required_limits
            .clone()
            .using_resolution(adapter.limits()),
        experimental_features: settings.device_experimental_features,
        memory_hints: settings.device_memory_hints.clone(),
        trace: wgpu::Trace::default(),
    });
    let (device, queue) = at_once(request)?
        .inspect_err(|error| eprintln!("[Graphics] OpenGL: {error}"))
        .ok()?;
    Some(WGPUConfiguration::Manual {
        instance,
        adapter,
        device,
        queue,
    })
}
