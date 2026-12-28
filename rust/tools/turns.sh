#!/bin/sh
# Runs a command TURNS times in a row, all of them also after a failure, and fails when one turn failed.
#
#   TURNS=5 turns.sh <command> [arguments]
set -u
turns=${TURNS:-1}
failed=0
turn=0
while [ "$turn" -lt "$turns" ]; do
    turn=$((turn + 1))
    [ "$turns" -eq 1 ] || echo "== turn $turn of $turns"
    "$@" || failed=$((failed + 1))
done
[ "$turns" -eq 1 ] || echo "== $turns turns, $failed failed"
[ "$failed" -eq 0 ]
