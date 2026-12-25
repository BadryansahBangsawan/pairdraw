#!/bin/sh
# Builds the reader for the browser and puts it beside the page that loads it, with its size.
# Usage: sh rust/site-viewer/build.sh   (needs: rustup target add wasm32-unknown-unknown)
set -e
root="$(cd "$(dirname "$0")/../.." && pwd)"
out="$root/packages/docs/.vitepress/viewer/site-viewer.wasm"
target="${CARGO_TARGET_DIR:-$root/rust/target/viewer}"
# A file that needs more than 1 GB ends in the calm message, not in a tab that hangs. The stack
# stands first, so that running out of it is a trap and never overwrites other memory. It starts large,
# because growing it in small steps took a quarter of the time.
#
# The file is public, so it names no folder of the computer that built it. The flags are parted by the
# unit separator, because a folder's name may hold spaces.
sep="$(printf '\037')"
export CARGO_ENCODED_RUSTFLAGS="-Clink-arg=--initial-memory=402653184${sep}-Clink-arg=--max-memory=1073741824${sep}-Clink-arg=-zstack-size=4194304${sep}-Clink-arg=--stack-first${sep}--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo${sep}--remap-path-prefix=$root=pairdraw"
CARGO_TARGET_DIR="$target" cargo build --release --lib --target wasm32-unknown-unknown \
  --manifest-path "$root/rust/site-viewer/Cargo.toml"
if grep -aqF "$HOME" "$target/wasm32-unknown-unknown/release/site_viewer.wasm"; then
  echo "the reader names a folder of this computer" >&2
  exit 1
fi
cp "$target/wasm32-unknown-unknown/release/site_viewer.wasm" "$out"
echo "raw $(wc -c < "$out" | tr -d ' ') bytes"
if command -v brotli > /dev/null; then echo "brotli $(brotli -q 11 -c "$out" | wc -c | tr -d ' ') bytes"; fi
