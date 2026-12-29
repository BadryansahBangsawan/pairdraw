#!/usr/bin/env python3
"""Offers the data of a beta to the real native app and answers its card as a person does: mouse and keyboard.

    beta-app.py --app PATH --data DIR --out DIR

`--data` is a folder of the native app with drafts and settings, such as the one an update leaves; it is
copied. Needs Linux, an X display and `xdotool`. Two people start the app with only that beta there:

1. Import: every draft, recovery copy and setting is there, byte for byte, and the next start asks nothing.
2. Not now: nothing is copied, the next start asks nothing, and the command in Ctrl+K brings everything.

The beta's own files have to stay as they were. Pictures of each step are written to `--out`.
"""

import argparse
import hashlib
import json
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

APP = "engineer.badry.pairdraw"
BETA = APP + ".native"
SIZE = (1100, 700)
# The buttons of the card over Home's dock in a window of that size: 350 wide, in the middle.
NOT_NOW, IMPORT = (468, 561), (632, 561)
COMMAND = "Import from an earlier Pairdraw"


def log(*parts):
    print("[beta-app]", *parts, flush=True)


def files(folder):
    return {
        str(path.relative_to(folder)): hashlib.sha256(path.read_bytes()).hexdigest()
        for path in sorted(folder.rglob("*")) if path.is_file()
    }


def tool(*command):
    return subprocess.run([str(part) for part in command], check=True, capture_output=True).stdout


def until(what, done, seconds=60):
    deadline = time.time() + seconds
    while time.time() < deadline:
        answer = done()
        if answer:
            return answer
        time.sleep(0.5)
    sys.exit(f"never: {what}")


class Person:
    def __init__(self, name, options):
        self.name, self.options = name, options
        self.home = options.out / name
        if self.home.exists():
            sys.exit(f"{self.home} exists")
        share = self.home / ".local/share"
        self.folder, self.beta = share / APP, share / BETA
        self.beta.mkdir(parents=True)
        for part in ("drafts", "recovery", "local-storage.json"):
            source = options.data / part
            if source.is_dir():
                shutil.copytree(source, self.beta / part)
            elif source.exists():
                shutil.copy2(source, self.beta / part)
        self.before = files(self.beta)
        self.process = None

    def start(self):
        run = self.home / "run"
        run.mkdir(mode=0o700, exist_ok=True)
        env = {name: value for name, value in os.environ.items()
               if not name.startswith(("XDG_", "PAIRDRAW_")) and name != "WAYLAND_DISPLAY"}
        env.update(HOME=str(self.home), XDG_RUNTIME_DIR=str(run), LANG="en_US.UTF-8")
        with open(self.home / "app.log", "ab") as output:
            self.process = subprocess.Popen(
                [self.options.app, "--size", f"{SIZE[0]}x{SIZE[1]}"],
                env=env, stdout=output, stderr=output, start_new_session=True,
            )
        self.window = until("a window", self.find)
        until("the end of the look for 0.22.5", lambda: self.state("web").get("finished"))
        self.still()

    def find(self):
        if self.process.poll() is not None:
            sys.exit(f"the app ended with {self.process.returncode}")
        found = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(self.process.pid)],
                               capture_output=True, text=True, check=False).stdout.split()
        for window in found:
            shape = tool("xdotool", "getwindowgeometry", "--shell", window).decode().split()
            if f"WIDTH={SIZE[0]}" in shape:
                tool("xdotool", "windowmove", window, 0, 0)
                return window
        return None

    def still(self):
        """Waits until the window shows the same twice, a second apart."""
        last = [None]

        def same():
            now = tool("import", "-window", self.window, "rgb:-")
            before, last[0] = last[0], now
            time.sleep(0.5)
            return before == now

        until("a window at rest", same)

    def picture(self, name):
        tool("import", "-window", self.window, self.options.out / f"{self.name}-{name}.png")

    def click(self, place):
        tool("xdotool", "mousemove", "--window", self.window, *place)
        tool("xdotool", "click", 1)

    def command(self, words):
        tool("xdotool", "windowfocus", "--sync", self.window)
        tool("xdotool", "key", "ctrl+k")
        # A blinking caret never rests.
        time.sleep(2)
        tool("xdotool", "type", "--delay", 30, words)
        time.sleep(2)
        self.picture("command")
        tool("xdotool", "key", "Return")

    def state(self, source):
        try:
            return json.loads((self.folder / "takeover.json").read_text("utf-8"))[source]
        except (OSError, ValueError, KeyError):
            return {}

    def drafts(self):
        return sorted(path.name for part in ("drafts", "recovery") for path in (self.folder / part).glob("*.fig"))

    def stop(self):
        if self.process and self.process.poll() is None:
            os.killpg(self.process.pid, signal.SIGTERM)
            try:
                self.process.wait(timeout=20)
            except subprocess.TimeoutExpired:
                os.killpg(self.process.pid, signal.SIGKILL)
                self.process.wait(timeout=20)

    def has_everything(self):
        until("the end of the import", lambda: self.state("beta").get("finished"))
        self.still()
        self.picture("after")
        here = files(self.folder)
        for name, digest in self.before.items():
            if name.endswith(".fig") and here.get(name) != digest:
                sys.exit(f"{self.name}: {name} is not here as it was")
        was = json.loads((self.beta / "local-storage.json").read_text("utf-8"))
        now = json.loads((self.folder / "local-storage.json").read_text("utf-8"))
        other = [key for key in was if now.get(key) != was[key]]
        if other:
            sys.exit(f"{self.name}: these settings are not as they were: {other}")
        log(f"{self.name}: {len(self.drafts())} documents and {len(was)} settings are here")

    def asks_nothing(self):
        self.stop()
        held = self.drafts(), self.state("beta")
        self.start()
        self.picture("next-start")
        self.click(IMPORT)
        time.sleep(5)
        if (self.drafts(), self.state("beta")) != held:
            sys.exit(f"{self.name}: the next start offered the beta again")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--app", required=True)
    parser.add_argument("--data", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    options = parser.parse_args()
    options.out = options.out.resolve()
    options.out.mkdir(parents=True, exist_ok=True)
    people = [Person("import", options), Person("not-now", options)]
    if not any(name.endswith(".fig") for name in people[0].before):
        sys.exit(f"{options.data} has no document")
    try:
        person = people[0]
        person.start()
        person.picture("offer")
        if person.drafts():
            sys.exit("the beta came without being asked for")
        person.click(IMPORT)
        person.has_everything()
        person.asks_nothing()

        person = people[1]
        person.start()
        person.click(NOT_NOW)
        until("the answer", lambda: person.state("beta").get("offered"))
        time.sleep(5)
        if person.drafts():
            sys.exit("Not now copied documents")
        person.asks_nothing()
        person.command(COMMAND)
        person.has_everything()
    finally:
        for person in people:
            person.stop()
    for person in people:
        if files(person.beta) != person.before:
            sys.exit(f"{person.name}: the beta's own files changed")
    log("the beta is offered once, imported when asked, by the card and by the command, and left as it was")


if __name__ == "__main__":
    main()
