//! A new picture of a browser snapshot (`src/app/browser/node/command.ts`), for a call that waits beside the window. The
//! snapshot may be of another page than the one in the window: the window goes there first, and the picture is taken once
//! that page has loaded.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use app_browser::editor::BrowserEditor;
use app_browser::node::apply::refresh_browser_node_from_page;
use app_browser::node::command::{browser_node_session, refresh_browser_node};
use app_browser::node::load::{
    BROWSER_NODE_LOAD_TIMEOUT, BROWSER_SNAPSHOT_LOAD_MS, BrowserPageWait, wait_for_browser_page,
};
use app_browser::node::session::{
    BrowserNodeActions, BrowserNodeLoadWait, BrowserNodeOutcome, BrowserNodeRefreshActions,
};
use app_browser::window::{navigate_browser_window, screenshot_browser};
use core_editor::later;

use super::{BrowserHub, PageOfCall};

/// Refreshes the snapshot `id` from the page of `hub`. A call that is held runs again until its page is there; the
/// window goes to it once.
pub fn refresh_snapshot(
    editor: &mut dyn BrowserEditor,
    id: &str,
    hub: &Rc<BrowserHub>,
) -> BrowserNodeOutcome {
    let page = PageOfCall(hub.webview());
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    if !later::is_held() {
        return refresh_browser_node(editor, id, &page, &mut hub.state.borrow_mut(), true, &now);
    }
    // Which page was open counts as it was at first: by the next run the window has moved.
    let at_first = (browser_node_session(&hub.state.borrow(), true), now);
    let first = later::look_for("the browser at first".to_owned(), || {
        let first = at_first.clone();
        move || Some(first.clone())
    });
    let (session, now) = first.unwrap_or(at_first);
    let mut actions = Refresh {
        page,
        hub: Rc::clone(hub),
        url: Rc::default(),
    };
    refresh_browser_node_from_page(editor, id, &session, &mut actions, &now)
}

struct Refresh {
    page: PageOfCall,
    hub: Rc<BrowserHub>,
    /// Where the window is to go.
    url: Rc<RefCell<String>>,
}

impl BrowserNodeActions for Refresh {
    fn screenshot(&mut self) -> Result<Vec<u8>, String> {
        screenshot_browser(&self.page, "visible")
    }

    fn captured_address(&mut self) -> Option<String> {
        self.hub.state.borrow().url.clone()
    }
}

impl<'a> BrowserNodeRefreshActions<'a> for Refresh {
    fn navigate(&mut self, url: &str) -> Result<(), String> {
        url.clone_into(&mut self.url.borrow_mut());
        Ok(())
    }

    fn wait_for_load(&mut self) -> Result<Box<dyn BrowserNodeLoadWait + 'a>, String> {
        Ok(Box::new(Load {
            hub: Rc::clone(&self.hub),
            url: Rc::clone(&self.url),
        }))
    }
}

/// The window's way to the page. All of it is in [`Load::done`], which does it once for all runs of the call.
struct Load {
    hub: Rc<BrowserHub>,
    url: Rc<RefCell<String>>,
}

impl BrowserNodeLoadWait for Load {
    fn armed(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn begin(&mut self) {}

    fn done(&mut self) -> Result<String, String> {
        let loaded = later::look_for("the page of a snapshot".to_owned(), || {
            go(&self.hub, &self.url.borrow())
        });
        loaded.unwrap_or_else(|| Err(BROWSER_NODE_LOAD_TIMEOUT.to_owned()))
    }

    fn cancel(&mut self) {}
}

/// Sends the window to `url` and returns what looks whether the page has come. It listens before the window moves, so
/// that no report is missed, and has its own clock: a window that was closed has no turns.
fn go(hub: &BrowserHub, url: &str) -> impl FnMut() -> Option<Result<String, String>> + use<> {
    let webview = hub.webview();
    let wait = Listening(wait_for_browser_page(
        webview.as_ref(),
        BROWSER_SNAPSHOT_LOAD_MS,
    ));
    let mut refused = wait.0.armed_result().and_then(Result::err);
    if refused.is_none() {
        wait.0.begin_with(&mut |_| Box::new(|| {}));
        let mut state = hub.state.borrow_mut();
        refused = navigate_browser_window(webview.as_ref(), &mut state, url).err();
    }
    let late = Instant::now() + Duration::from_secs_f64(wait.0.deadline_ms() / 1000.0);
    move || {
        if let Some(refused) = refused.take() {
            return Some(Err(refused));
        }
        if wait.0.done_result().is_none() && Instant::now() >= late {
            wait.0.cancel();
        }
        wait.0.done_result()
    }
}

/// Stops listening when nobody waits any more.
struct Listening(BrowserPageWait);

impl Drop for Listening {
    fn drop(&mut self) {
        self.0.cancel();
    }
}
