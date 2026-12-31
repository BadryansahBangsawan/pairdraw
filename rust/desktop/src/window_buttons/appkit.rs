//! The buttons themselves, as AppKit has them.
//!
//! It gives them their frames one after another and cannot be told otherwise meanwhile: a button that is being told of its
//! new frame does not move, whatever frame it is given. The next one's frame puts it right, but the last has none after
//! it. So a view of our own in the window is asked for its layout too, which AppKit does before it draws.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSView, NSViewFrameDidChangeNotification, NSWindow, NSWindowStyleMask};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNotification, NSNotificationCenter};

/// The left edge of the first button, the distance from one to the next, and the middle of all three from the top.
const PLACE: (f64, f64, f64) = (34.0, 20.0, 38.0);

define_class!(
    /// A view that shows nothing and takes no press. It puts the buttons in their place in its layout.
    // SAFETY: an `NSView` asks nothing of its subclasses that this one does not do, and it has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "PairdrawWindowButtonsLayout"]
    struct Layout;

    impl Layout {
        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: `layout` takes nothing and answers with nothing.
            unsafe { msg_send![super(self), layout] }
            if let Some(window) = self.window() {
                put(&window);
            }
        }

        #[unsafe(method(hitTest:))]
        fn hit_test(&self, _point: CGPoint) -> *mut NSView {
            std::ptr::null_mut()
        }
    }
);

impl Layout {
    fn add_to(content: &NSView, main: MainThreadMarker) -> Retained<Self> {
        let frame = CGRect::new(CGPoint::ZERO, CGSize::new(1.0, 1.0));
        // SAFETY: `initWithFrame:` is the initializer of a view.
        let view: Retained<Self> = unsafe { msg_send![Self::alloc(main), initWithFrame: frame] };
        content.addSubview(&view);
        view
    }
}

/// A view of the title bar, and who hears that it got another frame.
struct Watched {
    view: Weak<NSView>,
    observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl Drop for Watched {
    fn drop(&mut self) {
        let observer = ProtocolObject::as_ref(&*self.observer);
        // SAFETY: the centre gave this observer.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(observer) };
    }
}

thread_local! {
    static LAYOUTS: RefCell<Vec<Weak<Layout>>> = const { RefCell::new(Vec::new()) };
    static WATCHED: RefCell<Vec<Watched>> = const { RefCell::new(Vec::new()) };
    /// The buttons are being put in their place, which changes frames as well.
    static PLACING: Cell<bool> = const { Cell::new(false) };
}

/// The buttons of the window, and before them the bar's outer view, which cuts them off.
fn views(window: &NSWindow) -> Option<[Retained<NSView>; 4]> {
    let button = |index: usize| -> Option<Retained<NSView>> {
        // SAFETY: `standardWindowButton:` takes an NSWindowButton (0 close, 1 miniaturize, 2 zoom) and answers with a
        // view or nil.
        unsafe { msg_send![window, standardWindowButton: index] }
    };
    let (close, miniaturize, zoom) = (button(0)?, button(1)?, button(2)?);
    // SAFETY: a view's superview may be asked for on the main thread.
    let outer = unsafe { close.superview()?.superview() }?;
    Some([outer, close, miniaturize, zoom])
}

/// Puts the buttons in their place, now and whenever the system moves them.
pub fn keep(window: &NSWindow) {
    put(window);
    let (Some(views), Some(layout)) = (views(window), layout_of(window)) else {
        return;
    };
    for view in &views {
        watch(window, view, &layout);
    }
}

/// The view of the window that puts the buttons in their place before it is drawn.
fn layout_of(window: &NSWindow) -> Option<Retained<Layout>> {
    LAYOUTS.with_borrow_mut(|layouts| {
        layouts.retain(|one| one.load().is_some());
        let known = layouts.iter().filter_map(Weak::load).find(|one| {
            one.window()
                .is_some_and(|shown_in| std::ptr::eq(&*shown_in, window))
        });
        known.or_else(|| {
            let layout = Layout::add_to(&*window.contentView()?, window.mtm());
            layouts.push(Weak::from_retained(&layout));
            Some(layout)
        })
    })
}

fn put(window: &NSWindow) {
    // The system shows them in a bar of its own there.
    if window.styleMask().contains(NSWindowStyleMask::FullScreen) || PLACING.replace(true) {
        return;
    }
    if let Some([outer, buttons @ ..]) = views(window)
        && outer
            .window()
            .is_some_and(|shown_in| std::ptr::eq(&*shown_in, window))
    {
        let (left, step, middle) = PLACE;
        // As high as it must be to have the buttons in its middle, at the window's top.
        let mut frame = outer.frame();
        frame.size.height = middle * 2.0;
        frame.origin.y = window.frame().size.height - frame.size.height;
        outer.setFrame(frame);
        for (index, button) in buttons.iter().enumerate() {
            let mut frame = button.frame();
            frame.origin.x = left + step * index as f64;
            frame.origin.y = middle - frame.size.height / 2.0;
            button.setFrameOrigin(frame.origin);
        }
    }
    PLACING.set(false);
}

/// Hears of each new frame of `view` within the call that gives it, and once more before the window is drawn, so no picture
/// shows the buttons elsewhere.
fn watch(window: &NSWindow, view: &Retained<NSView>, layout: &Retained<Layout>) {
    let known = WATCHED.with_borrow_mut(|watched| {
        watched.retain(|one| one.view.load().is_some());
        watched.iter().any(|one| {
            one.view
                .load()
                .is_some_and(|other| std::ptr::eq(&*other, &**view))
        })
    });
    if known {
        return;
    }
    view.setPostsFrameChangedNotifications(true);
    let (window, layout) = (Weak::new(window), Weak::from_retained(layout));
    let moved = RcBlock::new(move |_: NonNull<NSNotification>| {
        if PLACING.get() {
            return;
        }
        if let Some(window) = window.load() {
            put(&window);
        }
        if let Some(layout) = layout.load() {
            layout.setNeedsLayout(true);
        }
    });
    // SAFETY: the notification comes from a view, on the main thread, where views are changed; without a queue the
    // block runs there and then.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSViewFrameDidChangeNotification),
            Some(view),
            None,
            &moved,
        )
    };
    WATCHED.with_borrow_mut(|watched| {
        watched.push(Watched {
            view: Weak::from_retained(view),
            observer,
        });
    });
}
