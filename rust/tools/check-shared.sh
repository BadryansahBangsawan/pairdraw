#!/bin/sh
# Checks the plain library crates under rust/shared/ and rust/renderer, which rust-anything's gate reads only for
# `runtime` and through behaviour (ADR-021): format, clippy with warnings as errors, no unwrap,
# expect, panic, todo or unimplemented outside tests, and the crate's own tests.
# Usage, from the worktree root: [PROFILE=--release] sh rust/tools/check-shared.sh [crate dir ...]
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/rust/target/ra}"
[ $# -gt 0 ] || set -- "$ROOT"/rust/shared/*/ "$ROOT"/rust/renderer/
status=0
for crate in "$@"; do
  name=$(basename "$crate")
  # One profile for all of them shares the build of what they have in common.
  profile="${PROFILE:-}"
  if grep -q 'skia-safe' "$crate/Cargo.toml"; then
    profile="--release"
  fi
  if (cd "$crate" &&
      cargo fmt --check &&
      cargo clippy $profile --all-targets -q -- -D warnings &&
      cargo clippy $profile --lib -q -- -D warnings -D clippy::unwrap_used -D clippy::expect_used \
        -D clippy::panic -D clippy::todo -D clippy::unimplemented &&
      { said=$(cargo test $profile -q) || { echo "$said"; false; }; }); then
    echo "pass  $name"
  else
    echo "FAIL  $name"
    status=1
  fi
done
# The bundled fonts are Rust-owned copies of packages/core/assets: byte-identical, so the Rust
# tree stands alone after lift and the copies cannot drift from the TS assets.
fonts_status=0
for font in InterVariable.ttf InterVariable-Italic.ttf Inter-SemiBold.ttf \
  NotoNaskhArabic-Regular.ttf PairdrawEmojiMetrics-Regular.ttf; do
  copy="$ROOT/rust/shared/bundled-fonts/assets/$font"
  original="$ROOT/packages/core/assets/$font"
  if [ ! -f "$copy" ] || ! cmp -s "$copy" "$original"; then
    echo "FAIL  bundled-fonts/$font differs from packages/core/assets/$font"
    fonts_status=1
  fi
done
if [ "$fonts_status" -eq 0 ]; then
  echo "pass  bundled-fonts copies"
else
  status=1
fi
exit $status
