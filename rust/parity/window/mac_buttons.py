"""What AppKit does with a window's three buttons: which views they are, who gives them a frame, and when.

    python mac_buttons.py

A window as the app's, with the buttons put in the box of the tabs whenever one of them gets another frame, as
`rust/desktop/src/window_buttons` does it. Then the title and the size change. A line says where the
buttons stand after each, which of them are other views than before, and which calls moved the third one.
"""

import AppKit
import objc
from CoreFoundation import CFRunLoopGetCurrent, CFRunLoopPerformBlock, CFRunLoopWakeUp, kCFRunLoopCommonModes
from Foundation import NSURL, NSDate, NSNotificationCenter, NSObject, NSRunLoop, NSThread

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
        self.window, self.watched, self.placing, self.heard, self.stacks = window, [], False, [], []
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

    def last_one(self, view):
        """Ways to move the button that is being told of its own new frame."""
        self.placing = True
        self.tried.append((self.way, "before", round(view.frame().origin.x)))
        if self.way == "whole frame":
            frame = view.frame()
            frame.origin.x, frame.origin.y = LEFT + STEP * 2, MIDDLE - frame.size.height / 2
            view.setFrame_(frame)
        elif self.way == "elsewhere first":
            view.setFrameOrigin_((0, 0))
            view.setFrameOrigin_((LEFT + STEP * 2, MIDDLE - view.frame().size.height / 2))
        elif self.way == "run loop":
            loop = CFRunLoopGetCurrent()
            CFRunLoopPerformBlock(loop, kCFRunLoopCommonModes, self.put)
            CFRunLoopWakeUp(loop)
        self.tried.append((self.way, "after", round(view.frame().origin.x)))
        self.placing = False

    def moved_(self, note):
        view = note.object()
        which = next((index for index, one in enumerate(buttons(self.window)) if one is view), "bar or an old one")
        at = view.frame().origin
        self.heard.append((which, round(at.x), round(at.y), "while placing" if self.placing else "by the system"))
        if not self.placing:
            if which == 2:
                self.stacks.append([line[4:].strip()[:130] for line in NSThread.callStackSymbols() if "AppKit" in line][:9])
            self.put()
            if which == 2:
                self.last_one(view)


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
    window = AppKit.NSWindow.alloc().initWithContentRect_styleMask_backing_defer_(
        ((100, 100), (1240, 760)), STYLE, AppKit.NSBackingStoreBuffered, False
    )
    window.setReleasedWhenClosed_(False)
    window.setTitlebarAppearsTransparent_(True)
    window.setTitleVisibility_(AppKit.NSWindowTitleHidden)
    window.setTitle_("first")
    window.makeKeyAndOrderFront_(None)
    app.activateIgnoringOtherApps_(True)
    turn(2)
    print("macOS", AppKit.NSProcessInfo.processInfo().operatingSystemVersionString(), "from the system:", places(window))
    keeper = Keeper.alloc().initWithWindow_(window)
    keeper.keep()

    def after(what, act):
        before = buttons(window)
        keeper.heard, keeper.stacks, keeper.tried = [], [], []
        act()
        now = places(window)
        turn(2)
        others = [index for index, (one, other) in enumerate(zip(before, buttons(window), strict=True)) if one is not other]
        print(f"{what}: {now} within the call, {places(window)} 2 s later; other views: {others}; heard {keeper.heard}")
        print("    tried", keeper.tried)
        for stack in keeper.stacks[-1:]:
            print("    " + "\n    ".join(stack))
        keeper.keep()
        print("    put back and watched again:", places(window))

    names = iter(range(100))
    for way in ("as the app", "whole frame", "elsewhere first", "run loop"):
        keeper.way = way
        after(f"another title, {way}", lambda: window.setTitle_(f"title {next(names)}"))
        after(f"a size, {way}", lambda: window.setContentSize_((1000 + 10 * next(names), 700)))
    keeper.way = "as the app"
    after("nothing", lambda: None)


if __name__ == "__main__":
    main()
