"""The built native app in its real window, driven from outside as a person would: mouse and keyboard events
go through the system, controls are found by the names the app gives to screen readers, and the document is
read through the app's own MCP server. Nothing in the app knows that it is being driven.

`desk_linux.py` (X11), `desk_windows.py` and `desk_mac.py` hold what each system needs; all offer the same `Desk`.
"""

import json
import os
import plistlib
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

import psutil

WINDOWS = sys.platform == "win32"
MAC = sys.platform == "darwin"
if WINDOWS:
    from desk_windows import Desk
elif MAC:
    from desk_mac import Desk, footprint
else:
    from desk_linux import Desk

ROOT = Path(__file__).resolve().parents[3]


class Lost(Exception):
    """The app ended, or did not answer, or a control is not there."""


def free_port():
    with socket.socket() as asked:
        asked.bind(("127.0.0.1", 0))
        return asked.getsockname()[1]


def inside(program):
    """The program itself; on macOS from the app or the folder it lies in."""
    program = Path(program)
    app = next(program.glob("*.app"), program) if MAC and program.suffix != ".app" else program
    if app.suffix != ".app":
        return app
    about = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    return app / "Contents/MacOS" / about["CFBundleExecutable"]


class App:
    """One run of the program with a home folder of its own."""

    def __init__(self, program, *files, home=None, size=(1280, 800), port=None, env=None, wait=90):
        self.program = inside(program)
        self.home = Path(home or tempfile.mkdtemp(prefix="pdwin-"))
        self.home.mkdir(parents=True, exist_ok=True)
        self.port = port = port or free_port()
        self.desk = Desk()
        self.said = self.home / "said.log"
        own = dict(os.environ, HOME=str(self.home), PAIRDRAW_MCP_PORT=str(port), RUST_BACKTRACE="1")
        own["PAIRDRAW_MCP_DISCOVERY_PATH"] = str(self.home / "mcp.json")
        own["PAIRDRAW_MCP_SOCKET"] = str(self.home / "mcp.sock")
        if WINDOWS:
            for name, folder in {"APPDATA": "Roaming", "LOCALAPPDATA": "Local"}.items():
                (self.home / folder).mkdir(exist_ok=True)
                own[name] = str(self.home / folder)
            for name in ("Desktop", "Documents", "Downloads"):
                (self.home / name).mkdir(exist_ok=True)
            own["USERPROFILE"] = str(self.home)
        own.update(env or {})
        self.env = own
        arguments = [str(self.program), "--size", f"{size[0]}x{size[1]}", *map(str, files)]
        self.started = time.perf_counter()
        with open(self.said, "ab") as said:
            self.process = subprocess.Popen(arguments, stdout=said, stderr=said, env=own, cwd=self.home)
        self.proc = psutil.Process(self.process.pid)
        self.window = None
        self.asked = 0
        self.session = None
        if wait:
            self.wait_window(wait)

    # -- the window
    def wait_window(self, limit=90):
        end = time.perf_counter() + limit
        while time.perf_counter() < end:
            self.check_alive()
            self.window = self.desk.window_of(self.process.pid)
            if self.window:
                self.first = time.perf_counter() - self.started
                self.desk.watch(self.window)
                return self.first
            time.sleep(0.01)
        raise Lost(f"no window within {limit} s")

    def check_alive(self):
        code = self.process.poll()
        if code is not None:
            raise Lost(f"the app ended with {code}: {self.last_words()}")

    def last_words(self, lines=12):
        return "\n".join(self.said.read_text(errors="replace").splitlines()[-lines:])

    def shot(self, path):
        self.desk.shot(path)

    # -- controls
    def tree(self):
        self.check_alive()
        return self.desk.tree(self.window, self.process.pid)

    def find(self, name, role=None, within=None, wait=10, exact=True, visible=True):
        """The first control of that name; `within` is a rectangle to look in."""
        end = time.perf_counter() + wait
        while True:
            for control in self.tree():
                same = control.name == name if exact else name.lower() in control.name.lower()
                if not same or (role and control.role != role) or (visible and control.w <= 0):
                    continue
                if within and not (within[0] <= control.cx <= within[2] and within[1] <= control.cy <= within[3]):
                    continue
                return control
            if time.perf_counter() > end:
                raise Lost(f"no {role or 'control'} {name!r}")
            time.sleep(0.1)

    def has(self, name, role=None, exact=True, wait=0):
        try:
            return self.find(name, role, wait=wait, exact=exact)
        except Lost:
            return None

    def press(self, name, role=None, **how):
        control = self.find(name, role, **how)
        self.desk.click(control.cx, control.cy)
        return control

    # -- the document, through MCP
    def rpc(self, method, params, timeout=130):
        self.check_alive()
        said = json.loads(Path(self.env["PAIRDRAW_MCP_DISCOVERY_PATH"]).read_text())
        head = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        token = said.get("authToken") or said.get("token")
        if token:
            head["Authorization"] = f"Bearer {token}"
        if self.session:
            head["Mcp-Session-Id"] = self.session
        self.asked += 1
        body = {"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params}
        if method.startswith("notifications/"):
            del body["id"]
        ask = urllib.request.Request(f"http://127.0.0.1:{self.port}/mcp", json.dumps(body).encode(), head)
        with urllib.request.urlopen(ask, timeout=timeout) as answer:
            self.session = answer.headers.get("Mcp-Session-Id") or self.session
            text = answer.read().decode()
        for line in text.splitlines():
            if line.startswith("data:") and '"id"' in line:
                text = line[5:]
        return json.loads(text) if text.strip() else None

    def connect(self, name="window-check"):
        self.session = None
        self.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": name, "version": "1"}})
        self.rpc("notifications/initialized", {})

    def tool(self, tool, **arguments):
        if not self.session:
            self.connect()
        reply = self.rpc("tools/call", {"name": tool, "arguments": arguments})
        if "error" in reply:
            raise Lost(f"{tool}: {reply['error']}")
        text = "\n".join(part.get("text", "") for part in reply["result"]["content"])
        if reply["result"].get("isError"):
            raise Lost(f"{tool}: {text}")
        try:
            return json.loads(text)
        except ValueError:
            return text

    # -- what it costs
    def most_memory_mb(self):
        """The most that was in use since the start, as the system kept it."""
        if WINDOWS:
            return self.proc.memory_info().peak_wset / 1e6
        if MAC:
            return footprint(self.process.pid)[1] / 1e6
        status = Path(f"/proc/{self.process.pid}/status").read_text()
        return int(status.split("VmHWM:")[1].split()[0]) * 1024 / 1e6

    def memory_mb(self):
        return self.proc.memory_info().rss / 1e6

    def private_mb(self):
        """What the app alone holds: private bytes on Windows, the footprint on macOS, the proportional share on Linux."""
        if MAC:
            return footprint(self.process.pid)[0] / 1e6
        return (self.proc.memory_info().private if WINDOWS else self.proc.memory_full_info().pss) / 1e6

    def processor(self, seconds):
        """The share of one core used over that time, in percent."""
        before = sum(self.proc.cpu_times()[:2])
        time.sleep(seconds)
        return 100 * (sum(self.proc.cpu_times()[:2]) - before) / seconds

    def quiet(self, still=0.4, limit=60, blinks=False):
        """Waits until the window has not changed for that long from now on and the program rests, as one that is
        behind with its work shows nothing either. With a caret that `blinks`, only the rest counts. Returns the time of the last change."""
        began = time.perf_counter()
        still += self.desk.late
        used = [(began, self.used())]
        while time.perf_counter() - began < limit:
            self.check_alive()
            now = time.perf_counter()
            used.append((now, self.used()))
            while len(used) > 2 and now - used[1][0] >= still:
                used.pop(0)
            last = self.desk.last_change()
            rests = now - used[0][0] >= still and used[-1][1] - used[0][1] < 0.3 * (now - used[0][0])
            # Drawing on the processor, a caret alone takes more than that; its pictures come in its own time.
            rests = rests or (blinks and now - began >= still + 1 and self.only_blinks())
            if last and (blinks or now - last >= still) and rests:
                return last
            time.sleep(0.01)
        share = 100 * (used[-1][1] - used[0][1]) / max(1e-3, used[-1][0] - used[0][0])
        ago = f"{now - last:.1f} s ago" if last else "never"
        self.say_where()
        raise Lost(f"the app was busy for {limit} s: {share:.0f} % of a core, last picture {ago}")

    def say_where(self):
        """What the app's threads do right now, for a wait that found no end."""
        if not (WINDOWS or MAC):
            return
        try:
            print(f"-- on the screen: {self.on_screen()}", flush=True)
            for turn in range(3 if WINDOWS else 1):
                said = self.desk.stacks(self.process.pid)
                print(f"-- what its threads do, {turn + 1}\n{said[:24000]}\n--", flush=True)
                time.sleep(1)
        except Exception as error:  # It only explains a failure that is reported anyway.
            print(f"-- its threads could not be read: {error!r}", flush=True)

    def on_screen(self):
        """Whether the window shows anything: its colours, and what the recording and the system say."""
        from PIL import Image

        with tempfile.TemporaryDirectory() as folder:
            self.desk.shot(Path(folder) / "now.png")
            x, y, w, h = map(int, self.desk.box(self.window))
            with Image.open(Path(folder) / "now.png") as shown:
                colours = shown.convert("RGB").crop((x, y, x + w, y + h)).getcolors(1 << 24)
        most = sorted(colours, reverse=True)[:4]
        return f"{len(colours)} colours in {w} x {h}, most of them {most}; {self.desk.monitor_says()}"

    def only_blinks(self):
        frames = list(self.desk.frames)[-4:]
        frames = [one if isinstance(one, float) else one[1] for one in frames]
        gaps = [b - a for a, b in zip(frames, frames[1:])]
        return len(gaps) == 3 and all(0.35 < gap < 0.75 for gap in gaps) and time.perf_counter() - frames[-1] < 2

    def used(self):
        return sum(self.proc.cpu_times()[:2])

    def screen(self):
        """The size of the screen."""
        from PIL import Image

        with tempfile.TemporaryDirectory() as folder:
            self.desk.shot(f"{folder}/screen.png")
            with Image.open(f"{folder}/screen.png") as picture:
                return picture.size

    # -- the end
    def kill(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(20)
        self.desk.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.kill()
