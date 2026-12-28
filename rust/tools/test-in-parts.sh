#!/bin/sh
# Runs the tests of the workspace it is called in, or one part of them, and deletes each test program after its run.
# Together the programs of rust/desktop are larger than the disk of GitHub's Mac. Every target of `cargo test` runs in
# exactly one part, a new one too: the list is what cargo says. With TURNS=5 each program runs five times in a row.
#
#   test-in-parts.sh <part, from 1> <parts> [arguments of cargo before `test`]
set -u
[ "$#" -ge 2 ] || { echo 'usage: test-in-parts.sh <part> <parts> [cargo arguments]' >&2; exit 2; }
part=$1
parts=$2
shift 2
target=${CARGO_TARGET_DIR:-target}

list=$(cargo metadata --no-deps --locked --format-version 1 | python3 -c '
import json, sys
for package in json.load(sys.stdin)["packages"]:
    print(package["name"], "--lib --bins")
    print(package["name"], "--doc")
    for target in package["targets"]:
        if "test" in target["kind"] and target["test"]:
            print(package["name"], "--test", target["name"])
') || exit 1
[ -n "$list" ] || exit 1

failed=
at=0
while read -r package what; do
    at=$((at + 1))
    [ $(((at - 1) % parts + 1)) -eq "$part" ] || continue
    echo "== $package $what"
    # shellcheck disable=SC2086
    sh "$(dirname "$0")/turns.sh" cargo "$@" test --release --locked -p "$package" $what || failed="$failed
$package $what"
    case $what in
        --test*) rm -f -- "$target/release/deps/${what#--test }"-* ;;
    esac
done <<LIST
$list
LIST

if [ -n "$failed" ]; then
    echo "failed:$failed"
    exit 1
fi
