//! The app window API hooks (`src/app/browser/bridge.ts`).
//!
//! The TS module exposes the browser build's test hooks on `window.pairdraw` and installs the
//! navigation benchmark hook. The native app has no `window.pairdraw`; this module keeps the
//! same guards and ownership rules over a small handle table (numbers stand in for the store,
//! hooks, handlers and collab actions the UI passes in).

use std::cell::RefCell;
use std::rc::Rc;

/// Which build features the hook guards read (`IS_BROWSER`, `import.meta.env.DEV`, the test
/// runtime flag and `appRuntimeConfig.navigationBenchmark`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BridgeFlags {
    pub browser: bool,
    pub dev: bool,
    pub test: bool,
    pub navigation_benchmark: bool,
}

/// The `test` hooks `window.pairdraw.test` holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PairdrawTestHooks {
    pub navigation: Option<f64>,
    pub collab: Option<(f64, f64)>,
    pub automation: Option<f64>,
    pub shader_playback: Option<f64>,
}

/// The `window.pairdraw` API.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PairdrawWindowApi {
    pub store: Option<f64>,
    pub open_file: Option<f64>,
    pub chat_transport: Option<f64>,
    pub test: PairdrawTestHooks,
}

/// `window.pairdraw.test.navigation` slot, shared between the installer and its disposer. Each
/// installation gets its own token, as each `createNavigationBenchmarkHooks(store)` is its own
/// object in the browser build.
#[derive(Clone, Debug, Default)]
pub struct NavigationHookSlot {
    pub current: Option<u64>,
    next: u64,
}

pub type NavigationSlot = Rc<RefCell<NavigationHookSlot>>;

/// Installs the navigation benchmark hook and returns a disposer that removes it only while it
/// is still the page's hook: a newer activation owns the global, and an older store's disposal
/// must leave it alone.
pub fn install_navigation_hooks(slot: &NavigationSlot, _hooks: f64) -> Box<dyn Fn()> {
    let token = {
        let mut state = slot.borrow_mut();
        state.next += 1;
        state.current = Some(state.next);
        state.next
    };
    let slot = Rc::clone(slot);
    Box::new(move || {
        let mut state = slot.borrow_mut();
        if state.current == Some(token) {
            state.current = None;
        }
    })
}

/// The token of the hook currently owning the page global.
pub fn current_navigation_hook(slot: &NavigationSlot) -> Option<u64> {
    slot.borrow().current
}

/// `windowAPI().getStore()`: the active store or `Pairdraw store not initialized`.
pub fn window_get_store(api: &PairdrawWindowApi) -> Result<f64, String> {
    api.store
        .ok_or_else(|| "Pairdraw store not initialized".to_owned())
}

/// The active store is set; the navigation benchmark hook is installed only in the browser build
/// with navigation benchmarking on. The returned disposer removes only this store's hook.
pub fn set_pairdraw_store(
    api: &mut PairdrawWindowApi,
    slot: &NavigationSlot,
    flags: BridgeFlags,
    store: f64,
) -> Box<dyn Fn()> {
    api.store = Some(store);
    if !flags.browser || !flags.navigation_benchmark {
        return Box::new(|| {});
    }
    install_navigation_hooks(slot, store)
}

/// Exposes collaboration actions to the test hooks (development browser builds with the test
/// runtime only).
pub fn expose_collaboration_actions(
    api: &mut PairdrawWindowApi,
    flags: BridgeFlags,
    collab: f64,
    join_room: f64,
) {
    if !flags.browser || !flags.dev || !flags.test {
        return;
    }
    api.test.collab = Some((collab, join_room));
}

/// Exposes the automation request handler to the test hooks (development browser builds with the
/// test runtime only).
pub fn expose_automation_requests(api: &mut PairdrawWindowApi, flags: BridgeFlags, handler: f64) {
    if !flags.browser || !flags.dev || !flags.test {
        return;
    }
    api.test.automation = Some(handler);
}

pub fn expose_chat_transport_override(api: &mut PairdrawWindowApi, factory: f64) {
    api.chat_transport = Some(factory);
}

/// Lets an end-to-end test read what a canvas plays. Returns a disposer that removes this
/// store's hook and only while that store still owns it.
pub fn expose_shader_playback(
    api: &Rc<RefCell<PairdrawWindowApi>>,
    flags: BridgeFlags,
    editor: f64,
) -> Box<dyn Fn()> {
    if !flags.browser || !flags.dev || !flags.test {
        return Box::new(|| {});
    }
    api.borrow_mut().test.shader_playback = Some(editor);
    let api = Rc::clone(api);
    Box::new(move || {
        let mut window = api.borrow_mut();
        if window.test.shader_playback == Some(editor) {
            window.test.shader_playback = None;
        }
    })
}

pub fn set_pairdraw_open_file_handler(api: &mut PairdrawWindowApi, open_file: f64) {
    api.open_file = Some(open_file);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_disposal_keeps_the_newest_hook() {
        let slot: NavigationSlot = Rc::new(RefCell::new(NavigationHookSlot::default()));
        let dispose_older = install_navigation_hooks(&slot, 1.0);
        let first = current_navigation_hook(&slot);
        let dispose_newest = install_navigation_hooks(&slot, 2.0);
        let newest = current_navigation_hook(&slot);
        assert!(first.is_some() && newest.is_some() && first != newest);
        dispose_older();
        assert_eq!(current_navigation_hook(&slot), newest);
        dispose_newest();
        assert_eq!(current_navigation_hook(&slot), None);
    }

    #[test]
    fn guards_keep_dev_hooks_out_of_native_builds() {
        let api = Rc::new(RefCell::new(PairdrawWindowApi::default()));
        let slot: NavigationSlot = Rc::new(RefCell::new(NavigationHookSlot::default()));
        let native = BridgeFlags::default();
        let dispose = set_pairdraw_store(&mut api.borrow_mut(), &slot, native, 7.0);
        dispose();
        assert!(current_navigation_hook(&slot).is_none());
        assert_eq!(window_get_store(&api.borrow()), Ok(7.0));
        expose_collaboration_actions(&mut api.borrow_mut(), native, 1.0, 2.0);
        expose_automation_requests(&mut api.borrow_mut(), native, 3.0);
        let shader = expose_shader_playback(&api, native, 4.0);
        assert!(api.borrow().test.collab.is_none());
        assert!(api.borrow().test.automation.is_none());
        assert!(api.borrow().test.shader_playback.is_none());
        shader();

        let dev = BridgeFlags {
            browser: true,
            dev: true,
            test: true,
            navigation_benchmark: true,
        };
        let dispose = set_pairdraw_store(&mut api.borrow_mut(), &slot, dev, 9.0);
        let token = current_navigation_hook(&slot);
        assert!(token.is_some());
        dispose();
        assert!(current_navigation_hook(&slot).is_none());
        assert_eq!(
            window_get_store(&PairdrawWindowApi::default()),
            Err("Pairdraw store not initialized".into())
        );
        assert_eq!(window_get_store(&api.borrow()), Ok(9.0));
        expose_collaboration_actions(&mut api.borrow_mut(), dev, 1.0, 2.0);
        expose_automation_requests(&mut api.borrow_mut(), dev, 3.0);
        let first = expose_shader_playback(&api, dev, 4.0);
        let second = expose_shader_playback(&api, dev, 5.0);
        first();
        assert_eq!(api.borrow().test.shader_playback, Some(5.0));
        second();
        assert_eq!(api.borrow().test.shader_playback, None);
        assert!(api.borrow().test.collab.is_some());
        assert!(api.borrow().test.automation.is_some());
    }
}
