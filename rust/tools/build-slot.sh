#!/bin/sh
# Runs a command once one of three build slots is free, so parallel lanes never run more than
# three Rust builds at once on this 16 GB Mac (owner's limit since 2026-12-10; two before). Slots are folders under rust/target/slots (git-ignored);
# a slot is freed when the command exits.
# At most two of the three build the desktop app, first come first served; rustc-queue.sh lets only one of them
# compile its library (5 to 8 GB) at a time, so one can run its tests meanwhile. A waiting build renews its
# ticket under slots/desk-queue; one not renewed for a minute is dead.
# BUILD_FIRST=1 goes to the front of that queue: for the lead's merge checks, which every lane waits for.
# Usage, from the worktree root: sh rust/tools/build-slot.sh sh rust/ra.sh <args>
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LOCKS="$ROOT/rust/target/slots"
mkdir -p "$LOCKS"
DESK=""
SLOT=""
TICKET=""
release() {
  [ -n "$SLOT" ] && rm -rf "${LOCKS:?}/$SLOT"
  [ -n "$DESK" ] && rm -rf "${LOCKS:?}/$DESK"
  [ -n "$TICKET" ] && rm -f "$TICKET"
}
trap release EXIT
trap 'exit 130' INT TERM HUP
case "$PWD $*" in
  *rust/desktop*|*parity/flows/rs*|*rust/mcp/host*)
    mkdir -p "$LOCKS/desk-queue"
    TICKET="$LOCKS/desk-queue/${BUILD_FIRST:+0}$(date +%s)-$$"
    while [ -z "$DESK" ]; do
      touch "$TICKET"
      find "$LOCKS/desk-queue" -type f -mmin +1 -delete 2>/dev/null
      if [ "$(ls "$LOCKS/desk-queue" | head -1)" = "$(basename "$TICKET")" ]; then
        for d in 1 2; do
          if mkdir "$LOCKS/desk$d" 2>/dev/null; then DESK="desk$d"; break; fi
        done
      fi
      [ -n "$DESK" ] || sleep 5
    done
    rm -f "$TICKET"
    TICKET=""
    echo "$$ $(date +%H:%M:%S) $*" > "$LOCKS/$DESK/owner"
    export RUSTC_WRAPPER="$ROOT/rust/tools/rustc-queue.sh"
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
