//! Browser toolbar decisions (`src/app/browser/toolbar.ts`).

use crate::state::{BROWSER_DEVICES, BrowserDevice, normalize_zoom};
use crate::url::{BrowserUrlPolicy, BrowserUrlRejection, browser_url_policy};

/// Why the toolbar will not ask the window to move. `Desktop` means this build has no window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserToolbarRefusal {
    Empty,
    Scheme,
    Invalid,
    Desktop,
}

impl BrowserToolbarRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Scheme => "scheme",
            Self::Invalid => "invalid",
            Self::Desktop => "desktop",
        }
    }
}

impl From<BrowserUrlRejection> for BrowserToolbarRefusal {
    fn from(reason: BrowserUrlRejection) -> Self {
        match reason {
            BrowserUrlRejection::Empty => Self::Empty,
            BrowserUrlRejection::Scheme => Self::Scheme,
            BrowserUrlRejection::Invalid => Self::Invalid,
        }
    }
}

/// The address the toolbar may hand to the window. The browser build has no window, so it
/// refuses before the policy runs. A bare host is normalized here; Rust only accepts a full
/// http(s) URL.
pub fn browser_address_request(
    input: &str,
    desktop: bool,
) -> Result<String, BrowserToolbarRefusal> {
    if !desktop {
        return Err(BrowserToolbarRefusal::Desktop);
    }
    match browser_url_policy(input) {
        BrowserUrlPolicy::Ok { url } => Ok(url),
        BrowserUrlPolicy::Err { reason, .. } => Err(reason.into()),
    }
}

/// Zoom the toolbar may store, clamped to the offered range. The browser build cannot apply it.
pub fn browser_zoom_request(percent: f64, desktop: bool) -> Result<i32, BrowserToolbarRefusal> {
    if !desktop {
        return Err(BrowserToolbarRefusal::Desktop);
    }
    Ok(normalize_zoom(percent))
}

/// The window says this when the user leaves an element pick without choosing.
const BROWSER_PICK_CANCELLED: &str = "The pick was cancelled";

/// A capture failure, or a quiet cancel the toolbar should not treat as a crash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserCaptureFailure {
    Cancelled,
    Detail(String),
}

pub fn browser_capture_failure(detail: &str) -> BrowserCaptureFailure {
    if detail == BROWSER_PICK_CANCELLED {
        BrowserCaptureFailure::Cancelled
    } else {
        BrowserCaptureFailure::Detail(detail.to_owned())
    }
}

/// The device preset the toolbar may apply. An unknown id is the desktop size.
pub fn browser_device_request(
    id: &str,
    desktop: bool,
) -> Result<BrowserDevice, BrowserToolbarRefusal> {
    if !desktop {
        return Err(BrowserToolbarRefusal::Desktop);
    }
    Ok(BROWSER_DEVICES
        .iter()
        .find(|entry| entry.id == id)
        .copied()
        .unwrap_or(BROWSER_DEVICES[0]))
}
