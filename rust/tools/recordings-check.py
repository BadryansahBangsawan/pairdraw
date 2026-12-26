#!/usr/bin/env python3
"""Fails when a recording no longer holds its inputs, or proves nothing for a function.

    sh rust/tools/recordings.sh check [crate ...]      (from the worktree root; no crate = all)

Per crate it reads cases.jsonl (or its .gz, when that is the only or the newer one) and checks:
1. every line of inputs.jsonl, extra-inputs.jsonl and test-inputs.jsonl beside the crate is a recorded case, and so
   is every line of a parity/**/*inputs.jsonl whose function this crate exports; when several crates export it, the
   line is in the recording of one of them;
2. every exported function that is not js_only has a case that succeeds: `ok`, and not a driver's
   `{"error": ...}` text for a script it refused as a whole.
recordings-exceptions.txt lists what may stay as it is, with the reason. An exception nothing needs fails too.
"""

import collections
import glob
import gzip
import hashlib
import json
import os
import sys

RUST = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
HERE = ("inputs.jsonl", "extra-inputs.jsonl", "test-inputs.jsonl")


def newest(path):
    """`path`, or its .gz when only that exists or it is newer (as `recordings.sh unpack` decides)."""
    packed = path + ".gz"
    if os.path.exists(packed) and (not os.path.exists(path) or os.path.getmtime(packed) > os.path.getmtime(path)):
        return packed
    return path if os.path.exists(path) else None


def lines(path):
    with gzip.open(path, "rt") if path.endswith(".gz") else open(path) as stream:
        for line in stream:
            if line.strip():
                yield json.loads(line, parse_int=number, parse_float=number)


def number(text):
    """A number as JavaScript holds it, so 1.0, 1 and 10e-1 are the same input."""
    return float(text) + 0.0


def key(case):
    args = json.dumps([case.get("args"), case.get("kwargs")], sort_keys=True)
    return case["fn"], hashlib.md5(args.encode()).digest()


def keys(crate):
    source = newest(os.path.join(crate, "cases.jsonl"))
    return {key(case) for case in lines(source)} if source else set()


def succeeds(case):
    result = case.get("ok")
    return "ok" in case and not (isinstance(result, str) and result.startswith('{"error"'))


def exceptions():
    found = {}
    with open(os.path.join(RUST, "tools", "recordings-exceptions.txt")) as stream:
        for line in stream:
            if line.strip() and not line.startswith("#"):
                crate, name, reason = line.strip().split(None, 2)
                found[crate, name] = reason
    return found


def main(wanted):
    os.chdir(RUST)
    crates = {}
    for path in sorted(glob.glob("*/rust-anything.json")):
        crate = os.path.dirname(path)
        if os.path.exists(os.path.join(crate, "recorded-from.json")):
            with open(path) as stream:
                crates[crate] = json.load(stream)
    unknown = [crate for crate in wanted if crate not in crates]
    if unknown:
        sys.exit("no recorded crate: " + ", ".join(unknown))
    owners = collections.defaultdict(set)
    for crate, bridge in crates.items():
        for export in bridge["exports"]:
            owners[export["name"]].add(crate)
    shared = collections.defaultdict(list)
    for path in sorted(glob.glob("parity/**/*inputs.jsonl", recursive=True)):
        first = next(lines(path), {})
        if isinstance(first, dict) and "args" in first and first.get("fn") in owners:
            for crate in owners[first["fn"]]:
                shared[crate].append((path, owners[first["fn"]] - {crate}))
    allowed, used, failed = exceptions(), set(), 0
    for crate in wanted or crates:
        source = newest(os.path.join(crate, "cases.jsonl"))
        problems = []
        if source is None:
            print(f"FAIL {crate}: no recording")
            failed += 1
            continue
        recorded, successes = set(), collections.Counter()
        for case in lines(source):
            recorded.add(key(case))
            successes[case["fn"]] += succeeds(case)
        beside = [newest(os.path.join(crate, name)) for name in HERE]
        for path, others in [(path, ()) for path in beside if path] + shared[crate]:
            asked = [key(case) for case in lines(path)]
            total, left = len(asked), [case for case in asked if case not in recorded]
            for other in sorted(others) if left else ():
                elsewhere = keys(other)
                left = [case for case in left if case not in elsewhere]
            missing = len(left)
            if missing:
                problems.append((path, f"{missing} of {total} inputs of {path} are not in the recording"))
        skipped = {entry if isinstance(entry, str) else entry["name"] for entry in crates[crate].get("js_only", [])}
        for name in sorted({export["name"] for export in crates[crate]["exports"]} - skipped):
            if not successes[name]:
                problems.append((name, f"no recorded call of {name} succeeds"))
        for name, text in problems:
            entry = (crate, os.path.basename(name) if "/" in name else name)
            if entry in allowed:
                used.add(entry)
            else:
                print(f"FAIL {crate}: {text}")
                failed += 1
    for crate, name in sorted(set(allowed) - used):
        if not wanted or crate in wanted:
            print(f"FAIL {crate}: the exception for {name} is not needed any more")
            failed += 1
    print(f"{failed} problems in {len(wanted) or len(crates)} recordings, {len(used)} exceptions used")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main([name.rstrip("/").removeprefix("rust/") for name in sys.argv[1:]]))
