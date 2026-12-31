"""What `findings_ui.py` needs of each system besides `Desk`: its dialogs, menus, window buttons, scale, clipboard with
more than text, and another program that takes the keyboard."""

import contextlib
import os
import subprocess
import sys
import threading
import time
from collections import namedtuple

from app import MAC, WINDOWS, Lost

SYSTEM = "macos" if MAC else "windows" if WINDOWS else "linux"
Box = namedtuple("Box", "x y w h")


def until(what, limit=10, pause=0.1):
    end = time.perf_counter() + limit
    while True:
        found = what()
        if found or time.perf_counter() > end:
            return found
        time.sleep(pause)


if MAC:
    import ApplicationServices as AX
    import Quartz
    from AppKit import NSApplicationActivateIgnoringOtherApps, NSPasteboard, NSRunningApplication

    def prepare():
        """With "Reduce motion", which GitHub's machines have on, an agent's label stands still."""
        subprocess.run(["defaults", "write", "com.apple.universalaccess", "reduceMotion", "-bool", "false"], check=False)
        # The runner's screen has 1024 x 768 points, on which the app folds its panels away.
        screen = Quartz.CGMainDisplayID()
        modes = [(Quartz.CGDisplayModeGetWidth(one), Quartz.CGDisplayModeGetHeight(one), one)
                 for one in Quartz.CGDisplayCopyAllDisplayModes(screen, None) or ()]  # fmt: skip
        fits = [one for one in modes if one[0] >= 1500 and one[1] >= 900]
        if fits:
            Quartz.CGDisplaySetDisplayMode(screen, min(fits, key=lambda one: one[0] * one[1])[2], None)
            time.sleep(3)
        now = Quartz.CGDisplayBounds(screen).size
        print(f"screen: {now.width:.0f} x {now.height:.0f} of {sorted({one[:2] for one in modes})}", flush=True)

    def ask(node, what):
        error, value = AX.AXUIElementCopyAttributeValue(node, what, None)
        return None if error else value

    def place_of(node):
        at, size = ask(node, "AXPosition"), ask(node, "AXSize")
        if at is None or size is None:
            raise Lost("a control without a place")
        at = AX.AXValueGetValue(at, AX.kAXValueCGPointType, None)[1]
        size = AX.AXValueGetValue(size, AX.kAXValueCGSizeType, None)[1]
        return Box(at.x, at.y, size.width, size.height)

    def main_window(app):
        """The window with the red button; a dialog has none."""
        for one in ask(AX.AXUIElementCreateApplication(app.process.pid), "AXWindows") or ():
            if ask(one, "AXCloseButton") is not None and place_of(one).w > 500:
                return one
        raise Lost("no window with buttons")

    def window_buttons(app):
        """The red, yellow and green button from the window's left top corner."""
        window = main_window(app)
        at = place_of(window)
        shown = [place_of(ask(window, name)) for name in ("AXCloseButton", "AXMinimizeButton", "AXZoomButton")]
        return [Box(one.x - at.x, one.y - at.y, one.w, one.h) for one in shown]

    def resize(app, w, h):
        size = AX.AXValueCreate(AX.kAXValueCGSizeType, Quartz.CGSizeMake(w, h))
        AX.AXUIElementSetAttributeValue(main_window(app), "AXSize", size)

    def windows_on_screen():
        which = Quartz.kCGWindowListOptionOnScreenOnly | Quartz.kCGWindowListExcludeDesktopElements
        for one in Quartz.CGWindowListCopyWindowInfo(which, Quartz.kCGNullWindowID) or ():
            size = one["kCGWindowBounds"]
            if one["kCGWindowLayer"] in (0, 8) and size["Width"] > 200 and size["Height"] > 150:
                yield one["kCGWindowNumber"], one["kCGWindowOwnerPID"], one.get("kCGWindowOwnerName") or ""

    def dialogs(app):
        """The panels for files, which belong to the app or to the system's service for them."""
        shown = []
        for number, pid, owner in windows_on_screen():
            if number != app.window and (pid == app.process.pid or "open and save" in owner.lower()):
                shown.append(f"{owner} {number}")
        return shown

    def focus(app):
        for _ in range(20):
            running = NSRunningApplication.runningApplicationWithProcessIdentifier_(app.process.pid)
            if running:
                running.activateWithOptions_(NSApplicationActivateIgnoringOtherApps)
            else:
                ask = f'tell application "System Events" to set frontmost of (first process whose unix id is {app.process.pid}) to true'
                subprocess.run(["osascript", "-e", ask], check=False, timeout=30)
            AX.AXUIElementSetAttributeValue(AX.AXUIElementCreateApplication(app.process.pid), "AXFrontmost", True)
            time.sleep(0.2)
            if in_front() == app.process.pid:
                return
        raise Lost("the app does not come to the front")

    def page_to_front(app):
        """Brings the window of the built-in browser before the others, and says where it is."""
        for one in ask(AX.AXUIElementCreateApplication(app.process.pid), "AXWindows") or ():
            if ask(one, "AXTitle") == "Browser":
                AX.AXUIElementPerformAction(one, "AXRaise")
                return place_of(one)
        raise Lost("no window of the browser")

    def in_front():
        found = subprocess.run(
            ["osascript", "-e", 'tell application "System Events" to get unix id of first process whose frontmost is true'],
            capture_output=True, text=True, timeout=30,
        )  # fmt: skip
        return int(found.stdout.strip() or 0)

    @contextlib.contextmanager
    def another_program(app):
        """Another program has the keyboard."""
        subprocess.run(["open", "-a", "TextEdit"], check=True)
        if not until(lambda: in_front() not in (0, app.process.pid), 15):
            raise Lost("no other program came to the front")
        try:
            yield
        finally:
            subprocess.run(["pkill", "-x", "TextEdit"], check=False)

    def menu_keys(app):
        """Every entry of the menu bar with the key it shows."""
        found = {}

        def walk(node):
            for child in ask(node, "AXChildren") or ():
                if ask(child, "AXRole") == "AXMenuItem":
                    sign = ask(child, "AXMenuItemCmdChar") or ""
                    if not sign and ask(child, "AXMenuItemCmdGlyph"):
                        sign = f"glyph {ask(child, 'AXMenuItemCmdGlyph')}"
                    if not sign and ask(child, "AXMenuItemCmdVirtualKey") is not None:
                        sign = f"key {ask(child, 'AXMenuItemCmdVirtualKey')}"
                    held = int(ask(child, "AXMenuItemCmdModifiers") or 0)
                    marks = "".join(mark for bit, mark in ((4, "⌃"), (2, "⌥"), (1, "⇧")) if held & bit)
                    found[str(ask(child, "AXTitle") or "")] = f"{marks}{'' if held & 8 else '⌘'}{sign}" if sign else ""
                walk(child)

        bar = ask(AX.AXUIElementCreateApplication(app.process.pid), "AXMenuBar")
        if bar is None:
            raise Lost("no menu bar")
        walk(bar)
        return found

    def copy_rich(html, text):
        board = NSPasteboard.generalPasteboard()
        board.clearContents()
        board.setString_forType_(html, "public.html")
        board.setString_forType_(text, "public.utf8-plain-text")

    def copy_picture(png):
        from Foundation import NSData

        board = NSPasteboard.generalPasteboard()
        board.clearContents()
        board.setData_forType_(NSData.dataWithBytes_length_(png, len(png)), "public.png")

    def copy_text(text):
        board = NSPasteboard.generalPasteboard()
        board.clearContents()
        board.setString_forType_(text, "public.utf8-plain-text")

    def save_as(app, path):
        """A slash opens the sheet that takes a folder; the name stands in the dialog itself."""
        app.desk.key("ctrl+a")
        app.desk.type(path.stem)
        app.desk.key("ctrl+shift+g")
        time.sleep(1.5)
        app.desk.type(str(path.parent))
        time.sleep(1)
        app.desk.key("enter")
        time.sleep(1.5)
        app.desk.key("enter")

    def leave(app):
        app.desk.key("ctrl+q")

    def data_folder(home):
        return home / "Library/Application Support"

elif WINDOWS:
    import ctypes
    from ctypes import wintypes

    from desk_windows import set_screen, user32

    def prepare():
        print("screen:", set_screen(1600, 1000), flush=True)

    def window_buttons(app):
        """Minimize, maximize and close as the system has them, from the content's left top corner."""
        import uiautomation

        x, y, _, _ = app.desk.box(app.window)
        found = []
        for control, _ in uiautomation.WalkControl(uiautomation.ControlFromHandle(app.window), maxDepth=3):
            at = control.BoundingRectangle
            if control.ControlTypeName == "ButtonControl" and control.Name in ("Minimize", "Maximize", "Restore", "Close") and at.top < y:
                found.append(Box(at.left - x, at.top - y, at.width(), at.height()))
        if len(found) != 3:
            raise Lost(f"{len(found)} window buttons")
        return found

    def resize(app, w, h):
        user32.MoveWindow(app.window, 0, 0, w, h, True)

    def maximize(app):
        user32.ShowWindow(app.window, 3)

    def restore(app):
        user32.ShowWindow(app.window, 9)

    def dialogs(app):
        shown = []
        kind = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

        def look(handle, _):
            owner = wintypes.DWORD()
            user32.GetWindowThreadProcessId(handle, ctypes.byref(owner))
            name = ctypes.create_unicode_buffer(256)
            user32.GetClassNameW(handle, name, 256)
            if owner.value == app.process.pid and name.value == "#32770" and user32.IsWindowVisible(handle):
                user32.GetWindowTextW(handle, name, 256)
                shown.append(name.value)
            return True

        user32.EnumWindows(kind(look), 0)
        return shown

    def in_front():
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(user32.GetForegroundWindow(), ctypes.byref(owner))
        return owner.value

    def focus(app):
        user32.SetForegroundWindow(app.window)
        if in_front() != app.process.pid:
            # The system only lets a click change the program in front.
            x, y, w, _ = app.desk.box(app.window)
            app.desk.click(x + w // 2, y - 12)
        if not until(lambda: in_front() == app.process.pid, 5):
            raise Lost("the app does not come to the front")

    def page_to_front(app):
        """Brings the window of the built-in browser before the others, and says where it is."""
        user32.FindWindowW.restype = wintypes.HWND
        window = user32.FindWindowW(None, "Browser")
        if not window:
            raise Lost("no window of the browser")
        user32.SetForegroundWindow(window)
        return Box(*app.desk.box(window))

    @contextlib.contextmanager
    def another_program(app):
        other = subprocess.Popen(
            [sys.executable, "-c", "import tkinter as t; w = t.Tk(); w.title('other'); w.geometry('240x160+1340+20'); "
             "w.attributes('-topmost', 1); w.mainloop()"]
        )  # fmt: skip
        try:
            time.sleep(2)
            app.desk.click(1440, 120)
            if not until(lambda: in_front() == other.pid, 10):
                raise Lost("no other program came to the front")
            yield
        finally:
            other.kill()

    def menu_keys(app):
        """Every entry of the menu bar with the key it shows; the system draws what follows a tab at the right."""
        get = user32.GetSubMenu
        get.restype = user32.GetMenu.restype = wintypes.HMENU
        get.argtypes = [wintypes.HMENU, ctypes.c_int]
        user32.GetMenuItemCount.argtypes = [wintypes.HMENU]
        user32.GetMenuStringW.argtypes = [wintypes.HMENU, wintypes.UINT, wintypes.LPWSTR, ctypes.c_int, wintypes.UINT]
        found = {}

        def walk(menu):
            for index in range(user32.GetMenuItemCount(menu)):
                words = ctypes.create_unicode_buffer(256)
                user32.GetMenuStringW(menu, index, words, 256, 0x400)
                name, _, key = words.value.replace("&", "").partition("\t")
                found[name] = key
                below = get(menu, index)
                if below:
                    walk(below)

        bar = user32.GetMenu(app.window)
        if not bar:
            raise Lost("the window has no menu of the system")
        walk(bar)
        return found

    def copy_formats(formats):
        """Puts bytes under the given numbers or names of formats on the clipboard."""
        kernel32 = ctypes.WinDLL("kernel32")
        kernel32.GlobalAlloc.restype = kernel32.GlobalLock.restype = ctypes.c_void_p
        kernel32.GlobalLock.argtypes = kernel32.GlobalUnlock.argtypes = [ctypes.c_void_p]
        kernel32.GlobalAlloc.argtypes = [wintypes.UINT, ctypes.c_size_t]
        user32.SetClipboardData.argtypes = [wintypes.UINT, ctypes.c_void_p]
        if not until(lambda: user32.OpenClipboard(None), 5):
            raise Lost("the clipboard is in use")
        try:
            user32.EmptyClipboard()
            for kind, data in formats:
                number = kind if isinstance(kind, int) else user32.RegisterClipboardFormatW(kind)
                memory = kernel32.GlobalAlloc(2, len(data))
                ctypes.memmove(kernel32.GlobalLock(memory), data, len(data))
                kernel32.GlobalUnlock(memory)
                if not user32.SetClipboardData(number, memory):
                    raise Lost("the clipboard took nothing")
        finally:
            user32.CloseClipboard()

    def copy_rich(html, text):
        # A browser says where the copied part begins and ends, in bytes.
        head = "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n"
        before, after = "<html><body>\r\n<!--StartFragment-->", "<!--EndFragment-->\r\n</body></html>"
        start = len(head.format(0, 0, 0, 0))
        part = start + len(before)
        ends = part + len(html.encode())
        whole = head.format(start, ends + len(after), part, ends) + before + html + after
        copy_formats([("HTML Format", whole.encode() + b"\0"), (13, text.encode("utf-16-le") + b"\0\0")])

    def copy_picture(png):
        import io

        from PIL import Image

        bitmap = io.BytesIO()
        Image.open(io.BytesIO(png)).convert("RGB").save(bitmap, "BMP")
        copy_formats([("PNG", png), (8, bitmap.getvalue()[14:])])

    def copy_text(text):
        copy_formats([(13, text.encode("utf-16-le") + b"\0\0")])

    def save_as(app, path):
        app.desk.key("ctrl+a")
        app.desk.type(str(path))
        time.sleep(0.5)
        app.desk.key("enter")

    class Info(ctypes.Structure):
        """The header of `DisplayConfigGetDeviceInfo` with the numbers the Settings page of Windows asks for itself."""

        _fields_ = [
            ("kind", ctypes.c_int), ("size", wintypes.UINT), ("adapter", ctypes.c_ulonglong), ("id", wintypes.UINT),
            ("first", ctypes.c_int), ("second", ctypes.c_int), ("third", ctypes.c_int),
        ]  # fmt: skip

    STEPS = (100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500)

    @contextlib.contextmanager
    def scale(percent):
        """Settings > Display > Scale."""
        paths, modes = wintypes.UINT(), wintypes.UINT()
        user32.GetDisplayConfigBufferSizes(2, ctypes.byref(paths), ctypes.byref(modes))
        path, mode = ctypes.create_string_buffer(72 * paths.value), ctypes.create_string_buffer(64 * modes.value)
        failed = user32.QueryDisplayConfig(2, ctypes.byref(paths), path, ctypes.byref(modes), mode, None)
        if failed or not paths.value:
            raise Lost(f"the system does not say its displays: {failed}")

        def info(kind, size, value=0):
            asked = Info(kind, size, int.from_bytes(path.raw[:8], "little"), int.from_bytes(path.raw[8:12], "little"), value)
            return asked

        now = info(-3, 32)
        failed = user32.DisplayConfigGetDeviceInfo(ctypes.byref(now))
        if failed:
            raise Lost(f"the system does not say its scale: {failed}")
        advised = -now.first

        def choose(step):
            failed = user32.DisplayConfigSetDeviceInfo(ctypes.byref(info(-4, 24, step - advised)))
            time.sleep(2)
            return failed

        failed = choose(STEPS.index(percent))
        shown = user32.GetDpiForSystem() and dpi_of_screen()
        try:
            if failed or round(shown / 96 * 100) != percent:
                raise Lost(f"the scale stays {shown / 96:.0%}: {failed}; up to {STEPS[advised + now.third]} % here")
            yield {}
        finally:
            choose(advised + now.second)

    def dpi_of_screen():
        across, down = wintypes.UINT(), wintypes.UINT()
        user32.MonitorFromPoint.restype = wintypes.HMONITOR
        monitor = user32.MonitorFromPoint(wintypes.POINT(5, 5), 1)
        ctypes.WinDLL("shcore").GetDpiForMonitor(wintypes.HMONITOR(monitor), 0, ctypes.byref(across), ctypes.byref(down))
        return across.value

    def leave(app):
        app.desk.key("alt+f4")

    def data_folder(home):
        return home / "Roaming"

else:
    from Xlib import X, Xatom, display
    from Xlib.protocol import event

    def prepare():
        """The bus started before the screen did, so what it starts must hear of it: the portal with its dialogs."""
        from desk_linux import screen_reader_on

        os.environ.setdefault("XDG_CURRENT_DESKTOP", "GNOME")
        subprocess.run(["dbus-update-activation-environment", "DISPLAY", "XAUTHORITY", "XDG_CURRENT_DESKTOP"], check=False)
        screen_reader_on()

    def property_of(app, window, name):
        said = window.get_full_property(app.desk.display.intern_atom(name), X.AnyPropertyType)
        return list(said.value) if said else []

    def window_buttons(app):
        """The window manager draws them in the frame it puts around the content: its width on each side."""
        around = property_of(app, app.window, "_NET_FRAME_EXTENTS")
        if len(around) != 4:
            raise Lost("the window has no frame")
        left, right, top, _ = around
        _, _, w, _ = app.desk.box(app.window)
        return [Box(-left, -top, w + left + right, top)]

    def resize(app, w, h):
        app.desk.move_window(app.window, 60, 60, w, h)

    def state(app, on):
        root, screen = app.desk.root, app.desk.display
        atoms = [screen.intern_atom(f"_NET_WM_STATE_MAXIMIZED_{way}") for way in ("HORZ", "VERT")]
        said = event.ClientMessage(
            window=app.window, client_type=screen.intern_atom("_NET_WM_STATE"), data=(32, [int(on), *atoms, 1, 0])
        )
        root.send_event(said, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
        screen.sync()

    def maximize(app):
        state(app, True)

    def restore(app):
        state(app, False)

    def windows_on_screen(app):
        shown = []
        for number in property_of(app, app.desk.root, "_NET_CLIENT_LIST"):
            window = app.desk.display.create_resource_object("window", number)
            name = property_of(app, window, "_NET_WM_NAME")
            shown.append((number, bytes(name).decode(errors="replace") if name else ""))
        return shown

    def dialogs(app):
        """The dialog belongs to the portal's program, or to zenity."""
        return [f"{name} {number}" for number, name in windows_on_screen(app) if number != app.window.id and name != "other"]

    def focus(app):
        subprocess.run(["xdotool", "windowactivate", "--sync", str(app.window.id)], check=True, timeout=20)

    def page_to_front(app):
        """Brings the window of the built-in browser before the others, and says where it is."""
        found = next((number for number, name in windows_on_screen(app) if name == "Browser"), None)
        if not found:
            raise Lost("no window of the browser")
        subprocess.run(["xdotool", "windowactivate", "--sync", str(found)], check=True, timeout=20)
        return Box(*app.desk.box(app.desk.display.create_resource_object("window", found)))

    def in_front(app):
        return (property_of(app, app.desk.root, "_NET_ACTIVE_WINDOW") or [0])[0]

    @contextlib.contextmanager
    def another_program(app):
        own = display.Display()
        window = own.screen().root.create_window(1450, 20, 140, 100, 0, X.CopyFromParent, event_mask=X.KeyPressMask)
        window.change_property(own.intern_atom("_NET_WM_NAME"), own.intern_atom("UTF8_STRING"), 8, b"other")
        window.set_wm_name("other")
        window.map()
        own.sync()
        try:
            if not until(lambda: in_front(app) == window.id, 3):
                app.desk.click(1500, 80)
            if not until(lambda: in_front(app) == window.id, 5):
                raise Lost("no other program came to the front")
            yield
        finally:
            window.destroy()
            own.sync()
            own.close()

    class Copied:
        """Holds the clipboard with several kinds of data, as a browser does; X11 has the owner answer for it."""

        def __init__(self, kinds):
            self.kinds, self.over = kinds, False
            self.own = display.Display()
            self.window = self.own.screen().root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
            self.board = self.own.intern_atom("CLIPBOARD")
            self.window.set_selection_owner(self.board, X.CurrentTime)
            self.own.sync()
            threading.Thread(target=self.serve, daemon=True).start()

        def serve(self):
            atoms = {self.own.intern_atom(name): data for name, data in self.kinds.items()}
            targets = self.own.intern_atom("TARGETS")
            while not self.over:
                if not self.own.pending_events():
                    time.sleep(0.002)
                    continue
                asked = self.own.next_event()
                if asked.type == X.SelectionClear:
                    self.over = True
                if asked.type != X.SelectionRequest:
                    continue
                where = asked.property or asked.target
                if asked.target == targets:
                    asked.requestor.change_property(where, Xatom.ATOM, 32, [targets, *atoms])
                elif asked.target in atoms:
                    asked.requestor.change_property(where, asked.target, 8, atoms[asked.target])
                else:
                    where = X.NONE
                asked.requestor.send_event(
                    event.SelectionNotify(
                        time=asked.time, requestor=asked.requestor, selection=asked.selection, target=asked.target, property=where
                    )
                )
                self.own.sync()

    HELD = []

    def copy_rich(html, text):
        plain = text.encode()
        HELD.append(Copied({"text/html": html.encode(), "UTF8_STRING": plain, "STRING": plain, "text/plain;charset=utf-8": plain}))

    def copy_picture(png):
        HELD.append(Copied({"image/png": png}))

    def copy_text(text):
        plain = text.encode()
        HELD.append(Copied({"UTF8_STRING": plain, "STRING": plain, "text/plain;charset=utf-8": plain}))

    def save_as(app, path):
        app.desk.key("ctrl+a")
        app.desk.type(str(path))
        time.sleep(0.5)
        app.desk.key("enter")

    @contextlib.contextmanager
    def scale(percent):
        """The dots per inch a desktop writes into the X server's settings when the scale is chosen."""
        own = display.Display()
        root = own.screen().root
        words = f"Xft.dpi:\t{round(96 * percent / 100)}\n".encode()
        root.change_property(Xatom.RESOURCE_MANAGER, Xatom.STRING, 8, words)
        own.sync()
        try:
            yield {}
        finally:
            root.delete_property(Xatom.RESOURCE_MANAGER)
            own.sync()
            own.close()

    def leave(app):
        app.desk.key("alt+F4")

    def data_folder(home):
        return home / ".local/share"
