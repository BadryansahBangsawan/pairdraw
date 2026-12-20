//! The browser session state (`src/app/browser/state.ts`).
//!
//! What the toolbar and the MCP tools read. Only the browser window's own reports change it.

/// A device size the browser can emulate: the window's content size. Pixel density is not
/// emulated; the webview keeps the screen's own scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrowserDevice {
    pub id: &'static str,
    pub width: u32,
    pub height: u32,
}

/// The presets the toolbar offers. `desktop` is the browser's own size, so it has no dimensions.
pub const BROWSER_DEVICES: [BrowserDevice; 4] = [
    BrowserDevice {
        id: "desktop",
        width: 0,
        height: 0,
    },
    BrowserDevice {
        id: "iphone-14",
        width: 390,
        height: 844,
    },
    BrowserDevice {
        id: "pixel-7",
        width: 412,
        height: 915,
    },
    BrowserDevice {
        id: "ipad-air",
        width: 820,
        height: 1180,
    },
];

/// The zoom range the toolbar allows, in percent.
pub const BROWSER_ZOOM_MIN: i32 = 25;
pub const BROWSER_ZOOM_MAX: i32 = 400;

/// What the toolbar and the MCP tools read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserSessionState {
    pub open: bool,
    /// The URL the page was last asked to load, or none while nothing is open.
    pub url: Option<String>,
    pub title: String,
    pub loading: bool,
    /// Zoom in percent, as the toolbar shows it.
    pub zoom: i32,
    pub device: String,
}

impl Default for BrowserSessionState {
    fn default() -> Self {
        Self {
            open: false,
            url: None,
            title: String::new(),
            loading: false,
            zoom: 100,
            device: "desktop".to_owned(),
        }
    }
}

/// Whether the toolbar's browser popover is open. Home opens it for a new design when the person
/// starts from a page in the browser.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserToolbarState {
    pub open: bool,
}

/// What the browser window reports after it loads a page. Every field is the window's own account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserPageReport {
    pub url: String,
    pub title: String,
}

/// Applies a navigation the window accepted.
pub fn mark_navigating(state: &mut BrowserSessionState, url: &str) {
    state.open = true;
    state.url = Some(url.to_owned());
    state.title.clear();
    state.loading = true;
}

/// Applies what the window reports once a page is shown.
pub fn mark_page_loaded(state: &mut BrowserSessionState, report: &BrowserPageReport) {
    state.open = true;
    state.url = Some(report.url.clone());
    state.title = report.title.clone();
    state.loading = false;
}

/// The page failed to load: the address stays, and the toolbar stops showing progress.
pub fn mark_load_failed(state: &mut BrowserSessionState) {
    state.loading = false;
}

/// Zoom is clamped to the range the toolbar offers, so a persisted or reported value cannot
/// exceed it.
pub fn normalize_zoom(percent: f64) -> i32 {
    if !percent.is_finite() {
        return 100;
    }
    // JavaScript's Math.round rounds half toward positive infinity.
    let rounded = (percent + 0.5).floor();
    let clamped = rounded.clamp(f64::from(BROWSER_ZOOM_MIN), f64::from(BROWSER_ZOOM_MAX));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "clamped to the 25..=400 zoom range"
    )]
    {
        clamped as i32
    }
}

pub fn set_zoom(state: &mut BrowserSessionState, percent: f64) {
    state.zoom = normalize_zoom(percent);
}

/// An unknown preset id falls back to `desktop` rather than leaving the browser in no size at all.
pub fn set_device(state: &mut BrowserSessionState, id: &str) {
    state.device = if BROWSER_DEVICES.iter().any(|device| device.id == id) {
        id.to_owned()
    } else {
        "desktop".to_owned()
    };
}

/// The preset the toolbar has selected.
pub fn current_device(state: &BrowserSessionState) -> BrowserDevice {
    BROWSER_DEVICES
        .iter()
        .find(|device| device.id == state.device)
        .copied()
        .unwrap_or(BROWSER_DEVICES[0])
}

/// The browser closed, however it closed: nothing about the page survives into the next session.
pub fn mark_closed(state: &mut BrowserSessionState) {
    state.open = false;
    state.url = None;
    state.title.clear();
    state.loading = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_and_close_drive_the_session() {
        let mut state = BrowserSessionState::default();
        mark_navigating(&mut state, "https://example.com/");
        assert!(state.open && state.loading);
        mark_load_failed(&mut state);
        assert!(!state.loading);
        assert_eq!(state.url.as_deref(), Some("https://example.com/"));
        mark_page_loaded(
            &mut state,
            &BrowserPageReport {
                url: "https://example.com/final".into(),
                title: "Example".into(),
            },
        );
        assert_eq!(state.title, "Example");
        mark_closed(&mut state);
        assert!(!state.open && state.url.is_none() && state.title.is_empty());
    }

    #[test]
    fn zoom_and_devices_are_clamped() {
        assert_eq!(normalize_zoom(10.0), 25);
        assert_eq!(normalize_zoom(1000.0), 400);
        assert_eq!(normalize_zoom(133.7), 134);
        assert_eq!(normalize_zoom(f64::NAN), 100);
        let mut state = BrowserSessionState::default();
        set_device(&mut state, "iphone-14");
        assert_eq!(current_device(&state).width, 390);
        set_device(&mut state, "watch");
        assert_eq!(current_device(&state).id, "desktop");
    }
}
