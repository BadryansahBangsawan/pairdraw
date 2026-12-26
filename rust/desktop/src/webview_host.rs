//! The windows that hold the system's webview outside macOS, for the built-in browser (`browser`) and the hidden page
//! that styles pasted code (`styler`). Each is a window of its own, as on macOS. Everything runs on the window's
//! thread.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
pub use linux::{Host, pump, snapshot, start};
#[cfg(windows)]
pub use windows::{Host, pump, snapshot};

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use skia_safe::image::RequiredProperties;
use skia_safe::{EncodedImageFormat, IRect, Image};

use crate::browser::ShotRect;

/// How long a wait gives the system's events at a time.
pub const PAUSE: Duration = Duration::from_millis(4);

/// Runs the system's waiting events, then rests a moment. For loops that wait for a page.
pub fn wait_a_moment() {
    pump();
    std::thread::sleep(PAUSE);
}

/// Where the built-in browser keeps its cookies and storage, apart from the app's own, as the web app's shell does.
pub fn browser_data() -> Result<PathBuf, String> {
    let roots = desktop_services::system_roots().map_err(|error| error.to_string())?;
    let directory = desktop_services::app_data_dir(&roots).join("browser-webview");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    Ok(directory)
}

/// A picture the page was asked for, as PNG in the pixels of the display.
pub struct Shot(mpsc::Receiver<Result<Vec<u8>, String>>);

impl Shot {
    fn new() -> (mpsc::Sender<Result<Vec<u8>, String>>, Self) {
        let (tx, rx) = mpsc::channel();
        (tx, Self(rx))
    }

    pub fn wait(self, longest: Duration) -> Result<Vec<u8>, String> {
        let deadline = Instant::now() + longest;
        loop {
            match self.0.try_recv() {
                Ok(taken) => return taken,
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err("The page did not answer".to_owned());
                }
                Err(mpsc::TryRecvError::Empty) if Instant::now() >= deadline => {
                    return Err("The snapshot timed out".to_owned());
                }
                Err(mpsc::TryRecvError::Empty) => wait_a_moment(),
            }
        }
    }
}

/// The part of the page's picture, whose pixels are `scale` to a point of the page.
fn part_as_png(image: &Image, part: ShotRect, scale: (f64, f64)) -> Result<Vec<u8>, String> {
    let nothing = || "The page returned no picture".to_owned();
    let part = IRect::intersect(
        &IRect::from_xywh(
            (part.x * scale.0).round() as i32,
            (part.y * scale.1).round() as i32,
            (part.width * scale.0).round() as i32,
            (part.height * scale.1).round() as i32,
        ),
        &IRect::from_wh(image.width(), image.height()),
    )
    .ok_or_else(nothing)?;
    let image = image
        .make_subset(None, part, RequiredProperties::default())
        .ok_or_else(nothing)?;
    let png = image
        .encode(None, EncodedImageFormat::PNG, None)
        .ok_or("The picture could not be saved as PNG")?;
    Ok(png.as_bytes().to_vec())
}
