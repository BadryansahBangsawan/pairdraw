"""The parts the owner has never tried on a Mac: each opens, does its main work and closes.

    python findings_rest.py [--only MENU,PASTE] <program, on macOS the folder with the app>

Judged by the document, a written file or the clipboard, not by a picture. `not here` says that nothing is wrong,
`happens` that a part does not do its work. How it runs and what it prints is `findings_ui.py`.
"""

import base64
import contextlib
import functools
import http.server
import io
import json
import os
import re
import secrets
import subprocess
import threading
import time

import findings_system as system
import psutil
import scenes
from app import MAC, WINDOWS, Lost
from findings_mcp import MOST_LAID_OUT, STILL, Beat, Client, Pinger, keyring, png
from findings_ui import (
    HAPPENS, app_with, chosen, command, holds, item, main, named, new_folder, nodes_of, picture, pixels, press_layer, reached, settle, settings,
    timed, tree_of, until, verdict,
)  # fmt: skip

PARTS = {}


def part(name, limit=480):
    def add(check):
        @functools.wraps(check)
        def whole():
            try:
                return check()
            except Lost as error:
                # A part that ends the app does not do its work.
                if re.match(r"the app ended with -?[1-9]", str(error)):
                    return HAPPENS, f"the app crashed: {str(error)[:300]}"
                raise

        PARTS[name] = item(name, limit)(whole)
        return whole

    return add


def layers(app):
    return {one["id"]: one for one in nodes_of(tree_of(app))}


def result(seen):
    wrong = [what for what, ok in seen.items() if not ok]
    return verdict(wrong, f"does not work: {wrong or 'nothing'}; tried: {list(seen)}")


def entry(app, name):
    """An entry of a menu, found by its words, as its name can end with its key. They stand in a row with the same start."""
    shown = [one for one in app.tree() if one.w > 0 and one.role in ("item", "menuitem", "text") and one.name.startswith(name)]
    exact = [one for one in shown if one.name == name]
    return next((one for one in exact if any(holds(outer, one) for outer in shown)), None)


@part("CANVAS")
def drawing_at_the_start():
    """The layers of a file that is open from the start show by themselves, without a touch."""
    late = []
    for turn in range(6):
        with app_with(scenes.many_layers(new_folder() / "one.pen", 9), wait=0) as app:
            app.window = reached(until(lambda: app.desk.window_of(app.process.pid), 60), "no window")
            # Half of the starts are recorded, as in all other checks, which must not be what keeps the layers away.
            if turn % 2:
                app.desk.watch(app.window)
            begin = time.perf_counter()
            seen = until(lambda: mark(app), 12, 0.5)
            took = time.perf_counter() - begin
            after = ""
            if not seen:
                picture(app, f"empty-{turn}")
                x, y, w, h = app.desk.box(app.window)
                app.desk.move(x + w // 2, y + h // 3)
                app.desk.move(x + w // 2 + 40, y + h // 3 + 40)
                after = f", {'shown' if until(lambda: mark(app), 3, 0.5) else 'still nothing'} after the pointer moved"
                app.desk.click(x + w // 2, y + h // 3)
                after += f", {'shown' if until(lambda: mark(app), 5, 0.5) else 'still nothing'} after a click"
            late.append(f"{took:.1f} s{' recorded' if turn % 2 else ''}{'' if seen else ' and nothing' + after}")
    return verdict([one for one in late if "nothing" in one], f"the magenta layer shows after {late}")


def mark(app, colour=(255, 0, 255)):
    """The points of the magenta layer, or of another colour, on the screen."""
    shown = pixels(app, (0, 0, 9999, 9999))
    w, h = shown.size
    data = shown.load()
    return [(x, y) for x in range(0, w, 4) for y in range(0, h, 4) if all(abs(a - b) < 26 for a, b in zip(data[x, y], colour))]


@part("MENU")
def right_click():
    seen = {}
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        # The picture tells where the magenta layer is.
        x, y = middle_of_mark(app)

        def open_menu(what="Copy"):
            app.desk.click(x, y, which=3)
            settle(app)
            return entry(app, what)

        seen["opens"] = bool(open_menu())
        reached(seen["opens"], "no menu at a right click on a layer")
        picture(app, "open")
        reached([one["name"] for one in app.tool("selection", action="get")["selection"]] == ["Mark"], "the layer is not chosen")
        app.desk.key("esc")
        settle(app)
        seen["Escape closes it"] = entry(app, "Duplicate") is None
        before = layers(app)
        at = reached(open_menu("Duplicate"), "no entry Duplicate")
        app.desk.click(at.cx, at.cy)
        settle(app)
        fresh = [one for key, one in layers(app).items() if key not in before]
        seen["Duplicate"] = len(fresh) == 1 and entry(app, "Duplicate") is None
        app.desk.key("ctrl+z")
        settle(app)
        at = reached(open_menu("Copy"), "no entry Copy")
        app.desk.click(at.cx, at.cy)
        settle(app)
        before = layers(app)
        app.desk.click(x + 200, y + 200)
        app.desk.click(x + 200, y + 200, which=3)
        settle(app)
        at = reached(entry(app, "Paste here"), "no entry Paste here")
        app.desk.click(at.cx, at.cy)
        settle(app)
        seen["Copy, then Paste here"] = len(layers(app)) == len(before) + 1
        at = reached(open_menu("Delete"), "no entry Delete")
        before = layers(app)
        app.desk.click(at.cx, at.cy)
        settle(app)
        seen["Delete"] = len(layers(app)) == len(before) - 1
        open_menu()
        app.desk.click(x - 250, y - 200)
        settle(app)
        seen["a click beside it closes it"] = entry(app, "Duplicate") is None
    return result(seen)


def middle_of_mark(app):
    x, y, w, h = app.desk.box(app.window)
    # On macOS the layers wait for a click (CANVAS).
    app.desk.click(x + w // 2, y + h // 3)
    inside = until(lambda: mark(app), 15, 0.5)
    picture(app, "start")
    reached(inside, "the magenta layer does not show")
    return sum(x for x, _ in inside) // len(inside), sum(y for _, y in inside) // len(inside)


@part("PALETTE")
def search_of_commands():
    seen = {}
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)

        def field():
            return app.has("Search commands", "field")

        app.press("Search or run", "button", exact=False)
        settle(app)
        seen["its button opens it"] = bool(field())
        picture(app, "open")
        app.desk.key("esc")
        settle(app)
        seen["Escape closes it"] = not field()
        press_layer(app, "Mark")
        before = layers(app)
        command(app, "Duplicate")
        seen["a click runs a command"] = len(layers(app)) == len(before) + 1 and not field()
        app.desk.key("ctrl+k")
        reached(until(field, 5), "the key does not open it")
        app.desk.type("select all")
        settle(app)
        picture(app, "found")
        app.desk.key("enter")
        settle(app)
        seen["Enter runs the first"] = len(chosen(app)) == len(before) + 1 and not field()
    return result(seen)


@part("EXPORT")
def export_card():
    from PIL import Image

    seen, folder = {}, new_folder()
    with app_with(scenes.many_layers(folder / "one.pen", 9)) as app:
        system.focus(app)
        press_layer(app, "Mark")
        app.press("Export", "button")
        settle(app)

        def card():
            return next((one for one in app.tree() if one.role == "button" and re.match(r"Export .*(PNG|SVG|file|Mark)", one.name)), None)

        go = reached(card(), f"no button that exports: {[one.name for one in named(app, 'Export')]}")
        picture(app, "open")
        for kind, check in (("PNG", png_is_mark), ("SVG", svg_is_mark)):
            if not card():
                app.press("Export", "button")
                settle(app)
            app.press(kind, "button")
            settle(app)
            go = reached(card(), f"no button that exports {kind}")
            app.desk.click(go.cx, go.cy)
            reached(until(lambda: system.dialogs(app), 15), f"no dialog for {kind}")
            time.sleep(1.5)
            picture(app, f"dialog-{kind}", (0, 0, 1600, 1000))
            target = folder / f"out.{kind.lower()}"
            system.save_as(app, target)
            seen[f"{kind} ({go.name})"] = bool(until(lambda: target.exists() and target.stat().st_size > 0, 15)) and check(target, Image)
            settle(app, 1)
        if not card():
            app.press("Export", "button")
            settle(app)
        reached(card(), "the card does not open again")
        app.desk.key("esc")
        settle(app)
        seen["Escape closes it"] = not card()
    return result(seen)


def png_is_mark(path, image):
    with image.open(path) as shown:
        print(f"-- {path.name}: {shown.size}", flush=True)
        return shown.convert("RGB").getpixel((shown.width // 2, shown.height // 2)) == (255, 0, 255) and shown.width == shown.height


def svg_is_mark(path, _):
    words = path.read_text(encoding="utf-8")
    print(f"-- {path.name}: {words[:300]}", flush=True)
    return "<svg" in words and "ff00ff" in words.lower()


@part("VARIABLES")
def window_of_variables():
    seen = {}
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)

        def held():
            return json.dumps(app.tool("variables", action="list")), json.dumps(app.tool("variables", action="list_collections"))

        app.press("Open variables", "button")
        settle(app)
        reached(app.has("Create collection", "button"), "the window did not open")
        empty = held()
        app.press("Create collection", "button")
        settle(app)
        seen["a new collection"] = held()[1] != empty[1]
        app.press("Create variable", "button")
        settle(app)
        picture(app, "kinds")
        kind = reached(entry(app, "Color"), "no kinds of a variable to choose from")
        app.desk.click(kind.cx, kind.cy)
        settle(app)
        picture(app, "made")
        now = held()
        seen["a new variable"] = now[0] != empty[0]
        # The frame of the window has a button of that name too.
        x, y, w, h = app.desk.box(app.window)
        app.press("Close", "button", within=(x, y, x + w, y + h))
        settle(app)
        seen["closes"] = not app.has("Create variable", "button")
        # The card on the page counts it, and undo takes it away.
        print(f"-- {now}", flush=True)
        app.desk.key("ctrl+z")
        settle(app)
        seen["undo takes the variable away"] = held()[0] == empty[0]
    return result(seen)


@part("PASTE")
def paste_from_another_program():
    from PIL import Image

    seen = {}
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        x, y, w, h = app.desk.box(app.window)

        def paste(copy):
            app.desk.click(x + w // 2, y + int(h * 0.25))
            before = layers(app)
            copy()
            time.sleep(0.5)
            app.desk.key("ctrl+v")
            settle(app, 1)
            fresh = [one for key, one in layers(app).items() if key not in before]
            print(f"-- pasted: {[(one['type'], one['name']) for one in fresh]}", flush=True)
            return fresh

        fresh = paste(lambda: system.copy_text("Words from elsewhere"))
        seen["words"] = [one["type"] for one in fresh] == ["TEXT"] and "Words from elsewhere" in str(fresh)
        square = io.BytesIO()
        Image.new("RGB", (60, 30), (0, 200, 0)).save(square, "PNG")
        fresh = paste(functools.partial(system.copy_picture, square.getvalue()))
        size = [(one.get("w"), one.get("h")) for one in fresh]
        seen[f"a picture, {size}"] = len(fresh) == 1 and size == [(60, 30)]
        svg = '<svg xmlns="http://www.w3.org/2000/svg" width="50" height="40"><rect width="50" height="40" fill="#123456"/></svg>'
        fresh = paste(lambda: system.copy_text(svg))
        seen["an SVG in letters becomes layers"] = bool(fresh) and all(one["type"] != "TEXT" for one in fresh)
        picture(app, "pasted")
        # And back: what is copied here is words elsewhere.
        press_layer(app, "Words from elsewhere")
        app.desk.key("ctrl+c")
        time.sleep(1)
        there = app.desk.clipboard()
        seen["copied words reach another program"] = "Words from elsewhere" in there
        print(f"-- another program reads {there[:200]!r}", flush=True)
    return result(seen)


TOO_DEEP = f"{MOST_LAID_OUT} auto-layout frames"


def deep_page(count):
    """A page of boxes in one another, as a web page has them, with one text in the last."""
    return "".join(f'<div style="background:#{(at * 37) % 200 + 20:02X}8040;padding:1px">' for at in range(count)) + "Words inside" + "</div>" * count


@part("B14")
def paste_of_a_deep_page():
    """Boxes in one another come as layers, or past what can be laid out with a message, and never as one text."""
    wrong, facts = [], []
    # A box of its own each time, as a tree this deep must not slow the next paste down. The first is the control.
    for count in (5, 80, 400):
        with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
            system.focus(app)
            x, y, w, h = app.desk.box(app.window)
            app.desk.click(x + w // 2, y + int(h * 0.25))

            def all_of_them():
                return {one["id"]: one for one in nodes_of(tree_of(app, 2 * count + 10))}

            before = all_of_them()
            system.copy_rich(deep_page(count), "Words inside")
            time.sleep(0.5)
            begin = time.perf_counter()
            app.desk.key("ctrl+v")
            told = ""
            while time.perf_counter() - begin < 60:
                fresh = [one for key, one in all_of_them().items() if key not in before]
                told = told or next((one.name for one in app.tree() if TOO_DEEP in one.name), "")
                if fresh or told:
                    break
                time.sleep(0.3)
            took = time.perf_counter() - begin
            settle(app, 1)
            fresh = [one for key, one in all_of_them().items() if key not in before]
            picture(app, f"nested-{count}")
            kinds = [one["type"] for one in fresh]
            boxes = len(kinds) - kinds.count("TEXT")
            facts.append(f"{count} boxes in one another: {boxes} boxes and {kinds.count('TEXT')} texts after {took:.1f} s, told {told!r}")
            print(f"-- {facts[-1]}", flush=True)
            whole = boxes >= count and "Words inside" in str(fresh)
            if count == 5:
                reached(whole, f"not even a shallow page becomes layers: {facts}")
            # What the layout engine cannot lay out is refused with a message, as in 0.22.5, and leaves nothing.
            elif not whole and not (count > MOST_LAID_OUT and told and not fresh):
                wrong.append(count)
            app.check_alive()
    return verdict(wrong, f"neither layers nor the message at {wrong}; {'; '.join(facts)}")


@part("B15")
def keys_after_the_paste_of_a_page():
    """A hidden page reads what was copied from the web. The keyboard stays with the window: the next keys arrive."""
    facts = []
    with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
        system.focus(app)
        x, y, w, h = app.desk.box(app.window)
        app.desk.click(x + w // 2, y + int(h * 0.25))

        def ids():
            return {one["id"] for one in nodes_of(tree_of(app))}

        # The first is the control: words need no page.
        lost = []
        for what, copy in (
            ("words", lambda: system.copy_text("Plain words")),
            ("a page", lambda: system.copy_rich("<h1>Title</h1><p>Some <b>bold</b> words</p>", "Title")),
            ("another page", lambda: system.copy_rich("<h2>Second</h2><p>More <i>words</i></p>", "Second")),
        ):
            before = ids()
            copy()
            time.sleep(0.5)
            app.desk.key("ctrl+v")
            came = until(lambda: ids() - before, 30)
            time.sleep(1)
            app.desk.key("ctrl+z")
            gone = came and until(lambda: ids() == before, 10)
            picture(app, f"keys-{what.replace(' ', '-')}")
            facts.append(f"{what}: pasted {bool(came)}, taken back by the next keys {bool(gone)}")
            print(f"-- {facts[-1]}", flush=True)
            if not gone:
                lost.append(what)
                break
        reached("words" not in lost, f"the keys do not even reach a new window: {facts}")
    return verdict(lost, "; ".join(facts))


# Last, as macOS asks about the server for the page, and its question lies over the window.
PAGE = """<!doctype html><title>Page of the check</title><body style="margin:0;background:#ff00ff"><h1>Heading of the page</h1>
<button style="width:300px;height:80px" onclick="fetch('/pressed')">Press</button>"""


@contextlib.contextmanager
def pages(content, late=None):
    """A server of the check with one page, and what was asked of it. `late`: paths with the seconds until they are answered."""
    asked = []

    class Page(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            asked.append(self.path)
            time.sleep((late or {}).get(self.path, 0))
            # Who asked may be gone by now.
            with contextlib.suppress(ConnectionError):
                self.send_response(200)
                self.send_header("Content-Type", "text/html; charset=utf-8")
                self.end_headers()
                self.wfile.write(content.encode())

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        yield f"http://127.0.0.1:{server.server_port}/first", asked
    finally:
        server.shutdown()


def open_card(app):
    app.press("More", "button")
    settle(app)
    at = reached(entry(app, "Open the browser"), "no entry for the browser")
    app.desk.click(at.cx, at.cy)
    settle(app)


def open_page(app, address):
    """Writes the address into the card's field and gives the field."""
    field = app.find("Address", "field")
    app.desk.click(field.cx, field.cy)
    app.desk.key("ctrl+a")
    app.desk.type(address)
    app.desk.key("enter")
    return field


def press_row(app, name):
    """A row of the browser's card. The dock can have an entry of the same name on the left."""
    row = next((one for one in named(app, name) if one.x > app.desk.box(app.window)[0] + 500), None)
    reached(row, f"no row {name!r} on the card")
    app.desk.click(row.cx, row.cy)


@part("BROWSER")
def built_in_browser():
    seen = {}
    with pages(PAGE) as (address, asked):
        with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
            system.focus(app)
            open_card(app)
            field = open_page(app, address)
            seen["the page is asked for"] = bool(until(lambda: "/first" in asked, 30))
            seen["its title shows on the card"] = bool(until(lambda: named(app, "Page of the check"), 15))
            time.sleep(2)
            picture(app, "page", (0, 0, 1600, 1000))
            if not seen["its title shows on the card"]:
                return result(seen)
            # The page can lie over the card's left part; a click beside its button brings the app to the front.
            beside = app.find("Open", "button", within=(field.x, field.y - 20, field.x + 2 * field.w, field.y + 2 * field.h))
            app.desk.click(beside.x + beside.w + 6, beside.y - 12)
            settle(app)
            read = app.tool("browser", action="read_outline")
            seen["an agent reads the page"] = "Heading of the page" in json.dumps(read)

            def brings(what, press):
                before = layers(app)
                press()
                fresh = until(lambda: [one for key, one in layers(app).items() if key not in before], 20, 1) or []
                print(f"-- {what}: {[(one['type'], one['name']) for one in fresh]}", flush=True)
                return fresh

            fresh = brings("import", lambda: app.press("Import page", "button"))
            seen["Import page"] = any(one["type"] == "TEXT" and "Heading" in str(one.get("text")) for one in fresh)
            fresh = brings("screenshot", lambda: press_row(app, "Screenshot of the view"))
            seen["Screenshot of the view"] = len(fresh) == 1
            picture(app, "brought", (0, 0, 1600, 1000))
            app.press("Reload", "button")
            seen["Reload"] = bool(until(lambda: asked.count("/first") > 1, 15))
            card = app.find("Address", "field")
            close = [one for one in app.tree() if one.role == "button" and one.name == "Close" and abs(one.cy - card.cy) < 80]
            reached(close, "no button that closes the page")
            app.desk.click(close[0].cx, close[0].cy)
            time.sleep(2)
            try:
                app.tool("browser", action="read_outline")
                seen["Close ends the page"] = False
            except Exception as error:
                print(f"-- after Close an agent hears: {error}", flush=True)
                seen["Close ends the page"] = "browser window is not open" in str(error)
            app.desk.key("esc")
            settle(app)
            seen["Escape closes the card"] = not app.has("Address", "field")
            app.check_alive()
    return result(seen)


def waits(ping, beat, ask, rest=0):
    """What one call of an agent costs everybody else while it runs, and for at least `rest` seconds: how long the window
    stands still and how long another agent waits for the list of documents."""
    begin = time.perf_counter()
    ok, text = ask()
    took = time.perf_counter() - begin
    time.sleep(max(0, rest - took))
    end = time.perf_counter()
    said = {"took s": round(took, 1), "window still s": round(ping.worst(begin, end), 2), "another agent waited s": round(beat.worst(begin, end), 2)}
    return ok, text, said


SLOW = 8
# Its thread waits for an answer of the server from the first second after it came, so it answers no question itself.
HELD_PAGE = """<!doctype html><title>Page of the check</title><body><h1>Heading of the page</h1><script>
if (location.pathname === '/busy') setTimeout(() => { const ask = new XMLHttpRequest(); ask.open('GET', '/held', false); ask.send() }, 1000)
</script>"""


@part("A10")
def calls_beside_a_slow_page():
    """An agent asks for a page that answers slowly, and for the words of one that is busy; everybody else goes on."""
    facts = {}
    with pages(HELD_PAGE, {"/slow": SLOW, "/held": SLOW}) as (address, asked):
        root = address.removesuffix("/first")
        with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
            system.focus(app)
            open_card(app)
            open_page(app, address)
            reached(until(lambda: named(app, "Page of the check"), 30), "the page did not come")
            time.sleep(2)
            agent = Client(app)
            with Pinger(app) as ping, Beat(app) as beat:
                facts["control: a 1.5 s hold measures s"] = round(ping.control(), 2)
                time.sleep(1)
                ok, text, facts["quick page read"] = waits(ping, beat, lambda: agent.raw("browser", action="read_outline"))
                reached(ok and "Heading of the page" in text, f"an agent cannot read a quick page: {text[:200]}")
                ok, text, said = waits(ping, beat, lambda: agent.raw("browser", action="load", url=f"{root}/slow"), SLOW + 3)
                facts[f"load of a page that comes after {SLOW} s"] = said | {"answer": "ok" if ok else text[:120]}
                reached("/slow" in asked, f"the slow page was not asked for: {text[:200]}")
                agent.raw("browser", action="load", url=f"{root}/busy")
                reached(until(lambda: "/held" in asked, 20), "the page never became busy")
                ok, text, said = waits(ping, beat, lambda: agent.raw("browser", action="read_outline"))
                right = ok and "Heading of the page" in text
                facts[f"read of a page that is busy for {SLOW} s"] = said | {"answer": "the outline" if right else text[:120]}
                app.check_alive()
    print(f"-- A10: {facts}", flush=True)
    slow = [what for what, said in facts.items() if isinstance(said, dict) and max(said["window still s"], said["another agent waited s"]) >= STILL]
    if facts[f"read of a page that is busy for {SLOW} s"]["took s"] < 2:
        raise Lost(f"the busy page answered at once: {facts}")
    # The app gives a page ten seconds, so the words of this one come.
    return verdict(slow or not right, f"others wait at {slow}; {json.dumps(facts)}")


@contextlib.contextmanager
def silent_service():
    """An image service on this computer that takes any key and then never answers an order; what was ordered. The app
    lets such a service be on this computer only without a certificate, so no key leaves it."""
    ordered, over = [], threading.Event()

    class Service(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(b'{"object": "list", "data": []}')

        def do_POST(self):
            ordered.append(self.path)
            over.wait()

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Service)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        yield f"http://127.0.0.1:{server.server_port}/v1", ordered
    finally:
        over.set()
        server.shutdown()


def keychain(home):
    """A home folder of its own has no store of secrets on macOS; a person's has one."""
    path = home / "Library/Keychains/login.keychain-db"
    path.parent.mkdir(parents=True, exist_ok=True)
    (home / "Library/Preferences").mkdir(parents=True, exist_ok=True)

    def security(*words):
        return subprocess.run(["security", *words], capture_output=True, text=True, timeout=30, check=False,
                              env=dict(os.environ, HOME=str(home)))  # fmt: skip

    now = security("default-keychain", "-d", "user")
    if now.returncode == 0 and now.stdout.strip() and str(home) not in now.stdout:
        # The system looks past the folder: the person's own store serves, and is not changed.
        return
    for words in (("create-keychain", "-p", "test", str(path)), ("default-keychain", "-d", "user", "-s", str(path)),
                  ("list-keychains", "-d", "user", "-s", str(path)), ("set-keychain-settings", str(path)),
                  ("unlock-keychain", "-p", "test", str(path))):  # fmt: skip
        said = security(*words)
        if said.returncode:
            print(f"-- security {words[0]}: {said.stderr.strip()[:200]}", flush=True)


def key_form(app):
    """Opens the form of the service that makes images."""
    window, left = settings(app, "Images")

    def on_page(words, role=None):
        # A field of secrets has a role of its own on some systems; the word beside a field is narrower than the field.
        found = [one for one in app.tree() if one.x > left and holds(window, one) and re.match(words, one.name, re.I)
                 and (role is None or one.role == role)]  # fmt: skip
        return max(found, key=lambda one: one.w, default=None)

    def press(words, role=None):
        one = reached(until(lambda: on_page(words, role), 8), f"no {words!r} on the page of the images")
        app.desk.click(one.cx, one.cy)
        settle(app)

    return on_page, press


@contextlib.contextmanager
def key_kept(app, address, facts):
    """A made-up key for the service at `address`, saved in Settings as a person does and taken away again."""
    system.focus(app)
    on_page, press = key_form(app)
    press(r"(add key: )?create and edit images", "button")
    press("service", "combo")
    press("openai-compatible")
    reached(until(lambda: on_page("base url", "field"), 8), "the form does not ask for an address")
    # A person's own key is not written over.
    reached(not on_page("remove key", "button"), "this computer keeps a key for such a service already")
    for name, words in (("key$", f"made-up-{secrets.token_hex(8)}"), ("base url", address)):
        press(name)
        app.desk.key("ctrl+a")
        app.desk.type(words)
        settle(app)
    picture(app, "form")
    press("test (and|&) save", "button")
    kept = until(lambda: not on_page("base url", "field"), 30)
    said = [one.name for one in app.tree() if one.role == "text" and re.search("key|store|service", one.name, re.I)]
    reached(kept, f"the app keeps no key here: {said[-6:]}")
    try:
        picture(app, "key-kept")
        app.desk.key("esc")
        settle(app)
        yield
        app.check_alive()
    finally:
        # The store of a real computer outlives the check.
        with contextlib.suppress(Exception):
            on_page, press = key_form(app)
            press(r"(add key: |connected: )?create and edit images", "button")
            press("remove key", "button")
            facts["the made-up key is taken away again"] = bool(until(lambda: not on_page("base url", "field"), 8))
            picture(app, "key-removed")


@contextlib.contextmanager
def held_store(home):
    """The store of keys, which this check made for itself, gives nothing until this ends. No other store is touched."""
    if MAC:
        path = home / "Library/Keychains/login.keychain-db"

        def security(*words):
            return subprocess.run(["security", *words], capture_output=True, text=True, timeout=30, check=False,
                                  env=dict(os.environ, HOME=str(home)))  # fmt: skip

        now = security("default-keychain", "-d", "user").stdout
        reached(path.exists() and str(home) in now, f"the app's keychain is not one of this check: {now.strip()}")
        said = security("lock-keychain", str(path))
        reached(said.returncode == 0, f"the keychain is not locked: {said.stderr.strip()}")
        try:
            yield
        finally:
            security("unlock-keychain", "-p", "test", str(path))
    else:
        asked = ["dbus-send", "--session", "--print-reply", "--dest=org.freedesktop.DBus", "/org/freedesktop/DBus",
                 "org.freedesktop.DBus.GetConnectionUnixProcessID", "string:org.freedesktop.secrets"]  # fmt: skip
        said = subprocess.run(asked, capture_output=True, text=True, timeout=30, check=False)
        owner = reached(re.search(r"uint32 (\d+)", said.stdout), f"nobody keeps secrets here: {said.stderr.strip()[:200]}")
        store = psutil.Process(int(owner.group(1)))
        # A person's own store is started at their login and not by `keyring`.
        ours = "gnome-keyring-daemon" in store.name() + " ".join(store.cmdline()) and "--unlock" in store.cmdline()
        reached(ours, f"the store of secrets is not one of this check: {store.cmdline()}")
        store.suspend()
        try:
            yield
        finally:
            store.resume()


@part("A8")
def a_store_of_keys_that_does_not_answer():
    """An agent's call needs a key, and the system's store is locked on macOS and silent on Linux."""
    # The functions of `wincred.h` read, write, list and delete the keys of the login, and none locks them.
    # `calls_of_agents` in `rust/desktop/tests/agent_calls.rs` holds a store there (scene `keyring`).
    reached(not WINDOWS, "the Credential Manager cannot be locked; rust/desktop/tests/agent_calls.rs (keyring) tests it")
    facts = {}
    keyring()
    home = new_folder()
    if MAC:
        keychain(home)
    with (
        silent_service() as (address, ordered),
        app_with(scenes.many_layers(home / "one.pen", 9), home=home) as app,
        key_kept(app, address, facts),
        Pinger(app) as ping,
        Beat(app) as beat,
    ):
        facts["control: a 1.5 s hold measures s"] = round(ping.control(), 2)
        time.sleep(1)
        said, agent = [], Client(app, "agent-key")

        def ask():
            said.append(agent.raw("image_ai", timeout=300, action="generate", prompt="a red square"))

        with held_store(home):
            begin = time.perf_counter()
            threading.Thread(target=ask, daemon=True).start()
            until(lambda: said, 15)
            end = time.perf_counter()
            picture(app, "store-held")
            # With an answer, or with its order at the service, the call did not wait for the store.
            reached(not said and not ordered, f"the call did not wait for the store: {said}, asked at {ordered}")
        facts["the store unanswered for 15 s"] = waited = {
            "window still s": round(ping.worst(begin, end), 2), "another agent waited s": round(beat.worst(begin, end), 2),
        }  # fmt: skip
        # On macOS the question of the system stays open, whatever becomes of the keychain.
        facts["the order goes out once the store answers"] = bool(until(lambda: ordered, 30))
        print(f"-- A8: {facts}", flush=True)
        reached(MAC or ordered, f"the call never came to the store: {said}")
    return verdict(max(waited.values()) >= STILL, json.dumps(facts))


@part("A9")
def an_image_service_that_never_answers():
    """An agent orders images from a service that accepts and stays silent; everybody else goes on meanwhile."""
    facts = {}
    keyring()
    home = new_folder()
    if MAC:
        keychain(home)
    with (
        silent_service() as (address, ordered),
        app_with(scenes.many_layers(home / "one.pen", 9), home=home) as app,
        key_kept(app, address, facts),
    ):
        agent = Client(app)
        box = agent.tool("render", jsx='<Rectangle name="Photo" w={40} h={40} />')
        box = re.search(r'"id"\s*:\s*"([^"]+)"', json.dumps(box)).group(1)
        agent.tool("set_image_fill", id=box, image_data=base64.b64encode(png(8, 8)).decode())
        with Pinger(app) as ping, Beat(app) as beat:
            facts["control: a 1.5 s hold measures s"] = round(ping.control(), 2)
            time.sleep(1)
            for turn, order in enumerate(({"action": "generate", "prompt": "a red square"}, {"action": "remove_background", "id": box})):
                said = []

                def ask(other, order, said):
                    said.append(other.raw("image_ai", timeout=300, **order))

                # An agent of its own, as the order before still waits.
                other = Client(app, f"agent-{turn}")
                begin = time.perf_counter()
                asking = threading.Thread(target=ask, args=(other, order, said), daemon=True)
                asking.start()
                asking.join(20)
                end = time.perf_counter()
                name = order["action"]
                # Without its order at the service, or with an answer, nothing was measured.
                reached(len(ordered) > turn, f"{name}: the service was not asked: {said}")
                reached(not said, f"{name}: an answer came from a silent service: {said}")
                facts[f"{name}, unanswered for 20 s"] = {
                    "window still s": round(ping.worst(begin, end), 2), "another agent waited s": round(beat.worst(begin, end), 2),
                }  # fmt: skip
                print(f"-- {name}: {facts}, asked at {ordered}", flush=True)
    slow = [what for what, one in facts.items() if isinstance(one, dict) and max(one.values()) >= STILL]
    return verdict(slow, f"others wait at {slow}; {json.dumps(facts)}")


AMBER = (255, 176, 0)
ONE_ELEMENT = """<!doctype html><title>Page of the check</title><body style="margin:0">
<main style="background:#ffb000;height:100vh"><h1 style="margin:0">Heading of the page</h1></main>"""


@part("C19")
def a_click_in_the_page():
    """Import element, an element's picture and an agent's call wait for a click in the page, and the click comes."""
    seen = {}
    with pages(ONE_ELEMENT) as (address, _):
        with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
            system.focus(app)
            open_card(app)
            field = open_page(app, address)
            reached(until(lambda: named(app, "Page of the check"), 30), "the page did not come")
            time.sleep(2)
            reached(mark(app, AMBER), "the page does not show")
            app.connect()

            def to_front():
                beside = app.find("Open", "button", within=(field.x, field.y - 20, field.x + 2 * field.w, field.y + 2 * field.h))
                system.focus(app)
                app.desk.click(beside.x + beside.w + 6, beside.y - 12)
                settle(app)

            def brought(before):
                """What came, or nothing while the app gives no answer."""
                try:
                    return [one for key, one in layers(app).items() if key not in before]
                except (Lost, OSError) as error:
                    app.check_alive()
                    print(f"-- no answer after the click: {str(error)[:160]}", flush=True)
                    return []

            def picks(what, ask):
                """Asks for an element, sees that the app still answers, and clicks the page as a person would."""
                before = layers(app)
                ask()
                time.sleep(1.5)
                took, answer = timed(app, "list_documents", {}, 5)
                seen[f"{what}: the app answers meanwhile"] = answer is not None and "one" in answer
                page = system.page_to_front(app)
                time.sleep(1)
                # The canvas holds the same colour once an element came.
                there = [(x, y) for x, y in mark(app, AMBER) if page.x < x < page.x + page.w and page.y < y < page.y + page.h]
                reached(there, "the page does not come to the front")
                picture(app, what.replace(" ", "-").lower(), (0, 0, 1600, 1000))
                app.desk.move(*there[len(there) // 3])
                time.sleep(0.3)
                begin = time.perf_counter()
                app.desk.click(*there[len(there) // 2])
                fresh = until(lambda: brought(before), 40, 0.5) or []
                came = time.perf_counter() - begin
                print(f"-- {what}: {took:.1f} s for an answer meanwhile, {came:.1f} s to {[(one['type'], one['name']) for one in fresh]}", flush=True)
                seen[f"{what}: the click brings the element"] = bool(fresh) and came < 15

            to_front()
            picks("Import element", lambda: app.press("Import element", "button"))
            to_front()
            picks("the element's picture", lambda: press_row(app, "Screenshot of an element"))
            answers = []

            def agent():
                try:
                    answers.append(json.dumps(app.tool("browser", action="screenshot_to_canvas", kind="element")))
                except Exception as error:
                    answers.append(f"{type(error).__name__}: {error}")

            asking = threading.Thread(target=agent, daemon=True)
            # The look at the documents needs a session of its own, as this one waits.
            picks("an agent", lambda: (asking.start(), time.sleep(0.5), app.connect("Another agent")))
            asking.join(30)
            seen["the agent hears that the picture is placed"] = bool(answers) and '"placed": true' in answers[0]
            print(f"-- the agent hears {answers}", flush=True)
            app.check_alive()
    return result(seen)


def open_browser(app, address):
    """Opens the page in the built-in browser and gives the field of its address."""
    system.focus(app)
    open_card(app)
    field = open_page(app, address)
    reached(until(lambda: named(app, "Page of the check"), 30), "the page did not come")
    time.sleep(2)
    return field


def app_to_front(app, field):
    """The page can lie over the card's left part; a click beside its button brings the app to the front."""
    beside = app.find("Open", "button", within=(field.x, field.y - 20, field.x + 2 * field.w, field.y + 2 * field.h))
    system.focus(app)
    app.desk.click(beside.x + beside.w + 6, beside.y - 12)
    settle(app)


@part("C22")
def the_persons_import_of_a_busy_page():
    """Import page and the picture of the page, pressed by the person while the page is busy; everybody else goes on."""
    facts, wrong = {}, []
    with pages(HELD_PAGE, {"/held": SLOW}) as (address, asked):
        with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
            field = open_browser(app, address)
            agent = Client(app)
            with Pinger(app) as ping, Beat(app) as beat:
                facts["control: a 1.5 s hold measures s"] = round(ping.control(), 2)
                for what, press in (
                    ("Import page", lambda: app.press("Import page", "button")),
                    ("Screenshot of the view", lambda: press_row(app, "Screenshot of the view")),
                ):
                    before, orders = layers(app), asked.count("/held")
                    app_to_front(app, field)
                    agent.raw("browser", action="load", url=address.replace("/first", "/busy"))
                    reached(until(lambda: asked.count("/held") > orders, 20), "the page never became busy")
                    begin = time.perf_counter()
                    press()
                    fresh = until(lambda: [one for key, one in layers(app).items() if key not in before], 40, 0.5)
                    end = time.perf_counter()
                    still, other = ping.worst(begin, end), beat.worst(begin, end)
                    facts[what] = {"came after s": round(end - begin, 1), "window still s": round(still, 2), "another agent waited s": round(other, 2)}
                    reached(fresh, f"{what}: nothing came: {facts}")
                    reached(end - begin > 2, f"{what}: the busy page answered at once: {facts}")
                    if max(still, other) >= STILL:
                        wrong.append(what)
            app.check_alive()
    return verdict(wrong, f"others wait at {wrong}; {json.dumps(facts)}")


@part("C23")
def the_picker_of_stock_photos():
    """The person opens the picker while the system's store is locked on macOS and silent on Linux."""
    reached(not WINDOWS, "the Credential Manager cannot be locked; rust/desktop/tests/agent_calls.rs (photos) tests it")
    keyring()
    home = new_folder()
    if MAC:
        keychain(home)
        # A made-up key in the check's own keychain: for one that is not there macOS answers without the password.
        path = home / "Library/Keychains/login.keychain-db"
        reached(path.exists(), "the check has no keychain of its own")
        for account in ("v1:pexels:default:api-key", "v1:unsplash:default:access-key"):
            # The id of the package that `native-macos.yml` makes, which keeps its data apart.
            words = ["security", "add-generic-password", "-s", "engineer.badry.pairdraw.native.credentials", "-a", account, "-w", "made-up", str(path)]
            said = subprocess.run(words, capture_output=True, text=True, timeout=30, check=False, env=dict(os.environ, HOME=str(home)))
            reached(said.returncode == 0, f"no made-up key: {said.stderr.strip()[:200]}")
    with app_with(scenes.many_layers(home / "one.pen", 9), home=home) as app:
        system.focus(app)
        press_layer(app, "Mark")
        app.press("Fill", "button", exact=True)
        app.press("Image", "button", exact=True)
        button = reached(until(lambda: app.has("Stock photo", "button"), 8), "no button for a stock photo")
        with Pinger(app) as ping, Beat(app) as beat:
            control = round(ping.control(), 2)
            time.sleep(1)
            with held_store(home):
                begin = time.perf_counter()
                app.desk.click(button.cx, button.cy)
                time.sleep(12)
                end = time.perf_counter()
                picture(app, "picker", (0, 0, 1600, 1000))
            waited = {"window still s": round(ping.worst(begin, end), 2), "another agent waited s": round(beat.worst(begin, end), 2)}
            opened = until(lambda: [one for one in app.tree() if one.role in ("panel", "dialog") and "Stock photo" in one.name], 40, 0.5)
        reached(opened, f"the picker did not open: {waited}")
        app.check_alive()
    return verdict(max(waited.values()) >= STILL, f"a 1.5 s hold measures {control} s; the store unanswered for 12 s: {json.dumps(waited)}")


@part("C24")
def refresh_of_a_snapshot_elsewhere():
    """A snapshot is taken anew while the window shows another page: it goes back to its own and waits until that came."""
    with pages(HELD_PAGE, {"/late": 3}) as (address, asked):
        with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
            open_browser(app, address)
            agent = Client(app)
            ok, said = agent.raw("browser", action="load", url=address.replace("/first", "/late"))
            reached(ok and until(lambda: "/late" in asked, 20), f"the page did not load: {said[:200]}")
            time.sleep(5)
            ok, said = agent.raw("browser", action="snapshot")
            reached(ok, f"no snapshot: {said[:200]}")
            snapshot = json.loads(said)["id"]
            ok, said = agent.raw("browser", action="load", url=address)
            reached(ok, f"the first page did not load again: {said[:200]}")
            time.sleep(3)
            before, orders = set(layers(app)), asked.count("/late")
            begin = time.perf_counter()
            ok, said = agent.raw("browser", action="snapshot", id=snapshot)
            took = time.perf_counter() - begin
            picture(app, "refreshed", (0, 0, 1600, 1000))
            same = set(layers(app)) == before
            app.check_alive()
    facts = f"the page comes after 3 s; after {took:.1f} s the agent hears {said[:200]}; asked for again: {asked.count('/late') > orders}"
    return verdict(not ok or not same or took < 2, facts)


def one_in_another(count):
    """A page with an element that holds others in one another. A click anywhere picks the outermost."""
    inner = "".join(f'<div style="padding-top:1px;background:rgb({level % 200},0,90)">' for level in range(count - 1))
    return (
        '<!doctype html><title>Page of the check</title><body style="margin:0">'
        f'<main style="background:#ffb000;height:100vh"><section style="pointer-events:none;width:60px">{inner}</section></main>'
    )


def picked(count):
    """What an agent hears that takes an element of so many levels into the design, and the layers that came."""
    with pages(one_in_another(count)) as (address, _):
        with app_with(scenes.many_layers(new_folder() / "one.pen", 9)) as app:
            open_browser(app, address)
            reached(mark(app, AMBER), "the page does not show")
            before, said, agent = layers(app), [], Client(app)
            asking = threading.Thread(target=lambda: said.append(agent.raw("browser", action="element")), daemon=True)
            asking.start()
            time.sleep(1.5)
            page = system.page_to_front(app)
            time.sleep(1)
            there = [(x, y) for x, y in mark(app, AMBER) if page.x < x < page.x + page.w and page.y < y < page.y + page.h]
            reached(there, "the page does not come to the front")
            app.desk.move(*there[len(there) // 3])
            time.sleep(0.3)
            app.desk.click(*there[len(there) // 2])
            asking.join(60)
            reached(said, "the agent heard nothing within 60 s")
            time.sleep(2)
            fresh = [one for key, one in layers(app).items() if key not in before]
            picture(app, f"picked-{count}", (0, 0, 1600, 1000))
            app.check_alive()
    ok, text = said[0]
    print(f"-- {count} levels: {ok} {text[:300]}; {len(fresh)} layers came", flush=True)
    return ok, text, len(fresh)


@part("C25")
def an_element_that_cannot_be_taken():
    """An element deeper than the layout works out: the agent hears why nothing came."""
    ok, text, came = picked(200)
    reached(not came, f"{came} layers came of an element that is too deep")
    return verdict(ok, f"nothing came, and the agent hears {text[:300]}")


@part("C26")
def a_deep_element():
    ok, text, came = picked(100)
    return verdict(not ok or not came, f"100 elements in one another: {came} layers in the levels looked at, and the agent hears {text[:300]}")


if __name__ == "__main__":
    main(PARTS)
