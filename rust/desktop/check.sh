#!/bin/sh
# Runs the desktop slice's self-check and exits with its result.
# 1. Headless: the CPU raster of the canvas (renderer raster path) at zoom 1 equals the CLI's
#    `export -f png` of the same page region under ADR-040 for three fixtures (one .pen, two .fig).
# 2. Real window on Metal: opens the window on the large fixture, draws frames into the wgpu
#    texture, reads texels back, compares them with the CPU raster, saves Slint's window snapshot
#    and prints the Skia frame times. macOS needs the GUI (Aqua) session, so from a shell outside
#    it run this through `hc exec rust/desktop/check.sh`.
set -eu
set -o pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="$ROOT/rust/target/ra/release/pairdraw-desktop"
CLI="$ROOT/rust/target/ra/release/pairdraw"
FIX="$ROOT/rust/parity/fixtures"
OUT="$ROOT/rust/target/desktop-check"
mkdir -p "$OUT/parity" "$OUT/window"

for name in figp2-decoration.pen fixr-features.fig gold-preview.fig; do
  src="$FIX/$name"
  slug="$(echo "$name" | tr './' '__')"
  "$CLI" export -f png "$src" -o "$OUT/parity/$slug-export.png" >/dev/null
  "$BIN" --headless-raster "$OUT/parity/$slug-canvas.png" --export-region "$src"
  "$BIN" --compare "$OUT/parity/$slug-canvas.png" "$OUT/parity/$slug-export.png"
done

# The check edits the document and the app saves a document that loses the focus: use a copy.
cp "$FIX/gold-preview.fig" "$OUT/window/gold-preview.fig"
PAIRDRAW_DESKTOP_CHECK="$OUT/window" \
PAIRDRAW_DESKTOP_FRAMES="${PAIRDRAW_DESKTOP_FRAMES:-120}" \
  "$BIN" --size 1100x700 "$OUT/window/gold-preview.fig" 2>&1 | grep -v 'pairdraw-desktop\['
ls -l "$OUT/window/window.png"
