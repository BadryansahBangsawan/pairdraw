//! Snapshot failures the Design panel and the agent see (`src/app/browser/node/failure.ts`).

use serde_json::{Map, Value};

/// Failure codes returned by the snapshot functions.
pub mod code {
    pub const DESKTOP_ONLY: &str = "desktop-only";
    pub const WINDOW_CLOSED: &str = "window-closed";
    pub const MISSING_LAYER: &str = "missing-layer";
    pub const NOT_SNAPSHOT: &str = "not-snapshot";
    pub const EMPTY_ADDRESS: &str = "empty-address";
    pub const SCHEME_REFUSED: &str = "scheme-refused";
    pub const INVALID_ADDRESS: &str = "invalid-address";
    pub const NO_PICTURE: &str = "no-picture";
    pub const LOAD_TIMEOUT: &str = "load-timeout";
    pub const ADDRESS_UNCAPTURED: &str = "address-uncaptured";
    pub const FAILED: &str = "failed";
}

/// `BROWSER_NODE_FAILURE`: the panel codes and the catalog keys they choose.
pub const BROWSER_NODE_FAILURE_KEYS: [(&str, &str); 11] = [
    (code::DESKTOP_ONLY, "desktopOnly"),
    (code::WINDOW_CLOSED, "snapshotWindowClosed"),
    (code::MISSING_LAYER, "snapshotMissingLayer"),
    (code::NOT_SNAPSHOT, "snapshotNotSnapshot"),
    (code::EMPTY_ADDRESS, "emptyAddress"),
    (code::SCHEME_REFUSED, "schemeRefused"),
    (code::INVALID_ADDRESS, "invalidAddress"),
    (code::NO_PICTURE, "snapshotNoPicture"),
    (code::LOAD_TIMEOUT, "snapshotLoadTimeout"),
    (code::ADDRESS_UNCAPTURED, "snapshotAddressUncaptured"),
    (code::FAILED, "snapshotFailed"),
];

/// The catalog strings a heading is chosen from. Each one is a sentence, already translated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserNodeFailureCopy {
    pub desktop_only: String,
    pub empty_address: String,
    pub scheme_refused: String,
    pub invalid_address: String,
    pub snapshot_window_closed: String,
    pub snapshot_missing_layer: String,
    pub snapshot_not_snapshot: String,
    pub snapshot_no_picture: String,
    pub snapshot_load_timeout: String,
    pub snapshot_address_uncaptured: String,
    pub snapshot_failed: String,
}

/// English catalog sentences, for a caller that speaks to a model rather than the panel.
pub fn browser_node_failure_english() -> BrowserNodeFailureCopy {
    BrowserNodeFailureCopy {
        desktop_only: "The built-in browser is part of the desktop app. It opens a page in its own window, which this browser tab cannot do.".to_owned(),
        empty_address: "Type an address to open.".to_owned(),
        scheme_refused: "The browser opens http and https addresses only.".to_owned(),
        invalid_address: "That address is not a page the browser can open.".to_owned(),
        snapshot_window_closed: "The browser window is not open.".to_owned(),
        snapshot_missing_layer: "That layer is not on the canvas.".to_owned(),
        snapshot_not_snapshot: "That layer is not a browser snapshot.".to_owned(),
        snapshot_no_picture: "The page returned no picture".to_owned(),
        snapshot_load_timeout: "The page did not finish loading.".to_owned(),
        snapshot_address_uncaptured: "The picture was not of the page that finished loading.".to_owned(),
        snapshot_failed: "The snapshot could not be updated.".to_owned(),
    }
}

impl BrowserNodeFailureCopy {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert(
            "desktopOnly".into(),
            Value::String(self.desktop_only.clone()),
        );
        map.insert(
            "emptyAddress".into(),
            Value::String(self.empty_address.clone()),
        );
        map.insert(
            "schemeRefused".into(),
            Value::String(self.scheme_refused.clone()),
        );
        map.insert(
            "invalidAddress".into(),
            Value::String(self.invalid_address.clone()),
        );
        map.insert(
            "snapshotWindowClosed".into(),
            Value::String(self.snapshot_window_closed.clone()),
        );
        map.insert(
            "snapshotMissingLayer".into(),
            Value::String(self.snapshot_missing_layer.clone()),
        );
        map.insert(
            "snapshotNotSnapshot".into(),
            Value::String(self.snapshot_not_snapshot.clone()),
        );
        map.insert(
            "snapshotNoPicture".into(),
            Value::String(self.snapshot_no_picture.clone()),
        );
        map.insert(
            "snapshotLoadTimeout".into(),
            Value::String(self.snapshot_load_timeout.clone()),
        );
        map.insert(
            "snapshotAddressUncaptured".into(),
            Value::String(self.snapshot_address_uncaptured.clone()),
        );
        map.insert(
            "snapshotFailed".into(),
            Value::String(self.snapshot_failed.clone()),
        );
        Value::Object(map)
    }
}

/// The sentence for a panel code. An unknown code uses the generic snapshot failure.
pub fn browser_node_failure_heading(code: &str, copy: &BrowserNodeFailureCopy) -> String {
    let key = BROWSER_NODE_FAILURE_KEYS
        .iter()
        .find(|(failure, _)| *failure == code)
        .map(|(_, key)| *key);
    match key {
        Some("desktopOnly") => copy.desktop_only.clone(),
        Some("snapshotWindowClosed") => copy.snapshot_window_closed.clone(),
        Some("snapshotMissingLayer") => copy.snapshot_missing_layer.clone(),
        Some("snapshotNotSnapshot") => copy.snapshot_not_snapshot.clone(),
        Some("emptyAddress") => copy.empty_address.clone(),
        Some("schemeRefused") => copy.scheme_refused.clone(),
        Some("invalidAddress") => copy.invalid_address.clone(),
        Some("snapshotNoPicture") => copy.snapshot_no_picture.clone(),
        Some("snapshotLoadTimeout") => copy.snapshot_load_timeout.clone(),
        Some("snapshotAddressUncaptured") => copy.snapshot_address_uncaptured.clone(),
        _ => copy.snapshot_failed.clone(),
    }
}
