//! Waiting for a snapshot page to load (`src/app/browser/node/load.ts`).

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use serde_json::Value;

use crate::js::js_trim;
use crate::webview::{Webview, WebviewChannel};

/// How long a snapshot refresh waits for the window to finish loading the page.
pub const BROWSER_SNAPSHOT_LOAD_MS: f64 = 10_000.0;

/// A scheduled callback and the function that clears it, as `setTimeout`/`clearTimeout` pair.
type TimerCallback = Box<dyn FnOnce() + 'static>;
/// The deadline scheduler: given a callback, arms it and returns its clear function.
type Scheduler<'a> = &'a mut dyn FnMut(TimerCallback) -> TimerCallback;

/// Shown when that wait ends with no finished page.
pub const BROWSER_NODE_LOAD_TIMEOUT: &str = "The page did not finish loading.";

struct Core {
    deadline_ms: f64,
    accepting: bool,
    finished: bool,
    armed: Option<Result<(), String>>,
    done: Option<Result<String, String>>,
    unsubscribe: Option<Box<dyn FnOnce()>>,
    clear_timer: Option<Box<dyn FnOnce()>>,
}

impl Core {
    fn stop(&mut self) {
        if let Some(unsubscribe) = self.unsubscribe.take() {
            unsubscribe();
        }
        if let Some(clear) = self.clear_timer.take() {
            clear();
        }
    }

    fn finish(&mut self, settle: impl FnOnce(&mut Self)) {
        if self.finished {
            return;
        }
        self.finished = true;
        self.stop();
        settle(self);
    }
}

/// The state machine behind `waitForBrowserPage`: reports are ignored until `begin`, and
/// `cancel` or the deadline both drop the listener.
#[derive(Clone)]
pub struct BrowserPageWait {
    core: Rc<RefCell<Core>>,
}

impl BrowserPageWait {
    pub fn new(deadline_ms: f64) -> Self {
        Self {
            core: Rc::new(RefCell::new(Core {
                deadline_ms,
                accepting: false,
                finished: false,
                armed: None,
                done: None,
                unsubscribe: None,
                clear_timer: None,
            })),
        }
    }

    pub fn deadline_ms(&self) -> f64 {
        self.core.borrow().deadline_ms
    }

    /// A page-report handler that feeds this wait (captures a weak reference, as the TS
    /// listener closure captures the deferreds).
    pub fn handler(&self) -> Box<dyn FnMut(Value) + 'static> {
        let weak: Weak<RefCell<Core>> = Rc::downgrade(&self.core);
        Box::new(move |payload| {
            if let Some(core) = weak.upgrade() {
                Self { core }.on_payload(&payload);
            }
        })
    }

    /// Pays the report schema: an object with a string `url` and a string `title`; the address is
    /// trimmed and an empty one keeps waiting.
    pub fn on_payload(&self, payload: &Value) {
        let mut core = self.core.borrow_mut();
        if !core.accepting || core.finished {
            return;
        }
        let Some(object) = payload.as_object() else {
            return;
        };
        let (Some(Value::String(url)), Some(Value::String(_title))) =
            (object.get("url"), object.get("title"))
        else {
            return;
        };
        let url = js_trim(url).to_owned();
        if url.is_empty() {
            return;
        }
        core.finish(|core| {
            if core.done.is_none() {
                core.done = Some(Ok(url));
            }
        });
    }

    /// The `listen` call settled with the unsubscribe function, or with an error.
    pub fn attach_listener(&self, result: Result<Box<dyn FnOnce()>, String>) {
        match result {
            Ok(unsubscribe) => {
                let mut core = self.core.borrow_mut();
                core.unsubscribe = Some(unsubscribe);
                if core.finished {
                    core.stop();
                } else if core.armed.is_none() {
                    core.armed = Some(Ok(()));
                }
            }
            Err(error) => {
                let mut core = self.core.borrow_mut();
                if core.armed.is_none() {
                    core.armed = Some(Err(error.clone()));
                }
                core.finish(|core| {
                    if core.done.is_none() {
                        core.done = Some(Err(error));
                    }
                });
            }
        }
    }

    /// Arms the deadline (`begin()`). `schedule` calls `on_time` after `deadline_ms` and returns
    /// its clear function; it may run `on_time` before returning.
    pub fn begin_with(&self, schedule: Scheduler<'_>) {
        {
            let mut core = self.core.borrow_mut();
            if core.finished || core.accepting {
                return;
            }
            core.accepting = true;
        }
        let weak = Rc::downgrade(&self.core);
        let on_time: Box<dyn FnOnce() + 'static> = Box::new(move || {
            if let Some(core) = weak.upgrade() {
                let wait = Self { core };
                let mut core = wait.core.borrow_mut();
                core.finish(|core| {
                    if core.done.is_none() {
                        core.done = Some(Err(BROWSER_NODE_LOAD_TIMEOUT.to_owned()));
                    }
                });
            }
        });
        let clear = schedule(on_time);
        let mut core = self.core.borrow_mut();
        if core.finished {
            drop(core);
            clear();
        } else {
            core.clear_timer = Some(clear);
        }
    }

    pub fn cancel(&self) {
        let mut core = self.core.borrow_mut();
        core.finish(|core| {
            if core.done.is_none() {
                core.done = Some(Err(BROWSER_NODE_LOAD_TIMEOUT.to_owned()));
            }
            if core.armed.is_none() {
                core.armed = Some(Err(BROWSER_NODE_LOAD_TIMEOUT.to_owned()));
            }
        });
    }

    pub fn armed_result(&self) -> Option<Result<(), String>> {
        self.core.borrow().armed.clone()
    }

    pub fn done_result(&self) -> Option<Result<String, String>> {
        self.core.borrow().done.clone()
    }

    pub fn is_finished(&self) -> bool {
        self.core.borrow().finished
    }
}

/// Subscribes to `browser:page` and returns the wait, as `waitForBrowserPage` wires
/// `listenForBrowserPage`.
pub fn wait_for_browser_page(webview: &dyn Webview, deadline_ms: f64) -> BrowserPageWait {
    let wait = BrowserPageWait::new(deadline_ms);
    let handler = wait.handler();
    let result = webview.listen(WebviewChannel::Page, handler);
    wait.attach_listener(result);
    wait
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn payload(url: &str) -> Value {
        serde_json::json!({ "url": url, "title": "T" })
    }

    #[test]
    fn reports_before_begin_are_ignored_and_a_trimmed_url_resolves() {
        let wait = BrowserPageWait::new(10_000.0);
        let unsubscribed = Rc::new(Cell::new(false));
        let flag = Rc::clone(&unsubscribed);
        wait.attach_listener(Ok(Box::new(move || flag.set(true))));
        wait.on_payload(&payload("https://old.example/"));
        assert!(wait.done_result().is_none());
        let mut schedule =
            |_on_time: Box<dyn FnOnce() + 'static>| -> Box<dyn FnOnce()> { Box::new(|| {}) };
        wait.begin_with(&mut schedule);
        wait.on_payload(&payload("   "));
        wait.on_payload(&serde_json::json!({ "url": "https://x/" }));
        assert!(wait.done_result().is_none());
        wait.on_payload(&payload("  https://new.example/docs  "));
        assert_eq!(
            wait.done_result(),
            Some(Ok("https://new.example/docs".into()))
        );
        assert!(unsubscribed.get());
    }

    #[test]
    fn a_synchronous_deadline_rejects_and_clears() {
        let wait = BrowserPageWait::new(10_000.0);
        let unsubscribed = Rc::new(Cell::new(false));
        let flag = Rc::clone(&unsubscribed);
        wait.attach_listener(Ok(Box::new(move || flag.set(true))));
        let cleared = Rc::new(Cell::new(false));
        let clear_flag = Rc::clone(&cleared);
        let mut schedule = |on_time: Box<dyn FnOnce() + 'static>| -> Box<dyn FnOnce()> {
            on_time();
            let clear_flag = Rc::clone(&clear_flag);
            Box::new(move || clear_flag.set(true))
        };
        wait.begin_with(&mut schedule);
        assert_eq!(
            wait.done_result(),
            Some(Err(BROWSER_NODE_LOAD_TIMEOUT.into()))
        );
        assert!(unsubscribed.get() && cleared.get());
    }

    #[test]
    fn cancel_rejects_and_a_late_listener_is_stopped() {
        let wait = BrowserPageWait::new(10_000.0);
        wait.cancel();
        assert_eq!(
            wait.armed_result(),
            Some(Err(BROWSER_NODE_LOAD_TIMEOUT.into()))
        );
        assert_eq!(
            wait.done_result(),
            Some(Err(BROWSER_NODE_LOAD_TIMEOUT.into()))
        );
        let stopped = Rc::new(Cell::new(false));
        let flag = Rc::clone(&stopped);
        wait.attach_listener(Ok(Box::new(move || flag.set(true))));
        assert!(stopped.get());
    }
}
