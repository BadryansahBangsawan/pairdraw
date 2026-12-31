"""When a run loop of macOS delivers what was queued for every wait, in the mode the system's dialogs wait in.

    python mac_buttons.py

`rust/desktop/src/run_loop.rs` waits for a web view in that mode. Its test does so on a thread whose run loop holds
nothing, the app on the first thread, where AppKit's own sources are. A line says for each what a wait delivers.
"""

import threading

import AppKit
from CoreFoundation import (
    CFAbsoluteTimeGetCurrent,
    CFRunLoopAddCommonMode,
    CFRunLoopAddTimer,
    CFRunLoopGetCurrent,
    CFRunLoopPerformBlock,
    CFRunLoopRunInMode,
    CFRunLoopTimerCreateWithHandler,
    kCFRunLoopCommonModes,
    kCFRunLoopDefaultMode,
)

ANSWERS = {1: "finished: nothing to wait for", 2: "stopped", 3: "timed out", 4: "handled a source"}


def wait(where):
    loop, mode, ran = CFRunLoopGetCurrent(), AppKit.NSModalPanelRunLoopMode, []
    CFRunLoopAddCommonMode(loop, mode)
    CFRunLoopRunInMode(mode, 0.005, True)
    CFRunLoopPerformBlock(loop, kCFRunLoopDefaultMode, lambda: ran.append("an event of the window"))
    CFRunLoopPerformBlock(loop, kCFRunLoopCommonModes, lambda: ran.append("an answer of a web view"))
    said = [ANSWERS[CFRunLoopRunInMode(mode, 0.005, True)] for _ in range(3)]
    print(f"{where}: {said}, delivered {ran}")
    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.005, True)
    print(f"{where}, then in the default mode: {ran}")


def with_a_timer():
    timer = CFRunLoopTimerCreateWithHandler(None, CFAbsoluteTimeGetCurrent() + 3600, 0, 0, 0, lambda timer: None)
    CFRunLoopAddTimer(CFRunLoopGetCurrent(), timer, kCFRunLoopCommonModes)
    wait("a thread with a timer")


def main():
    for act in (lambda: wait("a thread with nothing"), with_a_timer):
        thread = threading.Thread(target=act)
        thread.start()
        thread.join()
    AppKit.NSApplication.sharedApplication().finishLaunching()
    wait("the first thread with AppKit")


if __name__ == "__main__":
    main()
