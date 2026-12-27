#!/bin/sh
# RUSTC_WRAPPER for the builds of the desktop app on this 16 GB Mac. Compiling or checking the code Slint
# generates (rust/desktop-ui) takes several GB in a rustc or clippy-driver, so only one of those runs at a
# time; of the app crate two at most. None starts while memory is short. (A check has no `link` in --emit; two
# of them beside one compile took the Mac down on 2026-12-25.) Everything else goes through; a link of the app
# waits 3 minutes at most. Set by build-slot.sh; cargo calls it as <rustc> <args>.
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
# A lane's worktree lies in rust/target of the main tree and shares its locks.
LOCKS="${ROOT%%/rust/target/*}/rust/target/slots"
name="" links="" uses="" split="" live="" previous=""
for arg in "$@"; do
  [ "$previous" = --crate-name ] && name="$arg"
  case "$arg" in
    --emit=*link*) links=1 ;;
    pairdraw_desktop=*) uses=1 ;;
    pairdraw_desktop_ui=*) split=1 ;;
    'feature="live"') live=1 ;;
  esac
  previous="$arg"
done
# Waits until <percent> of the memory is free, for <tries> times 3 seconds.
wait_free() {
  tries=0
  while [ $tries -lt "${2:-60}" ] && [ "$(memory_pressure -Q | awk '/percentage/ { print $5 + 0 }')" -lt "$1" ]; do
    tries=$((tries + 1))
    sleep 3
  done
}
kind=""
case "$name" in
  # With `live` the interface is a thin stub.
  pairdraw_desktop_ui | pairdraw_desktop_ui_part_*) [ -n "$live" ] || kind=big ;;
  # Without the interface crate it is a tree from before the split, which compiles both in one.
  pairdraw_desktop) if [ -z "$uses" ]; then kind=big; [ -z "$split" ] || kind=app; fi ;;
esac
if [ -n "$kind" ] && [ -z "$RUSTC_QUEUE_LOCKED" ]; then
  # lockf frees a lock when the process dies.
  export RUSTC_QUEUE_LOCKED=1
  [ $kind = big ] && exec lockf -k "$LOCKS/rustc.lock" sh "$0" "$@"
  while :; do
    for lock in app1 app2; do
      # 75: another build holds this one.
      lockf -s -t 0 -k "$LOCKS/$lock.lock" sh "$0" "$@"
      code=$?
      [ $code -eq 75 ] || exit $code
    done
    sleep 2
  done
fi
if [ -n "$kind" ]; then
  # The folder shows who holds the lock.
  held="$LOCKS/$kind-$$"
  mkdir "$held"
  trap 'rm -rf "${held:?}"' EXIT
  trap 'exit 130' INT TERM HUP
  echo "$$ $(date +%H:%M:%S) rustc $name $PWD" > "$held/owner"
  wait_free 45 2400
  "$@"
  exit $?
fi
[ -n "$uses" ] && [ -n "$links" ] && wait_free 20
exec "$@"
