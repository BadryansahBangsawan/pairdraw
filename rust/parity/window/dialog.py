"""What the Mac app does while a dialog of the system is open: runs `desktop/packaging/macos/check-dialog.mjs` on the app
below a folder, and takes a sample of the app's threads while a dialog is up.

    python dialog.py [--motion] [--key] <folder with the app>

`--motion` switches "Reduce motion" of the system off first, with which an agent's label does not pulse. `--key` opens the
dialog with Command+O in place of the menu.
"""

import glob
import os
import pathlib
import subprocess
import sys
import threading
import time

DESKTOP = pathlib.Path(__file__).resolve().parents[2] / "desktop"
SAID = pathlib.Path(os.environ.get("SAID", "."))
CHECK = DESKTOP / "packaging/macos/check-dialog.mjs"
MENU = """'click menu item "Open…" of menu 1 of menu bar item "File" of menu bar 1'"""


def said(*command):
    done = subprocess.run(command, capture_output=True, text=True)
    return (done.stdout + done.stderr).strip()


def reduced():
    script = 'ObjC.import("AppKit"); $.NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion'
    return said("osascript", "-l", "JavaScript", "-e", script)


def samples(stop):
    """A sample of the app every three seconds, and how often the display clock is in it."""
    turn = 0
    while not stop.wait(3):
        found = said("pgrep", "-x", "pairdraw-desktop").split()
        if not found:
            continue
        turn += 1
        file = SAID / f"sample-{turn}.txt"
        said("sample", found[0], "1", "-mayDie", "-file", str(file))
        text = file.read_text(errors="replace") if file.exists() else ""
        lines = text.splitlines()
        clock = [line for line in lines if "DisplayLink" in line or "tick:" in line]
        print(time.strftime("%T"), "sample", turn, "in a dialog:", "runModal" in text, "display clock:", len(clock), flush=True)
        for line in clock[:4]:
            print("   ", line.strip()[:160], flush=True)


def main():
    options, folder = sys.argv[1:-1], sys.argv[-1]
    print("reduce motion:", reduced(), flush=True)
    if "--motion" in options:
        print(said("defaults", "write", "com.apple.universalaccess", "reduceMotion", "-bool", "false"), flush=True)
        time.sleep(1)
        print("reduce motion:", reduced(), flush=True)
    check = CHECK
    if "--key" in options:
        text = CHECK.read_text()
        assert text.count(MENU) == 1
        check = CHECK.with_name("check-dialog-key.mjs")
        check.write_text(text.replace(MENU, """'keystroke "o" using command down'"""))
    stop = threading.Event()
    watcher = threading.Thread(target=samples, args=(stop,))
    watcher.start()
    app = glob.glob(folder + "/*.app/Contents/MacOS/pairdraw-desktop")[0]
    code = subprocess.call(["node", str(check), app, str(DESKTOP.parent / "parity/fixtures/gold-preview.fig")])
    stop.set()
    watcher.join()
    sys.exit(code)


main()
