//! Documents macOS hands to the app: "Open With", a double-click in Finder, a file dropped on the
//! Dock icon (`tauri::RunEvent::Opened`). winit's application delegate has no answer to them, so
//! the one method is added to it here.

use std::path::PathBuf;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::sel;
use objc2_foundation::{NSArray, NSURL};

fn paths(urls: &NSArray<NSURL>) -> Vec<PathBuf> {
    urls.iter()
        .filter(|url: &Retained<NSURL>| url.isFileURL())
        .filter_map(|url| url.path())
        .map(|path| PathBuf::from(path.to_string()))
        .collect()
}

extern "C-unwind" fn open_urls(
    _delegate: *mut AnyObject,
    _command: Sel,
    _app: *mut AnyObject,
    urls: *const NSArray<NSURL>,
) {
    // SAFETY: AppKit passes a live array of `NSURL` that outlives the call.
    let Some(urls) = (unsafe { urls.as_ref() }) else {
        return;
    };
    let files = paths(urls);
    // Outside AppKit's own call: opening may build a window, which runs its event handling again.
    slint::Timer::single_shot(Duration::ZERO, move || {
        crate::shell::windows::open_files(&files);
    });
}

/// Answers `application:openURLs:`. Call before the event loop runs, so the file the app is
/// started with arrives too. Returns whether it is in place.
pub fn install() -> bool {
    // SAFETY: the function has the signature the type string names (void self _cmd id id) for
    // this selector, as `NSApplicationDelegate` declares it.
    unsafe {
        crate::reopen::add_delegate_method(
            sel!(application:openURLs:),
            std::mem::transmute::<
                extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *const NSArray<NSURL>),
                Imp,
            >(open_urls),
            c"v@:@@",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::paths;
    use objc2_foundation::{NSArray, NSString, NSURL};
    use std::path::PathBuf;

    #[test]
    fn files_are_read_from_their_addresses() {
        let file = NSURL::fileURLWithPath(&NSString::from_str("/tmp/My design.fig"));
        let link = NSURL::URLWithString(&NSString::from_str("https://example.com/a.fig"))
            .expect("address");
        let urls = NSArray::from_retained_slice(&[file, link]);
        assert_eq!(paths(&urls), [PathBuf::from("/tmp/My design.fig")]);
    }
}
