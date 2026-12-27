//! Software updates: the feed (`latest.json`), the download, its signature and the installation.
//!
//! The feed, the packages and the signing key are those the web-based app has read since 0.9
//! (`tools/release/release-packages/src/native/assemble.ts` writes them), so one release serves
//! both apps and an installed web-based app moves to this one by itself.
//!
//! Nothing here touches a window. Every function blocks; the app calls them from a thread.

mod feed;
#[cfg(target_os = "macos")]
mod install;
#[cfg(target_os = "linux")]
mod linux;
mod package;
mod place;
#[cfg(windows)]
mod windows;

pub use feed::{Feed, Release, UpdateError, check, platform};
#[cfg(target_os = "macos")]
pub use install::{Installed, app_of, install, open_after};
pub use package::{Progress, download, prove};
pub use place::{Place, Rest};
