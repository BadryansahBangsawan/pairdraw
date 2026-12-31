//! The window's own buttons on macOS, in a real window of AppKit (`harness = false`, so that it runs on the main
//! thread).

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly as _, msg_send};
    use objc2_app_kit::{
        NSBackingStoreType, NSView, NSWindow, NSWindowStyleMask, NSWindowTitleVisibility,
    };
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::NSString;
    use pairdraw_desktop::window_buttons::keep;

    /// A window as the app's: its content reaches under a title bar without a title.
    fn window() -> Retained<NSWindow> {
        let main = MainThreadMarker::new().expect("the main thread");
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        // SAFETY: a window made on the main thread, which outlives the test.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                CGRect::new(CGPoint::new(100.0, 100.0), CGSize::new(900.0, 600.0)),
                style,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window
    }

    fn button(window: &NSWindow, index: usize) -> Retained<NSView> {
        // SAFETY: 0 to 2 are the buttons of every window, which are views.
        unsafe { msg_send![window, standardWindowButton: index] }
    }

    /// The left edge of each button, and its middle from the window's top.
    fn places(window: &NSWindow) -> Vec<(f64, f64)> {
        (0..3)
            .map(|index| {
                let button = button(window, index);
                let shown = button.convertRect_toView(button.bounds(), None);
                let middle = shown.origin.y + shown.size.height / 2.0;
                (shown.origin.x, window.frame().size.height - middle)
            })
            .collect()
    }

    pub fn the_buttons_stay_where_the_tabs_leave_room() {
        let wanted = [(34.0, 38.0), (54.0, 38.0), (74.0, 38.0)];
        let window = window();
        assert_ne!(places(&window), wanted, "the system puts them elsewhere");
        keep(&window);
        assert_eq!(places(&window), wanted);
        // The system lays its bar out again, whatever the reason: the bar is as high as it makes it, and each button
        // goes to its corner.
        let bar = |window: &NSWindow| {
            // SAFETY: a view's superview may be asked for on the main thread.
            unsafe {
                button(window, 0)
                    .superview()
                    .and_then(|bar| bar.superview())
            }
            .expect("bar")
        };
        let mut low = bar(&window).frame();
        low.size.height = 28.0;
        low.origin.y = window.frame().size.height - 28.0;
        bar(&window).setFrame(low);
        assert_eq!(places(&window), wanted, "after the bar");
        for index in 0..3 {
            button(&window, index).setFrameOrigin(CGPoint::new(6.0 + 20.0 * index as f64, 6.0));
            assert_eq!(places(&window), wanted, "after button {index}");
        }
        window.setTitle(&NSString::from_str("Another document"));
        window.displayIfNeeded();
        assert_eq!(places(&window), wanted, "with another title");
        window.setContentSize(CGSize::new(700.0, 500.0));
        window.displayIfNeeded();
        assert_eq!(places(&window), wanted, "with another size");
        println!("test the_buttons_stay_where_the_tabs_leave_room ... ok");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    mac::the_buttons_stay_where_the_tabs_leave_room();
}
