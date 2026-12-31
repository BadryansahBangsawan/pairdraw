"""Which findings of the owner's list happen in the installed app, driven through its real window.

    python findings_ui.py [--only C4,C6] <program, on macOS the folder with the app>

Every item is one function. It first proves that it reached the place, then says `happens`, `not here` or
`cannot test: <why>` with what it measured. The last lines are a table, `RESULT <item> <system> <verdict> <facts>`, which
also goes to $SAID/findings.json. $SHOW prints the pictures into the log, small. The program ends with 1 when an item
happens and with 2 when one could not be tested, so only a run that saw every item right is green.
"""

import argparse
import base64
import contextlib
import io
import json
import os
import re
import struct
import sys
import tempfile
import threading
import time
import traceback
from pathlib import Path

import findings_system as system
import scenes
from app import MAC, ROOT, WINDOWS, App, Lost
from findings_system import SYSTEM, until

SAID = Path(os.environ.get("SAID") or tempfile.mkdtemp())
HAPPENS, NOT_HERE = "happens", "not here"
ITEMS = {}
RUNNING = []
PROGRAM = None
FIRST_STEPS = "pairdraw:first-steps"
PREFERENCES = "pairdraw:preferences:v1"


# The names that all systems share here: a switch is a button, and words are words whatever a system calls them.
ROLES = {
    "checkbox": "button", "AXUnknown": "text", "CustomControl": "text", "AXGroup": "panel", "AXWindow": "frame", "AXSlider": "slider",
    "AXList": "list box", "AXIncrementor": "field", "list": "list box",
}  # fmt: skip


class Desktop(App):
    def tree(self):
        return [one._replace(role=ROLES.get(one.role, one.role)) for one in super().tree()]


class Unreached(Exception):
    """The place an item is about was not reached, so it says nothing about the item."""


def item(name, limit=480):
    def add(check):
        ITEMS[name] = (check, limit)
        return check

    return add


def reached(ok, what):
    if not ok:
        raise Unreached(what)
    return ok


def verdict(bad, facts):
    return (HAPPENS if bad else NOT_HERE), facts


# -- the app -----------------------------------------------------------------------------------------


@contextlib.contextmanager
def app_with(*files, home=None, stored=None, storage=True, steps=False, preferences=None, **how):
    """The app in a new home folder. `stored` is what its settings hold; `steps` leaves the first steps on."""
    home = Path(home or tempfile.mkdtemp(prefix="pdfind-")).resolve()
    home.mkdir(parents=True, exist_ok=True)
    env = how.pop("env", {})
    if storage:
        values = {} if steps else {FIRST_STEPS: "true"}
        # A new user starts with the left panel closed, and the checks press layers in it.
        values[PREFERENCES] = json.dumps({"workspace": {"layersOpen": True}} | (preferences or {}))
        file = home / "settings.json"
        if not file.exists():
            file.write_text(json.dumps(values | (stored or {})), encoding="utf-8")
        env = {"PAIRDRAW_DESKTOP_STORAGE": str(file)} | env
    app = Desktop(PROGRAM, *files, home=home, env=env, **how)
    RUNNING.append(app)
    try:
        if app.window:
            if WINDOWS:
                # Windows puts each new window further down, in the end under its taskbar, which then gets the clicks.
                app.desk.place_window(app.window, 60, 20)
            settle(app, 1)
            # The app makes the tree of its controls when it is first asked for it.
            reached(until(lambda: len(app.tree()) > 12, 20), "the app gives no controls")
        yield app
    except BaseException:
        if app.process.poll() not in (None, 0):
            words = app.said.read_text(errors="replace").splitlines()
            first = next((at for at, line in enumerate(words) if "panicked" in line or "fatal" in line.lower()), max(0, len(words) - 60))
            print("-- the app's own words:", *(line[:260] for line in words[max(0, first - 3) : first + 90]), sep="\n", flush=True)
        with contextlib.suppress(Exception):
            picture(app, "at-the-problem")
            tell(app)
        raise
    finally:
        with contextlib.suppress(Exception):
            app.kill()
        RUNNING.remove(app)


def tell(app):
    """What the tree of the controls holds, for the log of a machine nobody can look at."""
    held = [f"{one.role} {one.name!r} {one.x},{one.y} {one.w}x{one.h}" for one in app.tree() if one.name and one.w > 0]
    print(f"-- the tree in {NOW['item']}: {' | '.join(held)[:9000]}", flush=True)


def settle(app, still=0.5, limit=20):
    """Waits until the window rests, but goes on when something in it always moves."""
    try:
        app.quiet(still, limit=limit, blinks=True)
    except Lost:
        app.check_alive()


def picture(app, name, box=None):
    from PIL import Image

    path = SAID / f"{NOW['item']}-{name}-{SYSTEM}.png"
    app.shot(path)
    if os.environ.get("SHOW"):
        with Image.open(path) as whole:
            if box is None and app.window:
                x, y, w, h = app.desk.box(app.window)
                box = (x - 10, y - 30, x + w + 10, y + h + 10)
            part = whole.convert("RGB").crop(clipped(box, whole.size)) if box else whole.convert("RGB")
            part.thumbnail((900, 700))
            small = io.BytesIO()
            part.save(small, "JPEG", quality=45)
        print(f"PICTURE {path.stem} {base64.b64encode(small.getvalue()).decode()}", flush=True)
    return path


def clipped(box, size):
    x0, y0, x1, y1 = map(int, box)
    return max(0, x0), max(0, y0), min(size[0], x1), min(size[1], y1)


def pixels(app, box):
    """That part of the screen."""
    from PIL import Image

    path = SAID / "part.png"
    app.shot(path)
    with Image.open(path) as whole:
        return whole.convert("RGB").crop(clipped(box, whole.size))


def named(app, *words, role=None):
    """The controls whose name holds one of the words."""
    found = [one for one in app.tree() if role is None or one.role == role]
    return [one for one in found if any(word.lower() in one.name.lower() for word in words)]


def layer(app, name):
    """The row of a layer in the panel: its words, which stand in it on every system."""
    x, _, _, _ = app.desk.box(app.window)

    def look():
        found = [one for one in app.tree() if one.name == name and one.x < x + 300 and one.role == "text" and one.h > 0]
        # A page can have the name of its first layer and stands above it.
        return max(found, key=lambda one: one.y, default=None)

    return reached(until(look), f"no layer {name!r} in the panel")


def press_layer(app, name):
    row = layer(app, name)
    app.desk.click(row.x + 20, row.cy)
    settle(app)


def canvas_middle(app):
    x, y, w, h = app.desk.box(app.window)
    return x + w // 2, y + h // 2


def title(app):
    """The window's title as the system shows it."""
    frame = next((one for one in app.tree() if "Pairdraw" in one.name and one.role == "frame"), None)
    return reached(frame, "the window has no title").name


def command(app, words):
    """Runs a command from the search."""
    app.desk.key("ctrl+k")
    reached(until(lambda: app.has("Search commands", "field"), 8), "the search did not open")
    app.desk.type(words)
    settle(app)
    field = app.has("Search commands", "field")

    def look():
        same = [one for one in app.tree() if one.name.lower() == words.lower() and one.role != "field" and one.w > 0]
        return next((one for one in same if one.y > field.y + field.h and holds((field.x - 60, 0, field.w + 180, 9999), one)), None)

    found = until(look, 5)
    reached(found, f"no command {words!r}")
    app.desk.click(found.cx, found.cy)
    settle(app, 0.8)


def zoom(app):
    """What the button at the right bottom says, in percent."""
    x, y, w, h = app.desk.box(app.window)
    for one in app.tree():
        if one.role == "button" and re.fullmatch(r"\d+%", one.name) and one.cy > y + h * 0.8:
            return int(one.name[:-1]), one
    raise Unreached("no button with the zoom")


def tree_of(app, depth=6):
    return app.tool("get_page_tree", depth=depth)


def nodes_of(said):
    """Every layer in an answer of `get_page_tree`."""
    found = []

    def walk(part):
        if isinstance(part, dict):
            if part.get("id") and part.get("type"):
                found.append(part)
            for value in part.values():
                walk(value)
        elif isinstance(part, list):
            for value in part:
                walk(value)

    walk(said)
    return found


def new_folder():
    return Path(tempfile.mkdtemp(prefix="pdfind-files-")).resolve()


# -- C1: the window's buttons and the box of the tabs ------------------------------------------------


@item("C1", 900)
def window_buttons():
    return mac_buttons() if MAC else frame_and_tabs()


def mac_buttons():
    """The first button 34 px from the left, 20 px from one to the next, their middle 38 px from the top."""
    folder = new_folder()
    files = [scenes.many_layers(folder / "first.pen", 9), scenes.many_layers(folder / "second, with a longer name.pen", 9)]
    seen, wrong = [], []

    def look(when):
        time.sleep(1)
        at = system.window_buttons(app)
        words = ", ".join(f"({one.x:.0f},{one.y + one.h / 2:.0f})" for one in at)
        ok = all(abs(one.x - 34 - 20 * index) < 2 and abs(one.y + one.h / 2 - 38) < 2 for index, one in enumerate(at))
        seen.append(f"{when} {words}")
        if not ok:
            wrong.append(when)
        return ok

    # Not recorded at first, as the recording is one of the things that move them.
    with app_with(*files, wait=0) as app:
        app.window = reached(until(lambda: app.desk.window_of(app.process.pid), 60), "no window")
        time.sleep(5)
        app.connect()
        documents = app.tool("list_documents")["documents"]
        reached(len(documents) == 2, "two documents are not open")
        look("at the start")
        system.resize(app, 1240, 760)
        reached(look("after a resize"), f"not even a resize puts them in place: {seen}")
        before = title_of_mac(app)
        app.tool("document", action="activate", document_id=documents[0]["id"])
        look("after another tab came to the front")
        reached(title_of_mac(app) != before, "the title did not change")
        system.resize(app, 1200, 740)
        look("after a second resize")
        app.desk.watch(app.window)
        look("while the window is recorded")
        picture(app, "recorded", corner(app))
        with app_with(files[0], wait=0) as _:
            time.sleep(4)
        system.focus(app)
        look("after another window was in front")
        system.resize(app, 1160, 720)
        look("recorded, after a resize")
        app.tool("document", action="activate", document_id=documents[1]["id"])
        look("recorded, after another tab came to the front")
        # In full screen the system takes the buttons into its own bar; they must come back to their place.
        window = system.main_window(app)
        for on in (True, False):
            system.AX.AXUIElementSetAttributeValue(window, "AXFullScreen", on)
            reached(until(lambda: bool(system.ask(window, "AXFullScreen")) == on, 10), f"full screen does not turn {'on' if on else 'off'}")
            time.sleep(2)
        look("after full screen")
        picture(app, "title", corner(app))
    return verdict(wrong, f"expected (34,38), (54,38), (74,38); {'; '.join(seen)}")


def corner(app):
    x, y, _, _ = app.desk.box(app.window)
    return x - 10, y - 10, x + 500, y + 140


def title_of_mac(app):
    return system.ask(system.main_window(app), "AXTitle")


def frame_and_tabs():
    """The system draws the buttons here. They stay outside the content, and the box of the tabs keeps its place."""
    folder = new_folder()
    files = [scenes.many_layers(folder / "first.pen", 9), scenes.many_layers(folder / "second, with a longer name.pen", 9)]
    seen, wrong, places = [], [], []

    def look(when, percent):
        time.sleep(1)
        x, y, w, _ = app.desk.box(app.window)
        controls = app.tree()
        home = next((one for one in controls if one.name == "Home" and one.role == "tab"), None)
        right = next((one for one in controls if one.name == "More" and one.role == "button"), None)
        plus = next((one for one in controls if one.name == "New file" and one.role == "button"), None)
        reached(home and right and plus, f"no tabs {when}")
        ratio = percent / 100
        at = ((home.x - x) / ratio, (home.y - y) / ratio)
        size = home.w / ratio
        buttons = system.window_buttons(app)
        inside = [one for one in buttons if one.y + one.h > 1]
        beyond = [one for one in buttons if one.x + one.w > w + 24 * ratio]
        # The margin is 4 px less in a narrow window; a title never changes it.
        ok = any(abs(at[0] - left) <= 1.5 and abs(at[1] - top) <= 1.5 for left, top in ((24, 21), (20, 19)))
        ok = ok and abs(size - 34) <= 1.5 and (not when.endswith("another title") or at == places[-1])
        places.append(at)
        ok = ok and not inside and not beyond and plus.x + plus.w < right.x and right.x + right.w <= x + w
        seen.append(f"{when}: Home at ({at[0]:.0f},{at[1]:.0f}) {size:.0f} wide, buttons {[tuple(map(int, one)) for one in buttons]}")
        if not ok:
            wrong.append(when)

    untested = []
    for percent in (100, 125, 150):
        try:
            with system.scale(percent) if percent > 100 else contextlib.nullcontext({}):
                with app_with(*files, size=(1000, 620)) as app:
                    _, _, w, _ = app.desk.box(app.window)
                    reached(abs(w - 10 * percent) < 30, f"at {percent} % the window is {w} px wide")
                    look(f"{percent} %", percent)
                    app.connect()
                    documents = app.tool("list_documents")["documents"]
                    before = title(app)
                    app.tool("document", action="activate", document_id=documents[0]["id"])
                    settle(app)
                    reached(title(app) != before, "the title did not change")
                    look(f"{percent} %, another title", percent)
                    system.maximize(app)
                    settle(app, 1)
                    reached(app.desk.box(app.window)[2] > w + 50, "the window did not grow")
                    look(f"{percent} %, maximized", percent)
                    app.tool("document", action="activate", document_id=documents[1]["id"])
                    settle(app)
                    look(f"{percent} %, maximized, another title", percent)
                    picture(app, f"maximized-{percent}")
                    system.restore(app)
                    settle(app, 1)
                    look(f"{percent} %, back", percent)
        except (Lost, Unreached) as error:
            untested.append(f"{percent} %: {error}")
    if untested and not wrong:
        raise Unreached(f"{'; '.join(untested)}. Seen: {'; '.join(seen)}")
    return verdict(wrong, f"wrong {wrong or 'nowhere'}; {'; '.join(seen + untested)}")


# -- C2: what Home shows after a new design was left unsaved -------------------------------------------


@item("C2")
def draft_on_home():
    home = Path(tempfile.mkdtemp(prefix="pdfind-")).resolve()
    with app_with(home=home, storage=False) as app:
        system.focus(app)
        app.desk.key("ctrl+n")
        settle(app, 0.8)
        for skip in named(app, "Skip the first steps", role="button"):
            app.desk.click(skip.cx, skip.cy)
        settle(app)
        x, y = canvas_middle(app)
        app.desk.key("r")
        app.desk.drag(x - 120, y - 80, x + 120, y + 80)
        settle(app)
        drawn = [one for one in nodes_of(tree_of(app)) if one["type"] == "RECTANGLE"]
        reached(len(drawn) == 1, f"the rectangle was not drawn: {drawn}")
        app.tool("set_appearance", id=drawn[0]["id"], fill={"color": scenes.MARK})
        documents = app.tool("list_documents")["documents"]
        name = next((one["name"] for one in documents if one.get("active")), documents[0]["name"])
        time.sleep(3)
        settle(app)
        system.leave(app)
        reached(until(lambda: app.process.poll() is not None, 20), "the app did not end by itself")
        asked_nothing = app.process.poll()
    folder = [one for one in system.data_folder(home).glob("engineer.badry.pairdraw*/drafts/*")]
    reached(folder, f"no draft was kept: {[str(one) for one in home.rglob('*.json')][:8]}")
    with app_with(home=home, storage=False) as app:
        time.sleep(2)
        settle(app, 1)
        shot = picture(app, "home")
        controls = app.tree()
        texts = [one.name for one in controls if one.role == "text" and one.name.strip()]
        tabs = [(one.name, "selected" in one.states) for one in controls if one.role == "tab"]
        asks = any("What are we drawing" in one for one in texts)
        cards = [one for one in controls if name in one.name and one.role in ("button", "item", "AXCell") and one.w > 100]
        mark = scenes.mark_on_screen(shot)
        opened = name in " ".join(one for one, _ in tabs)
        drafts = next((one for one in controls if one.name.startswith("Drafts") and one.w > 0), None)
        where = "not found"
        later = None
        if drafts:
            app.desk.click(drafts.cx, drafts.cy)
            settle(app, 1.5)
            later = scenes.mark_on_screen(picture(app, "drafts"))
            there = [one.name for one in app.tree() if name in one.name]
            where = f"{'there' if there else 'missing'} with{'' if later else 'out'} its picture"
    good = opened or (cards and mark)
    reached(good or asks or "not found" != where, f"Home did not come: {texts[:12]}")
    facts = f"left with {asked_nothing}; draft {name!r}; the first view asks 'What are we drawing?': {asks}, shows its card: "
    facts += f"{bool(cards)}, its picture: {bool(mark)}, its tab: {opened}; under Drafts: {where}"
    return verdict(not good or (drafts and not later and not opened), facts)


# -- C3: two cards in one place ------------------------------------------------------------------------


@item("C3")
def cards_over_each_other():
    folder = new_folder()
    beta = folder / "beta"
    beta.mkdir()
    (beta / "local-storage.json").write_text(json.dumps({"pairdraw:theme": "dark"}))
    file = scenes.many_layers(folder / "one.pen", 9)
    with app_with(file, storage=False, env={"PAIRDRAW_TAKEOVER_BETA": str(beta)}) as app:
        shown = until(lambda: named(app, "from the beta"), 10)
        reached(shown, "the card about the beta did not come")
        controls = app.tree()
        step = next((one for one in controls if one.name == "Skip the first steps"), None)
        reached(step, "the first step does not show")
        hint = min((one for one in controls if holds(one, step) and one.name and one.w < 500), key=lambda one: one.w * one.h)
        about = [one for one in controls if "from the beta" in one.name or one.name in ("Import", "Not now")]
        box = min(one.x for one in about), min(one.y for one in about), max(one.x + one.w for one in about), max(one.y + one.h for one in about)
        picture(app, "cards")
        across = min(box[2], hint.x + hint.w) - max(box[0], hint.x)
        down = min(box[3], hint.y + hint.h) - max(box[1], hint.y)
        facts = f"words and buttons of the card about the beta {box}, the first step {hint.name!r} {hint[2:6]}"
        return verdict(across > 0 and down > 0, f"{facts}; they share {max(0, across)} x {max(0, down)} px")


def holds(outer, inner):
    if isinstance(outer, tuple) and not hasattr(outer, "role"):
        outer = system.Box(*outer)
    return (
        outer.x <= inner.x and outer.y <= inner.y and outer.x + outer.w >= inner.x + inner.w and outer.y + outer.h >= inner.y + inner.h
        and outer.w * outer.h > inner.w * inner.h
    )  # fmt: skip


# -- C4: the tabs a screen reader finds ------------------------------------------------------------------


@item("C4")
def tabs_for_a_screen_reader():
    folder = new_folder()
    names = [f"Document number {index}" for index in range(12)]
    files = [scenes.many_layers(folder / f"{name}.pen", 9) for name in names]
    with app_with(*files, size=(1000, 700)) as app:
        open_now = [one["name"] for one in app.tool("list_documents")["documents"]]
        reached(sorted(open_now) == sorted(names), f"open are {open_now}")
        settle(app)

        def tabs():
            return [one.name for one in app.tree() if one.role == "tab" and one.name.startswith("Document number")]

        first = tabs()
        reached(first, "no tab at all in the tree")
        picture(app, "tabs", corner(app)[:2] + (app.desk.box(app.window)[0] + 1010, corner(app)[3]))
        app.tool("document", action="activate", document_id=app.tool("list_documents")["documents"][0]["id"])
        settle(app, 1)
        second = tabs()
        missing = [name for name in names if name not in second or name not in first]
        facts = f"{len(names)} documents open; the tree has {len(first)} tabs with the last in front, {len(second)} with the first"
        return verdict(missing, f"{facts}; missing at one time: {missing}")


# -- C5: the keys the menus show ---------------------------------------------------------------------------


@item("C5")
def keys_in_the_menus():
    wanted = ("Layers Panel", "Design Panel", "Keyboard Shortcuts")
    control = ("Undo", "Rulers", "Zoom In")
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        if SYSTEM == "linux":
            found = linux_menu(app)
        else:
            found = system.menu_keys(app)
        named_so = {name: next((key for one, key in found.items() if one.rstrip("…. ") == name), None) for name in wanted + control}
        reached(any(named_so[name] for name in control), f"no entry shows a key: {named_so}; {len(found)} entries")
        gone = [name for name in wanted if named_so[name] is None]
        reached(not gone, f"the menu has no {gone}: {sorted(found)[:60]}")
        # The key works, so its place in the menu should name it.
        before = bool(app.has("Search layers"))
        app.desk.key("alt+1")
        settle(app)
        works = bool(app.has("Search layers")) != before
        empty = [name for name in wanted if not named_so[name]]
        others = sorted(name for name, key in found.items() if not key and name)
        facts = f"{named_so}; Alt+1 toggles the layers: {works}; without a key in the menu: {others}"
        return verdict(empty, facts)


def linux_menu(app):
    """The button beside "More" holds the menus; an entry's name ends with its key."""
    found = {}
    for group in ("Edit", "View", "Help"):
        app.press("Menu", "button")
        settle(app)
        app.press(group, "item")
        settle(app)
        controls = app.tree()
        panel = reached(next((one for one in controls if one.role == "panel" and one.name == group), None), f"no menu {group}")
        for entry in controls:
            if entry.role != "item" or not panel.x <= entry.cx <= panel.x + panel.w or entry.x < panel.x:
                continue
            words = [one for one in controls if one.role == "text" and one.name and entry.x <= one.x and one.y == entry.y]
            words = [one for one in words if one.x + one.w <= entry.x + entry.w]
            if words:
                name = min(words, key=lambda one: one.x).name
                found[name] = entry.name[len(name) :].strip()
        if group == "View":
            picture(app, "menu")
        for _ in range(3):
            app.desk.key("esc")
        settle(app)
    # This system has the list of the keys in the menu beside it.
    app.press("More", "button")
    settle(app)
    controls = app.tree()
    for one in controls:
        if one.role in ("item", "menuitem") and one.name.lower().startswith("keyboard shortcuts"):
            beside = [key.name for key in controls if key.role == "text" and key.name and key.y == one.y and holds(one, key)]
            found["Keyboard Shortcuts"] = " ".join(word for word in beside if word != one.name)
    app.desk.key("esc")
    settle(app)
    return found


# -- C6: the star of unsaved changes -------------------------------------------------------------------------


@item("C6")
def star_after_undo():
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9), preferences={"files": {"autosave": False}}) as app:
        system.focus(app)
        start = title(app)
        reached("*" not in start, f"the star is there from the start: {start}")
        press_layer(app, "Layer 4")
        where = position(app, "Layer 4")
        app.desk.key("right")
        app.desk.key("right")
        settle(app, 1)
        moved, at_once = position(app, "Layer 4"), title(app)
        changed = marks(app)
        reached(any(changed) and moved != where, f"no change shows: {changed}, {where} to {moved}")
        app.desk.key("ctrl+z")
        app.desk.key("ctrl+z")
        settle(app, 1)
        back = position(app, "Layer 4")
        reached(back == where, f"undo did not bring it back: {where}, {back}")
        end = marks(app)
        picture(app, "undone", corner(app))
        facts = f"star in the title, dot on the tab, dot for a screen reader: changed {changed}, all undone {end}; the title right after the change {at_once!r}"
        return verdict(any(end), facts)


def marks(app):
    """The star in the title and the dot on the tab. They are drawn anew when the pointer lets go, so it clicks first."""
    x, y, w, h = app.desk.box(app.window)
    app.desk.click(x + w // 2, y + int(h * 0.25))
    settle(app, 1)
    # The dot is read from the picture: a screen reader is not always told of it.
    tab = next(one for one in app.tree() if one.role == "tab" and one.name.startswith("one"))
    part = pixels(app, (tab.x, tab.y, tab.x + tab.w, tab.y + tab.h))
    orange = sum(1 for r, g, b in part.getdata() if r > 200 and 50 < g < 130 and b < 100)
    return "*" in title(app), orange > 10, bool(named(app, "Unsaved changes"))


def position(app, name):
    found = app.tool("find_nodes", name=name)["nodes"]
    one = app.tool("get_node", id=next(node["id"] for node in found if node["name"] == name), view="node", depth=0)
    one = one.get("node", one)
    return one.get("x"), one.get("y")


# -- C8: an agent asks while a dialog of the system is open ------------------------------------------------------


@item("C8", 700)
def agent_during_a_dialog():
    seen, wrong, untested = [], [], []

    def by_export(app):
        app.press("Export", "button")
        settle(app)
        go = [one for one in app.tree() if one.role == "button" and re.match(r"Export .+", one.name) and one.name != "Export page"]
        reached(go, "the export card has no button")
        app.desk.click(go[0].cx, go[0].cy)

    ways = {
        "Open": lambda app: app.desk.key("ctrl+o"),
        "Save As": lambda app: app.desk.key("ctrl+shift+s"),
        "Place Image": lambda app: app.press("Place image", "button"),
        "export": by_export,
    }
    for way, start in ways.items():
        try:
            one_dialog(way, start, seen, wrong)
        except Exception as error:  # The other dialogs still say something.
            traceback.print_exc()
            untested.append(f"{way}: {type(error).__name__}: {error}")
    if untested and not wrong:
        raise Unreached("; ".join(untested + seen))
    return verdict(wrong, "; ".join(seen + untested))


def one_dialog(way, start, seen, wrong):
    preferences = {"appearance": {"animations": "full"}, "files": {"autosave": False}}
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9), preferences=preferences) as app:
        app.connect("Agent of the check")
        app.tool("render", jsx='<Frame name="Drawn" w={200} h={100} bg="#1F3D2E" />', x=300, y=0)
        system.focus(app)
        before = system.dialogs(app)
        reached(not before, f"a dialog is open before: {before}")
        # The label moves while the agent works, so it starts right after a call.
        app.tool("render", jsx='<Frame name="Again" w={80} h={80} bg="#1F3D2E" />', x=600, y=0)
        frames = time.perf_counter()
        time.sleep(0.5)
        until_then = time.perf_counter()
        start(app)
        if not until(lambda: app.process.poll() is not None or system.dialogs(app), 20):
            raise Unreached("no dialog came")
        try:
            app.check_alive()
        except Lost as error:
            wrong.append(way)
            seen.append(f"{way}: {error}")
            return
        name = system.dialogs(app)
        time.sleep(1.5)
        moving = len(app.desk.frame_times(frames, until_then))
        picture(app, way.replace(" ", "-").lower(), (0, 0, 1600, 1000))
        answers, begin = [], time.perf_counter()
        for tool, arguments in (("list_documents", {}), ("render", {"jsx": '<Frame name="During" w={20} h={20} />'})):
            answers.append((tool, *timed(app, tool, arguments, 6)))
        during = len(app.desk.frame_times(begin, time.perf_counter()))
        still = system.dialogs(app)
        alive = app.process.poll() is None
        app.desk.key("esc")
        closed = until(lambda: not system.dialogs(app), 10)
        if not closed and alive:
            system_front_escape(app)
            closed = until(lambda: not system.dialogs(app), 5)
        after = timed(app, "list_documents", {}, 40)
        reached(still or not alive, "the dialog closed by itself")
        silent = [tool for tool, _, said in answers if said is None]
        words = ", ".join(f"{tool} {'no answer in ' if said is None else ''}{took:.1f} s{'' if said is None else ' ' + said[:90]}"
                          for tool, took, said in answers)  # fmt: skip
        ends = "alive" if app.process.poll() is None else f"ended with {app.process.poll()}"
        seen.append(f"{way} {name}: {words}; {moving} pictures in 0.5 s before, {during} while it was open; closed {closed}, then "
                    f"list_documents {after[0]:.1f} s {'no answer' if after[1] is None else 'ok'}, {ends}")  # fmt: skip
        # An answer that is an error is no work done.
        failed = [tool for tool, _, said in answers if said is not None and ('"isError": true' in said or "Error:" in said[:40])]
        if silent or failed or ends != "alive" or after[1] is None:
            wrong.append(way)
        reached(moving > 2 or way in wrong, f"the label did not move: {moving} pictures")


def system_front_escape(app):
    """A dialog that has not got the keyboard gets it by a click on its title."""
    if SYSTEM == "linux":
        number = int(system.dialogs(app)[0].split()[-1])
        window = app.desk.display.create_resource_object("window", number)
        x, y, w, _ = app.desk.box(window)
        app.desk.click(x + w // 2, y - 8)
    app.desk.key("esc")


def timed(app, tool, arguments, limit):
    """How long an agent waits, and the answer or nothing. Its own session, as one that waits holds the other."""
    said = []

    def ask():
        try:
            answer = app.rpc("tools/call", {"name": tool, "arguments": arguments}, timeout=limit)
            said.append(json.dumps(answer.get("result") or answer))
        except Exception as error:
            if app.process.poll() is not None or "timed out" not in str(error):
                said.append(f"{type(error).__name__}: {error}")

    begin = time.perf_counter()
    asking = threading.Thread(target=ask, daemon=True)
    asking.start()
    asking.join(limit + 1)
    return time.perf_counter() - begin, (said[0] if said else None)


# -- C9: Z held while another program comes to the front -------------------------------------------------------


@item("C9")
def zoom_key_and_another_program():
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        # A click on the empty canvas takes the keyboard from the panels.
        x, y, w, h = app.desk.box(app.window)
        empty = (x + w // 2, y + int(h * 0.25))
        app.desk.click(*empty)
        settle(app)

        def zooms():
            """Whether a click on the canvas zooms, which only the Zoom tool does."""
            before = zoom(app)[0]
            app.desk.click(*empty)
            settle(app, 0.8)
            after = zoom(app)[0]
            return before, after

        start = zooms()
        reached(start[0] == start[1], f"a click zooms from the start: {start}")
        app.desk.hold("z")
        time.sleep(0.5)
        app.desk.hold("z", False)
        settle(app)
        plain = zooms()
        reached(plain[0] == plain[1], f"Z held and let go in the app leaves the Zoom tool: {plain}")
        app.desk.hold("z")
        time.sleep(0.5)
        held = picture(app, "held")
        with system.another_program(app):
            app.desk.hold("z", False)
            time.sleep(0.5)
        system.focus(app)
        settle(app, 0.8)
        picture(app, "back")
        after = zooms()
        app.desk.key("v")
        settle(app)
        # The way itself is only proven when Z did choose the tool.
        app.desk.key("z")
        settle(app)
        tool = zooms()
        reached(tool[0] != tool[1], f"Z does not choose the Zoom tool here: {tool}; {held.name}")
        facts = f"zoom before and after a click: {start}, Z held and let go {plain}, let go in another program {after}, Z pressed {tool}"
        return verdict(after[0] != after[1], facts)


# -- C10: a page that is a line -------------------------------------------------------------------------------


@item("C10")
def divider_page():
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        app.tool("page", action="create", name="---")
        app.tool("page", action="create", name="After")
        settle(app, 1)
        after = app.find("After", "button")
        pages = [one for one in app.tree() if one.role == "button" and one.x == after.x and one.w == after.w and one.y < after.y]
        pages = [one for one in pages if one.name not in ("Pages",)]
        last = max((one for one in pages if one.name and "-" not in one.name), key=lambda one: one.y)
        x, y = after.cx, (last.y + last.h + after.y) // 2

        def menu():
            entries = ("Rename", "Delete")
            return sorted({one.name for one in app.tree() if one.role != "field" and one.name in entries})

        app.desk.click(after.cx, after.cy, which=3)
        settle(app)
        reached(menu(), "a right click on a common page opens no menu")
        app.desk.key("esc")
        settle(app)
        app.desk.click(x, y, which=3)
        settle(app)
        shown = menu()
        picture(app, "right-click", corner(app)[:3] + (app.desk.box(app.window)[1] + 420,))
        app.desk.key("esc")
        settle(app)

        def field():
            return [one.value for one in app.tree() if one.role == "field" and one.name == "Page name"]

        app.desk.click(x, y, times=2)
        settle(app)
        renames = field()
        app.desk.key("esc")
        settle(app)
        app.desk.click(after.cx, after.cy, times=2)
        settle(app)
        reached(field(), "a double click on a common page does not rename it")
        facts = f"the line at ({x},{y}) between {last.name!r} and 'After': right click shows {shown}, double click a field {renames}"
        return verdict(not shown or not renames, facts)


# -- C11: a zoom that was typed ----------------------------------------------------------------------------------


@item("C11")
def typed_zoom():
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)

        def write(number):
            percent, button = zoom(app)
            app.desk.click(button.cx, button.cy)
            settle(app)
            box = reached(until(lambda: app.has("Zoom options"), 5), "the menu of the zoom did not open")
            value = [one for one in app.tree() if one.name == f"{percent}%" and holds(box, one)]
            # The first row of the menu is the value to type.
            app.desk.click(*(value[0].cx, value[0].cy) if value else (box.x + 60, box.y + 27))
            settle(app)
            field = [one for one in app.tree() if one.role == "field" and one.name == "Zoom percentage"]
            reached(field, "no field for the zoom")
            app.desk.key("ctrl+a")
            app.desk.type(str(number))
            time.sleep(0.3)

        write(63)
        app.desk.key("enter")
        settle(app, 1)
        entered = zoom(app)[0]
        reached(entered == 63, f"Enter does not take the typed zoom: {entered}")
        for _ in range(2):
            app.desk.key("esc")
        settle(app)
        write(37)
        picture(app, "typed")
        x, y, w, h = app.desk.box(app.window)
        app.desk.click(x + w // 2, y + int(h * 0.25))
        settle(app, 1)
        outside = zoom(app)[0]
        return verdict(outside != 37, f"63 and Enter gives {entered} %, 37 and a click on the canvas gives {outside} %")


# -- C12: Escape while the view follows an agent ---------------------------------------------------------------------


@item("C12")
def escape_and_following():
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        app.connect("Agent of the check")
        app.tool("render", jsx='<Frame name="Drawn" w={200} h={100} bg="#1F3D2E" />', x=300, y=0)
        app.press("Follow", "button", wait=5)

        def follows():
            return bool([one for one in app.tree() if one.role == "button" and one.name == "Following"])

        reached(until(follows, 5), "pressing Follow does not follow")
        app.desk.key("esc")
        time.sleep(1.5)
        first = follows()
        picture(app, "after-escape")
        # Once more with the keyboard certainly on the canvas: a click there would itself end it, a layer's row does not.
        app.desk.key("esc")
        time.sleep(1)
        second = follows()
        stopped = None
        if second:
            app.press("Following", "button")
            time.sleep(1)
            stopped = not follows()
            reached(stopped, "not even the button stops it")
        return verdict(first, f"still following 1.5 s after Escape: {first}, after a second one: {second}; the button stops it: {stopped}")


# -- C13 and C14: comments -----------------------------------------------------------------------------------------


def comment_at(app, x, y):
    app.press("Comment", "button")
    settle(app)
    app.desk.click(x, y)
    return reached(until(lambda: writer(app), 8), "no field for a comment")


def writer(app):
    found = [one for one in app.tree() if one.role == "field" and one.name in ("Add a comment", "Reply")]
    return found[0] if found else None


@item("C13")
def new_line_in_a_comment():
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        x, y, w, h = app.desk.box(app.window)
        comment_at(app, x + int(w * 0.35), y + int(h * 0.25))
        seen = {}
        for keys in ("shift+enter", "ctrl+enter", "alt+enter") + (("super+enter",) if MAC else ()):
            app.desk.key("ctrl+a")
            app.desk.key("backspace")
            app.desk.type("one")
            app.desk.key(keys)
            app.desk.type("two")
            time.sleep(0.5)
            now = writer(app)
            seen[keys] = now.value if now else None
        picture(app, "field")
        reached(seen["shift+enter"] == "one\ntwo", f"not even Shift and Enter make a line: {seen}")
        wrong = [keys for keys, text in seen.items() if text != "one\ntwo"]
        return verdict(wrong, f"{seen}; no new line with {wrong}")


# A mark that Markdown reads, and the same letters behind backslashes, which it leaves as they are.
MARKDOWN = {
    "heading": (["# Heading"], r"\# Heading"),
    "quote": (["> quoted"], r"\> quoted"),
    "code block": (["```", "let a = 1", "```"], r"\`\`\`"),
    "table": (["| a | b |", "| - | - |", "| 1 | 2 |"], r"\| a \| b \|"),
    "check box": (["- [ ] todo"], r"- \[ \] todo"),
}


@item("C14", 700)
def markdown_in_a_comment():
    from PIL import ImageChops

    with app_with(scenes.many_layers(new_folder() / "one.pen", 1)) as app:
        system.focus(app)
        x, y, w, h = app.desk.box(app.window)
        count = 0

        def drawn(lines, name=None):
            """The first line of a message as it is drawn, in ink on its ground."""
            nonlocal count
            comment_at(app, x + int(w * 0.32) + 0 * count, y + int(h * 0.18) + 44 * count)
            count += 1
            for number, line in enumerate(lines):
                if number:
                    app.desk.key("shift+enter")
                app.desk.type(line, pause=20)
            time.sleep(0.4)
            app.desk.key("enter")
            sent = until(lambda: next((one for one in app.tree() if one.name == "Reply" and one.role == "field"), None), 8)
            reached(sent, f"{lines[0]!r} was not sent")
            settle(app, 0.8)
            panel = reached(app.has("Comment", "panel"), "no card of the comment")
            shown = [one for one in app.tree() if one.role == "text" and ": " in one.name and lines[0] in one.name and holds(panel, one)]
            reached(shown, f"the message {lines[0]!r} is not shown")
            if name:
                picture(app, name.replace(" ", "-"), (panel.x - 60, panel.y - 10, panel.x + panel.w + 10, panel.y + panel.h + 10))
            at = shown[0]
            part = pixels(app, (at.x + 38, at.y, at.x + at.w, at.y + 16))
            app.press("Close", "button", within=(panel.x, panel.y, panel.x + panel.w, panel.y + panel.h))
            settle(app)
            return part

        same = drawn([r"\# Heading"]), drawn([r"\# Heading"])
        reached(ink(same[0]) > 20, "the words of a message were not found in the picture")
        reached(not ImageChops.difference(*same).getbbox(), "the same message is drawn in two ways")
        raw, other = [], []
        for name, (lines, literal) in MARKDOWN.items():
            shown, letters = drawn(lines, name), same[0] if literal == r"\# Heading" else None
            if letters is None:
                letters = drawn([literal])
            difference = ImageChops.difference(shown, letters).convert("L").point(lambda value: 255 if value > 24 else 0)
            differs = sum(1 for value in difference.getdata() if value)
            (raw if differs < 0.1 * ink(letters) else other).append(f"{name} ({differs} of {ink(letters)} px differ)")
        return verdict(raw, f"drawn as its raw letters: {raw}; drawn otherwise: {other}")


def ink(part):
    ground = max(part.getcolors(1 << 20))[1]
    return sum(1 for one in part.getdata() if max(abs(a - b) for a, b in zip(one, ground)) > 60)


# -- C15: the selection after undo and redo ----------------------------------------------------------------------------


def chosen(app):
    return sorted(one["id"] for one in app.tool("selection", action="get")["selection"])


def whole(app):
    """The page with every place, colour and size."""
    page = next(one for one in app.tool("list_documents")["documents"] if one["active"])["current_page_id"]
    return json.dumps(app.tool("get_node", id=page, view="node", depth=4))


@item("C15", 480)
def selection_after_undo():
    seen, wrong = [], []

    def turn(app, what, run):
        before = chosen(app)
        reached(before, f"nothing is selected before {what}")
        old = whole(app)
        run()
        settle(app)
        done, new = chosen(app), whole(app)
        reached(new != old, f"{what} changed nothing")
        app.desk.key("ctrl+z")
        settle(app)
        undone = chosen(app)
        reached(whole(app) != new, f"undo of {what} changed nothing")
        app.desk.key("ctrl+shift+z")
        settle(app)
        again = chosen(app)
        reached(whole(app) == new, f"redo of {what} did not bring it back")
        seen.append(f"{what}: {len(before)} selected, {len(done)} after it, {len(undone)} after undo, {len(again)} after redo")
        return bool(done) and (undone != before or again != done)

    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        press_layer(app, "Layer 4")
        app.desk.key("ctrl+a")
        settle(app)
        reached(not turn(app, "an arrow key", lambda: app.desk.key("right")), f"even an arrow key loses it: {seen}")
        if turn(app, "Auto Arrange, Spread apart", lambda: command(app, "Spread apart")):
            wrong.append("Auto Arrange")
        picture(app, "arranged")
        app.desk.key("ctrl+z")
        settle(app)
        made = app.tool("render", jsx='<Frame name="Card" w={120} h={60} bg="#1F3D2E"><Rectangle name="Inner" w={20} h={20} bg="#FF00FF" /></Frame>',
                        x=0, y=400)  # fmt: skip
        card = nodes_of(made)[0]["id"] if nodes_of(made) else app.tool("find_nodes", name="Card")["nodes"][0]["id"]
        app.tool("component", action="create", ids=[card])
        main = next(one for one in nodes_of(tree_of(app)) if one["type"] == "COMPONENT")
        app.tool("component", action="instance", component_id=main["id"], x=300, y=400)
        copy = next(one for one in nodes_of(tree_of(app)) if one["type"] == "INSTANCE")
        app.tool("update_node", id=copy["id"], opacity=0.5)
        inside = app.tool("get_node", id=copy["id"], view="children")
        inner = [one["id"] for one in nodes_of(inside) if one["id"] != copy["id"]]
        reached(inner, f"the instance has nothing inside: {json.dumps(inside)[:200]}")
        app.tool("set_appearance", id=inner[0], fill={"color": "#00FFFF"})
        app.tool("selection", action="set", ids=[copy["id"]])
        settle(app)
        if turn(app, "Push Changes to Main Component", lambda: command(app, "Push changes to main component")):
            wrong.append("Push Changes to Main Component")
        picture(app, "pushed")
        return verdict(wrong, f"{'; '.join(seen)}; lost by {wrong}")


# -- C17: the slider of a font's axis --------------------------------------------------------------------------------------


@item("C17")
def axis_slider():
    with app_with(scenes.one_text(new_folder() / "words.pen")) as app:
        system.focus(app)
        app.tool("set_text", id=app.tool("find_nodes", name="Words")["nodes"][0]["id"], align_vertical="CENTER")
        press_layer(app, "Words")

        def slider():
            return next((one for one in app.tree() if one.role == "slider" and one.name == "Weight"), None)

        def number():
            field = next((one for one in app.tree() if one.role == "field" and one.name == "Weight"), None)
            digits = re.search(r"[\d.]+", str(field.value or "")) if field else None
            if digits:
                return float(digits.group())
            texts = [one for one in app.tree() if one.role == "text" and field and holds(field, one) and re.fullmatch(r"[\d.]+", one.name)]
            return float(texts[0].name) if texts else None

        reached(until(slider, 10), "the text shows no slider for its weight")
        # The slider takes no focus from a click, so it is reached with Tab from the field above it.
        at = slider()
        app.desk.click(at.x + at.w // 2, at.y - 34)
        settle(app)
        app.desk.key("tab")
        settle(app)
        start = number()
        steps = 4
        for _ in range(steps):
            app.desk.key("right")
            time.sleep(0.15)
        settle(app)
        moved = number()
        picture(app, "slider")
        reached(start is not None and moved == start + steps, f"the arrows do not reach the slider: {start}, {moved}")
        # Today Enter passes the slider by and opens the words on the canvas; Escape ends that.
        app.desk.key("enter")
        settle(app)
        picture(app, "enter")
        app.desk.key("esc")
        settle(app)
        if number() is None:
            press_layer(app, "Words")
        app.desk.key("ctrl+z")
        settle(app)
        once = number()
        undos = 1
        while number() != start and undos < steps + 2:
            app.desk.key("ctrl+z")
            settle(app)
            undos += 1
        reached(number() == start, f"undo does not lead back to {start}: {number()}")
        return verdict(undos > 1, f"{start:g}, four arrows and Enter {moved:g}, one undo {once:g}; {undos} undo steps for one change")


# -- B10: the layers panel that was closed in 0.22.5 ----------------------------------------------------------------------------


def crc32c(data):
    value = 0xFFFFFFFF
    for byte in data:
        value ^= byte
        for _ in range(8):
            value = (value >> 1) ^ (0x82F63B78 if value & 1 else 0)
    return value ^ 0xFFFFFFFF


def old_profile(folder, values):
    """What the webview of 0.22.5 kept: `localStorage` of its page, in the files of this system's webview."""
    if not WINDOWS:
        import sqlite3

        place = folder / "localstorage"
        place.mkdir(parents=True)
        with contextlib.closing(sqlite3.connect(place / "tauri_localhost_0.localstorage")) as kept:
            kept.execute("CREATE TABLE ItemTable (key TEXT UNIQUE ON CONFLICT REPLACE, value BLOB NOT NULL ON CONFLICT FAIL)")
            rows = [(key, value.encode("utf-16-le")) for key, value in values.items()]
            kept.executemany("INSERT INTO ItemTable VALUES (?, ?)", rows)
            kept.commit()
        return folder
    # A real profile of the tests, with these values written behind its own.
    import shutil

    shutil.copytree(ROOT / "rust/shared/webview-storage/tests/chromium/undone/Local Storage", folder / "Local Storage")

    def varint(number):
        out = bytearray()
        while number > 127:
            out.append(number & 127 | 128)
            number >>= 7
        return bytes(out + bytes([number]))

    batch = struct.pack("<QI", 100_000, len(values))
    for key, value in values.items():
        key, value = b"_http://tauri.localhost\0\x01" + key.encode("latin-1"), b"\x01" + value.encode("latin-1")
        batch += b"\x01" + varint(len(key)) + key + varint(len(value)) + value
    reached(len(batch) < 30_000, "too much for one record")
    crc = crc32c(b"\x01" + batch)
    masked = ((crc >> 15 | crc << 17) + 0xA282EAD8) & 0xFFFFFFFF
    with open(folder / "Local Storage/leveldb/000003.log", "ab") as log:
        log.write(struct.pack("<IHB", masked, len(batch), 1) + batch)
    return folder


@item("B10")
def closed_panel_comes_along():
    # `src/app/shell/side-panels.ts` keeps it in the preferences; `layout-storage.ts` only keeps widths.
    values = {
        PREFERENCES: json.dumps({"version": 1, "workspace": {"layersOpen": False}, "files": {"recentLimit": 37}}),
        "pairdraw:editor-layout": json.dumps({"layers": 300, "chat": 330}),
        "pairdraw:theme": "light",
    }
    folder = new_folder()
    file = scenes.many_layers(folder / "one.pen", 9)
    old = old_profile(folder / "old", values)
    home = Path(tempfile.mkdtemp(prefix="pdfind-")).resolve()
    with app_with(file, home=home, storage=False, env={"PAIRDRAW_TAKEOVER_FROM": str(old)}) as app:
        time.sleep(3)
        settle(app, 1)
        kept = until(lambda: next(system.data_folder(home).glob("engineer.badry.pairdraw*/local-storage.json"), None), 10)
        reached(kept, "the app keeps no settings")
        now = json.loads(kept.read_text(encoding="utf-8"))
        came = json.loads(now.get(PREFERENCES) or "{}")
        reached(came.get("files", {}).get("recentLimit") == 37, f"the settings of 0.22.5 did not come: {sorted(now)}")
        reached(app.desk.box(app.window)[2] >= 1200, "the window is so narrow that the app folds its panels away by itself")
        shown = bool(app.has("Search layers"))
        picture(app, "first-start")
        facts = f"recentLimit {came['files']['recentLimit']} and workspace {came.get('workspace')} came; the layers panel is open: {shown}"
        app.desk.key("alt+1")
        settle(app)
        reached(bool(app.has("Search layers")) != shown, "the panel does not follow its key, so it was not found")
        return verdict(shown, facts)


# -- B11: rich text from a page of the web --------------------------------------------------------------------------------------------


@item("B11")
def paste_of_a_page():
    html = (
        '<h1 style="color:#ff0000;font-size:40px">Title of the page</h1>'
        '<p style="color:#0000ff">Some <b>bold</b> words</p><div style="background:#00aa00;width:120px;height:40px"></div>'
    )
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        x, y, w, h = app.desk.box(app.window)
        app.desk.click(x + w // 2, y + int(h * 0.25))

        def paste(html):
            before = {one["id"] for one in nodes_of(tree_of(app))}
            if html:
                system.copy_rich(html, "Title of the page\nSome bold words")
            else:
                system.copy_rich("<p>plain</p>", "plain")
            time.sleep(0.5)
            begin = time.perf_counter()
            app.desk.key("ctrl+v")
            # The page is read beside the window, so its layers come a moment later.
            until(lambda: any(one["id"] not in before for one in nodes_of(tree_of(app))), 30)
            took = time.perf_counter() - begin
            settle(app, 1)
            return [one for one in nodes_of(tree_of(app)) if one["id"] not in before], took

        first, _ = paste(None)
        reached(first, "a paste brings nothing")
        fresh, took = paste(html)
        picture(app, "pasted")
        reached(fresh, "the paste of the page brings nothing")
        full = [app.tool("get_node", id=one["id"], view="node", depth=0, include_text_runs=True) for one in fresh[:8]]
        words = json.dumps(full).upper()
        coloured = "FF0000" in words or '"R": 1' in words and '"G": 0' in words
        kinds = [(one["type"], str(one.get("name"))[:30]) for one in fresh]
        plain = len(fresh) == 1 and fresh[0]["type"] == "TEXT"
        return verdict(plain or not coloured, f"{len(fresh)} new layers after {took:.1f} s {kinds[:8]}, with the page's red: {coloured}; {json.dumps(full[0])[:260]}")


# -- D2 and D3: Settings --------------------------------------------------------------------------------------------------------------------


def settings(app, page):
    if not app.has("Find a setting", "field"):
        app.desk.key("ctrl+,")
        reached(until(lambda: app.has("Find a setting", "field"), 8), "Settings did not open")
        settle(app)
    app.press(page, "tab", exact=True)
    settle(app, 0.8)
    window = reached(app.has("Settings", "panel"), "no window of Settings")
    search = app.has("Find a setting", "field")
    # The page is what stands to the right of its list.
    return window, search.x + search.w + 20


NUMBERS = (
    ("Files and recovery", ("recent",), "37", "1001", ("files", "recentLimit")),
    ("Canvas", ("One press",), "3.7", "1001", ("editing", "smallNudge")),
    ("Canvas", ("With Shift",), "37.5", "0", ("editing", "bigNudge")),
    ("Problem log", ("keep", "entries", "notes"), "777", "49", None),
)


@item("D2", 700)
def numbers_in_settings():
    seen, missing = [], []
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        stored = Path(app.env["PAIRDRAW_DESKTOP_STORAGE"])
        for page, words, good, bad, _ in NUMBERS:
            window, left = settings(app, page)

            def rows():
                """The controls of the row, on the page itself or in the list that opened from it."""
                return [one for one in app.tree() if one.x > left and holds(window, one)]

            combos = [one for one in rows() if one.role in ("combo", "field") and any(word.lower() in one.name.lower() for word in words)]
            reached(combos, f"{page} has no row {words}: {[one.name for one in rows() if one.role in ('combo', 'field')]}")
            row = combos[0]

            def field():
                near = [one for one in app.tree() if one.role == "field" and holds(window, one) and one.x > left and abs(one.cy - row.cy) < 60]
                return next(iter(near), None)

            found = field()
            choices = []
            if not found:
                before = {(one.name, one.x, one.y) for one in app.tree()}
                app.desk.click(row.cx, row.cy)
                settle(app)
                after = {(one.name, one.x, one.y): one for one in app.tree()}
                choices = list(dict.fromkeys(name for name, x, y in after if x > left and name and (name, x, y) not in before))
                # Only what the list brought: the page behind it has words such as "other" as well.
                own = [one for key, one in after.items() if key not in before and one.x > left and re.match("custom", one.name, re.I)]
                if own:
                    app.desk.click(own[0].cx, own[0].cy)
                    settle(app)
                found = field()
            if not found:
                missing.append(row.name)
                seen.append(f"{row.name!r}: no field, choices {choices}")
                picture(app, page.replace(" ", "-").lower())
                app.desk.key("esc")
                settle(app)
                continue

            def write(text, how):
                now = reached(field(), f"{row.name}: the field went")
                app.desk.click(now.cx, now.cy)
                app.desk.key("ctrl+a")
                app.desk.type(text)
                app.desk.key("enter") if how == "enter" else app.desk.click(window.x + 60, window.y + window.h - 30)
                settle(app, 1)
                return stored.read_text(encoding="utf-8")

            taken = write(good, "enter")
            words_before = {one.name for one in rows()}
            refused = write(bad, "enter")
            message = sorted({one.name for one in rows() if one.role == "text"} - words_before)
            picture(app, page.replace(" ", "-").lower() + "-refused")
            outside = write(good.replace("7", "6"), "outside")
            right = {
                "Enter keeps it": good in taken, "out of its limits stays out": refused == taken, "a message": bool(message),
                "a click outside keeps it": good.replace("7", "6") in outside,
            }  # fmt: skip
            seen.append(f"{row.name!r}: {right}, says {message[:2]}")
            if not all(right.values()):
                missing.append(row.name)
        return verdict(missing, f"no number can be typed for {missing}; {'; '.join(seen)}")


def fonts_kept(app):
    """What the page of the fonts says it keeps, as `12 fonts · 3.4 MB`: how many, and the words."""
    for one in app.tree():
        found = re.search(r"(\d+) fonts? · [\d.,]+ MB", one.name)
        if found:
            return int(found[1]), found[0]
    return None, "no count"


@item("D3", 700)
def downloaded_fonts_in_settings():
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        window, left = settings(app, "Fonts")
        there = [one for one in app.tree() if one.x > left and holds(window, one) and one.name.strip()]
        # A page longer than the window shows the rest after a turn of the wheel.
        app.desk.move(window.x + int(window.w * 0.65), window.y + window.h // 2)
        app.desk.wheel(-20)
        settle(app)
        there += [one for one in app.tree() if one.x > left and holds(window, one) and one.name.strip()]
        picture(app, "fonts")
        names = list(dict.fromkeys(one.name for one in there))
        reached(any("Google Fonts" in name for name in names), f"this is not the page of the fonts: {names[:20]}")
        buttons = {one.name for one in there if one.role == "button"}
        wanted = {
            "Refresh": r"refresh",
            "Clear cache": r"clear|remove|delete",
            "a download of the fallback fonts": r"fallback|pack|download (?!missing)",
        }
        gone = [name for name, words in wanted.items() if not any(re.search(words, one, re.I) for one in buttons)]
        if gone:
            return verdict(gone, f"missing {gone}; the page holds {names}")

        # The real services: the packs come, the window goes on meanwhile, and clearing takes them away again.
        def button(words):
            return next(one for one in app.tree() if one.role == "button" and one.x > left and re.search(words, one.name, re.I))

        def press(words):
            one = button(words)
            app.desk.click(one.cx, one.cy)

        before, slowest, begin = fonts_kept(app)[1], 0, time.perf_counter()
        press(r"download (?!missing)|fallback|pack")
        said = None
        while not said and time.perf_counter() - begin < 300:
            asked = time.perf_counter()
            app.tool("list_documents")
            slowest = max(slowest, time.perf_counter() - asked)
            said = next((one.name for one in app.tree() if re.search(r"fallback fonts", one.name, re.I)), None)
            time.sleep(0.2)
        took = time.perf_counter() - begin
        count, kept = fonts_kept(app)
        picture(app, "fonts-downloaded")
        press(r"clear|remove|delete")
        left_over = until(lambda: fonts_kept(app)[0] == 0 and fonts_kept(app)[1], 20)
        press(r"refresh")
        settle(app, 1)
        again = fonts_kept(app)[1]
        picture(app, "fonts-cleared")
        facts = (
            f"before {before}; {said!r} after {took:.0f} s, a call took {slowest:.2f} s at most; then {kept}; "
            f"cleared: {left_over}; after Refresh {again}"
        )
        good = said and "could not" not in said.lower() and count and left_over and again.startswith("0 ")
        return verdict(not good, facts)


# -- the run -----------------------------------------------------------------------------------------------------------------------------------

NOW = {"item": ""}


def run(name):
    check, limit = ITEMS[name]
    NOW["item"] = name
    begin = time.perf_counter()
    late = []

    def stop():
        late.append(True)
        for app in list(RUNNING):
            app.process.kill()

    watch = threading.Timer(limit, stop)
    watch.start()
    try:
        said, facts = check()
    except Exception as error:  # One item that breaks does not stop the others.
        traceback.print_exc()
        why = f"it took more than {limit} s" if late else str(error) if isinstance(error, (Unreached, Lost)) else repr(error)
        said, facts = f"cannot test: {why}", ""
    finally:
        watch.cancel()
    facts = " ".join(str(facts).split())
    print(f"-- {name} {said} in {time.perf_counter() - begin:.0f} s: {facts}", flush=True)
    return {"item": name, "system": SYSTEM, "verdict": " ".join(said.split()), "facts": facts}


def main(items):
    global PROGRAM
    asked = argparse.ArgumentParser()
    asked.add_argument("program", nargs="?", default=os.environ.get("PROGRAM"))
    asked.add_argument("--only", default=",".join(items))
    options = asked.parse_args()
    PROGRAM = options.program
    SAID.mkdir(parents=True, exist_ok=True)
    system.prepare()
    results = [run(name) for name in options.only.split(",")]
    print()
    for one in results:
        print(f"RESULT {one['item']} {one['system']} {one['verdict']} {one['facts']}", flush=True)
    (SAID / "findings.json").write_text(json.dumps(results, indent=1, ensure_ascii=False), encoding="utf-8")
    verdicts = [one["verdict"] for one in results]
    sys.exit(1 if HAPPENS in verdicts else 2 if any(one != NOT_HERE for one in verdicts) else 0)


if __name__ == "__main__":
    main(ITEMS)
