#!/bin/sh
# Runs the Rust CLI's raster export for every reference PNG the TypeScript CLI made
# (`manifest.tsv`, `generate.sh`) and compares each with ADR-040's bound.
#
#     sh rust/parity/render/check-export.sh [out-dir]
#
# The exports go into `[out-dir]` (default `rust/target/render-parity/export`), and
# `rust/renderer-parity`'s `png-parity` example prints, per file, `exact` or the differing pixels,
# the largest channel difference and its box. Exit 0 only while every channel is within 2.
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
OUT="${1:-$ROOT/rust/target/render-parity/export}"
CLI="${PAIRDRAW_RUST_BIN:-$ROOT/rust/target/ra/release/pairdraw}"
CHECK="$ROOT/rust/target/ra/release/examples/png-parity"
FIXTURES="$HERE/../fixtures"

if [ ! -x "$CLI" ]; then
  echo "missing $CLI: build it with build-slot.sh (cargo build --release --manifest-path rust/app/Cargo.toml)" >&2
  exit 2
fi
if [ ! -x "$CHECK" ]; then
  echo "missing $CHECK: build it with build-slot.sh (cargo build --release --manifest-path rust/renderer-parity/Cargo.toml --example png-parity)" >&2
  exit 2
fi

mkdir -p "$OUT"
rm -f "$OUT"/*.png
tab="$(printf '\t')"
tail -n +2 "$HERE/manifest.tsv" | while IFS="$tab" read -r fixture page scale file _sha; do
  name="$(basename "$file")"
  if [ "$page" = "first" ]; then
    "$CLI" export "$FIXTURES/$fixture" -f png -s "$scale" -o "$OUT/$name" >/dev/null
  else
    "$CLI" export "$FIXTURES/$fixture" -f png -s "$scale" --page "$page" -o "$OUT/$name" >/dev/null
  fi
done
exec "$CHECK" "$HERE/manifest.tsv" "$OUT"
