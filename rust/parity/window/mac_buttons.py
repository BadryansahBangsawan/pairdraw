"""What AppKit does with a window's three buttons: which views they are, who gives them a frame, and when.

    python mac_buttons.py

A window as the app's, with the buttons put in the box of the tabs whenever one of them gets another frame, as
`rust/desktop/src/window_buttons` does it. Then the title and the size change. A line says where the
buttons stand after each. The button that is being told of its own new frame cannot be moved: a new
origin, a whole frame and another place first all do nothing. So these ways put it back later, and "drawn" says where the
buttons are right before Core Animation takes the picture.
"""

import AppKit
import objc
from CoreFoundation import (
    CFRunLoopAddObserver,
    CFRunLoopGetCurrent,
    CFRunLoopObserverCreateWithHandler,
    kCFRunLoopBeforeWaiting,
    kCFRunLoopCommonModes,
)
from Foundation import NSDate, NSNotificationCenter, NSObject, NSRunLoop

LEFT, STEP, MIDDLE = 34, 20, 38
FRAME_CHANGED = AppKit.NSViewFrameDidChangeNotification
STYLE = (
    AppKit.NSWindowStyleMaskTitled
    | AppKit.NSWindowStyleMaskClosable
    | AppKit.NSWindowStyleMaskMiniaturizable
    | AppKit.NSWindowStyleMaskResizable
    | AppKit.NSWindowStyleMaskFullSizeContentView
)


def buttons(window):
    return [window.standardWindowButton_(index) for index in range(3)]


def places(window):
    found = []
    for button in buttons(window):
        at = button.convertRect_toView_(button.bounds(), None)
        found.append((round(at.origin.x), round(window.frame().size.height - at.origin.y - at.size.height / 2)))
    return found


class Keeper(NSObject):
    def initWithWindow_(self, window):
        self = objc.super(Keeper, self).init()
        self.window, self.watched, self.placing, self.heard = window, [], False, []
        self.way, self.tried = "as the app", []
        return self

    def keep(self):
        self.put()
        for view in [buttons(self.window)[0].superview().superview(), *buttons(self.window)]:
            if any(view is one for one in self.watched):
                continue
            self.watched.append(view)
            view.setPostsFrameChangedNotifications_(True)
            NSNotificationCenter.defaultCenter().addObserver_selector_name_object_(self, "moved:", FRAME_CHANGED, view)

    def put(self):
        self.placing = True
        outer = buttons(self.window)[0].superview().superview()
        frame = outer.frame()
        frame.size.height = MIDDLE * 2
        frame.origin.y = self.window.frame().size.height - frame.size.height
        outer.setFrame_(frame)
        for index, button in enumerate(buttons(self.window)):
            button.setFrameOrigin_((LEFT + STEP * index, MIDDLE - button.frame().size.height / 2))
        self.placing = False

    def wrong(self):
        return places(self.window) != [(LEFT + STEP * index, MIDDLE) for index in range(3)]

    def last_one(self):
        """Ways to come back once the system is done with the buttons."""
        if self.way == "layout":
            self.layouter.setNeedsLayout_(True)
        elif self.way == "before waiting":
            CFRunLoopAddObserver(CFRunLoopGetCurrent(), once_before_waiting(0, self.put), kCFRunLoopCommonModes)

    def observeValueForKeyPath_ofObject_change_context_(self, path, thing, change, context):
        self.tried.append(f"heard of {path}")
        if self.way == "title and size":
            self.put()

    def resized_(self, note):
        self.tried.append("heard of the size")
        if self.way == "title and size":
            self.put()

    def moved_(self, note):
        view = note.object()
        which = next((index for index, one in enumerate(buttons(self.window)) if one is view), "bar or an old one")
        at = view.frame().origin
        self.heard.append((which, round(at.x), round(at.y), "while placing" if self.placing else "by the system"))
        if not self.placing:
            self.put()
            if self.wrong():
                self.last_one()


class Layouter(AppKit.NSView):
    """A view without a picture. AppKit asks it for its layout before it draws the window."""

    def layout(self):
        objc.super(Layouter, self).layout()
        self.keeper.tried.append("layout")
        if self.keeper.way == "layout":
            self.keeper.put()

    def hitTest_(self, point):
        return None


def once_before_waiting(order, act):
    return CFRunLoopObserverCreateWithHandler(None, kCFRunLoopBeforeWaiting, False, order, lambda *_: act())


def turn(seconds):
    app, until = AppKit.NSApplication.sharedApplication(), NSDate.dateWithTimeIntervalSinceNow_(seconds)
    while until.timeIntervalSinceNow() > 0:
        event = app.nextEventMatchingMask_untilDate_inMode_dequeue_(
            AppKit.NSEventMaskAny, NSDate.dateWithTimeIntervalSinceNow_(0.05), AppKit.NSDefaultRunLoopMode, True
        )
        if event:
            app.sendEvent_(event)
        NSRunLoop.currentRunLoop().runUntilDate_(NSDate.dateWithTimeIntervalSinceNow_(0.01))


def main():
    app = AppKit.NSApplication.sharedApplication()
    app.setActivationPolicy_(AppKit.NSApplicationActivationPolicyRegular)
    app.finishLaunching()
    app.activateIgnoringOtherApps_(True)
    for shown in (True, False):
        study(shown)


def study(shown):
    window = AppKit.NSWindow.alloc().initWithContentRect_styleMask_backing_defer_(
        ((100, 100), (1240, 760)), STYLE, AppKit.NSBackingStoreBuffered, False
    )
    window.setReleasedWhenClosed_(False)
    window.setTitlebarAppearsTransparent_(True)
    window.setTitleVisibility_(AppKit.NSWindowTitleHidden)
    window.setTitle_("first")
    if shown:
        window.makeKeyAndOrderFront_(None)
    turn(2)
    version = AppKit.NSProcessInfo.processInfo().operatingSystemVersionString()
    print("macOS", version, "shown" if shown else "hidden", "from the system:", places(window))
    keeper = Keeper.alloc().initWithWindow_(window)
    keeper.layouter = Layouter.alloc().initWithFrame_(((0, 0), (1, 1)))
    keeper.layouter.keeper = keeper
    window.contentView().addSubview_(keeper.layouter)
    window.addObserver_forKeyPath_options_context_(keeper, "title", 0, None)
    NSNotificationCenter.defaultCenter().addObserver_selector_name_object_(
        keeper, "resized:", AppKit.NSWindowDidResizeNotification, window
    )
    keeper.keep()

    def after(what, act):
        keeper.heard, keeper.tried, drawn = [], [], []
        # Core Animation commits in an observer of the order 2000000.
        look = once_before_waiting(1999999, lambda: drawn.append(places(window)))
        act()
        now = places(window)
        CFRunLoopAddObserver(CFRunLoopGetCurrent(), look, kCFRunLoopCommonModes)
        window.displayIfNeeded()
        displayed = places(window)
        turn(2)
        print(f"{what}: {now} within the call, {displayed} displayed, {drawn} drawn, {places(window)} 2 s later")
        print("    tried", keeper.tried)
        keeper.keep()

    names = iter(range(100))
    for way in ("as the app", "layout", "before waiting", "title and size"):
        keeper.way = way
        after(f"another title, {way}", lambda: window.setTitle_(f"title {next(names)}"))
        after(f"a size, {way}", lambda: window.setContentSize_((1000 + 10 * next(names), 700)))
    keeper.way = "as the app"
    after("nothing", lambda: None)
    window.orderOut_(None)


if __name__ == "__main__":
    main()
