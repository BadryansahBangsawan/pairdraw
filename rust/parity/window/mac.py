"""The Mac app as a person downloads it: opened by the system, driven through its own menus.

    python3 mac.py <folder with the .app>

Writes pictures and what the menus hold to $SAID. $SHOW prints the pictures into the log too, small.
"""

import base64
import os
import plistlib
import subprocess
import sys
import time
from pathlib import Path

SAID = Path(os.environ.get("SAID", "."))
ROOT = Path(__file__).resolve().parents[3]
PROBLEMS = []


def run(*command, check=True):
    done = subprocess.run(command, capture_output=True, text=True, timeout=120)
    if check and done.returncode:
        raise RuntimeError(f"{command[0]}: {done.stderr.strip()}")
    return done.stdout.strip()


def events(script):
    process = f"(first process whose unix id is {pid()})"
    return run("osascript", "-e", f'tell application "System Events" to tell {process} to {script}')


def pid():
    found = run("pgrep", "-n", "-f", str(PROGRAM), check=False)
    if not found:
        raise RuntimeError("the app does not run")
    return int(found)


def until(what, done, seconds=60):
    started = time.monotonic()
    while time.monotonic() - started < seconds:
        try:
            if done():
                print(f"{what}: {time.monotonic() - started:.1f} s", flush=True)
                return True
        except RuntimeError:
            pass
        time.sleep(0.25)
    problem(f"never: {what}")
    return False


def problem(text):
    PROBLEMS.append(text)
    print(f"PROBLEM {text}", flush=True)


def shot(name):
    path = SAID / f"{name}.png"
    run("screencapture", "-x", str(path))
    if os.environ.get("SHOW"):
        small = SAID / f"{name}.jpg"
        run("sips", "-Z", "1100", "-s", "format", "jpeg", "-s", "formatOptions", "45", str(path), "--out", str(small))
        print(f"PICTURE {name} {base64.b64encode(small.read_bytes()).decode()}", flush=True)
        small.unlink()


def names(what):
    return [name.strip() for name in events(f"get name of {what}").split(", ")]


def memory():
    said = run("footprint", str(pid()), check=False)
    line = next((line for line in said.splitlines() if "Footprint:" in line), "footprint said nothing")
    print(line.strip(), flush=True)


def application_menu():
    """The entry stands below About when the menu is open, and its command answers."""
    events("click menu bar item 2 of menu bar 1")
    time.sleep(1)
    shot("menu-application")
    entries = names("every menu item of menu 1 of menu bar item 2 of menu bar 1")
    print("application menu:", entries, flush=True)
    at = next((at for at, name in enumerate(entries) if name.startswith("Check for Updates")), None)
    if at is None or not entries[at - 1].startswith("About"):
        problem("Check for Updates… does not stand below About")
        run("osascript", "-e", 'tell application "System Events" to key code 53')
        return
    events(f"click menu item {at + 1} of menu 1 of menu bar item 2 of menu bar 1")
    time.sleep(1)
    shot("check-for-updates")


def menus():
    """Every menu with its entries; `*` marks what is grey."""
    for at, title in enumerate(names("every menu bar item of menu bar 1")[1:], 2):
        menu = f"menu 1 of menu bar item {at} of menu bar 1"
        entries = names(f"every menu item of {menu}")
        enabled = events(f"get enabled of every menu item of {menu}").split(", ")
        marked = [name if on == "true" else f"{name}*" for name, on in zip(entries, enabled)]
        print(f"menu {title}: {marked}", flush=True)


def agent():
    """The way `native-hand-check.md` connects an agent: the key from the app's own file, then its address."""
    # Never into the log: the shell reads the key and curl gets it on its input.
    ask = r"""
      set -e
      key=$(plutil -extract authToken raw "$HOME/Library/Application Support/engineer.badry.pairdraw.native/mcp.json")
      [ -n "$key" ]
      printf 'header = "Authorization: Bearer %s"\n' "$key" | curl -sS --max-time 20 -K - http://127.0.0.1:7600/mcp \
        -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' \
        -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"window-check","version":"1"}}}'
    """
    answer = run("bash", "-c", ask)
    print("an agent by address:", answer[:300], flush=True)
    if '"serverInfo"' not in answer:
        problem("an agent cannot connect by address")


def main():
    copy = SAID / "gold-preview.fig"
    copy.write_bytes((ROOT / "rust/parity/fixtures/gold-preview.fig").read_bytes())
    # The system's own way, as from the Finder; a downloaded app has the mark of the browser.
    run("xattr", "-dr", "com.apple.quarantine", str(APP), check=False)
    run("open", "--stdout", str(WORDS), "--stderr", str(WORDS), "-a", str(APP), str(copy))
    until("a window", lambda: events("get name of window 1") is not None)
    until("the document", lambda: "gold-preview" in events("get name of window 1"))
    time.sleep(5)
    print("window:", events("get {name, position, size} of window 1"), flush=True)
    shot("document")
    # The whole page, then its layers from near.
    events('keystroke "1" using shift down')
    time.sleep(3)
    shot("whole-page")
    memory()
    agent()
    menus()
    application_menu()
    # A key of the app, then the system's own way out.
    events('keystroke "n" using command down')
    time.sleep(3)
    shot("new-design")
    memory()
    events('keystroke "q" using command down')
    until("quit", lambda: not run("pgrep", "-f", str(PROGRAM), check=False), 20)
    for report in Path.home().glob("Library/Logs/DiagnosticReports/*airdraw*"):
        problem(f"a crash report: {report.name}")
        (SAID / report.name).write_bytes(report.read_bytes())


WORDS = SAID.resolve() / "app.log"
APP = next(Path(sys.argv[1]).glob("*.app"))
PROGRAM = APP / "Contents/MacOS" / plistlib.loads((APP / "Contents/Info.plist").read_bytes())["CFBundleExecutable"]
try:
    main()
except Exception as error:  # noqa: BLE001 (whatever it was, the picture says more)
    problem(repr(error))
    shot("at-the-problem")
if WORDS.exists():
    print("the app said:", WORDS.read_text(errors="replace")[:20000], flush=True)
sys.exit(bool(PROBLEMS))
