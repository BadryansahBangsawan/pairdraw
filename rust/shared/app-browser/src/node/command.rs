//! The desktop command wrappers for browser snapshots (`src/app/browser/node/command.ts`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::editor::BrowserEditor;
use crate::node::apply::{create_browser_node_from_page, refresh_browser_node_from_page};
use crate::node::load::{BROWSER_SNAPSHOT_LOAD_MS, BrowserPageWait, wait_for_browser_page};
use crate::node::session::{
    BrowserNodeActions, BrowserNodeLoadWait, BrowserNodeOutcome, BrowserNodeRefreshActions,
    BrowserNodeSession,
};
use crate::state::BrowserSessionState;
use crate::webview::Webview;
use crate::window::{navigate_browser_window, screenshot_browser};

/// The window session this build has now. A browser build reports that it is not the desktop app.
pub fn browser_node_session(state: &BrowserSessionState, desktop: bool) -> BrowserNodeSession {
    BrowserNodeSession {
        desktop,
        open: state.open,
        url: state.url.clone(),
        preset: state.device.clone(),
    }
}

struct CommandNodeActions<'a> {
    webview: &'a dyn Webview,
    state: &'a BrowserSessionState,
}

impl BrowserNodeActions for CommandNodeActions<'_> {
    fn screenshot(&mut self) -> Result<Vec<u8>, String> {
        screenshot_browser(self.webview, "visible")
    }

    fn captured_address(&mut self) -> Option<String> {
        self.state.url.clone()
    }
}

/// A snapshot of the page the built-in window is showing. Outside the desktop app this refuses
/// and creates nothing. It does not open a window, and nothing calls it when a file opens.
pub fn create_browser_node(
    editor: &mut dyn BrowserEditor,
    webview: &dyn Webview,
    state: &BrowserSessionState,
    desktop: bool,
    refreshed_at: &str,
) -> BrowserNodeOutcome {
    let session = browser_node_session(state, desktop);
    let mut actions = CommandNodeActions { webview, state };
    create_browser_node_from_page(editor, &session, &mut actions, refreshed_at)
}

/// The state the refresh command actions and its page-load wait share. Navigating in the TS
/// command awaits the lazy Tauri bridge before invoking, so the window move is requested after
/// the wait has begun; `pending_navigate` keeps that order.
struct SharedRefresh<'a> {
    webview: &'a dyn Webview,
    state: RefCell<&'a mut BrowserSessionState>,
    pending_navigate: RefCell<Option<String>>,
}

struct WebviewLoadWait<'a> {
    shared: Rc<SharedRefresh<'a>>,
    wait: BrowserPageWait,
    nav_result: Option<Result<(), String>>,
}

impl BrowserNodeLoadWait for WebviewLoadWait<'_> {
    fn armed(&mut self) -> Result<(), String> {
        match self.wait.armed_result() {
            Some(result) => result,
            // `Webview::listen` is synchronous, so this only happens if a caller defers it.
            None => Err(crate::node::load::BROWSER_NODE_LOAD_TIMEOUT.to_owned()),
        }
    }

    fn begin(&mut self) {
        let webview = self.shared.webview;
        let deadline = self.wait.deadline_ms();
        self.wait
            .begin_with(&mut |on_time| webview.schedule(deadline, on_time));
        if let Some(url) = self.shared.pending_navigate.borrow_mut().take() {
            let mut state = self.shared.state.borrow_mut();
            let result = navigate_browser_window(self.shared.webview, &mut state, &url);
            self.nav_result = Some(result);
        }
    }

    fn done(&mut self) -> Result<String, String> {
        if let Some(Err(error)) = self.nav_result.take() {
            return Err(error);
        }
        if let Some(result) = self.wait.done_result() {
            return result;
        }
        self.shared.webview.pump();
        self.wait
            .done_result()
            .unwrap_or_else(|| Err(crate::node::load::BROWSER_NODE_LOAD_TIMEOUT.to_owned()))
    }

    fn cancel(&mut self) {
        self.wait.cancel();
    }
}

struct CommandRefreshActions<'a> {
    shared: Rc<SharedRefresh<'a>>,
}

impl BrowserNodeActions for CommandRefreshActions<'_> {
    fn screenshot(&mut self) -> Result<Vec<u8>, String> {
        screenshot_browser(self.shared.webview, "visible")
    }

    fn captured_address(&mut self) -> Option<String> {
        self.shared.state.borrow().url.clone()
    }
}

impl<'a> BrowserNodeRefreshActions<'a> for CommandRefreshActions<'a> {
    fn navigate(&mut self, url: &str) -> Result<(), String> {
        *self.shared.pending_navigate.borrow_mut() = Some(url.to_owned());
        Ok(())
    }

    fn wait_for_load(&mut self) -> Result<Box<dyn BrowserNodeLoadWait + 'a>, String> {
        let wait = wait_for_browser_page(self.shared.webview, BROWSER_SNAPSHOT_LOAD_MS);
        Ok(Box::new(WebviewLoadWait {
            shared: Rc::clone(&self.shared),
            wait,
            nav_result: None,
        }))
    }
}

/// A new picture of the snapshot's stored page. Outside the desktop app, or when the window is
/// closed, the layer stays as it was. A closed window is not opened.
pub fn refresh_browser_node(
    editor: &mut dyn BrowserEditor,
    node_id: &str,
    webview: &dyn Webview,
    state: &mut BrowserSessionState,
    desktop: bool,
    refreshed_at: &str,
) -> BrowserNodeOutcome {
    let session = browser_node_session(state, desktop);
    let shared = Rc::new(SharedRefresh {
        webview,
        state: RefCell::new(state),
        pending_navigate: RefCell::new(None),
    });
    let mut actions = CommandRefreshActions { shared };
    refresh_browser_node_from_page(editor, node_id, &session, &mut actions, refreshed_at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser_node::{BrowserNodeRecord, PluginDataEntry, with_browser_node};
    use crate::node::failure::code;
    use crate::node::session::{BrowserNodeOutcome, BrowserNodeSession};
    use crate::state::BrowserSessionState;

    struct BareWebview;

    impl Webview for BareWebview {
        fn open(&self, _url: &str) -> Result<(), String> {
            Err("unused".into())
        }
        fn navigate(&self, _url: &str) -> Result<(), String> {
            Err("unused".into())
        }
        fn back(&self) -> Result<(), String> {
            Err("unused".into())
        }
        fn forward(&self) -> Result<(), String> {
            Err("unused".into())
        }
        fn reload(&self) -> Result<(), String> {
            Err("unused".into())
        }
        fn set_zoom(&self, _percent: f64) -> Result<(), String> {
            Err("unused".into())
        }
        fn set_device(&self, _width: f64, _height: f64) -> Result<(), String> {
            Err("unused".into())
        }
        fn close(&self) -> Result<(), String> {
            Err("unused".into())
        }
        fn evaluate(
            &self,
            _request: &crate::webview::ScriptRequest,
        ) -> Result<serde_json::Value, String> {
            Err("unused".into())
        }
        fn screenshot(&self, _kind: &str) -> Result<serde_json::Value, String> {
            Err("unused".into())
        }
        fn listen(
            &self,
            _channel: crate::webview::WebviewChannel,
            _handler: Box<dyn FnMut(serde_json::Value) + 'static>,
        ) -> Result<Box<dyn FnOnce()>, String> {
            Err("unused".into())
        }
        fn schedule(&self, _ms: f64, _on_time: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()> {
            Box::new(|| {})
        }
    }

    struct SnapshotEditor {
        plugin_data: Vec<PluginDataEntry>,
    }

    impl BrowserEditor for SnapshotEditor {
        fn node(&self, node_id: &str) -> Option<crate::editor::NodeSnapshot> {
            (node_id == "n1").then(|| crate::editor::NodeSnapshot {
                plugin_data: self.plugin_data.clone(),
                fills: Vec::new(),
            })
        }
        fn current_page_id(&self) -> String {
            "p1".into()
        }
        fn record_edit(&mut self, _label: &str) {}
        fn store_image(&mut self, _hash: &str, _png: &[u8]) {}
        fn create_image_node(
            &mut self,
            _kind: &str,
            _page_id: &str,
            _props: crate::editor::ImageNodeProps,
        ) -> String {
            "created".into()
        }
        fn update_node(&mut self, _node_id: &str, _patch: crate::editor::NodePatch) {}
        fn update_plugin_data_with_undo(
            &mut self,
            _node_id: &str,
            _plugin_data: Vec<PluginDataEntry>,
            _label: &str,
        ) {
        }
        fn select(&mut self, _ids: &[String]) {}
    }

    fn editor() -> SnapshotEditor {
        let record = BrowserNodeRecord {
            url: "https://example.com/docs".into(),
            width: 1.0,
            height: 1.0,
            preset: "desktop".into(),
            refreshed_at: "2026-11-13T00:00:00.000Z".into(),
        };
        SnapshotEditor {
            plugin_data: with_browser_node(&[], Some(&record.to_json())),
        }
    }

    #[test]
    fn a_browser_build_refuses_before_asking_the_window() {
        let webview = BareWebview;
        let state = BrowserSessionState::default();
        let mut editor = editor();
        assert_eq!(
            create_browser_node(
                &mut editor,
                &webview,
                &state,
                false,
                "2026-11-13T00:00:00.000Z"
            ),
            BrowserNodeOutcome::error(code::DESKTOP_ONLY)
        );
        let mut open_state = BrowserSessionState {
            open: true,
            url: Some("https://example.com/docs".into()),
            ..BrowserSessionState::default()
        };
        assert_eq!(
            refresh_browser_node(
                &mut editor,
                "n1",
                &webview,
                &mut open_state,
                false,
                "2026-11-13T00:00:00.000Z"
            ),
            BrowserNodeOutcome::error(code::DESKTOP_ONLY)
        );
        let session = browser_node_session(
            &BrowserSessionState {
                open: true,
                url: Some("https://example.com/".into()),
                device: "iphone-14".into(),
                ..BrowserSessionState::default()
            },
            true,
        );
        assert_eq!(
            session,
            BrowserNodeSession {
                desktop: true,
                open: true,
                url: Some("https://example.com/".into()),
                preset: "iphone-14".into(),
            }
        );
    }
}
