#!/bin/sh
# RUSTC_WRAPPER for the builds of the desktop app: compiling its library takes 5 to 8 GB in one rustc, so
# on this 16 GB Mac only one of those runs at a time. Everything else goes through; a link of the app waits
# (3 minutes at most) while memory is short. Set by build-slot.sh; cargo calls it as <rustc> <args>.
LOCKS="$(cd "$(dirname "$0")/../.." && pwd)/rust/target/slots"
name="" links="" uses="" previous=""
for arg in "$@"; do
  [ "$previous" = --crate-name ] && name="$arg"
  case "$arg" in
    --emit=*link*) links=1 ;;
    pairdraw_desktop=*) uses=1 ;;
  esac
  previous="$arg"
done
# Waits until <percent> of the memory is free.
wait_free() {
  tries=0
  while [ $tries -lt 60 ] && [ "$(memory_pressure -Q | awk '/percentage/ { print $5 + 0 }')" -lt "$1" ]; do
    tries=$((tries + 1))
    sleep 3
  done
}
if [ "$name" = pairdraw_desktop ] && [ -n "$links" ] && [ -z "$uses" ]; then
  # lockf frees the lock when the process dies; the folder shows who holds it.
  [ -n "$RUSTC_QUEUE_LOCKED" ] || RUSTC_QUEUE_LOCKED=1 exec lockf -k "$LOCKS/rustc.lock" sh "$0" "$@"
  until mkdir "$LOCKS/big" 2>/dev/null; do sleep 2; done
  trap 'rm -rf "${LOCKS:?}/big"' EXIT
  trap 'exit 130' INT TERM HUP
  echo "$$ $(date +%H:%M:%S) rustc $name $PWD" > "$LOCKS/big/owner"
  wait_free 50
  "$@"
  exit $?
fi
[ -n "$uses" ] && [ -n "$links" ] && wait_free 20
[ "$name" = pairdraw_desktop ] && wait_free 35
exec "$@"
