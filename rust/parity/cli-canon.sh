#!/bin/sh
# Runs the command it is given (the TS original or a Rust build) as the CLI recording does, then
# replaces every `out/*.fig` the command wrote with its canonical dump (`fig-dump.ts`), so replay
# compares the decoded content and not the wall-clock fields, ZIP times and fresh node ids.
# Use: `sh rust/parity/cli-canon.sh sh rust/parity/ts-cli.sh <args>`.
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
"$@"
status=$?
for arg in "$@"; do
  case "$arg" in
    out/*.fig)
      if [ -f "$arg" ]; then
        if bun "$ROOT/rust/parity/fig-dump.ts" "$arg" > "$arg.dump"; then mv "$arg.dump" "$arg"; else rm -f "$arg.dump"; fi
      fi
      ;;
    out/*.pdf)
      if [ -f "$arg" ]; then
        if ! bun "$ROOT/rust/parity/pdf/canon.ts" "$arg"; then exit 1; fi
      fi
      ;;
  esac
done
exit $status
