//! Snapshot gates, addresses, presets and picture records (`src/app/browser/node/picture.ts`).

use serde_json::Value;
use url::Url;

use crate::browser_node::{BROWSER_NODE_PRESET_LIMIT, BrowserNodeRecord};
use crate::js::{js_trim, utf16_len};
use crate::node::failure::code;
use crate::node::load::BROWSER_NODE_LOAD_TIMEOUT;
use crate::node::session::BrowserNodeSession;
use crate::tools::{BROWSER_DESKTOP_ONLY, BROWSER_WINDOW_CLOSED};
use crate::url::{BrowserUrlPolicy, BrowserUrlRejection, browser_url_policy};

/// The same sentence the screenshot command uses when the window returns no PNG.
const BROWSER_NODE_NO_PICTURE: &str = "The page returned no picture";

/// Why this build cannot take a picture, or `None` when the window is open on the desktop.
pub fn browser_node_gate(session: &BrowserNodeSession) -> Option<&'static str> {
    if !session.desktop {
        return Some(code::DESKTOP_ONLY);
    }
    if !session.open {
        return Some(code::WINDOW_CLOSED);
    }
    None
}

/// The address the window's own policy would open, or the panel code for a refusal.
pub fn browser_node_address(input: &str) -> Result<String, &'static str> {
    match browser_url_policy(input) {
        BrowserUrlPolicy::Ok { url } => Ok(url),
        BrowserUrlPolicy::Err { reason, .. } => Err(match reason {
            BrowserUrlRejection::Empty => code::EMPTY_ADDRESS,
            BrowserUrlRejection::Scheme => code::SCHEME_REFUSED,
            BrowserUrlRejection::Invalid => code::INVALID_ADDRESS,
        }),
    }
}

/// The toolbar preset to store. An empty or over-long id becomes `desktop`. The picture's pixel
/// size is stored separately, because the desktop preset itself has no size.
pub fn browser_node_preset(preset: &str) -> String {
    let value = js_trim(preset);
    let len = utf16_len(value);
    if (1..=BROWSER_NODE_PRESET_LIMIT).contains(&len) {
        value.to_owned()
    } else {
        "desktop".to_owned()
    }
}

fn stored_side(side: f64) -> bool {
    side.is_finite() && side.fract() == 0.0 && (1.0..=8192.0).contains(&side)
}

/// A snapshot record for one PNG. The width and height are the picture's pixels. Bytes that are
/// not a picture, or a picture larger than a snapshot may store, do not become a record.
pub fn browser_node_picture(
    png: &[u8],
    url: &str,
    preset: &str,
    refreshed_at: &str,
) -> Result<BrowserNodeRecord, &'static str> {
    let size = if png.len() < 8 {
        None
    } else {
        sg_images::image_header(png).map(|(_, width, height)| (width, height))
    };
    let Some((width, height)) = size.filter(|(w, h)| stored_side(*w) && stored_side(*h)) else {
        return Err(code::NO_PICTURE);
    };
    let mut map = serde_json::Map::new();
    map.insert("url".into(), Value::String(url.to_owned()));
    map.insert("width".into(), crate::js::number_json(width));
    map.insert("height".into(), crate::js::number_json(height));
    map.insert("preset".into(), Value::String(browser_node_preset(preset)));
    map.insert("refreshedAt".into(), Value::String(refreshed_at.to_owned()));
    BrowserNodeRecord::from_value(&Value::Object(map)).ok_or(code::NO_PICTURE)
}

/// The panel code for a rejected action. An unknown message is the generic failure.
pub fn browser_node_action_error(error: &str) -> &'static str {
    if error.is_empty() {
        return code::NO_PICTURE;
    }
    match error {
        BROWSER_DESKTOP_ONLY => code::DESKTOP_ONLY,
        BROWSER_WINDOW_CLOSED => code::WINDOW_CLOSED,
        BROWSER_NODE_NO_PICTURE => code::NO_PICTURE,
        BROWSER_NODE_LOAD_TIMEOUT => code::LOAD_TIMEOUT,
        _ => code::FAILED,
    }
}

/// `new URL(record.url).hostname`.
pub fn url_hostname(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_owned))
        .unwrap_or_default()
}
