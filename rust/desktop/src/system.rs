//! What the app asks the system outside macOS, one file for each system.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
pub use linux::{choose_display, pointer, wants_less_motion};
#[cfg(windows)]
pub use windows::{open_address, pointer, wants_less_motion};
