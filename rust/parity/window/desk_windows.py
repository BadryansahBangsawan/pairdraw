"""Windows: input through SendInput, frames through PresentMon (its path in PRESENTMON; it reads the system's own
events and needs an administrator), controls through UI Automation (`pip install uiautomation`)."""

import ctypes
import os
import subprocess
import tempfile
import threading
import time
from collections import namedtuple
from ctypes import wintypes

user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))

ROLES = {
    "ButtonControl": "button", "TabItemControl": "tab", "TextControl": "text", "EditControl": "field",
    "SpinnerControl": "field", "CheckBoxControl": "checkbox", "MenuItemControl": "menuitem", "ListItemControl": "item",
    "TreeItemControl": "item", "ComboBoxControl": "combo", "WindowControl": "frame", "SliderControl": "slider",
    "ImageControl": "image", "GroupControl": "panel", "PaneControl": "panel", "TabControl": "page tab list",
    "ListControl": "list", "TreeControl": "tree",
}  # fmt: skip
KEYS = {
    "ctrl": 0x11, "shift": 0x10, "alt": 0x12, "super": 0x5B, "enter": 0x0D, "esc": 0x1B, "tab": 0x09, "space": 0x20,
    "delete": 0x2E, "backspace": 0x08, "up": 0x26, "down": 0x28, "left": 0x25, "right": 0x27, "home": 0x24,
    "end": 0x23, "pageup": 0x21, "pagedown": 0x22, ",": 0xBC, ".": 0xBE, "/": 0xBF, "\\": 0xDC, "[": 0xDB, "]": 0xDD,
    "-": 0xBD, "=": 0xBB, ";": 0xBA, "'": 0xDE, "`": 0xC0,
}  # fmt: skip
EXTENDED = {0x2E, 0x26, 0x28, 0x25, 0x27, 0x24, 0x23, 0x21, 0x22, 0x5B}


class MouseInput(ctypes.Structure):
    _fields_ = [
        ("dx", wintypes.LONG), ("dy", wintypes.LONG), ("data", wintypes.DWORD), ("flags", wintypes.DWORD),
        ("time", wintypes.DWORD), ("extra", ctypes.c_size_t),
    ]  # fmt: skip


class KeyInput(ctypes.Structure):
    _fields_ = [
        ("key", wintypes.WORD), ("scan", wintypes.WORD), ("flags", wintypes.DWORD), ("time", wintypes.DWORD),
        ("extra", ctypes.c_size_t),
    ]  # fmt: skip


class Either(ctypes.Union):
    _fields_ = [("mouse", MouseInput), ("key", KeyInput)]


class Input(ctypes.Structure):
    _fields_ = [("kind", wintypes.DWORD), ("either", Either)]


class Control(namedtuple("Control", "role name x y w h depth states value")):
    @property
    def cx(self):
        return self.x + self.w // 2

    @property
    def cy(self):
        return self.y + self.h // 2


def send(entry):
    if user32.SendInput(1, ctypes.byref(entry), ctypes.sizeof(Input)) != 1:
        raise OSError(ctypes.get_last_error(), "the system took no input")


def send_mouse(flags, x=0, y=0, data=0):
    send(Input(0, Either(mouse=MouseInput(x, y, data & 0xFFFFFFFF, flags, 0, 0))))


def send_key(key=0, scan=0, flags=0):
    send(Input(1, Either(key=KeyInput(key, scan, flags, 0, 0))))


class Desk:
    late = 1.2  # How long after a frame its moment is known, at most.

    def __init__(self):
        self.frames = []
        self.monitor = None
        self.pid = None
        self.lock = threading.Lock()

    def window_of(self, pid):
        self.pid = pid
        best = [None]
        kind = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

        def look(handle, _):
            owner = wintypes.DWORD()
            user32.GetWindowThreadProcessId(handle, ctypes.byref(owner))
            if owner.value == pid and user32.IsWindowVisible(handle):
                _, _, w, h = self.box(handle)
                if w > 50 and (best[0] is None or w * h > best[0][0]):
                    best[0] = (w * h, handle)
            return True

        user32.EnumWindows(kind(look), 0)
        return best[0] and best[0][1]

    def watch(self, window):
        """PresentMon writes a line for every picture the app hands to the system, with the counter's time."""
        if self.monitor:
            return
        program = os.environ["PRESENTMON"]
        self.session = f"pairdraw-{self.pid}"
        command = [program, "--process_id", str(self.pid), "--output_stdout", "--qpc_time", "--v1_metrics"]
        # A virtual screen never tells when a picture was shown, and PresentMon would wait for that.
        command += ["--no_track_display", "--no_track_gpu", "--no_track_input"]
        command += ["--session_name", self.session, "--stop_existing_session", "--terminate_on_proc_exit"]
        self.errors = tempfile.TemporaryFile()
        self.monitor = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=self.errors, text=True)
        rate = ctypes.c_int64()
        kernel32.QueryPerformanceFrequency(ctypes.byref(rate))
        count = ctypes.c_int64()
        kernel32.QueryPerformanceCounter(ctypes.byref(count))
        self.offset = time.perf_counter() - count.value / rate.value

        def read():
            column = None
            self.lines = 0
            for line in self.monitor.stdout:
                self.lines += 1
                cells = line.strip().split(",")
                if column is None:
                    times = [index for index, name in enumerate(cells) if "QPC" in name]
                    if times:
                        column = times[0]
                    elif len(cells) > 5:
                        print("PresentMon's columns:", line.strip(), flush=True)
                    continue
                try:
                    at = float(cells[column])
                except (ValueError, IndexError):
                    continue
                self.frames.append((at if at < 1e9 else at / rate.value) + self.offset)

        threading.Thread(target=read, daemon=True).start()
        self.frames.append(time.perf_counter())

    def monitor_says(self):
        """What became of PresentMon, for a check that saw no pictures."""
        self.errors.seek(0)
        said = self.errors.read().decode(errors="replace").strip()
        return f"PresentMon: ended with {self.monitor.poll()}, {self.lines} lines, said {said[-600:]!r}"

    def stacks(self, pid):
        """The threads of a program with their processor time, read by the debugger of the Windows SDK."""
        debugger = r"C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe"
        symbols = rf"srv*{tempfile.gettempdir()}\symbols*https://msdl.microsoft.com/download/symbols"
        ask = [debugger, "-pv", "-p", str(pid), "-y", symbols, "-c", "!runaway; ~*kc 24; qd"]
        return subprocess.run(ask, capture_output=True, text=True, errors="replace", timeout=300).stdout

    def last_change(self):
        return self.frames[-1] if self.frames else None

    def frame_times(self, start, end):
        # The lines come a little later than the pictures.
        return [at for at in list(self.frames) if start <= at <= end]

    # -- input
    def move(self, x, y):
        left, top = user32.GetSystemMetrics(76), user32.GetSystemMetrics(77)
        w, h = user32.GetSystemMetrics(78), user32.GetSystemMetrics(79)
        send_mouse(0xC001, round((x - left) * 65536 / w + 32768 / w), round((y - top) * 65536 / h + 32768 / h))

    def button(self, down, which=1):
        send_mouse({1: (2, 4), 2: (0x20, 0x40), 3: (8, 0x10)}[which][0 if down else 1])

    def click(self, x, y, which=1, times=1):
        self.move(x, y)
        time.sleep(0.05)
        for _ in range(times):
            self.button(True, which)
            time.sleep(0.03)
            self.button(False, which)
            time.sleep(0.05)

    def drag(self, x, y, to_x, to_y, steps=20):
        self.move(x, y)
        time.sleep(0.05)
        self.button(True)
        for step in range(1, steps + 1):
            self.move(round(x + (to_x - x) * step / steps), round(y + (to_y - y) * step / steps))
            time.sleep(0.01)
        self.button(False)
        time.sleep(0.05)

    def wheel(self, notches, across=False):
        for _ in range(abs(notches)):
            send_mouse(0x1000 if across else 0x0800, data=120 if notches > 0 else -120)

    def hold(self, key, down=True):
        code = KEYS.get(key.lower())
        if code is None:
            code = 0x70 + int(key[1:]) - 1 if key[0] in "fF" and key[1:].isdigit() else ord(key.upper())
        scan = user32.MapVirtualKeyW(code, 0)
        send_key(code, scan, (0 if down else 2) | (1 if code in EXTENDED else 0))

    def key(self, combo):
        parts = combo.split("+")
        for part in parts:
            self.hold(part)
            time.sleep(0.01)
        for part in reversed(parts):
            self.hold(part, False)
        time.sleep(0.02)

    def type(self, text, pause=12):
        for letter in text:
            for unit in memoryview(letter.encode("utf-16-le")).cast("H"):
                send_key(0, unit, 4)
                send_key(0, unit, 6)
            time.sleep(pause / 1000)

    # -- controls
    def tree(self, window, pid):
        import uiautomation

        uiautomation.SetGlobalSearchTimeout(5)
        out = []

        def walk(node, depth):
            try:
                at = node.BoundingRectangle
                states = set()
                if node.HasKeyboardFocus:
                    states.add("focused")
                for name, read in (("SelectionItem", "IsSelected"), ("Toggle", "ToggleState")):
                    pattern = node.GetPattern(getattr(uiautomation.PatternId, f"{name}Pattern"))
                    if pattern and getattr(pattern, read):
                        states.add("selected" if name == "SelectionItem" else "checked")
                if node.IsEnabled:
                    states.add("enabled")
                role = ROLES.get(node.ControlTypeName, node.ControlTypeName)
                value = None
                if role in ("field", "slider"):
                    pattern = node.GetPattern(uiautomation.PatternId.ValuePattern)
                    value = pattern.Value if pattern else None
                box = (at.left, at.top, at.width(), at.height())
                out.append(Control(role, node.Name or "", *box, depth, states, value))
                for child in node.GetChildren():
                    walk(child, depth + 1)
            except Exception:  # comtypes raises its own kinds; the control went while it was read.
                pass

        walk(uiautomation.ControlFromHandle(window), 0)
        return out

    def shot(self, path):
        from PIL import ImageGrab

        ImageGrab.grab(all_screens=True).save(path)

    def box(self, window):
        """Where the window's content is on the screen."""
        inner, corner = wintypes.RECT(), wintypes.POINT(0, 0)
        user32.GetClientRect(window, ctypes.byref(inner))
        user32.ClientToScreen(window, ctypes.byref(corner))
        return corner.x, corner.y, inner.right, inner.bottom

    def move_window(self, window, x, y, w, h):
        user32.MoveWindow(window, x, y, w, h, True)

    def place_window(self, window, x, y):
        """Moves the window and keeps its size and its place in front."""
        user32.SetWindowPos(window, None, x, y, 0, 0, 0x1 | 0x4)

    def raise_window(self, window):
        user32.SetForegroundWindow(window)

    def clipboard(self):
        said = subprocess.run(["powershell", "-NoProfile", "-Command", "Get-Clipboard -Raw"], capture_output=True)
        return said.stdout.decode(errors="replace")

    def close(self):
        if self.monitor:
            subprocess.run(
                [os.environ["PRESENTMON"], "--session_name", self.session, "--terminate_existing_session"],
                capture_output=True,
            )
            try:
                self.monitor.wait(5)
            except subprocess.TimeoutExpired:
                self.monitor.kill()
            self.monitor = None


def set_screen(width, height):
    """The runner's screen starts at 1024x768. Returns the size it has now."""

    class Mode(ctypes.Structure):
        _fields_ = [
            ("name", ctypes.c_wchar * 32), ("a", wintypes.WORD), ("b", wintypes.WORD), ("size", wintypes.WORD),
            ("extra", wintypes.WORD), ("fields", wintypes.DWORD), ("x", wintypes.LONG), ("y", wintypes.LONG),
            ("turn", wintypes.DWORD), ("fixed", wintypes.DWORD), ("c", ctypes.c_short * 5),
            ("form", ctypes.c_wchar * 32), ("log", wintypes.WORD), ("bits", wintypes.DWORD),
            ("w", wintypes.DWORD), ("h", wintypes.DWORD), ("flags", wintypes.DWORD), ("rate", wintypes.DWORD),
            ("rest", wintypes.DWORD * 8),
        ]  # fmt: skip

    best = None
    mode = Mode()
    mode.size = ctypes.sizeof(Mode)
    index = 0
    while user32.EnumDisplaySettingsW(None, index, ctypes.byref(mode)):
        index += 1
        if mode.w >= width and mode.h >= height and (best is None or mode.w * mode.h < best[0] * best[1]):
            best = (mode.w, mode.h)
    if best:
        mode.w, mode.h = best
        mode.fields = 0x80000 | 0x100000
        user32.ChangeDisplaySettingsW(ctypes.byref(mode), 0)
        time.sleep(2)
    return user32.GetSystemMetrics(0), user32.GetSystemMetrics(1)
