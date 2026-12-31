"""Whether the built app opens a `.fig` whose layers nest deeper than a stack of 8 MB has room for, draws it, selects in
it, saves a copy and ends as asked.

    python findings_deep.py <program or folder with the app>

It says `RESULT DEEP <system> <verdict>` as findings_mcp.py does; the exit status is 0 only for `not here`. On Linux
`prlimit --stack=8388608:8388608 python findings_deep.py ...` shows the app without that room: it ends when it opens the file.

`deep.fig` holds 3,000 frames in one another and a blue square in the innermost. The app's own writer made it, the
command line's `convert`, from a `.pen` as `deep_pen()` writes it.
"""

import json
import os
import re
import shutil
import sys
import tempfile
import time
from pathlib import Path

import findings_mcp as probe
from app import MAC, WINDOWS, App, Lost, inside

FILE = Path(__file__).with_name("deep.fig")
LEVELS = 3000


def deep_pen():
    layer = '{"type":"rectangle","id":"r","name":"Deepest","x":0,"y":0,"width":300,"height":200,"fill":"#2255ff"}'
    for level in range(LEVELS):
        layer = f'{{"type":"frame","id":"f{level}","name":"Level","x":0,"y":0,"width":300,"height":200,"layout":"none","children":[{layer}]}}'
    return f'{{"version":"2.8","children":[{layer}]}}'


def ask_to_end(app):
    """Cmd+Q on a Mac, where the app outlives its window; elsewhere what the close button of the window sends."""
    if MAC:
        app.desk.key("ctrl+q")
    elif WINDOWS:
        import ctypes

        ctypes.windll.user32.PostMessageW(app.window, 0x10, 0, 0)
    else:
        from Xlib import X
        from Xlib.protocol import event

        own = app.desk.display
        data = (32, [own.intern_atom("WM_DELETE_WINDOW"), X.CurrentTime, 0, 0, 0])
        app.window.send_event(event.ClientMessage(window=app.window, client_type=own.intern_atom("WM_PROTOCOLS"), data=data))
        own.flush()


def deep():
    home = Path(tempfile.mkdtemp(prefix="pddeep-"))
    source, copy = home / "deep.fig", home / "copy.fig"
    shutil.copy(FILE, source)
    app = App(probe.PROGRAM, source, home=home, wait=0)
    facts = {}
    try:
        app.wait_window()
        client = probe.connect(app)
        end = time.perf_counter() + 60
        while not probe.document_of(client, "deep"):
            if time.perf_counter() > end:
                raise Lost("the file is not open")
            time.sleep(0.2)
        facts["step"] = "opened"
        app.quiet(limit=120)
        said = client.tool("find_nodes", name="Deepest")
        deepest = re.search(r'"id"\s*:\s*"([^"]+)"', json.dumps(said))
        if not deepest:
            raise Lost(f"the innermost layer is not there: {probe.short(said)}")
        client.tool("selection", action="set", ids=[deepest.group(1)])
        facts["step"] = "selected"
        app.quiet(limit=120)
        # The person selects too: the click looks for the layer under the pointer, through every level.
        app.desk.key("shift+1")
        app.quiet(limit=120)
        x, y, w, h = app.desk.box(app.window)
        app.desk.click(x + w / 2, y + h / 2)
        app.quiet(limit=120)
        facts["step"] = "clicked"
        if "Deepest" not in client.raw("selection", action="get")[1]:
            raise Lost("the click did not select the innermost layer")
        client.tool("document", action="save", path=str(copy))
        probe.saved(copy, None)
        facts["step"] = "saved"
        app.check_alive()
        ask_to_end(app)
        end = time.perf_counter() + 60
        while app.process.poll() is None:
            if time.perf_counter() > end:
                raise Lost("the app did not end when it was asked to")
            time.sleep(0.1)
        facts["ended with"] = app.process.returncode
    except (Lost, probe.Gone, OSError) as error:
        code = app.process.poll()
        facts["error"] = probe.short(error, 300)
        if code is None:
            return "cannot test: " + facts["error"], facts
        facts["ended with"] = code
        return "happens", facts
    finally:
        app.kill()
    facts["copy KB"] = round(copy.stat().st_size / 1000)
    return ("not here" if facts["ended with"] == 0 else "happens"), facts


def main():
    probe.PROGRAM = inside(sys.argv[1] if len(sys.argv) > 1 else os.environ["PROGRAM"])
    verdict, facts = deep()
    print(f"RESULT DEEP {probe.SYSTEM} {verdict} {json.dumps(facts)}", flush=True)
    raise SystemExit(0 if verdict == "not here" else 1)


if __name__ == "__main__":
    main()
