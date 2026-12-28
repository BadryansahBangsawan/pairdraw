"""Measures the built app from outside, in its real window. Each number stands on several runs of the program.

    python measure.py [<program> <output.json>] [--runs 5] [--only start,files,frames,big]

Times come from the moments the picture of the window changed. With a software graphics driver they only
compare one build with the next.
"""

import argparse
import json
import os
import shutil
import statistics
import tempfile
import threading
import time
from pathlib import Path

import psutil

import scenes
from app import MAC, ROOT, WINDOWS, App, Lost

if WINDOWS:
    from desk_windows import set_screen
elif not MAC:
    from desk_linux import screen_reader_on

FILES = {
    "small": ROOT / "tests/fixtures/circle-text.fig",
    "gold-preview": ROOT / "rust/parity/fixtures/gold-preview.fig",
    "material3": ROOT / "tests/fixtures/material3.fig",
}
BIG = ROOT / "tests/fixtures/nuxtui.fig"
NUMBERS = {}


def note(what, value):
    NUMBERS.setdefault(what, []).append(round(value, 2))
    print(f"{what}: {value:.2f}", flush=True)


def percentile(values, part):
    values = sorted(values)
    return values[min(len(values) - 1, int(len(values) * part))]


def start(program):
    with App(program) as app:
        note("start: first picture, ms", 1000 * app.first)
        note("start: ready, ms", 1000 * (app.quiet(0.7) - app.started))
        time.sleep(10)
        note("idle: processor, % of a core", app.processor(10))
        note("idle: memory of its own, MB", app.private_mb())
        note("idle: memory in use, MB", app.memory_mb())


def files(program, name, folder):
    """As from the file manager: the program starts with the file. MCP comes last, as an agent at work moves on
    the screen for 20 seconds after its last call."""
    source = folder / FILES[name].name
    shutil.copy(FILES[name], source)
    with App(program, source, home=folder) as app:
        note(f"{name}: first page visible after a start with it, ms", 1000 * (app.quiet(1.0, limit=180) - app.started))
        note(f"{name}: memory of its own when open, MB", app.private_mb())
        note(f"{name}: most memory in use, MB", app.most_memory_mb())
        time.sleep(5)
        note(f"{name}: memory of its own 5 s later, MB", app.private_mb())
        x, y, w, h = app.desk.box(app.window)
        app.desk.key("r")
        app.desk.drag(x + w // 2 - 60, y + h // 2 - 40, x + w // 2 + 60, y + h // 2 + 40)
        app.quiet(0.7)
        before = source.stat().st_mtime_ns
        at = time.perf_counter()
        app.desk.key("ctrl+s")
        while source.stat().st_mtime_ns == before:
            app.check_alive()
            if time.perf_counter() - at > 180:
                raise Lost(f"{name} was not saved")
            time.sleep(0.005)
        note(f"{name}: saved, ms", 1000 * (time.perf_counter() - at))
        app.connect()
        ids = [node["id"] for node in top_layers(app)][:1]
        for kind, tool, more in (
            ("PNG", "export_image", {"format": "PNG", "scale": 1}),
            ("SVG", "export", {"format": "svg"}),
            ("PDF", "export", {"format": "pdf"}),
        ):
            at = time.perf_counter()
            try:
                app.tool(tool, ids=ids, path=str(folder / f"out.{kind.lower()}"), **more)
            except Lost as error:
                if "RPC timeout" not in str(error):
                    raise
                NUMBERS[f"{name}: first layer as {kind}, over the server's limit"] = str(error)
                return
            note(f"{name}: first layer as {kind}, ms", 1000 * (time.perf_counter() - at))


def top_layers(app):
    tree = app.tool("get_page_tree", depth=1)
    for key in ("children", "nodes"):
        if isinstance(tree, dict) and tree.get(key):
            return tree[key]
    if isinstance(tree, dict) and tree.get("page"):
        return tree["page"].get("children", [])
    raise Lost(f"no layers in {str(tree)[:300]}")


def during(app, what, act, seconds=3.0, every=0.008):
    """Input at the pace of a mouse, and the time from one picture of the window to the next."""
    app.quiet(0.4)
    start, step = time.perf_counter(), 0
    while time.perf_counter() - start < seconds:
        act(step)
        step += 1
        time.sleep(max(0, start + step * every - time.perf_counter()))
    end = time.perf_counter()
    last = app.quiet(0.4, limit=120)
    frames = [start, *app.desk.frame_times(start, max(end, last))]
    gaps = [1000 * (b - a) for a, b in zip(frames, frames[1:])]
    if not gaps:
        raise Lost(f"{what}: no picture. " + (app.desk.monitor_says() if hasattr(app.desk, "monitor_says") else ""))
    note(f"{what}: pictures a second", len([at for at in frames[1:] if at <= end]) / seconds)
    for name, value in (("p50", 0.5), ("p95", 0.95), ("p99", 0.99)):
        note(f"{what}: {name}, ms", percentile(gaps, value))
    note(f"{what}: longest, ms", max(gaps))


def frames(program, count, folder):
    source = scenes.many_layers(folder / f"{count}.pen", count)
    picture = folder / "screen.png"
    with App(program, source) as app:
        app.quiet(1.0, limit=120)
        desk = app.desk
        desk.key("shift+1")
        app.quiet(0.6)
        desk.shot(picture)
        box = scenes.mark_on_screen(picture)
        if not box:
            raise Lost("the marked layer is not on the screen")
        x, y = (box[0] + box[2]) // 2, (box[1] + box[3]) // 2
        name = f"{count} layers"
        desk.move(x, y)
        during(app, f"{name}, pan", lambda step: step % 4 or desk.wheel(1 if step // 60 % 2 else -1))
        desk.key("shift+1")
        app.quiet(0.5)
        desk.move(x, y)
        desk.hold("ctrl")
        during(app, f"{name}, zoom", lambda step: step % 6 or desk.wheel(1 if step // 60 % 2 else -1))
        desk.hold("ctrl", False)
        desk.key("shift+1")
        app.quiet(0.5)
        desk.click(x, y)
        desk.key("shift+2")
        app.quiet(0.6)
        # A selected layer shows its colour in the panels too.
        desk.key("esc")
        app.quiet(0.6)
        desk.shot(picture)
        box = scenes.mark_on_screen(picture)
        x, y = (box[0] + box[2]) // 2, (box[1] + box[3]) // 2
        desk.click(x, y)
        app.quiet(0.6)
        desk.move(x, y)
        desk.button(True)
        during(app, f"{name}, drag", lambda step: desk.move(x + step % 160, y + step % 90))
        desk.button(False)
        desk.key("ctrl+z")
        app.quiet(0.5, limit=120)
        desk.move(box[2], box[3])
        desk.button(True)
        during(app, f"{name}, resize", lambda step: desk.move(box[2] + step % 160, box[3] + step % 90))
        desk.button(False)
        desk.key("ctrl+z")
        app.quiet(0.5, limit=120)
        typing(app, name, x, y)


def typing(app, name, x, y):
    """From the press of a key until the letter stands on the screen."""
    desk = app.desk
    desk.key("esc")
    desk.key("esc")
    desk.key("t")
    desk.click(x, y)
    app.quiet(0.5, blinks=True)
    pressed = []
    for letter in "the quick brown fox jumps over the lazy dog and runs" * 2:
        pressed.append(time.perf_counter())
        desk.key("space" if letter == " " else letter)
        time.sleep(max(0, pressed[-1] + 0.12 - time.perf_counter()))
    last = app.quiet(0.4, limit=120, blinks=True)
    seen = desk.frame_times(pressed[0], last)
    waits = [1000 * (next((at for at in seen if at > press), last) - press) for press in pressed]
    for part, value in (("p50", 0.5), ("p95", 0.95), ("p99", 0.99)):
        note(f"{name}, typing: {part}, ms", percentile(waits, value))
    note(f"{name}, typing: longest, ms", max(waits))
    app.connect()
    made = [node["id"] for node in app.tool("find_nodes", type="TEXT", name="Text")["nodes"] if node["name"] == "Text"]
    if not any("the quick brown fox jumps" in json.dumps(app.tool("get_node", id=one)) for one in made):
        raise Lost("the typed text is not in the document")


def big(program, folder, limit_mb):
    """The largest file, with an end to the memory it may take."""
    source = shutil.copy(BIG, folder / BIG.name)
    most = [0.0]
    with App(program, home=folder) as app:
        app.quiet(0.7)
        app.connect()
        stop = threading.Event()

        def guard():
            while not stop.wait(0.05):
                try:
                    most[0] = max(most[0], app.memory_mb())
                    if most[0] > limit_mb:
                        app.process.kill()
                        return
                except psutil.Error:
                    return

        watcher = threading.Thread(target=guard)
        watcher.start()
        at = time.perf_counter()
        try:
            app.tool("document", action="open", path=str(source))
            app.quiet(1, limit=300)
            note("nuxtui: first page visible, ms", 1000 * (time.perf_counter() - at))
            how = "opened"
        except Exception as error:
            how = f"stopped after {time.perf_counter() - at:.0f} s at the limit of {limit_mb} MB ({type(error).__name__})"
        stop.set()
        watcher.join()
    note("nuxtui: most memory in use, MB", most[0])
    NUMBERS["nuxtui: how it ended"] = how
    print(how, flush=True)


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("program", nargs="?", default=os.environ.get("PROGRAM"))
    asked.add_argument("output", nargs="?", default=os.path.join(os.environ.get("SAID", "."), "measured.json"))
    asked.add_argument("--runs", type=int, default=5)
    asked.add_argument("--only", default="start,files,frames,big")
    asked.add_argument("--layers", default="100,1000,10000")
    asked.add_argument("--files", default=",".join(FILES))
    asked.add_argument("--limit-mb", type=int, default=8000)
    options = asked.parse_args()
    if WINDOWS:
        print("screen:", set_screen(1600, 1000))
    elif not MAC:
        screen_reader_on()
    # A driver keeps the shaders it compiled for the next start, and so it does for the browser of `web.mjs`: the home
    # folder is new in each run, this one is not. The first run shows the cost without it.
    os.environ["MESA_SHADER_CACHE_DIR"] = tempfile.mkdtemp(prefix="pdshaders-")
    parts = options.only.split(",")
    failed = []
    jobs = []
    for run in range(options.runs):
        if "start" in parts:
            jobs.append(("start", lambda _: start(options.program)))
        if "files" in parts:
            jobs += [(name, lambda folder, name=name: files(options.program, name, folder)) for name in options.files.split(",")]
        if "frames" in parts:
            for count in map(int, options.layers.split(",")):
                jobs.append((f"{count} layers", lambda folder, count=count: frames(options.program, count, folder)))
    if "big" in parts:
        jobs.append(("nuxtui", lambda folder: big(options.program, folder, options.limit_mb)))
    for name, job in jobs:
        with tempfile.TemporaryDirectory(prefix="pdmeasure-", ignore_cleanup_errors=True) as folder:
            try:
                job(Path(folder))
            except Exception as error:
                failed.append(f"{name}: {type(error).__name__}: {error}")
                print("FAILED", failed[-1], flush=True)
    summary = {}
    for what, values in NUMBERS.items():
        if isinstance(values, list):
            summary[what] = {"median": statistics.median(values), "worst": (min if "a second" in what else max)(values), "runs": len(values)}
        else:
            summary[what] = values
    said = {"summary": summary, "values": NUMBERS, "failed": failed}
    Path(options.output).write_text(json.dumps(said, indent=1), encoding="utf-8")
    print(f"\n{'':58}{'median':>10}{'worst':>10}{'runs':>6}")
    for what, value in summary.items():
        if isinstance(value, dict):
            print(f"{what:58}{value['median']:10.1f}{value['worst']:10.1f}{value['runs']:6}")
        else:
            print(f"{what:58} {value}")
    raise SystemExit(1 if failed else 0)


if __name__ == "__main__":
    main()
