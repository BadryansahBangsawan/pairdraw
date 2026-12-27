"""X11: input through XTEST, frames through the DAMAGE extension, controls through AT-SPI.
Needs the system's Python with python3-xlib, python3-gi, gir1.2-atspi-2.0 and at-spi2-core, and a session bus."""

import subprocess
import threading
import time
from collections import namedtuple

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib  # noqa: E402
from Xlib import XK, X, display, error  # noqa: E402
from Xlib.ext import damage, xtest  # noqa: E402

ROLES = {
    "push button": "button", "toggle button": "button", "page tab": "tab", "label": "text", "unknown": "text",
    "entry": "field", "text": "field", "spin button": "field", "check box": "checkbox", "menu item": "menuitem",
    "check menu item": "menuitem", "list item": "item", "combo box": "combo",
}  # fmt: skip
KEYS = {
    "ctrl": "Control_L", "shift": "Shift_L", "alt": "Alt_L", "super": "Super_L", "enter": "Return", "esc": "Escape",
    "tab": "Tab", "space": "space", "delete": "Delete", "backspace": "BackSpace", "up": "Up", "down": "Down",
    "left": "Left", "right": "Right", "home": "Home", "end": "End", "pageup": "Prior", "pagedown": "Next",
    ",": "comma", ".": "period", "/": "slash", "\\": "backslash", "[": "bracketleft", "]": "bracketright",
    "-": "minus", "=": "equal", ";": "semicolon", "'": "apostrophe", "`": "grave",
}  # fmt: skip


class Control(namedtuple("Control", "role name x y w h depth states value")):
    @property
    def cx(self):
        return self.x + self.w // 2

    @property
    def cy(self):
        return self.y + self.h // 2


class Desk:
    late = 0  # How long after a frame its moment is known, at most.

    def __init__(self):
        self.display = display.Display()
        self.root = self.display.screen().root
        self.frames = []
        self.watcher = None
        self.over = False
        self.apps = {}

    def window_of(self, pid):
        """The app's window that is mapped and has the most room."""
        atom = self.display.intern_atom("_NET_WM_PID")
        best = None
        stack = [self.root]
        while stack:
            window = stack.pop()
            try:
                said = window.get_full_property(atom, X.AnyPropertyType)
                if said and said.value[0] == pid and window.get_attributes().map_state == X.IsViewable:
                    at = window.get_geometry()
                    if at.width > 50 and (best is None or at.width * at.height > best[0]):
                        best = (at.width * at.height, window)
                stack += window.query_tree().children
            except (error.BadWindow, error.BadDrawable):
                continue
        return best and best[1]

    def watch(self, window):
        """Notes the moment of every change of the window's picture, from a connection of its own."""
        if self.watcher:
            return
        ready = threading.Event()

        def listen():
            own = display.Display()
            own.damage_query_version()
            seen = own.create_resource_object("window", window.id)
            seen.damage_create(damage.DamageReportRawRectangles)
            own.sync()
            ready.set()
            kind = own.extension_event.DamageNotify
            while not self.over:
                if own.pending_events() == 0:
                    time.sleep(0.0005)
                    continue
                event = own.next_event()
                now = time.perf_counter()
                # One frame reaches the server in several pieces.
                if event.type == kind and (not self.frames or now - self.frames[-1][1] > 0.003):
                    self.frames.append([now, now])
                elif event.type == kind:
                    self.frames[-1][1] = now

        self.watcher = threading.Thread(target=listen, daemon=True)
        self.watcher.start()
        ready.wait(10)

    def last_change(self):
        return self.frames[-1][1] if self.frames else None

    def frame_times(self, start, end):
        return [first for first, _ in list(self.frames) if start <= first <= end]

    # -- input
    def move(self, x, y):
        xtest.fake_input(self.display, X.MotionNotify, x=int(x), y=int(y))
        self.display.sync()

    def button(self, down, which=1):
        xtest.fake_input(self.display, X.ButtonPress if down else X.ButtonRelease, which)
        self.display.sync()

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
            self.move(x + (to_x - x) * step / steps, y + (to_y - y) * step / steps)
            time.sleep(0.01)
        self.button(False)
        time.sleep(0.05)

    def wheel(self, notches, across=False):
        """Up is positive, as on a wheel."""
        which = (6 if notches > 0 else 7) if across else (4 if notches > 0 else 5)
        for _ in range(abs(notches)):
            self.button(True, which)
            self.button(False, which)

    def hold(self, key, down=True):
        name = KEYS.get(key.lower(), key)
        code = self.display.keysym_to_keycode(XK.string_to_keysym(name))
        if not code:
            raise ValueError(f"no key {key!r}")
        xtest.fake_input(self.display, X.KeyPress if down else X.KeyRelease, code)
        self.display.sync()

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
        subprocess.run(["xdotool", "type", "--delay", str(pause), "--", text], check=True)

    # -- controls
    def tree(self, window, pid):
        out = []

        def walk(node, depth):
            try:
                states = {state.value_nick for state in node.get_state_set().get_states()}
                part = node.get_component_iface()
                at = part.get_extents(Atspi.CoordType.SCREEN) if part else None
                value = None
                role = node.get_role_name()
                if role in ("entry", "text", "spin button", "slider"):
                    text = node.get_text_iface()
                    value = Atspi.Text.get_text(text, 0, -1) if text else None
                box = (at.x, at.y, at.width, at.height) if at else (0, 0, 0, 0)
                out.append(Control(ROLES.get(role, role), node.get_name() or "", *box, depth, states, value))
                for index in range(node.get_child_count()):
                    child = node.get_child_at_index(index)
                    if child:
                        walk(child, depth + 1)
            except GLib.Error:
                pass  # It went while it was read.

        # Some other program on the bus may never answer, so the app is looked for once and with little patience.
        if pid not in self.apps:
            Atspi.set_timeout(300, 300)
            desktop = Atspi.get_desktop(0)
            for index in range(desktop.get_child_count()):
                try:
                    app = desktop.get_child_at_index(index)
                    if app and app.get_process_id() == pid:
                        self.apps[pid] = app
                except GLib.Error:
                    continue
            Atspi.set_timeout(20000, 20000)
        if pid in self.apps:
            walk(self.apps[pid], 0)
        return out

    def shot(self, path):
        subprocess.run(["import", "-window", "root", str(path)], check=True)

    def box(self, window):
        """Where the window's content is on the screen."""
        size = window.get_geometry()
        at = window.translate_coords(self.root, 0, 0)
        return -at.x, -at.y, size.width, size.height

    def move_window(self, window, x, y, w, h):
        subprocess.run(["xdotool", "windowsize", str(window.id), str(w), str(h)], check=True)
        subprocess.run(["xdotool", "windowmove", str(window.id), str(x), str(y)], check=True)

    def clipboard(self):
        said = subprocess.run(["xclip", "-selection", "clipboard", "-o"], capture_output=True, timeout=10)
        return said.stdout.decode(errors="replace")

    def close(self):
        self.over = True
        if self.watcher:
            self.watcher.join(2)
        self.display.close()


def screen_reader_on():
    """The app builds the tree of its controls only when something asks for it."""
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    value = GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True)))
    where = ("org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Set")
    bus.call_sync(*where, value, None, Gio.DBusCallFlags.NONE, 10000)
