"""Compares what differs from the Mac's recordings on this system with what the owner has accepted.

The tests and the flow player stay as strict as they are and still fail. This reads what they said, writes
down every difference in full, and passes only when that is exactly the list in `mcp.txt`, `flows-linux.txt`
or `flows-windows.txt`: something new fails, and so does something that is gone, so that the lists stay
true. A list changes only when the owner accepts the change (rust/RULES.md).

    python check.py mcp <log of cargo test in rust/mcp>
    python check.py flows <linux|windows> <log of the flow player> <its --out folder>

The flows need numpy and Pillow.
"""

import difflib
import hashlib
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FLOWS = HERE.parent / "flows"
RECORDINGS = FLOWS / "recordings"
LIMIT = 2


def mcp(log):
    said = log.read_text(encoding="utf-8", errors="replace").splitlines()
    found = [f"test {m[1]} fails" for line in said if (m := re.match(r"test (\S+) \.\.\. FAILED", line))]
    found += [line.strip() for line in said if re.match(r"  \S+/\S+ (reply\[|writtenFiles|finalDump|ERROR)", line)]
    found += [line for line in said if line.startswith("E2E FAIL ")]
    # What a crash or a program that does not compile leaves behind has no test to its name.
    found += [line.strip() for line in said if re.match(r"\s+`-p \S+ --\S+.*`$", line)]
    found += [line for line in said if re.match(r"error(\[|: could not compile)|memory allocation|.*signal: ", line)]
    if not any(line.startswith("test result: ") for line in said):
        found.append("no test ran")
    return found


def documents(flow, name, recorded, made):
    if not made.exists():
        return [f"{flow} {name}: no document"]
    a, b = (path.read_bytes() for path in (recorded, made))
    if a == b:
        return []
    a, b, print_of_b = a.decode().split("\n"), b.decode().split("\n"), hashlib.sha256(b).hexdigest()[:16]
    places = [at for at in range(max(len(a), len(b))) if a[at : at + 1] != b[at : at + 1]]
    first, was, now = places[0], *("".join(lines[places[0] : places[0] + 1]).strip() for lines in (a, b))
    return [f"{flow} {name}: {len(places)} lines, first line {first + 1}: {was} -> {now} (sha256 {print_of_b})"]


def pictures(flow, name, recorded, made):
    import numpy
    from PIL import Image

    if not made.exists():
        return [f"{flow} {name}: no picture"]
    a, b = (numpy.asarray(Image.open(p).convert("RGBA")).astype(int) for p in (recorded, made))
    if a.shape != b.shape:
        return [f"{flow} {name}: {b.shape[1]}x{b.shape[0]} instead of {a.shape[1]}x{a.shape[0]}"]
    off = abs(a - b).max(axis=2)
    ys, xs = numpy.nonzero(off > LIMIT)
    if not len(xs):
        return []
    box = f"({xs.min()},{ys.min()}) to ({xs.max()},{ys.max()})"
    return [f"{flow} {name}: {len(xs)} pixels, largest difference {off.max()}, {box}"]


def flows(log, out):
    said = log.read_text(encoding="utf-8", errors="replace").splitlines()
    results = [m for line in said if (m := re.match(r"(\w+/\S+): (pass|fail: .*)$", line))]
    found = []
    expected = len(list(FLOWS.glob("[!r]*/*.yaml")))
    if len(results) != expected:
        found.append(f"{len(results)} flows reported, there are {expected}")
    for m in results:
        flow = m[1]
        if m[2] == "pass":
            continue
        if not re.match(r"fail: (doc|canvas)-\d+ ", m[2]):
            found.append(m[0])
            continue
        # The player stops at the first difference; an accepted one must not hide another behind it.
        before = len(found)
        kept = sorted((RECORDINGS / flow).rglob("*"), key=lambda p: (p.stem.split("-")[0], len(p.stem), p.stem))
        for recorded in kept:
            name = recorded.relative_to(RECORDINGS / flow).as_posix()
            made = out / flow / name
            if recorded.is_dir():
                continue
            if name.startswith("canvas-"):
                found += pictures(flow, name, recorded, made)
            elif name.startswith("doc-"):
                found += documents(flow, name, recorded, made)
            else:
                found.append(f"{flow} {name}: a file, which this script cannot compare")
        if len(found) == before:
            found.append(f"{m[0]} (but nothing differs)")
    return found


def main(args):
    if args[:1] == ["mcp"] and len(args) == 2:
        found, accepted = mcp(Path(args[1])), HERE / "mcp.txt"
    elif args[:1] == ["flows"] and len(args) == 4 and args[1] in ("linux", "windows"):
        found, accepted = flows(Path(args[2]), Path(args[3])), HERE / f"flows-{args[1]}.txt"
    else:
        sys.exit(__doc__)
    wanted = [line for line in accepted.read_text(encoding="utf-8").splitlines() if line and line[0] != "#"]
    found = [line.rstrip() for line in found]
    if args[0] == "mcp":  # The cases run side by side, so their order says nothing.
        wanted, found = sorted(wanted), sorted(found)
    wanted = [line.rstrip() for line in wanted]
    print(f"{len(found)} lines of differences, {len(wanted)} accepted in {accepted.name}")
    if found == wanted:
        print("ACCEPTED: exactly the differences the owner knows")
        return 0
    print("NOT ACCEPTED: + is new, - is accepted and gone")
    for line in difflib.unified_diff(wanted, found, "accepted", "found", lineterm="", n=0):
        print(line)
    return 1


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
