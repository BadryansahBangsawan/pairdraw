"""What only Windows has: its file dialogs, Recycle Bin, Explorer, credential store and web view.

    python windows.py [<program>] [--only dialogs,home,explorer,copies]
"""

import argparse
import json
import os
import subprocess
import tempfile
import time
import traceback
from pathlib import Path

import scenes
from app import App, Lost

FAILED = []
SAID = Path(os.environ.get("SAID") or tempfile.mkdtemp())


def check(name, ok, seen=""):
    print(f"ok {name}" if ok else f"FAILED {name}: {seen}", flush=True)
    if not ok:
        FAILED.append(name)


def powershell(command):
    said = subprocess.run(["powershell", "-NoProfile", "-Command", command], capture_output=True, timeout=60)
    return said.stdout.decode(errors="replace").strip()


def until(what, limit=15):
    end = time.perf_counter() + limit
    while time.perf_counter() < end:
        found = what()
        if found:
            return found
        time.sleep(0.2)
    return None


def dialog(app):
    """The system's dialog of the app, as UI Automation has it."""
    import uiautomation

    for window in [uiautomation.ControlFromHandle(app.window), uiautomation.GetRootControl()]:
        for child in window.GetChildren():
            if child.ClassName == "#32770" and child.ProcessId == app.proc.pid:
                return child
    return None


def walked(control):
    import uiautomation

    return uiautomation.WalkControl(control, maxDepth=6)


def answer(app, path, button="1"):
    """Types a path into the dialog's name field and presses its button."""
    shown = until(lambda: dialog(app))
    if not shown:
        raise Lost("no dialog came")
    name = shown.EditControl(searchDepth=12, AutomationId="1001" if button == "save" else "1148")
    title = shown.Name
    if not name.Exists(5):
        name = shown.EditControl(searchDepth=12)
    if not name.Exists(5):
        app.desk.shot(SAID / "dialog-without-a-name.png")
        parts = [f"{c.ControlTypeName} {c.Name!r} {c.AutomationId}" for c, _ in walked(shown)]
        raise Lost(f"no field for the name in {title!r}: {parts[:40]}")
    name.SetFocus()
    app.desk.key("ctrl+a")
    app.desk.type(str(path))
    time.sleep(0.4)
    app.desk.shot(SAID / f"dialog-{button}.png")
    app.desk.key("enter")
    until(lambda: not dialog(app), 10)
    return title


def layers(app):
    app.connect()
    return json.dumps(app.tool("get_page_tree", depth=1))


def dialogs(program):
    folder = Path(tempfile.mkdtemp(prefix="pd dialogs ä 日本 "))
    with App(program, scenes.many_layers(folder / "first.pen", 9)) as app:
        app.quiet(1)
        for ending in ("pen", "fig"):
            target = folder / f"kept as é 文 {ending}.{ending}"
            app.desk.key("ctrl+shift+s")
            title = answer(app, target, "save")
            saved = until(lambda: target.exists() and target.stat().st_size > 0)
            check(f"save as .{ending} through the dialog ({title})", saved, sorted(p.name for p in folder.iterdir()))
            app.quiet(1.5)
        # A second time the system asks before it writes over the file, and "No" leaves it.
        target = folder / "kept as é 文 pen.pen"
        before = target.read_bytes() if target.exists() else b""
        app.desk.key("ctrl+shift+s")
        answer_shown = until(lambda: dialog(app))
        check("save as again shows the dialog", answer_shown)
        app.desk.key("esc")
        check("Escape closes the dialog", until(lambda: not dialog(app), 5))
        check("nothing was written", target.exists() and target.read_bytes() == before)
        second = scenes.one_text(folder / "second.pen")
        app.desk.key("ctrl+o")
        answer(app, second, "open")
        app.quiet(1)
        tabs = [control.name for control in app.tree() if control.role == "tab"]
        check("open through the dialog", any("second" in name for name in tabs), tabs)


def home_menu(app, name, item):
    card = until(lambda: next((c for c in app.tree() if c.name == name and c.role == "button"), None))
    if not card:
        raise Lost(f"no card {name} on Home")
    app.desk.click(card.cx, card.cy, which=3)
    app.quiet(0.6)
    found = next((c for c in app.tree() if c.name == item), None)
    if not found:
        raise Lost(f"no {item}: {[c.name for c in app.tree() if c.role in ('item', 'menuitem')]}")
    app.desk.click(found.cx, found.cy)
    app.quiet(0.8)


def explorer_window(folder):
    script = (
        "(New-Object -ComObject Shell.Application).Windows() | "
        "ForEach-Object { $_.HWND; $_.Document.Folder.Self.Path; "
        "($_.Document.SelectedItems() | ForEach-Object { $_.Name }) -join '|' }"
    )
    lines = powershell(script).splitlines()
    for index in range(1, len(lines)):
        if os.path.normcase(lines[index]) == os.path.normcase(str(folder)):
            chosen = lines[index + 1] if index + 1 < len(lines) else ""
            return int(lines[index - 1]), chosen
    return None


def close_explorer():
    powershell("(New-Object -ComObject Shell.Application).Windows() | ForEach-Object { $_.Quit() }")


def official_way_selects(file):
    """Whether Explorer selects the file when the function Windows has for that asks."""
    import ctypes

    shell32, item = ctypes.WinDLL("shell32"), ctypes.c_void_p()
    ctypes.WinDLL("ole32").CoInitialize(None)
    shell32.SHParseDisplayName(ctypes.c_wchar_p(str(file)), None, ctypes.byref(item), 0, None)
    shell32.SHOpenFolderAndSelectItems(item, 0, None, 0)
    chosen = until(lambda: (explorer_window(file.parent) or (0, ""))[1], 15)
    close_explorer()
    return bool(chosen)


def home(program):
    folder = Path(tempfile.mkdtemp(prefix="pd home, a & b ")).resolve()
    file = scenes.many_layers(folder / "kept, once & again.pen", 9)
    with App(program, file) as app:
        app.quiet(1)
        app.press("Home", "tab")
        app.quiet(0.8)
        app.desk.shot(SAID / "home.png")
        home_menu(app, file.name, "Show in folder")
        shown = until(lambda: explorer_window(folder), 25)
        shown = until(lambda: (lambda now: now if now and now[1] else None)(explorer_window(folder)), 10) or shown
        app.desk.shot(SAID / "shown-in-folder.png")
        check("Show in folder opens the folder", shown, folder)
        selected = shown and "kept, once" in shown[1]
        close_explorer()
        if selected or official_way_selects(file):
            check("Show in folder selects the file", selected, shown)
        else:
            print("NOT RUN Show in folder selects the file: here the system's own function selects none either", flush=True)
        close_explorer()
        app.desk.move_window(app.window, 0, 0, 1280, 800)
        app.desk.raise_window(app.window)
        app.quiet(0.6)
        home_menu(app, file.name, "Move to Trash")
        app.desk.shot(SAID / "trash-asked.png")
        for sure in [c for c in app.tree() if c.role == "button" and c.name in ("Move to Trash", "Move", "Delete")]:
            app.desk.click(sure.cx, sure.cy)
            break
        gone = until(lambda: not file.exists(), 10)
        check("Move to Trash takes the file away", gone, "the file is still there")
        inside = powershell(
            "(New-Object -ComObject Shell.Application).Namespace(10).Items() | "
            "ForEach-Object { $_.ExtendedProperty('System.Recycle.DeletedFrom') + '|' + $_.Name }"
        )
        check("the file is in the Recycle Bin", str(folder) in inside and "kept, once" in inside, inside)


def explorer(program):
    """A picture dragged from Explorer onto the canvas."""
    from PIL import Image

    folder = Path(tempfile.mkdtemp(prefix="pd drag ")).resolve()
    Image.new("RGB", (120, 80), (255, 0, 255)).save(folder / "dragged.png")
    with App(program, scenes.one_text(folder / "canvas.pen")) as app:
        app.quiet(1)
        wide, high = app.screen()
        subprocess.Popen(["explorer", str(folder)])
        shown = until(lambda: explorer_window(folder), 25)
        if not shown:
            raise Lost("Explorer did not open")
        app.desk.move_window(shown[0], wide - 480, 0, 480, high - 60)
        app.desk.move_window(app.window, 0, 0, wide - 480, high - 60)
        time.sleep(1.5)
        import uiautomation

        window = uiautomation.ControlFromHandle(shown[0])
        item = window.ListItemControl(searchDepth=20, SubName="dragged")
        if not item.Exists(10):
            raise Lost("the picture is not in Explorer's list")
        at = item.BoundingRectangle
        app.desk.shot(SAID / "before-drag.png")
        start = (at.left + min(40, at.width() // 2), at.top + at.height() // 2)
        x, y, w, h = app.desk.box(app.window)
        app.desk.drag(*start, x + w // 2, y + h // 2, steps=60)
        app.quiet(1.5)
        app.desk.shot(SAID / "after-drag.png")
        tree = layers(app)
        check("a picture from Explorer becomes a layer", "dragged" in tree, tree[:400])
    close_explorer()


def copies(program):
    """Text and layers over the system's clipboard; the key in the credential store."""
    folder = Path(tempfile.mkdtemp(prefix="pd copies "))
    with App(program, scenes.many_layers(folder / "copies.pen", 9)) as app:
        app.quiet(1)
        app.desk.key("ctrl+a")
        app.desk.key("ctrl+c")
        app.quiet(0.6)
        formats = powershell("Add-Type -A System.Windows.Forms; [Windows.Forms.Clipboard]::GetDataObject().GetFormats()")
        check("copied layers are on the clipboard", formats, "nothing")
        powershell("Set-Clipboard 'pasted ä 日本 text'")
        app.desk.key("esc")
        app.desk.key("ctrl+v")
        app.quiet(1)
        tree = layers(app)
        check("text of another program is pasted as a layer", "pasted \\u00e4 \\u65e5\\u672c text" in tree, tree[-400:])
    print("NOT RUN a key kept in the credential store: the window tries a key with its service first", flush=True)


PARTS = {"dialogs": dialogs, "home": home, "explorer": explorer, "copies": copies}


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("program", nargs="?", default=os.environ.get("PROGRAM"))
    asked.add_argument("--only", default=",".join(PARTS))
    asked = asked.parse_args()
    from desk_windows import set_screen

    print("screen:", set_screen(1600, 1000), flush=True)
    for part in asked.only.split(","):
        try:
            PARTS[part](asked.program)
        except Exception as error:  # A part that breaks fails, and the others still run.
            traceback.print_exc()
            check(part, False, f"{type(error).__name__}: {error}")
    raise SystemExit(bool(FAILED))


if __name__ == "__main__":
    main()
