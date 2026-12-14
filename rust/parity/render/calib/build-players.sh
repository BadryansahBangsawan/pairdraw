#!/bin/sh
# Builds both calibration players into rust/target/ra (release) through the build slots. The m158
# player needs rust-skia c3c2677c shallow-cloned into rust/target/skia-src (see README.md) and
# compiles its shim with the definitions the Skia build recorded.
set -eu
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
cd "$ROOT"
export RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR="$ROOT/rust/target/ra" CARGO_NET_GIT_FETCH_WITH_CLI=true
sh rust/tools/build-slot.sh cargo build --release --manifest-path rust/parity/render/calib/player-m150/Cargo.toml
# The first m158 build compiles Skia, which writes skia-defines.txt; the shim then needs it.
defines="$(find "$CARGO_TARGET_DIR/release/build" -path '*skia-bindings-*/out/skia/skia-defines.txt' | head -1)"
if [ -z "$defines" ]; then
  CALIB_SKIA_DEFINES=/dev/null sh rust/tools/build-slot.sh cargo build --release -p skia-safe \
    --manifest-path rust/parity/render/calib/player-m158/Cargo.toml
  defines="$(find "$CARGO_TARGET_DIR/release/build" -path '*skia-bindings-*/out/skia/skia-defines.txt' | head -1)"
fi
CALIB_SKIA_DEFINES="$defines" sh rust/tools/build-slot.sh cargo build --release \
  --manifest-path rust/parity/render/calib/player-m158/Cargo.toml
