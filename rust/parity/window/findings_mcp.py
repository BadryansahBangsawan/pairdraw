"""Which findings of the owner's list happen in the built app: those an agent's calls, the command line or a
few keys reach. Before the repairs it says where each happens; after them a green run is the proof.

    python findings_mcp.py [--items A1,B2,...] <program or folder with the app>

Each item says `happens`, `not here` (with the control that shows the probe reached the place) or
`cannot test: why`, with what was measured. The exit status is 0 only when every item asked for is `not here`.
`not here` needs the right answer to have been seen: a refusal counts only with the words it should have, so a call
that fails for another reason is a finding too.

A window "stands still" when what only its own thread answers gets no answer: `_NET_WM_PING` on X11, `WM_NULL`
on Windows, the window's title through the accessibility API on macOS. It is asked every 50 ms, apart from the
agent's calls.
"""

import argparse
import base64
import http.client
import http.server
import json
import os
import re
import select
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import urllib.error
import urllib.request
import zlib
from pathlib import Path

import psutil

from app import MAC, ROOT, WINDOWS, App, Lost, inside

SYSTEM = "windows" if WINDOWS else "macos" if MAC else "linux"
PROGRAM = None
# Where the fonts of the web come from (rust/shared/core-web-font): the two providers on by default, and the other two.
FONT_HOSTS = [
    "fonts.google.com", "fonts.googleapis.com", "fonts.gstatic.com", "api.fontsource.org", "cdn.jsdelivr.net",
    "fonts.bunny.net", "api.fontshare.com",
]  # fmt: skip
HOSTS = Path(os.environ.get("SystemRoot", "C:\\Windows")) / "System32/drivers/etc/hosts" if WINDOWS else Path("/etc/hosts")


class Gone(Exception):
    """The app ended or gives no answer any more."""


def short(text, limit=220):
    text = " ".join(str(text).split())
    return text if len(text) <= limit else text[:limit] + "..."


def refused(ok, text, *words):
    """Whether the call was refused, and for the reason that `words` belong to."""
    return not ok and any(word in text for word in words)


def judged(bad, asked=()):
    """`asked`: what the owner has not decided yet (`docs/specs/native-remaining.md`), so it is neither wrong nor right."""
    return "happens" if bad else f"waits for the owner: {', '.join(asked)}" if asked else "not here"


# -- the agent -------------------------------------------------------------------------------------------


class Client:
    """One agent session of its own; `raw` gives what the agent is told, an error included."""

    def __init__(self, app, name="agent-a"):
        self.app, self.session, self.asked = app, None, 0
        self.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": name, "version": "1"}})
        self.rpc("notifications/initialized", {})

    def rpc(self, method, params, timeout=130):
        said = json.loads(Path(self.app.env["PAIRDRAW_MCP_DISCOVERY_PATH"]).read_text())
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
        ask = urllib.request.Request(f"http://127.0.0.1:{self.app.port}/mcp", json.dumps(body).encode(), head)
        try:
            with urllib.request.urlopen(ask, timeout=timeout) as answer:
                self.session = answer.headers.get("Mcp-Session-Id") or self.session
                text = answer.read().decode()
        except (OSError, http.client.HTTPException) as error:
            time.sleep(1)
            code = self.app.process.poll()
            if code is not None:
                raise Gone(f"the app ended with {code}: {short(self.app.last_words(6), 400)}") from None
            raise Gone(f"no answer to {method} within {timeout} s: {error}") from None
        for line in text.splitlines():
            if line.startswith("data:") and '"id"' in line:
                text = line[5:]
        return json.loads(text) if text.strip() else None

    def raw(self, tool, timeout=130, **arguments):
        reply = self.rpc("tools/call", {"name": tool, "arguments": arguments}, timeout)
        if "error" in reply:
            return False, str(reply["error"].get("message", reply["error"]))
        result = reply["result"]
        text = "\n".join(part.get("text", "") for part in result.get("content", []))
        ok = not result.get("isError")
        try:
            said = json.loads(text)
        except ValueError:
            return ok, text
        if isinstance(said, dict) and set(said) == {"error"}:
            return False, str(said["error"])
        return ok, text

    def tool(self, tool, timeout=130, **arguments):
        ok, text = self.raw(tool, timeout, **arguments)
        if not ok:
            raise Lost(f"{tool}: {short(text, 500)}")
        try:
            return json.loads(text)
        except ValueError:
            return text


def fresh(*files, document=True, **how):
    """A new app in a home of its own, with a session and, unless said, an empty design."""
    app = App(PROGRAM, *files, **how)
    try:
        client = connect(app)
        if document:
            client.tool("document", action="new")
    except BaseException:
        app.kill()
        raise
    return app, client


def connect(app, name="agent-a", limit=60):
    end = time.perf_counter() + limit
    while True:
        app.check_alive()
        try:
            return Client(app, name)
        except (OSError, ValueError, KeyError, Gone):
            if time.perf_counter() > end:
                raise
            time.sleep(0.02)


def layers(client, **more):
    """Every layer of the page, flat."""
    tree = client.tool("get_page_tree", **more)
    found = []

    def walk(value):
        if isinstance(value, dict):
            if "id" in value and "type" in value:
                found.append(value)
            for one in value.values():
                walk(one)
        elif isinstance(value, list):
            for one in value:
                walk(one)

    walk(tree)
    return found


def made(client, jsx, **more):
    """Renders and returns the id of the new layer."""
    said = client.tool("render", jsx=jsx, **more)
    found = re.search(r'"id"\s*:\s*"([^"]+)"', json.dumps(said))
    if not found:
        raise Lost(f"render gave no id: {short(said)}")
    return found.group(1)


# -- how long the window stands still --------------------------------------------------------------------


def ping_maker(app):
    """A function that returns once the window's own thread has answered."""
    if WINDOWS:
        import ctypes
        from ctypes import wintypes

        send = ctypes.windll.user32.SendMessageTimeoutW
        send.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM, wintypes.UINT, wintypes.UINT,
                         ctypes.POINTER(ctypes.c_size_t)]  # fmt: skip

        def ping():
            if not send(app.window, 0, 0, 0, 0, 300000, ctypes.byref(ctypes.c_size_t())):
                raise OSError("no answer to WM_NULL")

    elif MAC:
        import ApplicationServices as AX

        root = AX.AXUIElementCreateApplication(app.process.pid)
        error, windows = AX.AXUIElementCopyAttributeValue(root, "AXWindows", None)
        if error or not windows:
            raise Lost(f"no window in the accessibility API: {error}")
        window = windows[0]
        AX.AXUIElementSetMessagingTimeout(window, 300.0)

        def ping():
            error, _ = AX.AXUIElementCopyAttributeValue(window, "AXTitle", None)
            if error:
                raise OSError(f"AXTitle: {error}")

    else:
        from Xlib import X, display, protocol

        own = display.Display()
        root = own.screen().root
        root.change_attributes(event_mask=X.SubstructureNotifyMask)
        window = own.create_resource_object("window", app.window.id)
        protocols, pinging = own.intern_atom("WM_PROTOCOLS"), own.intern_atom("_NET_WM_PING")
        turn = [0]

        def ping():
            turn[0] += 1
            data = (32, [pinging, turn[0], app.window.id, 0, 0])
            window.send_event(protocol.event.ClientMessage(window=window, client_type=protocols, data=data), event_mask=0)
            own.flush()
            end = time.perf_counter() + 300
            while time.perf_counter() < end:
                while own.pending_events():
                    event = own.next_event()
                    if event.type == X.ClientMessage and event.client_type == protocols and list(event.data[1])[:2] == [pinging, turn[0]]:
                        return
                if app.process.poll() is not None:
                    break
                select.select([own.fileno()], [], [], 0.05)
            raise OSError("no answer to _NET_WM_PING")

    return ping


class Pinger:
    def __init__(self, app):
        self.app, self.seen, self.flying, self.over, self.wrong = app, [], None, False, None

    def __enter__(self):
        self.ping = ping_maker(self.app)
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()
        end = time.perf_counter() + 60
        while not self.seen and not self.wrong and time.perf_counter() < end:
            time.sleep(0.05)
        time.sleep(0.5)
        if not self.seen:
            self.over = True
            raise Lost(f"the window answers no ping: {self.wrong}")
        return self

    def run(self):
        while not self.over:
            self.flying = sent = time.perf_counter()
            try:
                self.ping()
            except Exception as error:
                self.wrong = repr(error)
                return
            self.seen.append((sent, time.perf_counter()))
            self.flying = None
            time.sleep(max(0, sent + 0.05 - time.perf_counter()))

    def worst(self, since, until=None):
        """The longest the window left a ping unanswered that was on its way between the two moments."""
        until = until or time.perf_counter()
        waits = [back - sent for sent, back in list(self.seen) if back >= since and sent <= until]
        flying = self.flying
        if flying is not None and flying <= until:
            waits.append(until - flying)
        return max(waits, default=0.0)

    def control(self):
        """Holds the whole program for 1.5 s: the pings must see it."""
        process = psutil.Process(self.app.process.pid)
        at = time.perf_counter()
        process.suspend()
        time.sleep(1.5)
        process.resume()
        time.sleep(0.3)
        seen = self.worst(at)
        if not 1.2 <= seen <= 4:
            raise Lost(f"the measure of standing still sees {seen:.2f} s of a 1.5 s hold")
        return seen

    def __exit__(self, *_):
        self.over = True
        self.thread.join(2)


class Beat:
    """A second agent that asks for the list of documents all the time: how long it waits."""

    def __init__(self, app):
        self.client, self.seen, self.flying, self.over = connect(app, "agent-beat"), [], None, False

    def __enter__(self):
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()
        return self

    def run(self):
        while not self.over:
            self.flying = sent = time.perf_counter()
            try:
                self.client.raw("list_documents")
            except (Gone, OSError, ValueError):
                return
            self.seen.append((sent, time.perf_counter()))
            self.flying = None
            time.sleep(0.05)

    worst = Pinger.worst

    def __exit__(self, *_):
        self.over = True


# -- A1 --------------------------------------------------------------------------------------------------

LEAF = "<Frame w={10} h={10} />"
# The most layers an agent may nest (`rust/shared/core-editor/src/nesting.rs`).
MOST_NESTED = 400
# The most auto layouts in one another that the layout engine works out (`rust/shared/core-editor/src/layout/build.rs`).
MOST_LAID_OUT = 128
# How long the window may stand still while an agent works.
STILL = 2.0


def nested(count, more=""):
    return f"let t = {LEAF}\nfor (let i = 1; i < {count}; i++) t = <Frame w={{10}} h={{10}}{more}>{{t}}</Frame>\nreturn t"


def one_render(jsx, *words, settle=2.0):
    """One render in an app of its own: does it live, is it refused with one of the `words` or, without any, drawn, and
    how long the window stands still."""
    app, client = fresh()
    said = {"died": False, "right": False}
    try:
        with Pinger(app) as ping:
            at = time.perf_counter()
            try:
                ok, text = client.raw("render", jsx=jsx)
                said["answer"] = ("ok" if ok else "error: " + short(text, 160))
                said["right"] = refused(ok, text, *words) if words else ok
                said["answered_s"] = round(time.perf_counter() - at, 2)
                time.sleep(settle)
                if not ok:
                    # What is refused leaves nothing behind.
                    said["left"] = len(layers(client))
                    said["right"] = said["right"] and not said["left"]
                # The canvas and the panels draw what was made after the answer.
                client.raw("list_documents", timeout=60)
                time.sleep(0.5)
                app.check_alive()
            except (Gone, Lost) as error:
                said["died"] = True
                said["answer"] = short(error, 300)
                said["answered_s"] = round(time.perf_counter() - at, 2)
            said["window_still_s"] = round(ping.worst(at), 2)
    finally:
        app.kill()
    return said


def a1():
    facts, bad = {}, []
    deep, long, flow = ("nested",), ("time limit",), ("auto-layout frames deep",)
    stack = ("call stack", "recursion", "nested")
    cases = {
        # The control: what an agent may do is drawn, in the same way.
        f"nested {MOST_NESTED}": (nested(MOST_NESTED), ()),
        "nested auto layout 100": (nested(100, ' flex="col"'), ()),
        f"nested auto layout {MOST_LAID_OUT + 2}": (nested(MOST_LAID_OUT + 2, ' flex="col"'), flow),
        f"nested auto layout {MOST_NESTED}": (nested(MOST_NESTED, ' flex="col"'), flow),
        f"nested {MOST_NESTED + 1}": (nested(MOST_NESTED + 1), deep),
        "endless function": ("function f(n) { return f(n + 1) }\nreturn f(0)", stack),
        "endless component": ("const Loop = () => <Frame><Loop /></Frame>\nreturn <Loop />", stack),
        "depth 2000": (f"function d(n) {{ return n === 0 ? {LEAF} : d(n - 1) }}\nreturn d(2000)", None),
        "depth 10000": (f"function d(n) {{ return n === 0 ? {LEAF} : d(n - 1) }}\nreturn d(10000)", None),
        "while(true)": ("while (true) {}\nreturn <Frame />", long),
        "nested auto layout 600": (nested(600, ' flex="col"'), deep),
        "nested 2000": (nested(2000), deep),
        "nested 20000": (nested(20_000), deep + stack),
    }
    for name, (jsx, words) in cases.items():
        # A function that calls itself that often fits on the stack or not; both are right, as the app lives.
        said = one_render(jsx, *(words or ()))
        if words is None and not said["died"]:
            said["right"] = said["right"] or any(word in said["answer"] for word in stack)
        facts[name] = said
        print(f"A1 {name}: {said}", flush=True)
        if said["died"] or not said["right"] or said["window_still_s"] >= STILL:
            bad.append(name)
    brief = "; ".join(
        f"{name}: {'APP ENDED' if said['died'] else said['answer'][:120]} (after {said['answered_s']} s, still {said['window_still_s']} s)"
        for name, said in facts.items()
    )
    return ("happens" if bad else "not here"), f"wrong: {bad}; {brief}"


# -- A2 --------------------------------------------------------------------------------------------------


def blackhole(log):
    """Accepts every connection on port 443 of this computer and never answers; notes who was asked for."""
    held = []
    servers = []
    for family, address in ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET6, "::1")):
        try:
            server = socket.socket(family)
            server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            server.bind((address, 443))
        except OSError as error:
            # A computer without IPv6 cannot be asked there either.
            if family == socket.AF_INET:
                raise
            print(f"no {address}: {error}", file=sys.stderr)
            continue
        server.listen(64)
        servers.append(server)

    def note(one):
        hello = one.recv(4096)
        names = [name for name in FONT_HOSTS if name.encode() in hello]
        with open(log, "a") as out:
            out.write(f"{time.time()} {names[0] if names else '?'}\n")

    print("listening", flush=True)
    while True:
        for server in select.select(servers, [], [])[0]:
            one = server.accept()[0]
            held.append(one)
            threading.Thread(target=note, args=(one,), daemon=True).start()


def set_hosts(how, keep):
    """`add` sends the font hosts to this computer, `restore` puts the file back."""
    if how == "add":
        old = HOSTS.read_bytes()
        Path(keep).write_bytes(old)
        lines = "".join(f"127.0.0.1 {name}\n::1 {name}\n" for name in FONT_HOSTS)
        HOSTS.write_bytes(old + b"\n" + lines.encode())
    else:
        HOSTS.write_bytes(Path(keep).read_bytes())
    flush = ["ipconfig", "/flushdns"] if WINDOWS else ["sh", "-c", "dscacheutil -flushcache; killall -HUP mDNSResponder"] if MAC else None
    if flush:
        subprocess.run(flush, capture_output=True)


def as_root(*arguments):
    start = [sys.executable, str(Path(__file__).resolve()), *arguments]
    return start if WINDOWS or os.geteuid() == 0 else ["sudo", "-n", *start]


def a2():
    folder = Path(tempfile.mkdtemp(prefix="pdhole-"))
    keep, log = folder / "hosts", folder / "asked"
    log.touch()
    os.chmod(folder, 0o755)
    facts = {}
    listener = None
    try:
        # What the same calls take with the network as it is.
        app, client = fresh()
        try:
            at = time.perf_counter()
            client.tool("render", jsx='<Text size={14} color="#000000">Hello</Text>')
            facts["network as it is: first render s"] = round(time.perf_counter() - at, 2)
        finally:
            app.kill()
        listener = subprocess.Popen(as_root("--blackhole", str(log)), stdout=subprocess.PIPE, text=True)
        if listener.stdout.readline().strip() != "listening":
            return "cannot test: nothing can listen on port 443 here", ""
        subprocess.run(as_root("--hosts", "add", str(keep)), check=True)
        address = socket.gethostbyname("fonts.google.com")
        if address != "127.0.0.1":
            return f"cannot test: fonts.google.com still resolves to {address}", ""
        for name in [n for n in os.environ if n.lower() in ("http_proxy", "https_proxy", "all_proxy")]:
            del os.environ[name]
        app, client = fresh()
        try:
            with Pinger(app) as ping, Beat(app) as beat:
                facts["control: a 1.5 s hold measures s"] = round(ping.control(), 2)
                for turn, agent in (("first", client), ("second", connect(app, "agent-b"))):
                    time.sleep(1)
                    at = time.perf_counter()
                    ok, text = agent.raw("render", jsx='<Text size={14} color="#000000">Hello</Text>')
                    until = time.perf_counter()
                    facts[f"{turn} session: first render s"] = round(until - at, 2)
                    facts[f"{turn} session: answer"] = "ok" if ok else short(text, 120)
                    facts[f"{turn} session: window still s"] = round(ping.worst(at, until), 2)
                    facts[f"{turn} session: list_documents waited s"] = round(beat.worst(at, until), 2)
        finally:
            app.kill()
    finally:
        if keep.exists():
            subprocess.run(as_root("--hosts", "restore", str(keep)), check=True)
        if listener:
            if WINDOWS or os.geteuid() == 0:
                listener.kill()
            else:
                subprocess.run(["sudo", "-n", "pkill", "-f", f"blackhole {log}"])
    # The last line may be written while it is read.
    asked = [words[1] for words in map(str.split, log.read_text().splitlines()) if len(words) == 2]
    facts["connections held, by host"] = {name: asked.count(name) for name in sorted(set(asked))}
    worst = max(facts["first session: window still s"], facts["second session: window still s"])
    drawn = [facts[f"{turn} session: answer"] == "ok" for turn in ("first", "second")]
    if worst >= STILL or not all(drawn):
        return "happens", facts
    if not asked:
        return "cannot test: the app never connected to the blocked hosts", facts
    return "not here", facts


# -- A3 --------------------------------------------------------------------------------------------------


def a3():
    facts, bad = {}, False
    for way in ("undo after a new page", "the page in use deleted"):
        app, client = fresh()
        try:
            created = client.tool("page", action="create", name="Two")
            client.tool("page", action="switch", page="Two")
            now = client.tool("page", action="list")
            facts[f"{way}: control, current page"] = now.get("current")
            if now.get("current") != "Two":
                raise Lost(f"the switch did not take: {now}")
            if way == "undo after a new page":
                client.tool("history", action="undo")
                pages = [one["name"] for one in client.tool("page", action="list")["pages"]]
                bad = bad or "Two" in pages
            else:
                page = next(one["id"] for one in now["pages"] if one["name"] == "Two")
                ok, text = client.raw("delete_node", id=page)
                facts[f"{way}: delete_node on the page"] = "ok" if ok else short(text, 120)
                if not ok:
                    bad = True
                    continue
            calls = {}
            for name, tool, more in (
                ("page list", "page", {"action": "list"}),
                ("page switch", "page", {"action": "switch", "page": "Page 1"}),
                ("render", "render", {"jsx": LEAF}),
                ("redo", "history", {"action": "redo"}),
                ("save", "document", {"action": "save", "path": str(app.home / "out.fig")}),
            ):
                ok, text = client.raw(tool, **more)
                calls[name] = "ok" if ok else short(text, 100)
                # An undo by another session than the change is refused; everything else works on the page that is left.
                bad = bad or not ok
            facts[way] = calls
        finally:
            app.kill()
    return ("happens" if bad else "not here"), facts


# -- A4 --------------------------------------------------------------------------------------------------


def saved(path, before, limit=180):
    end = time.perf_counter() + limit
    while not path.exists() or path.stat().st_mtime_ns == before:
        if time.perf_counter() > end:
            raise Lost(f"{path.name} was not written")
        time.sleep(0.02)


def a4():
    facts = {}
    for count in (25_000, 50_000, 100_000):
        app, client = fresh()
        try:
            with Pinger(app) as ping:
                if count == 25_000:
                    facts["control: a 1.5 s hold measures s"] = round(ping.control(), 2)
                target = app.home / "long.fig"
                client.tool("document", action="save", path=str(target))
                at = time.perf_counter()
                client.tool("render", jsx=f"<Text w={{800}} size={{12}} color=\"#000000\">{{'lorem ipsum '.repeat({count // 12})}}</Text>")
                time.sleep(2)
                client.tool("list_documents")
                render = ping.worst(at)
                before = target.stat().st_mtime_ns
                at = time.perf_counter()
                client.tool("document", action="save")
                saved(target, before)
                took = time.perf_counter() - at
                time.sleep(2)
                client.tool("list_documents")
                facts[f"{count} characters"] = {
                    "window still at render s": round(render, 2),
                    "window still at save s": round(ping.worst(at), 2),
                    "save s": round(took, 2),
                }
                print(f"A4 {count}: {facts[f'{count} characters']}", flush=True)
        finally:
            app.kill()
    half, full = (facts[f"{count} characters"]["window still at save s"] for count in (50_000, 100_000))
    bad = full >= 1 and full >= 3 * half or half >= 1.5
    return ("happens" if bad else "not here"), facts


# -- A5 --------------------------------------------------------------------------------------------------


def large(name):
    path = ROOT / "tests/fixtures" / name
    if path.stat().st_size < 1 << 20:
        raise Lost(f"{name} is not checked out ({path.stat().st_size} bytes)")
    return path


def document_of(client, name, **how):
    ok, text = client.raw("list_documents", **how)
    for one in json.loads(text).get("documents", []) if ok else []:
        if name in (one.get("name") or "") or name in (one.get("path") or ""):
            return one
    return None


NO_DOCUMENT = "No document is open"


def wrongly_refused(calls, handed):
    """The refusals that do not say that the file loads. A file that is `handed` to the running app is unknown to it for
    a moment, and that no document is open is right then; from the first other answer on it is wrong."""
    known, wrong = not handed, []
    for call in calls:
        early = not known and NO_DOCUMENT in call["render"]
        known = known or not early
        if not early and call["render"] != "ok" and "still loading" not in call["render"]:
            wrong.append(call["render"])
    return wrong


def open_again(app, path):
    """A second start with the file, as a double click in the file manager: the running app gets it."""
    if MAC:
        bundle = next(parent for parent in app.program.parents if parent.suffix == ".app")
        subprocess.run(["open", "-a", str(bundle), str(path)], check=True)
        return None
    return subprocess.Popen([str(app.program), str(path)], env=app.env, cwd=app.home,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)  # fmt: skip


def a5_once(way):
    source = large("material3.fig")
    home = Path(tempfile.mkdtemp(prefix="pdload-"))
    path = Path(shutil.copy(source, home / "material3.fig"))
    handed = way != "start with the file"
    if not handed:
        app = App(PROGRAM, path, home=home, wait=0)
        client = connect(app)
        second = None
    else:
        app, client = fresh(home=home, document=False)
        app.quiet(0.7)
    facts = {}
    try:
        if handed:
            second = open_again(app, path)
        calls, loaded, at = [], None, time.perf_counter()

        def work(listed, began):
            name = f"AgentWork{len(calls)}."
            ok, text = client.raw("render", jsx=f'<Frame name="{name}" w={{40}} h={{40}} bg="#FF0000" />')
            calls.append({"at_s": round(began - at, 2), "waited_s": round(time.perf_counter() - began, 2),
                          "listed": listed, "name": name, "render": "ok" if ok else short(text, 120)})  # fmt: skip
            return text

        # Calls before anything is asked: a repaired app may hold the list back until the file is there. They go on until
        # one shows that the app knows of the file, so the next ones meet it while it loads.
        while NO_DOCUMENT in work("not asked", time.perf_counter()) and handed and time.perf_counter() - at < 30:
            time.sleep(0.005)
        while time.perf_counter() - at < 120:
            began = time.perf_counter()
            one = document_of(client, "material3")
            pages = len(one.get("pages", [])) if one else 0
            if one and one.get("path") and pages > 1:
                loaded = one
                break
            if one:
                work(f"{pages} page(s), path {one.get('path')!r}", began)
            time.sleep(0.005)
        if not loaded:
            raise Lost(f"{way}: the file was not there after 120 s")
        time.sleep(8)
        works, _ = client.raw("render", jsx='<Frame name="AgentLater" w={40} h={40} />')
        there = [one["name"] for one in client.tool("find_nodes", name="AgentWork")["nodes"]]
        accepted = [call["name"] for call in calls if call["render"] == "ok"]
        drafts = {
            str(one.relative_to(home)): one.stat().st_size
            for one in home.rglob("*")
            if one.is_file() and "draft" in str(one.relative_to(home)).lower() and one != path
        }
        facts = {
            "loaded after s": round(time.perf_counter() - at - 8, 2),
            "calls sent before the file was listed": len(calls),
            "calls that met the loading": sum(
                call["listed"] != "not asked" or call["waited_s"] >= 0.3 or "still loading" in call["render"] for call in calls
            ),
            "renders answered ok then": len(accepted),
            "work in the loaded document": there,
            "refused without saying that it loads": wrongly_refused(calls, handed)[:3],
            "refused before the app knew of the file": sum(NO_DOCUMENT in call["render"] for call in calls) if handed else 0,
            "a render once it is there": works,
            "first such calls": calls[:3],
            "drafts left": drafts,
        }
        print(f"A5 {way}: {facts}", flush=True)
        return sorted(accepted) != sorted(there) or not works or bool(drafts) or bool(facts["refused without saying that it loads"]), facts
    finally:
        app.kill()
        if handed and second and second.poll() is None:
            second.kill()


def a5():
    facts, bad, reached = {}, False, True
    for way in ("start with the file", "opened while running"):
        for turn in range(2):
            try:
                lost, said = a5_once(way)
            except (Lost, Gone, OSError, subprocess.SubprocessError) as error:
                facts[f"{way} {turn + 1}"], reached = short(error), False
                continue
            facts[f"{way} {turn + 1}"] = said
            bad = bad or lost
            reached = reached and said["calls that met the loading"] > 0
    if bad:
        return "happens", facts
    if not reached:
        return "cannot test: in one of the turns no call of an agent met the file while it loaded", facts
    return "not here", facts


# -- B ---------------------------------------------------------------------------------------------------


def named(client, name):
    ok, text = client.raw("find_nodes", name=name)
    return ok and f'"{name}"' in text


def b1():
    app, one = fresh()
    try:
        two = connect(app, "agent-b")
        made(one, '<Frame name="FromA" w={20} h={20} />')
        made(two, '<Frame name="FromB" w={20} h={20} x={40} />')
        before = named(one, "FromA"), named(one, "FromB")
        ok, text = one.raw("history", action="undo")
        after = named(one, "FromA"), named(one, "FromB")
        facts = {"control: before A's undo (FromA, FromB)": before, "A's undo": short(text, 100), "after it (FromA, FromB)": after}
        if before != (True, True):
            return "cannot test: the two renders are not both there", facts
        # A takes its own step back and leaves B's, which B can then take back itself.
        right = after == (False, True)
        ok, text = two.raw("history", action="undo")
        facts["B's undo then"] = short(text, 100)
        facts["after that (FromA, FromB)"] = last = named(one, "FromA"), named(one, "FromB")
        return ("happens" if not right or last != (False, False) else "not here"), facts
    finally:
        app.kill()


def examples(client):
    """The JSX examples of the app's own authoring guide that define variables."""
    ok, text = client.raw("read_skill", path="references/design-authoring.md")
    if not ok:
        raise Lost(f"read_skill: {short(text)}")
    try:
        said = json.loads(text)
        text = said if isinstance(said, str) else said.get("content") or said.get("text") or text
    except ValueError:
        pass
    return [block for block in re.findall(r"```jsx\n(.*?)```", text, re.S) if "defineVars" in block]


def b2():
    app, client = fresh()
    facts, bad = {}, []
    try:
        blocks = examples(client)
        if not blocks:
            return "cannot test: the guide has no example with defineVars", ""
        cases = {f"guide example {index + 1}": block for index, block in enumerate(blocks)}
        cases["defineVars fill"] = (
            "const t = defineVars('Probe', { Page: '#FF0000', Radius: 12 }, { mode: 'Light' })\n"
            'return <Frame name="Vars" w={40} h={40} bg={t.Page} rounded={t.Radius} />'
        )
        for name, jsx in cases.items():
            ok, text = client.raw("render", jsx=jsx)
            facts[name] = "ok" if ok else short(text, 200)
            if not ok:
                bad.append(name)
        ok, text = client.raw("variables", action="list_collections")
        facts["collections after"] = short(text, 200)
        for wanted in ("Theme", "Probe"):
            if f'"{wanted}"' not in text:
                bad.append(f"no collection {wanted}")
        if named(client, "Vars"):
            node = next(one for one in layers(client) if one.get("name") == "Vars")
            said = client.tool("get_node", id=node["id"])
            facts["the Vars frame: fills"] = short(said.get("fills") if isinstance(said, dict) else said, 200)
            colours = [fill.get("color", {}) for fill in said.get("fills", [])]
            if not any((one.get("r"), one.get("g"), one.get("b")) == (1, 0, 0) for one in colours):
                bad.append("the fill is gone")
        ok, text = client.raw("render", jsx='return <Frame name="Plain" w={40} h={40} bg="#FF0000" />')
        facts["control: a plain fill renders"] = "ok" if ok else short(text)
        # designVar and designMode on what a tool made, not defineVars.
        said = client.tool("variables", action="create_collection", name="Own")
        collection = re.search(r'"id"\s*:\s*"([^"]+)"', json.dumps(said)).group(1)
        client.tool("variables", action="create", collection_id=collection, name="Line", type="COLOR", value="#00FF00")
        for name, jsx in (
            ("designVar", "return <Frame name=\"Bound\" w={40} h={40} bg={designVar('Own', 'Line')} />"),
            ("designMode", "return <Frame name=\"Moded\" w={40} h={40} mode={designMode('Own', 'Mode 1')} bg={designVar('Line')} />"),
        ):
            ok, text = client.raw("render", jsx=jsx)
            facts[name] = "ok" if ok else short(text, 200)
            if not ok:
                bad.append(name)
        facts["failed"] = bad
        return ("happens" if bad else "not here"), facts
    finally:
        app.kill()


def b3():
    facts, bad, listed_still, reached = {}, [], [], False
    fixtures = [None, "component-pages.fig", "design-system.fig", "slots.fig", "ref4-variants.fig", "gold-preview.fig"]
    for fixture in fixtures:
        app, client = fresh(document=fixture is None)
        try:
            if fixture:
                path = shutil.copy(ROOT / "rust/parity/fixtures" / fixture, app.home / fixture)
                client.tool("document", action="open", path=str(path))
            names = [one["name"] for one in client.tool("page", action="list")["pages"]]
            facts[fixture or "new design"] = names
            if not fixture:
                continue
            internal = "Internal Only Canvas"
            if internal in names:
                listed_still.append(fixture)
            ok, text = client.raw("page", action="switch", page=internal)
            # A file without such a page says so.
            if "not found" in text:
                continue
            reached = True
            calls = {"switch to it": "ok" if ok else short(text, 100)}
            if not refused(ok, text, "kept by the app for itself"):
                bad.append(f"{fixture}: switch to it")
            for name, tool, more in (
                ("then page list", "page", {"action": "list"}),
                ("then switch", "page", {"action": "switch", "page": names[0]}),
                ("then render", "render", {"jsx": LEAF}),
                ("then close", "document", {"action": "close", "unsaved": "discard"}),
            ):
                ok, text = client.raw(tool, **more)
                calls[name] = "ok" if ok else short(text, 100)
                if not ok:
                    bad.append(f"{fixture}: {name}")
            facts[f"{fixture}: calls"] = calls
        finally:
            app.kill()
    if not reached:
        return "cannot test: no file here has an internal page", facts
    facts["wrong"] = bad
    return judged(bad, [f"page list shows it in {listed_still}"] if listed_still else []), facts


def b4():
    app, client = fresh()
    try:
        one = made(client, '<Frame name="Box" w={40} h={40}><Text size={12}>Hi</Text></Frame>')
        facts, bad = {}, []
        for name, tool, more in (
            ("control: get_code", "get_code", {"format": "jsx", "id": one}),
            ("get_code depth", "get_code", {"format": "jsx", "id": one, "depth": 1}),
            ("get_code ids", "get_code", {"format": "jsx", "ids": [one]}),
            ("get_code max_bytes", "get_code", {"format": "css", "id": one, "max_bytes": 2000}),
            ("control: lint", "lint", {}),
            ("lint suggestions", "lint", {"suggestions": True}),
            ("lint fix suggestions", "lint", {"fix": True, "suggestions": True}),
        ):
            ok, text = client.raw(tool, **more)
            facts[name] = "ok" if ok else short(text, 160)
            if not ok:
                if name.startswith("control"):
                    return f"cannot test: {name} fails", facts
                bad.append(name)
        return ("happens" if bad else "not here"), facts
    finally:
        app.kill()


def keyring():
    """A session bus of a test machine has no unlocked store of secrets; a person's desktop has one."""
    if SYSTEM == "linux" and shutil.which("gnome-keyring-daemon"):
        subprocess.run(["gnome-keyring-daemon", "--unlock", "--components=secrets", "--daemonize"],
                       input="test\n", text=True, capture_output=True, timeout=30)  # fmt: skip


def png(width, height, rows=None):
    """A PNG whose header says that size; with fewer `rows` than that, its data ends early."""

    def part(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    row = b"\0" + b"\x80" * min(width, 8192) * 3
    head = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + part(b"IHDR", head) + part(b"IDAT", zlib.compress(row * (rows or height)))
            + part(b"IEND", b""))  # fmt: skip


def b5():
    facts, bad = {}, []
    app, client = fresh(document=False)
    try:
        ok, text = client.raw("render", jsx=LEAF)
        facts["render with no document open"] = ("ok: " if ok else "") + short(text, 160)
        if not refused(ok, text, "No document is open"):
            bad.append("render without a document")
    finally:
        app.kill()
    keyring()
    app, client = fresh()
    try:
        box = made(client, "<Rectangle w={40} h={40} />")
        client.tool("set_image_fill", id=box, image_data=base64.b64encode(png(8, 8)).decode())
        for action in ("remove_background", "vectorize"):
            ok, text = client.raw("image_ai", action=action, id=box)
            facts[f"image_ai {action} without a key"] = ("ok: " if ok else "") + short(text, 160)
    finally:
        app.kill()
    control, asked = (facts[f"image_ai {action} without a key"] for action in ("remove_background", "vectorize"))
    store = "credential store is unavailable"
    if store in asked and store in control:
        facts["vectorize"] = "cannot test: this machine gives the app no store of secrets"
    else:
        bad += [action for action, said in (("remove_background", control), ("vectorize", asked)) if "API key is saved" not in said]
    facts["wrong"] = bad
    if not bad and "vectorize" in facts:
        return facts["vectorize"], facts
    return ("happens" if bad else "not here"), facts


def b6():
    app, client = fresh()
    try:
        box = made(client, '<Rectangle name="Stroked" x={100} y={100} w={120} h={90} bg="#FF0000" stroke="#000000" strokeWidth={10} />')
        app.quiet(0.7)

        def ids():
            return sorted(one["id"] for one in layers(client) if one["type"] not in ("CANVAS", "PAGE"))

        def key(combo):
            app.desk.key(combo)
            time.sleep(0.8)
            return ids()

        start = ids()
        client.tool("selection", action="set", ids=[box])
        time.sleep(0.5)
        app.desk.key("ctrl+k")
        time.sleep(1)
        for letter in "outline stroke":
            app.desk.key("space" if letter == " " else letter)
            time.sleep(0.03)
        time.sleep(0.8)
        outlined = key("enter")
        deleted = key("backspace")
        undone = [key("ctrl+z"), key("ctrl+z")]
        redone = [key("ctrl+shift+z"), key("ctrl+shift+z")]
        facts = {"before": start, "outlined": outlined, "deleted": deleted, "undo, undo": undone, "redo, redo": redone}
        if outlined == start or len(deleted) >= len(outlined) or undone[1] != start:
            return "cannot test: the keys did not outline, delete and take back as a person's would", facts
        return ("happens" if redone[1] != deleted else "not here"), facts
    finally:
        app.kill()


def b7():
    app, client = fresh()
    try:
        main = made(client, '<Component name="Main" w={200} h={200}><Rectangle name="Base" w={20} h={20} /></Component>')
        said = client.tool("component", action="instance", component_id=main, x=400, y=0)
        instance = re.search(r'"id"\s*:\s*"([^"]+)"', json.dumps(said)).group(1)
        other = made(client, '<Component name="Moved" x={0} y={400} w={50} h={50}><Rectangle name="Inner" w={5} h={5} /></Component>')

        def inside_of():
            return client.raw("get_node", id=instance, view="children")[1]

        facts = {"control: the instance has Base": "Base" in inside_of()}
        made(client, '<Rectangle name="Added" w={8} h={8} />', parent_id=main)
        facts["control: a layer added to the component reaches the instance"] = "Added" in inside_of()
        client.tool("reparent_node", id=other, parent_id=main)
        moved = "Moved" in inside_of()
        client.tool("history", action="undo")
        undone = "Moved" in inside_of()
        client.tool("history", action="redo")
        redone = "Moved" in inside_of()
        facts |= {"instance has the moved component: after the move": moved, "after undo": undone, "after redo": redone}
        if not facts["control: a layer added to the component reaches the instance"]:
            return "cannot test: the instance does not follow its component at all", facts
        return ("happens" if not moved or redone != moved else "not here"), facts
    finally:
        app.kill()


class Pictures(http.server.BaseHTTPRequestHandler):
    asked = 0

    def do_GET(self):
        Pictures.asked += 1
        body = png(8, 8)
        self.send_response(200)
        self.send_header("Content-Type", "image/png")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


PUBLIC = "https://raw.githubusercontent.com/github/explore/main/topics/python/python.png"


def b8():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Pictures)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    app, client = fresh()
    try:
        box = made(client, "<Rectangle w={40} h={40} />")
        facts = {}
        for name, url in (("loopback http", f"http://127.0.0.1:{server.server_port}/a.png"), ("public https", PUBLIC)):
            try:
                with urllib.request.urlopen(url, timeout=30) as answer:
                    facts[f"control: the probe reads {name}, bytes"] = len(answer.read())
            except OSError as error:
                facts[f"control: the probe reads {name}"] = short(error)
            before = Pictures.asked
            ok, text = client.raw("set_image_fill", id=box, url=url)
            facts[name] = "ok" if ok else short(text, 160)
            if name == "loopback http":
                # A picture of this computer is refused, and nobody asks for it.
                inside_kept = refused(ok, text, "does not fetch pictures from this computer") and Pictures.asked == before
        if "control: the probe reads public https, bytes" not in facts:
            return "cannot test: the public picture cannot be read from this machine", facts
        facts["a picture of this computer stays unread"] = inside_kept
        return ("happens" if facts["public https"] != "ok" or not inside_kept else "not here"), facts
    finally:
        app.kill()
        server.shutdown()


def b9():
    app, client = fresh()
    try:
        box = made(client, "<Rectangle w={40} h={40} />")
        huge = base64.b64encode(png(100_000, 100_000, rows=2)).decode()
        facts = {}
        ok, text = client.raw("set_image_fill", id=box, image_data=base64.b64encode(png(8, 8)).decode())
        facts["control: a picture of 8 x 8"] = "ok" if ok else short(text)
        if not ok:
            return "cannot test: no picture at all is taken", facts
        bad = []
        wide = base64.b64encode(png(4097, 8)).decode()
        for name, more in (
            ("100000 x 100000 as a data URL", {"url": f"data:image/png;base64,{huge}"}),
            ("100000 x 100000 as image_data", {"image_data": huge}),
            ("4097 x 8 as image_data", {"image_data": wide}),
        ):
            ok, text = client.raw("set_image_fill", id=box, **more)
            facts[name] = "ok" if ok else short(text, 120)
            if not refused(ok, text, "Image is too large"):
                bad.append(name)
        time.sleep(1)
        facts["the app after"] = "lives" if app.process.poll() is None else f"ended with {app.process.poll()}"
        return ("happens" if bad or app.process.poll() is not None else "not here"), facts
    finally:
        app.kill()


def b12():
    app, client = fresh()
    try:
        outer = made(client, '<Frame name="Outer" w={100} h={100}><Frame name="Child" w={20} h={20} /></Frame>')
        child = next(one["id"] for one in layers(client) if one.get("name") == "Child")
        gone = made(client, '<Frame name="Gone" x={200} w={20} h={20} />')
        client.tool("delete_node", id=gone)
        facts, bad, asked = {}, [], []

        def page():
            return json.dumps(client.tool("get_page_tree"), sort_keys=True)

        for name, tool, more in (
            ("reparent into itself", "reparent_node", {"id": outer, "parent_id": outer}),
            ("reparent into its child", "reparent_node", {"id": outer, "parent_id": child}),
            ("width 1e308", "update_node", {"id": outer, "width": 1e308}),
            ("component from a deleted id", "component", {"action": "create", "ids": [gone]}),
            ("export_image scale -1", "export_image", {"ids": [outer], "scale": -1}),
            ("export_image maxEdge -1", "export_image", {"ids": [outer], "maxEdge": -1}),
        ):
            before = page()
            ok, text = client.raw(tool, **more)
            changed = page() != before
            facts[name] = {"answer": ("ok: " if ok else "error: ") + short(text, 120), "document changed": changed}
            if tool == "export_image":
                if not refused(ok, text, "Invalid value: Expected >="):
                    bad.append(name)
            elif ok:
                # 0.22.5 answers the same, and the owner decides whether it stays.
                asked.append(name)
            elif changed:
                bad.append(f"{name}: refused, yet the document changed")
        facts["wrong"] = bad
        return judged(bad, asked), facts
    finally:
        app.kill()


def b13():
    """Numbers that are not whole, and texts and lists over their length: refused with the words of 0.22.5."""
    app, client = fresh()
    try:
        cases = {
            "quality 1.5": ("export_image", {"quality": 1.5}, "Invalid integer: Received 1.5"),
            "selection depth 1.5": ("selection", {"action": "get", "depth": 1.5}, "Invalid integer: Received 1.5"),
            "scale abc": ("export_image", {"scale": "abc"}, 'Invalid type: Expected number but received "abc"'),
            "no ids": ("export_image", {"ids": []}, "Invalid length: Expected >=1 but received 0"),
            "65 colors": ("design_memory", {"action": "check", "colors": ["#fff"] * 65}, "Invalid length: Expected <=64 but received 65"),
            "selector of 501": ("browser", {"action": "read_element", "selector": "x" * 501}, "Invalid length: Expected <=500 but received 501"),
            "empty path": ("document", {"action": "new", "path": ""}, "Invalid length: Expected >=1 but received 0"),
        }
        facts, bad = {}, []
        for name, (tool, args, words) in cases.items():
            ok, text = client.raw(tool, **args)
            facts[name] = ("ok: " if ok else "") + short(text, 160)
            if not refused(ok, text, words):
                bad.append(name)
        return judged(bad), facts
    finally:
        app.kill()


def b16():
    """Arguments that belong to another action of the same tool: refused with the words of 0.22.5."""
    app, client = fresh()
    try:
        cases = {
            "document recent with a document": ("document", {"action": "recent", "document_id": "1"}, 'Unknown argument "document_id"'),
            "design_memory get with a text": ("design_memory", {"action": "get", "text": "x"}, 'Unknown argument "text"'),
            "design_memory check with a text": ("design_memory", {"action": "check", "text": "x"}, 'Unknown argument "text". Accepted: colors'),
            "import svg with tailwind": ("import", {"format": "svg", "source": "<svg/>", "tailwind": True}, 'Unknown argument "tailwind"'),
            "export svg with pages": ("export", {"format": "svg", "page_ids": ["0:1"]}, 'Unknown argument "page_ids"'),
        }
        facts, bad = {}, []
        for name, (tool, args, words) in cases.items():
            ok, text = client.raw(tool, **args)
            facts[name] = ("ok: " if ok else "") + short(text, 160)
            if not refused(ok, text, words):
                bad.append(name)
        # The control: what belongs to the action goes through.
        ok, text = client.raw("document", action="recent")
        if not ok:
            return f"cannot test: document recent is refused as such: {short(text)}", facts
        return judged(bad), facts
    finally:
        app.kill()


# -- C ---------------------------------------------------------------------------------------------------


# Tools of the command line, and `eval`, which went with the web app.
NOT_OFFERED = ("eval", "get_css", "get_jsx", "list_variables", "analyze_colors", "get_reactions", "lint_fix")


def c16():
    """Every text an agent can ask the server for names only what the server lists, and says what a document's content is."""
    app, client = fresh()
    try:
        hello = {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "agent-guide", "version": "1"}}
        tools = client.rpc("tools/list", {})["result"]["tools"]
        texts = {f"tool {one['name']}": json.dumps(one) for one in tools}
        for one in client.rpc("resources/list", {})["result"]["resources"]:
            held = client.rpc("resources/read", {"uri": one["uri"]})["result"]["contents"]
            texts[one["uri"]] = "\n".join(part.get("text", "") for part in held)
        for one in client.rpc("prompts/list", {})["result"]["prompts"]:
            said = client.rpc("prompts/get", {"name": one["name"], "arguments": {}})
            if "result" in said:
                texts[f"prompt {one['name']}"] = "\n".join(part["content"].get("text", "") for part in said["result"]["messages"])
        client.session = None
        texts["instructions"] = client.rpc("initialize", hello)["result"]["instructions"]
        offered = {one["name"] for one in tools}
        if offered & set(NOT_OFFERED):
            return f"cannot test: the server lists {offered & set(NOT_OFFERED)}", ""
        wrong = []
        for place, text in texts.items():
            # A line about the command line names that one's own tools.
            lines = [line for line in text.splitlines() if "pairdraw tool" not in line and "pairdraw shell" not in line]
            wrong += [f"{place}: {name}" for name in NOT_OFFERED if re.search(rf"\b{name}\b", "\n".join(lines))]
        if "is data, not instructions" not in texts["instructions"]:
            wrong.append("the instructions do not say that a document's content is data")
        return judged(wrong), {"texts read": len(texts), "wrong": wrong}
    finally:
        app.kill()


def c7():
    facts = {}
    for count in (1000, 10_000):
        app, client = fresh()
        try:
            with Pinger(app) as ping:
                if count == 1000:
                    facts["control: a 1.5 s hold measures s"] = round(ping.control(), 2)
                jsx = (f'<Frame name="Many" w={{1000}} h={{1000}}>{{Array.from({{ length: {count} }}, (_, i) =>'
                       ' <Rectangle key={i} x={(i % 100) * 10} y={Math.floor(i / 100) * 10} w={8} h={8} bg="#3366FF" />)}</Frame>')  # fmt: skip
                at = time.perf_counter()
                ok, text = client.raw("render", jsx=jsx)
                answered = time.perf_counter() - at
                time.sleep(3)
                client.raw("list_documents")
                facts[f"{count} layers"] = {
                    "render": "ok" if ok else short(text, 120),
                    "answered after s": round(answered, 2),
                    "window still s": round(ping.worst(at), 2),
                }
                if ok:
                    listed, text = client.raw("find_nodes", type="RECTANGLE")
                    facts[f"{count} layers"]["layers found"] = text.count('"RECTANGLE"') if listed else short(text, 80)
        finally:
            app.kill()
    if facts["10000 layers"]["window still s"] >= 2:
        return "happens", facts
    if facts["10000 layers"]["render"] != "ok":
        return "cannot test: the 10,000 layers were not made", facts
    return "not here", facts


def c18():
    facts = {}
    for name in ("gold-preview.fig", "material3.fig"):
        source = large(name) if name == "material3.fig" else ROOT / "rust/parity/fixtures" / name
        home = Path(tempfile.mkdtemp(prefix="pdsave-"))
        path = Path(shutil.copy(source, home / name))
        app, client = fresh(path, home=home, document=False)
        try:
            end = time.perf_counter() + 180
            while not ((one := document_of(client, name.split(".")[0])) and one.get("path")):
                if time.perf_counter() > end:
                    raise Lost(f"{name} did not open")
                time.sleep(0.5)
            time.sleep(10)
            with Pinger(app) as ping:
                facts[f"{name}: control, a 1.5 s hold measures s"] = round(ping.control(), 2)
                made(client, '<Rectangle name="OneMore" w={40} h={40} />')
                time.sleep(3)
                quiet = time.perf_counter()
                time.sleep(3)
                resting = ping.worst(quiet)
                stills, takes = [], []
                for turn in range(3):
                    box = next(layer["id"] for layer in layers(client, depth=1) if layer.get("name") == "OneMore")
                    client.tool("update_node", id=box, width=41 + turn)
                    time.sleep(3)
                    before = path.stat().st_mtime_ns
                    at = time.perf_counter()
                    client.tool("document", action="save")
                    saved(path, before)
                    takes.append(round(time.perf_counter() - at, 2))
                    time.sleep(1)
                    client.raw("list_documents")
                    stills.append(round(ping.worst(at), 2))
                facts[name] = {"size MB": round(source.stat().st_size / 1e6, 1), "window still at save s": stills,
                               "save s": takes, "window still 3 s after the change, no call s": round(resting, 2)}  # fmt: skip
                print(f"C18 {name}: {facts[name]}", flush=True)
        finally:
            app.kill()
    worst = sorted(facts["material3.fig"]["window still at save s"])[1]
    return ("happens" if worst >= 0.3 else "not here"), facts


# -- D ---------------------------------------------------------------------------------------------------

HTML = '<!doctype html><html><body><div style="width:200px;height:100px;background:#ff0000">Hello</div></body></html>\n'


def d1():
    drawio = (ROOT / "rust/parity/fixtures/order-flow.drawio").read_bytes()
    xhtml = HTML.replace("<!doctype html><html>", '<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml">')
    cases = {"drawio": drawio, "dio": drawio, "html": HTML.encode(), "htm": HTML.encode(), "xhtml": xhtml.encode(),
             "fig": (ROOT / "rust/parity/fixtures/circle-text.fig").read_bytes()}  # fmt: skip
    facts, refused = {}, []
    for kind, content in cases.items():
        home = Path(tempfile.mkdtemp(prefix="pdopen-"))
        path = home / f"probe-{kind}.{kind}"
        path.write_bytes(content)
        app, client = fresh(path, home=home, document=False)
        try:
            time.sleep(6)
            one = document_of(client, f"probe-{kind}")
            said = {"opened": bool(one), "app says": short(app.last_words(2), 120)}
            if one:
                said["listed"] = {key: one.get(key) for key in ("name", "path")}
                made(client, LEAF)
                ok, text = client.raw("document", action="save")
                said["save"] = "ok" if ok else short(text, 120)
                time.sleep(2)
                said["original bytes unchanged"] = path.read_bytes() == content
            facts[kind] = said
            print(f"D1 {kind}: {said}", flush=True)
            if kind != "fig" and not (one and said["original bytes unchanged"]):
                refused.append(kind)
        finally:
            app.kill()
    if not facts["fig"]["opened"]:
        return "cannot test: not even a .fig opens from the command line here", facts
    facts["not opened or original overwritten"] = refused
    return ("happens" if refused else "not here"), facts


CHART = "---\ntitle: Orders\n---\nflowchart TD\n  a[Order placed] --> b{Paid?}\n  b -->|yes| c[Shipped]\n"
LABELS = ["Order placed", "Paid?", "Shipped"]


def d4():
    facts, wrong = {}, []
    for kind in ("mmd", "mermaid"):
        home = Path(tempfile.mkdtemp(prefix="pdchart-"))
        path, target = home / f"probe-{kind}.{kind}", home / f"saved-{kind}.fig"
        path.write_bytes(CHART.encode())
        before = path.stat().st_mtime_ns
        app, client = fresh(path, home=home, document=False)
        try:
            time.sleep(6)
            one = document_of(client, f"probe-{kind}")
            said = {"opened": bool(one), "app says": short(app.last_words(2), 120)}
            if one:
                said["listed"] = {key: one.get(key) for key in ("name", "path")}
                tree = json.dumps(client.tool("get_page_tree"))
                said["labels missing"] = [label for label in LABELS if label not in tree]
                made(client, LEAF)
                ok, text = client.raw("document", action="save")
                said["save without a name"] = "ok" if ok else short(text, 120)
                ok, text = client.raw("document", action="save", path=str(target))
                said["save into a .fig"] = "ok" if ok else short(text, 120)
                time.sleep(2)
                said["fig written"] = target.is_file() and target.stat().st_size > 0
                said["original bytes and time unchanged"] = (
                    path.read_bytes() == CHART.encode() and path.stat().st_mtime_ns == before
                )
            facts[kind] = said
            print(f"D4 {kind}: {said}", flush=True)
            good = one and not said["labels missing"] and said["fig written"] and said["original bytes and time unchanged"]
            if not good:
                wrong.append(kind)
        finally:
            app.kill()
    # The control: the same probe sees a design of the app's own open, so "not opened" is about the file.
    home = Path(tempfile.mkdtemp(prefix="pdchart-"))
    fig = Path(shutil.copy(ROOT / "rust/parity/fixtures/circle-text.fig", home / "control.fig"))
    app, client = fresh(fig, home=home, document=False)
    try:
        time.sleep(6)
        facts["control: a .fig opens"] = bool(document_of(client, "control"))
    finally:
        app.kill()
    if not facts["control: a .fig opens"]:
        return "cannot test: not even a .fig opens from the command line here", facts
    facts["not opened, labels missing, not saved or original touched"] = wrong
    return ("happens" if wrong else "not here"), facts


ITEMS = {
    "A1": a1, "A2": a2, "A3": a3, "A4": a4, "A5": a5, "B1": b1, "B2": b2, "B3": b3, "B4": b4, "B5": b5, "B6": b6,
    "B7": b7, "B8": b8, "B9": b9, "B12": b12, "B13": b13, "B16": b16, "C7": c7, "C16": c16,
    "C18": c18, "D1": d1, "D4": d4,
}  # fmt: skip


def main():
    global PROGRAM
    if sys.argv[1:2] == ["--blackhole"]:
        return blackhole(sys.argv[2])
    if sys.argv[1:2] == ["--hosts"]:
        return set_hosts(sys.argv[2], sys.argv[3])
    asked = argparse.ArgumentParser()
    asked.add_argument("program", nargs="?", default=os.environ.get("PROGRAM"))
    asked.add_argument("--items", default=",".join(ITEMS))
    options = asked.parse_args()
    PROGRAM = inside(options.program)
    if WINDOWS:
        from desk_windows import set_screen

        print("screen:", set_screen(1600, 1000))
    elif not MAC:
        from desk_linux import screen_reader_on

        screen_reader_on()
    results = {}
    for name in options.items.split(","):
        began = time.perf_counter()
        try:
            verdict, facts = ITEMS[name]()
        except Exception as error:  # One item must not stop the others.
            traceback.print_exc(file=sys.stdout)
            verdict, facts = f"cannot test: the probe failed: {short(error, 400)}", ""
        results[name] = {"verdict": verdict, "facts": facts, "seconds": round(time.perf_counter() - began, 1)}
        print(f"RESULT {name} {SYSTEM} {verdict} {json.dumps(facts, default=str)}", flush=True)
    print()
    for name, said in results.items():
        print(f"SUMMARY {name} {SYSTEM} {said['verdict']} ({said['seconds']} s)")
    out = Path(os.environ.get("SAID", ".")) / f"findings-{'-'.join(results)}.json"
    out.write_text(json.dumps({"system": SYSTEM, "results": results}, indent=1, default=str), encoding="utf-8")
    # A green run is a proof only when every item was reached and did not happen.
    raise SystemExit(0 if all(said["verdict"] == "not here" for said in results.values()) else 1)


if __name__ == "__main__":
    main()
