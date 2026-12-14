#!/bin/sh
# Runs the spike's self-check and exits with its result. macOS: a window needs the GUI (Aqua)
# session, so from a shell outside it (`launchctl managername` fails) run this through
# `hc exec rust/spikes/slint-canvas/check.sh`.
set -eu
set -o pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
OUT="$ROOT/rust/target/spike"
mkdir -p "$OUT"
SPIKE_CHECK="$OUT" "$ROOT/rust/target/ra/release/spike-slint-canvas" 2>&1 | grep -v 'spike-slint-canvas\['
