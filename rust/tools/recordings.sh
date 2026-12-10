#!/bin/sh
# Recordings over 50 MB are committed as cases.jsonl.gz (ADR-023).
#   sh rust/tools/recordings.sh pack <crate dir>   gzip -n cases.jsonl into cases.jsonl.gz (keeps cases.jsonl)
#   sh rust/tools/recordings.sh unpack             restore every missing or older cases.jsonl from its .gz
# Run from the worktree root. Unpacking gives the recorded bytes back exactly; check with `cmp`.
set -eu
case "${1:-}" in
  pack)
    crate="${2:?crate dir}"
    gzip -n -9 -c "$crate/cases.jsonl" > "$crate/cases.jsonl.gz"
    gzip -dc "$crate/cases.jsonl.gz" | cmp - "$crate/cases.jsonl"
    echo "packed $crate/cases.jsonl.gz"
    ;;
  unpack)
    for gz in rust/*/cases.jsonl.gz; do
      [ -e "$gz" ] || continue
      out="${gz%.gz}"
      if [ ! -e "$out" ] || [ "$gz" -nt "$out" ]; then
        gzip -dc "$gz" > "$out"
        echo "unpacked $out"
      fi
    done
    ;;
  *) echo "usage: sh rust/tools/recordings.sh pack <crate dir> | unpack" >&2; exit 2 ;;
esac
