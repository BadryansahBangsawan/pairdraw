#!/bin/sh
# Builds the Rust flow interpreter through the build slot and runs every flow (or the named ones).
# Usage: sh rust/parity/flows/run-rust.sh [flow-id ...] [--out DIR] [--recordings DIR] [--flows DIR]
# Prints one line per flow: `<id>: pass`, or `<id>: fail: <first differing checkpoint> ...`.
# PAIRDRAW_FLOWS_SKIP_BUILD=1 runs the existing rust/target/ra/release/pairdraw-flows-rs binary.
set -eu
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
if [ "${PAIRDRAW_FLOWS_SKIP_BUILD:-0}" != "1" ]; then
  LOG="$ROOT/rust/target/lanes/u0r-scratch/run-rust-build.log"
  mkdir -p "$(dirname "$LOG")"
  if ! RUSTUP_TOOLCHAIN=stable \
    CARGO_TARGET_DIR="$ROOT/rust/target/ra" \
    sh "$ROOT/rust/tools/build-slot.sh" \
      cargo build --release --manifest-path "$ROOT/rust/parity/flows/rs/Cargo.toml" \
      >"$LOG" 2>&1
  then
    cat "$LOG" >&2
    exit 2
  fi
fi
exec "$ROOT/rust/target/ra/release/pairdraw-flows-rs" "$@"
