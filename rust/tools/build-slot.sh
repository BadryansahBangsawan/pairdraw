#!/bin/sh
# Runs a command once one of three build slots is free, so parallel lanes never run more than
# three Rust builds at once on this 16 GB Mac (owner's limit since 2026-12-10; two before). Slots are folders under rust/target/slots (git-ignored);
# a slot is freed when the command exits.
# Usage, from the worktree root: sh rust/tools/build-slot.sh sh rust/ra.sh <args>
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LOCKS="$ROOT/rust/target/slots"
mkdir -p "$LOCKS"
while :; do
  for s in 1 2 3; do
    if mkdir "$LOCKS/slot$s" 2>/dev/null; then
      echo "$$ $(date +%H:%M:%S) $*" > "$LOCKS/slot$s/owner"
      trap 'rm -rf "$LOCKS/slot'"$s"'"' EXIT INT TERM HUP
      "$@"
      exit $?
    fi
  done
  sleep 15
done
