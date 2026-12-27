//! Check for Updates… in the macOS application menu, below About. Slint fills that menu and takes
//! only the entries the system knows a role for, so this one is added to the finished menu, and
//! again whenever Slint made a new one: each time a menu is about to open.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSString, ns_string};

/// How the entry is known again.
const TAG: isize = 0x7064_7570;
/// Below About and its separator.
const PLACE: isize = 1;

extern "C-unwind" fn check(_delegate: *mut AnyObject, _command: Sel, _item: *mut AnyObject) {
    // Outside AppKit's own call: a window may have to be built first.
    slint::Timer::single_shot(
        std::time::Duration::ZERO,
        crate::shell::update::check_from_menu,
    );
}

extern "C-unwind" fn menu_opens(_delegate: *mut AnyObject, _command: Sel, _note: *mut AnyObject) {
    // SAFETY: AppKit calls this on the main thread; both are plain getters, and the application
    // keeps its menu alive for the length of the call.
    let menu = unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let bar: *mut AnyObject = msg_send![app, mainMenu];
        let first: *mut AnyObject = msg_send![bar, itemAtIndex: 0isize];
        let menu: *mut AnyObject = msg_send![first, submenu];
        menu.as_ref()
    };
    if let Some(menu) = menu {
        put_entry(menu, crate::shell::language::native("checkUpdates"));
    }
}

/// Puts the entry in `menu`, an `NSMenu`, unless it is there; its words follow the language.
pub fn put_entry(menu: &AnyObject, title: &str) {
    let title = NSString::from_str(title);
    // SAFETY: every selector is NSMenu's or NSMenuItem's with the declared types. The menu keeps
    // the item it is given.
    unsafe {
        let there: *mut AnyObject = msg_send![menu, itemWithTag: TAG];
        if let Some(item) = there.as_ref() {
            let _: () = msg_send![item, setTitle: &*title];
            return;
        }
        let item: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
        let item: Option<Retained<AnyObject>> = Retained::from_raw(msg_send![
            item,
            initWithTitle: &*title,
            action: sel!(pairdrawCheckForUpdates:),
            keyEquivalent: ns_string!("")
        ]);
        let Some(item) = item else { return };
        let _: () = msg_send![&*item, setTag: TAG];
        let count: isize = msg_send![menu, numberOfItems];
        let _: () = msg_send![menu, insertItem: &*item, atIndex: PLACE.min(count)];
    }
}

/// Call once the event loop runs. Returns whether the entry will be there.
pub fn install() -> bool {
    // SAFETY: both functions have the signature the type string names (void self _cmd id).
    let added = unsafe {
        let method = |function: extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject)| {
            std::mem::transmute::<extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject), Imp>(
                function,
            )
        };
        crate::reopen::add_delegate_method(sel!(pairdrawCheckForUpdates:), method(check), c"v@:@")
            && crate::reopen::add_delegate_method(
                sel!(pairdrawMenuOpens:),
                method(menu_opens),
                c"v@:@",
            )
    };
    if added {
        // SAFETY: the delegate, which now has the method, lives as long as the application, and so
        // does the observation. AppKit posts the notification on the main thread.
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let delegate: *mut AnyObject = msg_send![app, delegate];
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![
                center,
                addObserver: delegate,
                selector: sel!(pairdrawMenuOpens:),
                name: ns_string!("NSMenuDidBeginTrackingNotification"),
                object: std::ptr::null::<AnyObject>()
            ];
        }
    }
    added
}
