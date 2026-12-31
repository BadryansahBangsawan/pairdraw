"""Tries to break the installed app: killed while it saves, damaged files, and hours of editing.

    python3 stable.py <program> [--only kill,damaged,hours] [--rounds 60] [--minutes 120]

Every number that decides is chosen by a fixed seed, so a finding comes back. Files the app did not survive are kept
in $SAID.
"""

import argparse
import json
import os
import random
import shutil
import statistics
import struct
import tempfile
import threading
import time
import traceback
import zipfile
import zlib
from pathlib import Path

import scenes
from app import ROOT, WINDOWS, App, Lost

SAID = Path(os.environ.get("SAID", "."))
FIXTURES = ROOT / "tests/fixtures"
FAILED = []


def check(what, right, why=""):
    print(f"{'ok  ' if right else 'FAIL'} {what}{'' if right else f': {why}'}", flush=True)
    if not right:
        FAILED.append(what)


def document_of(app, file):
    """The open document of that file."""
    said = app.tool("list_documents")
    for one in said.get("documents", said) if isinstance(said, dict) else said:
        # The system may write the folder in another way.
        if Path(one.get("path") or one.get("filePath") or "").name == file.name:
            return one.get("id") or one.get("document_id") or one.get("documentId")
    raise Lost(f"{file.name} is not open: {json.dumps(said)[:400]}")


# -- killed while it saves ---------------------------------------------------------------------------


def killed(program, options):
    """A file is always the last whole version or the new one, at whatever moment the app dies."""
    for source in (FIXTURES / "gold-preview.fig", None):
        with tempfile.TemporaryDirectory(prefix="pdkill-", ignore_cleanup_errors=True) as folder:
            folder = Path(folder)
            work = folder / "work"
            work.mkdir()
            file = work / (source.name if source else "many.pen")
            if source:
                shutil.copy(source, file)
            else:
                scenes.many_layers(file, 2000)
                file = as_fig(program, folder, file)
            killed_file(program, options, folder, file)


def as_fig(program, folder, file):
    with App(program, file, home=folder) as app:
        app.quiet(0.7, limit=180)
        app.tool("document", action="save", path=str(file.with_suffix(".fig")))
    file.unlink()
    return file.with_suffix(".fig")


def mark(app, document, name=None):
    """The number of the round, which is the name of a layer of the check."""
    found = app.tool("find_nodes", name="Round ", document_id=document)["nodes"]
    found = [node for node in found if node["name"].startswith("Round ")]
    if name is None:
        return found[0]["name"] if found else None
    if found:
        app.tool("update_node", id=found[0]["id"], name=name, document_id=document)
    else:
        app.tool("render", jsx=f'<Frame name="{name}" w={{40}} h={{40}} />', x=-200, y=-200, document_id=document)
    return name


def killed_file(program, options, folder, file):
    # How long a save takes here says when to kill.
    with App(program, file, home=folder) as app:
        app.quiet(0.7, limit=180)
        document = document_of(app, file)
        took = []
        for number in range(3):
            mark(app, document, f"Round w{number}")
            at = time.perf_counter()
            app.tool("document", action="save", document_id=document)
            took.append(time.perf_counter() - at)
    # The first one after a start, as every one below is.
    took = took[0]
    print(f"{file.name}: a save takes {1000 * took:.0f} ms", flush=True)
    before, kept, renewed, cut = "Round w2", 0, 0, 0
    # The file changes near `edge`, which follows what the kills find: most of them fall while it is written.
    edge, chance = took, random.Random(1)
    for number in range(options.rounds):
        moment = edge * chance.uniform(0.6, 1.4)
        name = f"Round {number}"
        with App(program, file, home=folder) as app:
            app.quiet(0.5, limit=180)
            document = document_of(app, file)
            now = mark(app, document)
            if now not in (before, f"Round {number - 1}"):
                check(f"{file.name}, round {number}: the file holds a whole version", False, f"{before} became {now}")
                shutil.copy(file, SAID / f"lost-{number}-{file.name}")
                return
            before = now
            mark(app, document, name)
            old = file.read_bytes()

            def save():
                try:
                    app.tool("document", action="save", document_id=document)
                except Exception:  # The app is gone before it answers.
                    pass

            saving = threading.Thread(target=save)
            saving.start()
            time.sleep(moment)
            cut += saving.is_alive()
            app.process.kill()
            app.process.wait(20)
            saving.join()
        if file.read_bytes() == old:
            kept += 1
            edge = max(edge, moment) * 1.05
        else:
            renewed += 1
            edge = min(edge, moment) * 0.95
    with App(program, file, home=folder) as app:
        app.quiet(0.5, limit=180)
        last = mark(app, document_of(app, file))
    good = last in (before, f"Round {options.rounds - 1}")
    check(f"{file.name}: whole after {options.rounds} kills", good, f"{before} became {last}")
    print(f"     {cut} kills before the answer; {kept} times the old version stayed, {renewed} times the new one was there; "
          f"it changes about {1000 * edge:.0f} ms after the call")
    check(f"{file.name}: kills hit both sides of the save", kept > 0 and renewed > 0, f"{kept} and {renewed}")
    # A kill between writing and renaming leaves the new file; a save ten minutes later takes it away.
    beside = [one for one in file.parent.iterdir() if one != file]
    print(f"     {len(beside)} of the kills left a file beside it")
    for one in beside:
        os.utime(one, (time.time() - 3600,) * 2)
    with App(program, file, home=folder) as app:
        app.quiet(0.5, limit=180)
        document = document_of(app, file)
        mark(app, document, "Round last")
        app.tool("document", action="save", document_id=document)
    beside = sorted(one.name for one in file.parent.iterdir() if one != file)
    check(f"{file.name}: nothing is left beside it", not beside, ", ".join(beside[:6]))


# -- damaged files -----------------------------------------------------------------------------------


def zipped(path, parts, claims=None):
    """A ZIP file; `claims` puts a wrong unpacked size into every record of one part."""
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as out:
        for name, data in parts.items():
            out.writestr(name, data)
    if claims is not None:
        data = bytearray(path.read_bytes())
        at = data.find(b"PK\x01\x02")
        while at >= 0:
            data[at + 24 : at + 28] = struct.pack("<I", claims)
            at = data.find(b"PK\x01\x02", at + 4)
        path.write_bytes(data)
    return path


def damaged_files(folder, seed=20261227):
    """Names and files: cut, with changed bytes, and made to hurt."""
    dice = random.Random(seed)
    real = ["slots.fig", "circle-text.fig", "pencil_simple.pen", "pen-variables.pen"]
    for name in real:
        data = (FIXTURES / name).read_bytes()
        stem, kind = name.rsplit(".", 1)
        for part in (0, 1, 7, 64, 0.1, 0.5, 0.9, 0.999):
            size = part if isinstance(part, int) else int(len(data) * part)
            yield folder / f"{stem}-cut-{part}.{kind}", data[:size]
        for number in range(12):
            changed = bytearray(data)
            for _ in range(1 << (number % 6)):
                changed[dice.randrange(len(changed))] = dice.randrange(256)
            yield folder / f"{stem}-bytes-{number}.{kind}", bytes(changed)

    # The records inside the archive, damaged under a checksum that is right.
    source = FIXTURES / "circle-text.fig"
    if zipfile.is_zipfile(source):
        with zipfile.ZipFile(source) as archive:
            parts = {one: archive.read(one) for one in archive.namelist()}
    else:
        parts = {"canvas.fig": source.read_bytes()}
    canvas = parts["canvas.fig"]
    for number in range(24):
        changed = bytearray(canvas)
        # The first bytes hold the lengths everything else depends on.
        reach = 64 if number % 3 == 0 else len(changed)
        for _ in range(1 + number % 4):
            changed[dice.randrange(reach)] = dice.randrange(256)
        at = zipped(folder / f"inside-{number}.fig", parts | {"canvas.fig": bytes(changed)})
        yield at, None
    for number, size in enumerate((0, 1, 1 << 31, 0xFFFFFFFE)):
        yield zipped(folder / f"claims-{number}.fig", parts, claims=size), None
    head = canvas[:12]
    for number, length in enumerate((0, 1, 0x7FFFFFFF, 0xFFFFFFFF)):
        changed = head + struct.pack("<I", length) + canvas[16:]
        yield zipped(folder / f"length-{number}.fig", parts | {"canvas.fig": changed}), None
    # Two gigabytes of nothing in two megabytes, as the schema.
    packer = zlib.compressobj(9, zlib.DEFLATED, -15)
    nothing = b"".join(packer.compress(bytes(1 << 24)) for _ in range(128)) + packer.flush()
    bomb = canvas[:12] + struct.pack("<I", len(nothing)) + nothing + struct.pack("<I", 0)
    yield zipped(folder / "bomb.fig", parts | {"canvas.fig": bomb}), None
    yield zipped(folder / "outside.fig", parts | {"../../outside": b"x", "/outside": b"x"}), None
    yield folder / "picture.fig", b"\x89PNG\r\n\x1a\n" + bytes(1000)

    def pen(name, children, **more):
        text = json.dumps({"version": "2.8", "children": children, **more})
        return folder / f"{name}.pen", text.encode()

    box = {"type": "rectangle", "id": "a", "x": 0, "y": 0, "width": 10, "height": 10, "fill": "#ff0000"}
    yield folder / "deep-lists.pen", b'{"version":"2.8","children":' + b"[" * 200_000 + b"]" * 200_000 + b"}"
    deep = '{"type":"frame","id":"f%d","width":10,"height":10,"children":['
    for depth in (300, 5_000):
        nested = "".join(deep % number for number in range(depth)) + "]}" * depth
        yield folder / f"deep-frames-{depth}.pen", ('{"version":"2.8","children":[' + nested + "]}").encode()
    yield pen("huge-numbers", [box | {"x": 1e308, "width": 1e308}, box | {"id": "b", "x": -1e308, "height": 1e300}])
    yield pen("negative", [box | {"width": -100, "height": -5, "cornerRadius": -9, "opacity": -3, "rotation": 1e9}])
    yield pen("same-ids", [box, box, box | {"children": [box]}])
    yield pen("wrong-kinds", [box | {"x": "left", "fill": 7}, 5, None, "text", [], {"type": 3}, {"type": "no such"}])
    yield pen("itself", [{"type": "ref", "id": "r", "ref": "r"}, {"type": "ref", "id": "s", "ref": "nobody"}])
    ring = [{"type": "frame", "id": one, "reusable": True, "children": [{"type": "ref", "id": f"{one}r", "ref": two}]}
            for one, two in (("p", "q"), ("q", "p"))]  # fmt: skip
    yield pen("ring", ring)
    text = {"type": "text", "id": "t", "x": 0, "y": 0, "fontFamily": "Inter", "fontSize": 14, "fill": "#000000"}
    yield pen("long-line", [text | {"content": "wide " * 100_000}])
    yield pen("odd-letters", [text | {"content": "\u202e\u0000\ud83d \U0001f469\u200d\U0001f467" * 200, "name": "\u0000"}])
    yield pen("huge-letters", [text | {"content": "Hello", "fontSize": 1e7}])
    yield pen("no-letters", [text | {"content": "Hello", "fontSize": 0, "lineHeight": 0}])
    yield pen("huge-blur", [box | {"effect": {"type": "blur", "radius": 1e9}, "strokeThickness": 1e9}])
    yield pen("variables", [box | {"fill": "$a"}], variables={"a": {"type": "color", "value": "$b"}, "b": {"type": "color", "value": "$a"}})
    yield folder / "nulls.pen", bytes(1 << 20)
    yield folder / "not-text.pen", bytes(range(256)) * 64
    yield folder / "wide.pen", b"\xff\xfe" + '{"version":"2.8","children":[]}'.encode("utf-16-le")


def damaged(program, options):
    """Each file opens or is refused with words. The app answers, draws and stays small, and never ends."""
    opened = refused = 0
    with tempfile.TemporaryDirectory(prefix="pdhurt-", ignore_cleanup_errors=True) as folder:
        folder = Path(folder)
        app = None
        try:
            for path, data in damaged_files(folder):
                if data is not None:
                    path.write_bytes(data)
                if app is None:
                    app = App(program, home=folder)
                    app.quiet(0.5)
                    app.connect()
                at, how = time.perf_counter(), ""
                try:
                    there = app.tool("document", action="open", path=str(path))["target"]["documentId"]
                    opened += 1
                except Lost as error:
                    refused += 1
                    how = str(error)
                except Exception as error:  # The connection broke with the app.
                    how = f"{type(error).__name__}: {error}"
                try:
                    # It draws what it opened.
                    app.quiet(0.2, limit=90)
                    app.tool("list_documents")
                    took = time.perf_counter() - at
                    most = app.memory_mb()
                    if took > 60 or most > 2000:
                        raise Lost(f"{took:.0f} s and {most:.0f} MB")
                    print(f"     {path.name}: {how[:160] or 'opened'}, {took:.1f} s, {most:.0f} MB", flush=True)
                    if not how:
                        app.tool("document", action="close", unsaved="discard", document_id=there)
                except Exception as error:
                    shutil.copy(path, SAID / path.name)
                    check(path.name, False, f"{how} {type(error).__name__}: {error}"[:1500])
                    app.kill()
                    app = None
        finally:
            if app:
                app.kill()
        outside = [one for one in (folder.parent / "outside", folder.parent.parent / "outside") if one.exists()]
        check("no file writes outside its folder", not outside, str(outside))
    check(f"damaged files: {opened} opened, {refused} refused with words", opened > 0 and refused > 0)


# -- hours -------------------------------------------------------------------------------------------


def handles(app):
    return app.proc.num_handles() if WINDOWS else app.proc.num_fds()


def card_of(app, after, said):
    """The drawn card; without one, what the app says and shows instead."""
    found = app.tool("find_nodes", name="Card")
    if found["nodes"]:
        return found["nodes"][0]["id"]
    app.shot(SAID / "no-card.png")
    shown = " | ".join(dict.fromkeys(one.name for one in app.tree() if one.name))
    for what, words in (
        (after, said),
        ("find_nodes", found),
        ("list_documents", app.tool("list_documents")),
        ("find_nodes, once more", app.tool("find_nodes", name="Card")),
        ("the window", shown),
    ):
        print(f"     {what}: {json.dumps(words)[:3000]}", flush=True)
    raise Lost(f"no Card after {after}")


def one_round(app, folder, number):
    """What a person does again and again, by mouse and keys; an agent works in the same document."""
    desk = app.desk
    file = folder / f"work{number % 3}.pen"
    scenes.many_layers(file, 300)
    app.tool("document", action="open", path=str(file))
    app.quiet(0.4)
    app.tool("document", action="save", path=str(file.with_suffix(".fig")))
    x, y, w, h = desk.box(app.window)
    cx, cy = x + w // 2, y + h // 2
    desk.key("shift+1")
    app.quiet(0.3)
    for step in range(3):
        desk.key("r")
        desk.drag(cx - 150 + 60 * step, cy - 100, cx - 110 + 60 * step, cy - 50 + 10 * step)
    desk.key("t")
    desk.click(cx - 100, cy + 60)
    desk.type(f"round {number}")
    desk.key("esc")
    desk.key("esc")
    desk.click(cx, cy)
    desk.drag(cx, cy, cx + 80, cy + 40)
    for _ in range(4):
        desk.key("right")
    desk.key("ctrl+d")
    desk.key("ctrl+a")
    desk.key("ctrl+c")
    desk.key("ctrl+v")
    app.quiet(0.3)
    for _ in range(6):
        desk.key("ctrl+z")
    desk.key("ctrl+shift+z")
    desk.move(cx, cy)
    for step in range(12):
        desk.wheel(1 if step % 6 < 3 else -1)
    desk.hold("ctrl")
    for step in range(8):
        desk.wheel(1 if step % 4 < 2 else -1)
    desk.hold("ctrl", False)
    # An undo that still waits its turn would take back what the agent draws.
    app.quiet(0.3)
    drawn = app.tool("render", jsx='<Frame name="Card" w={200} flex="col" p={12} gap={8} bg="#fff"><Text>Title</Text><Text>Words</Text></Frame>', x=0, y=-300)
    card = card_of(app, "render", drawn)
    made = app.tool("component", action="create", ids=[card])
    # The component is a layer of its own in the place of the frame.
    card = card_of(app, "component", made)
    app.tool("export_image", ids=[card], path=str(folder / "card.png"), format="PNG", scale=2)
    app.tool("page", action="create", name=f"Page {number}")
    app.quiet(0.3)
    before = file.with_suffix(".fig").stat().st_mtime_ns
    desk.key("ctrl+s")
    app.quiet(0.4)
    if file.with_suffix(".fig").stat().st_mtime_ns == before:
        raise Lost("ctrl+s saved nothing")
    app.tool("document", action="close", unsaved="discard", document_id=document_of(app, file.with_suffix(".fig")))


def hours(program, options):
    """The second quarter is compared with the last one: the first fills the caches."""
    seen = []
    with tempfile.TemporaryDirectory(prefix="pdhours-", ignore_cleanup_errors=True) as folder:
        folder = Path(folder)
        with App(program, home=folder) as app:
            app.quiet(0.7)
            start, number = time.perf_counter(), 0
            while time.perf_counter() - start < 60 * options.minutes:
                at = time.perf_counter()
                one_round(app, folder, number)
                number += 1
                app.quiet(0.4)
                minute = (time.perf_counter() - start) / 60
                seen.append((minute, app.private_mb(), handles(app), app.proc.num_threads(), time.perf_counter() - at))
                if number % 20 == 1:
                    print("     minute %.0f: %.0f MB, %d handles, %d threads, a round takes %.1f s" % seen[-1], flush=True)
            app.shot(SAID / "after-hours.png")
    (SAID / "hours.json").write_text(json.dumps(seen))

    def part(column, begin, end):
        values = [one[column] for one in seen if begin <= one[0] / options.minutes <= end]
        return statistics.median(values)

    print(f"     {number} rounds in {options.minutes} minutes")
    # What may grow from one part to the other: a share of the earlier value and so much more.
    for column, what, share, more in (
        (1, "memory, MB", 0.02, 20),
        (2, "handles", 0.05, 10),
        (3, "threads", 0.05, 4),
        (4, "seconds a round", 0.05, 1),
    ):
        early, late = part(column, 0.25, 0.5), part(column, 0.75, 1)
        check(f"{what}: {early:.1f} in the second quarter, {late:.1f} in the last", late <= (1 + share) * early + more)


PARTS = {"kill": killed, "damaged": damaged, "hours": hours}


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("program", nargs="?", default=os.environ.get("PROGRAM"))
    asked.add_argument("--only", default=",".join(PARTS))
    asked.add_argument("--rounds", type=int, default=60)
    asked.add_argument("--minutes", type=float, default=120)
    options = asked.parse_args()
    if WINDOWS:
        from desk_windows import set_screen

        print("screen:", set_screen(1600, 1000), flush=True)
    for part in options.only.split(","):
        try:
            PARTS[part](options.program, options)
        except Exception as error:  # A part that breaks fails, and the others still run.
            traceback.print_exc()
            check(part, False, f"{type(error).__name__}: {error}")
    raise SystemExit(bool(FAILED))


if __name__ == "__main__":
    main()
