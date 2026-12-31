#!/usr/bin/env python3
"""Lets the released web-based app 0.22.5 write settings, recent files, drafts and a recovery copy.

    old-app.py make --app PATH --out DIR [--home DIR] [--small]
    old-app.py list [--home DIR]                      the files of the profile and their tables
    old-app.py compare --out DIR --dump PROGRAM       what `examples/dump.rs` reads against expected.json
    old-app.py archive --out DIR [--home DIR]         the databases as base64 between two markers
    old-app.py pack --out DIR [--home DIR]            the whole profile as DIR/profile.tar.gz

The app is driven through its own automation server (the released npm package `@pairdraw/mcp` of the same
version, which the app starts by itself when it is on PATH). Theme, language and editing preferences go
through `update_settings`, files through `new_document` and `save_file`, and what has no command (autosave,
the name of an unsaved document) through `eval` in the page. Before the app is killed the page itself is
asked what it has stored, and that answer is `expected.json`: the reader of `rust/shared/webview-storage`
has to find the same.

It refuses to run where the app already has data, so it never changes a person's profile. On Linux `--home`
gives the app a home of its own; macOS and Windows keep their data in the user's own folders, so there it
is meant for a clean machine.
"""

import argparse
import base64
import hashlib
import io
import json
import os
import platform
import random
import shutil
import signal
import struct
import subprocess
import sys
import tarfile
import time
import urllib.error
import urllib.request
import zlib
from pathlib import Path

VERSION = "0.22.5"
IDENTIFIER = "engineer.badry.pairdraw"
BASE = "http://127.0.0.1:7600"
# Changes reach the disk late: a draft after 2 s, a recovery copy after 3 to 10 s, and WebView2 writes
# localStorage in batches. The app is killed only after this long without a change.
SETTLE_SECONDS = 30

DRAFT_NAME = "Черновик 草稿 ✏️"
SAVED_NAMES = ["takeover-one", "Ünïcode 図面"]


def log(*parts):
    print("[old-app]", *parts, flush=True)


class Layout:
    """Where the app keeps its things on this system."""

    def __init__(self, home):
        self.system = platform.system()
        self.home = Path(home) if home else Path.home()
        if home and self.system != "Linux":
            sys.exit("--home only works on Linux: the webview ignores it elsewhere")
        if self.system == "Darwin":
            self.engine = "webkit"
            self.origin = "tauri://localhost"
            self.root = self.home / "Library/WebKit" / IDENTIFIER
            self.discovery = self.home / "Library/Application Support/Pairdraw/mcp.json"
        elif self.system == "Windows":
            local = Path(os.environ["LOCALAPPDATA"])
            self.engine = "chromium"
            self.origin = "http://tauri.localhost"
            self.root = local / IDENTIFIER / "EBWebView" / "Default"
            self.discovery = local / "Pairdraw" / "mcp.json"
        else:
            self.engine = "webkit"
            self.origin = "tauri://localhost"
            self.root = self.home / ".local/share" / IDENTIFIER
            self.discovery = self.home / ".pairdraw" / "mcp.json"

    def environment(self):
        env = dict(os.environ)
        if self.system == "Linux":
            for name in ("XDG_RUNTIME_DIR", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME"):
                env.pop(name, None)
            runtime = Path(str(self.home) + "-run")
            runtime.mkdir(mode=0o700, parents=True, exist_ok=True)
            env["HOME"] = str(self.home)
            env["XDG_RUNTIME_DIR"] = str(runtime)
            # Portals and gvfs would mount file systems of their own inside the profile.
            env["GTK_USE_PORTAL"] = "0"
            env["GIO_USE_VFS"] = "local"
            env["NO_AT_BRIDGE"] = "1"
            self.discovery = runtime / "pairdraw" / "mcp.json"
        return env


class App:
    def __init__(self, path, layout, log_file):
        self.layout = layout
        env = layout.environment()
        options = {}
        if layout.system == "Windows":
            options["creationflags"] = subprocess.CREATE_NEW_PROCESS_GROUP
        else:
            options["start_new_session"] = True
        self.log = open(log_file, "wb")
        self.process = subprocess.Popen([path], env=env, stdout=self.log, stderr=subprocess.STDOUT, **options)
        self.token = None

    def wait_ready(self, seconds=120):
        begin = time.time()
        deadline = begin + seconds
        status = None
        # The app waits 20 s for its server and does not try again, so a failure needs to say when that one answered.
        answers = []

        def heard(answer):
            if not answers or answers[-1][1] != answer:
                answers.append((round(time.time() - begin, 1), answer))

        while time.time() < deadline:
            if self.process.poll() is not None:
                sys.exit(f"the app ended with {self.process.returncode}")
            try:
                with urllib.request.urlopen(f"{BASE}/health", timeout=2) as answer:
                    status = json.load(answer)
                heard(status.get("status"))
                if status.get("status") == "ok" and self.layout.discovery.exists():
                    if status.get("version") != VERSION:
                        sys.exit(f"the automation server is {status.get('version')}, not {VERSION}")
                    self.token = json.loads(self.layout.discovery.read_text("utf-8"))["authToken"]
                    return
            except (OSError, ValueError) as error:
                heard(type(error).__name__)
            time.sleep(1)
        sys.exit(f"the app did not answer in {seconds} s; last health: {status}; answers after s: {answers}")

    def call(self, command, **args):
        body = json.dumps({"command": command, "args": args}).encode()
        request = urllib.request.Request(
            f"{BASE}/rpc",
            data=body,
            headers={"Content-Type": "application/json", "Authorization": f"Bearer {self.token}"},
        )
        try:
            with urllib.request.urlopen(request, timeout=120) as answer:
                result = json.load(answer)
        except urllib.error.HTTPError as error:
            sys.exit(f"{command}: HTTP {error.code} {error.read()[:2000]!r}")
        if result.get("ok") is False:
            sys.exit(f"{command}: {result.get('error')}")
        return result

    def eval(self, document, code):
        return self.call("eval", code=code, document_id=document).get("result")

    def kill(self):
        """Ends the app and what it started, as a crash or a power cut would."""
        if self.process.poll() is None:
            if self.layout.system == "Windows":
                subprocess.run(["taskkill", "/F", "/T", "/PID", str(self.process.pid)], check=False)
            else:
                os.killpg(self.process.pid, signal.SIGKILL)
            self.process.wait(timeout=30)
        self.log.close()


def noise_png(width, height):
    """A PNG that does not compress, so a document with it is several MB."""
    source = random.Random(5)
    rows = b"".join(b"\x00" + source.randbytes(width * 3) for _ in range(height))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 1)) + chunk(b"IEND", b"")


def new_document(app, path=None):
    answer = app.call("new_document", **({"path": str(path)} if path else {}))
    return answer["target"]["documentId"]


def draw(app, document, text):
    return app.eval(
        document,
        f"""
        const frame = figma.createFrame()
        frame.name = {json.dumps(text)}
        frame.resize(400, 300)
        const box = figma.createRectangle()
        box.resize(200, 100)
        box.fills = [{{ type: 'SOLID', color: {{ r: 0.9, g: 0.3, b: 0.1 }} }}]
        frame.appendChild(box)
        return box.id
        """,
    )


def rename(app, document, name):
    """Renames the document as a person does: double-click its tab, type, Enter."""
    app.call("activate_document", document_id=document)
    app.eval(
        document,
        f"""
        const next = () => new Promise((done) => setTimeout(done, 300))
        const tab = document.querySelector('[data-test-id="tabbar-tab"][data-active]')
        tab.dispatchEvent(new MouseEvent('dblclick', {{ bubbles: true }}))
        await next()
        const input = document.querySelector('[data-test-id="app-document-name-input"]')
        input.value = {json.dumps(name)}
        input.dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Enter', bubbles: true }}))
        input.blur()
        await next()
        return true
        """,
    )


def set_autosave(app, on):
    """File > Auto Save, before any document is open: each tab takes the preference when it is made. The
    page takes a `storage` event as a change made in another window."""
    app.call(
        "eval",
        code=
        f"""
        const key = 'pairdraw:preferences:v1'
        const stored = JSON.parse(localStorage.getItem(key) ?? '{{}}')
        stored.files = {{ ...stored.files, autosave: {str(on).lower()} }}
        const value = JSON.stringify(stored)
        localStorage.setItem(key, value)
        window.dispatchEvent(new StorageEvent('storage', {{ key, newValue: value, storageArea: localStorage }}))
        return true
        """,
    )


# What the page holds, asked from inside it. Bytes become their length and SHA-256.
DUMP = """
const digest = async (bytes) =>
  Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)), (b) => b.toString(16).padStart(2, '0')).join('')
const plain = async (value) => {
  if (value instanceof Blob) value = await value.arrayBuffer()
  if (value instanceof ArrayBuffer) value = new Uint8Array(value)
  if (ArrayBuffer.isView(value)) return { $bytes: value.byteLength, sha256: await digest(value) }
  if (value instanceof Date) return { $date: value.getTime() }
  if (Array.isArray(value)) return Promise.all(value.map(plain))
  if (value instanceof Map)
    return { $map: await Promise.all([...value].map(async ([key, member]) => [await plain(key), await plain(member)])) }
  if (value && typeof value === 'object') {
    const out = {}
    for (const [key, member] of Object.entries(value)) if (member !== undefined) out[key] = await plain(member)
    return out
  }
  return value
}
const done = (request) =>
  new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
const databases = {}
for (const { name, version } of await indexedDB.databases()) {
  if (name !== 'pairdraw-cloud-local' && name !== 'pairdraw-recovery') continue
  const database = await done(indexedDB.open(name))
  const stores = {}
  for (const store of database.objectStoreNames) {
    const read = database.transaction(store).objectStore(store)
    const [keys, values] = await Promise.all([done(read.getAllKeys()), done(read.getAll())])
    stores[store] = await Promise.all(keys.map(async (key, i) => ({ key, value: await plain(values[i]) })))
  }
  databases[name] = { version, stores }
  database.close()
}
const local = {}
for (let i = 0; i < localStorage.length; i++) {
  const key = localStorage.key(i)
  local[key] = localStorage.getItem(key)
}
return { origin: location.origin, userAgent: navigator.userAgent, localStorage: local, databases }
"""


def make(app, documents, side):
    app.wait_ready()
    log("the app answers")
    settings = app.call(
        "update_settings",
        settings={
            "appearance": {"theme": "light", "language": "fr", "animations": "off"},
            "editing": {"nudge": {"small": 2, "large": 25}},
        },
    )
    log("settings", json.dumps(settings["result"]["settings"]["appearance"]))
    set_autosave(app, False)

    # Two saved files are the two recent files.
    documents.mkdir(parents=True, exist_ok=True)
    saved = []
    for index, name in enumerate(SAVED_NAMES):
        path = documents / f"{name}.fig"
        document = new_document(app)
        draw(app, document, f"saved {index + 1}")
        app.call("save_file", path=str(path), document_id=document)
        saved.append((document, path))
        log("saved", path.name)
    time.sleep(8)

    # Two drafts: a small one with a non-Latin name, and one of several MB with an image.
    named = new_document(app)
    rename(app, named, DRAFT_NAME)
    draw(app, named, "Привет, 世界")
    time.sleep(6)
    large = new_document(app)
    rename(app, large, "large draft")
    box = draw(app, large, "with an image")
    image = base64.b64encode(noise_png(side, side)).decode()
    app.call("tool", name="set_image_fill", args={"id": box, "image_data": image}, document_id=large)
    time.sleep(10)

    # One recovery copy: a saved file changed with autosave off.
    document, path = saved[0]
    before = path.read_bytes()
    app.call("activate_document", document_id=document)
    draw(app, document, "not saved")
    log("waiting", SETTLE_SECONDS, "s for the last writes")
    time.sleep(SETTLE_SECONDS)
    if path.read_bytes() != before:
        sys.exit("the file changed although autosave is off")

    return app.eval(document, DUMP), [path for _, path in saved]


def check(page, saved, large):
    """Fails unless the page holds what was asked for, so no test runs on data that is not there."""
    local = page["localStorage"]
    stores = page["databases"]
    recent = json.loads(local.get("pairdraw:recent-documents", "[]"))
    recent_paths = [entry.get("path") for entry in recent]
    drafts = [
        row["value"]
        for row in stores["pairdraw-cloud-local"]["stores"]["meta"]
        if row["value"].get("providerId") == "draft"
    ]
    recovery = [row["value"] for row in stores["pairdraw-recovery"]["stores"]["meta"]]
    problems = []
    if local.get("pairdraw:theme") != "light":
        problems.append(f"theme {local.get('pairdraw:theme')!r}")
    if local.get("pairdraw-locale") != "fr":
        problems.append(f"locale {local.get('pairdraw-locale')!r}")
    for path in saved:
        if str(path) not in recent_paths:
            problems.append(f"not in recent files: {path.name}")
    names = sorted(draft["name"] for draft in drafts)
    if names != sorted([DRAFT_NAME, "large draft"]):
        problems.append(f"drafts {names}")
    if not any(draft.get("figSize", 0) > large for draft in drafts):
        problems.append("no draft of several MB")
    if json.loads(local.get("pairdraw:preferences:v1", "{}")).get("files", {}).get("autosave") is not False:
        problems.append("autosave is on")
    if len(recovery) != 1 or recovery[0].get("source", {}).get("path") != str(saved[0]):
        problems.append(f"recovery copies {recovery}")
    if problems:
        sys.exit("the data is not as asked for: " + "; ".join(problems))
    return drafts, recovery


def listing(root):
    """Every file of the profile with its size, and the tables of each database."""
    import sqlite3

    for path in sorted(root.rglob("*")):
        if not path.is_file():
            continue
        relative = path.relative_to(root).as_posix()
        if "Cache" in relative.split("/")[0]:
            continue
        print(f"  {path.stat().st_size:>10}  {relative}")
        if path.suffix in (".sqlite3", ".localstorage", ".sqlite"):
            # A copy, so that looking does not write a checkpoint into the profile.
            import tempfile

            with tempfile.TemporaryDirectory() as folder:
                for suffix in ("", "-wal", "-shm"):
                    if Path(str(path) + suffix).exists():
                        shutil.copy(str(path) + suffix, Path(folder) / ("db" + suffix))
                try:
                    database = sqlite3.connect(Path(folder) / "db")
                    tables = [row[0] for row in database.execute("select name from sqlite_master where type='table'")]
                    version = database.execute("pragma user_version").fetchone()[0]
                    info = ""
                    if "IDBDatabaseInfo" in tables:
                        info = " ".join(
                            f"{key}={value}" for key, value in database.execute("select key, value from IDBDatabaseInfo")
                        )
                    print(f"              tables: {', '.join(tables)}; user_version {version} {info}")
                    database.close()
                except sqlite3.Error as error:
                    print(f"              not readable: {error}")


def compare(out, program):
    """Fails unless the reader found what the app itself held: every key, record and byte."""
    expected = json.loads((out / "expected.json").read_text("utf-8"))
    dump_folder = out / "dump"
    subprocess.run([os.path.abspath(program), expected["engine"], expected["root"], expected["origin"], dump_folder], check=True)
    found = json.loads((dump_folder / "dump.json").read_text("utf-8"))
    problems = []

    def settle(value):
        """Bytes written by the reader, as the length and SHA-256 the page reported."""
        if isinstance(value, dict):
            if "$bytes" in value and "file" in value:
                content = (dump_folder / value["file"]).read_bytes()
                return {"$bytes": value["$bytes"], "sha256": hashlib.sha256(content).hexdigest()}
            return {key: settle(member) for key, member in value.items()}
        if isinstance(value, list):
            return [settle(member) for member in value]
        return value

    held, read = expected["localStorage"], found["localStorage"]
    if "$error" in read:
        problems.append(f"localStorage: {read['$error']}")
    else:
        for key in sorted(held.keys() | read.keys()):
            if held.get(key) != read.get(key):
                problems.append(f"localStorage {key}: app {held.get(key)!r:.200}, reader {read.get(key)!r:.200}")

    records = 0
    for name, database in expected["databases"].items():
        for store, rows in database["stores"].items():
            got = found["databases"][name]["stores"][store]
            if not isinstance(got, list):
                problems.append(f"{name}/{store}: {got}")
                continue
            want = {json.dumps(row["key"]): row["value"] for row in rows}
            have = {json.dumps(row["key"]): settle(row["value"]) for row in got}
            for key in sorted(want.keys() | have.keys()):
                records += 1
                if want.get(key) != have.get(key):
                    problems.append(f"{name}/{store} {key}: app {want.get(key)}, reader {have.get(key)}")
    for problem in problems:
        print(" ", problem)
    if problems:
        sys.exit(f"the reader differs from the app in {len(problems)} places")
    log(f"the reader found all {len(held)} keys and {records} records")


def archive(layout, out):
    """The databases of the profile and `expected.json` as a tar.xz, printed as base64: artifacts cannot
    be downloaded everywhere, the log can. It holds only the data this script made."""
    wanted = (".sqlite3", ".sqlite3-wal", ".localstorage", ".localstorage-wal", ".blob", ".log", ".ldb")
    names = ("CURRENT", "MANIFEST", "origin")
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:xz") as tar:
        for path in sorted(layout.root.rglob("*")):
            relative = path.relative_to(layout.root)
            if not path.is_file() or "Cache" in relative.parts[0]:
                continue
            chromium = "IndexedDB" in relative.parts or "Local Storage" in relative.parts
            origin_file = relative.parts[0] == "storage" or chromium
            # Chromium keeps a Blob as a file without an ending, in a folder `<origin>.indexeddb.blob`.
            blob = any(part.endswith(".blob") for part in relative.parts[:-1])
            if path.name.endswith(wanted) or blob or origin_file and path.name.startswith(names):
                tar.add(path, arcname=f"profile/{relative.as_posix()}")
        tar.add(out / "expected.json", arcname="expected.json")
    data = buffer.getvalue()
    if len(data) > 150_000:
        log(f"the archive has {len(data)} bytes, too many for the log")
        return
    print("-----BEGIN PROFILE-----")
    print(base64.encodebytes(data).decode(), end="")
    print("-----END PROFILE-----")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["make", "list", "compare", "archive", "pack"])
    parser.add_argument("--dump", type=Path, help="compare: the built `examples/dump.rs`")
    parser.add_argument("--small", action="store_true", help="make: an image of 32 pixels, for a fixture")
    parser.add_argument("--app", help="the program of the installed 0.22.5")
    parser.add_argument("--out", type=Path, help="folder for expected.json and the log of the app")
    parser.add_argument("--home", help="Linux: the home of the app, empty or new")
    options = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    if options.command == "compare":
        compare(options.out, options.dump)
        return
    layout = Layout(options.home)
    if options.command == "pack":
        with tarfile.open(options.out / "profile.tar.gz", "w:gz") as tar:
            tar.add(layout.root, arcname="profile")
        return
    if options.command == "archive":
        archive(layout, options.out)
        return
    if options.command == "list":
        listing(layout.root)
        return

    if not options.app or not options.out:
        parser.error("make needs --app and --out")
    if layout.root.exists():
        sys.exit(f"{layout.root} exists: this would change data that is already there")
    try:
        urllib.request.urlopen(f"{BASE}/health", timeout=2)
        sys.exit(f"something already answers at {BASE}")
    except OSError:
        pass
    options.out.mkdir(parents=True, exist_ok=True)
    documents = layout.home / "takeover-documents"
    app = App(options.app, layout, options.out / "app.log")
    try:
        page, saved = make(app, documents, 32 if options.small else 1200)
    finally:
        app.kill()
    drafts, recovery = check(page, saved, 0 if options.small else 3_000_000)
    expected = {
        "app": VERSION,
        "system": layout.system,
        "engine": layout.engine,
        "origin": page["origin"],
        "userAgent": page["userAgent"],
        "root": str(layout.root),
        "savedFiles": [
            {"path": str(path), "length": path.stat().st_size, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
            for path in saved
        ],
        "localStorage": page["localStorage"],
        "databases": page["databases"],
    }
    (options.out / "expected.json").write_text(
        json.dumps(expected, ensure_ascii=False, indent=2, sort_keys=True), "utf-8"
    )
    log(f"drafts: {[(d['name'], d['figSize']) for d in drafts]}")
    log(f"recovery copy: {recovery[0]['documentName']} {recovery[0]['byteLength']}")
    log(f"origin {page['origin']}; {page['userAgent']}")
    for name, database in page["databases"].items():
        counts = ", ".join(f"{store} {len(rows)}" for store, rows in database["stores"].items())
        log(f"database {name} version {database['version']}: {counts}")
    log(f"localStorage keys: {', '.join(sorted(page['localStorage']))}")
    log("files of the profile:")
    listing(layout.root)


if __name__ == "__main__":
    main()
