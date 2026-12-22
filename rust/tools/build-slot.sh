#!/bin/sh
# Runs a command once one of three build slots is free, so parallel lanes never run more than
# three Rust builds at once on this 16 GB Mac (owner's limit since 2026-12-10; two before). Slots are folders under rust/target/slots (git-ignored);
# a slot is freed when the command exits.
# A build of the desktop app takes about 5 GB in one rustc, so those also take the `big` lock: one at a time,
# first come first served. A waiting build renews its ticket under slots/queue; one not renewed for a minute is dead.
# Usage, from the worktree root: sh rust/tools/build-slot.sh sh rust/ra.sh <args>
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LOCKS="$ROOT/rust/target/slots"
mkdir -p "$LOCKS"
BIG=""
SLOT=""
TICKET=""
release() {
  [ -n "$SLOT" ] && rm -rf "${LOCKS:?}/$SLOT"
  [ -n "$BIG" ] && rm -rf "${LOCKS:?}/big"
  [ -n "$TICKET" ] && rm -f "$TICKET"
}
trap release EXIT
trap 'exit 130' INT TERM HUP
case "$PWD $*" in
  *rust/desktop*|*parity/flows/rs*|*rust/mcp/host*)
    mkdir -p "$LOCKS/queue"
    TICKET="$LOCKS/queue/$(date +%s)-$$"
    while :; do
      touch "$TICKET"
      find "$LOCKS/queue" -type f -mmin +1 -delete 2>/dev/null
      if [ "$(ls "$LOCKS/queue" | head -1)" = "$(basename "$TICKET")" ] && mkdir "$LOCKS/big" 2>/dev/null; then break; fi
      sleep 5
    done
    BIG=1
    rm -f "$TICKET"
    TICKET=""
    echo "$$ $(date +%H:%M:%S) $*" > "$LOCKS/big/owner"
    ;;
esac
while :; do
  for s in 1 2 3; do
    if mkdir "$LOCKS/slot$s" 2>/dev/null; then
      SLOT="slot$s"
      echo "$$ $(date +%H:%M:%S) $*" > "$LOCKS/slot$s/owner"
      "$@"
      exit $?
    fi
  done
  sleep 15
done
