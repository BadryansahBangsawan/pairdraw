#!/bin/sh
# Checks the plain library crates under rust/shared/, which rust-anything's gate reads only for
# `runtime` and through behaviour (ADR-021): format, clippy with warnings as errors, no unwrap,
# expect, panic, todo or unimplemented outside tests, and the crate's own tests.
# Usage, from the worktree root: sh rust/tools/check-shared.sh [crate dir ...]
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
export RUSTUP_TOOLCHAIN=stable
export CARGO_TARGET_DIR="$ROOT/rust/target/ra"
[ $# -gt 0 ] || set -- "$ROOT"/rust/shared/*/
status=0
for crate in "$@"; do
  name=$(basename "$crate")
  profile=""
  if grep -q 'skia-safe' "$crate/Cargo.toml"; then
    profile="--release"
  fi
  if (cd "$crate" &&
      cargo fmt --check &&
      cargo clippy $profile --all-targets -q -- -D warnings &&
      cargo clippy $profile --lib -q -- -D warnings -D clippy::unwrap_used -D clippy::expect_used \
        -D clippy::panic -D clippy::todo -D clippy::unimplemented &&
      cargo test $profile -q >/dev/null); then
    echo "pass  $name"
  else
    echo "FAIL  $name"
    status=1
  fi
done
exit $status
