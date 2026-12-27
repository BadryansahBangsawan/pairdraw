//! Which graphics driver the window is drawn with outside macOS. Slint takes a graphics card only and gives up without
//! one; the app is to start on every computer, so drivers that draw on the processor are taken when nothing else is
//! there.

use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use slint::BackendSelector;
use slint::wgpu_30::{WGPUConfiguration, WGPUSettings, wgpu};
use wgpu::{Backends, DeviceType};

#[cfg(target_os = "linux")]
mod opengl;

/// The system's own interface, and OpenGL, which old cards and virtual machines may have alone.
#[cfg(windows)]
const PREFERRED: [Backends; 3] = [Backends::DX12, Backends::VULKAN, Backends::GL];
#[cfg(not(windows))]
const PREFERRED: [Backends; 2] = [Backends::VULKAN, Backends::GL];

/// Slint's switch for drivers that draw on the processor.
const SLINT_TAKES_CPU: &str = "SLINT_WGPU_CPU";

/// The first interface with a graphics card, or else the first with any driver; and whether that one is a card.
fn choose(found: &[(Backends, Vec<DeviceType>)]) -> Option<(Backends, bool)> {
    let card = |types: &Vec<DeviceType>| types.iter().any(|kind| *kind != DeviceType::Cpu);
    found
        .iter()
        .find(|(_, types)| card(types))
        .map(|(backends, _)| (*backends, true))
        .or_else(|| {
            found
                .iter()
                .find(|(_, types)| !types.is_empty())
                .map(|(backends, _)| (*backends, false))
        })
}

/// The kinds of the drivers `backends` has here.
fn drivers(backends: Backends, settings: &WGPUSettings) -> Vec<DeviceType> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        flags: settings.instance_flags,
        backend_options: settings.backend_options.clone(),
        memory_budget_thresholds: settings.instance_memory_budget_thresholds,
        display: None,
    });
    at_once(instance.enumerate_adapters(backends))
        .unwrap_or_default()
        .iter()
        .map(|adapter| adapter.get_info().device_type)
        .collect()
}

/// The answer of a question to wgpu; outside the web it is there at once.
fn at_once<T>(asked: impl Future<Output = T>) -> Option<T> {
    match pin!(asked).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}

/// Before each picture wgpu waits up to a second for Direct3D to say that the screen took the last one. Where no card
/// drives a screen, as in a virtual machine, that never comes, and the window shows two pictures a second.
fn without_a_screen(options: &mut wgpu::BackendOptions) {
    use wgpu::Dx12UseFrameLatencyWaitableObject::{self as Signal, DontWait};
    options.dx12.latency_waitable_object = Signal::from_env().unwrap_or(DontWait);
}

/// Whether nothing else keeps the driver from falling behind: without the screen's signal it takes every picture at once.
static FALLS_BEHIND: AtomicBool = AtomicBool::new(false);

/// Holds the next picture back until the driver has finished the one before the last. Otherwise the pictures of an
/// animation queue up in a driver on the processor, and the window shows what happened long ago.
#[derive(Default)]
pub struct Pace {
    last: Option<wgpu::SubmissionIndex>,
}

impl Pace {
    /// Call it before each picture; where the screen sets the pace it does nothing.
    pub fn before_picture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if FALLS_BEHIND.load(Ordering::Relaxed) {
            self.keep(device, queue);
        }
    }

    fn keep(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        // Whatever was handed over so far lies before this mark, also what Skia gave to the same queue by itself.
        let mark = queue.submit([]);
        if let Some(submission) = self.last.replace(mark) {
            let wait = wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(5)),
            };
            // A lost device is reported where something is drawn on it.
            let _ = device.poll(wait);
        }
    }
}

/// Sets what draws the window. Call it first of all in `main`'s thread: it may set a variable of the process.
pub fn configure(selector: BackendSelector) -> BackendSelector {
    let mut settings = WGPUSettings::default();
    // `WGPU_BACKEND` stays the person's word.
    let asked = std::env::var_os("WGPU_BACKEND").is_some();
    let found: Vec<_> = if asked {
        vec![(settings.backends, drivers(settings.backends, &settings))]
    } else {
        // Loading a driver takes its time: the next is asked only while there is no card.
        let mut found = Vec::new();
        for backends in PREFERRED {
            let types = drivers(backends, &settings);
            let card = types.iter().any(|kind| *kind != DeviceType::Cpu);
            found.push((backends, types));
            if card {
                break;
            }
        }
        found
    };
    if let Some((backends, card)) = choose(&found) {
        settings.backends = backends;
        if !card {
            without_a_screen(&mut settings.backend_options);
            FALLS_BEHIND.store(backends == Backends::DX12, Ordering::Relaxed);
            // SAFETY: the app has started no thread yet.
            unsafe { std::env::set_var(SLINT_TAKES_CPU, "1") };
        }
        #[cfg(target_os = "linux")]
        if backends == Backends::GL
            && let Some(opened) = opengl::configuration(&settings)
        {
            return selector.require_wgpu_30(opened);
        }
    }
    selector.require_wgpu_30(WGPUConfiguration::Automatic(settings))
}

/// What the person reads when the window could not be opened; Slint's own words name a variable that helps only when
/// there is a driver at all.
#[must_use]
pub fn start_failure(error: &str) -> String {
    if error.contains("no GPU-backed WGPU adapter") {
        "Pairdraw cannot start: no graphics driver was found, neither Vulkan nor OpenGL. Install your system's \
         graphics drivers (Mesa on Linux)."
            .to_owned()
    } else {
        error.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_goes_before_a_driver_on_the_processor() {
        use DeviceType::{Cpu, IntegratedGpu, Other};
        let vulkan = |types: &[DeviceType]| (Backends::VULKAN, types.to_vec());
        let gl = |types: &[DeviceType]| (Backends::GL, types.to_vec());
        assert_eq!(
            choose(&[vulkan(&[Cpu, IntegratedGpu])]),
            Some((Backends::VULKAN, true))
        );
        assert_eq!(
            choose(&[vulkan(&[Cpu]), gl(&[Other])]),
            Some((Backends::GL, true))
        );
        assert_eq!(
            choose(&[vulkan(&[Cpu]), gl(&[Cpu])]),
            Some((Backends::VULKAN, false))
        );
        assert_eq!(
            choose(&[vulkan(&[]), gl(&[Cpu])]),
            Some((Backends::GL, false))
        );
        assert_eq!(choose(&[vulkan(&[]), gl(&[])]), None);
    }

    #[test]
    fn pictures_drawn_on_the_processor_wait_for_no_screen() {
        let mut options = wgpu::BackendOptions::default();
        without_a_screen(&mut options);
        assert!(matches!(
            options.dx12.latency_waitable_object,
            wgpu::Dx12UseFrameLatencyWaitableObject::DontWait
        ));
    }

    #[test]
    fn the_driver_is_never_more_than_two_pictures_behind() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Some(Ok(adapter)) =
            at_once(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        else {
            println!("no driver here");
            return;
        };
        let (device, queue) = at_once(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("an answer")
            .expect("a device");
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 64 << 20,
                usage,
                mapped_at_creation: false,
            })
        };
        let from = buffer(wgpu::BufferUsages::COPY_SRC);
        let to = buffer(wgpu::BufferUsages::COPY_DST);
        let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut pace = Pace::default();
        for given in 0..40 {
            pace.keep(&device, &queue);
            let behind = given - done.load(Ordering::SeqCst);
            assert!(behind <= 1, "{behind} pictures wait before picture {given}");
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            for _ in 0..4 {
                encoder.copy_buffer_to_buffer(&from, 0, &to, 0, 64 << 20);
            }
            queue.submit([encoder.finish()]);
            let done = std::sync::Arc::clone(&done);
            queue.on_submitted_work_done(move || {
                done.fetch_add(1, Ordering::SeqCst);
            });
        }
    }

    #[test]
    fn a_missing_driver_is_said_in_plain_words() {
        let said = start_failure("no GPU-backed WGPU adapter is available. Set SLINT_WGPU_CPU=1");
        assert!(said.contains("graphics driver") && !said.contains("SLINT"));
        assert_eq!(start_failure("no display"), "no display");
    }
}
