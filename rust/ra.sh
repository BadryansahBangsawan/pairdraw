#!/bin/sh
# Runs rust-anything for the rewrite: the stable toolchain (the rustup default stays as it is) and
# cargo's build folder on the external SSD under rust/target/ra (ignored in git), instead of
# rust-anything's default ~/Library/Caches/rust-anything/target on the Mac's small internal disk.
# Usage, from the worktree root: sh rust/ra.sh <rust-anything arguments>
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export RUSTUP_TOOLCHAIN=stable
export CARGO_TARGET_DIR="$ROOT/rust/target/ra"
exec rust-anything "$@"
