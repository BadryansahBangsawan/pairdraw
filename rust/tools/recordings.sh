#!/bin/sh
# Recordings over 50 MB are committed as cases.jsonl.gz (ADR-023); so are an inputs.jsonl or
# test-inputs.jsonl over 50 MB (GitHub refuses files over 100 MB) and a known-diffs.jsonl (its
# entries hold full results).
#   sh rust/tools/recordings.sh pack <crate dir>   gzip -n cases.jsonl, known-diffs.jsonl and an inputs.jsonl or test-inputs.jsonl over 50 MB into .gz, keeping the originals
#   sh rust/tools/recordings.sh unpack             restore every missing or older one of them from its .gz
#   sh rust/tools/recordings.sh check [crate ...]   fail when an input is missing from its recording or a function never succeeds in it (recordings-check.py); reads the .gz files, so nothing needs unpacking
# Run from the worktree root. Unpacking gives the recorded bytes back exactly; check with `cmp`.
set -eu
case "${1:-}" in
  pack)
    crate="${2:?crate dir}"
    for f in cases inputs test-inputs known-diffs; do
      src="$crate/$f.jsonl"
      [ -e "$src" ] || continue
      case "$f" in
        inputs | test-inputs) [ "$(wc -c < "$src")" -gt 52428800 ] || continue ;;
      esac
      gzip -n -9 -c "$src" > "$src.gz"
      gzip -dc "$src.gz" | cmp - "$src"
      echo "packed $src.gz"
    done
    ;;
  unpack)
    for gz in rust/*/cases.jsonl.gz rust/*/inputs.jsonl.gz rust/*/test-inputs.jsonl.gz rust/*/known-diffs.jsonl.gz; do
      [ -e "$gz" ] || continue
      out="${gz%.gz}"
      if [ ! -e "$out" ] || [ "$gz" -nt "$out" ]; then
        gzip -dc "$gz" > "$out"
        echo "unpacked $out"
      fi
    done
    ;;
  check)
    shift
    exec python3 "$(dirname "$0")/recordings-check.py" "$@"
    ;;
  *) echo "usage: sh rust/tools/recordings.sh pack <crate dir> | unpack | check [crate ...]" >&2; exit 2 ;;
esac
