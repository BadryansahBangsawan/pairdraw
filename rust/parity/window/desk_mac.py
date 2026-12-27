"""macOS: input through Quartz events, frames through ScreenCaptureKit, controls through the accessibility API.
Needs pyobjc's Quartz, ScreenCaptureKit and ApplicationServices, and the rights to record the screen and to control
the computer. `ctrl` is the Command key, as the app reads it here."""

import ctypes
import subprocess
import threading
import time
from collections import namedtuple

import ApplicationServices as AX
import CoreMedia
import objc
import Quartz
import ScreenCaptureKit
from AppKit import NSApplicationActivateIgnoringOtherApps, NSObject, NSPasteboard, NSRunningApplication

ROLES = {
    "AXButton": "button", "AXRadioButton": "tab", "AXStaticText": "text", "AXTextField": "field", "AXTextArea": "field",
    "AXCheckBox": "checkbox", "AXMenuItem": "menuitem", "AXRow": "item", "AXComboBox": "combo", "AXPopUpButton": "combo",
}  # fmt: skip
CODES = {
    "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13, "e": 14,
    "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "6": 22, "5": 23, "=": 24, "9": 25, "7": 26, "-": 27,
    "8": 28, "0": 29, "]": 30, "o": 31, "u": 32, "[": 33, "i": 34, "p": 35, "enter": 36, "l": 37, "j": 38, "'": 39,
    "k": 40, ";": 41, "\\": 42, ",": 43, "/": 44, "n": 45, "m": 46, ".": 47, "tab": 48, "space": 49, "`": 50,
    "backspace": 51, "esc": 53, "ctrl": 55, "shift": 56, "alt": 58, "super": 59, "home": 115, "pageup": 116,
    "delete": 117, "end": 119, "pagedown": 121, "left": 123, "right": 124, "down": 125, "up": 126,
}  # fmt: skip
FLAGS = {
    "ctrl": Quartz.kCGEventFlagMaskCommand,
    "shift": Quartz.kCGEventFlagMaskShift,
    "alt": Quartz.kCGEventFlagMaskAlternate,
    "super": Quartz.kCGEventFlagMaskControl,
}
SRGB = "/System/Library/ColorSync/Profiles/sRGB Profile.icc"


class Control(namedtuple("Control", "role name x y w h depth states value")):
    @property
    def cx(self):
        return self.x + self.w // 2

    @property
    def cy(self):
        return self.y + self.h // 2


def system_clock():
    """What turns the system's ticks into the seconds of `time.perf_counter`."""
    system = ctypes.CDLL(None)
    system.mach_absolute_time.restype = ctypes.c_uint64
    base = (ctypes.c_uint32 * 2)()
    system.mach_timebase_info(base)
    tick = base[0] / base[1] / 1e9
    apart = time.perf_counter() - system.mach_absolute_time() * tick
    return lambda ticks: ticks * tick + apart


class Frames(NSObject, protocols=[objc.protocolNamed("SCStreamOutput")]):
    """Notes the moment each new picture of the window was shown."""

    def stream_didOutputSampleBuffer_ofType_(self, _stream, sample, _kind):
        try:
            for about in CoreMedia.CMSampleBufferGetSampleAttachmentsArray(sample, False) or ():
                status = about.get(ScreenCaptureKit.SCStreamFrameInfoStatus)
                self.told[status] = self.told.get(status, 0) + 1
                if status != ScreenCaptureKit.SCFrameStatusComplete:
                    continue
                at = self.clock(about[ScreenCaptureKit.SCStreamFrameInfoDisplayTime])
                if not self.seen or at - self.seen[-1] > 0.003:
                    self.seen.append(at)
        except Exception as error:  # An error here would go nowhere.
            self.wrong.append(repr(error))


def answered(ask, what):
    """Asks the system something it answers later, on a thread of its own."""
    done, said = threading.Event(), []

    def answer(*words):
        said.extend(words)
        done.set()

    ask(answer)
    if not done.wait(30):
        raise RuntimeError(f"{what}: no answer")
    if said[-1] is not None:
        raise RuntimeError(f"{what}: {said[-1]}")
    return said[0]


class Desk:
    late = 0.1  # How long after a frame its moment is known, at most.

    def __init__(self):
        self.source = Quartz.CGEventSourceCreate(Quartz.kCGEventSourceStateHIDSystemState)
        self.flags = 0
        self.at = (0, 0)
        self.down = {}
        self.stream = None
        self.output = None

    def window_of(self, pid):
        """The app's window on the screen that has the most room."""
        which = Quartz.kCGWindowListOptionOnScreenOnly | Quartz.kCGWindowListExcludeDesktopElements
        best = None
        for one in Quartz.CGWindowListCopyWindowInfo(which, Quartz.kCGNullWindowID) or ():
            if one["kCGWindowOwnerPID"] != pid or one["kCGWindowLayer"] != 0:
                continue
            room = one["kCGWindowBounds"]["Width"] * one["kCGWindowBounds"]["Height"]
            if room > 50 * 50 and (best is None or room > best[0]):
                best = (room, one["kCGWindowNumber"])
        return best and best[1]

    def watch(self, window):
        if self.stream:
            return
        pid = Quartz.CGWindowListCopyWindowInfo(Quartz.kCGWindowListOptionIncludingWindow, window)[0]["kCGWindowOwnerPID"]
        app = NSRunningApplication.runningApplicationWithProcessIdentifier_(pid)
        app.activateWithOptions_(NSApplicationActivateIgnoringOtherApps)
        AX.AXUIElementSetAttributeValue(AX.AXUIElementCreateApplication(pid), "AXFrontmost", True)
        ask = ScreenCaptureKit.SCShareableContent.getShareableContentWithCompletionHandler_
        shown = next(one for one in answered(ask, "the windows to record").windows() if one.windowID() == window)
        choice = ScreenCaptureKit.SCContentFilter.alloc().initWithDesktopIndependentWindow_(shown)
        how = ScreenCaptureKit.SCStreamConfiguration.alloc().init()
        how.setWidth_(int(shown.frame().size.width))
        how.setHeight_(int(shown.frame().size.height))
        how.setMinimumFrameInterval_(CoreMedia.CMTimeMake(1, 120))
        how.setQueueDepth_(8)
        how.setShowsCursor_(False)
        # On a machine that never recorded before, the first recording can begin without a picture, and a window that
        # rests never sends another one.
        for turn in range(1, 4):
            self.record(choice, how)
            end = time.perf_counter() + 5
            while not self.output.seen and time.perf_counter() < end:
                time.sleep(0.02)
            if self.output.seen:
                return
            print(f"     recording {turn} of the window began without a picture", flush=True)
            if turn < 3:
                self.stream.stopCaptureWithCompletionHandler_(lambda error: None)

    def record(self, choice, how):
        self.output = Frames.alloc().init()
        self.output.seen, self.output.wrong, self.output.told, self.output.clock = [], [], {}, system_clock()
        self.stream = ScreenCaptureKit.SCStream.alloc().initWithFilter_configuration_delegate_(choice, how, None)
        added, error = self.stream.addStreamOutput_type_sampleHandlerQueue_error_(
            self.output, ScreenCaptureKit.SCStreamOutputTypeScreen, None, None
        )
        if not added:
            raise RuntimeError(f"recording the window: {error}")
        answered(self.stream.startCaptureWithCompletionHandler_, "recording the window")

    def monitor_says(self):
        which = Quartz.kCGWindowListOptionOnScreenOnly | Quartz.kCGWindowListExcludeDesktopElements
        windows = [
            f"{one['kCGWindowOwnerName']} (layer {one['kCGWindowLayer']}, {one['kCGWindowBounds']['Width']:.0f} wide)"
            for one in Quartz.CGWindowListCopyWindowInfo(which, Quartz.kCGNullWindowID) or ()
        ]
        wrong = "; ".join(self.output.wrong[:3])
        return f"recorded {self.output.told} {wrong}; from the front: {', '.join(windows)}"

    def stacks(self, pid):
        """What a program's threads did for two seconds."""
        return subprocess.run(["sample", str(pid), "2", "-mayDie"], capture_output=True, text=True, timeout=120).stdout

    def last_change(self):
        return self.output.seen[-1] if self.output and self.output.seen else None

    def frame_times(self, start, end):
        return [at for at in list(self.output.seen) if start <= at <= end]

    # -- input
    def post(self, event):
        Quartz.CGEventSetFlags(event, self.flags)
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, event)

    def mouse(self, kind, which=1, clicks=0):
        event = Quartz.CGEventCreateMouseEvent(self.source, kind, self.at, 0 if which == 1 else 1)
        if clicks:
            Quartz.CGEventSetIntegerValueField(event, Quartz.kCGMouseEventClickState, clicks)
        self.post(event)

    def move(self, x, y):
        self.at = (float(x), float(y))
        if self.down.get(1):
            self.mouse(Quartz.kCGEventLeftMouseDragged)
        elif self.down.get(3):
            self.mouse(Quartz.kCGEventRightMouseDragged, 3)
        else:
            self.mouse(Quartz.kCGEventMouseMoved)

    def button(self, down, which=1, clicks=1):
        self.down[which] = down
        left = (Quartz.kCGEventLeftMouseDown, Quartz.kCGEventLeftMouseUp)
        right = (Quartz.kCGEventRightMouseDown, Quartz.kCGEventRightMouseUp)
        self.mouse((left if which == 1 else right)[0 if down else 1], which, clicks)

    def click(self, x, y, which=1, times=1):
        self.move(x, y)
        time.sleep(0.05)
        for turn in range(1, times + 1):
            self.button(True, which, turn)
            time.sleep(0.03)
            self.button(False, which, turn)
            time.sleep(0.05)

    def drag(self, x, y, to_x, to_y, steps=20):
        self.move(x, y)
        time.sleep(0.05)
        self.button(True)
        for step in range(1, steps + 1):
            self.move(x + (to_x - x) * step / steps, y + (to_y - y) * step / steps)
            time.sleep(0.01)
        self.button(False)
        time.sleep(0.05)

    def wheel(self, notches, across=False):
        """Up is positive, as on a wheel."""
        one = 1 if notches > 0 else -1
        for _ in range(abs(notches)):
            turned = (0, one) if across else (one, 0)
            self.post(Quartz.CGEventCreateScrollWheelEvent(self.source, Quartz.kCGScrollEventUnitLine, 2, *turned))

    def hold(self, key, down=True):
        key = key.lower()
        if key not in CODES:
            raise ValueError(f"no key {key!r}")
        if key in FLAGS:
            self.flags = self.flags | FLAGS[key] if down else self.flags & ~FLAGS[key]
        self.post(Quartz.CGEventCreateKeyboardEvent(self.source, CODES[key], down))

    def key(self, combo):
        """`ctrl+shift+k`; a plus sign is `=` with shift."""
        parts = combo.split("+")
        for part in parts:
            self.hold(part)
            time.sleep(0.01)
        for part in reversed(parts):
            self.hold(part, False)
        time.sleep(0.02)

    def type(self, text, pause=12):
        for letter in text:
            key = "space" if letter == " " else letter.lower()
            if key in CODES:
                self.key(f"shift+{key}" if letter.isupper() else key)
            else:
                for down in (True, False):
                    event = Quartz.CGEventCreateKeyboardEvent(self.source, 0, down)
                    Quartz.CGEventKeyboardSetUnicodeString(event, len(letter.encode("utf-16-le")) // 2, letter)
                    self.post(event)
            time.sleep(pause / 1000)

    # -- controls
    def tree(self, window, pid):
        out = []

        def ask(node, what):
            error, value = AX.AXUIElementCopyAttributeValue(node, what, None)
            return None if error else value

        def walk(node, depth):
            at, size = ask(node, "AXPosition"), ask(node, "AXSize")
            at = AX.AXValueGetValue(at, AX.kAXValueCGPointType, None)[1] if at else None
            size = AX.AXValueGetValue(size, AX.kAXValueCGSizeType, None)[1] if size else None
            box = (int(at.x), int(at.y), int(size.width), int(size.height)) if at and size else (0, 0, 0, 0)
            role = str(ask(node, "AXRole") or "")
            name = ask(node, "AXTitle") or ask(node, "AXDescription") or ""
            value = ask(node, "AXValue")
            if role == "AXStaticText":
                name = name or value or ""
            out.append(Control(ROLES.get(role, role), str(name), *box, depth, set(), value))
            for child in ask(node, "AXChildren") or ():
                walk(child, depth + 1)

        app = AX.AXUIElementCreateApplication(pid)
        for shown in ask(app, "AXWindows") or ():
            walk(shown, 0)
        return out

    def shot(self, path):
        """The screen in its points and in sRGB, as the clicks count and the documents name their colours."""
        subprocess.run(["screencapture", "-x", "-t", "png", str(path)], check=True)
        wide = str(int(Quartz.CGDisplayBounds(Quartz.CGMainDisplayID()).size.width))
        change = ["sips", "--resampleWidth", wide, "--matchTo", SRGB, str(path)]
        subprocess.run(change, check=True, stdout=subprocess.DEVNULL)

    def box(self, window):
        """Where the window is on the screen."""
        at = Quartz.CGWindowListCopyWindowInfo(Quartz.kCGWindowListOptionIncludingWindow, window)[0]["kCGWindowBounds"]
        return int(at["X"]), int(at["Y"]), int(at["Width"]), int(at["Height"])

    def clipboard(self):
        return NSPasteboard.generalPasteboard().stringForType_("public.utf8-plain-text") or ""

    def close(self):
        if self.stream:
            self.stream.stopCaptureWithCompletionHandler_(lambda error: None)


class Usage(ctypes.Structure):
    """`rusage_info_v4` of the system."""

    _fields_ = [("uuid", ctypes.c_uint8 * 16), ("numbers", ctypes.c_uint64 * 35)]


def footprint(pid):
    """What the app alone holds and the most it ever held, in bytes, as Activity Monitor counts it."""
    usage = Usage()
    if ctypes.CDLL(None).proc_pid_rusage(pid, 4, ctypes.byref(usage)):
        raise RuntimeError("the system does not say what the app holds")
    return usage.numbers[7], usage.numbers[28]
