#!/usr/bin/env python3
"""Lets the installed web-based app 0.22.5 replace itself with a native package from a feed of the test's own.

    update-app.py prepare --out DIR --package FILE --version V --kind deb|app|nsis|msi --tauri "CMD"
    update-app.py patch   --out DIR --app PATH                (as whoever may write the installed program)
    update-app.py run     --out DIR --app PATH [--home DIR] [--small-disk DIR]

`prepare` makes a throwaway minisign key and certificate authority, signs the package and writes
`latest.json`. `patch` replaces one thing in the installed 0.22.5: the 152 characters of the update key it
was built with, by the throwaway one. Its update address stays what it was built with; the app is given a
proxy (`HTTPS_PROXY`) that answers for github.com with a certificate of the throwaway authority, which the
system has to trust (Linux: `SSL_CERT_FILE`, set here; macOS and Windows: the caller adds `DIR/ca.pem`).

`run` lets `old-app.py` make the data, then calls the commands the Software Update window calls (check,
download, install, restart), first with a download that breaks off, then with no room on the disk
(`--small-disk`, an empty folder on a volume of its own, which is filled), then for real. Afterwards one
Pairdraw of the new version has to be installed, the old process gone, the new one running, and the data in
the new app's folder.

What it cannot show: the release key and its signatures, GitHub's own redirects and hosts, the buttons of
the update window, the question about unsaved documents that precedes a restart, and Apple's notarization.
"""

import argparse
import base64
import hashlib
import http.server
import importlib.util
import json
import os
import platform
import plistlib
import shutil
import signal
import socket
import socketserver
import ssl
import subprocess
import sys
import threading
import time
from pathlib import Path

spec = importlib.util.spec_from_file_location("old_app", Path(__file__).with_name("old-app.py"))
old = importlib.util.module_from_spec(spec)
spec.loader.exec_module(old)

FEED_PATH = "/BadryansahBangsawan/pairdraw/releases/latest/download/"
# Base64 of "untrusted comment: minisign public key: ", how the key in the program starts.
KEY_START = base64.b64encode(b"untrusted comment: minisign public key: ")[:52]
KEY_LENGTH = 152
PLATFORMS = {
    "deb": "linux-x86_64-deb",
    "app": "darwin-aarch64-app",
    "nsis": "windows-x86_64-nsis",
    "msi": "windows-x86_64-msi",
}
SYSTEM = platform.system()


def log(*parts):
    print("[update-app]", *parts, flush=True)


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def run(*command):
    subprocess.run([str(part) for part in command], check=True)


# --- prepare ------------------------------------------------------------------------------------------


def make_key(tauri, out):
    """A key whose public half has the length of the one it replaces: a key ID with a leading zero is
    written shorter."""
    key = out / "key"
    for _ in range(50):
        run(*tauri, "signer", "generate", "--ci", "-f", "-p", "", "-w", key)
        public = Path(f"{key}.pub").read_text("ascii").strip()
        if len(public) == KEY_LENGTH:
            return key, public
    sys.exit("no key of the right length in 50 tries")


def make_certificates(out):
    config = out / "openssl.cnf"
    config.write_text(
        "[req]\ndistinguished_name=name\n[name]\n"
        "[ca]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\n"
        "subjectKeyIdentifier=hash\n"
        "[leaf]\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\n"
        "extendedKeyUsage=serverAuth\nsubjectAltName=DNS:github.com\nauthorityKeyIdentifier=keyid\n"
    )
    run(
        "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", out / "ca.key", "-out", out / "ca.pem",
        "-days", "2", "-subj", "/CN=Pairdraw update test", "-config", config, "-extensions", "ca",
    )
    run(
        "openssl", "req", "-newkey", "rsa:2048", "-nodes", "-keyout", out / "leaf.key", "-out", out / "leaf.csr",
        "-subj", "/CN=github.com", "-config", config,
    )
    run(
        "openssl", "x509", "-req", "-in", out / "leaf.csr", "-CA", out / "ca.pem", "-CAkey", out / "ca.key",
        "-set_serial", "2", "-days", "2", "-out", out / "leaf.pem", "-extfile", config, "-extensions", "leaf",
    )


def prepare(options):
    out = options.out.resolve()
    (out / "feed").mkdir(parents=True, exist_ok=True)
    package = out / "feed" / options.package.name
    shutil.copy(options.package, package)
    tauri = options.tauri.split()
    tauri[0] = shutil.which(tauri[0]) or tauri[0]
    key, public = make_key(tauri, out)
    run(*tauri, "signer", "sign", "-f", key, "-p", "", "--app-version", options.version, package)
    feed = {
        "version": options.version,
        "notes": "A package of the update test.",
        "pub_date": "2026-01-01T00:00:00Z",
        "platforms": {
            PLATFORMS[options.kind]: {
                "signature": Path(f"{package}.sig").read_text("ascii").strip(),
                "url": f"https://github.com{FEED_PATH}{package.name}",
            }
        },
    }
    (out / "feed" / "latest.json").write_text(json.dumps(feed, indent=2), "utf-8")
    (out / "test.json").write_text(
        json.dumps({"version": options.version, "kind": options.kind, "package": package.name, "key": public}), "utf-8"
    )
    make_certificates(out)
    log(f"feed for {PLATFORMS[options.kind]}: {package.name} {package.stat().st_size} bytes")


# --- patch --------------------------------------------------------------------------------------------


def patch(options):
    test = json.loads((options.out / "test.json").read_text("utf-8"))
    program = Path(options.app)
    content = program.read_bytes()
    found = content.count(KEY_START)
    if found != 1:
        sys.exit(f"the program names {found} update keys, not one")
    at = content.index(KEY_START)
    built_in = content[at : at + KEY_LENGTH]
    comment = base64.b64decode(built_in).decode("ascii").splitlines()
    if len(comment) != 2 or not comment[1].startswith("RW"):
        sys.exit(f"what starts at {at} is not a public key")
    program.write_bytes(content[:at] + test["key"].encode("ascii") + content[at + KEY_LENGTH :])
    log(f"replaced at {at}: {comment[0]}")
    if SYSTEM == "Darwin":
        # The changed program no longer matches its signature, and arm64 runs no such program.
        bundle = program.parents[2]
        run("codesign", "--force", "--sign", "-", "--preserve-metadata=entitlements", bundle)
        run("codesign", "--verify", "--strict", bundle)


# --- the feed -----------------------------------------------------------------------------------------


class Feed:
    """A proxy that answers for github.com itself and refuses every other host."""

    def __init__(self, folder, certificate, key):
        self.folder = folder
        self.serving = False
        self.cut = False
        self.requests = []
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(certificate, key)
        feed = self

        class Tunnel(socketserver.BaseRequestHandler):
            def handle(self):
                head = read_head(self.request)
                if not head.startswith(b"CONNECT github.com:443 "):
                    feed.requests.append(("refused", head.split(b"\r\n")[0].decode("latin-1")))
                    self.request.sendall(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                    return
                self.request.sendall(b"HTTP/1.1 200 Connection established\r\n\r\n")
                try:
                    with context.wrap_socket(self.request, server_side=True) as tls:
                        feed.answer(tls)
                except (ssl.SSLError, OSError) as error:
                    feed.requests.append(("failed", str(error)))
                    log("feed:", error)

        class Server(socketserver.ThreadingTCPServer):
            daemon_threads = True

        self.server = Server(("127.0.0.1", 0), Tunnel)
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def answer(self, tls):
        words = read_head(tls).split(b"\r\n")[0].decode("latin-1").split()
        path = words[1] if len(words) > 1 else ""
        name = path[len(FEED_PATH) :] if path.startswith(FEED_PATH) else ""
        file = self.folder / name
        if not self.serving or name != Path(name).name or not file.is_file():
            self.requests.append((404, path))
            tls.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            return
        content = file.read_bytes()
        package = name != "latest.json"
        sent = content[: len(content) // 2] if package and self.cut else content
        self.requests.append(("cut" if len(sent) < len(content) else 200, path))
        tls.sendall(
            f"HTTP/1.1 200 OK\r\nContent-Length: {len(content)}\r\nConnection: close\r\n\r\n".encode("ascii")
        )
        tls.sendall(sent)
        tls.shutdown(socket.SHUT_RDWR)


def read_head(connection):
    head = b""
    while b"\r\n\r\n" not in head and len(head) < 65536:
        part = connection.recv(1)
        if not part:
            break
        head += part
    return head


# --- what the update window calls ---------------------------------------------------------------------

UPDATE = """
const state = (window.__update = { step: 'check' })
;(async () => {
  try {
    const { invoke, transformCallback } = window.__TAURI_INTERNALS__
    const update = await invoke('plugin:updater|check')
    if (!update) throw new Error('no update is offered')
    state.found = { version: update.version, currentVersion: update.currentVersion }
    state.step = 'download'
    const onEvent = '__CHANNEL__:' + transformCallback(() => {})
    const bytes = await invoke('plugin:updater|download', { rid: update.rid, onEvent })
    state.step = 'install'
    await invoke('plugin:updater|install', { updateRid: update.rid, bytesRid: bytes })
    state.step = 'installed'
  } catch (error) {
    state.error = String(error)
  }
})()
return true
"""


def attempt(app, document, seconds=600):
    """Starts an update and follows it. Returns what the page last said; on Windows the installer ends
    the app, which is then what there is to say."""
    app.eval(document, UPDATE)
    state = {"step": "check"}
    deadline = time.time() + seconds
    while time.time() < deadline:
        time.sleep(1)
        try:
            state = app.eval(document, "return window.__update")
        except (SystemExit, OSError) as error:
            if app.process.poll() is None and SYSTEM == "Windows":
                time.sleep(3)
            if app.process.poll() is None:
                sys.exit(f"the app stopped answering at {state}: {error}")
            return {**state, "ended": True}
        if state.get("error") or state.get("step") == "installed":
            return state
    sys.exit(f"the update did not end in {seconds} s: {state}")


def fill(folder):
    """Takes every free byte of the volume `folder` is on."""
    if os.stat(folder).st_dev == os.stat(Path(__file__)).st_dev:
        sys.exit(f"{folder} is not on a volume of its own")
    file = folder / "filler"
    with open(file, "wb", buffering=0) as out:
        for size in (1 << 20, 1 << 12, 1):
            try:
                while True:
                    out.write(b"\0" * size)
            except OSError:
                pass
    return file


def point(link, target):
    if link.is_symlink():
        link.unlink()
    link.symlink_to(target, target_is_directory=True)


# --- what is installed and running --------------------------------------------------------------------


def installed():
    """Every installed Pairdraw as (where or what, version)."""
    if SYSTEM == "Darwin":
        found = []
        for folder in (Path("/Applications"), Path.home() / "Applications"):
            for bundle in sorted(folder.glob("*airdraw*.app")):
                with open(bundle / "Contents" / "Info.plist", "rb") as file:
                    info = plistlib.load(file)
                log(f"{bundle.name}: CFBundleExecutable {info['CFBundleExecutable']}")
                found.append((str(bundle), info["CFBundleShortVersionString"]))
        return found
    if SYSTEM == "Windows":
        import winreg

        found = []
        uninstall = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"
        for hive, view in (
            (winreg.HKEY_CURRENT_USER, 0),
            (winreg.HKEY_LOCAL_MACHINE, winreg.KEY_WOW64_64KEY),
            (winreg.HKEY_LOCAL_MACHINE, winreg.KEY_WOW64_32KEY),
        ):
            try:
                parent = winreg.OpenKey(hive, uninstall, 0, winreg.KEY_READ | view)
            except OSError:
                continue
            for index in range(winreg.QueryInfoKey(parent)[0]):
                key = winreg.OpenKey(parent, winreg.EnumKey(parent, index))
                try:
                    name = winreg.QueryValueEx(key, "DisplayName")[0]
                    version = winreg.QueryValueEx(key, "DisplayVersion")[0]
                except OSError:
                    continue
                if "pairdraw" in name.lower() and (name, version) not in found:
                    found.append((name, version))
        return found
    answer = subprocess.run(
        ["dpkg-query", "-W", "-f=${db:Status-Abbrev}|${Package}|${Version}\n", "*airdraw*"],
        capture_output=True, text=True, check=False,
    )
    rows = [line.split("|") for line in answer.stdout.splitlines()]
    return [(f"{package} ({status.strip()})", version) for status, package, version in rows if status[1] != "n"]


def processes(program):
    """The running processes of the installed program, or of one that took its place."""
    if SYSTEM == "Windows":
        folder = str(Path(program).parent)
        script = (
            "Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and "
            f"$_.ExecutablePath.StartsWith('{folder}\\') -and $_.Name -like '*airdraw*' }} | "
            "ForEach-Object { \"$($_.ProcessId) $($_.ExecutablePath)\" }"
        )
        answer = subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True, text=True, check=True)
        return [tuple(line.split(" ", 1)) for line in answer.stdout.splitlines() if line.strip()]
    answer = subprocess.run(["ps", "-axww", "-o", "pid=,stat=,command="], capture_output=True, text=True, check=True)
    found = []
    folder = str(Path(program).parent)
    for line in answer.stdout.splitlines():
        words = line.split(None, 2)
        if len(words) == 3 and not words[1].startswith("Z") and words[2].startswith(folder + "/") and (
            "airdraw" in words[2][len(folder) :].lower()
        ) and "mcp" not in words[2]:
            found.append((words[0], words[2]))
    return found


def stop(found):
    for pid, _ in found:
        if SYSTEM == "Windows":
            subprocess.run(["taskkill", "/F", "/T", "/PID", pid], check=False)
        else:
            try:
                os.kill(int(pid), signal.SIGKILL)
            except ProcessLookupError:
                pass


def screenshot(file):
    commands = {
        "Darwin": ["screencapture", "-x", str(file)],
        "Linux": ["import", "-window", "root", str(file)],
        "Windows": [
            "powershell", "-NoProfile", "-Command",
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; "
            "$s=[System.Windows.Forms.SystemInformation]::VirtualScreen; "
            "$b=New-Object System.Drawing.Bitmap $s.Width,$s.Height; "
            "[System.Drawing.Graphics]::FromImage($b).CopyFromScreen($s.Location,[System.Drawing.Point]::Empty,$s.Size); "
            f"$b.Save('{file}')",
        ],
    }
    try:
        subprocess.run(commands[SYSTEM], check=False, timeout=60)
    except (OSError, subprocess.TimeoutExpired) as error:
        log("no screenshot:", error)


# --- the data in the new app --------------------------------------------------------------------------


def native_folder(layout):
    if SYSTEM == "Darwin":
        return layout.home / "Library/Application Support" / old.IDENTIFIER
    if SYSTEM == "Windows":
        return Path(os.environ["APPDATA"]) / old.IDENTIFIER
    return layout.home / ".local/share" / old.IDENTIFIER


def taken_over(folder, expected, saved, seconds=120):
    """What of the data of 0.22.5 is not in the new app's folder."""
    state = folder / "takeover.json"
    deadline = time.time() + seconds
    finished = False
    while time.time() < deadline and not finished:
        try:
            finished = json.loads(state.read_text("utf-8"))["web"]["finished"]
        except (OSError, ValueError, KeyError):
            pass
        time.sleep(2)
    problems = []
    if not finished:
        problems.append(f"{state} does not say that the takeover finished")
    databases = expected["databases"]
    for name, store, held in (("drafts", "pairdraw-cloud-local", "name"), ("recovery", "pairdraw-recovery", "documentName")):
        stores = databases[store]["stores"]
        kept = {sha256(path) for path in (folder / name).glob("*.fig")}
        names = []
        for path in (folder / name).glob("*.json"):
            names.append(json.loads(path.read_text("utf-8")).get("name" if name == "drafts" else "documentName"))
        meta = {row["key"]: row["value"] for row in stores["meta"]}
        for row in stores["fig"]:
            title = meta[row["key"]][held]
            if row["value"]["sha256"] not in kept:
                problems.append(f"{name}: the bytes of {title!r} are not there")
            if title not in names:
                problems.append(f"{name}: no entry named {title!r}, only {names}")
    try:
        stored = json.loads((folder / "local-storage.json").read_text("utf-8"))
    except (OSError, ValueError) as error:
        return problems + [f"settings: {error}"]
    for key, value in (("pairdraw:theme", "light"), ("pairdraw:locale", "fr")):
        if stored.get(key) != value:
            problems.append(f"settings: {key} is {stored.get(key)!r}, not {value!r}")
    preferences = json.loads(stored.get("pairdraw:preferences:v1", "{}"))
    if preferences.get("files", {}).get("autosave") is not False:
        problems.append("settings: autosave is not off")
    if preferences.get("editing", {}).get("nudge") != {"small": 2, "large": 25}:
        problems.append(f"settings: nudge is {preferences.get('editing', {}).get('nudge')}")
    recent = [entry.get("path") for entry in json.loads(stored.get("pairdraw:recent-documents", "[]"))]
    for path in saved:
        if str(path) not in recent:
            problems.append(f"recent files: {path.name} is missing")
    return problems


# --- run ----------------------------------------------------------------------------------------------


def update(options):
    out = options.out.resolve()
    test = json.loads((out / "test.json").read_text("utf-8"))
    temporary, full = out / "tmp", options.small_disk
    temporary.mkdir(exist_ok=True)
    link = out / "tmp-link"
    point(link, temporary)

    feed = Feed(out / "feed", out / "leaf.pem", out / "leaf.key")
    extra = {
        "HTTPS_PROXY": feed.url,
        "https_proxy": feed.url,
        "NO_PROXY": "127.0.0.1,localhost",
        "no_proxy": "127.0.0.1,localhost",
        "TMPDIR": str(link),
        "TMP": str(link),
        "TEMP": str(link),
    }
    if SYSTEM == "Linux":
        extra["SSL_CERT_FILE"] = str(out / "ca.pem")
        # The updater's second place for the package, when the first has no room.
        extra["XDG_CACHE_HOME"] = str(link)

    class Layout(old.Layout):
        def environment(self):
            return {**super().environment(), **extra}

    layout = Layout(options.home)
    if layout.root.exists() or native_folder(layout).exists():
        sys.exit(f"{layout.root} or {native_folder(layout)} exists: this would change data that is already there")
    program = Path(options.app)
    before = installed()
    log("installed before:", before)
    if [version for _, version in before] != [old.VERSION]:
        sys.exit(f"one installed Pairdraw {old.VERSION} is needed, found {before}")
    patched = sha256(program)

    problems = []
    app = old.App(options.app, layout, out / "app.log")
    try:
        page, saved = old.make(app, layout.home / "takeover-documents", 1200)
        old.check(page, saved, 3_000_000)
        expected = {"localStorage": page["localStorage"], "databases": page["databases"]}
        (out / "expected.json").write_text(json.dumps(expected, ensure_ascii=False, indent=2), "utf-8")
        earlier = [path for path in layout.root.rglob("*") if path.suffix in (".sqlite3", ".localstorage", ".ldb")]
        document = app.call("new_document")["target"]["documentId"]
        feed.serving = True

        def refused(what):
            state = attempt(app, document)
            log(f"{what}: {state}")
            if not state.get("error"):
                sys.exit(f"{what}: the update did not fail: {state}")
            if sha256(program) != patched or installed() != before:
                sys.exit(f"{what}: the installed app changed")
            if app.process.poll() is not None:
                sys.exit(f"{what}: the app ended")

        feed.cut = True
        refused("download that breaks off")
        if not any(status == "cut" for status, _ in feed.requests):
            sys.exit(f"the package was never asked for: {feed.requests}")
        feed.cut = False

        if full:
            point(link, full.resolve())
            filler = fill(full)
            log(f"free on the small disk: {shutil.disk_usage(full).free}")
            refused("full disk")
            filler.unlink()
            point(link, temporary)
        else:
            log("full disk: NOT RUN, no --small-disk")

        state = attempt(app, document)
        log("update:", state)
        if state.get("error"):
            sys.exit(f"the update failed at {state['step']}: {state['error']}")
        # A Windows installer can end the app before the page was asked anything: then the feed says what it took.
        if state.get("ended") and "found" not in state:
            if feed.requests[-1] != (200, FEED_PATH + test["package"]):
                sys.exit(f"the app ended without having fetched the package: {feed.requests[-3:]}")
        elif state.get("found") != {"version": test["version"], "currentVersion": old.VERSION}:
            sys.exit(f"offered {state.get('found')}")
        if SYSTEM != "Windows":
            try:
                app.eval(document, "setTimeout(() => window.__TAURI_INTERNALS__.invoke('plugin:process|restart'), 500); return true")
                log("restart asked for")
            except (SystemExit, OSError) as error:
                log("restart:", error)

        deadline = time.time() + 300
        while time.time() < deadline and app.process.poll() is None:
            time.sleep(1)
        if app.process.poll() is None:
            problems.append("the old app did not end")
        log(f"the old process ended with {app.process.poll()}")
        deadline = time.time() + 300
        while time.time() < deadline:
            running = [entry for entry in processes(program) if entry[0] != str(app.process.pid)]
            if running and [version for _, version in installed()] == [test["version"]]:
                break
            time.sleep(2)
        # It has to stay, not only start.
        time.sleep(30)
        running = processes(program)
        after = installed()
        log("installed after:", after)
        log("running after:", running)
        if [version for _, version in after] != [test["version"]]:
            problems.append(f"installed: {after}, not one Pairdraw {test['version']}")
        if len(running) != 1:
            problems.append(f"{len(running)} processes of the app run, not one: {running}")
        problems += taken_over(native_folder(layout), expected, saved)
        gone = [str(path) for path in earlier if not path.exists()]
        if gone:
            problems.append(f"files of 0.22.5 are gone: {gone}")
        screenshot(out / "after.png")
    finally:
        stop(processes(program))
        if app.process.poll() is None:
            app.kill()
        elif SYSTEM != "Windows":
            # What the old app started, as its automation server, is still in its group.
            try:
                os.killpg(app.process.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass
        feed.server.shutdown()
        log("requests:", feed.requests)

    for problem in problems:
        print(" ", problem)
    if problems:
        sys.exit(f"{len(problems)} things are not as they should be after the update")
    log(f"{old.VERSION} became {test['version']}: one app, running, with the data")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["prepare", "patch", "run"])
    parser.add_argument("--out", type=Path, required=True, help="folder for keys, the feed and what comes of it")
    parser.add_argument("--package", type=Path, help="prepare: the package the feed offers")
    parser.add_argument("--version", help="prepare: its version")
    parser.add_argument("--kind", choices=sorted(PLATFORMS), help="prepare: what 0.22.5 was installed from")
    parser.add_argument("--tauri", default="tauri", help="prepare: the command line of @tauri-apps/cli")
    parser.add_argument("--app", help="patch, run: the program of the installed 0.22.5")
    parser.add_argument("--home", help="run, Linux: the home of the app, empty or new")
    parser.add_argument("--small-disk", type=Path, help="run: an empty folder on a small volume of its own")
    options = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    {"prepare": prepare, "patch": patch, "run": update}[options.command](options)


if __name__ == "__main__":
    main()
